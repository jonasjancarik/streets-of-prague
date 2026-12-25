use super::*;
use sop_world::{
    AssetSource, MapIndex, native_bins::RigidSource, streaming::TileId, tile_job::TileBytes,
    tile_sources::TileSources,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        // The small map has no production sign atlas. Keep its actual
        // landmark masks and furniture catalogue for these placement tests.
        if p == "traffic-signs.json" {
            return Ok(None);
        }
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("fixture file source is immediate"),
    }
}
// Survey row numbers shift with catalogue additions. Anchor the assertions
// to the same surveyed objects in both the small map and the fixture.
fn receipt(tile: TileId) -> (Arc<Receipt>, [u32; 6], bool) {
    let files = Files(std::env::var_os("SOP_TEST_UJEZD_DATA").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
    let bytes = ready(files.read("street-furniture.json")).unwrap();
    let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let points = data["points"].as_array().unwrap();
    let rows = [(-6., -158.8, 0), (7.3, -138.3, 11), (80.6, -206., 0),
        (81.3, -214.2, 0), (127.5, -237.2, 16), (593.7, -176.5, 11)].map(|(x, y, kind)| {
        points.iter().position(|p| p[0].as_f64() == Some(x) && p[1].as_f64() == Some(y)
            && p[2].as_i64() == Some(kind)).expect("surveyed furniture") as u32
    });
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let catalogue = Arc::new(
        Catalogue::decode(
            index.clone(),
            &bytes,
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    // The later IPR footprint covers the original stone. Its rejection is
    // part of placement, independent of the renderer's visibility result.
    #[derive(serde::Deserialize)]
    struct Footprints {
        #[serde(default)]
        solid: Vec<Vec<Vec<[f64; 2]>>>,
    }
    let footprint: Footprints = serde_json::from_slice(&ready(files.read("tiles/2_1.json")).unwrap()).unwrap();
    let covered = footprint.solid.iter().any(|poly| sop_world::bounded::in_polygon(poly, 7.3, -138.3));
    let p = ready(TileBytes::fetch(&files, &index, tile))
        .unwrap()
        .build_with_sources_and_coverage_and_bins(
            index,
            Some(sources),
            &[],
            Some(catalogue),
            || false,
        )
        .unwrap();
    (p.bins.unwrap().unwrap(), rows, covered)
}

#[test]
fn hidden_street_page_preserves_grate_counts_and_light_pools() {
    let (receipt, _, _) = receipt(TileId(2, 1));
    let tile = TileView { ticket: Ticket { tile: receipt.tile(), generation: 1 }, receipt: &receipt };
    let grates = receipt.grates();
    assert!(!grates.is_empty());
    let area = Pin::new(tile, None).scenery.unwrap();
    // Look away from the entire page, while standing close enough for spill.
    let [x, y, z] = area[1].map(f64::from);
    let camera = CameraUniform::new(Camera {
        eye: [x, y, z + 2.], target: [x, y, z + 3.], ..camera()
    }, 1.5);
    let clip = glam::Mat4::from_cols_array_2d(&camera.view_projection);
    assert!(!crate::city_cars::visible(area, clip));
    for dark in [0., 1.] {
        let draw = |hidden| {
            let mut f = Frame::new();
            let mut pin = Pin::new(tile, None);
            pin.scenery_hidden = hidden;
            f.next_pins.push(pin);
            let mut s = Status { street: true, ..Default::default() };
            f.prepare_paving(clip, &mut s, true).unwrap();
            f.prepare_props(&camera, [0., dark], &mut s);
            assert_eq!(s.paving_candidates[1], grates.len());
            (s.paving_visible, s.props_visible, f.paving, f.props.lights.len())
        };
        assert_eq!(draw(false), draw(true));
    }
}
#[test]
fn actual_paving_follows_ticket_and_shear_in_both_views() {
    let (r, [_, stone_id, _, _, fountain_id, east_id], covered) = receipt(TileId(2, 1));
    let original = r.mapped().iter().find(|p| p.row == stone_id);
    assert_eq!(original.is_none(), covered);
    let stones = if covered { receipt(TileId(4, 1)).0 } else { r.clone() };
    let id = if covered { east_id } else { stone_id };
    let stone = stones.mapped().iter().find(|p| p.row == id).unwrap().matrix;
    let grate=*r.grates().iter().find(|m|m[1]!=0.||m[9]!=0.).unwrap();
    let fountain=r.mapped().iter().find(|p|p.row==fountain_id).unwrap().matrix;
    for (i,m) in [stone,grate,fountain].into_iter().enumerate(){
        let mut frame=Frame::new();
        let receipt = if i == 0 { &stones } else { &r };
        let tile=TileView{ticket:Ticket{tile:receipt.tile(),generation:1},receipt};
        let [x,y,z]=[m[12],m[13],m[14]].map(f64::from);
        for street in [true,false]{
            let eye=if street{[x,y+1.6,z+1.]}else{[x,y+80.,z+0.5]};
            let c=Camera{eye,target:[x,y,z],..camera()};
            let (cam,s,options)=frame.prepare(c,1.5,street,1.,BOUNDS,[tile],|_|true).unwrap();
            if i == 1 {
                let area = frame.next_pins[0].scenery.unwrap();
                let clip = glam::Mat4::from_cols_array_2d(&cam.view_projection);
                assert!(crate::city_cars::visible(area, clip));
            }
            let counts=[s.paving_visible[0],s.paving_visible[1],s.fixed_visible[2]];
            if i != 0 { assert_eq!(s.fixed_candidates,[0,0,1]); }
            assert!(counts[i]>0);
            let start=counts[..i].iter().sum::<usize>();
            assert!(frame.paving[start..start+counts[i]].contains(&m));
            frame.publish(cam,s,options);
            let (_, repeated, options) = frame.prepare(c, 1.5, street, 0.5, BOUNDS, [tile], |_| true).unwrap();
            assert_eq!(options[0], 0.5);
            assert_eq!(repeated.paving_visible, s.paving_visible);
            assert_eq!(repeated.fixed_visible, s.fixed_visible);
            assert!(frame.next.is_empty() && frame.paving.is_empty());
            // A changed view uses the published map proof but redoes culling.
            // Compare against a separately admitted copy of the same view.
            let mut moved = c;
            moved.eye[0] += 0.3;
            let mut fresh = Frame::new();
            let (_, a, _) = frame.prepare(moved, 1.5, street, 1., BOUNDS, [tile], |_| true).unwrap();
            let (_, b, _) = fresh.prepare(moved, 1.5, street, 1., BOUNDS, [tile], |_| true).unwrap();
            assert_eq!(a.paving_visible, b.paving_visible);
            assert_eq!(a.fixed_visible, b.fixed_visible);
            assert_eq!(a.street_rows, b.street_rows);
            assert_eq!(a.rows, b.rows);
            assert_eq!(bytemuck::cast_slice::<_, u8>(&frame.next), bytemuck::cast_slice::<_, u8>(&fresh.next));
            assert_eq!(bytemuck::cast_slice::<_, u8>(&frame.paving), bytemuck::cast_slice::<_, u8>(&fresh.paving));
            for kind in 0..sop_world::furniture_placement::KINDS as u32 {
                assert_eq!(frame.pins[0].has(kind), receipt.mapped().iter().any(|row| row.kind as u32 == kind));
            }
            let replacement = TileView {
                ticket: Ticket { generation: 2, ..tile.ticket },
                ..tile
            };
            frame.prepare(c, 1.5, street, 1., BOUNDS, [replacement], |_| true).unwrap();
            assert!(!frame.paving.is_empty());
            // An uncommitted candidate cannot replace the published ticket.
            frame.prepare(c, 1.5, street, 1., BOUNDS, [tile], |_| true).unwrap();
            assert!(frame.paving.is_empty());
            assert!(frame.prepare(c,1.5,street,1.,BOUNDS,[tile],|_|false).is_err());
            assert_eq!(frame.status.paving_visible,s.paving_visible);
            let (_,empty,_)=frame.prepare(c,1.5,street,1.,BOUNDS,[],|_|false).unwrap();
            assert_eq!(empty.paving_visible,[0;2]);
            assert_eq!(empty.fixed_visible,[0;3]);
            assert!(frame.paving.is_empty());
        }
    }
}
#[test]
fn actual_row_override_is_single_owned_rigid_and_retained_without_home_render_page() {
    let (r, [rejected, _, bin, other, _, _], covered) = receipt(TileId(2, 1));
    assert!(
        RigidSource::from_receipt(&r, rejected).is_err(),
        "rejected mapped spawn row must stay rejected"
    );
    let world = Arc::downgrade(r.world());
    let count = Arc::strong_count(r.world());
    let source = RigidSource::from_receipt(&r, bin).unwrap();
    assert_eq!(
        Arc::strong_count(r.world()),
        count,
        "rigid proof must not retain old World"
    );
    let item = r.instances().iter().find(|i| i.row == bin).unwrap();
    let standing = glam::DMat4::from_cols_array(&item.matrix.map(f64::from));
    // A CPU-only rigid tilt exercises the real placement owner and projection;
    // this matrix is not a claimed Rapier trajectory or gameplay contact.
    let tilted = standing * glam::DMat4::from_rotation_z(0.65);
    let pose = source.pose(tilted.to_cols_array_2d()).unwrap();
    let at = standing.w_axis.truncate().to_array();
    let c = Camera {
        eye: [at[0], at[1] + 2., at[2] + 8.],
        target: [at[0], at[1] + 0.4, at[2]],
        ..camera()
    };
    let mut f = Frame::new();
    let (cam, status, options) = f
        .prepare_with_rigid(
            c,
            1.5,
            true,
            1.,
            BOUNDS,
            [TileView {
                ticket: Ticket {
                    tile: r.tile(),
                    generation: 1,
                },
                receipt: &r,
            }],
            |_| true,
            &[pose],
        )
        .unwrap();
    assert_eq!(status.candidates, 2);
    // The survey changes independently of the rigid bin override.
    assert!(!r.grates().is_empty());
    assert_eq!(status.paving_candidates, [usize::from(!covered), r.grates().len()]);
    assert_eq!(f.paving.len(),status.paving_visible.iter().chain(&status.fixed_visible).sum::<usize>());
    assert_eq!((status.rigid_candidates, status.rigid_visible), (1, 1));
    assert_eq!(f.ids, [bin, other]);
    assert!(
        f.next
            .contains(&tilted.to_cols_array_2d().map(|p| p.map(|v| v as f32)))
    );
    f.publish(cam, status, options);
    let previous = f.status;
    let tile = TileView {
        ticket: Ticket { tile: r.tile(), generation: 1 },
        receipt: &r,
    };
    let (_, restored, _) = f.prepare(c, 1.5, true, 1., BOUNDS, [tile], |_| true).unwrap();
    assert_eq!(restored.rigid_candidates, 0);
    assert!(f.next.contains(&bytemuck::cast(item.matrix)));
    assert!(
        f.prepare_with_rigid(c, 1.5, true, 1., BOUNDS, [], |_| false, &[pose, pose])
            .is_err()
    );
    assert_eq!(f.status.visible, previous.visible);
    assert!(
        f.prepare_with_rigid(
            c,
            1.5,
            true,
            1.,
            BOUNDS,
            [],
            |_| false,
            &[pose; MAX_RIGID_BINS + 1]
        )
        .is_err()
    );
    let (foreign, _, _) = receipt(TileId(2, 1));
    let foreign_source = RigidSource::from_receipt(&foreign, bin).unwrap();
    let foreign_pose = foreign_source.pose(tilted.to_cols_array_2d()).unwrap();
    assert!(
        f.prepare_with_rigid(c, 1.5, true, 1., BOUNDS, [], |_| false, &[foreign_pose])
            .is_err()
    );
    assert_eq!(f.status.visible, previous.visible);
    let fixed_pose=pose.model();
    let changed=Camera{eye:[at[0]+16.,at[1]+4.,at[2]],target:[at[0],at[1]+0.4,at[2]],..c};
    let old_camera=*f.camera.as_ref().unwrap();
    let (fresh,visible,opts)=f.prepare_with_rigid(changed,1.25,true,1.,BOUNDS,[],|_|false,&[pose]).unwrap();
    assert_ne!(bytemuck::bytes_of(&fresh),bytemuck::bytes_of(&old_camera));
    assert_eq!((visible.rigid_candidates,visible.rigid_visible),(1,1));
    assert_eq!(f.next,[tilted.to_cols_array_2d().map(|p|p.map(|v|v as f32))]);
    assert_eq!(pose.model(),fixed_pose);f.publish(fresh,visible,opts);
    assert_eq!(bytemuck::bytes_of(f.camera.as_ref().unwrap()),bytemuck::bytes_of(&CameraUniform::new(changed,1.25)));
    let away=Camera{target:[changed.eye[0]+10.,changed.eye[1],changed.eye[2]],..changed};
    let (fresh,hidden,opts)=f.prepare_with_rigid(away,1.25,true,1.,BOUNDS,[],|_|false,&[pose]).unwrap();
    assert_eq!((hidden.rigid_candidates,hidden.rigid_visible,hidden.culled),(1,0,1));assert!(f.next.is_empty());f.publish(fresh,hidden,opts);
    let retained = f.bytes();
    crate::city_cars::tests::ALLOCS.set(Some(0));
    for _ in 0..16 {
        let (cam, mut status, options) = f
            .prepare_with_rigid(c, 1.5, true, 1., BOUNDS, [], |_| false, &[pose])
            .unwrap();
        assert_eq!(
            (status.candidates, status.visible, status.rigid_visible),
            (1, 1, 1)
        );
        f.prepare_fittings(&cam, &mut status);
        assert_eq!(status.fittings_visible, [1, 0]);
        let mut fitted = tilted.to_cols_array().map(|n| n as f32);
        fitted[3] = 49.;
        assert_eq!(f.paving, [fitted]);
        f.publish(cam, status, options);
    }
    assert_eq!(crate::city_cars::tests::ALLOCS.take(), Some(0));
    assert_eq!(f.bytes(), retained);
    drop(r);
    assert!(
        world.upgrade().is_none(),
        "detached draw must not keep retired home World/IR alive"
    );
    assert_eq!(OWNED_GPU_BYTES, EXPECTED_GPU_BYTES);
}
