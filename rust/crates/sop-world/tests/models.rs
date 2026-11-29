use sop_world::models::Model;
#[test]
fn existing_foreground_models_and_walk_animation() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let avatar = Model::decode(&std::fs::read(root.join("figures.glb")).unwrap(), true).unwrap();
    let car = Model::decode(&std::fs::read(root.join("cars.glb")).unwrap(), false).unwrap();
    assert!(avatar.vertices.len() > 100 && car.vertices.len() > 1000);
    let idle = avatar.bones(0.5, 0.25, 0.);
    let walk = avatar.bones(0.5, 0.25, 1.);
    assert_ne!(idle, walk);
    assert!(walk.iter().flatten().flatten().all(|v| v.is_finite()));
    assert!(
        avatar
            .vertices
            .iter()
            .all(|v| v.joints.iter().all(|&j| j < 64))
    );
}
