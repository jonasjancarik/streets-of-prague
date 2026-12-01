use sop_app::mvp::Command;

#[test]
fn walking_goal_level_is_optional_read_only_input() {
    assert!(matches!(
        serde_json::from_str::<Command>(r#"{"op":"walk_route","x":1,"y":2}"#).unwrap(),
        Command::WalkRoute {
            x: 1.,
            y: 2.,
            level: None
        }
    ));
    assert!(matches!(
        serde_json::from_str::<Command>(r#"{"op":"walk_route","x":1,"y":2,"level":-1}"#).unwrap(),
        Command::WalkRoute {
            x: 1.,
            y: 2.,
            level: Some(-1)
        }
    ));
    for level in ["1.5", r#""tunnel""#, "2147483648"] {
        assert!(
            serde_json::from_str::<Command>(&format!(
                r#"{{"op":"walk_route","x":1,"y":2,"level":{level}}}"#
            ))
            .is_err()
        );
    }
}
