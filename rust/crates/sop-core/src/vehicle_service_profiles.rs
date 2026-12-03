// Actual TYPES.ambulance -> drivingSpec/axlesOf/doorsOf, as captured by the
// Source procedural-model producer. Service bodies are not traffic catalogue
// variants and do not enter the generic player-admission whitelist.
const SERVICE_CATALOG: &[Record] = &[Record {
    class: FourWheelClass::Ambulance,
    body_style: BodyStyle::Default,
    variant: None,
    spec: PhysicalSpec {
        height: 2.7,
        mass: 3200.,
        accel: 5.5,
        vmax: 30.,
        grip: 8.,
        drive: Drive::Rwd,
        brake: 11.,
        radius: 9.899999999999999,
        response: 90.,
        drag: 0.5,
        reverse: 0.3,
        weather: 1.1,
        cabin: None,
    },
    toughness: 4.5,
    axles: Axles {
        front: 1.92,
        rear: -1.6800000000000002,
        track: 1.785,
        radius: 0.41600000000000004,
    },
    length: 6.,
    width: 2.1,
    doors: &[
        Door {
            n: 1,
            side: 1.,
            front: 2.3,
            back: 1.2999999999999998,
            real: false,
        },
        Door {
            n: 2,
            side: -1.,
            front: 2.3,
            back: 1.2999999999999998,
            real: false,
        },
    ],
}];
