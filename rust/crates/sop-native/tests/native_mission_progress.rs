//! CPU-only real runtime Scope/Receipt and lossless-save carrier. No scene.
#![allow(dead_code, unused_imports)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[path = "../src/native_mission_dialog.rs"]
mod native_mission_dialog;
#[path = "../src/native_mission_host.rs"]
mod native_mission_host;
#[path = "../src/native_mission_hud.rs"]
mod native_mission_hud;
#[path = "../src/native_mission_passenger.rs"]
mod native_mission_passenger;
#[path = "../src/native_mission_progress.rs"]
mod native_mission_progress;
#[path = "../src/native_mission_ready.rs"]
mod native_mission_ready;
#[path = "../src/native_mission_runtime.rs"]
mod native_mission_runtime;
#[path = "../src/native_motion.rs"]
mod native_motion;
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[path = "../src/saves.rs"]
mod saves;
#[allow(dead_code)]
#[path = "../src/native_mission_handoff.rs"]
mod native_mission_handoff;
#[allow(dead_code)]
#[path = "../src/native_foot_courier.rs"]
mod native_foot_courier;
#[allow(dead_code)]
#[path = "../src/navigation.rs"]
mod navigation;
