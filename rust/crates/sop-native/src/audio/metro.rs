//! What is heard in the metro: trains in the tunnels long before they are seen, the
//! car's own noise, doors, escalators, steps, and the room around them. Everything is
//! made here from noise and tones, so there is no recording to license. The callback
//! never allocates, locks or waits.
use sop_app::sound::Gate;
use std::sync::{Arc, atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::*}};

const RATE: f32 = 44_100.;
pub const TRAINS: usize = 4;
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Train {
    /// Metres from the ear, and -1 left to 1 right.
    pub far: f32,
    pub pan: f32,
    /// Metres a second; the motors sing while it changes.
    pub speed: f32,
    pub pull: f32,
    pub gain: f32,
}
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Frame {
    /// 0 in the street, 1 where nothing of it is heard.
    pub cover: f32,
    /// Seconds a sound takes to die away, and how much of it the room returns.
    pub ring: f32,
    pub wet: f32,
    /// How bright the room is: tiles 1, plaster and people 0.
    pub hard: f32,
    pub trains: [Train; TRAINS],
    /// Speed of the train the player is in, and 1 inside it.
    pub inside: f32,
    pub own_speed: f32,
    pub own_pull: f32,
    pub escalator: f32,
    pub escalator_pan: f32,
    pub air: f32,
    /// Steps of other people, a second.
    pub feet: f32,
}
const WORDS: usize = 7 + 5 * TRAINS + 5;
impl Frame {
    fn words(&self) -> [f32; WORDS] {
        let mut o = [0.; WORDS];
        o[..7].copy_from_slice(&[self.cover, self.ring, self.wet, self.hard, self.inside, self.own_speed, self.own_pull]);
        for (i, t) in self.trains.iter().enumerate() {
            o[7 + 5 * i..12 + 5 * i].copy_from_slice(&[t.far, t.pan, t.speed, t.pull, t.gain]);
        }
        o[7 + 5 * TRAINS..WORDS - 1].copy_from_slice(&[self.escalator, self.escalator_pan, self.air, self.feet]);
        o
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Cue {
    Step = 1,
    /// The doors slide open; the doors shut.
    Open,
    Shut,
    /// Doors are about to close.
    Warn,
    /// Somebody is about to be told something.
    Gong,
    Ticket,
}
struct Shared {
    words: [AtomicU32; WORDS],
    cues: [AtomicU64; 32],
    head: AtomicUsize,
    tail: AtomicUsize,
    gate: AtomicU32,
    epoch: AtomicU64,
}
pub struct Control {
    shared: Arc<Shared>,
}
impl Control {
    pub fn new() -> (Self, Dsp) {
        let shared = Arc::new(Shared {
            words: std::array::from_fn(|_| AtomicU32::new(0)), cues: std::array::from_fn(|_| AtomicU64::new(0)),
            head: AtomicUsize::new(0), tail: AtomicUsize::new(0), gate: AtomicU32::new(0), epoch: AtomicU64::new(1),
        });
        (Self { shared: shared.clone() }, Dsp::new(shared))
    }
    pub fn set_state(&self, g: Gate) {
        self.shared.gate.store((g.running && g.on) as u32, Release);
    }
    /// Another scene: the old room falls silent.
    pub fn begin_epoch(&self, epoch: u64) {
        self.frame(Frame::default());
        self.shared.epoch.store(epoch, Release);
    }
    pub fn frame(&self, f: Frame) {
        for (a, v) in self.shared.words.iter().zip(f.words()) {
            a.store(if v.is_finite() { v } else { 0. }.to_bits(), Relaxed);
        }
    }
    pub fn cue(&self, cue: Cue, gain: f32, pan: f32) {
        let s = &self.shared;
        let tail = s.tail.load(Relaxed);
        if s.gate.load(Acquire) == 0 || tail.wrapping_sub(s.head.load(Acquire)) >= s.cues.len() || !(gain * pan).is_finite() {
            return;
        }
        let word = cue as u64 | ((gain.clamp(0., 1.) * 65535.) as u64) << 8 | (((pan.clamp(-1., 1.) + 1.) * 32767.) as u64) << 24;
        s.cues[tail % s.cues.len()].store(word, Relaxed);
        s.tail.store(tail.wrapping_add(1), Release);
    }
}
#[derive(Clone, Copy, Default)]
struct Band {
    low: f32,
    mid: f32,
}
impl Band {
    /// A state variable filter: (low, band).
    fn run(&mut self, x: f32, hz: f32, damp: f32) -> (f32, f32) {
        let f = 2. * (std::f32::consts::PI * (hz / RATE).min(0.16)).sin();
        self.low += f * self.mid;
        let high = x - self.low - damp * self.mid;
        self.mid += f * high;
        (self.low, self.mid)
    }
}
#[derive(Clone, Copy, Default)]
struct Roll {
    body: Band,
    hiss: Band,
    far: Band,
    phase: [f32; 3],
    joint: f32,
    knock: f32,
}
impl Roll {
    fn run(&mut self, noise: f32, speed: f32, pull: f32) -> f32 {
        let v = (speed / 20.).clamp(0., 1.4);
        if v < 0.004 && self.knock < 1e-4 {
            return 0.;
        }
        let low = self.body.run(noise, 70. + 90. * v, 0.55).0 * 1.5;
        let hiss = self.hiss.run(noise, 500. + 1500. * v, 0.9).1 * 0.30 * v;
        // Asynchronous motors: the tone climbs with speed and changes gear on the way.
        let gear = if speed < 5. { 34. } else if speed < 11. { 19. } else { 11. };
        let hz = (110. + speed * gear).min(900.);
        let mut song = 0.;
        for (i, k) in [1., 2., 5.].into_iter().enumerate() {
            self.phase[i] = (self.phase[i] + hz * k / RATE).fract();
            song += (self.phase[i] * std::f32::consts::TAU).sin() / (1. + i as f32 * 1.6);
        }
        // Wheels over a joint, a pair of axles at a time.
        self.joint += speed / 25. / RATE;
        if self.joint >= 1. { self.joint -= 1.; self.knock = 1. } else if self.joint > 0.084 && self.joint < 0.084 + speed / 25. / RATE { self.knock = 0.8 }
        self.knock *= 0.9991;
        let knock = low * self.knock * 1.6;
        (low * (0.25 + v) + hiss) * v.sqrt() + knock * v + song * pull.abs().min(1.) * 0.05 * (0.3 + v)
    }
}
const LINES: usize = 8;
/// Prime-ish delays between 23 and 71 ms.
const LONG: [usize; LINES] = [1031, 1327, 1523, 1789, 2053, 2389, 2741, 3137];
struct Room {
    lines: Box<[[f32; 3200]; LINES]>,
    dull: [f32; LINES],
    at: usize,
}
impl Room {
    fn run(&mut self, x: [f32; 2], ring: f32, hard: f32) -> [f32; 2] {
        let mut read = [0.; LINES];
        for i in 0..LINES {
            let v = self.lines[i][(self.at + 3200 - LONG[i]) % 3200];
            self.dull[i] += (v - self.dull[i]) * (0.16 + 0.5 * hard);
            read[i] = self.dull[i] * 10f32.powf(-3. * LONG[i] as f32 / RATE / ring.max(0.05));
        }
        let mean = read.iter().sum::<f32>() * 2. / LINES as f32;
        for i in 0..LINES {
            self.lines[i][self.at] = x[i & 1] + read[i] - mean + 1e-20;
        }
        self.at = (self.at + 1) % 3200;
        let mut o = [0.; 2];
        for i in 0..LINES { o[i & 1] += read[i] * if i & 2 == 0 { 0.5 } else { -0.5 }; }
        o
    }
}
#[derive(Clone, Copy)]
struct Shot {
    cue: u8,
    gain: f32,
    pan: f32,
    age: u32,
    band: Band,
}
pub struct Dsp {
    shared: Arc<Shared>,
    now: [f32; WORDS],
    goal: [f32; WORDS],
    clock: u32,
    seed: u32,
    trains: [Roll; TRAINS],
    own: Roll,
    fan: Band,
    air: Band,
    chain: Band,
    beat: f32,
    room: Room,
    shots: [Option<Shot>; 24],
    epoch: u64,
    /// Decaying output level: a silent street costs next to nothing.
    rest: u32,
}
fn pans(pan: f32) -> [f32; 2] {
    let a = (pan.clamp(-1., 1.) * 0.85 + 1.) * std::f32::consts::FRAC_PI_4;
    [a.cos(), a.sin()]
}
impl Dsp {
    fn new(shared: Arc<Shared>) -> Self {
        let lines: Box<[[f32; 3200]; LINES]> = vec![[0.; 3200]; LINES].into_boxed_slice().try_into().expect("eight lines");
        Self {
            shared, now: [0.; WORDS], goal: [0.; WORDS], clock: 0, seed: 0x1234_5678, trains: Default::default(), own: Default::default(), fan: Default::default(), air: Default::default(),
            chain: Default::default(), beat: 0., room: Room { lines, dull: [0.; LINES], at: 0 }, shots: [None; 24], epoch: 1, rest: u32::MAX,
        }
    }
    fn noise(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as i32 as f32 / 2_147_483_648.
    }
    fn add(&mut self, cue: u8, gain: f32, pan: f32) {
        if let Some(s) = self.shots.iter_mut().find(|s| s.is_none()) {
            *s = Some(Shot { cue, gain, pan, age: 0, band: Band::default() });
        }
    }
    /// How much of the street is left, for the other buses.
    pub fn street(&self) -> f32 {
        (1. - self.now[0]).clamp(0., 1.).powi(2)
    }
    pub fn frame(&mut self) -> [f32; 2] {
        if self.clock.is_multiple_of(64) {
            let epoch = self.shared.epoch.load(Acquire);
            if epoch != self.epoch {
                self.epoch = epoch;
                self.shots = [None; 24];
            }
            for (g, w) in self.goal.iter_mut().zip(&self.shared.words) { *g = f32::from_bits(w.load(Relaxed)); }
            let head = self.shared.head.load(Relaxed);
            if head != self.shared.tail.load(Acquire) {
                let w = self.shared.cues[head % self.shared.cues.len()].load(Relaxed);
                self.shared.head.store(head.wrapping_add(1), Release);
                self.add(w as u8, (w >> 8 & 0xffff) as f32 / 65535., (w >> 24 & 0xffff) as f32 / 32767. - 1.);
            }
            // About 40 ms to follow a change; the frame arrives sixty times a second.
            for (n, g) in self.now.iter_mut().zip(self.goal) { *n += (g - *n) * 0.036; }
            if self.goal[0] <= 0. && self.goal[2] <= 0. && self.shots.iter().all(Option::is_none) { self.rest = self.rest.saturating_add(64) } else { self.rest = 0 }
            if self.rest > 4 * RATE as u32 { self.now = self.goal; }
        }
        self.clock = self.clock.wrapping_add(1);
        if self.rest > 4 * RATE as u32 || self.shared.gate.load(Relaxed) == 0 {
            return [0.; 2];
        }
        let n = self.now;
        let (ring, wet, hard, inside, own_speed, own_pull) = (n[1], n[2], n[3], n[4], n[5], n[6]);
        let [escalator, escalator_pan, air, feet] = [n[WORDS - 5], n[WORDS - 4], n[WORDS - 3], n[WORDS - 2]];
        let noise = self.noise();
        let mut dry = [0f32; 2];
        let mut send = [0f32; 2];
        for i in 0..TRAINS {
            let [far, pan, speed, pull, gain] = std::array::from_fn(|k| n[7 + 5 * i + k]);
            if gain < 1e-3 { continue; }
            let x = self.trains[i].run(noise, speed, pull);
            // Along a tunnel only the low part gets through; close by there is all of it.
            let near = 1. / (1. + far / 14.);
            let x = self.trains[i].far.run(x, 140. + 5200. * near * near, 1.2).0 * gain * (0.12 + near) * (1. - 0.75 * inside);
            let p = pans(pan * (1. - near * 0.4));
            for c in 0..2 { dry[c] += x * p[c]; send[c] += x * 0.7; }
        }
        if inside > 1e-3 {
            let x = self.own.run(noise, own_speed, own_pull);
            let fan = self.fan.run(noise, 420., 1.4).1 * 0.05;
            for d in &mut dry { *d += (x * 0.8 + fan) * inside; }
            send[0] += x * 0.2 * inside;
            send[1] += x * 0.2 * inside;
        }
        if escalator > 1e-3 {
            self.beat = (self.beat + 7.4 / RATE).fract();
            let click = (1. - self.beat * 9.).max(0.);
            let x = (self.chain.run(noise, 210., 0.5).1 * (0.55 + 0.6 * click) + ((self.clock % 441) as f32 / 441. * std::f32::consts::TAU).sin() * 0.012) * escalator * 0.35;
            let p = pans(escalator_pan);
            for c in 0..2 { dry[c] += x * p[c]; send[c] += x * 0.4; }
        }
        if air > 1e-3 {
            let x = self.air.run(noise, 170., 1.5).0 * 0.05 * air;
            dry[0] += x;
            dry[1] += x;
        }
        if feet > 0. && noise > 1. - 2. * feet / RATE {
            let (g, p) = (0.05 + 0.13 * (self.noise() + 1.) * 0.5, self.noise());
            self.add(Cue::Step as u8, g, p);
        }
        for s in &mut self.shots {
            let Some(shot) = s else { continue };
            let t = shot.age as f32 / RATE;
            shot.age += 1;
            let tone = |hz: f32, from: f32, long: f32| if t < from { 0. } else { let u = t - from; (u * hz * std::f32::consts::TAU).sin() * (-u / long).exp() * (u * 400.).min(1.) };
            let (x, end) = match shot.cue {
                1 => {
                    let (low, mid) = shot.band.run(noise, 900. + 700. * shot.gain, 0.7);
                    (((mid * 0.9 + low * 0.3) * (-t / 0.018).exp() + (t * 95. * std::f32::consts::TAU).sin() * (-t / 0.03).exp() * 0.25) * 0.8, 0.16)
                }
                2 | 3 => {
                    // Air first, then the leaves run and meet their stops.
                    let run = ((t - 0.12) * 5.).clamp(0., 1.) * ((1.25 - t) * 6.).clamp(0., 1.);
                    let hiss = shot.band.run(noise, 2400., 1.1).1 * ((-t / 0.16).exp() * 0.32 + run * 0.05);
                    let stop = (-((t - 1.2).max(0.)) / 0.05).exp() * if t > 1.2 { 1. } else { 0. };
                    (hiss + stop * ((t * 74. * std::f32::consts::TAU).sin() * 0.5 + noise * 0.12) * if shot.cue == 3 { 1.2 } else { 0.6 }, 1.6)
                }
                4 => ((0..6).map(|i| tone(1480., i as f32 * 0.24, 0.05)).sum::<f32>() * 0.2, 1.8),
                5 => ((tone(587.3, 0., 0.55) + tone(784., 0.42, 0.55) + tone(987.8, 0.84, 0.8)) * 0.16, 3.4),
                _ => ((tone(1976., 0., 0.05) + tone(2637., 0.09, 0.08)) * 0.12, 0.5),
            };
            let p = pans(shot.pan);
            for c in 0..2 { dry[c] += x * shot.gain * p[c]; send[c] += x * shot.gain * 0.55; }
            if t > end { *s = None; }
        }
        let back = self.room.run(send, ring, hard);
        std::array::from_fn(|c| {
            let x = dry[c] + back[c] * wet;
            // A close train is loud, never broken.
            (x * 0.9).tanh()
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn level(d: &mut Dsp, seconds: f32) -> f32 {
        let n = (seconds * RATE) as usize;
        ((0..n).map(|_| { let f = d.frame(); assert!(f[0].is_finite() && f[1].abs() <= 1.); f[0] * f[0] + f[1] * f[1] }).sum::<f32>() / n as f32).sqrt()
    }
    fn on() -> (Control, Dsp) {
        let (c, d) = Control::new();
        c.set_state(Gate { running: true, on: true, playing: true });
        (c, d)
    }
    fn train(far: f32) -> Frame {
        let mut f = Frame { cover: 1., ring: 2.4, wet: 0.6, hard: 0.8, ..Default::default() };
        f.trains[0] = Train { far, pan: 0.4, speed: 16., pull: -0.6, gain: 1. };
        f
    }
    #[test]
    fn a_train_is_heard_from_the_tunnel_and_grows() {
        let (c, mut d) = on();
        let mut last = 0.;
        for far in [320., 180., 80., 15.] {
            c.frame(train(far));
            level(&mut d, 1.);
            let l = level(&mut d, 1.);
            assert!(l > last * 1.2 && l > 0.004, "{far} m: {l} after {last}");
            last = l;
        }
    }
    #[test]
    fn a_hall_rings_longer_than_a_corridor_and_the_street_costs_nothing() {
        let tail = |ring: f32| {
            let (c, mut d) = on();
            c.frame(Frame { cover: 1., ring, wet: 1., hard: 1., ..Default::default() });
            level(&mut d, 0.4);
            c.cue(Cue::Step, 1., 0.);
            level(&mut d, 0.5);
            level(&mut d, 0.4)
        };
        let (short, long) = (tail(0.5), tail(3.2));
        assert!(long > short * 4., "{long} {short}");
        let (c, mut d) = on();
        c.frame(Frame::default());
        level(&mut d, 5.);
        assert_eq!(level(&mut d, 0.5), 0.);
        assert_eq!(d.street(), 1.);
    }
    #[test]
    fn everything_at_once_stays_whole() {
        let (c, mut d) = on();
        let mut f = train(1.);
        f.trains = [f.trains[0]; TRAINS];
        (f.inside, f.own_speed, f.own_pull, f.escalator, f.air, f.feet) = (1., 22., 1., 1., 1., 40.);
        c.frame(f);
        for cue in [Cue::Step, Cue::Open, Cue::Shut, Cue::Warn, Cue::Gong, Cue::Ticket] { c.cue(cue, 1., -0.3); }
        assert!(level(&mut d, 4.) < 0.95);
        if let Ok(path) = std::env::var("METRO_WAV") { listen(&path) }
    }
    /// A minute at the platform for the ear: METRO_WAV=file cargo test …
    fn listen(path: &str) {
        let (c, mut d) = on();
        let mut wav: Vec<i16> = vec![];
        for i in 0..(48 * 60) {
            let t = i as f32 / 60.;
            let mut f = Frame { cover: 1., ring: 2.6, wet: 0.5, hard: 0.75, air: 1., feet: 5., escalator: 0.25, escalator_pan: -0.5, ..Default::default() };
            let (far, speed, pull) = if t < 14. { ((14. - t) * 17. + 40., 17., 0.) } else if t < 24. { ((24. - t).powi(2) * 0.4, (24. - t) * 1.7, -0.7) } else if t < 34. { (2., 0., 0.) } else { ((t - 34.).powi(2) * 0.5, (t - 34.) * 1.1, 0.8) };
            f.trains[0] = Train { far, pan: if t < 24. { 0.7 } else { -0.5 }, speed, pull, gain: if t < 46. { 1. } else { 0. } };
            c.frame(f);
            for (at, cue) in [(6., Cue::Gong), (24.5, Cue::Open), (31., Cue::Warn), (32.6, Cue::Shut)] { if (t - at).abs() < 0.008 { c.cue(cue, 0.7, 0.2) } }
            if i % 31 == 0 && t < 12. { c.cue(Cue::Step, 0.6, 0.) }
            for _ in 0..735 { for x in d.frame() { wav.push((x * 32000.) as i16) } }
        }
        let bytes: Vec<u8> = wav.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut o = Vec::new();
        for (t, v) in [(&b"RIFF"[..], 36 + bytes.len() as u32), (b"WAVEfmt ", 16)] { o.extend_from_slice(t); o.extend_from_slice(&v.to_le_bytes()); }
        o.extend_from_slice(&[1, 0, 2, 0]);
        o.extend_from_slice(&44100u32.to_le_bytes());
        o.extend_from_slice(&176400u32.to_le_bytes());
        o.extend_from_slice(&[4, 0, 16, 0]);
        o.extend_from_slice(b"data");
        o.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        o.extend_from_slice(&bytes);
        std::fs::write(path, o).unwrap();
    }
}
