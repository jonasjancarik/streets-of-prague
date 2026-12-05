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
        if area=="ujezd_now" {
            // Same actual Home/service-road pair as the ordinary shrub route.
            // Raw Source kind1 offers are conifers, never litter evidence.
            let south=ready(TileBytes::fetch(&files,&index,TileId(2,0))).unwrap().with_standing_request(Request::Requested)
                .build_r1(index.clone(),Some(context.clone()),None,||false).unwrap();
            let worlds=[&*tile.world,&*south.world];
            let candidates=|eye| {let mut rows=Vec::new();for world in worlds {let t=world.standing.as_ref().unwrap();let n=t.instances.count()-t.instances.shrubs-t.instances.conifers;for i in 0..n {if let Some(row)=crate::street_vegetation::litter::Tree::from_source(t.instances.matrices[i],t.instances.yearly[i],eye){rows.push(row);}}}rows};
            let endpoint=[-52.52480296788832,-257.1651926468101];let service=[-48.76794289083743,-307.1704054051474];
            let end=candidates(endpoint);let list=candidates(service);
            eprintln!("actual Home litter: shrub endpoint eligible={}, service approach eligible={}",end.len(),list.len());
            assert!(!list.is_empty(),"actual service approach needs genuine grouped deciduous sources");
            struct Floor<'a>{worlds:[&'a World;2]}
            impl Floor<'_>{fn tile(&self,p:[f64;2])->Option<&World>{self.worlds.into_iter().find(|w|p[0]>=w.bounds[0]&&p[1]>=w.bounds[1]&&p[0]<w.bounds[2]&&p[1]<w.bounds[3])}}
            impl crate::street_vegetation::Ground for Floor<'_>{
                fn grass(&mut self,_:[f64;2])->Result<bool>{Ok(false)}
                fn open(&mut self,p:[f64;2])->Result<bool>{Ok(self.tile(p).is_some_and(|w|w.cell_at(p[0],p[1],0,0.)!=255&&w.water_at(p[0],p[1])==Some(false)))}
                fn height(&mut self,p:[f64;2])->Result<Option<f64>>{Ok(self.tile(p).map(|w|w.ground(p[0],p[1])))}
            }
            let mut floor=Floor{worlds};let mut build=crate::street_vegetation::litter::Builder::new(list,service).unwrap();while !build.step(&mut floor,24).unwrap(){}let leaves=build.finish().unwrap().leaves();
            eprintln!("actual service approach accepted litter={leaves}");assert!(leaves>0,"actual Source floor/open/curvature must admit genuine service-road leaves");
        }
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
