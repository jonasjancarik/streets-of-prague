use serde::Deserialize;
use sop_world::furniture_placement::{self, Error, Kind, Limits, Output, Spot};
use std::io::Read;
#[derive(Deserialize)]
#[serde(untagged)]
enum Number {
    Value(f64),
    Special(String),
}
impl Number {
    fn value(&self) -> f64 {
        match self {
            Self::Value(v) => *v,
            Self::Special(s) => match s.as_str() {
                "-0" => -0.,
                "nan" => f64::NAN,
                "inf" => f64::INFINITY,
                "-inf" => f64::NEG_INFINITY,
                _ => panic!("source number"),
            },
        }
    }
}
#[derive(Deserialize)]
struct Golden {
    browser: String,
    matrices_only: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    spots: Vec<SourceSpot>,
    matrices: Vec<Vec<u32>>,
}
#[derive(Deserialize)]
struct SourceSpot {
    kind: u8,
    x: Number,
    y: Number,
    z: Number,
    angle: Number,
    slope: Option<[Number; 2]>,
}
impl SourceSpot {
    fn spot(&self) -> Spot {
        Spot {
            kind: Kind::try_from(self.kind).unwrap(),
            x: self.x.value(),
            y: self.y.value(),
            z: self.z.value(),
            angle: self.angle.value(),
            size: None,
            slope: self.slope.as_ref().map(|s| s.each_ref().map(Number::value)),
        }
    }
}
#[test]
fn all_twenty_source_buckets_rotation_shear_and_nonfinite_cpu_bits() {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/furniture.json.gz")[..])
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    let golden: Golden = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(golden.browser, "158.0.8127.89");
    assert_eq!(golden.matrices_only.len(), 5);
    for case in golden.matrices_only {
        let spots: Vec<_> = case.spots.iter().map(SourceSpot::spot).collect();
        let matrices = furniture_placement::furniture_matrices(&spots, Limits::default()).unwrap();
        assert_eq!(case.matrices.len(), 20);
        assert!(matrices[20..].iter().all(Vec::is_empty));
        for (kind, (actual, expected)) in matrices.iter().zip(&case.matrices).enumerate() {
            assert_eq!(
                actual
                    .iter()
                    .flatten()
                    .map(|v| v.to_bits())
                    .collect::<Vec<_>>(),
                *expected,
                "{} kind{kind}",
                case.name
            );
        }
        let output = Output {
            spots,
            matrices,
            work: 0,
        };
        if case.name.contains("nan") || case.name.contains("inf") {
            assert!(matches!(
                output.validate_native_data(),
                Err(Error::NonfiniteOutput)
            ));
        } else {
            output.validate_native_data().unwrap();
        }
    }
}
#[test]
fn kind_tables_source_disabled_and_matrix_limits_are_explicit() {
    for kind in 0..43 {
        let k = Kind::try_from(kind).unwrap();
        assert!(k.size().iter().all(|v| *v > 0.));
        assert_eq!(k.flat(), [14, 19, 41].contains(&kind));
        assert_eq!(
            k.knockable(),
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 15, 17].contains(&kind)
        );
    }
    assert!(matches!(Kind::try_from(43), Err(Error::Invalid)));
    let empty = furniture_placement::source_disabled(Limits::default()).unwrap();
    assert!(empty.spots.is_empty());
    assert!(empty.matrices.iter().all(Vec::is_empty));
    empty.validate_native_data().unwrap();
    let spot = Spot {
        kind: Kind::Bench,
        x: 1.,
        y: 2.,
        z: 0.,
        angle: 0.,
        size: None,
        slope: None,
    };
    for limits in [
        Limits {
            spots: 0,
            ..Default::default()
        },
        Limits {
            bytes: 1,
            ..Default::default()
        },
        Limits {
            work: 0,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            furniture_placement::furniture_matrices(&[spot], limits),
            Err(Error::Limit)
        ));
    }
    assert!(matches!(
        furniture_placement::furniture_matrices(
            &[Spot {
                x: f64::NAN,
                ..spot
            }],
            Limits::default()
        ),
        Err(Error::Invalid)
    ));
}
