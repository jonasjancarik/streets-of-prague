//! Whole-cluster producer gate: actual labels, flight geometry and all primaries.
use super::*;
use crate::{
    AssetSource,
    bounded::World,
    building_stone::{self, FacadeInput, Limits},
    facade_route::{self, FacadeChunk},
};
pub struct Complete {
    pub primary: Prepared,
    pub signs: Vec<signs::Print>,
    pub chunks: Vec<FacadeChunk>,
    pub flights: Vec<Arc<Flight>>,
    pub boards: Vec<Arc<Board>>,
    pub labels: labels::Resolved,
    pub retained_bytes: usize,
    pub peak_bytes: usize,
    pub input_pin_bytes: usize,
    pub work: usize,
}
pub async fn prepare_complete(
    source: Arc<Source>,
    key: Key,
    world: &Arc<World>,
    assets: &impl AssetSource,
    cancelled: &impl Fn() -> bool,
) -> Result<Complete> {
    prepare_complete_bounded(source, key, world, assets, cancelled, 0).await
}
pub async fn prepare_complete_bounded(
    source: Arc<Source>,
    key: Key,
    world: &Arc<World>,
    assets: &impl AssetSource,
    cancelled: &impl Fn() -> bool,
    input_pin_bytes: usize,
) -> Result<Complete> {
    prepare_complete_reserved(source, key, world, assets, cancelled, input_pin_bytes, PREPARATION_BYTES).await
}
/// The worker may pay for the exact two immutable inputs in addition to
/// the usual geometry phase. Extra credit cannot increase geometry limits.
/// Country synthesis has its own reservation outside this allowance.
pub async fn prepare_complete_reserved(
    source: Arc<Source>,
    key: Key,
    world: &Arc<World>,
    assets: &impl AssetSource,
    cancelled: &impl Fn() -> bool,
    input_pin_bytes: usize,
    reserved: usize,
) -> Result<Complete> {
    prepare_signed(source,key,world,assets,cancelled,input_pin_bytes,reserved,None).await
}
#[allow(clippy::too_many_arguments)]
pub async fn prepare_signed(source:Arc<Source>,key:Key,world:&Arc<World>,assets:&impl AssetSource,cancelled:&impl Fn()->bool,input_pin_bytes:usize,reserved:usize,pool:Option<&signs::Pool>)->Result<Complete>{
    // A wall too big for its memory is built again with less on it, never refused.
    let mut cut = Cut::Full;
    loop {
        match prepare_with(source.clone(),key.clone(),world,assets,cancelled,input_pin_bytes,reserved,pool,cut).await {
            Err(e) if !cancelled() => cut = cut.after(&e).ok_or(e)?,
            done => return done,
        }
    }
}
#[allow(clippy::too_many_arguments)]
async fn prepare_with(source:Arc<Source>,key:Key,world:&Arc<World>,assets:&impl AssetSource,cancelled:&impl Fn()->bool,input_pin_bytes:usize,reserved:usize,pool:Option<&signs::Pool>,cut:Cut)->Result<Complete>{
    ensure!(reserved <= crate::tile_job::physics_budget::WORKER_BYTES, "close worker ceiling");
    let limit = reserved
        .checked_sub(input_pin_bytes)
        .context("close actual input-pin phase")?;
    ensure!(
        source.owns(&world.index) && !cancelled(),
        "close complete actual owner/cancellation"
    );
    let signs=if let Some(pool)=pool {
        let wall=source.walls.iter().find(|w|w.id==key.wall).context("signed wall identity")?;
        pool.wall(wall,assets,limit.saturating_sub(source.bytes),cancelled).await?
    } else {Vec::new()};
    let art=signs.capacity()*size_of::<signs::Print>()+signs.iter().map(|p|p.pixels().len()).sum::<usize>();
    let limit=limit.checked_sub(art).context("shop print loan")?;
    let mut primary = super::prepare_limited(source, key, limit, cancelled,&signs,cut)?;
    ensure!(
        primary.facade.accounting().retained_bytes
            + primary.retained_aux_bytes()
            + primary.source.bytes
            + labels::INPUT_PHASE_BYTES
            <= limit,
        "close bounded label decode/input phase"
    );
    let wall = primary
        .source
        .walls
        .iter()
        .find(|w| w.id == primary.key.wall)
        .context("close source wall")?;
    let input = labels::Inputs::for_wall(assets, &world.index, primary.key.ticket.tile,
        wall, primary.facade.complete()).await?;
    ensure!(!cancelled(), "close labels cancelled");
    let mut labels = input.resolve(wall, primary.facade.complete(), |x, y| world.ground(x, y))?;
    let (caption_bytes, caption_work) =
        super::captions::resolve(assets, &world.index, primary.facade.complete(), &mut labels)
            .await?;
    let draw = label_art::prepare(assets, wall, primary.facade.complete(), &mut labels).await?;
    ensure!(!cancelled(), "close label artwork cancelled");
    let label_work = draw.work
        + caption_work
        + input.order_work()
        + input.addresses.len() * wall.input.len()
        + labels.junction_work;
    ensure!(
        primary.work + label_work <= WORK,
        "close complete source/label work"
    );
    let mut peak = primary
        .peak_bytes
        .max(
            primary.facade.accounting().retained_bytes
                + primary.retained_aux_bytes()
                + primary.source.bytes
                + input.peak_bytes,
        )
        .max(
            primary.facade.accounting().retained_bytes
                + primary.retained_aux_bytes()
                + primary.source.bytes
                + input.bytes
                + caption_bytes,
        )
        .max(
            primary.facade.accounting().retained_bytes
                + input.bytes
                + draw.peak_bytes
                + primary.source.bytes,
        );
    if !draw.vertices.is_empty() {
        ensure!(
            primary.facade.complete().positions().len()
                + primary.board_vertex_count()
                + draw.vertices.len() <= VERTICES,
            "complete Source plus labels vertex cap"
        );
        let original = primary.facade.complete().input();
        let fields = [
            original.position,
            original.normal,
            original.color,
            original.facade,
            original.sky,
            original.detail,
            original.foot_shade,
            original.steps,
            original.plate_mounts,
            original.plaque_mounts,
            original.door_plates,
            original.boards,
        ];
        let mut output: [Vec<f32>; 12] = std::array::from_fn(|i| {
            Vec::with_capacity(
                fields[i].len()
                    + if i < 6 {
                        draw.vertices.len() * [3, 3, 3, 4, 1, 4][i]
                    } else {
                        0
                    },
            )
        });
        for (i, f) in fields.into_iter().enumerate() {
            output[i].extend_from_slice(f);
        }
        let facade = wall.input[0].facade;
        for v in &draw.vertices {
            output[0].extend(v.position);
            output[1].extend(v.normal);
            output[2].extend(v.color);
            output[3].extend([0., 0., facade[2], facade[3]]);
            output[4].push(wall.input[0].sky);
            output[5].extend([0., 1., 11., 0.]);
        }
        let extra = primary.facade.accounting().retained_bytes
            + primary.retained_aux_bytes()
            + input.bytes
            + primary.source.bytes
            + draw.vertices.capacity() * size_of::<label_art::PaintVertex>();
        let [
            position,
            normal,
            color,
            facade,
            sky,
            detail,
            foot_shade,
            steps,
            plate_mounts,
            plaque_mounts,
            door_plates,
            boards,
        ] = &output;
        let built = building_stone::prepare(
            FacadeInput {
                position,
                normal,
                color,
                facade,
                sky,
                detail,
                foot_shade,
                steps,
                plate_mounts,
                plaque_mounts,
                door_plates,
                boards,
            },
            primary.facade.identity(),
            Limits {
                vertices: VERTICES,
                peak_bytes: limit.saturating_sub(extra),
                work: WORK - primary.work - label_work,
            },
        )?;
        peak = peak.max(built.accounting().peak_bytes + extra);
        primary.work += built.accounting().work;
        primary.facade = built;
    }
    ensure!(!cancelled(), "close complete family preparation cancelled");
    let flights = primary.flights(world)?;
    let boards = primary.boards(world)?;
    let chunks = facade_route::partition_with_plates(&primary.facade, &mut labels.streets)?;
    let flight_bytes = flights.iter().map(|f| f.retained_bytes()).sum::<usize>()
        + flights.capacity() * size_of::<Arc<Flight>>();
    let board_bytes = boards.iter().map(|b| b.retained_bytes()).sum::<usize>()
        + boards.capacity() * size_of::<Arc<Board>>();
    let chunk_bytes = chunks
        .iter()
        .map(FacadeChunk::retained_bytes)
        .sum::<usize>()
        + chunks.capacity() * size_of::<FacadeChunk>();
    let label_bytes = labels.houses.capacity() * size_of::<labels::House>()
        + labels
            .houses
            .iter()
            .map(|h| h.cp.capacity() + h.co.capacity())
            .sum::<usize>()
        + labels.streets.capacity() * size_of::<labels::StreetOffer>()
        + labels
            .streets
            .iter()
            .map(|s| {
                s.name.capacity()
                    + s.key.capacity()
                    + s.caption.as_ref().map_or(0, String::capacity)
            })
            .sum::<usize>();
    let retained_bytes = size_of::<Complete>()
        + primary.facade.accounting().retained_bytes
        + primary.retained_aux_bytes()
        + flight_bytes
        + board_bytes
        + chunk_bytes
        + label_bytes;
    // The existing family indexer owns one bounded8MiB scratch while the complete
    // source and new indexed outputs overlap. Include label inputs and geometry.
    peak = peak.max(
        retained_bytes
            + primary.source.bytes
            + input.bytes
            + 8 * 1024 * 1024
            + draw.vertices.capacity() * size_of::<label_art::PaintVertex>(),
    );
    ensure!(
        peak <= limit && !cancelled(),
        "close complete phase exceeds reserved credit or cancelled"
    );
    let work = primary.work + label_work + primary.board_vertex_count() * 4;
    ensure!(work <= WORK, "close complete work");
    Ok(Complete {
        primary,
        chunks,
        flights,
        boards,
        labels,
        signs,
        retained_bytes:retained_bytes+art,
        peak_bytes: peak.max(if art==0{0}else{1024*1024}) + input_pin_bytes + art,
        input_pin_bytes,
        work,
    })
}
