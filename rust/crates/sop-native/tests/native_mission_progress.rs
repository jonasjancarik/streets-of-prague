//! CPU-only real runtime Scope/Receipt and lossless-save carrier. No scene.
#![allow(dead_code, unused_imports)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[allow(dead_code)]
#[path = "../src/native_foot_courier.rs"]
mod native_foot_courier;
#[path = "../src/native_mission_dialog.rs"]
mod native_mission_dialog;
#[allow(dead_code)]
#[path = "../src/native_mission_fetch.rs"]
mod native_mission_fetch;
#[allow(dead_code)]
#[path = "../src/native_mission_handoff.rs"]
mod native_mission_handoff;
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
#[allow(dead_code)]
#[path="../src/native_mission_fire.rs"]
mod native_mission_fire;
#[allow(dead_code)]
#[path = "../src/native_mission_tour.rs"]
mod native_mission_tour;
#[path = "../src/native_motion.rs"]
mod native_motion;
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code)]
#[path = "../src/navigation.rs"]
mod navigation;
#[path = "../src/saves.rs"]
mod saves;
