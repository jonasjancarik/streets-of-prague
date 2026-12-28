//! Close 15T desk sounds. One listener-owned voice after the spatialised
//! fleet, still routed through the user's Trams fader. No clips, heap work,
//! wall clocks or gameplay random draws in the audio callback.
use super::recordings::RATE;
use std::f32::consts::TAU;

const LIVE: u32 = 1;
const ATTENTION: u32 = 2;
const DOORS: u32 = 4;
const SAND: u32 = 8;
const INDICATOR: u32 = 16;
const ANNOUNCE: u32 = 32;
const LEVEL: u32 = 6;
const BRUSH: u32 = 8;
const CALL: u32 = 1 << 23;
const DT: f32 = 1. / RATE as f32;

#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub volume: u8,
    pub vigilance: bool,
    pub warning: bool,
    pub sand: bool,
    pub indicator: bool,
    pub announce: bool,
    pub intercom: bool,
    /// Absolute sweep velocity, 0..1, sampled from the visible crank.
    pub brush: f32,
    pub position: f32,
    pub pump: bool,
    pub blower: f32,
}
impl Frame {
    pub(super) fn bits(self) -> u32 {
        LIVE | (u32::from(self.vigilance) * ATTENTION)
            | (u32::from(self.warning) * DOORS)
            | (u32::from(self.sand) * SAND)
            | (u32::from(self.indicator) * INDICATOR)
            | (u32::from(self.announce) * ANNOUNCE)
            | (u32::from(self.volume.min(3)) << LEVEL)
            | (((self.brush.clamp(0., 1.) * 255.).round() as u32) << BRUSH)
            | (((self.position.clamp(0., 1.) * 127.).round() as u32) << 16)
            | (u32::from(self.intercom) * CALL)
            | (u32::from(self.pump) << 24)
            | (((self.blower.clamp(0., 1.) * 127.).round() as u32) << 25)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Key {
    Membrane = 1,
    Cap,
    Latch,
    Pedal,
    Preview,
}

#[derive(Default)]
pub(super) struct Voice {
    flags: u32,
    key: u32,
    click: u32,
    relay: u32,
    confirmation: u32,
    call: u32,
    receiver: f32,
    preview: u32,
    vigilance: u32,
    warning: u32,
    noise: u32,
    band: f32,
    bass: f32,
    lip: f32,
    motor: f32,
    pan: f32,
    pump: f32,
    blower: f32,
    impeller: f32,
    air: f32,
    wipe: f32,
    alarm: f32,
    departure: f32,
}
fn pulse(t: f32, duration: f32) -> f32 {
    (t * 260.).min(1.) * ((duration - t) * 145.).clamp(0., 1.)
}
fn sinusoid(t: f32, hz: f32) -> f32 {
    (t * TAU * hz).sin()
}
fn strike(t: f32, f: f32, n: f32) -> f32 {
    if !(0. ..0.105).contains(&t) {
        return 0.;
    }
    // A hard contact and a broader panel resonance have different decay times.
    let snap = (-t * 610.).exp() * (0.68 * n + 0.18 * sinusoid(t, f * 7.71));
    let body = (-t * 181.).exp() * (0.31 * sinusoid(t, f * 0.68) + 0.16 * sinusoid(t, f * 1.847));
    let chock = (-t * 79.).exp() * 0.16 * sinusoid(t, 149. + f * 0.091);
    let chatter = (-t * 125.).exp() * n * (0.32 + 0.26 * sinusoid(t, 912.));
    (t * 8000.).min(1.) * (snap + body + chock + chatter)
}
impl Voice {
    /// Latest contact wins inside a single 128-sample control quantum.
    pub(super) fn update(&mut self, bits: u32, contact: u32) {
        if bits == 0 {
            if self.flags != 0 {
                *self = Self::default();
            }
            return;
        }
        let edge = bits & !self.flags;
        if edge & LIVE != 0 {
            self.noise = 0x9e37_79b9;
            self.relay = RATE;
            self.confirmation = RATE;
            self.preview = RATE;
            self.click = RATE;
        }
        if contact != 0 {
            self.key = contact;
            self.click = 0;
            if contact == Key::Preview as u32 {
                self.preview = 0;
            }
        }
        if (self.flags ^ bits) & INDICATOR != 0 {
            self.relay = 0;
        }
        if edge & ANNOUNCE != 0 {
            self.confirmation = 0;
        }
        if edge & CALL != 0 {
            self.call = 0;
        }
        if edge & ATTENTION != 0 {
            self.vigilance = 0;
        }
        if edge & DOORS != 0 {
            self.warning = 0;
        }
        self.flags = bits;
    }

    pub(super) fn sample(&mut self) -> [f32; 2] {
        if self.flags == 0 {
            return [0.; 2];
        }
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        let noise = (x as i32 as f32) * (1. / 2147483648.);
        self.bass += (noise - self.bass) * 0.041;
        self.band += (noise - self.band) * 0.39;
        let band = self.band - self.bass;
        let mut centre = 0.;
        let mut right = 0.;
        if self.click < RATE / 5 {
            let (hz, gain, delay) = match self.key {
                2 => (489., 0.124, 0.038),
                3 => (277., 0.19, 0.064),
                4 => (186., 0.14, 0.057),
                _ => (836., 0.079, 0.023),
            };
            let t = self.click as f32 * DT;
            self.click += 1;
            let contact = 0.56 * noise + 1.07 * band;
            centre += gain
                * (strike(t, hz, contact)
                    + 0.26 * strike(t - 0.0071, hz * 2.15, band)
                    + 0.66 * strike(t - delay, hz * 1.17, contact));
        }
        if self.relay < RATE / 8 {
            let t = self.relay as f32 * DT;
            self.relay += 1;
            right += 0.073
                * strike(
                    t,
                    if self.flags & INDICATOR != 0 {
                        382.
                    } else {
                        312.
                    },
                    noise,
                );
        }
        let level = [0., 0.32, 0.61, 1.][((self.flags >> LEVEL) & 3) as usize];
        if self.preview < RATE / 12 {
            let t = self.preview as f32 * DT;
            self.preview += 1;
            centre += 0.062 * level * pulse(t, 0.071) * sinusoid(t, 1040.);
        }
        if self.confirmation < RATE / 6 {
            let t = self.confirmation as f32 * DT;
            self.confirmation += 1;
            right += 0.038 * level * pulse(t, 0.14) * sinusoid(t, 782.);
        }
        // A short, raspy double ring at the right rack. The vehicle
        // clock owns the minute repeat, this envelope owns only one ring.
        let call = if self.flags & CALL != 0 { level } else { 0. };
        self.receiver += (call - self.receiver) * 0.013;
        if self.receiver > 0.0001 && self.call < RATE {
            let t = self.call as f32 * DT;
            self.call += 1;
            let burst = if t < 0.302 { t } else { t - 0.302 };
            let ring = 0.70 + 0.28 * sinusoid(t, 26.);
            right += 0.064
                * self.receiver
                * pulse(burst, 0.211)
                * ring
                * (sinusoid(t, 655.) + 0.42 * sinusoid(t, 1318.) + 0.09 * band);
        }
        // Separate tick counters keep the beacons independent of frame rate.
        // Taper a cancelled burst instead of cutting at an arbitrary phase.
        let alarm = if self.flags & ATTENTION != 0 {
            level
        } else {
            0.
        };
        self.alarm += (alarm - self.alarm) * 0.018;
        if self.alarm > 0.0001 {
            let t = self.vigilance as f32 * DT;
            self.vigilance = (self.vigilance + 1) % RATE;
            let burst = if t < 0.24 { t } else { t - 0.24 };
            centre += 0.075
                * self.alarm
                * pulse(burst, 0.155)
                * (sinusoid(t, 1430.) + 0.14 * sinusoid(t, 2860.));
        }
        let doors = if self.flags & DOORS != 0 { 1. } else { 0. };
        self.departure += (doors - self.departure) * 0.009;
        if self.departure > 0.0001 {
            let t = self.warning as f32 * DT;
            self.warning = (self.warning + 1) % (RATE / 2);
            right += 0.027
                * self.departure
                * pulse(t, 0.31)
                * (sinusoid(t, 843.) + 0.12 * sinusoid(t, 1686.));
        }
        let valve = if self.flags & SAND != 0 { 1. } else { 0. };
        self.air += (valve - self.air) * 0.001;
        let sweep = ((self.flags >> BRUSH) & 255) as f32 / 255.;
        self.wipe += (sweep - self.wipe) * 0.0015;
        self.lip += (self.bass - self.lip) * 0.012;
        let x = ((self.flags >> 16) & 127) as f32 / 127. - 0.5;
        self.pan += (x - self.pan) * 0.002;
        let pumping = if self.flags & (1 << 24) != 0 { 1. } else { 0. };
        self.pump += (pumping - self.pump) * 0.002;
        let mut blade = 0.;
        if self.wipe + self.pump > 0.0001 {
            let rubber = 0.052 * (self.bass - self.lip) + 0.013 * band;
            self.motor = (self.motor + (109. + 14. * self.wipe) * DT).fract();
            let whir = sinusoid(self.motor, 1.) + 0.3 * sinusoid(self.motor, 3.);
            blade = self.wipe * (rubber + 0.0038 * whir)
                + self.pump * (0.009 * band + 0.005 * sinusoid(self.motor, 5.));
        }
        // The thermostat and fan inertia run in the vehicle. Ramp between
        // their quantised publications here so a setting never clicks.
        let fan = (self.flags >> 25) as f32 / 127.;
        self.blower += (fan - self.blower) * 0.00052;
        if self.blower > 0.0001 {
            let flow = self.blower * (0.62 + 0.38 * self.blower);
            self.impeller = (self.impeller + (72. + 81. * self.blower) * DT).fract();
            let breath = 0.034 * (self.bass - self.lip) + 0.0032 * self.blower * band;
            let hub = 0.0011 * sinusoid(self.impeller, 1.) + 0.00041 * sinusoid(self.impeller, 3.);
            centre += flow * (breath + hub);
            right += flow * 0.00082 * (noise - self.band);
        }
        centre += 0.0105 * self.air * (noise - self.band);
        [
            centre + 0.65 * right + blade * (1. - self.pan),
            centre + right + blade * (1. + self.pan),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn render(name: &str, frame: Frame, key: Option<Key>) -> f64 {
        let mut v = Voice::default();
        v.update(frame.bits(), key.map_or(0, |k| k as u32));
        let mut buffer = vec![0f32; RATE as usize * 4];
        let mut peak = 0f32;
        let mut energy = 0.;
        crate::audio::oneshot::audit_allocations(|| {
            for (i, pair) in buffer.chunks_exact_mut(2).enumerate() {
                if name == "wipe" && i % 128 == 0 {
                    let phase = TAU * (i as f32 * DT / 1.55).min(1.);
                    v.update(
                        Frame {
                            brush: phase.sin().abs() * 0.65,
                            position: 0.5 - 0.5 * phase.cos(),
                            pump: i < 44100,
                            ..frame
                        }
                        .bits(),
                        0,
                    );
                }
                let stereo = v.sample();
                for s in stereo {
                    assert!(s.is_finite());
                    peak = peak.max(s.abs());
                    energy += f64::from(s).powi(2);
                }
                pair.copy_from_slice(&stereo);
            }
        });
        if let Some(dir) = std::env::var_os("SOP_TRAM_CUE_PROOF") {
            let bytes = buffer
                .iter()
                .flat_map(|s| s.to_le_bytes())
                .collect::<Vec<_>>();
            std::fs::write(
                std::path::Path::new(&dir).join(format!("{name}.f32le")),
                bytes,
            )
            .unwrap();
        }
        let rms = (energy / buffer.len() as f64).sqrt();
        eprintln!(
            "cab {name}: peak {:.1}, rms {:.1} dBFS",
            20. * peak.log10(),
            20. * rms.log10()
        );
        assert!(peak < 0.45);
        v.update(0, 0);
        assert_eq!(v.sample(), [0.; 2]);
        rms
    }

    #[test]
    fn only_a_live_driver_reaches_the_trams_bus() {
        use super::super::transport::{Control, prepare_clack};
        use sop_app::sound::Gate;
        let (mut control, mut dsp) = Control::new(prepare_clack(|| 0.42).unwrap()).unwrap();
        let play = Gate {
            running: true,
            on: true,
            playing: false,
        };
        control.set_state(play);
        control.desk(Some(Frame::default()));
        control.key(Key::Pedal);
        assert!((0..256).any(|_| dsp.frame() != [0.; 2]));
        control.set_state(Gate {
            running: false,
            ..play
        });
        assert_eq!(dsp.frame(), [0.; 2]);
        control.key(Key::Pedal);
        control.set_state(play);
        for _ in 0..256 {
            assert_eq!(dsp.frame(), [0.; 2]);
        }
        control.desk(Some(Frame {
            volume: 3,
            vigilance: true,
            ..Default::default()
        }));
        assert!((0..256).any(|_| dsp.frame() != [0.; 2]));
        control.begin_epoch(17);
        for _ in 0..128 {
            let _ = dsp.frame();
        }
        assert_eq!(dsp.frame(), [0.; 2]);
        assert_eq!(control.stats().outstanding, 0);
    }

    #[test]
    fn intercom_is_one_call_at_the_right_rack_and_fades_on_pickup() {
        let ringing = Frame {
            volume: 3,
            intercom: true,
            ..Default::default()
        };
        assert_eq!(
            render(
                "intercom-mute",
                Frame {
                    volume: 0,
                    ..ringing
                },
                None
            ),
            0.
        );
        assert!(render("intercom", ringing, None) > 0.);
        let mut v = Voice::default();
        for j in 0..RATE {
            if j % 128 == 0 {
                v.update(ringing.bits(), 0);
            }
            let [l, r] = v.sample();
            assert!((l - r * 0.65).abs() < 1e-6);
            if j > RATE * 2 / 3 {
                assert_eq!(r, 0.);
            }
        }
        v.update(Frame::default().bits(), 0);
        v.update(ringing.bits(), 0);
        assert!((0..256).any(|_| v.sample()[1].abs() > 0.001));
        v.update(Frame::default().bits(), 0);
        for _ in 0..1200 {
            let _ = v.sample();
        }
        assert_eq!(v.sample(), [0.; 2]);
    }

    #[test]
    fn driver_only_foley_and_warning_levels() {
        let frame = Frame::default();
        let alarm = Frame {
            vigilance: true,
            ..frame
        };
        assert_eq!(render("mute", alarm, None), 0.);
        let low = render("low", Frame { volume: 1, ..alarm }, None);
        let full = render("full", Frame { volume: 3, ..alarm }, None);
        assert!(((full / low) - 1. / 0.32).abs() < 0.005);
        for (name, key) in [
            ("keys", Key::Membrane),
            ("door-key", Key::Cap),
            ("stop", Key::Latch),
            ("pedal", Key::Pedal),
        ] {
            assert!(render(name, frame, Some(key)) > 0.);
        }
        assert!(
            render(
                "warning",
                Frame {
                    warning: true,
                    ..frame
                },
                None
            ) > 0.
        );
        assert!(render("wipe", Frame { brush: 1., ..frame }, None) > 0.);
        let soft = render(
            "fan-low",
            Frame {
                blower: 1. / 3.,
                ..frame
            },
            None,
        );
        let fast = render(
            "fan-high",
            Frame {
                blower: 1.,
                ..frame
            },
            None,
        );
        assert!(soft > 0. && fast > soft * 3. && fast < full * 0.3);
        let all = Frame {
            volume: 3,
            vigilance: true,
            warning: true,
            indicator: true,
            announce: true,
            intercom: true,
            sand: true,
            brush: 1.,
            position: 0.5,
            pump: true,
            blower: 1.,
        };
        assert!(render("all", all, Some(Key::Latch)) > full);
        let mut v = Voice::default();
        v.update(alarm.bits(), Key::Cap as u32);
        for _ in 0..RATE / 4 {
            let _ = v.sample();
        }
        v.update(0, 0);
        v.update(frame.bits(), 0);
        for _ in 0..RATE {
            assert_eq!(v.sample(), [0.; 2]);
        }
    }
}
