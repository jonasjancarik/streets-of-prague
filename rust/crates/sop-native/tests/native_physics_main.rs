#[cfg(feature = "rapier-physics")]
#[allow(dead_code)]
#[path = "../src/native_physics/mod.rs"]
mod native_physics;
#[allow(dead_code, unused_imports)]
#[path = "../src/native_physics_main.rs"]
mod native_physics_main;
#[cfg(feature = "rapier-physics")]
#[allow(dead_code)]
#[path = "../src/native_restore_readiness.rs"]
mod native_restore_readiness;
#[allow(dead_code)]
#[path = "../src/streaming/worker_pool.rs"]
mod worker_pool;
#[test]
fn r1_without_compiled_engine_is_explicitly_refused() {
    assert!(native_physics_main::validate_request(false).is_ok());
    assert_eq!(
        native_physics_main::validate_request(true).is_ok(),
        cfg!(feature = "rapier-physics")
    );
}

#[cfg(feature="rapier-physics")]
#[allow(dead_code)]
#[path="../src/native_lamp_post_source.rs"]
mod native_lamp_post_source;
