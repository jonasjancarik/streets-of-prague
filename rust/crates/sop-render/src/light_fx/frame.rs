//! Source lightfx.ts input packet and camera-only projection. No actor, height,
//! clock, random or blocker ownership lives here.
use anyhow::{Result, ensure};
use std::mem::size_of;
pub const BEAMS: usize = 320;
pub const SEARCHES: usize = 2;
pub const GLINTS: usize = 1200;
pub const LAMPS: usize = 6000;
/// Source lamps.ts MAX_CARS: only actual entries in that grid receive glints.
pub const ROOFS: usize = crate::lamp_shadows::BLOCKS;
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Emitter {
    pub at: [f64; 3],
    pub direction: [f64; 2],
    pub length: f64,
    pub width: f64,
    pub colour: [f32; 4],
    pub dip: f64,
    pub reach: f64,
    pub owner: u64,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Lamp {
    pub at: [f64; 3],
    pub head: f64,
    pub colour: [f32; 3],
    pub row: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Roof {
    pub point: [f64; 2],
    pub heading: f64,
    pub ground: f64,
    pub size: [f64; 3],
    pub owner: u64,
}
const _: () =
    assert!(size_of::<Emitter>() == 96 && size_of::<Lamp>() == 48 && size_of::<Roof>() == 64);
pub const PACKET_HEAP_BYTES: usize =
    (BEAMS + SEARCHES) * 96 + LAMPS * 48 + ROOFS * (64 + size_of::<u16>());
fn fixed<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)?;
    ensure!(v.capacity() == n, "Source LightFx exact capacity");
    Ok(v)
}
pub struct Packet {
    pub beams: Vec<Emitter>,
    pub search: Vec<Emitter>,
    pub lamps: Vec<Lamp>,
    pub roofs: Vec<Roof>,
    order: Vec<u16>,
    pub source_truncated: usize,
}
impl Packet {
    pub fn new() -> Result<Self> {
        Ok(Self {
            beams: fixed(BEAMS)?,
            search: fixed(SEARCHES)?,
            lamps: fixed(LAMPS)?,
            roofs: fixed(ROOFS)?,
            order: fixed(ROOFS)?,
            source_truncated: 0,
        })
    }
    pub fn clear(&mut self) {
        self.beams.clear();
        self.search.clear();
        self.lamps.clear();
        self.roofs.clear();
        self.order.clear();
        self.source_truncated = 0;
    }
    pub fn emitter(&mut self, e: Emitter, search: bool) -> Result<()> {
        ensure!(
            e.at.into_iter()
                .chain(e.direction)
                .chain([e.length, e.width, e.dip, e.reach])
                .all(f64::is_finite)
                && e.colour.into_iter().all(f32::is_finite)
                && e.length > 0.
                && e.width > 0.
                && e.reach >= 0.,
            "Source LightFx emitter"
        );
        if e.reach < 0.3 {
            return Ok(());
        }
        let (limit, rows) = if search {
            (SEARCHES, &mut self.search)
        } else {
            (BEAMS, &mut self.beams)
        };
        if rows.len() == limit {
            self.source_truncated += 1;
        } else {
            rows.push(e);
        }
        Ok(())
    }
    pub fn lamp(&mut self, l: Lamp) -> Result<()> {
        ensure!(
            self.lamps.len() < LAMPS
                && l.at.into_iter().chain([l.head]).all(f64::is_finite)
                && l.colour.into_iter().all(f32::is_finite)
                && l.head >= 3.,
            "Source LightFx accepted lamp"
        );
        self.lamps.push(l);
        Ok(())
    }
    pub fn roof(&mut self, r: Roof) -> Result<()> {
        ensure!(
            self.roofs.len() < ROOFS
                && r.point
                    .into_iter()
                    .chain([r.heading, r.ground])
                    .chain(r.size)
                    .all(f64::is_finite)
                && r.size.into_iter().all(|v| v > 0.),
            "Source LightFx accepted roof"
        );
        self.order.push(self.roofs.len() as u16);
        self.roofs.push(r);
        Ok(())
    }
    pub fn finish(&mut self) {
        let roofs = &self.roofs;
        self.order.sort_unstable_by_key(|i| {
            let p = roofs[usize::from(*i)].point;
            (cell(p), *i)
        });
    }
}
fn cell(p: [f64; 2]) -> [i32; 2] {
    p.map(|v| (v / crate::lamp_shadows::CELL).floor() as i32)
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Beam {
    pub matrix: [[f32; 4]; 4],
    pub colour_cut: [f32; 4],
    pub eye: [f32; 4],
    pub size: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Glint {
    pub matrix: [[f32; 4]; 4],
    pub colour: [f32; 4],
}
const _: () = assert!(size_of::<Beam>() == 112 && size_of::<Glint>() == 80);
pub(super) const ROW_BYTES: usize = (BEAMS + SEARCHES) * 112 + GLINTS * 80;
pub(super) struct Picture {
    pub beams: Vec<Beam>,
    pub glints: Vec<Glint>,
    pub searches: usize,
    pub uniform: [f32; 8],
    pub camera: Option<crate::CameraUniform>,
}
impl Picture {
    pub fn new() -> Result<Self> {
        Ok(Self {
            beams: fixed(BEAMS + SEARCHES)?,
            glints: fixed(GLINTS)?,
            searches: 0,
            uniform: [0.; 8],
            camera: None,
        })
    }
    pub fn prepare(
        &mut self,
        p: &Packet,
        camera: sop_core::Camera,
        aspect: f32,
        on: f64,
        murk: f64,
        enabled: bool,
    ) -> Result<()> {
        ensure!(
            on.is_finite()
                && murk.is_finite()
                && (0. ..=1.).contains(&on)
                && (0. ..=1.).contains(&murk)
                && aspect.is_finite()
                && aspect > 0.
                && camera
                    .eye
                    .into_iter()
                    .chain(camera.target)
                    .all(f64::is_finite),
            "Source LightFx actual frame"
        );
        self.beams.clear();
        self.glints.clear();
        self.searches = 0;
        self.camera = Some(crate::CameraUniform::new(camera, aspect));
        self.uniform = [
            (on * (0.1 + 0.9 * (murk * 1.6).min(1.))) as f32,
            on as f32,
            0.,
            0.,
            0.,
            0.,
            0.,
            0.,
        ];
        if !enabled || on <= 0.005 {
            return Ok(());
        }
        for e in p.beams.iter().chain(&p.search) {
            self.beams.push(beam(*e, camera.eye)?);
        }
        self.searches = p.search.len();
        for l in &p.lamps {
            let ex = camera.eye[0] - l.at[0];
            let ey = -camera.eye[2] - l.at[1];
            let h0 = l.head;
            let eye0 = camera.eye[1] - l.at[2];
            if eye0 <= 1. || h0 <= 0. {
                continue;
            }
            let s = h0 / (h0 + eye0);
            let q = [l.at[0] + ex * s, l.at[1] + ey * s];
            let lo = cell([q[0] - 4., q[1] - 4.]);
            let hi = cell([q[0] + 4., q[1] + 4.]);
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    let key = [x, y];
                    let start = p
                        .order
                        .partition_point(|i| cell(p.roofs[usize::from(*i)].point) < key);
                    for index in p.order[start..]
                        .iter()
                        .take_while(|i| cell(p.roofs[usize::from(**i)].point) == key)
                    {
                        let r = p.roofs[usize::from(*index)];
                        // Source blockAt is Float32, while the actual Car and ground stay f64.
                        if (f64::from(r.point[0] as f32) - q[0])
                            .hypot(f64::from(r.point[1] as f32) - q[1])
                            > 5.
                            || (r.ground - l.at[2]).abs() > 3.
                        {
                            continue;
                        }
                        let top = r.ground + r.size[2] - l.at[2];
                        let h = l.head - top;
                        let eye = camera.eye[1] - l.at[2] - top;
                        if eye <= 1. || h <= 0. {
                            continue;
                        }
                        let k = h / (h + eye);
                        let dx = l.at[0] + ex * k - r.point[0];
                        let dy = l.at[1] + ey * k - r.point[1];
                        let (co, si) = (r.heading.cos(), r.heading.sin());
                        let edge = ((r.size[0] / 2. - 0.25 - (dx * co + dy * si).abs())
                            .min(r.size[1] / 2. - 0.2 - (-dx * si + dy * co).abs())
                            / 0.3)
                            .min(1.);
                        if edge <= 0. {
                            continue;
                        }
                        if self.glints.len() == GLINTS {
                            continue;
                        }
                        let a = ey.atan2(ex);
                        let m = matrix(
                            [r.point[0] + dx, l.at[2] + top + 0.05, -(r.point[1] + dy)],
                            [
                                [a.cos() * 0.5, 0., -a.sin() * 0.5],
                                [0., 1., 0.],
                                [a.sin() * 0.32, 0., a.cos() * 0.32],
                            ],
                        )?;
                        self.glints.push(Glint {
                            matrix: m,
                            colour: [
                                l.colour[0] * edge as f32 * 1.1,
                                l.colour[1] * edge as f32 * 1.1,
                                l.colour[2] * edge as f32 * 1.1,
                                0.,
                            ],
                        });
                    }
                }
            }
        }
        Ok(())
    }
}
fn matrix(origin: [f64; 3], axes: [[f64; 3]; 3]) -> Result<[[f32; 4]; 4]> {
    let mut out = [[0.; 4]; 4];
    for (column,axis) in out[..3].iter_mut().zip(axes){for(value,input)in column[..3].iter_mut().zip(axis){*value=input as f32;}}
    for(value,input)in out[3][..3].iter_mut().zip(origin){*value=input as f32;}
    out[3][3] = 1.;
    ensure!(
        out.into_iter().flatten().all(f32::is_finite),
        "Source LightFx matrix f32"
    );
    Ok(out)
}
fn beam(e: Emitter, eye: [f64; 3]) -> Result<Beam> {
    let cut = (e.reach / e.length).min(1.);
    let a = e.direction[1].atan2(e.direction[0]);
    let (c, s) = (a.cos(), a.sin());
    let (cd, sd) = (e.dip.cos(), e.dip.sin());
    let size = [
        e.length * cut,
        e.width * (0.1 + 0.9 * cut),
        e.width * (0.1 + 0.9 * cut),
    ];
    let axes = [[c * cd, -sd, -s * cd], [c * sd, cd, -s * sd], [s, 0., c]];
    let at = [e.at[0], e.at[2], -e.at[1]];
    let delta = std::array::from_fn::<_, 3, _>(|i| eye[i] - at[i]);
    let local = std::array::from_fn::<_, 3, _>(|i| {
        axes[i]
            .into_iter()
            .zip(delta)
            .map(|(a, b)| a * b)
            .sum::<f64>()
            / size[i]
    });
    let mut scaled = axes;
    for(axis,scale)in scaled.iter_mut().zip(size){for value in axis{*value*=scale;}}
    let out = Beam {
        matrix: matrix(at, scaled)?,
        colour_cut: [
            e.colour[0] * e.colour[3],
            e.colour[1] * e.colour[3],
            e.colour[2] * e.colour[3],
            cut as f32,
        ],
        eye: [local[0] as f32, local[1] as f32, local[2] as f32, 0.],
        size: [size[0] as f32, size[1] as f32, size[2] as f32, 0.],
    };
    ensure!(
        out.eye
            .into_iter()
            .chain(out.size)
            .chain(out.colour_cut)
            .all(f32::is_finite),
        "Source LightFx projected attributes"
    );
    Ok(out)
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn existing_source_car_roof_glint_fixture_and_fixed_packet_reprojection()->Result<()>{
  // The actual Source fixture in scripts/check-lamp-glints.mjs.
  let camera=sop_core::Camera{eye:[10.,4.,0.],target:[0.,1.5,0.],up:[0.,1.,0.],fov:55.,near:0.1};
  let mut packet=Packet::new()?;packet.lamp(Lamp{at:[0.;3],head:7.5,colour:[1.;3],row:0})?;packet.finish();let mut picture=Picture::new()?;
  picture.prepare(&packet,camera,1.5,1.,0.,true)?;assert!(picture.glints.is_empty(),"Source has no floating ground reflection");
  packet.roof(Roof{point:[10.*6./8.5,0.],heading:0.,ground:0.,size:[4.,2.,1.5],owner:2})?;packet.finish();picture.prepare(&packet,camera,1.5,1.,0.,true)?;assert_eq!(picture.glints.len(),1);let matrix=picture.glints[0].matrix;assert_eq!(matrix[3],[(10.*6./8.5)as f32,1.55,0.,1.]);assert_eq!(matrix[0],[0.5,0.,0.,0.]);assert_eq!(matrix[2],[0.,0.,0.32,0.]);
  let capacity=(packet.beams.capacity(),packet.search.capacity(),packet.lamps.capacity(),packet.roofs.capacity(),packet.order.capacity(),picture.beams.capacity(),picture.glints.capacity());
  for enabled in[false,true]{picture.prepare(&packet,camera,1.5,1.,0.8,enabled)?;assert_eq!(picture.glints.len(),usize::from(enabled));}assert_eq!(picture.glints[0].matrix,matrix);
  picture.prepare(&packet,camera,1.5,0.005,0.8,true)?;assert!(picture.glints.is_empty());
  assert_eq!(capacity,(packet.beams.capacity(),packet.search.capacity(),packet.lamps.capacity(),packet.roofs.capacity(),packet.order.capacity(),picture.beams.capacity(),picture.glints.capacity()));
  for _ in 0..BEAMS+3{packet.emitter(Emitter{at:[0.,0.,1.],direction:[1.,0.],length:16.,width:1.9,colour:[1.;4],dip:0.04,reach:8.,owner:2},false)?;}assert_eq!(packet.beams.len(),BEAMS);assert_eq!(packet.source_truncated,3);picture.prepare(&packet,camera,1.5,1.,0.8,true)?;assert_eq!(picture.beams.len(),BEAMS);assert_eq!(picture.beams[0].colour_cut[3],0.5);
  let g=super::super::geometry::Geometry::new()?;assert_eq!(g.ranges.map(|r|r.end-r.start),[120,384,6]);assert_eq!(g.vertices.len()*32+g.indices.len()*4,9784);assert_eq!(PACKET_HEAP_BYTES,386496);
  Ok(())
 }
}
