use super::*;
use crate::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        if self.0.join(p).exists() {
            self.read(p).await.map(Some)
        } else {
            Ok(None)
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate real source"),
    }
}
#[test]
fn actual_source_shrub_and_conifer_rules_keep_counted_grid_and_retained_pose() {
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data");
    for (area, id, ordinal, kind, rule) in [
        ("ujezd_now", TileId(2, 1), 96, 1, Some((2.5, 0.15, true))),
        ("ujezd_now", TileId(2, 1), 114, 2, None),
        ("praha_now", TileId(42, 62), 143, 2, Some((6., 0.3, false))),
    ] {
        let files = Files(public.join(area));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let context = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
        let prepare = || {
            ready(TileBytes::fetch(&files, &index, id))
                .unwrap()
                .with_standing_request(Request::Requested)
                .build_r1(index.clone(), Some(context.clone()), None, || false)
                .unwrap()
        };
        let tile = prepare();
        let standing = tile.world.standing.as_ref().unwrap();
        assert_eq!(standing.source_kind(ordinal), Some(kind));
        let original = standing.instances.matrices[ordinal];
        let x = f64::from(original[12]);
        let y = -f64::from(original[14]);
        let count = standing.occupancy.contributions(x, y);
        assert!(count > 0);
        let actual = standing.breakable(ordinal);
        assert_eq!(actual.map(|r| (r.tough, r.give, r.flat)), rule);
        assert!(standing.breakable_broadleaf(ordinal).is_none());
        if let Some((_, _, flat)) = rule {
            let runtime = standing.runtime_bytes();
            assert!(standing.snap(ordinal, 0.6));
            assert!(!standing.snap(ordinal, 0.6));
            assert_eq!(standing.occupancy.contributions(x, y), count - 1);
            let angle = std::f64::consts::FRAC_PI_2 - 0.06;
            assert!(standing.set_fall_angle(ordinal, angle));
            assert_eq!(standing.instances.matrices[ordinal], original);
            assert_eq!(standing.runtime_bytes(), runtime);
            let pose = standing.matrix(ordinal).unwrap();
            if flat {
                for (axis, scale) in [(0, 1.2), (1, 0.25), (2, 1.2)] {
                    let length = |m: [f32; 16]| {
                        glam::DVec3::new(
                            f64::from(m[axis * 4]),
                            f64::from(m[axis * 4 + 1]),
                            f64::from(m[axis * 4 + 2]),
                        )
                        .length()
                    };
                    assert!((length(pose) / length(original) - scale).abs() < 2e-6);
                }
            } else {
                assert!(pose[5].abs() < original[5].abs() * 0.1);
            }
            let next = prepare();
            let fresh = next.world.standing.as_ref().unwrap();
            fresh.inherit_runtime(standing).unwrap();
            assert_eq!(fresh.matrix(ordinal), Some(pose));
            assert_eq!(fresh.occupancy.contributions(x, y), count - 1);
            assert!(fresh.down(ordinal));
        } else {
            assert!(!standing.snap(ordinal, 0.6));
            assert_eq!(standing.matrix(ordinal), Some(original));
            assert_eq!(standing.occupancy.contributions(x, y), count);
        }
    }
}
