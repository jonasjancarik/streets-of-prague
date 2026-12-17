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
            if ordinal==96{
                // Recorded R71 service-litter-eye.png. Same Source pair/profile,
                // read-only geometry ownership; no pixel/material conclusion
                // without the actual prepared chunk hit. Paint is requested.
                let painted=|id|ready(TileBytes::fetch(&files,&index,id)).unwrap().with_standing_request(Request::Requested).with_land_use_request(crate::land_use::Request::Requested).build_r1(index.clone(),Some(context.clone()),None,||false).unwrap();
                let north=painted(TileId(2,1));let south=painted(TileId(2,0));
                let eye=glam::DVec3::new(-48.652680597621554,14.008613081692035,307.46671791689977);
                let target=glam::DVec3::new(-48.56643017200843,13.609873833890408,308.3797173015349);
                // Use the identical rounded Camera80 projection, not a second
                // analytic camera. These are only current world-chunk owners;
                // a miss says nothing about a different draw family or old page.
                let camera=sop_core::Camera{eye:eye.to_array(),target:target.to_array(),up:[0.,1.,0.],fov:55.,near:0.2};
                let vp=glam::DMat4::from_cols_array_2d(&camera.matrix(1.5).map(|c|c.map(f64::from)));let inverse=vp.inverse();
                for (name,pixel)in [("gray",[300.,480.]),("white",[700.,484.]),("join",[415.,484.])]{
                    let ndc=glam::DVec3::new((pixel[0]+0.5)/960.*2.-1.,1.-(pixel[1]+0.5)/640.*2.,0.);
                    let origin=inverse.project_point3(ndc);let ray=(inverse.project_point3(ndc+glam::DVec3::Z)-origin).normalize();let mut hits=Vec::new();let mut culled=Vec::new();
                    for(tile,page)in [(TileId(2,1),&north),(TileId(2,0),&south)]{for chunk in page.chunks.iter(){for ids in chunk.indices.as_chunks::<3>().0{
                        let v=ids.map(|i|chunk.vertices[i as usize]);let p=v.map(|v|glam::DVec3::from_array(v.position.map(f64::from)));let a=p[1]-p[0];let b=p[2]-p[0];let h=ray.cross(b);let det=a.dot(h);if det.abs()<1e-10{continue;}let back=!chunk.double_sided&&det<=0.;
                        let q=origin-p[0];let u=q.dot(h)/det;if !(0.0..=1.0).contains(&u){continue;}let k=q.cross(a);let w=ray.dot(k)/det;if w<0.||u+w>1.{continue;}let distance=b.dot(k)/det;if !(0.0..20.).contains(&distance){continue;}
                        let point=origin+ray*distance;let hit=((point-eye).length(),tile,chunk.material,chunk.role,v[0].normal,v[0].color,point.to_array());if back{culled.push(hit);}else{hits.push(hit);}
                    }}}
                    hits.sort_by(|a,b|a.0.total_cmp(&b.0));hits.truncate(4);culled.sort_by(|a,b|a.0.total_cmp(&b.0));culled.truncate(2);
                    eprintln!("recorded service world-chunk owner {name} pixel={pixel:?} hits={hits:?} backface_rejected={culled:?}");
                    if name=="gray"{let hit=hits.first().expect("known gray kerb calibration must hit the same prepared Source pair");assert_eq!(hit.2,crate::MaterialFamily::KerbStone);let clip=vp.project_point3(glam::DVec3::from_array(hit.6));let projected=[(clip.x+1.)*0.5*960.-0.5,(1.-clip.y)*0.5*640.-0.5];assert!((projected[0]-pixel[0]).abs()<0.01&&(projected[1]-pixel[1]).abs()<0.01,"actual Camera80 hit/pixel calibration: {projected:?}");}
                    // White and join misses remain honest results, not evidence
                    // that Source omitted a face or that the screenshot was fixed.
                }
            }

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
            let grid = standing.occupancy_revision();
            assert!(standing.snap(ordinal, 0.6));
            assert!(!standing.snap(ordinal, 0.6));
            assert_eq!(standing.occupancy.contributions(x, y), count - 1);
            let angle = std::f64::consts::FRAC_PI_2 - 0.06;
            assert_eq!(standing.occupancy_revision(), grid + 1);
            let revision = standing.revision();
            assert!(standing.set_fall_angle(ordinal, angle));
            assert_eq!(standing.revision(), revision + 1);
            assert!(standing.set_fall_angle(ordinal, angle));
            assert_eq!(standing.revision(), revision + 1);
            assert_eq!(standing.occupancy_revision(), grid + 1);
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
