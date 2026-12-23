//! Source worker furnitureInstances. The road paint order is the original JSON
//! order. Collision outlines and the full building clearance mask are distinct.
use super::*;
use crate::{
    furniture_placement::{CompleteInput, Kind, Line, Source},
    tree_land::Building as Outline,
};

pub(super) struct Inputs<'a> {
    pub world: &'a World,
    pub json: &'a [u8],
    pub context: &'a TileSources,
    pub catalogue: &'a Catalogue,
    pub tile: TileId,
    pub rows: &'a [[f32; 4]],
    pub buildings: &'a [Outline],
    pub roads: &'a [(String, Vec<Polygon>)],
    pub walk: &'a [furniture::Walk],
    pub passages: &'a [furniture::Passage],
    pub trees: &'a [Vec<f64>],
    pub reserve: usize,
}

// One draw per 14 m lattice cell. The path adjustment remains strictly inside
// the same cell. Reserve bit 30 for these identities and bit 31 for prop audio.
pub(super) fn row(spot: &furniture::Spot) -> Result<u32> {
    ensure!(
        matches!(spot.kind, Kind::Bench | Kind::Bin | Kind::Planter),
        "unexpected inferred furniture"
    );
    let cell = |v: f64| -> Result<u32> {
        let n = (v / 14.).floor() + 16384.;
        ensure!((0. ..32768.).contains(&n), "furniture lattice coordinate");
        Ok(n as u32)
    };
    Ok(0x4000_0000 | (cell(spot.y)? << 15) | cell(spot.x)?)
}

impl Inputs<'_> {
    pub(super) fn place(
        self,
        height: &mut impl furniture::Height,
        ordinals: &mut Vec<u32>,
    ) -> Result<furniture::Output> {
        let meta = &self.world.tiles[0].metadata;
        let standing = self.world.standing.as_ref().with_context(|| {
            format!(
                "furniture requires standing trees: {:?}",
                self.world.standing_error
            )
        })?;
        let [x0, y0, x1, y1] = meta.r#box;
        let lamps = &self.catalogue.lamps;
        let west = lamps.partition_point(|p| f64::from(p[0]) <= x0 - 4.);
        let east = lamps.partition_point(|p| f64::from(p[0]) < x1 + 4.);
        let candidates = &lamps[west..east];
        let geo = furniture::Geo {
            size: [x1 - x0, y1 - y0],
            origin: [-x0, -y0],
        };
        ensure!(geo.valid(), "furniture zone bounds");
        let cells = (((x1 / 14.).ceil() - (x0 / 14.).floor())
            * ((y1 / 14.).ceil() - (y0 / 14.).floor())) as usize;
        let extra = crate::native_benches::standing_reservation(cells)
            + cells * (size_of::<crate::native_benches::Instance>() + size_of::<Instance>())
            + candidates.len() * 8;
        let bytes = MAX_PREP
            .checked_sub(self.reserve + extra)
            .context("furniture inference overlap")?;
        let reserved: Vec<_> = candidates
            .iter()
            .copied()
            .filter(|p| f64::from(p[1]) > y0 - 4. && f64::from(p[1]) < y1 + 4.)
            .collect();
        let structures = crate::street_lamps::rails::furniture_decks(self.world, self.json, bytes)?;
        let furniture_buildings: Vec<_> = meta
            .buildings
            .iter()
            .map(|b| &b.rings)
            .chain(self.context.shelter_hides(self.tile)?)
            .map(|rings| Outline {
                rings: rings.clone(),
            })
            .collect();
        let lines = |lines: &[crate::bounded::Barrier]| {
            lines
                .iter()
                .map(|b| Line { pts: crate::villa_fences::outline(b) })
                .collect::<Vec<_>>()
        };
        let source = Source {
            geo,
            areas: &meta.areas,
            roads: self.roads,
            furniture_buildings: &furniture_buildings,
            walls: &lines(&meta.walls),
            fences: &lines(&meta.fences),
            passages: self.passages,
            walk: self.walk,
            reserved: &reserved,
            structures: &structures,
            tree_matrices: &standing.instances.matrices,
        };
        let input = CompleteInput {
            source: &source,
            buildings: self.buildings,
            mapped: self.rows,
            surveyed_trees: self.trees,
            box_: meta.r#box,
        };
        let limits = furniture::Limits {
            bytes,
            ..Default::default()
        };
        let output = furniture::prepare_complete_indexed(input, height, limits, Some(ordinals))
            .with_context(|| {
                format!(
                    "complete furniture zones {:?} with {bytes} bytes",
                    self.tile
                )
            })?;
        output.validate_native_data()?;
        Ok(output)
    }
}
