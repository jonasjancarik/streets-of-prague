//! Actual audio.ts ENGINES + PETROL, without test-only SPORTY/RECORDED modes.
use super::EngineKind;
#[derive(Clone, Copy)]
pub(super) struct Voice {
    pub harmonics: &'static [f64],
    pub sub: f64,
    pub drive: f64,
    pub tone: [f64; 3],
    pub roar: [f64; 3],
    pub level: [f64; 3],
    pub shift: [f64; 2],
    pub clutch: f64,
    pub blip: f64,
    pub avas: Option<[f64; 3]>,
}
#[derive(Clone, Copy)]
pub(super) struct Spec {
    pub idle: f64,
    pub redline: f64,
    pub cylinders: f64,
    pub gears: &'static [f64],
    pub rough: f64,
    pub voice: Voice,
}
const EVERYDAY: Voice = Voice {
    harmonics: &[0., 1., 0.18, 0.03],
    sub: 0.,
    drive: 0.3,
    tone: [120., 1.2, 80.],
    roar: [0., 0., 3.],
    level: [0.014, 0.004, 0.004],
    shift: [0.28, 0.6],
    clutch: 500.,
    blip: 0.5,
    avas: None,
};
const DIESEL: Voice = Voice {
    harmonics: &[0., 1., 0.45, 0.2, 0.06],
    sub: 0.,
    drive: 0.5,
    tone: [110., 1.4, 100.],
    roar: [0.003, 0.008, 3.],
    level: [0.018, 0.006, 0.005],
    shift: [0.2, 0.5],
    clutch: 450.,
    blip: 0.4,
    avas: None,
};
const ELECTRIC: Voice = Voice {
    harmonics: &[0., 1., 0.08],
    sub: 0.,
    drive: 0.2,
    tone: [200., 1.2, 150.],
    roar: [0., 0., 3.],
    level: [0., 0.009, 0.003],
    shift: [1., 1.],
    clutch: 0.,
    blip: 0.,
    avas: Some([0.0055, 170., 0.45]),
};
const V8: Voice = Voice {
    harmonics: &[0., 1., 0.6, 0.35, 0.15, 0.06],
    sub: 0.35,
    drive: 1.,
    tone: [140., 1.6, 300.],
    roar: [0.005, 0.03, 3.],
    level: [0.018, 0.01, 0.005],
    shift: [0.3, 0.55],
    clutch: 1200.,
    blip: 0.7,
    avas: None,
};
const FLAT6: Voice = Voice {
    harmonics: &[0., 1., 0.35, 0.15, 0.08],
    tone: [135., 1.55, 190.],
    shift: [0.32, 0.82],
    roar: [0.001, 0.018, 4.],
    level: [0.015, 0.007, 0.005],
    clutch: 930.,
    blip: 0.8,
    ..EVERYDAY
};
const GEARS: &[f64] = &[0.25, 0.42, 0.6, 0.8, 1.02];
pub(super) const ALL: [Spec; 8] = [
    Spec {
        idle: 850.,
        redline: 6200.,
        cylinders: 4.,
        gears: GEARS,
        rough: 0.006,
        voice: EVERYDAY,
    },
    Spec {
        idle: 800.,
        redline: 4500.,
        cylinders: 4.,
        gears: &[0.24, 0.4, 0.58, 0.78, 1.02],
        rough: 0.012,
        voice: DIESEL,
    },
    Spec {
        idle: 900.,
        redline: 5500.,
        cylinders: 3.,
        gears: GEARS,
        rough: 0.02,
        voice: EVERYDAY,
    },
    Spec {
        idle: 750.,
        redline: 4200.,
        cylinders: 4.,
        gears: &[0.2, 0.38, 0.58, 0.8, 1.02],
        rough: 0.02,
        voice: EVERYDAY,
    },
    Spec {
        idle: 820.,
        redline: 7200.,
        cylinders: 6.,
        gears: &[0.18, 0.30, 0.44, 0.60, 0.78, 1.02],
        rough: 0.009,
        voice: FLAT6,
    },
    Spec {
        idle: 650.,
        redline: 5500.,
        cylinders: 8.,
        gears: &[0.16, 0.28, 0.42, 0.58, 0.78, 1.02],
        rough: 0.015,
        voice: V8,
    },
    Spec {
        idle: 600.,
        redline: 9000.,
        cylinders: 5.,
        gears: &[1.02],
        rough: 0.,
        voice: ELECTRIC,
    },
    Spec {
        idle: 1300.,
        redline: 10500.,
        cylinders: 2.,
        gears: &[0.14, 0.26, 0.4, 0.55, 0.75, 1.02],
        rough: 0.025,
        voice: EVERYDAY,
    },
];
pub(super) fn get(kind: EngineKind) -> Option<&'static Spec> {
    ALL.get(kind as usize)
}
