//! Source lamps.ts tram cabin/head/tail pools and front markers. Pure picture
//! consumer; no actor placement, motion, clock, random or support mutation.
use anyhow::{Result, ensure};
use sop_core::trams::{MAX_TRAMS, Part, SECTION, TramId};
use sop_render::{
    street_lamps::{Glow, Pool},
    tram_service::LightPicture,
};
use std::mem::size_of;
const MAX_POOLS: usize = 5 * MAX_TRAMS;
const MAX_GLOWS: usize = 2 * MAX_TRAMS;
#[derive(Clone, Copy)]
pub struct Body {
    pub id: TramId,
    pub parts: [Part; 3],
    pub ground: [f64; 3],
    /// Exact terrainAt at each cabin point and actual front/rear pool origins.
    pub below: [f64; 5],
    pub picture: LightPicture,
}
impl Body {
    pub fn pool_origins(&self) -> [[f64; 2]; 5] {
        let front = self.parts[2];
        let back = self.parts[0];
        let f = self.picture.fitted.map_or(
            [
                front.x + front.angle.cos() * SECTION / 2.,
                front.y + front.angle.sin() * SECTION / 2.,
            ],
            |f| {
                [
                    (f.lenses[0][0] + f.lenses[1][0]) / 2.,
                    -(f.lenses[0][2] + f.lenses[1][2]) / 2.,
                ]
            },
        );
        [
            [self.parts[0].x, self.parts[0].y],
            [self.parts[1].x, self.parts[1].y],
            [front.x, front.y],
            f,
            [
                back.x - back.angle.cos() * SECTION / 2.,
                back.y - back.angle.sin() * SECTION / 2.,
            ],
        ]
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub bodies: usize,
    pub active: usize,
    pub pending: usize,
    pub fitted: usize,
    pub cabin_pools: usize,
    pub pools: usize,
    pub glows: usize,
    pub high: usize,
    pub clipped_pools: usize,
    pub clipped_glows: usize,
    pub cpu_bytes: usize,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Sample {
    pub distance: f64,
    pub id: TramId,
    pub parts: [Part; 3],
    pub ground: [f64; 3],
    pub picture: LightPicture,
    pub pool_origins: [[f64; 2]; 5],
}
#[derive(Default)]
pub struct State {
    pub shadow_level:u8,
    colours: [[f32; 3]; 3],
    ids: Vec<u64>,
    pub pools: Vec<Pool>,
    pub glows: Vec<Glow>,
    samples: [Option<Sample>; 8],
    pub status: Status,
    limits: [usize; 2],
    view: [f64; 3],
    on: bool,
}
fn reserve<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)?;
    ensure!(v.capacity() == n, "tram light exact retained capacity");
    Ok(v)
}
impl State {
    pub fn new(requested: bool) -> Result<Self> {
        if !requested {
            return Ok(Self::default());
        }
        let [head, tail] = sop_world::models::headlights::colours();
        let mut s = Self {
            colours: [head, tail, sop_world::models::headlights::cabin_colour()],
            ids: reserve(MAX_TRAMS)?,
            pools: reserve(MAX_POOLS)?,
            glows: reserve(MAX_GLOWS)?,
            ..Self::default()
        };
        s.status.cpu_bytes = size_of::<Self>()
            + s.ids.capacity() * 8
            + s.pools.capacity() * 48
            + s.glows.capacity() * 32;
        ensure!(
            s.status.cpu_bytes <= 256 * 1024,
            "bounded complete tram light CPU kit"
        );
        Ok(s)
    }
    pub fn begin(&mut self, on: f64, view: [f64; 3], used: [usize; 2]) -> Result<()> {
        ensure!(
            on.is_finite()
                && (0. ..=1.).contains(&on)
                && view.into_iter().all(f64::is_finite)
                && view[2] >= 0.
                && used[0] <= 6000
                && used[1] <= 8000,
            "tram actual light base frame"
        );
        let bytes = self.status.cpu_bytes;
        self.status = Status {
            cpu_bytes: bytes,
            ..Status::default()
        };
        self.ids.clear();
        self.pools.clear();
        self.glows.clear();
        self.samples = [None; 8];
        self.limits = [
            (6000 - used[0]).min(MAX_POOLS),
            (8000 - used[1]).min(MAX_GLOWS),
        ];
        self.view = view;
        self.on = on > 0.005;
        Ok(())
    }
    pub fn pending(&mut self) {
        self.status.pending += 1;
    }
    pub fn samples(&self) -> [Option<Sample>; 8] {
        self.samples
    }
    pub fn push(&mut self,b:Body)->Result<()>{self.push_with_light_fx(b,&mut |_|Ok(()))}
    pub(crate) fn push_with_light_fx(&mut self, b: Body,emit:&mut impl FnMut(sop_render::light_fx::Emitter)->Result<()>) -> Result<()> {
        ensure!(
            self.ids.len() < MAX_TRAMS && self.ids.len() < self.ids.capacity(),
            "tram light actor cap"
        );
        ensure!(
            !self.ids.contains(&b.id.0),
            "duplicate actual tram light owner"
        );
        ensure!(
            b.parts
                .into_iter()
                .flat_map(|p| [p.x, p.y, p.angle])
                .chain(b.ground)
                .chain(b.below)
                .all(f64::is_finite),
            "finite actual tram parts/support"
        );
        ensure!(
            b.picture.fitted.is_none_or(
                |f| f.heading.is_finite() && f.lenses.into_iter().flatten().all(f64::is_finite)
            ),
            "finite actual fitted tram lamps"
        );
        let origins = b.pool_origins();
        ensure!(
            origins.into_iter().flatten().all(f64::is_finite),
            "actual tram pool origins"
        );
        self.ids.push(b.id.0);
        let distance = (b.parts[1].x - self.view[0]).hypot(b.parts[1].y - self.view[1]);
        if let Some(i) = self
            .samples
            .iter()
            .position(|p| p.is_none_or(|p| distance < p.distance))
        {
            for j in (i + 1..8).rev() {
                self.samples[j] = self.samples[j - 1];
            }
            self.samples[i] = Some(Sample {
                distance,
                id: b.id,
                parts: b.parts,
                ground: b.ground,
                picture: b.picture,
                pool_origins: origins,
            });
        }
        self.status.bodies += 1;
        if !self.on {
            return Ok(());
        }
        self.status.active += 1;
        self.status.fitted += usize::from(b.picture.fitted.is_some());
        let [head, tail, cabin] = self.colours;
        for (i, p) in b.parts.iter().enumerate() {
            if (p.x - self.view[0]).abs() > self.view[2] + 30.
                || (p.y - self.view[1]).abs() > self.view[2] + 30.
            {
                continue;
            }
            if self.pool(
                origins[i],
                b.ground[i],
                b.below[i],
                0.,
                [0., 1.],
                [6., 6.],
                cabin,
                0.3,
            ) {
                self.status.cabin_pools += 1;
            }
        }
        let f = b.parts[2];
        let angle = b.picture.fitted.map_or(f.angle, |p| p.heading);
        let switches=b.picture.switches.unwrap_or(2);
        let dipped=switches&3==2;
        let high=switches&4!=0;
        let front_added=dipped && self.pool(
            origins[3],
            b.ground[2],
            b.below[3],
            1.,
            [angle.cos(), angle.sin()],
            if high {[Pool::TRAM_REACH,6.]}else{[28., 5.]},
            head,
            if high {2.35}else{1.8},
        );
        if front_added&&self.shadow_level==3{self.pools.last_mut().unwrap().colour[3]=b.picture.fitted.map_or(0.9,|p|((p.lenses[0][1]+p.lenses[1][1])*0.5-b.ground[2])as f32);}
        if switches&3!=0 {self.pool(
            origins[4],
            b.ground[0],
            b.below[4],
            0.,
            [0., 1.],
            [2.6, 2.6],
            tail,
            if switches&8!=0 {1.6}else{0.5},
        );}
        // Source emits left then right BEFORE each glow-cap break. Reuse
        // the actual fitted lenses from this same accepted tram publication.
        if dipped {
        let reach=if high {f64::from(Pool::TRAM_REACH)}else{18.};
        for(step,(i,side))in [(1usize,-1.),(0,1.)].into_iter().enumerate(){
            let at=b.picture.fitted.map_or([f.x+f.angle.cos()*(SECTION/2.+0.1)-f.angle.sin()*side*0.9,b.ground[2]+0.9,-(f.y+f.angle.sin()*(SECTION/2.+0.1)+f.angle.cos()*side*0.9)],|p|p.lenses[i]);
            emit(sop_render::light_fx::Emitter{at:[at[0],-at[2],at[1]],direction:[angle.cos(),angle.sin()],length:reach,width:2.,colour:[head[0],head[1],head[2],1.],dip:if high{0.01}else{0.04},reach,owner:b.id.0})?;
            if self.glows.len()+step>=self.limits[1]{break;}
        }
        }
        for (i, side) in [1., -1.].into_iter().enumerate() {
            let flashing=switches&(64 | if i==0 {32}else{16})!=0;
            if switches&3==0 && !flashing {continue;}
            if self.glows.len() >= self.limits[1] {
                self.status.clipped_glows += 1;
                continue;
            }
            let at = b.picture.fitted.map_or(
                [
                    f.x + f.angle.cos() * (SECTION / 2. + 0.1) - f.angle.sin() * side * 0.9,
                    b.ground[2] + 0.9,
                    -(f.y + f.angle.sin() * (SECTION / 2. + 0.1) + f.angle.cos() * side * 0.9),
                ],
                |p| p.lenses[i],
            );
            ensure!(
                at.into_iter().all(f64::is_finite),
                "actual tram lens origin"
            );
            self.glows.push(Glow {
                at: [at[0] as f32, at[1] as f32, at[2] as f32, 1.],
                colour: if flashing {[1.,0.27,0.01,0.]}else{
                    let intensity=if high {1.2}else if dipped {0.8}else{0.23};
                    [head[0]*intensity,head[1]*intensity,head[2]*intensity,0.]
                },
            });
        }
        self.status.pools = self.pools.len();
        self.status.glows = self.glows.len();
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn pool(
        &mut self,
        at: [f64; 2],
        z: f64,
        below: f64,
        beam: f32,
        dir: [f64; 2],
        shape: [f32; 2],
        c: [f32; 3],
        intensity: f32,
    ) -> bool {
        if self.pools.len() >= self.limits[0] {
            self.status.clipped_pools += 1;
            return false;
        }
        let high = z - below > 4.;
        self.pools.push(Pool {
            at: [
                at[0] as f32,
                -at[1] as f32,
                z as f32,
                beam + if high { 2. } else { 0. },
            ],
            shape: [dir[0] as f32, -dir[1] as f32, shape[0], shape[1]],
            colour: [c[0] * intensity, c[1] * intensity, c[2] * intensity, 0.],
        });
        self.status.high += usize::from(high);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn body() -> Body {
        Body {
            id: TramId(7),
            parts: std::array::from_fn(|i| Part {
                x: i as f64 * sop_core::trams::STEP,
                y: 0.,
                angle: 0.,
            }),
            ground: [2.; 3],
            below: [2.; 5],
            picture: LightPicture {
                sequence: 1,
                kind: 0,
                fitted: None,
                switches: None,
            },
        }
    }
    #[test]
    fn driver_can_cut_the_beam_or_select_markers_and_high_beam() {
        let mut s=State::new(true).unwrap();
        for (bits,pools,glows,throw) in [(0,3,0,0.),(16,3,1,0.),(64,3,2,0.),(1,4,2,0.),(2,5,2,28.),(6,5,2,32.)]{
            let mut b=body();
            b.picture.switches=Some(bits);
            s.begin(1.,[0.,0.,100.],[0,0]).unwrap();
            s.push(b).unwrap();
            assert_eq!((s.status.pools,s.status.glows),(pools,glows));
            assert!(s.pools.iter().all(Pool::valid_tram_light));
            if throw>0. {assert_eq!(s.pools[3].shape[2],throw);}
            if bits==6 {
                // Both the latching high beam and the momentary flash
                // used to emit 42 m pools rejected at night on upload.
                let mut invalid=s.pools[3];
                invalid.shape[2]=42.;
                assert!(!invalid.valid_tram_light());
            }
        }
    }
    #[test]
    fn actual_core_parts_keep_source_fallback_fitted_and_night_rules() {
        let mut s = State::new(true).unwrap();
        let mut b = body();
        s.begin(1., [0., 0., 100.], [0, 0]).unwrap();
        s.push(b).unwrap();
        assert_eq!(
            (s.status.pools, s.status.glows, s.status.cabin_pools),
            (5, 2, 3)
        );
        assert_eq!(s.pools[3].shape, [1., 0., 28., 5.]);
        assert_eq!(s.pools[4].shape, [0., -1., 2.6, 2.6]);
        assert!((f64::from(s.pools[3].at[0]) - (b.parts[2].x + SECTION / 2.)).abs() < 1e-5);
        assert_eq!(
            s.pools[3].colour[3], 0.,
            "Source shadow-zero has no invented light-height shadow input"
        );
        b.picture.fitted = Some(sop_render::tram_service::FittedLight {
            lenses: [[30., 3., 1.], [30., 3., -1.]],
            heading: 0.5,
        });
        s.begin(1., [0., 0., 100.], [0, 0]).unwrap();
        s.push(b).unwrap();
        assert_eq!(s.pools[3].at[0], 30.);
        assert_eq!(&s.glows[0].at[..3], &[30., 3., 1.]);
        assert_eq!(s.status.fitted, 1);
        s.begin(0.005, [0., 0., 100.], [0, 0]).unwrap();
        s.push(b).unwrap();
        assert_eq!(
            (
                s.status.bodies,
                s.status.active,
                s.pools.len(),
                s.glows.len()
            ),
            (1, 0, 0, 0)
        );
        b.picture.fitted.as_mut().unwrap().heading = f64::NAN;
        s.begin(1., [0., 0., 100.], [0, 0]).unwrap();
        assert!(s.push(b).is_err());
        assert!(s.pools.is_empty());
    }
    #[test]
    fn source_cabin_view_and_combined_capacity_preserve_retained_buffers() {
        let mut s = State::new(true).unwrap();
        let mut b = body();
        let capacity = (
            s.ids.capacity(),
            s.pools.capacity(),
            s.glows.capacity(),
            s.status.cpu_bytes,
        );
        b.ground = [8.; 3];
        s.begin(1., [70., 0., 0.], [0, 0]).unwrap();
        s.push(b).unwrap();
        assert_eq!(
            (s.status.pools, s.status.cabin_pools, s.status.high),
            (2, 0, 2)
        );
        for _ in 0..16 {
            s.begin(1., [0., 0., 100.], [5998, 7999]).unwrap();
            s.push(b).unwrap();
            assert_eq!(
                (
                    s.status.pools,
                    s.status.glows,
                    s.status.clipped_pools,
                    s.status.clipped_glows
                ),
                (2, 1, 3, 1)
            );
            let old: Vec<_> = s.pools.iter().map(|p| [p.at, p.shape, p.colour]).collect();
            assert!(s.push(b).is_err());
            assert_eq!(
                old,
                s.pools
                    .iter()
                    .map(|p| [p.at, p.shape, p.colour])
                    .collect::<Vec<_>>()
            );
        }
        assert_eq!(
            (
                s.ids.capacity(),
                s.pools.capacity(),
                s.glows.capacity(),
                s.status.cpu_bytes
            ),
            capacity
        );
        s.begin(1.,[0.,0.,100.],[0,8000]).unwrap();let mut emitters=Vec::new();s.push_with_light_fx(b,&mut|e|{emitters.push(e);Ok(())}).unwrap();assert_eq!(emitters.len(),1,"Source emits before its first full-glow break");assert_eq!(emitters[0].owner,b.id.0);assert_eq!(emitters[0].at[2],8.9);
        assert!(s.status.cpu_bytes <= 256 * 1024);
        eprintln!(
            "complete442-tram light CPU={} poolCap={} glowCap={}",
            s.status.cpu_bytes,
            s.pools.capacity(),
            s.glows.capacity()
        );
    }
}
