//! Actual-bank cabin volume and Petřín prepared-surface probe, CPU only.
use sop_core::play::Ground;
use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
struct Disk(PathBuf);
impl AssetSource for Disk {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
}
fn block<T>(f: impl Future<Output = T>) -> T {
    let mut cx = Context::from_waker(Waker::noop());
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut cx) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("disk future unexpectedly pending"),
    }
}
fn hit(o: glam::DVec3, d: glam::DVec3, t: [glam::DVec3; 3]) -> Option<f64> {
    let [a, b, c] = t;
    let e = b - a;
    let f = c - a;
    let h = d.cross(f);
    let det = e.dot(h);
    if det.abs() < 1e-10 {
        return None;
    }
    let s = o - a;
    let u = s.dot(h) / det;
    if !(0. ..=1.).contains(&u) {
        return None;
    }
    let q = s.cross(e);
    let v = d.dot(q) / det;
    if v < 0. || u + v > 1. {
        return None;
    }
    let at = f.dot(q) / det;
    (at > 0. && at < 40.).then_some(at)
}
fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    anyhow::ensure!(args.len() == 2, "DATA FUNICULAR_BANK");
    let disk = Disk(PathBuf::from(&args[0]));
    let raw = block(disk.read("index.json"))?;
    let sha = sop_world::asset_hash::sha256(&raw);
    let index = Arc::new(MapIndex::decode(&raw)?);
    let bank = sop_world::models::funicular::Prepared::decode(&std::fs::read(&args[1])?, sha)?;
    for (id, point, height, slope, heading) in [
        (
            0,
            [-4441.99, 2561.],
            21.25729733129762,
            0.1150956465339884,
            -3.140837366724333,
        ),
        (
            0,
            [-4924.72, 2484.92],
            144.52963155264632,
            0.26273860958825995,
            -2.987147365848146,
        ),
        (2, [-4497., 2884.], 0., 0., 0.),
    ] {
        let pose = sop_core::funicular::Pose {
            point,
            height,
            slope,
            heading,
            visible: true,
            ..Default::default()
        };
        let floor = bank
            .standing(id, &pose, None)
            .expect("actual authenticated cabin standing room");
        anyhow::ensure!(
            floor.headroom >= sop_world::models::funicular::STANDING_HEIGHT,
            "actual standing clearance"
        );
        println!(
            "{}",
            serde_json::json!({"car":id,"floor":floor,"retained_model_bytes":bank.retained_bytes()})
        );
    }
    let tile = block(TileBytes::fetch(&disk, &index, TileId(49, 62)))?.build(index)?;
    let pose = sop_core::funicular::Pose {
        point: [-4924.72, 2484.92],
        height: 144.52963155264632,
        slope: 0.26273860958825995,
        heading: -2.987147365848146,
        visible: true,
        ..Default::default()
    };
    let floor = bank.standing(0, &pose, None).unwrap();
    let mut support = Vec::new();
    let mut points = vec![
        ("base", pose.point),
        ("fallback", [-4923.174915028126, 2489.675282581476]),
        ("walkway_north", [-4924.6, 2486.49]),
        ("walkway_south", [-4924.1, 2483.11]),
    ];
    for (name, side) in [("plus", 1.), ("minus", -1.)] {
        points.push((
            name,
            [
                pose.point[0] - pose.heading.sin() * side * 2.8,
                pose.point[1] + pose.heading.cos() * side * 2.8,
            ],
        ));
    }
    for (name, p) in points {
        let cells=[-0.3,0.,0.3].into_iter().flat_map(|dx|[-0.3,0.,0.3].map(move|dy|[p[0]+dx,p[1]+dy])).map(|q|serde_json::json!({"point":q,"height":tile.world.height(q[0],q[1]),"terrain":tile.world.terrain_height(q[0],q[1]),"cell":tile.world.base_cell(q[0],q[1])})).collect::<Vec<_>>();
        support.push(serde_json::json!({"name":name,"samples":cells}));
    }
    let mut room = Vec::new();
    for dx in [-0.3, 0., 0.3] {
        for dy in [-0.3, 0., 0.3] {
            let x = floor.point[0] + dx;
            let y = floor.point[1] + dy;
            let mut levels = Vec::new();
            tile.world
                .each_level(x, y, &mut |level, h| levels.push([level as f64, h]));
            room.push(serde_json::json!({"point":[x,y],"terrain":tile.world.terrain_height(x,y),"roof":tile.world.rooftop_at(x,y),"levels":levels}));
        }
    }
    println!(
        "{}",
        serde_json::json!({"station_support":support,"actual_floor_world_samples":room})
    );
    let eye = glam::dvec3(-4923.471344132714, 145.035242171272, -2489.629132977438);
    let direction = glam::dvec3(-0.9880970152952676, 0., 0.15383201346009533);
    let mut hits = Vec::new();
    for chunk in tile.chunks.iter() {
        for ids in chunk.indices.as_chunks::<3>().0 {
            let triangle = std::array::from_fn(|i| {
                glam::DVec3::from_array(chunk.vertices[ids[i] as usize].position.map(f64::from))
            });
            if let Some(at) = hit(eye, direction, triangle) {
                hits.push(serde_json::json!({"distance":at,"point":(eye+direction*at).to_array(),"triangle":triangle.map(|p|p.to_array()),"material":format!("{:?}",chunk.material),"role":format!("{:?}",chunk.role),"colour":chunk.vertices[ids[0]as usize].color}));
            }
        }
    }
    hits.sort_by(|a, b| {
        a["distance"]
            .as_f64()
            .unwrap()
            .total_cmp(&b["distance"].as_f64().unwrap())
    });
    let x = eye.x;
    let y = -eye.z;
    println!(
        "{}",
        serde_json::json!({"petrin_eye":{"terrain":tile.world.terrain_height(x,y),"ground":tile.world.height(x,y),"roof":tile.world.rooftop_at(x,y),"cell":tile.world.base_cell(x,y)},"first_hits":hits.into_iter().take(6).collect::<Vec<_>>()})
    );
    Ok(())
}
