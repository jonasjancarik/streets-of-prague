//! Read-only standing rooms from the authenticated Source cabin geometry.
//! No collision solver, actor, timetable or movement authority lives here.
use super::*;
use glam::DVec3;
const RADIUS: f64 = 0.3; // Source Walker.blocked footprint.
pub const STANDING_HEIGHT: f64 = 1.75;
const MAX_FLOORS: usize = 8;
type Bounds = [[f64; 3]; 2];
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Standing {
    pub floor: usize,
    /// Horizontal point within this actual pitched floor, relative to its
    /// canonical centre. Runtime only; source-format saves keep the base anchor.
    pub shift: [f64;2],
    pub point: [f64; 2],
    pub height: f64,
    pub headroom: f64,
    pub corners: [[f64; 3]; 4], // World render axes; the actual floor plane.
}
impl Standing {
    pub fn height_at(&self, x: f64, y: f64) -> Option<f64> {
        height(self.corners.map(DVec3::from_array), x, -y)
    }
}
struct Floor {
    corners: [DVec3; 4],
    centre: DVec3,
    obstacles: Vec<[DVec3; 3]>,
}
pub(super) struct Floors {
    cars: [Vec<Floor>; 3],
}
fn colour(hex: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| {
        let v = f64::from((hex >> s) & 255) / 255.;
        if v <= 0.04045 {
            (v / 12.92) as f32
        } else {
            ((v + 0.055) / 1.055).powf(2.4) as f32
        }
    })
}
fn same_colour(a: [f32; 3], b: [f32; 3]) -> bool {
    a.into_iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}
fn bounds(p: [DVec3; 3]) -> Bounds {
    [
        p[0].min(p[1]).min(p[2]).to_array(),
        p[0].max(p[1]).max(p[2]).to_array(),
    ]
}
fn height(q: [DVec3; 4], x: f64, z: f64) -> Option<f64> {
    for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
        let [a, b, c] = t;
        let u = b - a;
        let v = c - a;
        let den = u.x * v.z - u.z * v.x;
        if den.abs() < 1e-10 {
            continue;
        }
        let dx = x - a.x;
        let dz = z - a.z;
        let s = (dx * v.z - dz * v.x) / den;
        let t = (u.x * dz - u.z * dx) / den;
        if s >= -1e-7 && t >= -1e-7 && s + t <= 1. + 1e-7 {
            return Some(a.y + s * u.y + t * v.y);
        }
    }
    None
}
fn pitch(v: DVec3, s: f64, c: f64) -> DVec3 {
    DVec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z)
}
// Clip the actual triangle to the upright Walker footprint. A triangle clipped
// by four planes has at most seven vertices. No runtime heap work is needed.
fn interval(t: [DVec3; 3], x: f64, z: f64) -> Option<[f64; 2]> {
    let mut a = [DVec3::ZERO; 8];
    a[..3].copy_from_slice(&t);
    let mut n = 3;
    for (axis, limit, sign) in [
        (0, x - RADIUS, 1.),
        (0, x + RADIUS, -1.),
        (2, z - RADIUS, 1.),
        (2, z + RADIUS, -1.),
    ] {
        let mut b = [DVec3::ZERO; 8];
        let mut k = 0;
        for i in 0..n {
            let p = a[i];
            let q = a[(i + 1) % n];
            let dp = (p[axis] - limit) * sign;
            let dq = (q[axis] - limit) * sign;
            if dp >= 0. {
                b[k] = p;
                k += 1;
            }
            if (dp > 0. && dq < 0.) || (dp < 0. && dq > 0.) {
                b[k] = p + (q - p) * (dp / (dp - dq));
                k += 1;
            }
        }
        if k == 0 {
            return None;
        }
        a = b;
        n = k;
    }
    Some(
        a[..n]
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], p| {
                [lo.min(p.y), hi.max(p.y)]
            }),
    )
}
impl Floors {
    pub(super) fn prepare(m: &Metadata, vertices: &[Vertex], indices: &[u32]) -> Result<Self> {
        let mut cars: [Vec<Floor>; 3] = std::array::from_fn(|_| Vec::new());
        for car in &m.cars {
            let page = &m.pages[car.close];
            let scale = DVec3::from_array(car.body_scale);
            let floor_colour = colour(if car.source.line == 0 {
                0x505553
            } else {
                0xac3931
            });
            let mut geometry = Vec::with_capacity(page.indices / 3);
            let mut selected = Vec::new();
            for ids in indices[page.index_offset..page.index_offset + page.indices].as_chunks::<3>().0
            {
                let vs = std::array::from_fn::<_, 3, _>(|i| {
                    vertices[page.vertex_offset + ids[i] as usize]
                });
                let p = vs.map(|v| DVec3::from_array(v.position.map(f64::from)) * scale);
                let at = geometry.len();
                geometry.push((p, bounds(p)));
                if vs.iter().all(|v| same_colour(v.colour, floor_colour)) {
                    selected.push(at);
                }
            }
            ensure!(
                geometry.len() <= 12000 && selected.len() <= 256,
                "bounded actual cabin floor preparation"
            );
            // Connected boxes are taken from the actual float32 vertices. The
            // floor colour belongs to the authored floor boxes, not benches.
            let mut groups: Vec<Vec<usize>> = Vec::new();
            for i in selected {
                let mut joined = vec![i];
                let mut k = 0;
                while k < groups.len() {
                    if groups[k].iter().any(|a| {
                        joined
                            .iter()
                            .any(|b| geometry[*a].0.iter().any(|x| geometry[*b].0.contains(x)))
                    }) {
                        joined.extend(groups.remove(k));
                        k = 0;
                    } else {
                        k += 1;
                    }
                }
                groups.push(joined);
            }
            for group in groups {
                let mut points = Vec::with_capacity(4);
                for i in &group {
                    let t = geometry[*i].0;
                    let normal = (t[1] - t[0]).cross(t[2] - t[0]).normalize();
                    if normal.y < 0.7 {
                        continue;
                    }
                    for p in t {
                        if !points.contains(&p) {
                            points.push(p);
                        }
                    }
                }
                if points.len() != 4 {
                    continue;
                }
                let centre = points.iter().copied().sum::<DVec3>() / 4.;
                points.sort_by(|a, b| {
                    (a.z - centre.z)
                        .atan2(a.x - centre.x)
                        .total_cmp(&(b.z - centre.z).atan2(b.x - centre.x))
                });
                let corners: [DVec3; 4] = points.try_into().unwrap();
                if [-RADIUS, 0., RADIUS].into_iter().any(|dx| {
                    [-RADIUS, 0., RADIUS]
                        .into_iter()
                        .any(|dz| height(corners, centre.x + dx, centre.z + dz).is_none())
                }) {
                    continue;
                }
                ensure!(
                    cars[car.source.id].len() < MAX_FLOORS,
                    "actual cabin floor count"
                );
                // Pitch preserves local z, so these exact triangles are the
                // only ones that can enter this standing footprint at any grade.
                let obstacles = geometry
                    .iter()
                    .enumerate()
                    .filter(|(i, g)| {
                        !group.contains(i)
                            && g.1[1][2] >= centre.z - RADIUS
                            && g.1[0][2] <= centre.z + RADIUS
                    })
                    .map(|(_, g)| g.0)
                    .collect();
                cars[car.source.id].push(Floor {
                    corners,
                    centre,
                    obstacles,
                });
            }
            cars[car.source.id].sort_by(|a, b| {
                (a.centre.x * a.centre.x + a.centre.z * a.centre.z)
                    .total_cmp(&(b.centre.x * b.centre.x + b.centre.z * b.centre.z))
            });
            ensure!(
                !cars[car.source.id].is_empty(),
                "actual Source cabin floor absent"
            );
        }
        Ok(Self { cars })
    }
    pub(super) fn bytes(&self) -> usize {
        self.cars
            .iter()
            .map(|c| {
                c.capacity() * size_of::<Floor>()
                    + c.iter()
                        .map(|f| f.obstacles.capacity() * size_of::<[DVec3; 3]>())
                        .sum::<usize>()
            })
            .sum()
    }
}
impl Prepared {
    /// Actual hotel underframe transform, shared by drawing and rigid proxy.
    pub fn frame_matrix(&self,id:usize,pose:&sop_core::funicular::Pose)->Option<glam::DMat4>{
        self.metadata.cars.get(id)?.frame?;
        Some(glam::DMat4::from_translation(DVec3::new(pose.point[0],pose.height,-pose.point[1]))
            *glam::DMat4::from_rotation_y(pose.heading)
            *glam::DMat4::from_translation(DVec3::new(0.,0.25,0.))
            *glam::DMat4::from_rotation_z(pose.slope.atan()))
    }
    /// Conservative simple/close union from the authentic bank. Body scale is
    /// baked into shape coordinates; Rapier receives an actual unit rigid pose.
    pub fn rigid_part(&self,id:usize,part:usize,pose:&sop_core::funicular::Pose)->Result<(glam::DMat4,[f64;3],[f64;3])>{
        let c=self.metadata.cars.get(id).context("actual funicular car")?;
        ensure!(part==0||part==1&&c.frame.is_some(),"actual funicular part");
        let (lo,hi,scale,model)=if part==0{
            let a=&self.metadata.pages[c.simple].bounds;let b=&self.metadata.pages[c.close].bounds;
            (DVec3::from_array(a[0]).min(DVec3::from_array(b[0])),DVec3::from_array(a[1]).max(DVec3::from_array(b[1])),DVec3::from_array(c.body_scale),self.body_matrix(id,pose))
        }else{
            let b=&self.metadata.pages[c.frame.unwrap()].bounds;
            (DVec3::from_array(b[0]),DVec3::from_array(b[1]),DVec3::ONE,self.frame_matrix(id,pose).unwrap())
        };
        let half=(hi-lo)*scale*0.5;let offset=(hi+lo)*scale*0.5;let(_,q,t)=model.to_scale_rotation_translation();
        ensure!(half.is_finite()&&half.min_element()>0.&&half.max_element()<=10.&&offset.is_finite()&&offset.abs().max_element()<=10.&&q.is_finite()&&t.is_finite(),"actual funicular primitive bound");
        Ok((glam::DMat4::from_rotation_translation(q,t),half.to_array(),offset.to_array()))
    }
    pub fn body_matrix(&self, id: usize, pose: &sop_core::funicular::Pose) -> glam::DMat4 {
        let car = &self.metadata.cars[id];
        let root =
            glam::DMat4::from_translation(DVec3::new(pose.point[0], pose.height, -pose.point[1]))
                * glam::DMat4::from_rotation_y(pose.heading);
        root * if car.frame.is_some() {
            glam::DMat4::from_scale(DVec3::from_array(car.body_scale))
        } else {
            glam::DMat4::from_rotation_z(pose.slope.atan())
        }
    }
    /// Actual cabin triangles must leave the entire upright Walker volume empty.
    pub fn standing(
        &self,
        id: usize,
        pose: &sop_core::funicular::Pose,
        chosen: Option<usize>,
    ) -> Option<Standing> {
        self.standing_shifted(id,pose,chosen,[0.,0.])
    }
    fn standing_shifted(&self,id:usize,pose:&sop_core::funicular::Pose,chosen:Option<usize>,shift:[f64;2])->Option<Standing>{
        if !pose.visible
            || !pose.height.is_finite()
            || !pose.slope.is_finite()
            || !pose.heading.is_finite()
            || !pose.point.into_iter().all(f64::is_finite)
        {
            return None;
        }
        let angle = if self.metadata.cars.get(id)?.frame.is_some() {
            0.
        } else {
            pose.slope.atan()
        };
        let (s, c) = angle.sin_cos();
        for (index, f) in self.floors.cars.get(id)?.iter().enumerate() {
            if chosen.is_some_and(|v| v != index) {
                continue;
            }
            let q = f.corners.map(|p| pitch(p, s, c));
            let centre = pitch(f.centre, s, c)+DVec3::new(shift[0],0.,shift[1]);
            let mut floor = f64::NEG_INFINITY;
            let mut valid = true;
            for dx in [-RADIUS, 0., RADIUS] {
                for dz in [-RADIUS, 0., RADIUS] {
                    if let Some(h) = height(q, centre.x + dx, centre.z + dz) {
                        floor = floor.max(h);
                    } else {
                        valid = false;
                    }
                }
            }
            if !valid || !floor.is_finite() {
                continue;
            }
            let mut roof = f64::INFINITY;
            for t in &f.obstacles {
                let Some([lo, hi]) = interval(t.map(|v| pitch(v, s, c)), centre.x, centre.z) else {
                    continue;
                };
                if lo >= floor {
                    roof = roof.min(lo);
                }
                if hi > floor + 1e-5 && lo < floor + STANDING_HEIGHT {
                    valid = false;
                    break;
                }
            }
            if !valid || !roof.is_finite() {
                continue;
            }
            let (hs, hc) = pose.heading.sin_cos();
            let global = |v: DVec3| {
                [
                    pose.point[0] + hc * v.x + hs * v.z,
                    pose.height + v.y,
                    -pose.point[1] - hs * v.x + hc * v.z,
                ]
            };
            let p = global(DVec3::new(centre.x, floor, centre.z));
            return Some(Standing {
                floor: index,
                shift,
                point: [p[0], -p[2]],
                height: p[1],
                headroom: roof - floor,
                corners: q.map(global),
            });
        }
        None
    }
    /// Keep a valid attachment fixed in the cabin. If the real prepared world
    /// obstructs it, choose the nearest tested point INSIDE an authentic floor
    /// quad, with full actual body/roof/terrain clearance. No height is lifted.
    pub fn standing_clear(&self,id:usize,pose:&sop_core::funicular::Pose,previous:Option<Standing>,world:&impl sop_core::play::Ground)->Option<Standing>{
        let clear=|f:Standing|{
            for dx in[-RADIUS,0.,RADIUS]{for dy in[-RADIUS,0.,RADIUS]{
                let x=f.point[0]+dx;let y=f.point[1]+dy;if !world.ready(x,y){return false;}
                let terrain=world.terrain_height(x,y);let roof=world.rooftop_at(x,y);
                if !terrain.is_finite()||terrain>f.height+1e-5||roof>f.height+1e-5&&roof<f.height+STANDING_HEIGHT{return false;}
                let mut valid=true;world.each_level(x,y,&mut|_,h|{valid&=!(h>f.height+1e-5&&h<f.height+STANDING_HEIGHT);});if !valid{return false;}
            }}true
        };
        let preferred=previous.and_then(|f|self.standing_shifted(id,pose,Some(f.floor),f.shift)).or_else(||self.standing(id,pose,None));
        if let Some(f)=preferred&&clear(f){return Some(f);}
        let angle=if self.metadata.cars.get(id)?.frame.is_some(){0.}else{pose.slope.atan()};let(s,c)=angle.sin_cos();
        let desired=previous.and_then(|f|self.floors.cars.get(id)?.get(f.floor).map(|p|pitch(p.centre,s,c)+DVec3::new(f.shift[0],0.,f.shift[1]))).unwrap_or(DVec3::ZERO);
        let mut best:Option<(f64,Standing)>=None;
        for(index,f)in self.floors.cars.get(id)?.iter().enumerate(){
            let q=f.corners.map(|p|pitch(p,s,c));let centre=pitch(f.centre,s,c);
            let lo=q.iter().copied().fold(DVec3::splat(f64::INFINITY),DVec3::min)+DVec3::new(RADIUS,0.,RADIUS);
            let hi=q.iter().copied().fold(DVec3::splat(f64::NEG_INFINITY),DVec3::max)-DVec3::new(RADIUS,0.,RADIUS);
            if lo.x>hi.x||lo.z>hi.z{continue;}
            let target=DVec3::new(desired.x.clamp(lo.x,hi.x),0.,desired.z.clamp(lo.z,hi.z));
            let mut accept=|p:DVec3|{let distance=(p.x-desired.x).powi(2)+(p.z-desired.z).powi(2);if best.is_some_and(|(d,_)|d<=distance){return;}
                if let Some(point)=self.standing_shifted(id,pose,Some(index),[p.x-centre.x,p.z-centre.z])&&clear(point){best=Some((distance,point));}
            };
            accept(target);
            // Bounded allocation-free search over the real inset quad. Every
            // candidate still runs exact floor/bench/roof volume clipping.
            for x in 0..=8{for z in 0..=6{accept(DVec3::new(lo.x+(hi.x-lo.x)*f64::from(x)/8.,0.,lo.z+(hi.z-lo.z)*f64::from(z)/6.));}}
        }
        best.map(|(_,f)|f)
    }
}
