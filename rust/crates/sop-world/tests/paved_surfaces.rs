use anyhow::Result;
use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
use std::{path::PathBuf, sync::Arc};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("local file unexpectedly pending"),
    }
}
#[test]
fn street_paving_on_the_ujezd_map_keeps_the_switch_bays_and_kampa_fans() -> Result<()> {
    use sop_world::{TileMetadata, bounded::in_polygon};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
    let map = MapIndex::decode(&std::fs::read(root.join("index.json"))?)?;
    let projection = map.projection()?;
    let switch = projection.to_local(14.4045088, 50.0811657)?;
    let zborovska = projection.to_local(14.40694885, 50.0809931)?;
    let check = |[east, north]: [f64; 2], dx: f64, dy: f64, stone: bool| -> Result<Option<i16>> {
        let (x, y) = (east + dx, north + dy);
        let i = ((x + map.origin[0]) / map.tile).floor() as i32;
        let j = ((y + map.origin[1]) / map.tile).floor() as i32;
        let raw = std::fs::read(root.join(format!("tiles/{i}_{j}.json")))?;
        let tile = TileMetadata::decode(&raw, &map, i, j)?;
        let hit = |name: &str| tile.roads.get(name).and_then(|polys| {
            polys.iter().position(|p| in_polygon(p, x, y))
        });
        let sett = hit("sett");
        assert_eq!((sett.is_some(), hit("road").is_some()), (stone, !stone), "{x}, {y}");
        Ok(sett.map(|k| tile.street_paving.as_ref().unwrap().lay[k]))
    };
    let frame = check(switch, 0., 0., true)?;
    assert!(matches!(frame, Some(0..=179)));
    assert_eq!(frame, check(switch, 4., -34., true)?);
    check(switch, -3., -34., false)?;
    check(switch, 35., -3., false)?;
    check(switch, 35., 0., true)?;
    for dx in [-5.9, 0.1, 4.] {
        assert!(matches!(check(zborovska, dx, -2., true)?, Some(0..=179)));
        check(zborovska, dx, -6., false)?;
    }
    // The thin asphalt wedge through the manhole on Na Kampě used to
    // survive even after the first cut trimmed off its sharpest corner.
    let kampa = projection.to_local(14.40850782, 50.08565851)?;
    let fan = check(kampa, -6., 2., true)?;
    assert!(matches!(fan, Some(180..=359)));
    assert_eq!(fan, check(kampa, -8.5, 3.2, true)?);
    Ok(())
}

#[test]
fn street_paving_embedded_in_a_tile_takes_priority_over_the_legacy_fit() -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now");
    let map = MapIndex::decode(&std::fs::read(root.join("index.json"))?)?;
    let raw = std::fs::read(root.join("tiles/2_4.json"))?;
    let mut tile: serde_json::Value = serde_json::from_slice(&raw)?;
    let count = tile["roads"]["sett"].as_array().unwrap().len();
    assert!(count > 0);
    // A later assembly chose its own laying direction on the same road survey.
    tile["streetPaving"] = serde_json::json!({"lay": vec![65; count], "joints": []});
    let decode = |t: &serde_json::Value| {
        sop_world::TileMetadata::decode(&serde_json::to_vec(t)?, &map, 2, 4)
    };
    let paving = decode(&tile)?.street_paving.unwrap();
    assert_eq!(paving.lay, vec![65; count]);
    assert!(paving.joints.is_empty());
    tile["streetPaving"]["lay"] = serde_json::json!([]);
    assert!(decode(&tile).is_err());
    Ok(())
}

#[test]
fn actual_paved_bundle_representative_source_tiles() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        files.0.join("index.json"),
    )?)?);
    for id in [TileId(2, 1), TileId(2, 2), TileId(1, 1)] {
        for captured in [false, true] {
            let mut bytes = ready(TileBytes::fetch(&files, &index, id))?;
            if let Some(cache) = std::env::var_os("SOP_FACADE_CACHE") {
                ready(bytes.fetch_facades(&Files(cache.into()), &files));
            }
            let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
                index.clone(),
                None,
                &[],
                None,
                captured,
                || false,
            )?;
            let goals: &[[f64; 2]] = if id == TileId(2, 1) {
                &[
                    [-7.535023195343998, -184.06897984310143],
                    [85.87308793114937, -99.95803498725331],
                    [-66.86315641728089, -76.16609275830518],
                ]
            } else if id == TileId(1, 1) {
                &[[-175.2964472310723, -269.2249737885074]]
            } else {
                &[]
            };
            for &[x, y] in goals {
                use sop_core::play::Ground;
                assert!(
                    p.world.ready(x, y)
                        && p.world.height(x, y).is_finite()
                        && !p.world.blocked(x, y),
                    "actual ordinary review support unavailable {x},{y}"
                );
            }
            let r = p.world.paved.expect("actual optional producer receipt");
            println!(
                "paved {id:?} captured={captured} {r:?} tile_bytes={}",
                p.cpu_budget_bytes
            );
            assert!(r.error.is_none(), "actual paved bundle refused {r:?}");
            for lay in [r.path_laying, r.road_laying, r.square_laying].into_iter().flatten() {
                assert!(lay.error.is_none(), "actual Source laying refused {lay:?}");
            }
            assert!(r.stats.phase_peak <= 384 * 1024 * 1024);
            assert!(r.stats.work <= r.stats.work_cap && r.stats.work_cap <= 20_000_000);
            if let Some(combined) = r.stats.combined_clip_work {
                assert!(combined <= 100_000_000);
                assert_eq!(combined, r.stats.parent_clip_work.unwrap() + r.stats.work);
            }
            assert!(r.stats.bytes <= 4 * 1024 * 1024);
            if id == TileId(1, 1) {
                assert!(
                    p.chunks
                        .iter()
                        .any(|c| c.material == sop_world::MaterialFamily::AreaSetts)
                );
            }
            assert!(
                p.chunks
                    .iter()
                    .filter(|c| matches!(
                        c.material,
                        sop_world::MaterialFamily::AreaSetts
                            | sop_world::MaterialFamily::AreaAsphalt
                    ))
                    .all(|c| c.role == sop_world::render_roles::Role::GroundOverlay
                        && c.vertices.iter().all(|v| v
                            .position
                            .iter()
                            .chain(v.normal.iter())
                            .chain(v.uv.iter())
                            .all(|v| v.is_finite())))
            );
        }
    }
    Ok(())
}
