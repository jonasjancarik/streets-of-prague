use sop_core::{
    play::{Game, Ground},
    presentation::{self, ModelId, PLAYER, PLAYER_CAR},
};
struct Bridge;
impl Ground for Bridge {
    fn height(&self, _: f64, _: f64) -> f64 {
        2.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
    fn level_height(&self, _: f64, _: f64, level: i32) -> f64 {
        if level == 1 { 9. } else { 2. }
    }
}
#[test]
fn flight_attachment_hierarchy_matches_source_and_excludes_figure_scale() {
    #[derive(serde::Deserialize)]
    struct Frame {
        heading: f64,
        root_position: [f64; 3],
        body_rotation: [f64; 3],
        body_position: [f64; 3],
        canopy_scale: [f64; 3],
        model: [f64; 16],
    }
    #[derive(serde::Deserialize)]
    struct Golden {
        frames: Vec<Frame>,
    }
    let data: Golden =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/canopy.json")).unwrap();
    for f in data.frames {
        let mut g = Game::default();
        g.walker.x = f.root_position[0];
        g.walker.y = -f.root_position[2];
        g.walker.h = f.heading;
        g.walker.z = f.root_position[1] - 2.;
        g.walker.flight_pose = sop_core::flight::FlightPose {
            body_rotation: f.body_rotation,
            body_position: f.body_position,
            canopy_scale: f.canopy_scale,
            canopy_visible: true,
        };
        let source = glam::DMat4::from_cols_array(&f.model);
        for size in [1., 1.35] {
            g.walker.base_scale = size;
            let extracted = presentation::extract(&g, &Bridge);
            let actual = glam::Mat4::from_cols_array_2d(&extracted.canopy.unwrap());
            assert!(actual.abs_diff_eq(source.as_mat4(), 2e-5));
            let expected = source
                * glam::DMat4::from_scale(glam::DVec3::from(f.canopy_scale).recip())
                * glam::DMat4::from_scale(glam::DVec3::splat(size / 1.35));
            assert!(
                glam::Mat4::from_cols_array_2d(&extracted.actors[0].transform.render_matrix())
                    .abs_diff_eq(expected.as_mat4(), 2e-5)
            );
        }
    }
}
#[test]
fn owned_extraction_keeps_actor_support_suspension_and_identity_separate() {
    let mut game = Game::default();
    game.walker_support.level = Some(1);
    game.car_support.level = Some(0);
    game.walker.x = 12.;
    game.walker.y = -8.;
    game.walker.h = 1.37;
    game.walker.speed = 3.;
    game.walker.vx = 1.2;
    game.walker.vy = -0.4;
    game.walker.z = 0.5;
    game.walker.perch = 0.2;
    game.walker.phase = 0.42;
    game.elapsed = 17.;
    game.car.origin = [10., -6., 3.2];
    game.car.axes = [[0.98, 0., 0.2], [0., 1., 0.], [-0.2, 0., 0.98]];
    let frame = presentation::extract(&game, &Bridge);
    let [w, c] = frame.actors;
    assert_eq!((w.id, c.id), (PLAYER, PLAYER_CAR));
    assert_eq!((w.model, c.model), (ModelId::Avatar, ModelId::Hatchback));
    assert_eq!(w.transform.origin, [12., -8., 9.7]);
    assert_eq!(w.horizontal_velocity, [1.2, -0.4]);
    assert!(w.animation.action.is_some());
    assert_eq!(w.support_level, Some(1));
    assert_eq!(c.transform.origin, game.car.origin);
    assert_eq!(c.transform.axes, game.car.axes);
    let model = glam::Mat4::from_cols_array_2d(&w.transform.render_matrix());
    let reference = glam::Mat4::from_translation(glam::Vec3::new(12., 9.7, 8.))
        * glam::Mat4::from_rotation_y(1.37);
    assert!(model.abs_diff_eq(reference, 1e-6));
    game.driving = true;
    game.walker.x = 90.;
    assert!(frame.actors[0].visible);
    assert_eq!(frame.actors[0].transform.origin[0], 12.);
    let driving = presentation::extract(&game, &Bridge);
    assert!(!driving.actors[0].visible && driving.actors[1].visible);
    assert_eq!(driving.actors[0].id, PLAYER);
    game.walker.base_scale = 1.;
    game.car.door = Some([0.3, 0.2, 0.1, 0., 1.2, 1.2, 0., 0.]);
    let scaled = presentation::extract(&game, &Bridge);
    assert_eq!(scaled.actors[1].animation.door_angles, [0.3, 0.2, 0.1, 0.]);
    let a = scaled.actors[0].transform.axes;
    assert!((a[0][0].hypot(a[0][1]) - 1. / 1.35).abs() < 1e-12);
    assert_eq!(a[2][2], 1. / 1.35);
}
