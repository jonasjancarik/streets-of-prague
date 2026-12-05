//! Source RiverBanks station selection: canonical38 map-specific observations.
use anyhow::{Result, ensure};
use std::sync::{Arc, Weak};
#[derive(Default)]
pub struct State {
    map: Weak<sop_world::MapIndex>,
    stations: Vec<[f64; 4]>,
    last: Option<[f64; 2]>,
    selected: usize,
    pub last_control: [f64; 4],
}
impl State {
    pub fn frame(
        &mut self,
        index: &Arc<sop_world::MapIndex>,
        eye: [f64; 3],
        street: bool,
        bare: f64,
        cut: Option<[f32; 4]>,
    ) -> Result<sop_render::mapped_water::Input> {
        ensure!(
            eye.into_iter().all(f64::is_finite) && bare.is_finite() && (0. ..=1.).contains(&bare),
            "water actual camera/season"
        );
        if !self.map.ptr_eq(&Arc::downgrade(index)) {
            let raw: Vec<[f64; 3]> =
                serde_json::from_str(include_str!("../../../../src/riverBankStations.json"))?;
            ensure!(raw.len() == 38, "canonical Source bank station count");
            let enabled = index
                .bbox_wgs84
                .is_some_and(|[w, s, e, n]| !(e < 14.32 || w > 14.52 || n < 50.02 || s > 50.15));
            if !enabled {
                self.map = Arc::downgrade(index);
                self.stations.clear();
                self.last = None;
                self.selected = 0;
                self.last_control = [0., 0., f64::from(street), bare];
                return sop_render::mapped_water::Input::from_source(
                    index,
                    self.last_control,
                    [0.; 4],
                    [0.; 4],
                    cut,
                );
            }
            let projection = index.projection()?;
            let mut stations = Vec::new();
            stations.try_reserve_exact(38)?;
            for (i, [lon, lat, h]) in raw.into_iter().enumerate().filter(|_| enabled) {
                let [x, y] = projection.to_local(lon, lat)?;
                stations.push([x, h + 180. - index.reference() + 0.35, -y, i as f64]);
            }
            self.stations = stations;
            self.map = Arc::downgrade(index);
            self.last = None;
            self.selected = 0;
        }
        if self.stations.is_empty() {
            self.last_control = [0., 0., f64::from(street), bare];
            return sop_render::mapped_water::Input::from_source(
                index,
                self.last_control,
                [0.; 4],
                [0.; 4],
                cut,
            );
        }
        let p = [eye[0], eye[2]];
        if street
            && self
                .last
                .is_none_or(|last| (p[0] - last[0]).powi(2) + (p[1] - last[1]).powi(2) > 36.)
        {
            self.last = Some(p);
            let mut best = f64::INFINITY;
            for (i, pair) in self.stations.windows(2).enumerate() {
                let (t, d) = fraction(p, pair[0], pair[1]);
                let _ = t;
                if d < best {
                    best = d;
                    self.selected = i;
                }
            }
        }
        let a = self.stations[self.selected];
        let b = self.stations[self.selected + 1];
        let (t, d) = fraction(p, a, b);
        let fade = if street {
            1. - ramp(145. * 145., 230. * 230., d)
        } else {
            0.
        };
        self.last_control = [fade, t, f64::from(street), bare];
        sop_render::mapped_water::Input::from_source(index, self.last_control, a, b, cut)
    }
    /// main.ts riverLevel inputs from this frame's selection (riverReflection.ts
    /// a.y, b.y, mix, strength): None without stations.
    pub fn river_bank(&self) -> Option<[f64; 4]> {
        let a = self.stations.get(self.selected)?;
        let b = self.stations.get(self.selected + 1)?;
        Some([a[1], b[1], self.last_control[1], self.last_control[0]])
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.stations.capacity() * 32
    }
}
fn fraction(p: [f64; 2], a: [f64; 4], b: [f64; 4]) -> (f64, f64) {
    let dx = b[0] - a[0];
    let dz = b[2] - a[2];
    let d2 = dx * dx + dz * dz;
    let t =
        (((p[0] - a[0]) * dx + (p[1] - a[2]) * dz) / if d2 == 0. { 1. } else { d2 }).clamp(0., 1.);
    (
        t,
        (p[0] - a[0] - t * dx).powi(2) + (p[1] - a[2] - t * dz).powi(2),
    )
}
fn ramp(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
