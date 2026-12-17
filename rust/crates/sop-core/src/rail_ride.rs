//! Source metro.ts RailProfile and railTrain.ts bogie sampling.
use crate::{
    metro_trip::{Error, Line, Network, Picture},
    network::GraphMemory,
    play::Ground,
    support::Support,
};
pub const TUNNELS: usize = 4;
pub const CAR: f64 = 26.4;
const BOGIE: f64 = 9.5;
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub position: [f64; 3],
    pub angle: f64,
    pub pitch: f64,
    pub open: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub portals: [[f64; 2]; TUNNELS],
    pub height: f64,
    pub deep: bool,
    pub cars: [Option<Pose>; 3],
}
struct Profile {
    samples: Vec<f32>,
    last: Option<usize>,
    probe: Support,
    portals: [Option<[f64; 2]>; TUNNELS],
}
pub struct Ride {
    profiles: Vec<Option<Profile>>,
    height: Option<f64>,
    pub view: Option<View>,
    _memory: GraphMemory,
}
impl Ride {
    // Source clears the portal easing map at departure. The profile's
    // raw heights and probe belong to the line and survive a change of trip.
    pub(crate) fn reset_trip(&mut self) {
        self.height = None;
        self.view = None;
        for profile in self.profiles.iter_mut().flatten() {
            profile.portals = [None; TUNNELS];
        }
    }
    pub fn retained_bytes(&self) -> usize {
        self.profiles.capacity() * size_of::<Option<Profile>>()
            + self
                .profiles
                .iter()
                .flatten()
                .map(|p| p.samples.capacity() * 4)
                .sum::<usize>()
    }
    pub fn new(net: &Network) -> Result<Self, Error> {
        let count = |line: &Line| (line.track.length() / 4.).ceil() as usize + 1;
        let samples = net
            .lines()
            .iter()
            .filter(|l| l.rail.is_some())
            .map(count)
            .sum::<usize>();
        if samples > 1_000_000 {
            return Err(Error::Limit("rail height samples"));
        }
        let memory = net
            .budget()
            .reserve_memory(samples * 4 + net.lines().len() * size_of::<Option<Profile>>())?;
        let mut profiles = Vec::new();
        profiles
            .try_reserve_exact(net.lines().len())
            .map_err(|_| Error::Limit("rail profiles"))?;
        for l in net.lines() {
            profiles.push(if l.rail.is_some() {
                let mut raw = Vec::new();
                raw.try_reserve_exact(count(l))
                    .map_err(|_| Error::Limit("rail profile"))?;
                raw.resize(count(l), f32::NAN);
                Some(Profile {
                    samples: raw,
                    last: None,
                    probe: Support::default(),
                    portals: [None; TUNNELS],
                })
            } else {
                None
            });
        }
        Ok(Self {
            profiles,
            height: None,
            view: None,
            _memory: memory,
        })
    }
    pub fn sample(
        &mut self,
        line: &Line,
        p: Picture,
        world: &impl Ground,
        ground: f64,
        dt: f64,
    ) -> Result<(), Error> {
        let height = self.height.get_or_insert(ground);
        let Some(profile) = &mut self.profiles[p.line] else {
            self.view = None;
            return Ok(());
        };
        let tunnels = &line.rail.as_ref().unwrap().tunnels;
        let probe_id = |d: f64| ((d / 4. + 0.5).floor() as usize).min(profile.samples.len() - 1);
        let mut i = probe_id(p.distance - p.direction * 270.);
        let end = probe_id(p.distance + p.direction * 1600.);
        let step = p.direction as isize;
        loop {
            let d = i as f64 * 4.;
            if profile.samples[i].is_finite() {
                profile.last = Some(i);
            } else {
                let point = line.track.point(d, 0.)?;
                if !world.ready(point.x, point.y)
                    || tunnels.iter().any(|&[a, b]| d >= a - 30. && d <= b + 30.)
                {
                    profile.last = None;
                } else {
                    // RailProfile.last starts at -1, adjacent to the
                    // first forward sample even after a gap.
                    let adjacent = profile.last.map_or(-1, |k| k as isize) == i as isize - step;
                    if !adjacent {
                        profile.probe.level = None;
                    }
                    let n = if adjacent { 2 } else { 10 };
                    for j in (0..n).rev() {
                        let q = line.track.point(d - j as f64 * 2. * p.direction, 0.)?;
                        profile.probe.track(world, q.x, q.y);
                    }
                    if let Some(z) = profile.probe.height.filter(|h| h.is_finite()) {
                        profile.samples[i] = z as f32;
                        profile.last = Some(i);
                    } else {
                        profile.last = None;
                    }
                }
            }
            if i == end {
                break;
            }
            i = i.wrapping_add_signed(step);
        }
        let sampled = |d: f64| {
            let centre = (d / 4. + 0.5).floor() as isize;
            let mut best = f64::NEG_INFINITY;
            for k in (centre - 15).max(0)..=(centre + 15).min(profile.samples.len() as isize - 1) {
                let z = profile.samples[k as usize];
                if z.is_finite() {
                    best = best.max(f64::from(z) - 0.035 * (k as f64 * 4. - d).abs());
                }
            }
            best.is_finite().then_some(best)
        };
        let mut portals = [[0.; 2]; TUNNELS];
        for (k, &[a, b]) in tunnels.iter().enumerate() {
            let right = sampled(b + 30.);
            let left = sampled(a - 30.).or(right).unwrap_or(*height);
            let want = [left, right.unwrap_or(left)];
            let old = profile.portals[k].unwrap_or(want);
            portals[k] = std::array::from_fn(|j| old[j] + (want[j] - old[j]).clamp(-0.1, 0.1));
            profile.portals[k] = Some(portals[k]);
        }
        let at = |d: f64| {
            for (k, &[a, b]) in tunnels.iter().enumerate() {
                if d >= a - 30. && d <= b + 30. {
                    let [ha, hb] = portals[k];
                    return Some(ha + (hb - ha) * (d - a + 30.) / (b - a + 60.));
                }
            }
            sampled(d)
        };
        let deep = |d: f64| tunnels.iter().any(|&[a, b]| d >= a && d <= b);
        if let Some(z) = at(p.distance) {
            *height += (z - *height) * (dt * 4.).min(1.);
        }
        let mut cars = [None; 3];
        if let Some(d) = p.train {
            for (k, car) in cars.iter_mut().enumerate() {
                let mid = d + p.direction * CAR * (1. - k as f64);
                let front = mid + p.direction * BOGIE;
                let rear = mid - p.direction * BOGIE;
                let (Some(hf), Some(hb)) = (at(front), at(rear)) else {
                    continue;
                };
                let c = line.track.point(mid, 0.)?;
                let f = line.track.point(front, 0.)?;
                let b = line.track.point(rear, 0.)?;
                *car = Some(Pose {
                    position: [c.x, (hf + hb) * 0.5, -c.y],
                    angle: (f.y - b.y).atan2(f.x - b.x),
                    pitch: (hf - hb).atan2(2. * BOGIE),
                    open: !deep(mid),
                });
            }
        }
        self.view = Some(View {
            portals,
            height: *height,
            deep: deep(p.distance),
            cars,
        });
        Ok(())
    }
}
