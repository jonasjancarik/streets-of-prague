use glam::DMat4;
use serde_json::Value;
use sop_world::models::{
    Model,
    avatar::{AvatarDriverSeats, AvatarSeat},
};
fn data(n: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public")
            .join(n),
    )
    .unwrap()
}
fn values<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
fn close(actual: DMat4, expected: &Value) {
    for (i, a) in actual.to_cols_array().iter().enumerate() {
        assert!(
            (a - expected[i].as_f64().unwrap()).abs() < 1e-12,
            "matrix {i}: {a} != {}",
            expected[i]
        );
    }
}
#[test]
fn actual_donor_bounds_cabin_and_driver_exit_match_source_seated_player_path() {
    let seats = AvatarDriverSeats::prepare(&data("car-drivers.glb")).unwrap();
    let hatch = Model::prepare_formed_hatch(&data("cars.glb"), &data("hatch-street.glb")).unwrap();
    let f: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-driver-seat.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    for (i, height) in seats.heights().iter().enumerate() {
        assert!((height - f["heights"][i].as_f64().unwrap()).abs() < 1e-15);
    }
    assert_eq!(seats.retained_bytes(), 24);
    for (i, &v) in hatch.fittings.cabin_layout.iter().enumerate() {
        assert_eq!(v, f["layout"][i].as_f64().unwrap());
    }
    for row in f["frames"].as_array().unwrap() {
        let dent = if row["dent"].is_null() {
            None
        } else {
            Some(values(&row["dent"]))
        };
        let seat = seats
            .seat(
                &hatch.fittings,
                row["variant"].as_u64().unwrap() as u32,
                row["officer"].as_bool().unwrap(),
                DMat4::from_cols_array(&values(&row["car"])),
                dent,
            )
            .unwrap();
        close(seat, &row["seat"]);
        let exit = &row["exit"];
        let descriptor = AvatarSeat {
            seat,
            door: values(&exit["door"]),
            elapsed: exit["elapsed"].as_f64().unwrap(),
            duration: exit["duration"].as_f64().unwrap(),
        };
        close(
            descriptor
                .place(
                    DMat4::from_cols_array(&values(&exit["target"])),
                    values(&exit["hips"]),
                )
                .unwrap(),
            &exit["placed"],
        );
    }
    for row in f["controls"].as_array().unwrap() {
        close(
            seats
                .put_at(
                    values(&row["at"]),
                    row["variant"].as_u64().unwrap() as u32,
                    row["officer"].as_bool().unwrap(),
                    DMat4::from_cols_array(&values(&row["car"])),
                    Some(values(&row["dent"])),
                )
                .unwrap(),
            &row["seat"],
        );
    }
    assert!(AvatarDriverSeats::prepare(&[]).is_err());
    assert!(AvatarDriverSeats::prepare(&vec![0; 1024 * 1024 + 1]).is_err());
    assert!(
        seats
            .put_at([0., 0.6, 0., 1.4], 0, false, DMat4::ZERO, None)
            .is_err()
    );
    assert!(
        seats
            .put_at(
                [0., 0.6, 0., 1.4],
                0,
                false,
                DMat4::IDENTITY,
                Some([0., 0.])
            )
            .is_err()
    );
    assert!(
        seats
            .put_at(
                [0., 0.6, 0., 1.4],
                0,
                false,
                DMat4::IDENTITY,
                Some([f64::NAN, 1.])
            )
            .is_err()
    );
    assert!(
        seats
            .put_at([0., 1.6, 0., 1.4], 0, false, DMat4::IDENTITY, None)
            .is_err()
    );
}
