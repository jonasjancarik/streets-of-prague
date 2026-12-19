mod native_country_places;
mod native_gamepad;
mod native_street_touch;
mod native_touch_timetable;
mod native_overhead_zoom;
mod native_photo;
mod native_photo_main;
mod native_photo_pointer;
mod native_post_main;
mod native_render_targets;
mod native_antialiasing;
mod native_car_probe;
mod native_mirror_main;
mod native_river_mirror_main;
/// Source car environment atlas inputs (kinds of area, per-picture frame).
mod native_car_environment;
mod native_car_environment_main;
mod native_car_shade;
mod assets;
mod audio;
mod benchmark;
mod civil_time;
mod native_launch;
mod native_locale;
mod lighting;
mod native_ambience;
mod native_built_up;
mod native_audio;
mod native_audio_preferences;
mod native_audio_settings;
mod native_controls_help;
mod native_statistics;
mod native_pistol;
mod native_developer;
mod native_picture_tune;
mod native_driving_tune;
mod native_mist_tune;
mod native_web_services;
mod native_visibility;
mod native_loading;
mod native_build_identity;
mod native_update;
mod native_update_main;
mod native_feedback;
mod native_feedback_main;
mod native_pointer;
mod native_links;
mod native_first_person_settings;
mod native_reduced_motion;
mod native_settings_post;
mod native_graphics_settings;
mod native_auto_metrics;
mod native_population_quality;
mod native_simple_people_gpu;
mod native_view_distance;
mod native_bin_assets;
mod native_benches;
#[cfg(feature="rapier-physics")]
mod native_lamp_post_source;
#[cfg(feature="rapier-physics")]
mod native_lamp_posts;
mod native_road_signs;
#[cfg(feature="rapier-physics")]
mod native_wire_poles;
mod native_shelter_effects;
#[cfg(feature="rapier-physics")]
#[allow(dead_code, reason="Strict legacy contracts also remain covered by standalone CPU checks")]
mod native_physics;
mod native_physics_main;
mod native_physics_host;
#[cfg(feature="rapier-physics")]
mod native_r2_host;
#[cfg(feature="rapier-physics")]
mod native_rigid_person_effects;
mod native_sealed_placement;
#[cfg(feature="rapier-physics")]
mod native_r2_police;
#[cfg(feature="rapier-physics")]
mod native_ridden_host;
mod native_bridge_preview;
mod native_urgent;
mod native_physics_io;
mod native_gpu_retirement;
mod native_surface;
mod native_police_gpu;
mod native_contact_audio;
mod native_controlled_view;
mod native_source_hatch;
mod native_crowd;
mod native_country;
mod native_crowd_main;
mod native_crowd_view;
mod native_avatar_donor_data;
mod native_avatar_donors;
mod native_avatar_donors_main;
mod native_service_gpu;
mod native_inspector_view;
mod native_cycle_scene;
#[allow(
    dead_code,
    reason = "Coordinator also exposes focused no-Crowd entry points"
)]
mod native_cycle_view;
mod native_avatar_roles;
#[allow(dead_code)] // Integration owner wires the independent extra-Crowd stream.
mod native_people_view;
mod native_departures;
mod native_departures_io;
mod native_crash_camera;
mod native_transit_random;
#[cfg(feature="rapier-physics")]
mod native_bridge;
mod native_driver_impact;
mod native_desktop;
mod native_follow;
mod native_four_wheel_scene;
mod native_bus_restore;
mod native_startup_stock;
mod native_startup_stock_main;
mod native_start_screen;
mod native_start_poster;
mod native_start_screen_main;
mod native_live_new_game;
mod native_live_new_game_main;
mod native_start_place;
mod native_start_location;
mod native_start_place_main;
mod native_character;
mod native_character_main;
mod native_character_portraits;
mod native_character_portraits_main;
mod native_game_hud;
mod native_live_panel;
mod native_live_status;
mod native_uia;
#[cfg(any(not(windows),test))]
mod native_speech;
mod native_scripted_wait;
mod native_scripted_batch;
mod native_replay_pump;
mod native_scripted_fault;
mod native_scripted_foot_guard;
mod native_scripted_foot_guard_main;
mod native_scripted_avatar_guard;
mod native_minimap;
mod native_masonry_main;
mod native_metals_main;
mod native_finish_main;
mod native_asphalt_main;
mod native_materials;
mod native_pavement_main;
mod native_passages_main;
mod native_setts_main;
mod native_land_use_main;
mod native_mapped_fences;
mod native_street_vegetation;
mod native_street_ironwork;
mod native_castle_horizon;
mod native_street_lamps;
mod native_lamp_shadows;
mod native_lamp_shadows_main;
mod native_generated_lamps;
mod native_lamp_cables;
mod native_vehicle_lights;

impl native_vehicle_lights::PeerView {
    fn pose(self,p:&crate::native_traffic::Pose)->bool {
        self.includes([p.x,p.y],p.height)
    }
}

mod native_tram_lights;
mod native_street_lamps_main;
mod native_sun_shadows;
mod native_static_tram;
mod native_water_jobs;
mod native_water_banks;
mod native_water_main;
mod native_static_tram_jobs;
mod native_static_tram_jobs_main;
mod native_standing_trees;
mod native_cutaway;
mod native_foot_shade;
mod native_close_facades;
mod native_foot_shade_main;
mod native_paint_main;
mod native_shop_signs_main;
mod native_metro;
mod native_footfall;
mod native_metro_network;
mod native_metro_trip;
mod native_metro_arrival;
mod native_onfoot_arrival;
mod native_street_name;
mod native_hospital_arrival;
mod native_metro_trip_main;
mod native_lane_assist;
mod native_satnav;
mod native_satnav_main;
mod native_navigation_indicators;
mod native_steer_guide;
mod native_navigation_map;
mod native_map_search;
mod native_map_search_main;
mod native_map_search_clipboard;
mod native_navigation_line;
mod native_metro_main;
mod native_navigation_io;
mod native_route_interest;
#[allow(dead_code, reason = "Actual mission runtime is wired in the next application slice")]
mod native_mission_passenger;
#[allow(dead_code, reason = "Actual mission runtime is wired in the next application slice")]
mod native_mission_ready;
mod native_mission_carry;
mod native_mission_handoff;
#[cfg(feature="rapier-physics")]
mod native_mission_posts;
mod native_foot_courier;
mod native_mission_walk;
mod native_walk_observation;
mod native_bag_placement;
#[allow(dead_code, reason = "Source mission runtime retains narrow host APIs")]
mod native_mission_runtime;
#[cfg(test)]
mod native_mission_lifecycle_tests;
mod native_mission_tour;
mod native_mission_fetch;
mod native_mission_fire;
mod native_fire_jobs;
#[allow(dead_code, reason = "Source mission UI retains narrow host APIs")]
mod native_mission_dialog;
mod native_mission_portraits;
mod native_mission_portraits_main;
mod native_capture_hdr;
#[allow(dead_code, reason = "Source mission UI retains narrow host APIs")]
mod native_mission_hud;
#[allow(dead_code, reason = "Source mission progress retains explicit receipts")]
mod native_mission_progress;
#[allow(dead_code, reason = "Source mission host retains explicit transitions")]
mod native_mission_host;
mod native_frame_input;
mod native_mission_route;
mod native_motion;
mod native_motion_bridge;
mod native_near_traffic;
mod native_pause_menu;
mod native_weather;
mod native_weather_detail;
mod native_umbrella_picture;
mod native_birds;
mod native_terraces;
mod native_markets;
mod native_umbrellas;
mod native_spray;
mod native_light_fx;
mod native_streaks_main;
mod native_weather_main;
mod native_live_weather;
mod native_person_contacts;
mod native_police;
#[allow(dead_code,reason="Whole ambulance host wiring is assembled in this feature lane")]
mod native_medical_assets;
#[allow(dead_code,reason="Whole ambulance host wiring is assembled in this feature lane")]
mod native_medical_people;
#[allow(dead_code,reason="Whole ambulance host wiring is assembled in this feature lane")]
mod native_medical_pose;
#[allow(dead_code,reason="Whole ambulance host wiring is assembled in this feature lane")]
mod native_medical_phase;
#[allow(dead_code,reason="Whole ambulance host wiring is assembled in this feature lane")]
mod native_medical;
#[allow(dead_code,reason="Whole ambulance host wiring is assembled in this feature lane")]
mod native_medical_view;
mod native_medical_main;
mod native_refuse_main;
mod native_refuse;
mod native_refuse_assets;
mod native_refuse_bins;
mod native_refuse_people;
mod native_refuse_pose;
mod native_refuse_view;
mod native_heavy_road_view;
mod native_heavy_road_main;
mod native_heavy_road_restore;
#[allow(dead_code,reason="Whole Source fire host is being assembled in this isolated feature branch")]
mod native_fire_assets;
#[allow(dead_code,reason="Whole Source fire host is being assembled in this isolated feature branch")]
mod native_fire_people;
#[allow(dead_code,reason="Whole Source fire host is being assembled in this isolated feature branch")]
mod native_fire_pose;
#[allow(dead_code,reason="Whole Source fire host is being assembled in this isolated feature branch")]
mod native_fire;
#[allow(dead_code,reason="Whole Source fire host is being assembled in this isolated feature branch")]
mod native_fires;
mod native_fire_view;
mod native_fire_main;
mod native_fire_interact;
mod native_fire_callbacks;
mod native_service_packets;
mod native_fire_cannon;
#[cfg(feature="rapier-physics")]
mod native_fire_r2;
mod native_city_continuation;
mod native_medical_restore;
mod native_police_restore;
mod native_fire_restore;
#[allow(dead_code,reason="Whole Fire Source phases are being wired in the owned feature tree")]
mod native_fire_sources;
#[allow(dead_code,reason="Whole Source fire emission and callbacks are being wired in this feature tree")]
mod native_fire_particles;
#[cfg(feature="rapier-physics")]
mod native_medical_r2;
mod native_police_assets;
mod native_player_air;
mod native_player_air_main;
mod native_charles_arches;
mod native_charles_programs;
mod native_charles_statues;
mod native_charles_stone;
mod native_police_routes;
mod native_police_view;
mod native_police_interact;
mod native_police_main;
mod native_inspector_main;
mod native_police_metadata;
#[allow(
    dead_code,
    reason = "Owner also exposes focused transition and body APIs for standalone regressions"
)]
mod native_player_vehicle;
mod native_loose_life;
mod native_shared_bikes;
mod native_shared_bikes_data;
mod native_shared_bikes_host;
mod native_shared_bikes_io;
mod native_shared_bikes_ready;
mod native_shared_bikes_ui;
mod native_restore_readiness;
mod native_save_dialog;
mod native_save_transfer;
mod native_save_transfer_host;
mod native_save_transfer_main;
mod native_saved_games;
mod native_signal_placement;
mod native_parking_context;
mod native_parking_job;
mod native_parking_cohort;
mod native_parking_registry;
mod native_parking_main;
mod native_parking_picture;
mod native_scene_stop;
mod native_signal_view;
mod native_signals_io;
mod native_stop_placement;
mod native_stop_view;
mod native_stop_bank;
mod native_stop_bank_io;
mod native_stop_waiting;
mod native_funicular;
mod native_ferries;
mod native_boats;
mod native_boat_camera;
mod native_ferry_camera;
mod native_funicular_passenger;
mod native_stream_wires;
mod native_traffic;
mod native_traffic_take;
mod native_traffic_take_main;
mod native_cycle_take;
mod native_cycle_take_main;
mod native_traffic_audio;
mod native_tram;
#[allow(dead_code,reason="Real service consumer is assembled before its explicit admission flag") ]
mod native_tram_service;
#[allow(dead_code,reason="Real service consumer is assembled before its explicit admission flag") ]
mod native_tram_picture;
#[allow(dead_code)]
mod native_tram_environment;
#[allow(dead_code)]
mod native_tram_assets;
mod native_tram_main;
mod native_transit_input;
mod native_waiting_view;
mod native_fares;
mod native_banner;
mod native_ticket_notice;
mod native_interaction;
mod native_surface_exit;
mod native_passenger_hud;
mod native_tram_driver_main;
mod native_tram_exit;
mod native_foot_injury;
mod native_bus_assets;
mod native_bus_board;
mod native_bus_captions;
mod native_buses;
mod native_taxi;
mod native_bus_main;
mod native_transport_gpu;
mod native_bus_hud;
mod native_bus_passenger;
mod native_vehicle_eye;
mod native_wire_assets;
#[path = "navigation_app.rs"]
mod navigation;
mod presentation;
mod profiling;
mod recovery;
mod saves;
mod streaming;
mod test_server;
use anyhow::{Context, Result};
use clap::Parser;
use native_motion::HostBodies;
use profiling::{Frame, Profiler, Trace, elapsed};
use sop_app::Scene;
use sop_app::mvp::{AudioSettingsAction, Command, FirstPersonSettingsAction, Mvp, PauseMenuAction, SavedGamesAction, SettingsAction};
use sop_core::Camera;
use sop_core::{
    driving::Controls,
    play::{Game, Ground, View},
};
use sop_render::Renderer;
use sop_render::capabilities::Profile;
use sop_render::source_scene::{
    OutputAttachment, OutputFormat, ReadySourceTarget, SourceExtent, SourceProfile,
};
use sop_world::AssetSource;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use streaming::{GroundView, PreparedGround, StreamView, Streaming};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[derive(Parser, Debug)]
#[command(about = "Native Újezd third-person walking and Physical driving MVP")]
struct Options {
    #[command(flatten)]
    launch: native_launch::Launch,
    #[command(flatten)]
    situation: native_launch::Situation,
    /// Start directly without loading, autosaving or offering unsolicited jobs.
    #[arg(long, requires="stream", conflicts_with="resume")]
    go: bool,
    /// Check the published web version on city load and return to visibility.
    #[arg(long, requires="stream", conflicts_with="foundation")]
    check_web_version: bool,
    /// Request a Source job once, when city life is ready.
    #[arg(long, requires_all=["stream","traffic","crowd"], value_parser=native_launch::mission)]
    mission: Option<sop_core::taxi_mission::Family>,
    /// Show the two-line Source dialogue preview on entering the city.
    #[arg(long, requires_all=["stream","traffic","crowd"])]
    dialog: bool,
    #[command(flatten)]
    location: native_start_location::Location,
    /// Source language override for this launch (cs or en).
    #[arg(long)]
    lang: Option<String>,
    /// Source third-person camera override. Takes precedence over --fps.
    #[arg(long)]
    tps: bool,
    /// Source first-person camera override.
    #[arg(long)]
    fps: bool,
    /// Source ?touch. Show touch controls from launch, also usable with the mouse.
    #[arg(long)]
    touch: bool,
    /// Enable the Source developer pistol for this session.
    #[arg(long, hide=true, requires_all=["police","fire_brigade"])]
    developer_pistol: bool,
    /// Opt in to Source development commands. No changes to ordinary sessions.
    #[arg(long, hide=true)]
    developer_controls: bool,
    /// Source ?guide=off hides the steering forecast without changing input.
    #[arg(long, default_value = "on", action = clap::ArgAction::Set, value_parser = clap::builder::BoolishValueParser::new())]
    guide: bool,
    /// Source graphics preset for this session. Keeps the stored preset intact.
    #[arg(long,value_parser=parse_graphics_choice)]
    graphics:Option<sop_app::persistence::graphics::Choice>,
    /// Source water override for this launch.
    #[arg(long,value_parser=clap::builder::BoolishValueParser::new())]
    water:Option<bool>,
    /// Source roof clutter override, retained across preset and device changes.
    #[arg(long,value_parser=clap::builder::BoolishValueParser::new())]
    clutter:Option<bool>,
    /// Source ?dpr: fix the world pixel ratio for this run, leaving HUD/input alone.
    #[arg(long)]
    dpr:Option<f64>,
    /// Source ?headingup experiment. Turn the overhead map with the vehicle.
    #[arg(long,alias="headingup")]
    heading_up:bool,
    /// Source developer switch. Hold Space overhead to watch a live arrival.
    #[arg(long)]
    watch_transit:bool,
    #[arg(long, default_value = "../public/data/ujezd_now")]
    data: String,
    /// Existing explicit address lookup provider; switchable without a rebuild.
    #[arg(long,value_parser=native_map_search::endpoint)]
    geocoding_endpoint:Option<String>,
    #[arg(long, default_value = "2_1")]
    tile: String,
    /// tile, top, eye, or a live latitude,longitude,[altitude,]height,tilt,heading camera.
    #[arg(long, default_value="tile", allow_negative_numbers=true)]
    camera: String,
    /// Map east,north start or diagnostic camera; streamed resume uses its saved location.
    #[arg(long, value_delimiter = ',')]
    at: Vec<f64>,
    /// Compass bearing for the eye-height diagnostic camera (0 north, 90 east)
    #[arg(long, default_value_t = 0.0)]
    heading: f64,
    #[arg(long)]
    capture: Option<PathBuf>,
    /// Exit after this many presented frames (0: interactive)
    #[arg(long, default_value_t = 0)]
    frames: u64,
    /// Exercise resize, minimize/restore, suspend/resume; exit after capture
    #[arg(long)]
    lifecycle_smoke: bool,
    #[arg(long)]
    inspect: bool,
    /// Native direct-draw baseline, or portable layout/limits diagnostic
    #[arg(long, default_value="native", value_parser=["native", "portable"])]
    profile: String,
    /// Run the Stage 1 single-tile diagnostic instead of the playable MVP
    #[arg(long)]
    foundation: bool,
    /// Stage 4 tile streaming; the bounded Stage 3 baseline stays the default.
    #[arg(long)]
    stream: bool,
    /// Authenticated Source-generated country corridor on the original map domain.
    #[arg(long, requires="stream", requires="countryside_archive", conflicts_with="dynamic_countryside")]
    countryside_cache:Option<String>,
    /// Shipped archive path/URL, or protomaps:live for developer-only daily
    /// HTTPS ranges with --dynamic-countryside (including --anywhere).
    #[arg(long, requires="stream")]
    countryside_archive:Option<String>,
    /// Generate real country tiles from the authenticated PMTiles archive as needed.
    #[arg(long, requires="stream", requires="countryside_archive")]
    dynamic_countryside:bool,
    /// Optional local Terrarium root; missing cells use the canonical Source endpoint.
    #[arg(long, requires="dynamic_countryside")]
    countryside_elevation:Option<String>,
    /// Source anywhere latitude,longitude on the same zero-grid map domain.
    #[arg(long, num_args=1..=2, value_delimiter=',', allow_negative_numbers=true, requires="dynamic_countryside", conflicts_with="resume")]
    anywhere:Vec<f64>,
    /// Fraction of August grass drying already visible in mid-July (Source ?straw).
    #[arg(long, default_value="1", allow_negative_numbers=true, value_parser=native_land_use_main::parse_straw)]
    straw: f64,
    /// Optional offline source facade cache directory or URL; missing tiles keep coarse buildings.
    #[arg(long, requires = "stream")]
    facade_cache: Option<String>,
    /// Preview ordinary city traffic with the currently connected native actors.
    #[arg(long, requires = "stream")]
    traffic: bool,
    /// First source civilian on the real footway graph, alongside live traffic.
    #[arg(long, requires = "traffic")]
    crowd: bool,
    /// Source crowd quality factor beyond the protected150-person floor.
    #[arg(long,requires="crowd")]
    crowd_factor:Option<f64>,
    /// Previously selected Source Custom factor used to size its constructor room.
    #[arg(long,requires="crowd")]
    crowd_room:Option<f64>,
    /// Preview real cycle riders and ejection beside the first civilian.
    #[arg(long, requires_all = ["crowd", "source_atmosphere"])]
    cycles: bool,
    /// Bounded one-star real patrol/officer/arrest profile; higher responses open.
    #[arg(long, requires_all=["cycles","near_traffic_cache"])]
    police: bool,
    /// Genuine Source ambulance dispatch, two-person care and owned R2 body.
    #[arg(long,requires="police")]
    ambulances:bool,
    /// Actual Source fire response, three-person crews and owned water cannon.
    #[arg(long,requires="police")]
    fire_brigade:bool,
    /// Actual Source Garbage rounds and two genuine dustmen.
    #[arg(long,requires="police")]
    refuse:bool,
    /// Actual Source helipads and player Choppers on the single Rapier Scene.
    #[arg(long,requires_all=["stream","cycles","near_traffic_cache"])]
    player_helicopters:bool,
    /// NativeKnown actual complete scheduled tram passenger service.
    #[arg(long,requires_all=["police","tram_model_cache"])]
    trams:bool,
    /// NativeKnown actual complete-feed Bus/Minibus passenger service.
    #[arg(long,requires_all=["police","departures","bus_model_cache"])]
    buses:bool,
    /// Existing authentic two-body and complete compressed route-caption bank.
    #[arg(long,requires="buses")]
    bus_model_cache:Option<PathBuf>,
    /// Complete source-generated five-kind/full-route tram cache.
    #[arg(long,requires="trams")]
    tram_model_cache:Option<PathBuf>,
    /// Optional source-generated close traffic pages; missing/rejected keeps far bodies.
    #[arg(long, requires = "traffic")]
    near_traffic_cache: Option<PathBuf>,
    /// Optional local source bus catalogue and declared timetable shards.
    #[arg(long, requires = "stream")]
    departures: Option<PathBuf>,
    /// Source-generated bounded StopSign cache for that exact bus catalogue.
    #[arg(long, requires_all = ["departures", "source_atmosphere"])]
    stop_sign_cache: Option<PathBuf>,
    /// Full-map Source StopSign range bank with fixed label/print residency.
    #[arg(long, requires_all=["departures","source_atmosphere"],conflicts_with="stop_sign_cache")]
    stop_bank_cache:Option<PathBuf>,
    /// Actual Petřín and NH funicular passenger services, one common transit clock.
    #[arg(long,requires_all=["police","funicular_model_cache","source_atmosphere"])]
    funiculars:bool,
    /// Genuine PID ferries using the same clock, water and passenger controls.
    #[arg(long,requires_all=["police","ferry_model_cache","source_atmosphere"])]
    ferries:bool,
    #[arg(long,requires_all=["ferries","boat_model_cache"])]
    boats:bool,
    #[arg(long)]
    boat_model_cache:Option<PathBuf>,
    #[arg(long)]
    ferry_model_cache:Option<PathBuf>,
    /// Real stop queues on the existing bounded civilian/identity owner.
    #[arg(long, requires_all=["crowd","police"])]
    stop_waiting:bool,
    #[arg(long,requires="funiculars")]
    funicular_model_cache:Option<PathBuf>,
    /// Opt-in source base lighting/HDR grade; incomplete BaseLightingNoPost profile.
    #[arg(long, requires = "stream", conflicts_with_all = ["foundation", "benchmark"])]
    source_lighting: bool,
    /// Opt-in source fog/dome plus base lighting (view 400); remaining effects are separate.
    #[arg(long, requires = "stream", conflicts_with_all = ["foundation", "benchmark"])]
    source_atmosphere: bool,
    /// Source High/Ultra glow, dark corners and street-view motion blur on the
    /// atmosphere profile: `tier` (its High default), or `?post=on|off` for one run.
    #[arg(long,default_value="tier",value_parser=["tier","on","off"])]
    post:String,
    /// Settings "Motion blur when driving"; `full` is Source `?motionblur=full`.
    #[arg(long,default_value="on",value_parser=["on","off","full"])]
    motion_blur:String,
    /// Custom ambient shading (Source GTAO + denoise): `tier` follows the Custom
    /// setting (Source default off), or Source `?ao=off|on|1|2|3` for one run.
    #[arg(long,default_value="tier",value_parser=["tier","off","on","1","2","3"])]
    ao:String,
    /// What the wet streets reflect (Source `?reflections=`): `tier` follows the
    /// saved setting (Source default `lights`); `mirror` is the Full mirror.
    #[arg(long,default_value="tier",value_parser=["tier","none","lights","mirror"])]
    reflections:String,
    /// Source light blocking: 0 off, 1 soft cars, 2 cars, 3 people/trams/posts too.
    #[arg(long,value_parser=clap::value_parser!(u8).range(0..=3))]
    lamp_shadows:Option<u8>,
    /// Source beta local volume banks; default sheets remain available.
    #[arg(long)]
    mist_mode:Option<sop_render::local_mist::Mode>,
    /// Explicit historical R1 foundation qualification; normal Source play uses R2.
    #[arg(long, requires="stream")]
    rapier_r1: bool,
    /// Explicit full R2 qualification; also the normal streamed Source default.
    #[arg(long, requires="rapier_r1")]
    rapier_r2: bool,
    #[arg(long, default_value = "../public")]
    assets: String,
    #[arg(long)]
    test_port: Option<u16>,
    /// Advance simulation only through the opt-in test API
    #[arg(long)]
    scripted: bool,
    /// Draw even fully hidden street chunks (Source ?cull=0 comparison).
    #[arg(long)]
    no_street_culling: bool,
    /// Silent scripted correctness only: reduce preview redraws, not physics steps.
    #[arg(long, requires = "scripted")]
    test_render_hz: Option<f64>,
    /// Silent scripted correctness only: bounded event-turn budget, never dt/count.
    #[arg(long, requires_all=["scripted","mute"], value_parser=clap::value_parser!(u16).range(25..=250))]
    test_step_budget_ms: Option<u16>,
    /// Reproduce a recorded first-start instant in silent scripted runs only.
    #[arg(long, requires_all=["scripted","mute"])]
    test_initial_time_ms: Option<i64>,
    /// Replay the independent randomStart draw through ordinary place selection.
    #[arg(long, requires_all=["scripted","mute","test_port"], conflicts_with_all=["at","resume"])]
    test_place_entropy: Option<u64>,
    /// Include controls and session checkpoints for bounded silent input replays.
    #[arg(long, requires_all=["scripted","mute","test_port"])]
    test_replay_trace: bool,
    /// Stop the silent replay pump at an exact real tram publication before first input.
    #[arg(long, requires_all=["test_replay_trace","test_initial_time_ms","test_render_hz","trams","stream"],
          value_parser=clap::value_parser!(u16).range(1..=4096))]
    test_startup_publications: Option<u16>,
    /// Repeat the diagnostic publication gate on an actual saved-game scene commit.
    #[arg(long, requires="test_startup_publications",
          value_parser=clap::value_parser!(u16).range(1..=4096))]
    test_reload_publications: Option<u16>,
    /// Include a fresh route to the current walking pin in this completed step.
    #[arg(long, requires="test_startup_publications",
          value_parser=clap::value_parser!(u64).range(1..))]
    test_walk_query_step: Option<u64>,
    /// Robustness runs only. Never accepted by an ordinary player launch.
    #[arg(long, requires_all=["scripted","mute","test_port","test_replay_trace"],
          value_parser=clap::value_parser!(u32).range(1..2147483647))]
    test_session_seed: Option<u32>,
    /// Replay only the pre-resume population's civil instant for live diagnostics.
    /// The save, wall clock, mixer and all real-time ticks still use normal paths.
    #[arg(long, requires_all=["test_port","metrics_out","resume"], conflicts_with_all=["scripted","mute","test_initial_time_ms"])]
    profile_population_time_ms: Option<i64>,
    /// Retain the prior queue self-redraw policy for a controlled scripted A/B.
    #[arg(long, requires_all=["scripted","mute","test_render_hz"])]
    test_queue_redraw: bool,
    #[arg(long)]
    mute: bool,
    /// Opt-in native save profile. Diagnostics never touch a user's saves by default.
    #[arg(long)]
    save_dir: Option<PathBuf>,
    /// Resume a source slot from the explicit profile (for example auto).
    #[arg(long, requires = "save_dir")]
    resume: Option<String>,
    #[arg(long, default_value_t = 1280)]
    width: u32,
    #[arg(long, default_value_t = 800)]
    height: u32,
    /// Write native qualification diagnostics on exit (no blocking readback in play).
    #[arg(long)]
    metrics_out: Option<PathBuf>,
    #[arg(long,default_value="gpu",value_parser=["basic","cpu","gpu"])]
    diagnostics: String,
    #[arg(long,value_parser=["walk","drive","transitions"])]
    benchmark: Option<String>,
    #[arg(long, default_value_t = 30.)]
    seconds: f64,
    /// Explicit backend for matched presentation profiles. Auto keeps wgpu defaults.
    #[arg(long,default_value="auto",value_parser=["auto","vulkan","dx12"])]
    gpu_backend: String,
    /// Include debug information in shader builds (DX12 skips optimization).
    /// Backend and indirect-call validation stay enabled in either mode.
    #[arg(long,default_value_t=cfg!(debug_assertions))]
    debug_shaders: bool,
    /// Try the matching Source bridge survey for this streamed map.
    #[arg(long)]
    bridgesurfaces: bool,
    /// Also try Prague station tracks after accepting its bridge survey.
    #[arg(long)]
    stationtracks: bool,
    #[command(flatten)]
    road_surveys: native_bridge_preview::RoadSurveys,
    /// Hide surveyed transmission lines on maps that provide power.json.
    #[arg(long)]
    nopower: bool,
    /// Source start/continue/new-game screen: `auto` shows it on ordinary
    /// interactive launches (not scripted/test API/capture/benchmark/--resume);
    /// `on` opts a scenario in to the same keys; `off` keeps the direct start.
    #[arg(long,default_value="auto",value_parser=["auto","on","off"])]
    start_screen: String,
    #[arg(long,default_value="fifo",value_parser=["fifo","immediate","mailbox"])]
    present: String,
    /// Timer calibration only; repeats identical world draws without changing gameplay.
    #[arg(long, default_value_t = 1)]
    diagnostic_repeat: u32,
    /// Qualification-only, one marked main-thread delay to verify hitch accounting.
    #[arg(long, default_value_t = 0)]
    diagnostic_stall_ms: u64,
}

fn parse_graphics_choice(value:&str)->Result<sop_app::persistence::graphics::Choice,String>{
    sop_app::persistence::graphics::Choice::parse(value)
        .ok_or_else(||"expected auto, ultra, high, medium, low, lowest or custom".to_owned())
}
impl Options {
    fn initial_session_random(&self) -> sop_core::random::SessionRandom {
        let rng = self.test_session_seed.map_or_else(Default::default, |seed|
            sop_core::random::SessionRandom::from_seed(seed).expect("validated session seed"));
        if self.test_startup_publications.is_some() {
            rng.with_trace(sop_world::asset_hash::sha256)
        } else { rng }
    }
    fn drawn_graphics(&self,inputs:&sop_app::persistence::graphics::Effective)->sop_app::persistence::graphics::Effective{
        let mut drawn=*inputs;
        drawn.clutter=self.clutter.unwrap_or(inputs.clutter);
        drawn
    }
    /// Resolve BEFORE any asset, World/IR, Scene or actor planning. The two
    /// existing flags remain the only dispatch consumed by those real owners.
    fn resolve_road_physics(&mut self,compiled:bool)->Result<()>{
        if self.stream&&!self.rapier_r1&&!self.rapier_r2{
            anyhow::ensure!(compiled,"Streamed Source gameplay requires Rapier R2; build sop-native with --features rapier-physics (the normal default), or use the declared foundation/demo mode");
            self.rapier_r1=true;self.rapier_r2=true;
        }
        anyhow::ensure!(!self.rapier_r1||self.rapier_r2||self.source_atmosphere,"Historical --rapier-r1 qualification requires --source-atmosphere");
        anyhow::ensure!(!(self.ambulances||self.fire_brigade||self.refuse||self.player_helicopters)||self.rapier_r2,"Source responders/player aircraft require the complete Rapier R2 owner");
        Ok(())
    }
    fn country_centre(&self) -> Result<Option<[f64;2]>> {
        match self.anywhere.as_slice() {
            [] => Ok(None),
            &[lat, lon] if (-89. ..89.).contains(&lat) && (-179. ..179.).contains(&lon) => Ok(Some([lat,lon])),
            _ => anyhow::bail!("--anywhere requires latitude,longitude within the Source projection"),
        }
    }
    fn validate_resume(&self) -> Result<()> {
        anyhow::ensure!(
            self.resume.is_none()
                || (!self.foundation
                    && self.benchmark.is_none()
                    && (self.at.is_empty() || self.stream)),
            "--resume with --at requires streamed play; foundation and benchmarks are separate"
        );
        anyhow::ensure!(!self.rapier_r1||!self.police||self.rapier_r2,"Rapier police/bus contacts require --rapier-r2");
        Ok(())
    }
}

/// Both loader and live installation use the same validated save-first choice.
fn startup_position(at: &[f64], saved: Option<[f64; 2]>) -> Option<[f64; 2]> {
    saved.or_else(|| at.try_into().ok())
}
enum Event {
    PublishedVersion(Box<native_update::Finished>),
    MapSearch(Box<native_map_search::Finished>),
    MapPaste(native_map_search::Paste, Option<String>),
    ParkingPlacement(Box<native_parking_main::PlacementFinished>),
    ParkingPictureReady(Box<native_parking_picture::Finished>),
    ParkingReady(Box<native_parking_job::ResultKind>),
    LiveWeather(native_live_weather::Completed),
    MedicalPrepared(Box<native_medical_main::Completed>),
    RefusePrepared(Box<native_refuse_main::Completed>),
    HeavyRoadPrepared(Box<native_heavy_road_main::Completed>),
    FirePrepared(Box<native_fire_main::Completed>),
    PoliceTracksReady(Box<native_police_main::TrackCompleted>),
    PoliceAssetsReady(Result<(Arc<native_police_assets::Assets>,sop_world::streaming::TemporaryCpu),String>),
    PlayerAirAssetsReady(native_player_air_main::Completed),
    CharlesArchesReady(native_charles_arches::Completed),
    CharlesStatuesReady(native_charles_statues::Completed),
    CharlesStoneReady(native_charles_stone::Completed),
    Loaded(Arc<Scene>),
    LoadedMvp(
        Arc<Mvp>,
        native_start_location::Targets,
        Vec<audio::Clip>,
        Option<Box<sop_world::tile_job::PreparedTile>>,
        Option<saves::restore::Resume>,
        Option<Arc<[u8]>>,
        Option<Arc<sop_world::models::avatar::PreparedAvatar>>,
        Option<Result<Box<native_near_traffic::Prepared>, String>>,
        Option<Arc<native_cycle_view::CycleAssets>>,
        Option<Arc<native_people_view::Assets>>,
        Option<Result<Box<native_departures_io::Loaded>, String>>,
        Option<Result<Arc<native_bin_assets::Prepared>, String>>,
        Option<Result<Arc<sop_world::models::signal_heads::PreparedSignalHeads>, String>>,
        sop_world::terraces::Terraces,
        Option<Result<Arc<native_metro::Prepared>, String>>,
        Option<Result<Arc<native_street_lamps::Loaded>,String>>,
    ),
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="No-feature Work is uninhabited; no cook event can be constructed"))]
    PhysicsCook(Box<native_physics_main::Finished>),
    #[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="No-feature Work is uninhabited; no cook event can be constructed"))]
    PhysicsCookFailed(native_physics_main::Key,String),
    ColdDonor(Box<streaming::ColdDonor>),
    StreamPhysicsTile(bool, Box<native_physics_io::TileFinished>),
    PhysicsUpgrade(Box<streaming::UpgradeFinished>),
    StreamTile(
        bool,
        sop_world::streaming::Ticket,
        Result<sop_world::tile_job::PreparedTile, String>,
        Option<Arc<native_physics_main::MapScope>>,
    ),
    StreamWires(Box<native_stream_wires::Finished<sop_world::streaming::TemporaryCpu>>),
    StreamWiresFailed(native_stream_wires::CompletionKey, String),
    StreamWater(Box<native_water_jobs::Finished<sop_world::streaming::TemporaryCpu>>),
    StreamWaterFailed(native_water_jobs::Key,String),
    StreamStaticTram(Box<native_static_tram_jobs::Finished<sop_world::streaming::TemporaryCpu>>),
    StreamStaticTramFailed(native_static_tram_jobs::Key,String),
    StreamFootShade(Box<native_foot_shade::Finished<sop_world::streaming::TemporaryCpu>>),
    StreamFootShadeFailed(native_foot_shade::Key,String),
    CloseFacade(Box<native_close_facades::Finished>),
    CountryPlaces(Box<native_country_places::Finished>),
    NavigationMetadata(Box<navigation::MetadataFinished>),
    NavigationMetadataFailed(navigation::MetadataKey, String),
    SignalsReady(native_signals_io::Completed),
    MetroPrint(native_metro::Completion),
    MetroTripReady(native_metro_trip::JobKey, Result<native_metro_network::Finished>),
    CrowdFootfallReady(native_crowd_main::FieldKey, Result<native_footfall::Finished>),
    MissionPlacesReady(Result<Arc<sop_core::taxi_mission::Places>, String>),
    MissionSightsReady(Result<Arc<sop_core::taxi_mission::Places>,String>),
    SharedBikesPrepared(Result<Option<Arc<native_shared_bikes_data::Catalogue>>,String>),
    Command(Command, tokio::sync::oneshot::Sender<serde_json::Value>),
    ColdAdapter(wgpu::Adapter),
    ColdPage(Box<native_loading::Page>),
    Ready(u64, Box<Gpu>),
    Failed(Option<u64>, String),
    Saved(saves::Written, Option<native_live_new_game::Stamp>),
    RestorePlaced(Result<[f64; 2], String>),
    HospitalPlaced(u32, Result<[f64; 2], String>),
    AmbienceReady(Result<Box<native_ambience::Prepared>, String>),
    TramReady(Result<Arc<audio::TramBank>, String>),
    TramServicePrepared(Box<native_tram_main::Completed>),
    BusServicePrepared(Box<native_bus_main::Completed>),
    StopBankPrepared(Box<native_stop_bank_io::Completed>),
    StopImagePrepared(Box<native_stop_bank::Completed>),
    FunicularPrepared(Box<native_funicular::Completed>),
    FerriesPrepared(Box<native_ferries::Completed>),
    BoatsPrepared(Box<native_boats::Completed>),
    BusCaptionPrepared(Box<native_bus_captions::Completed>),
    MenuLoadRead(u64, Result<Box<saves::restore::Resume>, saves::load::Error>),
    /// Start screen: Source `auto` slot card (read-only worker).
    StartSaveRead(u64,u32,sop_app::start::Saved),
    /// Start screen Continue: the same worker read/admission as the in-game Load.
    StartContinueRead(u64, Result<Box<saves::restore::Resume>, saves::load::Error>),
    /// Start screen Character: one worker-prepared actual body (or its error).
    CharacterPrepared(u64, Result<native_character_main::Prepared, String>),
    /// Start screen Character picker: decoded Source portraits (or errors).
    MissionPortraitDecoded(Box<native_mission_portraits::Decoded>),
    PortraitsDecoded(Box<native_character_portraits::Decoded<native_character_portraits_main::Credit>>),
    MenuLoadWritten(
        u64,
        Result<Arc<sop_app::persistence::SaveData>, saves::load::Error>,
    ),
    SaveCatalog(u64, saves::catalog::Catalog),
    SaveDeleted(u64, Result<(), String>),
    NewGameAutoCleared(native_live_new_game::Stamp, Result<(), String>),
    SaveTransfer(native_save_transfer_host::Completion),
}
struct MenuCandidate {
    semantic_sources:native_fire_sources::Candidate,
    ids: Option<sop_core::city_identity::CityIds>,
    buses:Option<Box<native_buses::State>>,
    prepared: native_live_new_game_main::Session,
    mission_seed: Result<saves::mission::Seed,saves::mission::Unavailable>,
    poses: presentation::ForegroundPoses,
    player: native_player_vehicle::NativePlayerVehicle,
    traffic: Option<native_traffic::NativeTraffic>,
    motion: Option<(
        native_motion::NativeMotion,
        native_motion_bridge::NativeMotionBridge,
    )>,
    appearance: Option<presentation::ControlledAppearance>,
    bodies: Option<presentation::BodyFrame>,
    original_transform: Option<sop_core::presentation::Transform>,
    controlled_view: native_controlled_view::State,
    source_hatch: Option<Box<native_source_hatch::State>>,
    car_key: Option<u64>,
    cycles: Option<native_cycle_view::CycleView>,
    startup_contacts: Option<(native_crowd::NativeCrowd,native_motion_bridge::cycles::NativeCycleContacts,native_person_contacts::NativePersonContacts)>,
    startup_random: Option<(u64,sop_core::random::SessionRandom)>,
    trams: Option<native_tram_main::Candidate>,
    shared_bikes:Option<Box<native_shared_bikes::NativeSharedBikes>>,
    startup: bool,
    epoch: u32,
    written: bool,
    write_started: bool,
}
#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum CockpitBody {
    Police(sop_core::city_identity::CityActorId),
    OriginalHatch,
    City(sop_core::city_identity::CityActorId),
    Medical(sop_core::city_identity::CityActorId),
    Fire(sop_core::city_identity::CityActorId),
    Bus(sop_core::city_identity::CityActorId),
    Heavy(sop_core::city_identity::CityActorId),
}
#[derive(Clone, Copy)]
struct Cockpit {
    body: CockpitBody,
    frame: native_vehicle_eye::Frame,
}
struct CityView<'a> {
    peers: native_vehicle_lights::PeerView,
    held:bool,
    entry: Option<&'a mut native_traffic_take::Pending>,
    /// Source CarPool.areaOf (reflections.ts kindAt) and the ground it reads.
    areas: &'a mut native_car_environment_main::CarAreas,
    ground: Option<&'a GroundView<'a>>,
    camera: Option<Camera>,
    width: u32,
    height: u32,
    street: bool,
    car_reach: f32,
    lamps_on: bool,
    weather: sop_core::weather::Conditions,
    cockpit: Option<CockpitBody>,
    player: Option<&'a sop_render::near_city_cars::player::DrivenInstance>,
}
struct Gpu {
    software_graphics: bool,
    // Drain the single pending presentation wait before renderer teardown.
    surface: native_surface::Surface,
    renderer: Renderer,
    minimap_publication: native_minimap::Publication,
    config: wgpu::SurfaceConfiguration,
    depth: Option<wgpu::TextureView>,
    source_target: Option<ReadySourceTarget>,
    resolution:sop_render::render_resolution::Resolution,
    device_ratio:f64,
    sky_source: Option<Arc<sop_render::sky_admission::CanonicalSkyTextures>>,
    display_source: Option<Arc<sop_render::display_textures::CanonicalDisplayTextures>>,
    facade_atlas_source: Option<Arc<sop_render::facade_atlas::CanonicalFacadeAtlas>>,
    masonry_source: Option<Arc<sop_render::masonry_mask::CanonicalMasonryMask>>,
    asphalt_source:Option<Arc<sop_render::native_asphalt::assets::Prepared>>,
    water_source:Option<Arc<sop_render::mapped_water::assets::Prepared>>,
    mapped_fences_source:Option<Arc<sop_render::mapped_fences::assets::Prepared>>,
    street_vegetation_source:Option<Arc<sop_render::street_vegetation::assets::Prepared>>,
    ironwork_source:Option<native_street_ironwork::Images>,
    castle_source:Option<native_castle_horizon::Source>,
    pavement_source:Option<Arc<sop_render::pavement_assets::Prepared>>,
    passage_source:Option<Arc<sop_render::native_passages::assets::Prepared>>,
    setts_source:Option<Arc<sop_render::native_setts::assets::Prepared>>,
    standing_source:Option<Arc<sop_world::models::standing_trees::PreparedTrees>>,
    standing_pixels:Option<Arc<sop_render::standing_trees::assets::Prepared>>,
    standing_wood:Option<native_standing_trees::Wood>,
    shop_signs_source: Option<Arc<sop_render::shop_signs::PreparedShopSigns>>,
    near_traffic_error: Option<String>,
    masonry_error: Option<String>,
    metals_error: Option<String>,
    finish_error: Option<String>,
    asphalt_error:Option<String>,
    pavement_error:Option<String>,
    passage_error:Option<String>,
    setts_error:Option<String>,
    land_use_error:Option<String>,
    mapped_fences_error:Option<String>,
    static_tram_error:Option<String>,
    water_error:Option<String>,
    standing_error:Option<String>,
    foot_shade_error:Option<String>,
    paint_error: Option<String>,
    shop_signs_error: Option<String>,
    formed_sedan_error: Option<String>,
    formed_coupe_error: Option<String>,
    bin_error: Option<String>,
    signal_head_error: Option<String>,
    metro_error: Option<String>,
    traffic_driver_error: Option<String>,
    // Drop order is intentional: Renderer above retires before these permits.
    target_credit:Option<native_render_targets::Credit>,
    target_failed_credit:Option<native_render_targets::Credit>,
    aa_failed_credit:Option<native_antialiasing::Credit>,
    auxiliary_credit:Option<native_graphics_settings::AuxiliaryCredit>,
    auto_metrics:Option<native_auto_metrics::Metrics>,
    city_people_credit: Option<native_gpu_retirement::CityPeopleCredit>,
    foreground_credit:Option<native_service_gpu::Credit>,
    foreground_candidate_credit:Option<native_service_gpu::Credit>,
    bridge_programs: native_charles_programs::Warm,
    donor_credit:Option<native_avatar_donors::GpuCredit>,
    service_credit:[Option<native_service_gpu::Credit>;4],
    service_candidate_credit:[Option<native_service_gpu::Credit>;4],
    simple_people_credit:Option<native_simple_people_gpu::Credit>,
    ironwork_credit:Option<native_street_ironwork::GpuCredit>,
    castle_credit:Option<native_castle_horizon::Credit>,
    police_credit:Option<native_police_gpu::Credit>,
    police_air_credit:Option<native_police_gpu::AirCredit>,
    police_air_failed_credit:Option<native_police_gpu::AirCredit>,
    indicator_credit: Option<native_navigation_indicators::Credit>,
    parking_picture_cpu:Option<sop_world::streaming::TemporaryCpu>,
    parking_picture_gpu:Option<sop_world::streaming::TemporaryGpu>,
}
impl Gpu {
    fn destroy_device(&mut self) {
        self.surface.retire();
        self.bridge_programs.retire();
        self.renderer.device.destroy();
    }
    fn resize<T>(&mut self, size: PhysicalSize<u32>, runtime: &tokio::runtime::Runtime,cache:Option<&sop_world::streaming::Cache<T>>,device_ratio:f64) -> Result<()> {
        self.resize_resolution(size,runtime,cache,device_ratio,self.resolution)
    }
    fn resize_resolution<T>(&mut self,size:PhysicalSize<u32>,runtime:&tokio::runtime::Runtime,cache:Option<&sop_world::streaming::Cache<T>>,device_ratio:f64,resolution:sop_render::render_resolution::Resolution)->Result<()>{
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        if self.renderer.source_scene().is_some(){
            let extent=resolution.extent(SourceExtent::new(size.width,size.height)?,device_ratio)?;
            if self.source_target.as_ref().is_none_or(|t|t.extent()!=extent){self.replace_source_target(extent,cache,runtime)?;}
        }
        // Surface mutation follows successful complete target preparation.
        self.config.width=size.width;self.config.height=size.height;self.device_ratio=device_ratio;self.resolution=resolution;
        self.surface.configure(&self.renderer.device,&self.config)?;
        self.depth = if self.source_target.is_some() {
            None
        } else {
            Some(
                self.renderer
                    .texture(size.width, size.height, true)
                    .create_view(&Default::default()),
            )
        };
        tracing::info!(width = size.width, height = size.height, "surface resized");
        Ok(())
    }
    fn output_format(&self) -> Result<OutputFormat> {
        match self.config.format.remove_srgb_suffix() {
            wgpu::TextureFormat::Bgra8Unorm => Ok(OutputFormat::Bgra8Unorm),
            wgpu::TextureFormat::Rgba8Unorm => Ok(OutputFormat::Rgba8Unorm),
            _ => anyhow::bail!("source UNORM surface format unsupported"),
        }
    }
    fn output_view(&self, texture: &wgpu::Texture) -> Result<wgpu::TextureView> {
        Ok(texture.create_view(&wgpu::TextureViewDescriptor {
            format: if self.source_target.is_some() {
                Some(self.output_format()?.format())
            } else {
                None
            },
            ..Default::default()
        }))
    }
}
enum MissionRequest {
    Run(native_mission_host::Action),
    Exchange,
}
#[cfg(feature="rapier-physics")]
impl native_mission_fetch::PlacementQueries for native_r2_host::TramContactsCell<'_,'_>{
    fn region(&self,epoch:u64,bounds:[[f64;2];2])->std::result::Result<bool,sop_core::taxi_mission::Error>{native_mission_fetch::PlacementQueries::region(&**self.0.borrow(),epoch,bounds)}
    fn clear(&self,epoch:u64,car:&sop_core::driving::Car,matrix:[[f64;4];4])->std::result::Result<bool,sop_core::taxi_mission::Error>{native_mission_fetch::PlacementQueries::clear(&**self.0.borrow(),epoch,car,matrix)}
}
impl native_mission_fetch::PlacementQueries for native_physics_main::State {
    fn region(&self,epoch:u64,bounds:[[f64;2];2])->Result<bool,sop_core::taxi_mission::Error>{self.car_placement_region_ready(epoch,bounds).map_err(|_|sop_core::taxi_mission::Error::Unready("mission actual collider region"))}
    fn clear(&self,epoch:u64,car:&sop_core::driving::Car,matrix:[[f64;4];4])->Result<bool,sop_core::taxi_mission::Error>{self.car_placement_clear(epoch,car,matrix).map_err(|_|sop_core::taxi_mission::Error::Invalid("mission authenticated collider query"))}
}
struct App {
    police: native_police_main::State,
    player_air:native_player_air_main::State,
    charles_arches:native_charles_arches::State,
    charles_statues:native_charles_statues::State,
    charles_stone:native_charles_stone::State,
    medical:native_medical_main::State,
    refuse:native_refuse_main::State,
    heavy_roads:native_heavy_road_main::State,
    fire:native_fire_main::State,
    service_packets:Option<native_service_packets::Packets>,
    city_continuation:Option<native_city_continuation::CityContinuation>,
    contact_prefix:Option<native_city_continuation::ContactPrefix>,
    contact_record:Option<sop_core::network::GraphMemory>,
    hatch_picture_credit:Option<sop_world::streaming::TemporaryCpu>,
    options: Options,
    runtime: tokio::runtime::Runtime,
    proxy: EventLoopProxy<Event>,
    display: winit::event_loop::OwnedDisplayHandle,
    window: Option<Arc<Window>>,
    live_status: native_uia::Live,
    scene: Option<Arc<Scene>>,
    mvp: Option<Arc<Mvp>>,
    streaming: Option<Streaming>,
    game: Game,
    input: Controls,
    pad: native_gamepad::State,
    street_touch: native_street_touch::State,
    photo: native_photo::State,
    photo_drag: Option<native_photo_pointer::Contact>,
    photo_export: Option<serde_json::Value>,
    photo_error: Option<String>,
    terraces: sop_world::terraces::Terraces,
    birds: sop_core::birds::Birds,
    overhead_zoom: native_overhead_zoom::State,
    waiting_view:native_waiting_view::Watch,
    compass: sop_app::overhead_zoom::Compass,
    overhead_zoom_error: Option<native_overhead_zoom::Error>,
    pointer:native_pointer::State,
    timetable:native_touch_timetable::State,
    transit_card:Option<native_transit_input::Card>,
    pad_hints: native_gamepad::Hints,
    pad_device: native_gamepad::Device,
    /// Source haptics policy for the selected controller (pad_device owns effects).
    haptics: native_gamepad::Haptics,
    haptics_receipt: Option<native_audio_preferences::Persistence>,
    keyboard_keys: std::collections::HashSet<KeyCode>,
    input_focused: bool,
    progress: sop_app::progress::Progress,
    civil_clock: civil_time::PragueClock,
    saves: saves::Session,
    exit_requested: bool,
    exit_after_source: Option<u32>,
    manual_after_source: Option<u32>,
    visibility: native_visibility::Visibility,
    exit_write_started: bool,
    exit_previous_pause: bool,
    pending_restore: Option<saves::restore::Resume>,
    startup_stock: Option<native_startup_stock::State>,
    source_crowd: native_crowd_main::State,
    parking:native_parking_main::State,
    scene_stop:native_scene_stop::State,
    cold_startup: Option<[f64;2]>,
    restore_placed: Option<Result<[f64; 2], String>>,
    poses: Option<presentation::ForegroundPoses>,
    keys: std::collections::HashSet<KeyCode>,
    last_frame: Instant,
    sound: Option<audio::Sound>,
    radio: Option<audio::LiveRadio>,
    radio_error: Option<String>,
    radio_remembered: Option<(u64, i32, Arc<sop_app::persistence::SaveData>)>,
    audio_events: native_audio::Events,
    horn_gameplay: sop_app::road_horn::State,
    traffic_audio: native_traffic_audio::State,
    contact_audio: native_contact_audio::State,
    ambience: native_ambience::State,
    tram_audio: native_tram::State,
    tram_service:native_tram_main::State,
    taxi:native_taxi::State,
    bus_service:native_bus_main::State,
    traffic_take:native_traffic_take_main::State,
    cycle_take:native_cycle_take::State,
    scene_epoch: u32,
    exit_after_frame: Option<(u32,u64)>,
    cutaway:native_cutaway::State,
    audio_clock: sop_app::sound::SourceContextClock,
    audio_preferences: native_audio_preferences::Session,
    audio_preference_receipt: Option<native_audio_preferences::Receipt>,
    audio_settings: native_audio_settings::Panel,
    controls_help: native_controls_help::Panel,
    feedback:native_feedback::State,
    update_notice:native_update::State,
    source_links:native_links::State,
    first_person_settings: native_first_person_settings::Panel,
    first_person_receipt: Option<native_audio_preferences::Persistence>,
    /// Pause-menu Settings (shared sop_app view-model), nested under the menu.
    pistol: native_pistol::Trigger,
    #[cfg(feature="rapier-physics")]
    developer_vehicle: usize,
    #[cfg(feature="rapier-physics")]
    launch_drive: Option<native_developer::LaunchDrive>,
    statistics: native_statistics::Statistics,
    settings_panel: sop_app::settings::Panel,
    start: native_start_screen::Flow,
    /// Start screen Character: the prepared body awaiting its atomic install.
    character_ready: Option<native_character_main::Prepared>,
    settings_receipt: Option<native_audio_preferences::Persistence>,
    /// Source motionBlurOn() as applied to the driving motion-blur owner; None
    /// while no such owner exists this run (the Settings row is then a gate).
    settings_motion_blur: Option<bool>,
    /// Settings > Graphics: refusals and counts (owners keep the effect).
    graphics_settings: native_graphics_settings::State,
    population_quality:native_population_quality::State,
    view_distance: native_view_distance::State,
    probe_request:native_car_probe::State,
    image_quality:sop_render::texture_resolution::ImageQuality,
    /// Platform reduce-motion request for Source "Use device setting".
    reduced_motion: native_reduced_motion::Preference,
    /// Walking-camera gate consumed by the latest on-foot Eye frame (observer).
    eye_motion: Option<bool>,
    pause_menu: native_pause_menu::Menu,
    weather:std::cell::RefCell<native_weather::State>,
    live_weather:native_live_weather::State,
    game_hud: native_game_hud::State,
    machine_fares:[String;2],
    hud_heading: native_game_hud::Heading,
    ticket_notice: native_ticket_notice::TicketNotice,
    saved_games: native_saved_games::Panel,
    transfer: native_save_transfer_host::State,
    saved_io: Option<(u64, native_saved_games::Operation)>,
    saved_serial: u64,
    menu_loading: bool,
    menu_load_serial: u64,
    menu_candidate: Option<Box<MenuCandidate>>,
    audio_hidden: bool,
    audio_start_listener: bool,
    audio_pending: Option<Vec<audio::Clip>>,
    audio_source: Option<Vec<audio::Clip>>,
    audio_error: Option<String>,
    recovery: recovery::Recovery,
    wrecked: u64,
    random: sop_core::random::SessionRandom,
    hospital_placing: bool,
    hospital: native_hospital_arrival::Hospital,
    hospital_error: Option<String>,
    desktop:native_desktop::Desktop,
    mouse_position: Option<(f64, f64)>,
    gpu: Option<Box<Gpu>>,
    retired_motion: Option<native_parking_picture::RetiredMotion>,
    initializing: bool,
    generation: u64,
    last_device_fault: Option<serde_json::Value>,
    // wgpu-core maintains destroyed-device completion through its live Queue.
    // Keep exactly that old queue until the actual callback, never the renderer.
    retired_device_loss: Option<(u64,sop_render::device_loss::DeviceLossState,wgpu::Queue)>,
    surface_fault_drains: u64,
    suspended: bool,
    occluded: bool,
    camera: Option<Camera>,
    driver_impact: native_driver_impact::DriverImpact,
    crash_camera: sop_core::crash_camera::CrashCamera,
    crash_scale: f64,
    native_follow: native_follow::NativeFollow,
    minimap: native_minimap::State,
    minimap_nearby: sop_world::streaming::NearbyTiles,
    street: native_street_name::Label,
    minimap_error: Option<String>,
    follow_error: Option<sop_core::follow_camera::Error>,
    presentation_error: Option<sop_core::presentation::ExtractError>,
    presentation_frame_ready: bool,
    scripted_product_fault: native_scripted_fault::Fault,
    player_vehicle: native_player_vehicle::NativePlayerVehicle,
    carried_bag: sop_core::driving::cycle::bags::Carried,
    controlled_appearance: Option<presentation::ControlledAppearance>,
    controlled_view: native_controlled_view::State,
    source_hatch: Option<Box<native_source_hatch::State>>,
    foreground_bodies: Option<presentation::BodyFrame>,
    /// Source CarPool.areaOf: each body's kind of area (reflections.ts).
    car_areas: native_car_environment_main::CarAreas,
    original_hatch_pose: Option<(u32, sop_core::presentation::Transform)>,
    city_ids: Option<sop_core::city_identity::CityIds>,
    near_traffic_source: Option<Arc<sop_world::models::near_traffic::PreparedNearTraffic>>,
    near_traffic_error: Option<String>,
    formed_sedan_source: Option<Arc<sop_world::models::formed_sedan::PreparedFormedSedan>>,
    formed_sedan_error: Option<String>,
    formed_coupe_source: Option<Arc<sop_world::models::formed_coupe::PreparedFormedCoupe>>,
    formed_coupe_error: Option<String>,
    physics: native_physics_main::State,
    #[cfg(feature="rapier-physics")]
    r2_input: Option<native_physics::actors::Inputs>,
    #[cfg(feature="rapier-physics")]
    r2_prefix: Option<native_r2_host::Prefix>,
    #[cfg(feature="rapier-physics")]
    r2_people: Option<native_r2_host::PeoplePrimitives>,
    #[cfg(feature="rapier-physics")]
    r2_ridden_plan:native_ridden_host::Plan,
    #[cfg(feature="rapier-physics")]
    r2_person_stamp: Option<(u64,u64)>,
    bin_source: Option<Arc<native_bin_assets::Prepared>>,
    bin_source_error: Option<String>,
    bin_view_error: Option<String>,
    street_lamps:native_street_lamps::State,
    lamp_shadows:Option<native_lamp_shadows::State>,
    street_lamp_source:Option<Arc<native_street_lamps::Loaded>>,
    street_lamp_error:Option<String>,
    signal_head_source: Option<Arc<sop_world::models::signal_heads::PreparedSignalHeads>>,
    metro: Option<native_metro::State>,
    metro_error: Option<String>,
    metro_trip: native_metro_trip::State,
    lane_assist: native_lane_assist::State,
    satnav:native_satnav::State,
    navigation_map:native_navigation_map::State,
    map_search_rate:Option<Arc<native_map_search::Rate>>,
    navigation_line:native_navigation_line::State,
    navigation_line_error:Option<String>,
    indicator_glows: bool,
    navigation_indicators:native_navigation_indicators::State,
    steer_guide:native_steer_guide::State,
    signal_head_source_error: Option<String>,
    signal_head_view_error: Option<String>,
    signal_head_placement: Option<native_signal_placement::State>,
    signal_head_instances: Vec<sop_render::signal_heads::Instance>,
    traffic_driver_source: Option<Arc<sop_world::models::traffic_drivers::PreparedTrafficDrivers>>,
    traffic_driver_error: Option<String>,
    near_instances: Vec<sop_render::near_city_cars::Instance>,
    traffic_driver_roles: Vec<sop_render::near_city_drivers::DriverInstance>,
    city_crowd: Option<native_crowd::NativeCrowd>,
    mission_places: Option<Arc<sop_core::taxi_mission::Places>>,
    mission_places_error: Option<String>,
    mission_sights:Option<Arc<sop_core::taxi_mission::Places>>,
    mission_sights_error:Option<String>,
    shared_bikes:Option<Box<native_shared_bikes::NativeSharedBikes>>,
    shared_bikes_source:Option<Arc<native_shared_bikes_data::Catalogue>>,
    shared_bikes_loading:bool,
    shared_bikes_loaded:bool,
    shared_bikes_error:Option<String>,
    shared_bikes_cancel:Arc<std::sync::atomic::AtomicBool>,
    shared_bikes_budget_attempt:Option<usize>,
    missions: Option<native_mission_runtime::NativeMissionRuntime>,
    frame_edges: native_frame_input::Pending,
    mission_portraits:native_mission_portraits::State,
    mission_progress: Option<native_mission_progress::State>,
    mission_unavailable: Option<String>,
    mission_updated: bool,
    person_contacts: Option<native_person_contacts::NativePersonContacts>,
    person_crashes: u64,
    last_person_crash: Option<audio::CrashSubmission>,
    camera_shake: f64,
    camera_jitter: [f64; 2],
    transit_random: native_transit_random::TransitRandom,
    camera_random: native_crash_camera::CameraRandom,
    crowd_visuals: Option<native_crowd_view::CivilianView>,
    avatar_donor_warm:Option<Box<native_avatar_donors::Warm>>,
    cycle_visuals: Option<native_cycle_view::CycleView>,
    people_visuals: Option<native_people_view::PeopleView>,
    cycle_contacts: Option<native_motion_bridge::cycles::NativeCycleContacts>,
    cycle_error: Option<String>,
    departures: native_departures::State,
    stop_placement: native_stop_placement::Placement,
    departures_catalog: Option<[u8; 32]>,
    departures_encoded: usize,
    boarding_hint: String,
    departures_hud: Vec<String>,
    departures_hud_revision: Option<u64>,
    stop_sign_source: Option<Arc<sop_world::models::stop_signs::PreparedStopSigns>>,
    stop_bank:native_stop_bank_io::State,
    funicular:native_funicular::State,
    ferries:native_ferries::State,
    boats:native_boats::State,
    stop_waiting:native_stop_waiting::State,
    city_traffic: Option<native_traffic::NativeTraffic>,
    traffic_signals: native_signals_io::State,
    city_motion: Option<(
        native_motion::NativeMotion,
        native_motion_bridge::NativeMotionBridge,
    )>,
    city_nearby: sop_world::streaming::NearbyTiles,
    city_waiting_graph: bool,
    eye_camera: sop_core::camera::EyeCamera,
    cockpit: Option<Cockpit>,
    cockpit_refusal: Option<native_vehicle_eye::Error>,
    eye_error: Option<&'static str>,
    lighting_state: Option<sop_render::lighting::SourceLightingSnapshot>,
    visibility_loss: f64,
    /// Typed Source post controls (settings/UI owner writes; render reads).
    mist_tune: native_mist_tune::Mist,
    driving_tune: native_driving_tune::Driving,
    picture_tune: native_picture_tune::Picture,
    post: native_post_main::PostState,
    /// Typed Source wet-street reflections (settings/UI owner writes).
    reflections: native_mirror_main::ReflectionState,
    /// Source renderRiverMirror's remembered picture and cadence.
    river_mirror: native_river_mirror_main::RiverState,
    /// Source "Lights reflect" staging failure (status only; never stops a frame).
    streak_error: Option<String>,
    sky_state: Option<sop_render::atmosphere::SourceSkyFrame>,
    sky_encoded: Option<Arc<[u8]>>,
    sky_source: Option<Arc<sop_render::sky_admission::CanonicalSkyTextures>>,
    display_source: Option<Arc<sop_render::display_textures::CanonicalDisplayTextures>>,
    facade_atlas_source: Option<Arc<sop_render::facade_atlas::CanonicalFacadeAtlas>>,
    masonry_source: Option<Arc<sop_render::masonry_mask::CanonicalMasonryMask>>,
    asphalt_source:Option<Arc<sop_render::native_asphalt::assets::Prepared>>,
    water_source:Option<Arc<sop_render::mapped_water::assets::Prepared>>,
    mapped_fences_source:Option<Arc<sop_render::mapped_fences::assets::Prepared>>,
    street_vegetation_source:Option<Arc<sop_render::street_vegetation::assets::Prepared>>,
    ironwork_source:Option<native_street_ironwork::Images>,
    castle_source:Option<native_castle_horizon::Source>,
    pavement_source:Option<Arc<sop_render::pavement_assets::Prepared>>,
    passage_source:Option<Arc<sop_render::native_passages::assets::Prepared>>,
    setts_source:Option<Arc<sop_render::native_setts::assets::Prepared>>,
    standing_source:Option<Arc<sop_world::models::standing_trees::PreparedTrees>>,
    standing_pixels:Option<Arc<sop_render::standing_trees::assets::Prepared>>,
    standing_wood:Option<native_standing_trees::Wood>,
    shop_signs_source: Option<Arc<sop_render::shop_signs::PreparedShopSigns>>,
    frames: u64,
    standing_view_error:Option<String>,
    water_banks:std::cell::RefCell<native_water_banks::State>,
    counter: Instant,
    counter_frames: u64,
    started: Option<Instant>,
    smoke_step: u32,
    capture_done: bool,
    failure: Option<String>,
    launched: Instant,
    loading_page: Option<native_loading::Loading>,
    ready_ms: Option<f64>,
    frame_times: Vec<f64>,
    profiler: Profiler,
    benchmark: Option<benchmark::Benchmark>,
    last_redraw: Option<Instant>,
    // Back off until the pending GPU write retires if the second packet
    // could not fit. The normal tick deadline still retries admission.
    pose_credit_wait: bool,
    scripted_queue_poll: native_scripted_batch::QueuePolling,
    scripted_pad_clock: native_scripted_batch::PadClock,
    replay_controls: Option<Controls>,
    replay_start: Option<Instant>,
    replay_epoch: Option<u32>,
    replay_pump: native_replay_pump::Pump,
    injected_stall: bool,
}
fn valid_controls(input: &Controls) -> bool {
    input.cap.is_none_or(f64::is_finite)
        && input.throttle.is_finite()
        && input.throttle.abs() <= 1.
        && input.steer.is_finite()
        && input.steer.abs() <= 1.
        && input
            .aim
            .is_none_or(|a| a.h.is_finite() && a.mag.is_finite() && (0. ..=1.).contains(&a.mag))
}
// The retained HUD has Czech precomposed glyphs; one scalar is one cell.
fn departure_hud_line(value: &str) -> String {
    let mut out = String::with_capacity(64);
    let mut chars = value.chars();
    for ch in chars.by_ref().take(61) {
        out.push(match ch.to_uppercase().next().unwrap_or(ch) {
            c @ ('Á' | 'Č' | 'Ď' | 'É' | 'Ě' | 'Í' | 'Ň' | 'Ó' | 'Ř' | 'Š' | 'Ť' | 'Ú' | 'Ů'
            | 'Ý' | 'Ž') => c,
            c if c.is_ascii() => c,
            _ => '?',
        });
    }
    if chars.next().is_some() {
        out.push_str("...");
    }
    out
}
impl App {
    // main.ts keeps the last named street over gaps, even with the minimap off.
    // Re-query before a save as it can precede this frame's HUD update.
    fn refresh_street(&mut self) -> Result<()> {
        let Some(stream) = &self.streaming else { return Ok(()) };
        let nav = &stream.navigation;
        // Loading can span frames. Do not retain provisional pavement or
        // an intermediate street in a queued save.
        if self.recovery.pending.is_some() || self.metro_trip.arrival.is_some()
            || self.police.arrest.as_ref().is_some_and(|s| s.arrival.is_some()) {
            return Ok(());
        }
        let point = if let Some(frame) = self.metro_trip.frame()? {
            [frame.picture.x, frame.picture.y]
        } else if let Some(line) = self.funicular.rider_line_name() {
            return self.street.line(line, nav.drive.budget());
        } else if let Some((_, air)) = self.player_air.current() {
            [air.point[0], air.point[1]]
        } else if self.game.driving {
            [self.game.car.x, self.game.car.y]
        } else {
            [self.game.walker.x, self.game.walker.y]
        };
        self.street.at(nav.revision(), point, nav.drive.budget(), |p| nav.street_at(p))
    }

    fn refresh_minimap(&mut self, dt: f64) {
        // CSS placement follows the control mode even between 12 Hz looks.
        self.minimap.touch = self.street_touch.enabled();
        // Source minimap.update(dt, minimapOn() && ...): the saved Settings row.
        let show = self.started.is_some()
            && self.streaming.is_some()
            && !self.startup_pending()
            && !self.menu_loading
            && !self.metro_trip.active()
            && !self.navigation_map.active()
            && self.audio_preferences.minimap();
        let source=self.navigation_actor();
        let actor=native_minimap::Actor{x:source.point[0],y:source.point[1],h:source.heading};
        let dpr = self.window.as_ref().map_or(1., |w| w.scale_factor() as f32);
        let dt = if self.game.paused || self.suspended || self.occluded {
            0.
        } else {
            dt
        };
        if let Some(stream) = &self.streaming {
            let result = self.minimap.update_with_target(
                dt,
                show,
                actor,
                stream.navigation.drive.count(),
                dpr,
                self.satnav.target(),
                |centre, radius, builder| {
                    stream.navigation.minimap_edges(
                        &stream.coverage,
                        centre,
                        radius,
                        &mut self.minimap_nearby,
                        |edge| builder.add(edge),
                    )
                },
            );
            let result=result.and_then(|sampled|{
                if sampled {
                    let police=self.police.owner.iter().flat_map(|o|o.cars())
                        .map(|p|[p.vehicle.car.x,p.vehicle.car.y]);
                    self.minimap.sample_dots(police,self.missions.as_ref().and_then(|m|m.target()),self.satnav.job())?;
                    self.minimap.sample_route(self.satnav.plan_serial(),self.satnav.station(),self.satnav.drawn().is_some());
                }
                Ok(sampled)
            });
            match result {
                Ok(true) => self.minimap_error = None,
                Ok(false) => {}
                Err(error) => self.minimap_error = Some(format!("{error:#}")),
            }
        }
        if let Some(gpu) = &mut self.gpu
            && let Err(error) = gpu.minimap_publication.update(
                &self.minimap, [gpu.config.width, gpu.config.height], show, |frame| {
                    let route = self.minimap.route_station(self.satnav.plan_serial()).and_then(|station| {
                        let a = self.minimap.sampled_actor()?;
                        self.navigation_line.minimap([a.x,a.y], station, self.minimap.job)
                    });
                    gpu.renderer.update_minimap_marks(self.minimap.layer(),frame,route,self.minimap.job,&self.minimap.dots)
                })
        {
            self.minimap_error = Some(format!("{error:#}"));
        }
    }
    fn minimap_status(&self) -> serde_json::Value {
        let frame = self
            .gpu
            .as_ref()
            .and_then(|gpu| self.minimap.frame(gpu.config.width, gpu.config.height));
        serde_json::json!({"requested":self.streaming.is_some(),"enabled":self.audio_preferences.minimap(),"state":self.minimap.status(),
            "street":self.street.name.as_ref().map(|s| s.name.as_ref()),"state_cpu_bytes":self.minimap.retained_bytes(),"error":self.minimap_error,
            "render":self.gpu.as_ref().and_then(|g|g.renderer.minimap_status()),
            "frame":frame.map(|f|serde_json::json!({"width":f.width,"height":f.height,"dpr":f.dpr,"touch":f.touch,"magnification":f.magnification,"offset":f.offset,"heading":f.heading,"goal":f.goal}))})
    }
    fn cycle_resources_ready(&self) -> bool {
        !self.initializing
            && self.mvp.as_ref().zip(self.cycle_visuals.as_ref()).is_some_and(|(m,v)|v.assets.owns(&m.avatar))
            && self.gpu.as_ref().is_some_and(|gpu| {
                let r = &gpu.renderer;
                let ready = native_cycle_view::Ready::from_renderer(r);
                ready.basic() && ready.detailed && r.hatch_active() && r.detailed_avatar_active()
            })
    }
    fn four_wheel_resources_ready(&self) -> bool {
        !self.initializing
            && self
                .gpu
                .as_ref()
                .zip(self.near_traffic_source.as_ref())
                .is_some_and(|(gpu, source)| {
                    let r = &gpu.renderer;
                    r.hatch_active()
                        && r.detailed_avatar_active()
                        && r.city_cars_ready()
                        && r.near_city_cars_ready()
                        && r.check_near_city_source(source).is_ok()
                })
    }
    fn restore_resources_pending(&self) -> bool {
        if self.options.stream&&!self.options.foundation&&self.pending_restore.as_ref().is_some_and(|r|r.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Hatch)){return self.gpu.as_ref().is_none_or(|g|!g.renderer.source_hatch_ready()||!g.renderer.detailed_avatar_active());}
        if self.pending_restore.as_ref().is_some_and(|r|r.owned_four_wheel_class().is_some_and(|c|c.heavy_road())){return !self.heavy_roads_ready();}
        if self.pending_restore.as_ref().is_some_and(|r|r.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Police)){return self.police.assets.as_ref().is_none_or(|a|self.gpu.as_ref().is_none_or(|g|!g.renderer.police_cars_ready(&a.bodies)));}
        if self.pending_restore.as_ref().is_some_and(|r|r.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Fire)){return self.fire.assets.as_ref().is_none_or(|a|self.gpu.as_ref().is_none_or(|g|!g.renderer.fire_engines_ready(&a.body)));}
        if self.pending_restore.as_ref().is_some_and(|r|r.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Ambulance)){return self.medical.assets.as_ref().is_none_or(|a|self.gpu.as_ref().is_none_or(|g|!g.renderer.ambulances_ready(&a.body)));}
        if self.pending_restore.as_ref().is_some_and(|r|r.owned_four_wheel_class().is_some_and(|c|matches!(c,sop_core::vehicle::FourWheelClass::Bus|sop_core::vehicle::FourWheelClass::Minibus))){return self.bus_service.restore_bank().is_none_or(|b|self.gpu.as_ref().is_none_or(|g|!g.renderer.buses_ready(&b.models)));}
        if self.pending_restore.is_some() && self.cycle_consumers_requested() && !self.cycle_resources_ready(){return true;}
        self.pending_restore.as_ref().is_some_and(|resume|resume.is_owned_four_wheel()
            && self.options.traffic && self.options.near_traffic_cache.is_some() && self.near_traffic_error.is_none()
            && self.gpu.as_ref().is_none_or(|gpu|gpu.near_traffic_error.is_none()) && !self.four_wheel_resources_ready())
    }

    fn play_options(&self) -> sop_core::play::PlayOptions {
        let weather = self.progress.weather.conditions();
        let mut options = sop_core::play::PlayOptions {
            player_air:self.player_air.current(),
            external_walker_motion:(self.options.rapier_r2&&self.game.walker.flight.is_some())||self.player_air.active()||self.police.scripted()||self.tram_service.active()||self.bus_service.active()||self.taxi.riding()||(self.funicular.active()||self.ferries.active()||self.boats.active()),
            canopy_ready: self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.canopy_prepared()),
            external_person_contacts: self.options.rapier_r2 || self.city_crowd.is_some() && self.person_contacts.is_some(),
            road_conditions: sop_core::vehicle::RoadConditions {
                wet: weather.wet,
                snow: weather.cover,
                street_snow: 1. - weather.cleared,
                driven: self.game.driving,
            },
            ..Default::default()
        };
        if self.metro_trip.arrived_once || self.metro_trip.arrival.as_ref().is_some_and(|a|a.began) { options.actor_local_parked_car=true; }
        if self.options.cycles || self.player_vehicle.city_id().is_some() {
            self.player_vehicle.play_options(options)
        } else {
            options
        }
    }
    // src/main.ts allCars() resolves one nearest body, including ties,
    // before comparing the lying bag. Use that same choice for prompts
    // and entry. The owning service alone can attempt the transfer.
    fn street_choice(&self,world:&impl sop_core::play::Ground)->Result<native_player_vehicle::InteractionChoice> {
        let ((motion,_),traffic)=self.city_motion.as_ref().zip(self.city_traffic.as_ref())
            .context("actual car interaction owners preparing")?;
        let bags=self.cycle_contacts.as_ref().map_or(&[][..],|c|c.bags());
        let police=self.police.owner.as_ref().map_or(&[][..],|o|o.cars());
        let fire=self.fire.owner.as_ref().map_or(&[][..],|o|o.rigs());
        let medical=self.medical.owner.as_ref().map_or(&[][..],|o|o.rigs());
        let external=(0..police.len()+fire.len()+medical.len()).map(|i|{
            if i<police.len(){return &police[i].vehicle;}
            let i=i-police.len();
            if i<fire.len(){return &fire[i].vehicle;}
            &medical[i-fire.len()].vehicle
        });
        self.player_vehicle.interaction_choice_with_external(&self.game,motion,traffic,world,bags,
            &self.carried_bag,external).map_err(|e|anyhow::anyhow!("ordinary Source selection: {e:?}"))
    }

    fn street_vehicle(&self,id:sop_core::city_identity::CityActorId)->Option<&sop_core::traffic::CityVehicle>{
        self.city_motion.as_ref().and_then(|(m,_)|m.vehicle(id))
            .or_else(||self.city_traffic.as_ref()?.vehicle(id))
            .or_else(||self.police.owner.as_ref()?.vehicle(id))
            .or_else(||self.fire.owner.as_ref()?.vehicle(id))
            .or_else(||self.medical.owner.as_ref()?.vehicle(id))
    }

    fn ordinary_vehicles(&self)->bool {
        self.options.cycles || self.options.stream && !self.options.foundation
            || self.options.traffic && self.near_traffic_source.is_some()
    }

    fn street_services(&self)->bool {
        self.city_motion.is_some() && self.city_traffic.is_some()
            && (self.police.owner.is_some() || self.fire.owner.is_some()
                || self.medical.owner.is_some() || self.refuse.owner.is_some())
    }

    /// Read the live E targets without taking a seat, resolving a transfer,
    /// advancing a contact phase or publishing a speculative parked owner.
    fn foot_prompt(&self, world: &impl sop_core::play::Ground) -> Option<native_game_hud::FootPrompt> {
        use native_game_hud::FootPrompt as Prompt;
        use native_player_vehicle::{BagAction, InteractionChoice};
        let game=&self.game;
        if !self.transit_on_foot() || game.paused || game.boarding.active() || game.walker.flight.is_some()
            || self.progress.health.dead() || self.recovery.state.frozen>0. || self.city_continuation.is_some()
            || self.player_air.pending() || self.metro_trip.active() || self.police.active()
            || self.cycle_take.active() || self.traffic_take.active() || self.police.pending_take.is_some() {
            return None;
        }
        // main.ts checks landed aircraft before the roof return. Street
        // offers must never come from the road below the player.
        if self.options.player_helicopters && !self.player_air.pending() && !self.police.active()
            && let Some(owner)=self.player_air.owner.as_deref()
            && native_player_air_main::State::nearby(owner,game,world).ok()?.is_some() {
            return Some(Prompt::Helicopter);
        }
        if game.walker_support.level==Some(sop_core::support::ROOFTOP){return None;}
        if let Some(i)=self.nearby_metro_station() {
            let station=self.metro.as_ref()?.prepared().catalogue.stations().get(i)?;
            return self.metro_trip_ready().then(|| if station.train {Prompt::train(&station.name)} else {Prompt::metro(&station.name)});
        }
        if !self.ordinary_vehicles() && !self.street_services(){return None;}
        let bag_ready=||self.cycle_contacts.as_ref().is_some_and(|c|c.bag_interaction_ready())
            && self.gpu.as_ref().is_some_and(|gpu|gpu.renderer.ground_bags_ready());
        let choice=self.street_choice(world).ok()?;
        let car=match choice {
            InteractionChoice::Bag(BagAction::Take(_))=>return bag_ready().then_some(Prompt::TakeBag),
            InteractionChoice::Bag(BagAction::PutDown)=>return bag_ready().then_some(Prompt::PutBag),
            InteractionChoice::Vehicle(None)=>return None,
            InteractionChoice::Vehicle(Some(native_motion::Key::Foreground))=>&game.car,
            InteractionChoice::Vehicle(Some(native_motion::Key::City(id)))=>
                &self.street_vehicle(id)?.car,
        };
        Some(if car.two_wheel().is_some(){Prompt::Cycle}else{Prompt::Car})
    }

    fn interact_native(&mut self) -> Result<bool> {
        // Once a fixed frame has sampled its driver, do not release that
        // seat while a contact, transit or city continuation still owns it.
        // Repeated presses during the same wait request the same exit.
        if self.game.driving && self.retained_r2_frame() {
            if self.game.paused || self.game.boarding.active() || self.police.active()
                || self.recovery.state.frozen>0. || self.recovery.pending.is_some() {
                return Ok(false);
            }
            self.exit_after_frame=Some((self.scene_epoch,self.car_key()));
            return Ok(true);
        }
        let driving = self.game.driving;
        let result = self.interact_street();
        if !driving && self.game.driving { self.announce_seat(); }
        result
    }
    fn announce_seat(&mut self) {
        self.statistics.seated(&self.game.car);
        self.ticket_notice.seated(self.game.car.four_wheel().and_then(|p|p.variant.as_ref()));
    }
    fn interact_street(&mut self) -> Result<bool> {
        if self.police.cancel_take(){return Ok(true);}
        if self.scene_stop.picture_held(self.scene_epoch,self.city_ids.as_ref(),self.streaming.as_ref().map(|s|s.index()).or_else(||self.mvp.as_ref().map(|m|&m.world.index)))?{return Ok(true);}
        // Occupied surface seats can remember E without releasing a body
        // inside an accepted city prefix. New boarding still waits.
        if self.retained_r2_frame() && self.tram_service.takeover.is_none()
            && !self.game.paused && self.recovery.pending.is_none() && self.recovery.state.frozen<=0.
            && !self.police.active() && !self.controls_help.is_open() && !self.first_person_settings.is_open() {
            if self.player_air.active(){return self.player_air_interact();}
            if self.boats.active(){return self.boat_interact();}
            if self.taxi.riding(){return Ok(self.taxi.interaction_held() || self.taxi_interact());}
            if self.bus_service.active(){return self.bus_interact();}
            if self.tram_service.active(){return self.tram_interact();}
            if self.ferries.active(){return self.ferry_interact();}
            if self.funicular.active(){return self.funicular_interact();}
        }
        anyhow::ensure!(self.city_continuation.is_none()&&self.tram_service.takeover.is_none(),"city Source phase is preparing");
        anyhow::ensure!(!self.controls_help.is_open(),"close controls help first");
        anyhow::ensure!(!self.first_person_settings.is_open(), "camera settings are open");
        if self.cycle_take.active(){self.cancel_cycle_take()?;return Ok(true);}
        let taxi_ready=self.mission_ready();
        anyhow::ensure!(self.recovery.state.frozen <= 0., "player is recovering");
        if self.metro_trip.active() { return self.metro_action(native_metro_trip::Key::Confirm,false); }
        if self.game.boarding.direct_driver() || (self.traffic_take.active()&&self.game.paused){return Ok(true);}
        if self.traffic_take.preparing()&&!self.traffic_take.cancelling(){return Ok(true);}
        if (self.bus_service.driver.is_some()||self.refuse.driver.is_some()||self.traffic_take.active()) && self.game.boarding.walking(){self.bus_cancel_entry()?;return Ok(true);}
        if self.game.paused || self.police.active() || self.recovery.pending.is_some(){return Ok(false);}
        if let Some(result)=self.interact_passenger_or_foot()?{return Ok(result);}
        self.flush_controlled_return()?;
        if self.player_vehicle.city_id().is_some() && self.game.car.four_wheel().is_some() {
            let mvp = self.mvp.as_ref().context("world is preparing")?;
            let world = GroundView::new(&mvp.world, self.streaming.as_ref());
            let (motion, _) = self
                .city_motion
                .as_mut()
                .context("controlled cabin return absent")?;
            let action = self
                .player_vehicle
                .interact_owned_cabin(&mut self.game, motion, &world)
                .map_err(|e| anyhow::anyhow!("cabin interaction: {e:?}"))?;
            if let native_player_vehicle::CabinAction::ImmediateExit(outcome) = action {
                self.statistics.exited(&outcome);
                if outcome.hurt_points > 0. {
                    self.hurt_on_foot(outcome.hurt_points)?;
                }
                self.camera_shake = self.camera_shake.max(outcome.shake);
                outcome.after_hurt(&mut self.game);
            }
            if self.player_vehicle.city_id().is_none() {
                self.controlled_appearance = None;
                self.foreground_bodies = None;
            }
            return Ok(true);
        }
        #[cfg(feature="rapier-physics")]
        if self.player_vehicle.city_id().is_some()&&self.game.car.two_wheel().is_some()&&self.r2_prefix.is_some(){return Ok(true)}
        if self.player_vehicle.city_id().is_some() {
            self.exit_controlled(native_player_vehicle::ExitCause::Exit)?;
            return Ok(true);
        }
        // Street services also use this path in focused service scenes
        // without the ordinary car kit. Held motion remains authoritative.
        let selected=if (self.ordinary_vehicles() || self.street_services()) && !self.game.driving
            && !self.game.boarding.active() && !self.game.paused && self.game.walker.flight.is_none()
            && self.game.walker_support.level!=Some(sop_core::support::ROOFTOP) {
            #[cfg(feature="rapier-physics")]
            if self.r2_prefix.is_some(){return Ok(true)}
            #[cfg(feature="rapier-physics")]
            if self.parking.live.is_some() && !self.prepare_parked_r2()?{return Ok(true);}
            let mvp=self.mvp.as_ref().context("world is preparing")?;
            let world=GroundView::new(&mvp.world,self.streaming.as_ref());
            if self.options.cycles||self.options.stream&&!self.options.foundation||self.cycle_contacts.is_some()||self.carried_bag.back().is_some(){anyhow::ensure!(self.cycle_contacts.is_some(),"actual bag owner preparing");}
            self.street_choice(&world)?
        }else{native_player_vehicle::InteractionChoice::Vehicle(None)};
        let selected=match selected{
            native_player_vehicle::InteractionChoice::Bag(action)=>{
                anyhow::ensure!(self.gpu.as_ref().is_some_and(|g|g.renderer.ground_bags_ready()),"Bag pictures are preparing");
                let mvp=self.mvp.as_ref().context("bag World preparing")?;let world=GroundView::new(&mvp.world,self.streaming.as_ref());
                let contacts=self.cycle_contacts.as_mut().context("actual bag owner preparing")?;
                match action{native_player_vehicle::BagAction::Take(id)=>contacts.take_bag(id,&mut self.carried_bag)?,native_player_vehicle::BagAction::PutDown=>{let w=&self.game.walker;contacts.put_down_bag(&mut self.carried_bag,[w.x+w.h.cos()*0.7,w.y+w.h.sin()*0.7],w.h,&world)?;}}
                self.statistics.did(match action{native_player_vehicle::BagAction::Take(_)=>native_statistics::Event::BagTake,native_player_vehicle::BagAction::PutDown=>native_statistics::Event::BagDrop});
                return Ok(true);
            },native_player_vehicle::InteractionChoice::Vehicle(key)=>key,
        };
        if let Some(native_motion::Key::City(id))=selected {
            let v=self.street_vehicle(id).context("selected street vehicle lost its owner")?;
            if self.city_traffic.as_ref().is_some_and(|t|t.core_traffic().bus_agent(id).is_some()) || (v.crashed_driver() && sop_core::traffic::CityVehicle::supported_bus_body(&v.car)) {
                return self.street_bus_entry(id);
            }
            if self.options.police && sop_core::traffic::CityVehicle::supported_police_body(&v.car) {
                return self.police_interact(id);
            }
            if self.fire.owner.as_ref().is_some_and(|o|o.vehicle(id).is_some()){
                return self.fire_interact(id);
            }
            if self.medical.owner.as_ref().is_some_and(|o|o.vehicle(id).is_some()){
                return self.medical_interact(id);
            }
            if v.car.four_wheel().is_some_and(|p|p.class==sop_core::vehicle::FourWheelClass::Garbage)
                && self.refuse.owner.as_ref().is_some_and(|o|o.references(id)) {
                return self.refuse_interact(id);
            }
        }
        if self.occupied_cycle_interact(selected)?{return Ok(true);}
        if self.ordinary_traffic_interact(selected)?{return Ok(true);}
        let mvp = self.mvp.as_ref().context("world is preparing")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        if ((self.options.cycles || self.options.stream && !self.options.foundation) || self.options.traffic && self.near_traffic_source.is_some())
            && !self.game.driving
            && !self.game.boarding.active()
        {
            #[cfg(feature="rapier-physics")]
            if self.r2_prefix.is_some(){return Ok(true)}
            let gpu = self.gpu.as_ref().context("cycle renderer is preparing")?;
            let ready = native_cycle_view::Ready::from_renderer(&gpu.renderer);
            anyhow::ensure!(
                (!(self.options.cycles || self.options.stream && !self.options.foundation) || ready.basic() && ready.detailed)
                    && gpu.renderer.detailed_avatar_active()
                    && gpu.renderer.hatch_active(),
                "cycle SELF presentation is preparing"
            );
            if let Some(((motion, _), _traffic)) =
                self.city_motion.as_mut().zip(self.city_traffic.as_ref())
            {
                if self
                    .player_vehicle
                    .retained_transform(native_motion::Key::Foreground)
                    .is_none()
                {
                    self.player_vehicle
                        .prepare_original(&mut self.game, &world)
                        .map_err(|e| anyhow::anyhow!("original hatch: {e:?}"))?;
                }
                let mut incoming_motion = None;
                let source_hatch=self.source_hatch.as_ref();
                let controlled_view = &self.controlled_view;
                let near = self.near_traffic_source.as_ref();
                let seats = mvp.driver_seats.as_ref();
                let mut cabin_ready = |vehicle: &sop_core::traffic::CityVehicle| -> bool {
                    if sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car).validate().is_err(){return false}
                    if source_hatch.is_some_and(|v|v.owns(self.scene_epoch,vehicle.id())) {
                        return mvp.formed_hatch.as_ref().is_some_and(|m|m.supports_car(&vehicle.car))&&gpu.renderer.source_hatch_ready()&&gpu.renderer.detailed_avatar_active();
                    }
                    if vehicle.car.two_wheel().is_some(){
                        return ready.basic()&&ready.detailed&&gpu.renderer.detailed_avatar_active()
                            && (vehicle.car.courier.is_none()&&self.carried_bag.carried().is_none()||gpu.renderer.ground_bags_ready())
                            && self.cycle_visuals.as_ref().is_some_and(|v|v.assets.owns(&mvp.avatar));
                    }
                    if sop_core::traffic::CityVehicle::supported_heavy_road_body(&vehicle.car){return self.options.rapier_r2&&self.streaming.as_ref().is_some_and(|s|self.heavy_roads.ready(&gpu.renderer,&s.cache))&&self.heavy_roads.source.as_ref().is_some_and(|s|gpu.renderer.heavy_roads_ready(s)&&s.body(vehicle.car.four_wheel().unwrap().class).and_then(|b|b.pages[1].driver_seat).is_some())&&mvp.driver_seats.is_some()&&gpu.renderer.detailed_avatar_active();}
                    if vehicle.empty_source_ambulance(){return self.options.ambulances&&self.medical.assets.as_ref().is_some_and(|a|gpu.renderer.ambulances_ready(&a.body)&&(0..2).all(|member|gpu.renderer.medical_people_ready(member,&a.medics[member].source,1024)));}
                    if vehicle.empty_source_bus(){return self.options.rapier_r2&&self.bus_service.owner.as_ref().is_some_and(|b|gpu.renderer.buses_ready(&b.assets.models));}
                    let result = (|| -> Result<_> {
                        controlled_view.can_adopt(self.scene_epoch)?;
                        let source = near.context("near body source absent")?;
                        let seats = seats.context("SELF donor bounds absent")?;
                        sop_render::near_city_cars::dents::Dents::from_car(&vehicle.car).validate()?;
                        anyhow::ensure!(
                            vehicle
                                .car
                                .damage_state()
                                .is_none_or(|d| vehicle.car.four_wheel().is_some_and(|c|c.class.ordinary()) || d.blows().is_empty()),
                            "Four-wheel dent fitting is not prepared"
                        );
                        let class = vehicle
                            .car
                            .four_wheel()
                            .context("cabin profile absent")?
                            .class;
                        anyhow::ensure!(class != sop_core::vehicle::FourWheelClass::Taxi || taxi_ready,
                            "taxi jobs need prepared city-life resources");
                        let model = sop_core::presentation::car_transform(
                            &vehicle.car,
                            &vehicle.support,
                            &world,
                        )
                        .map_err(|e| anyhow::anyhow!("cabin transform: {e:?}"))?
                        .render_matrix_f64();
                        sop_render::near_city_cars::player::preflight_seat(
                            source, seats, class, model,
                        )?;
                        match gpu.renderer.near_city_motion(source, vehicle.id())? {
                            Some(motion) => Ok(motion),
                            None => sop_render::near_city_cars::player::ControlledMotion::new(
                                source,
                                vehicle.id(),
                                class,
                            ),
                        }
                    })();
                    match result {
                        Ok(motion) => {
                            incoming_motion = Some(motion);
                            true
                        }
                        Err(error) => {
                            tracing::warn!(%error,"cabin presentation refused");
                            false
                        }
                    }
                };
                let action = if let Some(book)=self.shared_bikes.as_mut(){
                    let mut rent=book.mount_hook(self.progress.clock.t,&mut self.progress.wallet);
                    let result=self.player_vehicle.interact_selected_with_rental(&mut self.game,motion,&world,selected,sop_core::crowd::Look::SOURCE_SELF,&mut cabin_ready,&mut rent);
                    let error=rent.error();let price=rent.first_cost();
                    if matches!(result,Err(native_player_vehicle::Error::RentalRefused))&&error==Some(native_shared_bikes::Error::Unaffordable){
                        self.ticket_notice.unaffordable(price.context("actual bike price absent")?,self.pause_menu.status().language).map_err(|e|anyhow::anyhow!("bike notice: {e:?}"))?;
                        return Ok(true);
                    }
                    result
                }else{self.player_vehicle.interact_selected_cabin(
                        &mut self.game,
                        motion,
                        &world,
                        selected,
                        sop_core::crowd::Look::SOURCE_SELF,
                        &mut cabin_ready,
                    )}
                    .map_err(|e| anyhow::anyhow!("cycle interaction: {e:?}"))?;
                match action {
                    native_player_vehicle::CabinAction::Progress(_)
                    | native_player_vehicle::CabinAction::Legacy(
                        native_player_vehicle::MountAction::Mounted(_),
                    ) => {
                        if self.game.driving&&let Some(id)=self.player_vehicle.city_id()&&let Some(r)=&mut self.parking.live&&r.linked(id){r.taken(id)?;}
                        if self.game.car.two_wheel().is_some(){self.player_vehicle.source_box_after_mount(&mut self.game,&mut self.carried_bag).map_err(|e|anyhow::anyhow!("Source mounted cycle box: {e:?}"))?;}
                        self.controlled_appearance =
                            Some(presentation::ControlledAppearance::from_owner(
                                &self.game,
                                &self.player_vehicle,
                            )?);
                        self.foreground_bodies = None;
                        if let Some(motion) = incoming_motion {
                            self.controlled_view.adopt(self.scene_epoch, motion).expect(
                                "cold view admission checked before synchronous body transfer",
                            );
                        }
                        return Ok(true);
                    }
                    native_player_vehicle::CabinAction::Legacy(
                        native_player_vehicle::MountAction::None,
                    ) => return Ok(false),
                    native_player_vehicle::CabinAction::Legacy(
                        native_player_vehicle::MountAction::Hatch,
                    ) => {}
                    native_player_vehicle::CabinAction::ImmediateExit(_) => {
                        anyhow::bail!("unexpected exit during new cabin selection")
                    }
                }
            }
        }
        if self.game.driving && !self.game.boarding.active() {
            #[cfg(feature="rapier-physics")]
            if self.r2_prefix.is_some() {return Ok(true);}
            if let Some(impact) = self.player_vehicle.original_immediate_exit(&mut self.game,&world)
                .map_err(|e|anyhow::anyhow!("starting car exit: {e:?}"))? {
                if impact.hurt_points>0. { self.statistics.did(native_statistics::Event::MovingExit); self.hurt_on_foot(impact.hurt_points)?; }
                self.camera_shake=self.camera_shake.max(impact.shake);
                self.foreground_bodies=None;
                return Ok(true);
            }
        }
        Ok(self.game.interact(&world))
    }
    fn exit_controlled(&mut self, cause: native_player_vehicle::ExitCause) -> Result<()> {
        let mvp = self.mvp.as_ref().context("cycle world absent")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let (motion, _) = self
            .city_motion
            .as_mut()
            .context("controlled return owner absent")?;
        let outcome = self
            .player_vehicle
            .quick_exit(&mut self.game, motion, &world, cause)
            .map_err(|e| anyhow::anyhow!("cycle exit: {e:?}"))?;
        native_shared_bikes_host::left(&mut self.shared_bikes,&mut self.ticket_notice,outcome.vehicle,motion,self.progress.clock.t,self.pause_menu.status().language,&mut self.progress.wallet)?;
        self.statistics.exited(&outcome);
        if outcome.hurt_points > 0. {
            self.hurt_on_foot(outcome.hurt_points)?;
        }
        self.camera_shake = self.camera_shake.max(outcome.shake);
        outcome.after_hurt(&mut self.game);
        self.controlled_appearance = None;
        self.foreground_bodies = None;
        Ok(())
    }
    fn hatch_key(&self) -> u64 {
        (u64::from(self.scene_epoch) << 32) | 2
    }
    fn car_key(&self) -> u64 {
        self.player_vehicle
            .city_id()
            .map_or_else(|| self.hatch_key(), |id| id.encoded())
    }
    fn returned_controlled_id(&self) -> Option<sop_core::city_identity::CityActorId> {
        let id = self.controlled_view.history_id()?;
        self.city_motion.as_ref().and_then(|(motion, _)| {
            motion
                .loose()
                .iter()
                .find(|loose| loose.vehicle().id() == id && loose.vehicle().has_empty_cabin())
                .map(|loose| loose.vehicle().id())
        })
    }
    fn flush_controlled_return(&mut self) -> Result<()> {
        if self.player_vehicle.city_id().is_some() || self.controlled_view.id().is_none() {
            return Ok(());
        }
        let returned_id = self
            .returned_controlled_id()
            .context("actual returned cabin history is pending")?;
        let source = self
            .near_traffic_source
            .as_ref()
            .context("returned cabin source absent")?;
        let models = self.render_models();
        let model_reach = self.model_quality().car_reach as f32;
        let gpu = self.gpu.as_mut().context("returned cabin GPU preparing")?;
        self.controlled_view
            .prepare(native_controlled_view::Inputs {
                epoch: self.scene_epoch,
                source,
                body: None,
                returned_id: Some(returned_id),
                renderer: &mut gpu.renderer,
                camera: self.camera.context("returned cabin camera absent")?,
                aspect: gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32,
                view: sop_render::near_city_cars::NearView {
                    cockpit: None,
                    street: models,
                    reach: model_reach,
                },
            })
    }
    fn foreground_body_frame(&self, ground: &impl Ground) -> Result<presentation::BodyFrame> {
        if self.held_start_preview() {
            return presentation::BodyFrame::unpublished_start(&self.game, ground);
        }
        // This cache is only written from a coherent extraction of the original
        // hatch, and never crosses a scene/body lifetime or GPU identity.
        let held = self
            .player_vehicle
            .retained_transform(native_motion::Key::Foreground)
            .or_else(|| {
                self.original_hatch_pose
                    .filter(|(epoch, _)| *epoch == self.scene_epoch)
                    .map(|(_, pose)| pose)
            })
            .map(|pose| (native_motion::Key::Foreground, pose));
        let mut body=presentation::BodyContext::from_owner(
            &self.game,
            &self.player_vehicle,
            self.controlled_appearance,
            held,
        )?
        .extract(ground, self.progress.clock.night())?;
        if self.game.driving&&self.player_vehicle.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_police_body(&self.game.car){
            let paint=self.player_vehicle.city_paint().context("actual Police paint")?;
            let key=sop_core::traffic::CityVehicle::police_body_key_for(&self.game.car,paint).context("actual Police body key")?;
            let police_body=self.police.assets.as_ref().context("actual Police cabin bank")?.bodies.get(key);
            let pose=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|e|anyhow::anyhow!("actual Police SELF pose: {e:?}"))?;
            let dent=sop_render::near_city_cars::dents::Dents::from_car(&self.game.car);
            body.bus_seat=Some(sop_render::police_cars::player_seat(police_body,self.mvp.as_ref().and_then(|m|m.driver_seats.as_ref()).context("actual Police SELF donor bounds")?,pose.render_matrix_f64(),dent)?);
        }
        if self.game.driving&&self.player_vehicle.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_heavy_road_body(&self.game.car){
            let class=self.game.car.four_wheel().unwrap().class;let seat=self.heavy_roads.source.as_ref().and_then(|s|s.body(class)).and_then(|b|b.pages[1].driver_seat).context("actual heavy Source driver seat")?;
            let pose=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|e|anyhow::anyhow!("actual heavy SELF pose: {e:?}"))?;
            let dent=sop_render::near_city_cars::dents::Dents::from_car(&self.game.car);let fitted=self.mvp.as_ref().and_then(|m|m.driver_seats.as_ref()).context("actual heavy donor bounds")?.put_at(seat,0,false,pose.render_matrix_f64(),Some(dent.seat(seat[0],seat[1],seat[2],seat[3])?))?;
            body.bus_seat=Some(sop_world::models::avatar::AvatarSeat{seat:fitted,door:[0.;2],elapsed:0.,duration:0.62});
        }
        if self.game.driving && self.player_vehicle.city_id().is_some() && sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car){
            let bus=self.bus_service.owner.as_ref().context("actual controlled bus bank")?;
            let kind=usize::from(self.game.car.body_key()=="minibus");
            let seat=bus.assets.models.metadata.bodies[kind].pages[1].driver_seat.context("actual Source bus driver anchor")?;
            let pose=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|e|anyhow::anyhow!("actual Bus SELF pose: {e:?}"))?;
            let fitted=self.mvp.as_ref().and_then(|m|m.driver_seats.as_ref()).context("actual commercial donor bounds")?.put_at(seat,0,false,pose.render_matrix_f64(),Some(sop_render::near_city_cars::dents::Dents::from_car(&self.game.car).seat(seat[0],seat[1],seat[2],seat[3])?))?;
            body.bus_seat=Some(sop_world::models::avatar::AvatarSeat{seat:fitted,door:[0.;2],elapsed:0.,duration:0.62});
        }
        if let Some(bike)=&mut body.cycle {
            bike.shared=self.game.car.share.as_ref().and_then(|share|self.shared_bikes_source.as_ref()?.systems().get(share.system))
                .and_then(|s|sop_render::city_cycles::SharedBike::from_system(&s.id));
        }
        body.select_player_model(!self.photo.active() && self.render_models(), self.metro_trip.trip.is_some());
        // Source walker.mesh.visible gates the whole group, including the
        // detailed figure, carried bag and overhead ring. A driver's own
        // seat/rider picture is separate from the walking avatar.
        if self.tram_service.active() || self.bus_service.active() || self.taxi.riding()
            || self.funicular.active() || self.ferries.active() || self.boats.active()
            || self.player_air.active() || self.police.arrest.as_ref().is_some_and(|a| !a.visible)
        {
            body.frame.actors[0].visible = false;
        }
        Ok(body)
    }
    fn player_vehicle_status(&self) -> serde_json::Value {
        serde_json::json!({"original_present":self.player_vehicle.original_present(),"kind":self.game.car.logical_key(),
            "controlled":self.game.driving&&self.player_vehicle.city_id().is_some(),
            "source_police_taken":self.player_vehicle.source_police_taken(),
            "legacy_solver":self.game.car.physical.is_some(),
            "phase":self.player_vehicle.phase(),
            "presentation":self.controlled_view.status(),
            "restored_radio":self.radio_remembered.as_ref().map(|(key,station,_)|serde_json::json!({"key":key,"station":station})),
            "restored_station_for_active_body":self.radio_remembered.as_ref().filter(|(key,_,_)| *key == self.car_key()).map(|(_,station,_)| station),
            "id":self.player_vehicle.city_id(),"key":self.car_key(),
            "paint":self.player_vehicle.city_paint().or_else(||self.player_vehicle.original_paint()),"appearance_ready":self.controlled_appearance.is_some(),
            "parked":self.player_vehicle.parked().map(|p|serde_json::json!({"car":p.car,"support":p.support})),
            "loose_cabins":self.city_motion.as_ref().map(|(motion,_)|motion.loose().iter()
                .filter(|loose|loose.vehicle().car.four_wheel().is_some())
                .map(|loose|serde_json::json!({"id":loose.vehicle().id(),"empty":loose.vehicle().has_empty_cabin()||loose.vehicle().empty_source_bus()||loose.vehicle().empty_source_ambulance()||loose.vehicle().empty_source_fire(),"car":loose.vehicle().car,
                    "source_parked_handback":loose.vehicle().source_parked_handback().map(|(epoch,sequence)|serde_json::json!({"epoch":epoch,"sequence":sequence}))}))
                .collect::<Vec<_>>()),
            "rider":self.game.car.cycle_rider(),"animation":self.game.car.cycle_animation()})
    }
    fn vehicle_damage_status(&self) -> serde_json::Value {
        self.game.car.damage_state().map(|d|serde_json::json!({
            "damage":self.game.car.damage,"broken":d.broken(),"ram":d.ram(),"blows":d.blows(),"version":d.version()
        })).into()
    }
    // A tram sample or an arrest/recovery prefix can precede the city
    // continuation. A paused frame cannot finish any of them until resume.
    fn profile_frame_pending(&self) -> bool {
        self.retained_r2_frame() || self.city_continuation.is_some()
            || self.metro_trip.arrival.is_some()
            || self.player_air.pending() || self.medical.pending()
            || self.fire.pending() || self.refuse.pending()
    }
    fn pause_snapshot(&self) -> native_pause_menu::Snapshot {
        use native_pause_menu::{Gate, Operation, Snapshot};
        let operation = if self.menu_loading
            || self.startup_pending()
            || self.saved_io.is_some()
            || self.transfer.busy()
        {
            Operation::Loading
        } else if self.saves.busy() {
            Operation::Saving
        } else {
            Operation::Idle
        };
        let gate = if !self.saves.enabled() {
            Gate::ProfileDisabled
        } else if self.started.is_none() || self.mvp.is_none() || self.exit_requested {
            Gate::Preparing
        } else if operation != Operation::Idle {
            Gate::Busy
        } else if self.profile_frame_pending() {
            Gate::ResumeFirst
        } else if !self.player_settled() {
            Gate::Unsettled
        } else {
            Gate::Ready
        };
        let supported_car = self.player_vehicle.city_id().is_some()
            || self.game.car.four_wheel().is_some_and(|c| {
                c.class == sop_core::vehicle::FourWheelClass::Hatch && c.variant.is_none()
            });
        Snapshot {
            save: if gate == Gate::Ready && self.player_air.active() {
                Gate::Aircraft
            } else if gate == Gate::Ready && self.game.driving && !supported_car {
                Gate::Unsupported
            } else {
                gate
            },
            load: gate,
            operation,
        }
    }
    // Source main.ts runs scareAhead once after the complete real frame.
    // Scaled substeps and streaming continuations never spend extra RNG.
    fn finish_horn_frame(&mut self,dt:f64)->Result<()> {
        if self.player_air.active(){self.horn_gameplay.release();}
        let front=if let Some(owner)=self.tram_service.owner.as_ref().filter(|o|o.driving()) {
            Some(owner.ride.actual(&owner.service)?.parts[0])
        } else {None};
        if let Some(pulse)=self.horn_gameplay.advance_frame(u64::from(self.scene_epoch),dt,&self.game,front)
            &&let Some(crowd)=self.city_crowd.as_mut(){
            let affected=crowd.horn_scare(pulse.point,pulse.radius,&mut||self.random.draw())?;
            self.horn_gameplay.affected(affected);
        }
        Ok(())
    }
    fn horn_input(&mut self,on:bool) {
        if !on { self.frame_edges.release_bells(); }
        // Source honk(on): an accepted press in a car is also haptic('tick').
        let tick=self.horn_gameplay.input(u64::from(self.scene_epoch),on,self.game.driving&&!self.game.paused&&!self.player_air.active());
        self.audio_events.horn(on,&self.game,self.sound.as_mut());
        if tick {self.haptics.emit(native_gamepad::HapticKind::Tick,self.audio_preferences.haptics(),&mut self.pad_device);}
    }
    /// Browser wrapper gate(running): only focused, visible, unpaused, settled
    /// play buzzes; leaving it cancels the pulse in progress. O(1), no scan.
    fn sync_haptics(&mut self) {
        let playing = self.input_focused && !self.visibility.hidden() && !self.occluded && !self.suspended
            && !self.exit_requested && !self.game.paused && !self.menu_loading
            && self.started.is_some() && !self.start.screen.is_open()
            && self.pending_restore.is_none() && self.cold_startup.is_none();
        if self.haptics.gate(playing) {
            self.pad_device.stop_rumble();
        }
        use native_pause_menu::Vibration;
        self.pause_menu.report_vibration(if !self.audio_preferences.haptics() {
            Vibration::Off
        } else if self.pad_device.rumble_unsupported() {
            Vibration::Unsupported
        } else {
            Vibration::On
        });
    }
    /// Scene replacement/load: nothing from the old scene keeps buzzing.
    fn cancel_haptics(&mut self) {
        self.haptics.gate(false);
        self.pad_device.stop_rumble();
    }
    /// Pause menu vibration switch: Source setHaptics (memory, caught write,
    /// tick when enabled). Only an actual change reaches it.
    fn set_haptics(&mut self, on: bool) {
        if on == self.audio_preferences.haptics() {
            return;
        }
        self.statistics.switch("Vibration",on);
        self.haptics_receipt = Some(self.audio_preferences.set_haptics(on));
        if !on {
            self.pad_device.stop_rumble();
        } else {
            self.haptics.ui(native_gamepad::HapticKind::Tick, on, self.input_focused, &mut self.pad_device);
        }
        self.sync_haptics();
    }
    fn clear_play_input(&mut self) {
        #[cfg(feature="rapier-physics")]
        { self.launch_drive = None; }
        self.frame_edges = Default::default();
        self.exit_after_frame=None;
        self.scripted_pad_clock.complete();
        self.transit_card=None;
        self.pistol.clear();self.keys.clear();
        self.keyboard_keys.clear();
        self.pad.suspend();self.street_touch.cancel();
        self.input = Controls::default();
        self.release_look();
        self.photo_drag = None;
        self.mouse_position = None;
        self.horn_input(false);
    }
    fn pause_action(
        &mut self,
        action: PauseMenuAction,
        event_loop: &ActiveEventLoop,
    ) -> Result<()> {
        self.pointer.invalidate();
        use native_pause_menu::{Action, Key, Notice, Transition};
        if self.controls_help.is_open() {return match action {PauseMenuAction::Toggle|PauseMenuAction::Close=>self.controls_help_action(sop_app::mvp::ControlsHelpAction::Close),_=>Ok(())};}
        if self.weather.borrow().open {return self.weather_action(match action {PauseMenuAction::Toggle|PauseMenuAction::Close=>native_weather::Action::Close,PauseMenuAction::Up=>native_weather::Action::Up,PauseMenuAction::Down=>native_weather::Action::Down,PauseMenuAction::Activate=>native_weather::Action::Activate,_=>return Ok(())});}
        if self.first_person_settings.is_open() {
            return match action {
                PauseMenuAction::Toggle | PauseMenuAction::Close =>
                    self.first_person_settings_action(FirstPersonSettingsAction::Close),
                _ => Ok(()),
            };
        }
        if self.transfer.is_open() {
            return match action {
                PauseMenuAction::Toggle | PauseMenuAction::Close => {
                    self.transfer_key(native_save_transfer::Key::Cancel)
                }
                PauseMenuAction::Activate => self.transfer_key(native_save_transfer::Key::Confirm),
                _ => Ok(()),
            };
        }
        if self.settings_panel.is_open() {
            return self.settings_panel_action(match action {
                PauseMenuAction::Toggle | PauseMenuAction::Close => SettingsAction::Back,
                PauseMenuAction::Up => SettingsAction::Up,
                PauseMenuAction::Down => SettingsAction::Down,
                PauseMenuAction::Activate => SettingsAction::Activate,
                PauseMenuAction::Sound => return self.settings_action(AudioSettingsAction::Toggle),
                PauseMenuAction::Language | PauseMenuAction::Difficulty => return Ok(()),
            });
        }
        if self.saved_games.is_open() {
            return match action {
                PauseMenuAction::Sound => self.settings_action(AudioSettingsAction::Toggle),
                PauseMenuAction::Language | PauseMenuAction::Difficulty => Ok(()),
                _ => self.saved_action(match action {
                    PauseMenuAction::Toggle | PauseMenuAction::Close => SavedGamesAction::Back,
                    PauseMenuAction::Up => SavedGamesAction::Up,
                    PauseMenuAction::Down => SavedGamesAction::Down,
                    PauseMenuAction::Activate => SavedGamesAction::Activate,
                    PauseMenuAction::Sound | PauseMenuAction::Language | PauseMenuAction::Difficulty => unreachable!(),
                }),
            };
        }
        self.pause_menu.report_difficulty(self.audio_preferences.difficulty());
        let snapshot = self.pause_snapshot();
        if matches!(action, PauseMenuAction::Toggle) {
            match self.pause_menu.toggle(self.game.paused, snapshot.operation) {
                Transition::Opened => {
                    self.statistics.did(native_statistics::Event::Settings);
                    self.clear_play_input();
                    self.game.paused = true;
                }
                Transition::Closed { restore_pause } => self.game.paused = restore_pause,
                Transition::Blocked => {}
            }
        } else {
            let key = match action {
                PauseMenuAction::Close => Key::Close,
                PauseMenuAction::Up => Key::Up,
                PauseMenuAction::Down => Key::Down,
                PauseMenuAction::Activate => Key::Activate,
                PauseMenuAction::Sound => Key::Sound,
                PauseMenuAction::Language => Key::Language,
                PauseMenuAction::Difficulty => Key::Difficulty,
                PauseMenuAction::Toggle => unreachable!(),
            };
            match self.pause_menu.input(key, snapshot) {
                Action::Resume { restore_pause } => {
                    self.game.paused = restore_pause;
                    self.clear_play_input();
                }
                Action::SaveManual => {
                    if let Err(error) = self.request_save(None) {
                        self.pause_menu.report(Notice::WriteFailed);
                        tracing::warn!(%error,"manual menu save unavailable");
                    }
                }
                Action::LoadManual => {
                    self.saved_games.open();
                    self.refresh_saved_catalog()?;
                }
                Action::Difficulty => {self.audio_preferences.cycle_difficulty();self.statistics.setting("Difficulty",self.audio_preferences.difficulty().as_str());self.pause_menu.report_difficulty(self.audio_preferences.difficulty());},
                Action::AudioSettings => self.settings_action(AudioSettingsAction::Toggle)?,
                Action::WeatherSettings => {if let Err(error)=self.require_weather_picture(){self.pause_menu.report(Notice::Unavailable(if self.options.stream&&self.options.source_atmosphere{native_pause_menu::Gate::Preparing}else{native_pause_menu::Gate::Unsupported}));tracing::warn!(%error,"weather selector unavailable");}else{self.weather.borrow_mut().enter(self.progress.weather.kind(),self.progress.weather.fixed,self.progress.weather.live);}},
                Action::Language => self.switch_language(),
                Action::Settings => self.settings_panel.open(),
                Action::NewGame => {if let Err(error)=self.begin_live_new_game(){self.pause_menu.report(native_pause_menu::Notice::WriteFailed);tracing::warn!(%error,"New game unavailable; current scene retained");}}
                Action::ReturnToMenu => {if let Err(error)=self.begin_return_to_menu(){self.pause_menu.report(Notice::WriteFailed);tracing::warn!(%error,"Return to main menu unavailable; current scene retained");}}
                Action::Quit => self.request_exit(event_loop),
                Action::Ignored | Action::Consumed => {}
            }
        }
        self.sync_audio_state();
        Ok(())
    }
    fn saved_snapshot(&self) -> native_saved_games::Snapshot {
        use native_saved_games::{Operation, Snapshot};
        Snapshot {
            enabled: self.saves.enabled() && self.started.is_some() && !self.exit_requested,
            operation: if self.menu_loading
                || self.startup_pending()
                || self.transfer.busy()
            {
                Operation::Loading
            } else if let Some((_, op)) = self.saved_io {
                op
            } else if self.saves.busy() {
                Operation::Saving
            } else {
                Operation::Idle
            },
        }
    }
    fn refresh_saved_catalog(&mut self) -> Result<()> {
        use native_saved_games::Operation;
        anyhow::ensure!(
            self.saved_snapshot().operation == Operation::Idle,
            "profile operation is busy"
        );
        let root = self.options.save_dir.clone().context("saving is off")?;
        let area = self
            .mvp
            .as_ref()
            .context("game is preparing")?
            .world
            .index
            .area
            .clone();
        self.saved_serial = self
            .saved_serial
            .checked_add(1)
            .context("catalog lifetime exhausted")?;
        let serial = self.saved_serial;
        self.saved_io = Some((serial, Operation::Reading));
        let proxy = self.proxy.clone();
        let language = self.pause_menu.status().language;
        self.runtime.spawn_blocking(move || {
            let _ = proxy.send_event(Event::SaveCatalog(
                serial,
                std::panic::catch_unwind(|| saves::catalog::read_with_language(&root, &area, language))
                    .unwrap_or_else(|_| saves::catalog::Catalog {
                        entries: Vec::new(), language: None, issue: Some(saves::catalog::Issue::Read),
                    }),
            ));
        });
        Ok(())
    }
    fn saved_action(&mut self, action: SavedGamesAction) -> Result<()> {
        self.saved_input(action, false)
    }
    fn saved_input(&mut self, action: SavedGamesAction, controller: bool) -> Result<()> {
        self.pointer.invalidate();
        use native_saved_games::{Action, Key, Operation};
        if self.transfer.is_open() {
            return match action {
                SavedGamesAction::Back => self.transfer_key(native_save_transfer::Key::Cancel),
                SavedGamesAction::Activate => self.transfer_key(native_save_transfer::Key::Confirm),
                _ => Ok(()),
            };
        }
        let key = match action {
            SavedGamesAction::Up => Key::Up,
            SavedGamesAction::Down => Key::Down,
            SavedGamesAction::Left => Key::Left,
            SavedGamesAction::Right => Key::Right,
            SavedGamesAction::Activate => Key::Activate,
            SavedGamesAction::Delete => Key::Delete,
            SavedGamesAction::Refresh => Key::Refresh,
            SavedGamesAction::Back => Key::Back,
        };
        let snapshot = self.saved_snapshot();
        let now = self.launched.elapsed();
        let action = if controller {
            self.saved_games.controller_input(key, snapshot, now)
        } else {
            self.saved_games.input(key, snapshot, now)
        };
        match action {
            Action::Refresh => self.refresh_saved_catalog()?,
            Action::Export => self.transfer_export(None)?,
            Action::Import => self.choose_import_path()?,
            Action::Load { slot, revision } => self.begin_menu_load(slot, revision)?,
            Action::Delete { slot, revision } => {
                let root = self.options.save_dir.clone().context("saving is off")?;
                self.saved_serial = self
                    .saved_serial
                    .checked_add(1)
                    .context("catalog lifetime exhausted")?;
                let serial = self.saved_serial;
                self.saved_io = Some((serial, Operation::Deleting));
                let proxy = self.proxy.clone();
                self.runtime.spawn_blocking(move || {
                    let result = std::panic::catch_unwind(|| saves::catalog::remove(&root, &slot, revision))
                        .map_err(|_| "saved game deletion worker failed".to_owned())
                        .and_then(|result| result.map_err(|e| e.to_string()));
                    let _ = proxy.send_event(Event::SaveDeleted(serial, result));
                });
            }
            Action::Back | Action::Consumed => {}
        }
        Ok(())
    }
    fn begin_menu_load(&mut self, slot: String, revision: [u8; 32]) -> Result<()> {
        anyhow::ensure!(!self.profile_frame_pending(),"city Source phase is preparing");
        anyhow::ensure!(
            !self.transfer.busy() && !self.transfer.is_open(),
            "save transfer is pending"
        );
        anyhow::ensure!(
            !self.menu_loading
                && !self.startup_pending()
                && !self.saves.busy()
                && self.saved_io.is_none(),
            "profile operation is busy"
        );
        let root = self.options.save_dir.clone().context("saving is off")?;
        let mvp = self.mvp.as_ref().context("game is preparing")?;
        let index = mvp.world.index.clone();
        let paint = mvp.car_paint.clone();
        self.scene_epoch
            .checked_add(1)
            .context("scene lifetime exhausted")?;
        self.menu_load_serial = self
            .menu_load_serial
            .checked_add(1)
            .context("load lifetime exhausted")?;
        let serial = self.menu_load_serial;
        let police=self.options.police;let police_r2=self.options.rapier_r2;
        self.menu_loading = true;
        self.clear_play_input();
        self.game.paused = true;
        let proxy = self.proxy.clone();
        self.runtime.spawn_blocking(move || {
            let result = saves::load::read_listed(&root, &slot, &index, &paint, police, police_r2, revision).map(Box::new);
            let _ = proxy.send_event(Event::MenuLoadRead(serial, result));
        });
        Ok(())
    }
    fn menu_load_failed(&mut self, kind: saves::load::Kind, error: impl std::fmt::Display) {
        use native_pause_menu::Notice;
        tracing::warn!(%error,"manual menu load failed; current scene retained");
        self.pending_restore = None;
        self.startup_stock = None;
        self.cold_startup = None;
        self.restore_placed = None;
        self.menu_candidate = None;
        self.source_crowd.cancel_unpublished();self.parking.cancel_candidate(self.streaming.as_mut());
        self.menu_loading = false;
        self.pause_menu.report(match kind {
            saves::load::Kind::NoSave => Notice::NoSave,
            saves::load::Kind::Read => Notice::ReadFailed,
            saves::load::Kind::Unsupported => Notice::UnsupportedSave,
            saves::load::Kind::Write => Notice::WriteFailed,
        });
        self.saved_games.report(match kind {
            saves::load::Kind::NoSave => native_saved_games::Notice::NoSave,
            saves::load::Kind::Read => native_saved_games::Notice::ReadFailed,
            saves::load::Kind::Unsupported => native_saved_games::Notice::Unsupported,
            saves::load::Kind::Write => native_saved_games::Notice::WriteFailed,
        });
        self.sync_audio_state();
    }
    fn prepare_menu_candidate(
        &mut self,
        mut resume: saves::restore::Resume,
        foot: [f64; 2],
        semantic_sources:native_fire_sources::Candidate,
    ) -> Result<()> {
        if resume.weather_requires_picture() {self.require_weather_picture()?;}
        let mission_seed = resume.mission_seed();
        if resume.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Taxi) {
            self.require_taxi_missions(mission_seed)?;
        }
        let candidate_ids=if let Some(cold)=&self.source_crowd.cold {Some(cold.ids.clone())}
            else if let Some(stream)=&self.streaming {Some(self.fresh_city_ids(stream.navigation.drive.budget())?)}else{None};
        // Prepay the fresh book against the SAME candidate city before taking
        // constructor state, adopting a body or writing the selected auto save.
        let fresh_shared_bikes=self.fresh_shared_book(candidate_ids.as_ref())?;
        let mut source_cold=self.source_crowd.cold.take();
        let mvp = self.mvp.as_ref().context("resume model not ready")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let mut game = Game::default();
        game.view = self.game.view;
        game.walker.x = resume.target[0];
        game.walker.y = resume.target[1];
        let source_startup=self.options.stream && !self.options.foundation;
        if !source_startup && !resume.is_cycle() && !resume.is_owned_four_wheel(){game.car=sop_core::driving::Car::new(resume.target[0]-2.,resume.target[1]+5.,game.walker.h);}
        let mut startup_player=if source_startup{
            let stream=self.streaming.as_ref().context("geographic startup metadata absent")?;
            let stock=self.startup_stock.as_mut().context("geographic startup candidate absent")?;
            game.walker.h=stock.heading().context("startup heading absent")?;
            anyhow::ensure!(stock.ready(stream.index(),&stream.navigation,u64::from(self.scene_epoch.checked_add(1).context("startup epoch exhausted")?),resume.target,&world)?,"Source startup readiness changed");Default::default()
        }else{Default::default()};
        let progress = if let Some(cold)=&source_cold {cold.progress.clone()}else {let now=if let Some(ms)=self.options.test_initial_time_ms.or(self.options.profile_population_time_ms) {self.civil_clock.at_millis(ms)?} else {self.civil_clock.now()?};self.options.launch.resume_base(now, &self.progress)?};
        let mut startup_random=source_startup.then_some(source_cold.as_ref().map_or((self.random.draws(),self.random),|c|(c.before,c.random)));
        let trams=if let Some(cold)=&mut source_cold{cold.trams.take()}else if let Some((_,random))=&mut startup_random{self.construct_tram_candidate(self.scene_epoch.checked_add(1).context("tram epoch exhausted")?,&progress.clock,random)?}else{None};
        let starter=if let Some((_,random))=&mut startup_random{
            let stream=self.streaming.as_ref().context("startup graph absent")?;
            let ids=match &candidate_ids{Some(ids)=>ids.clone(),None=>sop_core::city_identity::CityIds::new(stream.navigation.drive.budget(),1024)?};

            let stock=self.startup_stock.as_mut().context("startup selection absent")?;
            self.parking.initialize_departures(self.scene_epoch.checked_add(1).context("pavement startup epoch")?,random)?;
            ids.source_loose_append_room(2)?;
            startup_player=stock.prepare_source(stream.index(),&stream.navigation,(u64::from(self.scene_epoch.checked_add(1).context("startup epoch exhausted")?),resume.target),&mut game,&world,random)?;
            startup_player.publish_source_original(&mut game,&ids).map_err(|e|anyhow::anyhow!("Source Original membership: {e:?}"))?;
            native_startup_stock_main::prepare_starter(stock,&stream.navigation,&ids,&world,random)?
        }else{None};
        if source_startup || resume.needs_constructor(){
            let (_,random)=startup_random.as_mut().context("Source constructor choice requires actual streamed startup order")?;
            let budget=self.streaming.as_ref().context("Source constructor graph absent")?.navigation.drive.budget();
            resume.resolve_constructor(random,budget)?;
        }
        let epoch = self
            .scene_epoch
            .checked_add(1)
            .context("scene lifetime exhausted")?;
        let mut bus_candidate=None;
        let mut source_hatch=None;
        let (
            mut prepared,
            poses,
            mut player,
            mut motion,
            appearance,
            bodies,
            original_transform,
            car_key,
            controlled_motion,
            prepared_traffic,
        ) = if resume.owned_four_wheel_class().is_some_and(|c|matches!(c,sop_core::vehicle::FourWheelClass::Bus|sop_core::vehicle::FourWheelClass::Minibus)) {
            anyhow::ensure!(self.options.buses&&self.options.rapier_r2,"Bus saves require actual bus bank and Rapier R2");
            let bank=self.bus_service.restore_bank().context("saved Bus bank preparing")?;
            anyhow::ensure!(self.gpu.as_ref().is_some_and(|g|g.renderer.buses_ready(&bank.models)),"saved Bus GPU preparing");
            let graph=&self.streaming.as_ref().context("saved Bus actual map")?.navigation.drive;
            let ids=match &candidate_ids{Some(ids)=>ids.clone(),None=>sop_core::city_identity::CityIds::new(graph.budget(),1024)?};
            let mut c=native_bus_restore::prepare(resume,game,progress,foot,mvp,&world,graph,&ids,startup_player,&bank.models, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            c.traffic.prepare_buses(graph)?;
            let mut owner=Box::new(native_buses::State::for_population(bank.clone(),epoch,graph,self.bus_service.owner.as_ref())?);owner.restored=c.player.city_id();bus_candidate=Some(owner);
            (c.prepared,c.poses,c.player,Some((c.motion,c.bridge)),Some(c.appearance),Some(c.bodies),c.original_transform,Some(c.key),None,Some(c.traffic))
        }else if resume.owned_four_wheel_class().is_some_and(|c|c.heavy_road()){
            anyhow::ensure!(self.options.rapier_r2&&self.options.near_traffic_cache.is_some(),"heavy road saves require actual kit and Rapier R2");
            let bank=self.heavy_roads.source.as_ref().context("saved heavy kit preparing")?;anyhow::ensure!(self.gpu.as_ref().is_some_and(|g|g.renderer.heavy_roads_ready(bank)),"saved heavy GPU preparing");
            let graph=&self.streaming.as_ref().context("saved heavy actual map")?.navigation.drive;let ids=match &candidate_ids{Some(ids)=>ids.clone(),None=>sop_core::city_identity::CityIds::new(graph.budget(),1024)?};
            let c=native_heavy_road_restore::prepare(resume,game,progress,foot,mvp,&world,graph,&ids,startup_player,bank, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            (c.prepared,c.poses,c.player,Some((c.motion,c.bridge)),Some(c.appearance),Some(c.bodies),c.original_transform,Some(c.key),None,Some(c.traffic))
        }else if resume.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Police){
            anyhow::ensure!(self.options.police&&self.options.rapier_r2,"Police saves require actual Police assets and Rapier R2");
            let assets=self.police.assets.as_ref().context("saved Police bank preparing")?;
            anyhow::ensure!(self.gpu.as_ref().is_some_and(|g|g.renderer.police_cars_ready(&assets.bodies)),"saved Police GPU preparing");
            let graph=&self.streaming.as_ref().context("saved Police actual map")?.navigation.drive;
            let ids=match &candidate_ids{Some(ids)=>ids.clone(),None=>sop_core::city_identity::CityIds::new(graph.budget(),1024)?};
            let c=native_police_restore::prepare(resume,game,progress,foot,mvp,&world,graph,&ids,startup_player,&assets.bodies, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            (c.prepared,c.poses,c.player,Some((c.motion,c.bridge)),Some(c.appearance),Some(c.bodies),c.original_transform,Some(c.key),None,Some(c.traffic))
        }else if resume.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Fire){
            anyhow::ensure!(self.options.fire_brigade&&self.options.rapier_r2,"fire saves require actual fire assets and Rapier R2");
            let assets=self.fire.assets.as_ref().context("saved fire bank preparing")?;
            anyhow::ensure!(self.gpu.as_ref().is_some_and(|g|g.renderer.fire_engines_ready(&assets.body)),"saved fire GPU preparing");
            let graph=&self.streaming.as_ref().context("saved fire actual map")?.navigation.drive;
            let ids=match &candidate_ids{Some(ids)=>ids.clone(),None=>sop_core::city_identity::CityIds::new(graph.budget(),1024)?};
            let c=native_fire_restore::prepare(resume,game,progress,foot,mvp,&world,graph,&ids,startup_player,&assets.body, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            (c.prepared,c.poses,c.player,Some((c.motion,c.bridge)),Some(c.appearance),Some(c.bodies),c.original_transform,Some(c.key),None,Some(c.traffic))
        }else if resume.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Ambulance){
            anyhow::ensure!(self.options.ambulances&&self.options.rapier_r2,"ambulance saves require actual medical bank and Rapier R2");
            let assets=self.medical.assets.as_ref().context("saved ambulance bank preparing")?;
            anyhow::ensure!(self.gpu.as_ref().is_some_and(|g|g.renderer.ambulances_ready(&assets.body)),"saved ambulance GPU preparing");
            let graph=&self.streaming.as_ref().context("saved ambulance actual map")?.navigation.drive;
            let ids=match &candidate_ids{Some(ids)=>ids.clone(),None=>sop_core::city_identity::CityIds::new(graph.budget(),1024)?};
            let c=native_medical_restore::prepare(resume,game,progress,foot,mvp,&world,graph,&ids,startup_player,&assets.body, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            (c.prepared,c.poses,c.player,Some((c.motion,c.bridge)),Some(c.appearance),Some(c.bodies),c.original_transform,Some(c.key),None,Some(c.traffic))
        }else if resume.owned_four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Hatch) {
            anyhow::ensure!(self.options.stream&&!self.options.foundation,"Source Hatch saves require the streamed actual Hatch model");
            anyhow::ensure!(self.gpu.as_ref().is_some_and(|g|g.renderer.source_hatch_ready()&&g.renderer.detailed_avatar_active()),"saved Source Hatch binding preparing");
            let graph=&self.streaming.as_ref().context("saved Hatch actual graph")?.navigation.drive;
            let ids=match &candidate_ids{Some(ids)=>ids.clone(),None=>sop_core::city_identity::CityIds::new(graph.budget(),1024)?};
            let c=native_source_hatch::prepare(resume,game,progress,foot,mvp,&world,graph,&ids,startup_player,epoch, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            let key=c.view.id().encoded();source_hatch=Some(c.view);
            (c.prepared,c.poses,c.player,Some((c.motion,c.bridge)),Some(c.appearance),Some(c.bodies),c.original_transform,Some(key),None,Some(c.traffic))
        }else if resume.is_owned_four_wheel() {
            anyhow::ensure!(
                self.options.traffic,
                "Sedan saves require --traffic and prepared near bodies"
            );
            let graph = &self
                .streaming
                .as_ref()
                .context("Sedan save requires streaming")?
                .navigation
                .drive;
            let ids = match &candidate_ids {
                Some(ids) => ids.clone(),
                None => sop_core::city_identity::CityIds::new(graph.budget(), 1024)?,
            };

            let gpu = self.gpu.as_ref().context("Sedan renderer absent")?;
            let near = self
                .near_traffic_source
                .as_ref()
                .context("Sedan near source absent; supply --near-traffic-cache")?;
            let candidate = native_four_wheel_scene::prepare_with_original(
                resume,
                game,
                progress,
                foot,
                native_four_wheel_scene::Inputs {
                    mvp,
                    near,
                    ground: &world,
                    original_ground: &world,
                    ready: native_four_wheel_scene::Ready::from_renderer(&gpu.renderer, near)?,
                },
                graph,
                &ids,
                startup_player, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            anyhow::ensure!(
                Arc::ptr_eq(&candidate.near_source, near),
                "prepared Sedan near source replaced"
            );
            let key = candidate.car_key();
            (
                candidate.prepared,
                candidate.poses,
                candidate.player,
                Some((candidate.motion, candidate.bridge)),
                Some(candidate.appearance),
                Some(candidate.bodies),
                candidate.original_transform,
                Some(key),
                Some(candidate.controlled_motion),
                Some(candidate.traffic),
            )
        } else if resume.is_cycle() {
            anyhow::ensure!((self.options.cycles || self.options.stream && !self.options.foundation), "cycle saves require actual cycle consumers");
            let stream = self
                .streaming
                .as_ref()
                .context("cycle save requires streaming")?;
            let budget = stream.navigation.drive.budget();
            let ids = match &candidate_ids {
                Some(ids) => ids.clone(),
                None => sop_core::city_identity::CityIds::new(budget, 1024)?,
            };

            let gpu = self.gpu.as_ref().context("cycle renderer absent")?;
            let view = self.cycle_visuals.as_ref().context("cycle assets absent")?;
            let candidate = native_cycle_scene::prepare_with_original(
                resume,
                game,
                progress,
                foot,
                native_cycle_scene::Inputs {
                    mvp,
                    cycles: &view.assets,
                    ground: &world,
                    original_ground: &world,
                    ready: native_cycle_scene::Ready::from_renderer(&gpu.renderer),
                },
                budget,
                &ids,
                startup_player, native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;
            let key = candidate.car_key();
            (
                candidate.prepared,
                candidate.poses,
                candidate.player,
                Some((candidate.motion, candidate.bridge)),
                Some(candidate.appearance),
                Some(candidate.bodies),
                candidate.original_transform,
                Some(key),
                None,
                None,
            )
        } else {
            let prepared = saves::load::prepare(resume, game, progress, foot, &world)?;
            sop_core::presentation::try_extract(&prepared.game, &world)
                .map_err(|e| anyhow::anyhow!("loaded presentation: {e:?}"))?;
            let poses = presentation::ForegroundPoses::new(
                mvp,
                presentation::HatchInput::from_game(
                    &prepared.game,
                    prepared.progress.clock.night(),
                ),
            )?;
            let _ = poses.avatar_packet(mvp)?;
            let original_transform=if startup_player.original_present(){Some(sop_core::presentation::car_transform(&prepared.game.car,&prepared.game.car_support,&world).map_err(|e|anyhow::anyhow!("foot startup Original pose: {e:?}"))?)}else{None};
            let key = prepared.had_car.then_some((u64::from(epoch) << 32) | 2);
            (
                prepared,
                poses,
                startup_player,
                None,
                None,
                None,
                original_transform,
                key,
                None,
                None,
            )
        };
        if source_startup{native_startup_stock_main::attach_starter(&mut motion,starter,&world,self.streaming.as_ref().context("startup bridge graph absent")?.navigation.drive.budget(), native_motion::MotionStorage::cache(&self.streaming.as_ref().context("Motion actual Cache absent")?.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)?;}
        let mut controlled_view = native_controlled_view::State::default();
        if let Some(motion) = controlled_motion {
            controlled_view.adopt(epoch, motion)?;
        }
        let mut traffic = if prepared_traffic.is_some() {
            prepared_traffic
        } else if motion.is_some() {
            let graph = &self
                .streaming
                .as_ref()
                .context("cycle graph absent")?
                .navigation
                .drive;
            Some(native_traffic::NativeTraffic::new(
                graph,
                candidate_ids
                    .as_ref()
                    .context("cycle host identities absent")?
                    .clone(),
                Default::default(),
            )?)
        } else {
            None
        };
        let startup_contacts=if source_startup{
            let nav=&self.streaming.as_ref().context("startup navigation absent")?.navigation;
            let crowd=if let Some(cold)=source_cold.take(){cold.crowd}else{native_crowd::NativeCrowd::new_with_capacity(&nav.walk,candidate_ids.as_ref().context("startup IDs absent")?.clone(),usize::from(self.options.crowd),native_crowd::local_capacity(self.options.trams,self.options.fire_brigade||self.options.player_helicopters))?};
            let mut contacts=native_motion_bridge::cycles::NativeCycleContacts::new(nav.drive.budget())?;
            let (body,bridge)=motion.as_mut().context("startup Motion absent")?;
            bridge.refresh_poses_owned_with_cycles(body,traffic.as_mut().context("startup Traffic absent")?,&mut player.bodies(&mut prepared.game),&world,&mut contacts).map_err(|e|anyhow::anyhow!("startup candidate pose: {e:?}"))?;
            let mut people=native_person_contacts::NativePersonContacts::new_population(Default::default(),crowd.capacity(),nav.drive.budget())?;
            self.parking.bind_queries(self.streaming.as_ref().unwrap(),epoch,traffic.as_mut().unwrap(),&mut people)?;
            self.parking.omit_startup_overlap(epoch,&player,&prepared.game)?; Some((crowd,contacts,people))
        }else{None};
        let cycles = if source_startup && self.options.crowd {None}else{self
            .cycle_visuals
            .as_ref()
            .map(|view| {
                if source_startup && self.options.crowd {native_cycle_view::CycleView::new_population(
                    view.assets.clone(),
                    &mvp.avatar,
                    self.crowd_visuals
                        .as_ref()
                        .context("cycle M013 source absent")?
                        .prepared
                        .clone(),
                    native_crowd_view::outfit,
                    self.source_crowd_settings().capacity(),
                    self.streaming.as_ref().context("candidate cohort graph absent")?.navigation.drive.budget(),
                )}else if source_startup{native_cycle_view::CycleView::new_source_bounded(view.assets.clone(),&mvp.avatar,self.crowd_visuals.as_ref().context("cycle M013 source absent")?.prepared.clone(),native_crowd_view::outfit,self.streaming.as_ref().context("same candidate avatar Graph")?.navigation.drive.budget())}else{native_cycle_view::CycleView::new(view.assets.clone(),&mvp.avatar,self.crowd_visuals.as_ref().context("cycle M013 source absent")?.prepared.clone(),native_crowd_view::outfit)}
            })
            .transpose()?};
        self.menu_candidate = Some(Box::new(MenuCandidate {
            semantic_sources,
            ids:candidate_ids,
            buses:bus_candidate,
            prepared: native_live_new_game_main::Session::Restored(prepared),
            mission_seed,
            poses,
            player,
            traffic,
            motion,
            appearance,
            bodies,
            original_transform,
            controlled_view,
            source_hatch,
            car_key,
            cycles,
            startup_contacts,
            startup_random,
            trams,
            shared_bikes:fresh_shared_bikes,
            startup: !self.menu_loading,
            epoch,
            written: false,
            write_started:false,
        }));
        self.menu_loading = true;
        // Exact candidate IDs now exist. Prepay before population work and the
        // auto writer; credit backpressure keeps this same candidate owned.
        self.prepay_menu_candidate_sources()?;
        Ok(())
    }
    fn prepay_menu_candidate_sources(&mut self)->Result<bool>{
        let Some(c)=self.menu_candidate.as_ref()else{return Ok(true);};
        if matches!(c.prepared,native_live_new_game_main::Session::FreshHeldStart(_)){return Ok(true);}
        let requested=self.mission_sources_requested(c.mission_seed.is_ok())
            && !(self.fire.source_epoch()==Some(c.epoch)&&self.fire.sources.is_some());
        let c=self.menu_candidate.as_mut().unwrap();
        if !requested {
            return if let (Some(stream),Some(ids))=(&self.streaming,c.ids.as_ref()){
                Ok(c.semantic_sources.prepay(false,&stream.navigation.drive,ids,&stream.cache)?)
            }else{Ok(c.semantic_sources.not_requested()?)};
        }
        let stream=self.streaming.as_ref().context("Source reference graph not prepared")?;
        let ids=c.ids.as_ref().context("Source semantic candidate issuer absent")?;
        Ok(c.semantic_sources.prepay(true,&stream.navigation.drive,ids,&stream.cache)?)
    }
    fn maybe_commit_menu_load(&mut self) -> Result<()> {
        if self.menu_candidate.is_some()&&self.cycle_take.active(){self.cancel_cycle_take()?;}
        if let Some(c)=&self.menu_candidate&&let Some(book)=&c.shared_bikes{anyhow::ensure!(c.ids.as_ref().is_some_and(|ids|book.owns_city(ids)),"saved candidate shared-bike identity owner mismatch before write");}
        if self.menu_candidate.as_ref().is_some_and(|c|!c.write_started && !c.prepared.keeps_auto()){
            if !self.prepay_menu_candidate_sources()?{return Ok(());}
            if !self.poll_candidate_population()? {return Ok(());}
            // Population admission may grow this SAME namespace. Pay its exact
            // resulting DTO union before any auto-save bytes can be written.
            if !self.prepay_menu_candidate_sources()?{return Ok(());}
            let candidate=self.menu_candidate.as_mut().unwrap();
            let native_live_new_game_main::Session::Restored(prepared)=&candidate.prepared else{return Ok(());};
            let job=prepared.auto_job(self.options.save_dir.clone().context("saving is off")?);
            candidate.write_started=true;
            let proxy=self.proxy.clone();let serial=self.menu_load_serial;
            self.runtime.spawn_blocking(move||{let _=proxy.send_event(Event::MenuLoadWritten(serial,job.run()));});
        }
        if !self.menu_candidate.as_ref().is_some_and(|c| c.written || c.prepared.keeps_auto())
            || self.gpu.is_none()
            || self.initializing
        {
            return Ok(());
        }
        if self.menu_candidate.as_ref().is_some_and(|c|c.player.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_police_body(&c.prepared.game().car)){
            let renderer=&self.gpu.as_ref().context("loaded Police renderer absent")?.renderer;
            if !self.police.assets.as_ref().is_some_and(|a|renderer.police_cars_ready(&a.bodies))||!renderer.hatch_active()||!renderer.detailed_avatar_active(){return Ok(());}
        }else if self.menu_candidate.as_ref().is_some_and(|c|c.player.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_fire_body(&c.prepared.game().car)){
            let renderer=&self.gpu.as_ref().context("loaded fire renderer absent")?.renderer;
            if !self.fire.assets.as_ref().is_some_and(|a|renderer.fire_engines_ready(&a.body))||!renderer.hatch_active()||!renderer.detailed_avatar_active(){return Ok(());}
        }else if self.menu_candidate.as_ref().is_some_and(|c|c.player.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_ambulance_body(&c.prepared.game().car)){
            let renderer=&self.gpu.as_ref().context("loaded ambulance renderer absent")?.renderer;
            if !self.medical.assets.as_ref().is_some_and(|a|renderer.ambulances_ready(&a.body))||!renderer.hatch_active()||!renderer.detailed_avatar_active(){return Ok(());}
        }else if self.menu_candidate.as_ref().is_some_and(|c|c.player.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_heavy_road_body(&c.prepared.game().car)){
            if !self.heavy_roads_ready(){return Ok(());}
        }else if self.menu_candidate.as_ref().is_some_and(|c|c.player.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_bus_body(&c.prepared.game().car)){
            let renderer=&self.gpu.as_ref().context("loaded Bus renderer absent")?.renderer;
            if !self.bus_service.restore_bank().is_some_and(|b|renderer.buses_ready(&b.models)) || !renderer.hatch_active() || !renderer.detailed_avatar_active(){return Ok(());}
        }else if self
            .menu_candidate
            .as_ref()
            .is_some_and(|c| c.controlled_view.id().is_some())
        {
            if !self.four_wheel_resources_ready() {
                return Ok(());
            }
        } else if self.menu_candidate.as_ref().is_some_and(|c|c.source_hatch.is_some()) {
            if !self.gpu.as_ref().is_some_and(|g|g.renderer.source_hatch_ready()&&g.renderer.detailed_avatar_active()){return Ok(());}
        } else if self
            .menu_candidate
            .as_ref()
            .is_some_and(|c| c.player.city_id().is_some())
        {
            let renderer = &self
                .gpu
                .as_ref()
                .context("loaded renderer absent")?
                .renderer;
            let ready = native_cycle_view::Ready::from_renderer(renderer);
            if !(ready.basic()
                && ready.detailed
                && renderer.hatch_active()
                && renderer.detailed_avatar_active())
            {
                return Ok(());
            }
        }
        if self.cycle_consumers_requested() && !self.cycle_resources_ready(){return Ok(());}
        anyhow::ensure!(!self.saves.busy(), "profile writer changed during load");
        if let Some((before,_))=self.menu_candidate.as_ref().and_then(|c|c.startup_random){anyhow::ensure!(self.random.draws()==before,"startup candidate RNG changed before publication");}
        let candidate_seed=self.menu_candidate.as_ref().context("prepared load absent")?.mission_seed;
        let candidate_epoch=self.menu_candidate.as_ref().unwrap().epoch;
        let is_fresh=matches!(self.menu_candidate.as_ref().unwrap().prepared,native_live_new_game_main::Session::FreshHeldStart(_));
        let source_references=if is_fresh{
            match &mut self.menu_candidate.as_mut().unwrap().prepared{native_live_new_game_main::Session::FreshHeldStart(p)=>p.sources.take(),_=>None}
        }else{
            let c=self.menu_candidate.as_mut().unwrap();
            if let Some(stream)=&self.streaming{c.semantic_sources.validate(&stream.navigation.drive,c.ids.as_ref(),&stream.cache)?;}
            c.semantic_sources.take()?
        };
        let prepared_source=source_references.as_ref().map(|s|std::ptr::from_ref(&**s));
        self.stop_missions_for_scene()?;
        self.install_mission_seed_prepared(candidate_seed,u64::from(candidate_epoch),source_references)?;
        let candidate = self.menu_candidate.take().context("prepared load absent")?;
        let MenuCandidate {
            ids,
            buses,
            prepared,
            poses,
            epoch,
            player,
            traffic,
            motion,
            appearance,
            bodies,
            original_transform,
            controlled_view,
            source_hatch,
            car_key,
            cycles,
            startup_contacts,
            startup_random,
            trams,
            shared_bikes,
            ..
        } = *candidate;
        let mut cycles=cycles.or_else(||self.cycle_visuals.take());
        if let Some(view)=&mut cycles{view.reset_scene(self.streaming.as_ref().map(|s|s.navigation.drive.budget()))?;}
        let follow = native_follow::NativeFollow::new(u64::from(epoch))
            .map_err(|e| anyhow::anyhow!("loaded camera: {e:?}"))?;
        let profile_event=match &prepared{
            native_live_new_game_main::Session::Restored(_)=>native_statistics::Event::Loaded,
            native_live_new_game_main::Session::FreshHeldStart(p) if p.intent==native_live_new_game::Intent::New=>native_statistics::Event::New,
            native_live_new_game_main::Session::FreshHeldStart(_)=>native_statistics::Event::Menu,
        };
        let (game,progress,police_heat,radio,held)=match prepared {
            native_live_new_game_main::Session::Restored(p)=>{
                let data=p.data.clone();
                self.saves.install_restored_choice(p.data,car_key,p.constructor_choice)?;
                (p.game,p.progress,p.police_heat,Some((data,p.remembered_station)),None)
            }
            native_live_new_game_main::Session::FreshHeldStart(p)=>{
                anyhow::ensure!(p.completed&&p.stamp.current(self.menu_load_serial,self.scene_epoch),"fresh held auto transaction changed");
                self.saves.clear_source_baseline()?;
                (p.game,p.progress,0.,None,Some((p.target,p.place,p.memory,p.open,p.anyone)))
            }
        };
        let retired_parking=if held.is_some(){
            self.source_crowd.reset_for_fresh();
            self.parking.reset_for_fresh(self.streaming.as_mut())
        }else{None};
        let previous_lamp_point=native_street_lamps::player_point(&self.game);
        let retired = (
            std::mem::replace(&mut self.city_ids,ids),
            std::mem::replace(&mut self.game, game),
            std::mem::replace(&mut self.player_vehicle, player),
            std::mem::replace(&mut self.city_traffic, traffic),
            std::mem::replace(&mut self.city_motion, motion),
            self.city_crowd.take(),
            self.cycle_contacts.take(),
            std::mem::replace(&mut self.cycle_visuals, cycles),
            std::mem::replace(&mut self.shared_bikes,shared_bikes),
            retired_parking,
        );
        // Parking can keep the issuer across loads. Only a genuinely new
        // namespace can recycle an identical slot AND generation.
        if let Some(previous) = &retired.0
            && self.city_ids.as_ref().is_none_or(|ids| !ids.same_namespace(previous))
            && let Some(live) = &mut self.radio {
            live.detach_car_namespace();
        }
        if let Some((crowd,contacts,people))=startup_contacts{self.city_crowd=Some(crowd);self.cycle_contacts=Some(contacts);self.person_contacts=Some(people);}
        if let Some((_,random))=startup_random{self.random=random;}
        // Source load creates a new Bags owner; saves do not persist a carried
        // bag. Clear only after the qualified candidate and writes commit.
        self.carried_bag = Default::default();
        if self.game.driving&&self.game.car.two_wheel().is_some()&&self.player_vehicle.city_id().is_some(){self.carried_bag.carry(self.game.car.courier);}
        self.shared_bikes_budget_attempt=None;
        self.retired_motion = None;
        if let Some(people) = &mut self.people_visuals {
            people.reset();
        }
        self.radio_remembered = radio.and_then(|(data,station)|car_key.zip(station.source_value()).map(|(key,station)|(key,station,data)));
        if let Some(gpu)=&mut self.gpu{if gpu.renderer.simple_people_ready()&&let Some(mvp)=&self.mvp{gpu.renderer.update_simple_people(&mvp.avatar,&[])?;}gpu.renderer.reset_city_car_scene();gpu.renderer.clear_police_cars();gpu.renderer.clear_police_people();gpu.renderer.clear_trams();gpu.renderer.clear_buses();gpu.renderer.clear_heavy_roads();gpu.renderer.clear_ambulances();gpu.renderer.clear_medical_people();gpu.renderer.clear_refuse_people();gpu.renderer.clear_refuse_bins();}
        self.police.reset_scene(police_heat);self.player_air=Default::default();
        self.statistics.collect(&mut self.progress.wallet);
        self.progress = progress;
        self.statistics.observe(&mut self.progress.wallet);
        self.ticket_notice = Default::default();
        self.poses = Some(poses);
        self.photo.reset_on_commit();
        self.photo_drag=None;
        self.tram_service.replace_scene(epoch);
        self.taxi=Default::default();
        self.bus_service.replace_scene(epoch);
        self.bus_service.restored_bus=self.player_vehicle.city_id().filter(|_|sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car));
        if let Some(owner)=buses{self.bus_service.owner=Some(*owner);}
        self.tram_service.publish_candidate(trams);
        self.street.clear();
        self.statistics.did(profile_event);
        // Only a committed replacement has a new tram picture counter. A
        // failed load or a parking handoff must not arm a new startup gate.
        if self.replay_epoch == Some(self.scene_epoch) && epoch != self.scene_epoch
            && let Some(target) = self.options.test_reload_publications
        {
            self.replay_start = None;
            self.replay_epoch = None;
            self.options.test_startup_publications = Some(target);
        }
        self.scene_epoch = epoch;self.car_areas.reset_scene();self.scene_stop.clear();
        self.heavy_roads.replace_scene(epoch);self.medical.replace_scene(epoch);self.refuse.replace_scene(epoch);self.fire.replace_scene_with_prepared_source(epoch,prepared_source);self.service_packets=None;self.traffic_take=Default::default();self.city_continuation=None;self.contact_prefix=None;self.contact_record=None;if let Some(stream)=&mut self.streaming{stream.cancel_city_source();}
        #[cfg(feature="rapier-physics")]
        {self.r2_prefix=None;}
        if let Some(stock)=&mut self.startup_stock{stock.commit();}
        if let Some(ids)=&self.city_ids{self.parking.publish(epoch,ids,self.streaming.as_mut())?;}self.street_lamps.parking_player_epoch(epoch,previous_lamp_point,&self.game)?;
        self.overhead_zoom.rebind_player(epoch,previous_lamp_point,native_street_lamps::player_point(&self.game));
        if held.is_none(){self.source_crowd.publish_support(epoch)?;}
        self.metro_trip.reset_scene(epoch);
        self.lane_assist.reset();self.street_touch.reset_vehicle();self.steer_guide=Default::default();
        if let Some(mvp)=&self.mvp{self.satnav.rebind(&mvp.world.index);if self.ticket_notice.arrival.is_some(){self.ticket_notice=Default::default();}}self.navigation_map.reset();self.navigation_line.reset();self.navigation_line_error=None;self.navigation_indicators.reset();
        self.physics.reset();
        if held.is_some() && let Some(stream)=&mut self.streaming {
            stream.retire_held_prop_owners(u64::from(epoch),&self.physics)?;
        }
        if let Some(stream)=&mut self.streaming{stream.set_source_retirement_ready(true);}
        self.controlled_appearance = appearance;
        self.controlled_view = controlled_view;
        self.source_hatch=source_hatch;
        if let Some(g)=&mut self.gpu{g.renderer.clear_source_hatch();}
        self.foreground_bodies = bodies;
        self.original_hatch_pose = original_transform.map(|t| (epoch, t));
        self.driver_impact=Default::default();self.crash_camera=Default::default();self.crash_scale=1.;
        self.native_follow = follow;
        self.eye_camera = Default::default();
        self.eye_error = None;
        self.camera = None;
        self.follow_error = None;
        self.presentation_error = None;
        self.runtime.spawn_blocking(move || drop(retired));
        if let Some(view) = &mut self.crowd_visuals {
            view.reset();
        }
        self.cycle_error = None;
        self.departures.reset_scene();
        self.stop_bank.reset_scene();
        self.stop_placement.reset_scene();
        self.waiting_view=Default::default();
        self.funicular.reset_scene(epoch);self.ferries.reset_scene(epoch);self.boats.reset_scene(epoch);
        self.stop_waiting.reset_scene(epoch);
        if let Some(metro) = &mut self.metro
            && let Err(error) = metro.reset_scene()
        { self.metro_error = Some(format!("{error:#}")); }
        if let Some(stream) = &mut self.streaming {
            stream.cancel_navigation();
        }
        self.minimap.reset_scene();
        self.minimap_error = None;
        if let Some(contacts) = &mut self.person_contacts {
            contacts.reset();
        }
        self.camera_shake = 0.;
        self.camera_jitter = [0.; 2];
        // Candidate namespace publishes with this Scene epoch; old leases retire together.
        self.city_waiting_graph = false;
        self.traffic_audio = native_traffic_audio::State::new();
        self.contact_audio = native_contact_audio::State::default();
        self.recovery = recovery::Recovery{unhurt:self.recovery.unhurt,..Default::default()};
        self.wrecked = 0;
        self.statistics.baseline([0;3]);
        self.visibility_loss = 0.;
        self.hospital_placing = false;
        self.hospital = Default::default();
        self.hospital_error = None;
        self.audio_events
            .reset(self.scene_epoch, self.sound.as_mut());
        self.horn_gameplay.release();
        self.cancel_haptics();
        self.audio_settings.dismiss();
        self.controls_help.dismiss();
        self.first_person_settings.dismiss();
        self.settings_panel.dismiss();
        self.pause_menu.dismiss();
        {let mut weather=self.weather.borrow_mut();weather.open=false;weather.reset_phase();}
        self.saved_games.dismiss();
        self.pause_menu.report(native_pause_menu::Notice::Loaded);
        self.menu_loading = false;
        self.clear_play_input();
        if let Some(stream) = &mut self.streaming {
            stream.invalidate();
        }
        if let Some((target,place,memory,open,anyone))=held {
            self.startup_stock=None;self.cold_startup=Some(target);
            self.random=self.options.initial_session_random();
            self.start.place.replace_prepared(place);
            self.start.released=false;self.start.pending=None;self.start.reading=None;
            self.start.fresh_credit=Some(memory);
            self.start.character.fresh_launch(self.audio_preferences.character(),anyone);
            anyhow::ensure!(!self.physics.has_scene()&&self.city_traffic.is_none()&&self.city_motion.is_none()&&self.city_crowd.is_none()&&self.player_vehicle.city_id().is_none(),"fresh held scene retained an old actor authority");
            self.open_prepared_start_screen(open);
        }
        self.recreate_audio_context();
        self.sync_audio_state();
        Ok(())
    }
    fn reset_car_presentation(&mut self,previous_lamp_point:[f64;2]) -> Result<()> {
        anyhow::ensure!(self.player_vehicle.current_present()&&!self.police.active(),"no current vehicle is available to reset");
        anyhow::ensure!(
            self.player_vehicle.city_id().is_none(),
            "controlled vehicle must return through its owner"
        );
        let next_epoch = self.scene_epoch.checked_add(1).context("native scene lifetime exhausted")?;
        self.cancel_cycle_take()?;
        match (&mut self.missions, &mut self.mission_progress) {
            (Some(runtime), Some(progress)) => native_mission_host::rebind_after_stop(
                runtime, progress, u64::from(self.scene_epoch), u64::from(next_epoch),
            )?,
            (None, None) => {}
            _ => anyhow::bail!("mission reset owners are incomplete"),
        }
        self.player_air=Default::default();
        self.player_vehicle = Default::default();
        self.controlled_appearance = None;
        self.controlled_view.reset();
        if self.source_hatch.as_ref().is_some_and(|s|self.city_motion.as_ref().is_some_and(|(m,_)|m.vehicle(s.id()).is_some())){self.source_hatch.as_mut().unwrap().rebind_epoch(self.scene_epoch,next_epoch)?;}else{self.source_hatch=None;if let Some(g)=&mut self.gpu{g.renderer.clear_source_hatch();}}
        if let Some(view)=&mut self.cycle_visuals{view.rebase_gameplay_elapsed(self.game.elapsed)?;}
        self.cockpit = None;
        self.cockpit_refusal = None;
        self.foreground_bodies = None;
        self.original_hatch_pose = None;
        if let Some(stream) = &mut self.streaming {
            stream.cancel_navigation();
        }
        self.minimap.reset_scene();
        self.minimap_error = None;
        self.radio_remembered = None;
        self.audio_settings.dismiss();
        self.controls_help.dismiss();
        self.first_person_settings.dismiss();
        self.settings_panel.dismiss();
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("camera reset: {e:?}"))?;
        self.camera = None;
        self.follow_error = None;
        self.tram_service.rebind(next_epoch);
        self.bus_service.rebind(next_epoch);
        self.funicular.epoch=next_epoch;self.ferries.epoch=next_epoch;self.stop_waiting.rebind(next_epoch);
        if let Some(crowd)=&mut self.city_crowd{crowd.rebind_tours()?;}
        self.scene_epoch = next_epoch;self.street_lamps.parking_player_epoch(next_epoch,previous_lamp_point,&self.game)?;
        self.overhead_zoom.rebind_player(next_epoch,previous_lamp_point,native_street_lamps::player_point(&self.game));
        self.heavy_roads.rebind_presentation(next_epoch);self.medical.rebind_presentation(next_epoch)?;self.refuse.rebind_presentation(next_epoch)?;self.fire.rebind_presentation(next_epoch)?;self.city_continuation=None;self.contact_prefix=None;if let Some(stream)=&mut self.streaming{stream.cancel_city_source();}
        #[cfg(feature="rapier-physics")]
        {self.r2_prefix=None;}
        self.metro_trip.rebind(next_epoch);self.police.rebind_presentation(next_epoch);
        self.lane_assist.reset();self.street_touch.reset_vehicle();self.steer_guide=Default::default();
        if let Some(mvp)=&self.mvp{self.satnav.rebind(&mvp.world.index);if self.ticket_notice.arrival.is_some(){self.ticket_notice=Default::default();}}self.navigation_map.reset();self.navigation_line.reset();self.navigation_line_error=None;self.navigation_indicators.reset();
        self.physics.reset();
        if let Some(stream)=&mut self.streaming{stream.set_source_retirement_ready(true);}
        self.audio_events
            .reset(self.scene_epoch, self.sound.as_mut());
        self.horn_gameplay.release();
        self.cancel_haptics();
        if let (Some(poses), Some(mvp)) = (&mut self.poses, &self.mvp) {
            poses.reset_car(
                mvp,
                presentation::HatchInput::from_game(&self.game, self.progress.clock.night()),
            )?;
        }
        Ok(())
    }
    fn audio_gate(&self, running: bool) -> sop_app::sound::Gate {
        sop_app::sound::Gate {
            running,
            on: self.audio_clock.on() && !self.options.mute,
            playing: self.started.is_some()
                && !self.startup_pending()
                && !self.menu_loading
                && self.recovery.pending.is_none()
                && !self.exit_requested,
        }
    }
    fn audio_request(&mut self, request: sop_app::sound::ContextRequest) {
        use sop_app::sound::{ContextRequest, ContextState};
        match request {
            ContextRequest::None => {}
            ContextRequest::Create => {
                if !self.audio_preferences.can_create_context() {
                    return;
                }
                let Some(clips) = &self.audio_pending else {
                    return;
                };
                let initial = self.audio_preferences.initial_mix();
                let result = (|| -> Result<(audio::Sound, Option<audio::LiveRadio>)> {
                    let store = self.audio_preferences.radio_store();
                    match audio::PreparedLiveRadio::new(store) {
                        Ok(mut prepared) => {
                            let (sound, owner) = audio::Sound::open_with_radio(
                                clips.clone(),
                                initial.volumes,
                                initial.anc,
                                initial.effective_on,
                                |construction| {
                                    prepared.attach(construction, store, self.audio_hidden)
                                },
                            )?;
                            let live = prepared.finish(owner)?;
                            Ok((sound, Some(live)))
                        }
                        Err(error) => {
                            self.radio_error = Some(format!("radio unavailable: {error:#}"));
                            Ok((
                                audio::Sound::open_with_mix(
                                    clips.clone(),
                                    initial.volumes,
                                    initial.anc,
                                    initial.effective_on,
                                )?,
                                None,
                            ))
                        }
                    }
                })();
                match result {
                    Ok((mut sound, radio)) => {
                        if let Err(error) = self.audio_preferences.attach(&sound, initial) {
                            self.audio_error =
                                Some(format!("audio preferences attachment: {error:?}"));
                            if let Some(live) = radio {
                                let shutdown = live.retire(sound);
                                self.runtime.spawn_blocking(move || shutdown.run());
                            }
                            return;
                        }
                        sound.begin_epoch(self.audio_events.epoch());
                        let online = sound.output_online();
                        sound.sync_source_state(self.audio_gate(online), self.metro_trip.quiet());
                        let state = if online { ContextState::Running } else { ContextState::NotRunning };
                        self.audio_clock
                            .created(f64::from(audio::CONTEXT_SAMPLE_RATE), state)
                            .expect("actual positive-rate new software context");
                        self.sound = Some(sound);
                        self.radio = radio;
                        self.audio_settings
                            .set_radio_available(self.radio.is_some());
                        if let Some(live) = &self.radio {
                            self.audio_settings.sync_stations(live.station_policy(), None);
                            self.audio_preferences.observe_radio(live);
                            self.radio_error = None;
                        }
                        self.ambience.attach(self.sound.as_mut());
                        self.tram_audio.attach(self.sound.as_mut());
                        self.audio_pending = None;
                        self.audio_error = None;
                    }
                    Err(error) => {
                        self.audio_error = Some(format!("{error:#}"));
                        tracing::warn!(%error,"audio graph unavailable; next start gesture may retry");
                    }
                }
            }
            ContextRequest::Resume | ContextRequest::Suspend => {
                if let Some(sound) = &self.sound {
                    let running = request == ContextRequest::Resume && sound.output_online();
                    // The native software callback clock is applied synchronously;
                    // this does not claim an OS device-interruption notification.
                    sound.sync_source_state(self.audio_gate(running), self.metro_trip.quiet());
                    assert!(self.audio_clock.observe(if running {
                        ContextState::Running
                    } else {
                        ContextState::NotRunning
                    }));
                }
            }
        }
    }
    fn toggle_street_sound(&mut self) {
        let on = !self.audio_clock.on();
        if let Err(error) = self.set_audio_on(on) {
            tracing::warn!(%error,"audio setting rejected");
        } else if on {
            self.audio_gesture();
        }
    }
    fn audio_gesture(&mut self) {
        if self.audio_start_listener {
            let request = self.audio_clock.start();
            self.audio_request(request);
            if self.audio_clock.start_listeners_removable() {
                self.audio_start_listener = false;
            }
        }
    }
    fn retire_audio_context(&mut self) {
        match (self.radio.take(), self.sound.take()) {
            (Some(live), Some(sound)) => {
                let shutdown = live.retire(sound);
                self.runtime.spawn_blocking(move || shutdown.run());
            }
            (None, sound) => drop(sound),
            (Some(_), None) => unreachable!("live radio requires its matching Sound"),
        }
        self.audio_preferences.detach();
        self.audio_settings.set_radio_available(false);
    }
    fn recreate_audio_context(&mut self) {
        let had_context = self.sound.is_some();
        self.retire_audio_context();
        self.audio_clock =
            sop_app::sound::SourceContextClock::new(self.audio_preferences.audio().on);
        self.audio_start_listener = true;
        self.audio_pending = self.audio_source.clone();
        if had_context {
            self.audio_gesture();
        }
    }
    fn radio_command(&mut self, command: audio::RadioCommand) -> Result<()> {
        let Some((live, sound)) = self.radio.as_mut().zip(self.sound.as_mut()) else {
            anyhow::bail!("live radio is unavailable");
        };
        live.apply(command, sound, self.audio_preferences.radio_store())
            .map_err(|e| anyhow::anyhow!("radio command: {e:?}"))?;
        self.audio_preferences.observe_radio(live);
        Ok(())
    }
    fn radio_frame_command(&mut self, command: audio::RadioCommand) {
        if self.radio.is_some()
            && let Err(error) = self.radio_command(command)
        {
            self.radio_error = Some(format!("{error:#}"));
        }
    }
    fn radio_tune(&mut self, previous: bool) -> Result<()> {
        self.radio_command(if previous {
            audio::RadioCommand::Prev
        } else {
            audio::RadioCommand::Next
        })?;
        let station=self.radio.as_ref().and_then(|live|live.status().station);
        self.statistics.did(native_statistics::Event::Radio);
        self.ticket_notice.radio(station,self.pause_menu.status().language);
        Ok(())
    }
    fn finish_audio_preference(
        &mut self,
        receipt: native_audio_preferences::Receipt,
    ) -> Result<()> {
        use sop_app::sound::{ContextRequest, ContextState};
        self.audio_preference_receipt = Some(receipt);
        if receipt.host_sync_required {
            let running = match receipt.context {
                ContextRequest::None => self.audio_clock.running(),
                ContextRequest::Resume => true,
                ContextRequest::Suspend => false,
                ContextRequest::Create => {
                    anyhow::bail!("source toggle cannot invent context creation")
                }
            };
            if let Some(sound) = &self.sound {
                let running = running && sound.output_online();
                // The module has already attempted the ordered master command.
                // Apply actual software-context and producer flags without an
                // extra master/quiet target, including after a reported Full.
                sound.sync_source_state(self.audio_gate(running), self.metro_trip.quiet());
                if receipt.context != ContextRequest::None {
                    anyhow::ensure!(
                        self.audio_clock.observe(if running {
                            ContextState::Running
                        } else {
                            ContextState::NotRunning
                        }),
                        "source audio context absent"
                    );
                }
            }
        }
        if matches!(
            receipt.runtime,
            native_audio_preferences::RuntimeOutcome::Parameter(
                audio::MixSubmit::Full | audio::MixSubmit::Invalid
            )
        ) {
            anyhow::bail!("audio parameter command rejected: {:?}", receipt.runtime);
        }
        if let native_audio_preferences::RuntimeOutcome::RadioRejected(error) = receipt.runtime {
            anyhow::bail!("radio command rejected: {error:?}");
        }
        Ok(())
    }
    fn audio_preference(
        &mut self,
        edit: sop_app::persistence::preferences::PreferenceEdit,
    ) -> Result<()> {
        if let sop_app::persistence::preferences::PreferenceEdit::Radio(on) = edit
            && let Some((live, sound)) = self.radio.as_mut().zip(self.sound.as_mut())
        {
            let receipt = self
                .audio_preferences
                .set_radio(on, live, sound)
                .map_err(|e| anyhow::anyhow!("radio preference: {e:?}"))?;
            return self.finish_audio_preference(receipt);
        }
        let receipt = self
            .audio_preferences
            .apply(edit, &mut self.audio_clock, self.sound.as_ref())
            .map_err(|e| anyhow::anyhow!("audio preference: {e:?}"))?;
        self.finish_audio_preference(receipt)
    }
    fn set_audio_on(&mut self, on: bool) -> Result<()> {
        let receipt = self
            .audio_preferences
            .set_sound(on, &mut self.audio_clock, self.sound.as_ref())
            .map_err(|e| anyhow::anyhow!("audio preference: {e:?}"))?;
        self.finish_audio_preference(receipt)
    }
    fn audio_preferences_status(&self) -> serde_json::Value {
        let p = self.audio_preferences.audio();
        let d = self.audio_preferences.diagnostics();
        serde_json::json!({"on":p.on,"effective_on":self.audio_preferences.effective_on(),"volumes":p.volumes,"anc":p.anc,"radio_on":p.radio_on,"radio_available":self.radio.is_some(),"radio":self.radio.as_ref().map(audio::LiveRadio::status),"radio_error":self.radio_error,
            "radio_station_index":self.radio.as_ref().and_then(|r|r.station_index()),"radio_car_station":self.radio.as_ref().and_then(|r|r.remembered(self.car_key())),
            "attached":self.audio_preferences.attached(),"profile_mode":format!("{:?}",self.audio_preferences.profile_mode()),"open_error":self.audio_preferences.open_error(),
            "read_failures":d.read_failures,"last_read_error":d.last_read_error,"last_write_error":d.last_write_error,
            "last":self.audio_preference_receipt.map(|r|serde_json::json!({"persistence":format!("{:?}",r.persistence),"runtime":format!("{:?}",r.runtime),"context":format!("{:?}",r.context)}))})
    }
    fn settings_action(&mut self, action: AudioSettingsAction) -> Result<()> {
        self.pointer.invalidate();
        anyhow::ensure!(!self.controls_help.is_open(),"controls help is open");
        anyhow::ensure!(!self.weather.borrow().open,"weather selector is open");
        anyhow::ensure!(!self.first_person_settings.is_open(), "camera settings are open");
        anyhow::ensure!(
            !self.transfer.busy() && !self.transfer.is_open(),
            "save transfer is pending"
        );
        use native_audio_settings::{Action, Key, Transition};
        if self.exit_requested || self.startup_pending() || self.menu_loading {
            anyhow::bail!("settings unavailable during scene transition");
        }
        let transition = match action {
            AudioSettingsAction::Toggle => Some(self.audio_settings.toggle(self.game.paused)),
            AudioSettingsAction::Close => self
                .audio_settings
                .close()
                .map(|restore_pause| Transition::Closed { restore_pause }),
            _ => None,
        };
        if let Some(transition) = transition {
            self.pistol.clear();self.keys.clear();
            self.keyboard_keys.clear();
            self.pad.suspend();self.street_touch.cancel();
            self.frame_edges = Default::default();
            self.exit_after_frame=None;
            self.input = Controls::default();
            self.release_look();
            self.photo_drag = None;
            self.mouse_position = None;
            self.horn_input(false);
            self.game.paused = match transition {
                Transition::Opened => true,
                Transition::Closed { restore_pause } => restore_pause,
            };
            self.sync_audio_state();
            return Ok(());
        }
        let key = match action {
            AudioSettingsAction::Up => Key::Up,
            AudioSettingsAction::Down => Key::Down,
            AudioSettingsAction::Left => Key::Left,
            AudioSettingsAction::Right => Key::Right,
            AudioSettingsAction::Activate => Key::Activate,
            AudioSettingsAction::Mute => Key::Mute,
            _ => return Ok(()),
        };
        match self
            .audio_settings
            .input(key, self.audio_preferences.audio())
        {
            Action::Sound(on) => {
                self.set_audio_on(on)?;
                self.statistics.switch("Sound",on);
                if on {
                    self.audio_gesture();
                }
            }
            Action::Edit(edit) => {
                use sop_app::persistence::preferences::PreferenceEdit;
                self.audio_preference(edit)?;
                match edit {
                    PreferenceEdit::Anc(on) => self.statistics.switch("Noise cancelling",on),
                    PreferenceEdit::Radio(on) => self.statistics.switch("Car radio",on),
                    _=>{}
                }
            }
            Action::Stations(change) => {
                if let Some((live, sound)) = self.radio.as_mut().zip(self.sound.as_mut()) {
                    let result = live.edit_stations(change, sound, self.audio_preferences.radio_store());
                    self.audio_settings.sync_stations(live.station_policy(), Some(result));
                    self.radio_error = result.err().map(|error| format!("station preferences: {error:?}"));
                }
            }
            Action::Ignored | Action::Consumed => {}
        }
        Ok(())
    }
    fn first_person_settings_action(&mut self, action: FirstPersonSettingsAction) -> Result<()> {
        self.pointer.invalidate();
        anyhow::ensure!(!self.controls_help.is_open(),"controls help is open");
        anyhow::ensure!(!self.weather.borrow().open,"weather selector is open");
        use native_first_person_settings::{Action, Key, Transition};
        anyhow::ensure!(
            !self.exit_requested && !self.startup_pending() && !self.menu_loading
                && !self.transfer.is_open() && !self.transfer.busy()
                && !self.saved_games.is_open() && !self.audio_settings.is_open(),
            "camera settings unavailable during another operation"
        );
        let transition = match action {
            FirstPersonSettingsAction::Toggle => Some(self.first_person_settings.toggle(self.game.paused)),
            FirstPersonSettingsAction::Close => self.first_person_settings.close()
                .map(|restore_pause| Transition::Closed { restore_pause }),
            _ => None,
        };
        if let Some(transition) = transition {
            if transition == Transition::Opened {
                // "Use device setting" shows the OS state the camera follows.
                self.reduced_motion.refresh(&self.runtime);
            }
            self.clear_play_input();
            self.game.paused = match transition {
                Transition::Opened => true,
                Transition::Closed { restore_pause } => restore_pause,
            };
            self.sync_audio_state();
            return Ok(());
        }
        let key = match action {
            FirstPersonSettingsAction::Up => Key::Up,
            FirstPersonSettingsAction::Down => Key::Down,
            FirstPersonSettingsAction::Left => Key::Left,
            FirstPersonSettingsAction::Right => Key::Right,
            FirstPersonSettingsAction::Activate => Key::Activate,
            _ => return Ok(()),
        };
        if let Action::Edit(edit) = self.first_person_settings.input(key, self.audio_preferences.first_person()) {
            self.first_person_receipt = Some(self.audio_preferences.apply_first_person(edit)
                .map_err(|error| anyhow::anyhow!("camera preferences: {error:?}"))?);
        }
        Ok(())
    }
    fn first_person_status(&self) -> serde_json::Value {
        let prefs = self.audio_preferences.first_person();
        serde_json::json!({"fov":prefs.fov,"sensitivity":prefs.sensitivity,
            "motion":prefs.motion.as_str(),"reduced_motion":self.reduced_motion.value,
            "walking_motion":self.walking_motion(),"eye_motion":self.eye_motion,
            "profile_mode":format!("{:?}",self.audio_preferences.profile_mode()),
            "last":self.first_person_receipt.map(|p|format!("{p:?}")),
            "open":self.first_person_settings.is_open(),
            "selection":self.first_person_settings.selection(),
            "revision":self.first_person_settings.revision()})
    }
    /// Source main.ts: gait sway/rise only when the walking camera allows it.
    fn walking_motion(&self) -> bool {
        self.audio_preferences
            .first_person()
            .motion
            .walking_motion(self.reduced_motion.value == Some(true))
    }
    /// Pause-menu Settings: Back returns to the menu, which keeps the pause.
    fn settings_panel_action(&mut self, action: SettingsAction) -> Result<()> {
        self.pointer.invalidate();
        use sop_app::settings::{Action, Edit, Key};
        anyhow::ensure!(self.settings_panel.is_open() && self.pause_menu.is_open(), "settings are not open");
        anyhow::ensure!(
            !self.controls_help.is_open() && !self.weather.borrow().open
                && !self.first_person_settings.is_open() && !self.audio_settings.is_open()
                && !self.saved_games.is_open() && !self.transfer.is_open(),
            "another panel is open over the settings"
        );
        let key = match action {
            SettingsAction::Digit(digit)=>{anyhow::ensure!(digit<=9&&self.settings_panel.population_entry_active(),"numeric Other field is not focused");let byte=[b'0'+digit];self.settings_panel.population_text(std::str::from_utf8(&byte).unwrap());return Ok(());},
            SettingsAction::Decimal=>{anyhow::ensure!(self.settings_panel.population_entry_active(),"numeric Other field is not focused");self.settings_panel.population_text(".");return Ok(());},
            SettingsAction::Erase=>{anyhow::ensure!(self.settings_panel.population_entry_active(),"numeric Other field is not focused");self.settings_panel.population_backspace();return Ok(());},
            // Graphics page -> Settings; Settings -> the pause menu.
            SettingsAction::Back => {
                if matches!(self.settings_panel.page(),sop_app::settings::Page::Materials|sop_app::settings::Page::Roofs){self.graphics_settings.cancel_ground();}
                if !self.settings_panel.back() {
                    self.graphics_settings.closed();
                }
                return Ok(());
            }
            SettingsAction::Up => Key::Up,
            SettingsAction::Down => Key::Down,
            SettingsAction::Left => Key::Left,
            SettingsAction::Right => Key::Right,
            SettingsAction::Activate => Key::Activate,
        };
        let snapshot = self.settings_snapshot();
        let action = self.settings_panel.input(key, snapshot);
        if let Action::Edit(edit)=action && !self.manual_quality_pending() && !self.auto_quality_pending(){
            self.statistics.edit(edit);
        }
        match action {
            Action::Edit(_) if self.manual_quality_pending()||self.auto_quality_pending()=>{},
            // Settings > Graphics: applied by the post/mirror owners first,
            // written only once accepted (a refusal keeps everything as before).
            Action::Edit(edit @ (Edit::ManualQuality(_) | Edit::Glow(_) | Edit::Ambient(_) | Edit::Reflections(_)|Edit::Water(_)|Edit::Shadows(_)|Edit::CloseRelief(_)|Edit::Above(_)|Edit::StreetDetail(_)|Edit::GroundFine(_)|Edit::StreamingMemory(_)|Edit::StreetModels(_)|Edit::StreetDistance(_)|Edit::Roof(_)|Edit::Canopy(_)|Edit::LightFx(_)|Edit::Filtering(_)|Edit::Sharpness(_)|Edit::Textures(_)|Edit::Samples(_)|Edit::PeopleShadows(_)|Edit::Probe(_)|Edit::Population(_)|Edit::Look(_))) => {
                if let Some(receipt) = self.graphics_edit(edit) {
                    self.settings_receipt = Some(receipt);
                }
            }
            Action::Edit(Edit::View(view)) => {
                let native = view.native_view().context("settings offered an unsupported view")?;
                self.select_player_view(native);
            }
            Action::Edit(Edit::Tunnels(mode))=>{self.settings_receipt=Some(self.audio_preferences.set_tunnel_view(mode));}
            Action::Edit(Edit::Minimap(on)) => {
                self.settings_receipt = Some(self.audio_preferences.set_minimap(on));
            }
            Action::Edit(Edit::Statistics(on))=>{
                if let Some(p)=self.mission_progress.as_mut(){p.take_job_events();}
                if let Some(i)=self.police.inspector.as_mut(){i.activity=[0;2];}
                self.statistics.enable(on);
                self.statistics.baseline([self.wrecked,self.police.arrest.as_ref().map_or(0, |a| a.busted),self.recovery.wasted]);
                self.statistics.observe(&mut self.progress.wallet);
                self.settings_receipt=Some(self.audio_preferences.set_statistics(on));
                self.settings_panel.expose_statistics(on);
            }
            Action::Edit(Edit::TouchDrive(stick))=>{
                self.settings_receipt=Some(self.audio_preferences.set_touch_stick(stick));
                self.settings_panel.expose_touch_drive(stick);
            }
            Action::Edit(Edit::CrashSlowMo(on))=>{
                self.settings_receipt=Some(self.audio_preferences.set_crash_slow_mo(on));
            }
            Action::Edit(Edit::MotionBlur(on)) => {
                // Source setMotionBlur: memory, caught write, then the next
                // driving frame reads it (post owner via apply_motion_blur).
                self.settings_receipt = Some(self.audio_preferences.set_motion_blur(on));
                self.apply_motion_blur();
            }
            Action::OpenFirstPerson => {
                self.first_person_settings_action(FirstPersonSettingsAction::Toggle)?;
            }
            Action::Ignored | Action::Consumed => {}
        }
        Ok(())
    }
    /// Another owner holds the camera (Metro trip, navigation map, flight).
    // Only explicit player choices write playerView. Scripted captures and
    // temporary Photo/ride cameras must leave the startup preference alone.
    fn select_player_view(&mut self, view: View) {
        self.photo_drag = None;
        self.photo.release_link();
        self.native_follow.select_view(&mut self.game, view);
        self.statistics.camera(self.game.view,false);
        self.settings_receipt = Some(self.audio_preferences.set_view(
            sop_app::persistence::preferences::SourceView::from_native(view)));
    }
    fn settings_view_available(&self) -> bool {
        !self.metro_trip.active() && !self.navigation_map.active()
            && !self.player_air.active() && !self.player_air.pending()
    }
    /// Field-level Settings snapshot (also built for the HUD before its GPU borrow).
    fn settings_snapshot(&self) -> sop_app::settings::Snapshot {
        use native_audio_preferences::{Persistence, ProfileMode};
        use sop_app::settings::{Save, Supports};
        let prefs = &self.audio_preferences;
        let atmosphere = self.options.source_atmosphere;
        sop_app::settings::Snapshot {
            view: sop_app::persistence::preferences::SourceView::from_native(self.game.view),
            view_available: self.settings_view_available(),
            // Gated: the stored value is shown unchanged until an owner applies it.
            motion_blur: self.settings_motion_blur.unwrap_or(prefs.motion_blur()),
            minimap: prefs.minimap(),
            tunnel_view:prefs.tunnel_view(),
            crash_slow_mo: prefs.crash_slow_mo(),
            graphics: self.graphics_view(),
            supports: Supports {
                manual_quality:self.manual_quality_available(),automatic_quality:self.auto_quality_selectable(),
                tunnels:self.tunnels_available(),
                crowd_density:self.population_edit_available(sop_app::persistence::graphics::PopulationKind::Crowd),
                traffic_density:self.population_edit_available(sop_app::persistence::graphics::PopulationKind::Traffic),
                roof_quality:self.roof_edit_available(),
                canopy:self.canopy_edit_available(),
                light_fx:self.light_fx_edit_available(),
                filtering:self.filtering_edit_available(),
                sharpness:self.sharpness_edit_available(),
                textures:self.texture_setting_available(),
                antialiasing:self.antialiasing_edit_available(),
                people_shadows:self.people_shadows_edit_available(),
                probe:self.car_probe_edit_available(),
                first_person: true,
                crash_camera: self.options.rapier_r2 && (self.options.trams||self.options.buses||self.options.funiculars||self.options.ferries),
                motion_blur: self.settings_motion_blur.is_some(),
                minimap: true,
                // The post and mirror owners exist on the Source atmosphere profile.
                glow: atmosphere,
                ambient: atmosphere,
                reflections: atmosphere,
                water:atmosphere&&self.gpu.as_ref().is_some_and(|g|g.renderer.mapped_water_ready()),
                shadows:self.shadow_edit_available(),
                materials:self.material_edit_available(),
                street_detail:self.street_detail_available(),
            },
            save: match prefs.profile_mode() {
                ProfileMode::Disabled => Save::SessionOnly,
                ProfileMode::Unavailable => Save::Failed,
                ProfileMode::Ready => match self.settings_receipt {
                    Some(Persistence::Stored) => Save::Stored,
                    Some(Persistence::Failed) => Save::Failed,
                    _ => Save::Automatic,
                },
            },
        }
    }
    fn settings_status(&self) -> serde_json::Value {
        serde_json::json!({"open":self.settings_panel.is_open(),
            "selected":self.settings_panel.selected(),
            "page":self.settings_panel.page(),
            "graphics":self.graphics_status(),
            "view":sop_app::persistence::preferences::SourceView::from_native(self.game.view).as_str(),
            "view_available":self.settings_view_available(),
            "minimap":self.audio_preferences.minimap(),
            "tunnel_view":self.audio_preferences.tunnel_view(),"tunnel_view_ready":self.tunnels_available(),
            "motion_blur_stored":self.audio_preferences.motion_blur(),
            "motion_blur_applied":self.settings_motion_blur,
            "crash_slow_mo":self.audio_preferences.crash_slow_mo(),
            "touch_drive":if self.audio_preferences.touch_stick(){"stick"}else{"pedals"},
            "help_folded":self.audio_preferences.help_folded(),
            "crash_camera":{"moment":self.crash_camera.moment(),"angle":self.crash_camera.angle(),"scale":self.crash_scale},
            "handling":"physical",
            "profile_mode":format!("{:?}",self.audio_preferences.profile_mode()),
            "last":self.settings_receipt.map(|p|format!("{p:?}")),
            "revision":self.settings_panel.revision()})
    }
    fn sync_audio_state(&mut self) {
        let hidden = self.visibility.hidden();
        let mut recovered = false;
        if let Some(sound) = &mut self.sound {
            let was_online = sound.output_online();
            sound.poll_output(&self.runtime, !hidden && !self.exit_requested);
            if was_online && !sound.output_online() {
                assert!(self.audio_clock.observe(sop_app::sound::ContextState::NotRunning));
            }
            recovered = !was_online && sound.output_online();
        }
        if hidden != self.audio_hidden {
            self.audio_hidden = hidden;
            self.audio_request(self.audio_clock.visibility_changed(hidden));
        }
        // Source Photo pauses kit simulation, not Sound. Settings/map retain the old hold.
        let paused = if self.exit_requested {self.game.paused} else {self.photo.original_paused().unwrap_or(self.game.paused)};
        let request = self.audio_clock.sync_game_pause(paused, hidden);
        self.audio_request(request);
        if recovered && !paused && !hidden && !self.audio_clock.running() {
            self.audio_request(self.audio_clock.hold(false, hidden));
        }
        if let Some(sound) = &self.sound {
            sound.update(&self.game, self.input);
            sound.set_state(self.audio_gate(self.audio_clock.running()), self.metro_trip.quiet());
        }
        let streaming = !self.metro_trip.quiet()
            && self.audio_clock.running()
            && self.audio_clock.on()
            && !self.options.mute
            && !self.audio_hidden
            && self
                .audio_preferences
                .audio()
                .volume(sop_app::persistence::preferences::Bus::Radio)
                > 0.;
        self.radio_frame_command(audio::RadioCommand::SetStreaming(streaming));
        // Source Sound.update releases its owner before returning on a held or
        // disabled context. Apply that transition at the same observation as
        // hold/mute, before another settings action can tune a stale owner.
        if !self.audio_clock.running() || !self.audio_clock.on() {
            self.radio_frame_command(audio::RadioCommand::Update {
                want: false,
                owner: None,
            });
        }
        // Browser audioGate() gates haptics with the same page state.
        self.sync_haptics();
    }
    fn source_listener(&self) -> audio::PassingListener {
        let camera = self.camera.filter(|_| !self.photo.active() && !self.metro_trip.active());
        native_player_air_main::listener(&self.player_air, &self.game, camera, self.car_key())
    }
    fn poll_radio_media(&mut self) {
        if let Some((live, sound)) = self.radio.as_mut().zip(self.sound.as_mut()) {
            if let Err(error) = live.poll(sound, self.audio_preferences.radio_store()) {
                self.radio_error = Some(format!("radio media observation: {error:?}"));
            }
            if let Some(name)=live.take_failure_notice(){self.ticket_notice.radio_failed(name,self.pause_menu.status().language);}
            self.audio_preferences.observe_radio(live);
        }
    }
    fn update_audio_frame(&mut self, dt: f64) {
        self.sync_audio_state();
        let Some(dt) = native_audio::frame_dt(
            dt, self.game.paused, self.photo.original_paused(), self.retained_r2_frame(),
        ) else {
            // Device recovery, decoder completion and user mute/hold still
            // run while a tram, collision or city continuation owns a step.
            self.poll_radio_media();
            return;
        };
        let running = self.audio_clock.running() && self.audio_clock.on() && !self.options.mute;
        let aircraft_audio=self.player_air.current().map(|(_,air)|{
            let mvp=self.mvp.as_ref()?;let world=GroundView::new(&mvp.world,self.streaming.as_ref());
            sop_core::helicopter::clearance(&world,air).ok().map(|height|(air.point,((height-5.)/40.).clamp(0.,1.)))
        });
        let aloft=match aircraft_audio{None=>Some(0.),Some(Some((_,aloft)))=>Some(aloft),Some(None)=>None};
        let key = self.car_key();
        let listener = self.source_listener();
        if let Some(aloft)=aloft {self.police_sirens(listener,aloft);}
        self.police_rotors(listener);
        if let (Some(owner),Some(sound),Some(aloft))=(&mut self.tram_service.owner,&mut self.sound,aloft){
            sound.tram_environment(aloft);
            match owner.audio(){Ok(sources)=>{sound.trams(audio::TramFrame{dt,listener:audio::TramListener{x:listener.x,y:listener.y,right:listener.right},sources});},Err(error)=>self.tram_service.error=Some(format!("tram audio owner: {error:#}"))}
        }
        if let Some(aloft)=aloft {self.traffic_audio.update(
            self.city_traffic
                .as_ref()
                .map_or(native_traffic_audio::Sources::Unavailable, |traffic| {
                    native_traffic_audio::Sources::Known(traffic.agents())
                }),
            listener,
            aloft,
            self.sound.as_mut(),
        );
        }
        let revision = self.streaming.as_ref().map(|s| s.navigation.revision());
        self.audio_events
            .material(self.game.driving, dt, revision, || {
                let stream =
                    self.streaming
                        .as_mut()
                        .ok_or(sop_world::sound_surface::Error::Missing(
                            sop_world::sound_surface::Missing::GraphCoverage,
                        ))?;
                stream
                    .navigation
                    .tyre_surface(&stream.coverage, self.game.car.x, self.game.car.y)
            });
        if let Some(sound) = &mut self.sound {
            let mut frame = native_audio::foreground(&self.game, self.input, key, dt);
            frame.surface = self.audio_events.surface();
            frame.wet = Some(self.progress.weather.conditions().wet);
            self.audio_events.foreground = Some(sound.foreground(frame));
        }
        let want = running && !self.metro_trip.active() && self.game.driving && self.game.car.two_wheel().is_none();
        let hatch = self.hatch_key();
        if want && let Some(live) = &mut self.radio {
            live.prepare_car(key, |k| k == hatch || self.city_ids.as_ref().is_some_and(|ids| ids.resolve_live(k).is_some()));
        }
        self.radio_frame_command(audio::RadioCommand::Update {
            want,
            owner: self.game.driving.then_some(audio::RadioCar {
                key,
                remembered: self
                    .radio_remembered
                    .as_ref()
                    .filter(|(owner, _, _)| *owner == key)
                    .map(|(_, station, _)| *station),
            }),
        });
        self.poll_radio_media();
        if self.radio.is_some() {
            let foot = [self.game.walker.x, self.game.walker.y];
            let linger = self.radio.as_ref().and_then(|r| r.lingering()).map(|l| l.key);
            let mut near = false;
            let mut near_linger = false;
            let observed = if let Some(traffic) = &self.city_traffic {
                // Reuse the Source moving/resting hash membership. Resolve its
                // full IDs against CURRENT owners after the completed tail;
                // no car, lease or stale snapshot pose is cloned/retained.
                let current = |key| native_audio::radio_warm::resolve(
                    self.current_near_car(traffic, key),
                    match key {
                        native_traffic::BodyKey::City(id) => Some(id),
                        native_traffic::BodyKey::Foreground => None,
                    },
                    self.parking.live.as_deref().map(|p| p as &dyn native_motion::RestingBodies),
                );
                Some((|| -> std::result::Result<(), sop_core::network::NetworkError> {
                    if native_audio::radio_warm::near_eligible(self.game.driving, self.player_air.active(), self.tram_service.active()) {
                        traffic.frozen_cars_near(foot, 25., &mut |key| {
                            if !near && let Some(car) = current(key)? { near = native_audio::radio_warm::near(car, foot); }
                            Ok(())
                        })?;
                    }
                    if let Some(expected) = linger {
                        // main.ts checks the previous car itself, regardless of spatial hash membership.
                        let body = if expected == hatch {
                            Some(native_traffic::BodyKey::Foreground)
                        } else {
                            self.city_ids.as_ref().and_then(|ids| ids.resolve_live(expected)).map(native_traffic::BodyKey::City)
                        };
                        if let Some(body) = body && let Some(car) = current(body)? {
                            let encoded = match body {
                                native_traffic::BodyKey::Foreground => hatch,
                                native_traffic::BodyKey::City(id) => id.encoded(),
                            };
                            near_linger = native_audio::radio_warm::lingering(expected, encoded, car, foot);
                        }
                    }
                    Ok(())
                })())
            } else if !self.options.traffic {
                // Preserve the single-car MVP's existing actual body query.
                let car = &self.game.car;
                let gap = car.interaction_vehicle().gap(foot);
                near = native_audio::radio_warm::near_eligible(self.game.driving, self.player_air.active(), self.tram_service.active())
                    && (car.x-foot[0]).hypot(car.y-foot[1]) <= 25. && native_audio::radio_warm::near(car, foot);
                near_linger = linger.is_some_and(|owner| owner == key && gap < 30.);
                Some(Ok(()))
            } else {
                // Source construction has not published a car query yet.
                None
            };
            match observed {
                Some(Ok(())) => self.radio_frame_command(audio::RadioCommand::Warm {
                    near, dt, near_linger,
                }),
                Some(Err(error)) => self.radio_error = Some(format!("radio actual Source car query: {error:?}")),
                None => {},
            }
        }
        if self.streaming.is_some() {
            self.audio_events
                .weather(self.progress.weather.conditions(), self.sound.as_mut());
            if self.started.is_some()&&aloft.is_some() {
                self.ambience.update(
                    (&self.game,aircraft_audio.flatten()),
                    &self.progress,
                    self.streaming.as_ref(),
                    self.audio_events.shelter(),
                    self.sound.as_mut(),
                );
            }
        }
    }
    fn place_point(&self) -> [f64; 2] {
        if let Some((_,s)) = self.player_air.current() { s.point }
        else if self.game.driving { [self.game.car.x,self.game.car.y] }
        else { [self.game.walker.x,self.game.walker.y] }
    }
    // Source samples districts after banner expiry and before new satnav
    // notices. A redraw or an unfinished city prefix earns no extra time.
    fn step_district(&mut self, dt: f64) {
        let place_point = self.place_point();
        let underground = matches!(self.metro_trip.phase(),Some(native_metro_trip::Phase::Ride | native_metro_trip::Phase::Arriving));
        self.car_areas.update_title(dt, place_point, self.ticket_notice.message().is_some(), underground,
            || self.streaming.as_ref().and_then(|s| s.country_place(place_point)));
    }
    fn finish_spatial_frame(&mut self, real_dt: f64) -> Result<()> {
        // Source guns.ts runs after the complete simulation loop, including
        // Metro frames with zero street steps. A held credit never gets here.
        if let Some(police)=&mut self.police.owner{
            police.tracers.update(if self.game.paused {0.}else{real_dt})?;
        }
        if self.started.is_some() && self.streaming.is_some() && real_dt > 0.
            && self.ambience.finish_frame(real_dt)? && self.options.player_helicopters
        {
            self.player_air.parking_due = true;
        }
        Ok(())
    }
    fn tick_game(&mut self, dt: f64) -> Result<bool> {
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 && !self.options.scripted {
            self.physics.sample_tree_frame(u64::from(self.scene_epoch), self.launched.elapsed().as_secs_f64())?;
        }
        let completed = if (self.options.trams || self.options.buses || self.options.funiculars || self.options.ferries)
            && !self.photo.active() && !self.metro_trip.active() && !self.navigation_map.active()
        {
            self.tick_tram_frame(dt)?
        } else {
            // main.ts runs no simulate() steps during Metro. Police take,
            // R2 admission and the street solve belong only to surface steps.
            let (done,real_dt) = if self.metro_trip.active() {
                if self.options.rapier_r1 && self.options.scripted {
                    native_physics_main::clock::FixedClock::scripted(dt)?;
                }
                let real_dt = if self.metro_trip.arrival.is_some() || self.game.paused
                    || self.suspended || self.occluded { 0. } else { dt };
                self.input=Default::default();
                self.tick_metro_trip(real_dt)?;
                if !self.game.paused && !self.suspended && !self.occluded {
                    self.step_district(real_dt);
                    self.step_navigation_indicators(real_dt);
                    self.update_satnav(real_dt);
                }
                (true,real_dt)
            } else {
                (self.tick_world_step(dt)?,dt.min(0.05))
            };
            // The transit path already moves the edge into BoardFrame at
            // sampling. Only a completed direct step consumes it here.
            if done { self.input.jump = false; }
            if done && !self.game.paused {
                self.finish_spatial_frame(real_dt)?;
                self.finish_water_frame(real_dt);
            }
            // Includes the clock change made by Metro.update before the
            // Source HUD calls ticketLeft. Held world prefixes do not expire it.
            if done && !self.game.paused && !self.photo.active() && !self.navigation_map.active() {
                self.progress.observe_ticket();
            }
            done
        };
        // Source main.ts clears a late fare only after all simulate calls,
        // including Fires, and the frame's passenger inspection callbacks.
        // A held frame can still change Wanted before its exact continuation.
        if let (Some(i), Some(p)) = (&mut self.police.inspector, &self.police.owner) {
            i.finish_fare_frame(completed, p.wanted.stars());
        }
        if completed && !self.retained_r2_frame() {
            self.finish_frame_input();
            self.street_touch.release_frame();
            if let Some(key)=self.exit_after_frame.take()
                && self.game.driving && !self.game.boarding.active()
                && key==(self.scene_epoch,self.car_key()) && !self.exit_requested && self.exit_after_source.is_none()
                && let Err(error)=self.interact_native() {
                tracing::warn!(%error,"retained cabin exit refused");
            }
        }
        Ok(completed)
    }
    fn tick_world_step(&mut self, dt: f64) -> Result<bool> {
        let _cpu_phase = native_cpu_phase("world_step");
        if self.options.police&&self.options.rapier_r2&&self.police.owner.is_none(){
            #[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_full_source_police_cold_owner"));
            self.physics.discard_wall_debt();return Ok(false);
        }
        if self.city_continuation.is_none()&&self.options.police&&self.options.rapier_r2{
            let nav=&self.streaming.as_ref().context("full Police actual navigation")?.navigation;
            let ready=self.police.metadata.as_ref().map(|m|m.ready(nav)).transpose()?.unwrap_or(false);
            if !ready{
                #[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_full_source_police_metadata"));
                self.physics.discard_wall_debt();return Ok(false);
            }
        }
        if !self.game.paused&&!self.prepare_police_take()?{self.physics.discard_wall_debt();return Ok(false);}
        if self.cycle_take.active()&&!self.prepare_cycle_take()?{self.physics.discard_wall_debt();return Ok(false); }
        if let Some(continuation)=self.city_continuation{
            if self.game.paused{self.physics.discard_wall_debt();return Ok(true);}
            anyhow::ensure!(continuation.epoch==self.scene_epoch&&continuation.dt==dt,"retained city Source fixed credit");
            let scope=self.city_continuation_scope(continuation)?;
            self.update_city_traffic(dt)?;
            if self.city_continuation.is_some(){self.physics.discard_wall_debt();return Ok(false);}
            let complete=self.finish_world_city_tail(dt)?;
            if complete&&let Some(scope)=scope{self.streaming.as_mut().context("actual contact navigation owner absent")?.navigation.release_city(scope)?;self.refuse.navigation_scope=None;self.police.navigation_scope=None;}
            return Ok(complete);
        }
        anyhow::ensure!(self.medical.credit.is_none()&&self.fire.credit.is_none()&&self.refuse.credit.is_none(),"untracked service continuation");
        if self.navigation_map.active(){if self.options.rapier_r1{native_physics_main::clock::FixedClock::scripted(dt)?;}self.physics.discard_wall_debt();self.input=Default::default();return Ok(true);}
        if self.photo.active() {
            if self.options.rapier_r1 {native_physics_main::clock::FixedClock::scripted(dt)?;self.physics.discard_wall_debt();}
            self.photo_weather(dt)?;
            return Ok(true);
        }
        if self.options.rapier_r1 && self.game.paused {
            native_physics_main::clock::FixedClock::scripted(dt)?;
            self.physics.discard_wall_debt();
            return Ok(true); // Consume the ordinary paused command, not simulation debt.
        }
        if let Some(error) = &self.standing_view_error {
            anyhow::bail!("native standing tree view: {error}");
        }
        // Source stock is a real legacy peer. Its actual contact consumers must
        // exist BEFORE the first migrated Scene step, without advancing it.
        if self.options.rapier_r2 && self.city_traffic.as_ref().is_some_and(|t|!t.initialized())
            && self.city_motion.as_ref().is_some_and(|m|m.0.loose().iter().any(|b|b.vehicle().is_source_startup_bike())){
            self.update_city_traffic_initial(dt)?;
        }
        // The medical owner uses the actual initial City pool. Bootstrap only
        // that existing constructor phase before waiting for its resources;
        // no Game/Scene/timer credit is consumed by this readiness boundary.
        if (self.options.ambulances||self.options.fire_brigade) && self.city_traffic.as_ref().is_none_or(|t|!t.initialized()) {
            self.update_city_traffic_initial(dt)?;
        }
        if !self.refuse_ready(){#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_refuse_source_precredit"));self.physics.discard_wall_debt();return Ok(false);}
        if !self.medical_precredit_ready()?{#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_medical_source_precredit"));self.physics.discard_wall_debt();return Ok(false);}
        if !self.prepare_source_retention()?{#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_source_semantic_retention_precredit"));self.physics.discard_wall_debt();return Ok(false);}
        if !self.fire_precredit_ready()?{#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_fire_source_precredit"));self.physics.discard_wall_debt();return Ok(false);}
        // R2 preparation follows the real Source arrest transition below.
        // R1 retains its existing pre-step boundary.
        if !self.police_sight_ready()? {return Ok(false);}
        if !self.options.rapier_r2 && !self.begin_r1_fixed(dt)? {return Ok(false);}
        if let Some(error) = &self.cycle_error {
            anyhow::bail!("native cycle view: {error}");
        }
        if let Some(error) = self.cycle_contacts.as_ref().and_then(|c| c.fault()) {
            return Err(error.into());
        }
        if let Some(error) = self.city_crowd.as_ref().and_then(|c| c.fault()) {
            return Err(error.into());
        }
        if let Some(error) = self.person_contacts.as_ref().and_then(|c| c.fault()) {
            return Err(error.into());
        }
        if let Some(error) = self.city_traffic.as_ref().and_then(|t| t.fault()) {
            return Err(error.into());
        }
        if let Some((motion, bridge)) = &self.city_motion {
            if let Some(error) = motion.fatal() {
                anyhow::bail!("native motion is faulted: {error:?}");
            }
            if let Some(error) = bridge.fault() {
                anyhow::bail!("native motion bridge is faulted: {error:?}");
            }
        }
        if self.traffic_take.cancelling() || self.service_driver().is_some_and(|d|d.service_cancelling())
            || (self.service_driver().is_some() || self.traffic_take.active()) && self.police.scripted()
        {
            self.bus_cancel_entry()?;
            if self.traffic_take.active() || self.service_driver().is_some() { return Ok(false); }
        }
        if self.game.boarding.direct_driver() && self.game.paused { return Ok(false); }
        if !self.prepare_bus_eviction(dt,false)?{return Ok(false);}
        if self.game.boarding.direct_driver() { self.finish_direct_driver()?; self.announce_seat(); }
        let Some(mvp) = self.mvp.clone() else {
            return Ok(false);
        };
        {let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let play_options = self.play_options();
        if self.recovery.pending.is_some()
            || !self.game.step_ready_with_options(&world, dt, play_options)
        {
            return Ok(false);
        }}
        if !self.police_arrest_ready(){return Ok(false);}
        let dt = if self.game.paused{0.}else{dt.min(0.05)};
        #[cfg(feature="rapier-physics")]
        let retained=self.r2_prefix.filter(|p|p.epoch==self.scene_epoch);
        #[cfg(not(feature="rapier-physics"))]
        let retained:Option<()> = None;
        #[cfg(feature="rapier-physics")]
        let ctl=if let Some(prefix)=retained {
            anyhow::ensure!(self.options.rapier_r2&&prefix.dt==dt,"R2 retained fixed prefix mismatch");
            self.step_police_arrest(dt,true)?;
            prefix.controls
        }else{
            let body=self.car_key();
            let input=self.street_touch.road_input(&self.game,body,self.input,dt);
            let input=native_developer::launch_input(&mut self.launch_drive, self.scene_epoch,
                self.player_vehicle.city_id(), self.player_vehicle.phase(), &self.game, input, dt);
            let ctl=self.recovery.before_arrest(&mut self.progress,input,dt);
            self.step_police_arrest(dt,false)?;
            let ctl=self.recovery.after_arrest(&mut self.game,&mut self.progress,&mut self.random,&mvp.world.index,ctl,dt)?;
            // main.ts samples touch.active just before inCar.update. A
            // retained Rapier prefix must not resample it on a page retry.
            self.game.car.set_touch_driver(self.game.driving && self.street_touch.enabled());
            if self.options.rapier_r2 {self.r2_prefix=Some(native_r2_host::Prefix{epoch:self.scene_epoch,dt,controls:ctl,support:None,person_floor:None});}
            ctl
        };
        #[cfg(not(feature="rapier-physics"))]
        let ctl={let _=retained;let body=self.car_key();let input=self.street_touch.road_input(&self.game,body,self.input,dt);let ctl=self.recovery.before_arrest(&mut self.progress,input,dt);self.step_police_arrest(dt,false)?;self.recovery.after_arrest(&mut self.game,&mut self.progress,&mut self.random,&mvp.world.index,ctl,dt)?};
        // A held R2 prefix can span several observer calls. Retain the
        // controls actually chosen after recovery until its tick completes.
        if self.options.test_replay_trace { self.replay_controls = Some(ctl); }
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 {
            if let(Some(police),Some((motion,_)))=(&mut self.police.owner,&mut self.city_motion){native_r2_police::retirements(&mut self.physics,motion,police,u64::from(self.scene_epoch))?;}
            if self.police.arrest.as_ref().is_some_and(|s|s.arrival.is_some()){self.physics.r2_consumer_wait(Some("actual_arrest_arrival"));self.physics.discard_wall_debt();return Ok(false);}
            if !self.begin_r1_fixed(dt)? {
                self.physics.discard_wall_debt();
                return Ok(false);
            }
            if !self.prepare_r2_tick()? {
                // A new swept footprint can be the first consumer of an
                // already cooked resident. Retry only the pre-solve work, on
                // the retained controls and dt, never the Source prefix.
                let restored = match &self.streaming {
                    Some(s) => self.physics.reinstall_missing_support(&s.cache)?,
                    None => false,
                };
                if !restored || !self.begin_r1_fixed(dt)? || !self.prepare_r2_tick()? {
                    self.physics.discard_wall_debt();
                    return Ok(false);
                }
            }
        }
        let world=GroundView::new(&mvp.world,self.streaming.as_ref());
        let play_options=self.play_options();
        #[cfg(feature="rapier-physics")]
        let play_options=if self.options.rapier_r2 && self.player_air.flight_body().is_some() {
            sop_core::play::PlayOptions{external_walker_motion:true,..play_options}
        }else{play_options};
        // A passenger's hidden Walker can travel a full route. Never feed
        // that distance into the first-person gait or the next landing.
        self.audio_events.begin_foot_view(&self.game, self.walking_street_view(), self.police.active());
        let foot_before = [self.game.walker.x, self.game.walker.y];
        if let Some((motion, _)) = &self.city_motion {
            self.player_vehicle
                .prepare_boarding_step(&self.game, motion)
                .map_err(|e| anyhow::anyhow!("cabin step: {e:?}"))?;
        }
        // Source Shift assist filters ordinary input immediately before the SAME mover.
        let was_driving=self.game.driving;
        let upright_driver=(was_driving && self.game.car.two_wheel().is_none()
            && !self.game.car.overturned()).then(||self.car_key());
        let assist_body=self.car_key();
        let stick=ctl;
        let ctl=if let Some(stream)=&self.streaming {
            self.lane_assist.filter_with_satnav(Some((&stream.navigation,&stream.coverage)),&self.game,assist_body,ctl,Some(&self.satnav),self.driving_tune.tune().radius)
        }else{self.lane_assist.filter(None,&self.game,assist_body,ctl)};
        self.steer_guide.hold((self.scene_epoch,assist_body),stick,self.options.guide && was_driving && self.lane_assist.hint().is_none());
        let ctl=if self.game.driving&&sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car)&& (self.player_vehicle.city_id().is_some_and(|id|self.stop_waiting.driven_doors_open(id))||self.game.car.door.is_some_and(|d|d[2]+d[3]>0.02)){Controls{throttle:0.,handbrake:true,..ctl}}else{ctl};
        #[allow(unused_mut,reason="Only the compiled R2 step invokes the occupied driver hook")]
        let mut bus_evicted:Option<anyhow::Result<(sop_core::city_identity::CityActorId,bool)>>=None;
        if self.options.rapier_r2 {
            #[cfg(feature="rapier-physics")]
            if !native_r2_host::tick(&mut self.physics,&mut self.player_vehicle,self.city_motion.as_mut().map(|m|&mut m.0),self.city_traffic.as_mut(),self.police.owner.as_mut(),self.medical.owner.as_deref_mut(),self.fire.owner.as_deref_mut(),&self.r2_ridden_plan,&mut self.game,&world,ctl,dt,play_options,self.r2_input.as_ref().context("R2 admitted actor input absent")?,u64::from(self.scene_epoch), |_|{
                let result=(||{
                    if self.traffic_take.active(){let driver=self.traffic_take.driver().context("actual ordinary eviction owner")?;self.city_crowd.as_mut().context("actual ordinary eviction Crowd")?.publish_ordinary_driver(driver,&world,&mut||self.random.draw()).map_err(anyhow::Error::from)}
                    else{let driver=native_refuse_main::driver(&mut self.bus_service,&mut self.refuse).context("actual Source cab eviction authority")?;self.city_crowd.as_mut().context("actual bus eviction Crowd")?.publish_bus_driver(driver,&world,&mut||self.random.draw()).map_err(anyhow::Error::from)}
                })();
                let shared=result.as_ref().is_ok_and(|p|p.1);bus_evicted=Some(result);shared
            })?{self.physics.discard_wall_debt();return Ok(false);}
            #[cfg(not(feature="rapier-physics"))]
            anyhow::bail!("R2 requires rapier-physics");
        }else{self.game.tick_with_options(&world, ctl, dt, play_options);}
        #[cfg(feature="rapier-physics")]
        if self.options.player_helicopters&&let Some(owner)=self.player_air.owner.as_deref_mut(){
            let stamp=self.physics.r2_contacts_stamp()?;
            owner.commit(self.scene_epoch,stamp.1,|key,snapshot|self.physics.player_air_readback(key,snapshot))?;
            self.physics.finish_player_air_sources();
        }
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 && self.player_air.flight_body().is_some() {
            let stamp=self.physics.r2_contacts_stamp()?;
            let helicopter=self.game.walker.flight.is_some_and(|f|f.helicopter);
            self.player_air.commit_flight(&mut self.game,&self.physics,&world,self.scene_epoch,stamp.1)?;
            if self.game.player_outcomes.splash {self.ticket_notice.splash(helicopter,self.pause_menu.status().language);}
            self.physics.finish_player_air_sources();
        }
        if let Some(result)=bus_evicted{let(id,_)=result?;if self.traffic_take.active(){self.traffic_take.last_driver=Some(id);}else if self.refuse.driver.is_some(){self.refuse.last_driver=Some(id);}else{self.bus_service.last_driver=Some(id);}self.finish_bus_eviction()?;}
        let world=GroundView::new(&mvp.world,self.streaming.as_ref());
        #[cfg(feature="rapier-physics")]
        {self.r2_prefix=None;}
        if self.options.rapier_r1 && !self.options.rapier_r2 {native_physics_host::initialize_driven_original(&self.player_vehicle,&mut self.game,&world)?;}
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 {
            let stamp=self.physics.r2_contacts_stamp()?;
            if let Some(t)=self.city_traffic.as_mut(){t.install_r2_movers(stamp.0,stamp.1,self.r2_ridden_plan.ids()).map_err(|e|anyhow::anyhow!("R2 Traffic readback: {e:?}"))?;}
            if let Some(p)=self.police.owner.as_mut(){p.install_r2_movers(stamp.0,stamp.1,self.physics.r2_police_ids()).map_err(|e|anyhow::anyhow!("R2 Police readback: {e:?}"))?;}
            if let Some(m)=self.medical.owner.as_deref_mut(){let mut ids=[None;sop_core::ambulance::RETAINED_RIGS];let mut len=0;for id in self.physics.r2_ridden_ids(){if m.vehicle(id).is_some(){anyhow::ensure!(len<ids.len(),"actual medical mover full-ID envelope");ids[len]=Some(id);len+=1;}}m.install_r2_movers(stamp.0,stamp.1,ids.into_iter().flatten())?;}
            if let Some(f)=self.fire.owner.as_deref_mut(){let mut ids=[None;sop_core::brigade::RETAINED_ENGINES];let mut len=0;for id in self.physics.r2_ridden_ids(){if f.vehicle(id).is_some(){anyhow::ensure!(len<ids.len(),"actual Fire mover full-ID envelope");ids[len]=Some(id);len+=1;}}f.install_r2_movers(stamp.0,stamp.1,ids.into_iter().flatten())?;}
            native_r2_host::queue_car_contacts(&self.physics,self.city_motion.as_mut().map(|p|&mut p.0))?;
        }
        #[cfg(feature="rapier-physics")]
        if (self.options.rapier_r1 || self.options.rapier_r2) && !self.game.driving
            && !self.game.boarding.active() && !play_options.external_walker_motion
            && self.game.walker.vx.hypot(self.game.walker.vy)>native_physics::foot_bin::CASTOR_KICK
        {
            let listener=native_player_air_main::listener(&self.player_air,&self.game,self.camera,self.car_key());
            let eye=self.camera.map(|c|self.street_lamps.city_view(self.scene_epoch,c,0.).0);
            let mut particles=self.fire.particles.as_deref_mut();
            let events=&mut self.audio_events;
            let mut sound=self.sound.as_mut();
            self.physics.kick_bins(u64::from(self.scene_epoch),&self.game.walker,(self.game.walker_support.height,self.game.walker_support.level.unwrap_or(0)),
                |k|{
                    events.bin_kick(&k,listener,sound.as_deref_mut());
                    if let (Some(p),Some(eye))=(particles.as_deref_mut(),eye){
                        let draw=&mut ||self.random.draw();
                        p.hit(native_fire_particles::Hit::rail(k.point,k.speed),eye,&world,draw);
                        p.spill(k.centre,k.velocity,(k.spill,false,Some(self.game.walker_support.level.unwrap_or(0))),eye,&world,draw);
                    }
                })?;
        }
        #[cfg(feature="rapier-physics")]
        let recoil=if self.options.rapier_r2 {
            let active=!self.game.driving && !self.game.boarding.active() && !play_options.external_walker_motion
                && self.game.walker.down<=0. && self.game.walker.flight.is_none() && self.game.walker.z<0.5;
            let listener=native_player_air_main::listener(&self.player_air,&self.game,self.camera,self.car_key());
            let eye=self.camera.map(|c|self.street_lamps.city_view(self.scene_epoch,c,0.).0);
            let response=self.physics.take_foot_sweep(u64::from(self.scene_epoch),|hit|{
                if active{
                    self.audio_events.foot_sweep(hit,listener,self.sound.as_mut());
                    if let (Some(p),Some(eye))=(self.fire.particles.as_deref_mut(),eye){
                        p.loose_hit(hit,eye,&world,&mut ||self.random.draw());
                    }
                }
            })?;
            active.then_some(response)
        }else{None};
        self.physics.kick_boards(u64::from(self.scene_epoch),&self.game.walker,self.game.walker_support.level.unwrap_or(0),!self.game.driving&&!self.game.boarding.active()&&!play_options.external_walker_motion)?;
        #[cfg(feature="rapier-physics")]
        if let (Some(stream),Some(scene))=(&mut self.streaming,self.physics.police_scene()) {
            stream.benches.read_fixings(u64::from(self.scene_epoch),scene)?;
        }
        #[cfg(feature="rapier-physics")]
        let world=GroundView::new(&mvp.world,self.streaming.as_ref());
        #[cfg(feature="rapier-physics")]
        if let Some(delta)=recoil {native_r2_host::foot_recoil(&mut self.game,&world,foot_before,delta);}
        // Bind genuine notifications to the occupied actor before a fall/exit
        // returns that same body to loose ownership and restores the hatch.
        let impacts = self.game.take_native_impacts();
        if self.game.driving && upright_driver==Some(self.car_key()) && self.game.car.overturned() {
            self.statistics.did(native_statistics::Event::Rolled);
        }
        self.driver_impact.step(self.car_key(), &self.game, dt);
        if self.options.rapier_r2 && self.game.driving && self.game.car.four_wheel().is_some()
            && self.game.car.external_motion.is_some(){
            let outcomes=self.game.car.take_bridge_outcomes().map_err(|e|anyhow::anyhow!("driver landing: {e:?}"))?;
            self.driver_impact.queue_drop(outcomes.dropped);
        }
        // Source: `if (hit > 6) hapticCrash(hit)` for the occupied car's own step.
        if self.game.driving && self.game.last_impact > 6. {
            self.camera_shake = (self.camera_shake + self.game.last_impact * 0.04).min(1.2);
            self.haptics.crash(self.game.last_impact, self.audio_preferences.haptics(), &mut self.pad_device);
        }
        let key = self.car_key();
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 {
            let batch=self.physics.take_r2_prop_impacts(u64::from(self.scene_epoch))?;
            let npcs=self.physics.take_r2_npc_prop_impacts(u64::from(self.scene_epoch))?;
            let eye=self.camera.map(|c|self.street_lamps.city_view(self.scene_epoch,c,0.).0);
            let player=&self.player_vehicle;
            let game=&self.game;
            let impact_actor=|id:Option<sop_core::city_identity::CityActorId>| {
                let body=id.map_or(native_motion::Key::Foreground,native_motion::Key::City);
                if let Some((car,support))=player.body(game,body){
                        let paint=if id.is_some(){player.city_paint()}else{Some(player.original_paint().unwrap_or(&mvp.car_paint))};
                        Some((car,support,paint))
                    }else{
                        id.and_then(|id|self.city_motion.as_ref().and_then(|(motion,_)|motion.vehicle(id))
                            .or_else(||self.city_traffic.as_ref().and_then(|t|t.vehicle(id)))
                            .or_else(||self.police.owner.as_ref().and_then(|p|p.vehicle(id)))
                            .or_else(||self.medical.owner.as_deref().and_then(|m|m.vehicle(id)))
                            .or_else(||self.fire.owner.as_deref().and_then(|f|f.vehicle(id))))
                            .map(|v|(&v.car,&v.support,Some(v.paint())))
                    }
            };
            // Capture the hitter's deck even for quiet detachments. A landing
            // can spill much later, after the hitter leaves or changes decks.
            for hit in batch.records().chain(npcs.events().map(|event| &event.contact)) {
                if hit.rule.detachment() && let Some((_,support,_))=impact_actor(hit.body) {
                    self.physics.note_spill_level(hit.row,support.level.unwrap_or(0));
                }
            }
            let mut effects=|source,point,speed,metal|{
                use native_audio::ImpactSource;
                use sop_core::fire::Key;
                let (Some(particles),Some(eye))=(self.fire.particles.as_deref_mut(),eye) else{return};
                let id=match source {
                    ImpactSource::Occupied=>player.city_id(),
                    ImpactSource::Body(id)=>id,
                    ImpactSource::Prop=>None,
                    ImpactSource::Spill(row,count,bottles)=>{
                        if let Some((point,velocity,level))=self.physics.bin_spill_motion(row){
                            particles.spill(point,velocity,(count,bottles,level),eye,&world,&mut ||self.random.draw());
                        }
                        return;
                    }
                };
                let key=id.map_or(Key::Original,Key::City);
                let actor=if matches!(source,ImpactSource::Prop){None}else{impact_actor(id)};
                let level=actor.and_then(|(_,s,_)|s.level).unwrap_or(0);
                particles.hit(native_fire_particles::Hit{
                    key,car:actor.map(|a|a.0),paint:actor.and_then(|a|a.2),
                    other_velocity:None,point,speed,metal,level,
                },eye,&world,&mut ||self.random.draw());
            };
            self.audio_events.stage_impacts(impacts,key,batch,Some(npcs),native_player_air_main::listener(&self.player_air,&self.game,self.camera,key),self.sound.as_mut(),&mut effects).map_err(anyhow::Error::msg)?;
        }else{
            self.audio_events.crashes(impacts,key,native_player_air_main::listener(&self.player_air,&self.game,self.camera,key),self.sound.as_mut()).map_err(anyhow::Error::msg)?;
        }
        #[cfg(not(feature="rapier-physics"))]
        self.audio_events
            .crashes(
                impacts,
                key,
                native_player_air_main::listener(&self.player_air,&self.game, self.camera, key),
                self.sound.as_mut(),
            )
            .map_err(anyhow::Error::msg)?;
        // The original body still belongs to the parked owner on the final
        // boarding tick. Advance it before a return replaces Game.car with it.
        if self.options.cycles || self.player_vehicle.city_id().is_some() {
            self.player_vehicle
                .advance_parked(&mut self.game, &world, dt)
                .map_err(|e| anyhow::anyhow!("parked hatch movement: {e:?}"))?;
        }
        if let Some((motion, _)) = &mut self.city_motion {
            let before = self.player_vehicle.city_id();
            self.player_vehicle
                .reconcile_boarding(&mut self.game, motion)
                .map_err(|e| anyhow::anyhow!("cabin transition: {e:?}"))?;
            if self.game.driving&&let Some(id)=self.player_vehicle.city_id()&&let Some(registry)=&mut self.parking.live&&registry.linked(id){registry.taken(id)?;}
            if before.is_some() && self.player_vehicle.city_id().is_none() {
                self.controlled_appearance = None;
                self.foreground_bodies = None;
            }
        }
        if !was_driving && self.game.driving {
            self.statistics.seated(&self.game.car);
            self.ticket_notice.seated(self.game.car.four_wheel().and_then(|p|p.variant.as_ref()));
        }
        if let Some(fall) = self.player_vehicle.controller_fall(&self.game) {
            let (motion, _) = self
                .city_motion
                .as_mut()
                .context("fall return owner absent")?;
            let outcome = self
                .player_vehicle
                .quick_exit(
                    &mut self.game,
                    motion,
                    &world,
                    native_player_vehicle::ExitCause::ControllerFall(fall),
                )
                .map_err(|e| anyhow::anyhow!("cycle fall: {e:?}"))?;
            native_shared_bikes_host::left(&mut self.shared_bikes,&mut self.ticket_notice,outcome.vehicle,motion,self.progress.clock.t,self.pause_menu.status().language,&mut self.progress.wallet)?;
            self.statistics.exited(&outcome);
            if outcome.hurt_points > 0. {
                self.hurt_on_foot(outcome.hurt_points)?;
            }
            self.camera_shake = self.camera_shake.max(outcome.shake);
            outcome.after_hurt(&mut self.game);
            self.controlled_appearance = None;
            self.foreground_bodies = None;
        }
        self.hurt_on_foot(self.game.player_outcomes.hurt_points)?;
        let world=GroundView::new(&mvp.world,self.streaming.as_ref());
        let w = &self.game.walker;
        let metres = (w.x - foot_before[0]).hypot(w.y - foot_before[1]);
        if let Some(contact) =
            self.audio_events
                .walk_contact(dt, metres, w.jumping() || w.flight.is_some())
            && self.audio_clock.on() && !self.tram_service.active() && !self.bus_service.active() && !self.taxi.riding() && !(self.funicular.active()||self.ferries.active()||self.boats.active())
        {
            use sop_world::sound_surface::{self, Error, Footing, Missing};
            let base = if w.perch > 0.25 {
                Ok(Footing::Hard)
            } else {
                self.streaming
                    .as_ref()
                    .ok_or(Error::Missing(Missing::Tile))
                    .and_then(|s| {
                        s.foot_surface(
                            w.x,
                            w.y,
                            self.game.walker_support.level.unwrap_or(0),
                            world.ready(w.x, w.y) && self.game.walker_support.height.is_some(),
                        )
                    })
            };
            let mesh_y = self.game.walker_support.view(&world).height(w.x, w.y) + w.visual_offset();
            let weather = self.progress.weather.conditions();
            let footing = base.and_then(|base| {
                sound_surface::contact_footing(
                    base,
                    w.perch,
                    mesh_y,
                    Some((weather.cover, weather.cleared)),
                    if weather.cover>0.48 {self.streaming.as_ref().and_then(|s|s.precipitation_top(w.x,w.y))}else{None},
                )
            });
            self.audio_events
                .footfall(contact, footing, self.sound.as_mut());
        }
        if !self.tram_service.world_step{
        // Same weather tail for ordinary and shared transit credits.
        self.update_weather_conditions(dt,dt)?;
        self.weather.borrow_mut().advance(dt)?;
        // Wallet's real-frame clock stays distinct from the simulation prefix.
        // This host currently admits one unscaled step per frame/explicit step.
        self.progress.wallet.update(dt);
        }
        if self.recovery.state.wasted_t>0.||self.police.active(){self.tram_interrupt();}
        self.police.on_wasted(self.recovery.wasted);
        self.mission_updated=false;self.police.inspector_updated=false;
        self.update_city_traffic(dt)?;
        if self.city_continuation.is_some(){self.physics.discard_wall_debt();return Ok(false);}
        self.finish_world_city_tail(dt)
    }
    fn finish_world_city_tail(&mut self,dt:f64)->Result<bool>{
        let _cpu_phase = native_cpu_phase("city_tail");
        if self.progress.health.dead()&&self.boats.active(){self.boats.reset_scene(self.scene_epoch); }

        if !self.police.inspector_updated&&!self.game.paused{self.inspector_step(dt,false)?;}
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2{native_r2_host::finish_fallback(self)?;}
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2{
            let listener=native_player_air_main::listener(&self.player_air,&self.game,self.camera,self.car_key());
            let eye=self.camera.map(|c|self.street_lamps.city_view(self.scene_epoch,c,0.).0);
            // Profiles without an initialized city prefix still own this step.
            if self.audio_events.loose_pending() {
                let mvp=self.mvp.as_ref().context("R2 loose effects world")?;
                native_r2_host::finish_loose(&mut self.physics,&mut self.audio_events,self.sound.as_mut(),
                    self.fire.particles.as_deref_mut(),listener,eye,
                    &GroundView::new(&mvp.world,self.streaming.as_ref()),&mut ||self.random.draw())?;
            }
        }
        self.finish_r1_after_contacts()?;
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 && self.physics.finish_splash(self.player_vehicle.city_id(),&mut self.game)? {
            self.ticket_notice.bridge_splash(self.pause_menu.status().language);
        }
        let board_listener=native_player_air_main::listener(&self.player_air,&self.game,self.camera,self.car_key());
        #[cfg(feature="rapier-physics")]
        let mut scatter=|point:[f64;3],speed:f64,metal:bool|{
            if let (Some(p),Some(camera),Some(mvp))=(self.fire.particles.as_deref_mut(),self.camera,self.mvp.as_ref()){
                let centre=self.street_lamps.city_view(self.scene_epoch,camera,0.).0;
                let mut hit=native_fire_particles::Hit::rail([point[0],-point[2]],speed);
                hit.metal=metal;
                p.hit(hit,centre,&GroundView::new(&mvp.world,self.streaming.as_ref()),&mut ||self.random.draw());
            }
        };
        let events=&mut self.audio_events;let mut board_sound=self.sound.as_mut();
        self.physics.with_board_knocks(u64::from(self.scene_epoch),|sequence,source,speed,mass,point,_by|{
            events.board_knock(sequence,source,speed,mass,point,board_listener,board_sound.as_deref_mut()).map_err(anyhow::Error::msg)?;
            #[cfg(feature="rapier-physics")]
            scatter(point,speed,false);
            Ok(())
        })?;
        #[cfg(feature="rapier-physics")]
        self.physics.with_lamp_post_knocks(u64::from(self.scene_epoch),|_,hit|{
            // Initial/car Post is already the maximum same-step world notice.
            if hit.kind==native_physics::lamp_posts::Kind::Landing{let lamp=hit.source().context("actual lamp audio descriptor lifetime")?;events.lamp_post_knock(audio::crash::LampKey{epoch:self.scene_epoch,recipe:lamp.key().recipe},hit.speed,hit.point,board_listener,board_sound.as_deref_mut()).map_err(anyhow::Error::msg)?;
                scatter(hit.point,hit.speed,true);
            }Ok(())
        })?;
        #[cfg(feature="rapier-physics")]
        self.physics.with_sign_post_knocks(u64::from(self.scene_epoch),|_,hit|{use native_physics::sign_posts::Kind;match hit.kind{Kind::Detachment|Kind::Landing=>{let post=hit.source().context("actual Source sign audio lifetime")?;anyhow::ensure!(!post.fixed(),"fixed gantry cannot emit sign-fall audio");if post.signal_id().is_some() && hit.kind==Kind::Detachment {return Ok(());} // signals.ts launches silently. The car already owns the Post impact.
            let k=post.key();events.sign_post_knock(audio::crash::SignInput{key:audio::crash::SignKey{epoch:self.scene_epoch,tile:[k.ticket.tile.0,k.ticket.tile.1],mesh:post.mesh(),part:post.part(),digest:k.source},speed:hit.speed*if hit.kind==Kind::Detachment{0.6}else{1.},mass:hit.mass,x:hit.point[0],y:-hit.point[2]},board_listener,board_sound.as_deref_mut()).map_err(anyhow::Error::msg)?;
            scatter(hit.point,hit.speed*if hit.kind==Kind::Detachment{0.6}else{1.},true);
        },Kind::Contact=>{}}Ok(())})?;
        #[cfg(feature="rapier-physics")]
        self.physics.with_wire_pole_knocks(u64::from(self.scene_epoch),|_,hit|{
            // Initial/car contacts already flow through the maximum Post
            // world notice; only this distinct loose landing is submitted here.
            if hit.kind==native_physics::wire_poles::Kind::Landing{let pole=hit.source().context("actual post audio descriptor lifetime")?;let k=pole.key();events.wire_pole_knock(audio::crash::PoleKey{epoch:self.scene_epoch,tile:[k.ticket.tile.0,k.ticket.tile.1],ordinal:k.ordinal,digest:k.source_digest},hit.speed,hit.point,board_listener,board_sound.as_deref_mut()).map_err(anyhow::Error::msg)?;
                scatter(hit.point,hit.speed,true);
            }Ok(())
        })?;
        #[cfg(feature="rapier-physics")]
        self.physics.with_tree_knocks(u64::from(self.scene_epoch),|hit|{
            events.tree_knock(audio::crash::TreeKey{epoch:self.scene_epoch,tile:[hit.ticket.tile.0,hit.ticket.tile.1],ordinal:hit.ordinal,digest:hit.digest},hit.speed,hit.flat,hit.point,board_listener,board_sound.as_deref_mut()).map_err(anyhow::Error::msg)?;
            scatter(hit.point,hit.speed,false);
            Ok(())
        })?;
        #[cfg(feature="rapier-physics")]
        if let Some(stream)=&mut self.streaming {
            let camera=self.camera.context("actual shelter listener camera")?;let random=&mut self.random;
            self.physics.with_shelter_shatters(u64::from(self.scene_epoch),|sequence,hit|{
                let centre=self.street_lamps.city_view(self.scene_epoch,camera,0.).0;
                let body=hit.by.map_or(native_motion::Key::Foreground,native_motion::Key::City);
                let (paint,level)=if let Some((_,support))=self.player_vehicle.body(&self.game,body) {
                    let paint=if hit.by.is_some(){self.player_vehicle.city_paint()}else{
                        self.player_vehicle.original_paint().or_else(||self.mvp.as_ref().map(|m|m.car_paint.as_str()))
                    };
                    (paint,support.level)
                }else if let Some(id)=hit.by{
                    self.city_motion.as_ref().and_then(|(motion,_)|motion.vehicle(id))
                        .or_else(||self.city_traffic.as_ref().and_then(|t|t.vehicle(id)))
                        .or_else(||self.police.owner.as_ref().and_then(|p|p.vehicle(id)))
                        .or_else(||self.medical.owner.as_deref().and_then(|m|m.vehicle(id)))
                        .or_else(||self.fire.owner.as_deref().and_then(|f|f.vehicle(id)))
                        .map_or((None,None),|v|(Some(v.paint()),v.support.level))
                }else{(self.player_vehicle.original_paint(),None)};
                // main.ts tracks the car for onCrash, then emits untracked
                // glass at the same XY. The tip can be in a neighbouring tile.
                let (x,y)=(hit.point[0],-hit.point[2]);
                let surfaces=stream.coverage.at([x,y]).and_then(|id|stream.cache.resident(id))
                    .and_then(|r|r.payload.as_ref()).map_or((hit.ground,hit.ground),|p|{
                        let world=p.world.as_ref();
                        let spill=sop_core::support::guess(world,x,y).1;
                        (level.map_or(spill,|l|sop_core::support::surface(world,x,y,l)),spill)
                    });
                stream.shelter_effects.shatter(self.scene_epoch,sequence,hit,centre,self.fire.particles.as_deref_mut(),paint,surfaces,events,board_listener,board_sound.as_deref_mut(),random)
            })?;
        }
        if !self.game.paused && let Some(stream)=&mut self.streaming {
            let (cache,coverage)=(&stream.cache,&stream.coverage);
            stream.shelter_effects.advance(self.scene_epoch,dt,|x,y|coverage.at([x,y]).filter(|id|cache.playable(*id)).and_then(|id|cache.resident(id)).and_then(|r|r.payload.as_ref()).map_or(f64::NAN,|p|sop_core::support::guess(p.world.as_ref(),x,y).1))?;
        }
        // Optional city graph/bank waits do not stop the source job clock.
        // Existing CPU owners can update an accepted job while new acceptance
        // still requires actual GPU pictures through RenderReady.preflight.
        if !self.mission_updated && self.missions.is_some() && self.mission_progress.is_some()
            && self.city_crowd.is_some() && self.city_traffic.is_some() && self.city_motion.is_some() {
            self.mission_action(native_mission_host::Action::Update(dt))?;
            if let Some(runtime) = &mut self.missions {
                self.ticket_notice.job(runtime.take_banner(), self.pause_menu.status().language);
            }
            self.mission_updated=true;
        }
        // The last real job/Brigade/Fire reference releases its same inert leased
        // Source object here, after the accepted callbacks have dropped their borrows.
        if let Some(sources)=&mut self.fire.sources {
            sources.prune_source_retired(self.fire.fires.as_deref_mut(),|key|native_loose_life::service_references(self.police.owner.as_ref(),self.medical.owner.as_deref(),self.fire.owner.as_deref(),self.refuse.owner.as_deref(),key)||self.missions.as_ref().is_some_and(|m|m.references_source_car(match key{sop_core::fire::Key::Original=>native_motion::Key::Foreground,sop_core::fire::Key::City(id)=>native_motion::Key::City(id)})))?;
        }
        if !self.tram_service.world_step {
            self.step_navigation_indicators(dt);
            self.ticket_notice.advance(dt);
            self.step_district(dt);
            self.update_satnav(dt);
        }
        // A missing city graph/GPU bank may hold that phase, but cannot swallow
        // a real wall impact generated by the controlled actor's own tick.
        if self.player_vehicle.contact_throw_required(&self.game) {
            self.exit_controlled(native_player_vehicle::ExitCause::ContactThrow)?;
        }
        if self.autosave_enabled() && !self.tram_service.world_step {
            self.saves.interval += dt;
        }
        if self.recovery.pending.is_some() {
            self.begin_hospital();
        }
        // The first complete real fixed credit has installed the normal Scene
        // support/query owners. Paused/IO-held/partial tails keep bootstrap pins.
        if dt > 0. && !self.game.paused { self.source_crowd.complete_support(self.scene_epoch); }
        if !self.tram_service.world_step {self.finish_horn_frame(dt)?;}
        // A resumed Population/Police/service tail completes the SAME solved frame; it does
        // not run the next prepare_r2_tick that normally clears consumer waits.
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2&&self.city_continuation.is_none()&&self.contact_prefix.is_none()&&self.r2_prefix.is_none()
            &&let Some(traffic)=&self.city_traffic {
            self.physics.finish_source_tail_wait((u64::from(self.scene_epoch),traffic.step_sequence()))?;
        }
        // A held city tail may resume after Game elapsed already advanced.
        // Observe the solved car once, only after all consumers commit.
        self.notice_crash(dt);
        Ok(true)
    }
    // Resume and presentation authenticate the same retained Source payload.
    // A held owner may have changed Cars after the solve while the published
    // bridge picture still belongs to the preceding complete Traffic tail.
    fn city_continuation_scope(&self,continuation:native_city_continuation::CityContinuation)->Result<Option<(u64,u64)>>{
        let dt=continuation.dt;
        anyhow::ensure!(continuation.epoch==self.scene_epoch,"retained city picture epoch");
        Ok(match continuation.phase{
                native_city_continuation::Phase::DriverImpact=>{
                    let (step,stamp,credit)=self.driver_impact.credit.as_ref().context("missing driver landing credit")?;
                    let motion=&self.city_motion.as_ref().context("driver landing motion")?.0;
                    anyhow::ensure!(*step==dt && self.driver_impact.pending.is_some() && self.game.driving
                        && motion.active_source_frame(credit,self.scene_epoch).ok()==Some(*stamp),
                        "driver landing Source continuation credit");
                    None
                }
                native_city_continuation::Phase::PlayerAir=>{anyhow::ensure!(self.player_air.effects.as_ref().is_some_and(|p|p.epoch==self.scene_epoch&&p.dt==dt),"actual aircraft Source continuation credit");None}
                native_city_continuation::Phase::Police=>{anyhow::ensure!(self.police.owner.as_ref().is_some_and(|p|p.air_credit_matches(self.scene_epoch,dt)),"Police Source continuation fixed credit");self.police.navigation_scope}
                native_city_continuation::Phase::Brigade=>{let prefix=self.fire.credit.context("Fire continuation payload absent")?;anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt,"Fire Source continuation fixed credit");None}
                native_city_continuation::Phase::Cannon=>{let (prefix,_)=self.fire.cannon_credit.context("Cannon Source continuation absent")?;anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt,"Cannon Source fixed credit");None}
                native_city_continuation::Phase::Refuse=>{let prefix=self.refuse.credit.context("Refuse continuation payload absent")?;anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt,"Refuse Source fixed credit");self.refuse.navigation_scope}
                native_city_continuation::Phase::Medical=>{let prefix=self.medical.credit.context("medical continuation payload absent")?;anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt,"medical Source continuation fixed credit");None}
                native_city_continuation::Phase::TramDoors|native_city_continuation::Phase::Tours|native_city_continuation::Phase::Contacts|native_city_continuation::Phase::Fires|native_city_continuation::Phase::Population=>{let prefix=&self.contact_prefix.as_ref().context("actual contact continuation payload absent")?.frame;anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt,"actual contact Source fixed credit");Some(prefix.scope)}
            }.or(self.refuse.navigation_scope).or(self.police.navigation_scope))
    }
    fn light_picture_held(&self)->Result<bool>{
        if self.population_picture_held()?{return Ok(true);}
        let Some(continuation)=self.city_continuation else{return Ok(false);};
        let scope=self.city_continuation_scope(continuation)?;
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2&&let Some(scope)=scope{
            anyhow::ensure!(self.physics.r2_contacts_stamp()?==scope,"held city light picture sole R2 receipt");
        }
        #[cfg(not(feature="rapier-physics"))]
        let _=scope;
        Ok(true)
    }
    /// Population can retire/create genuine owners before its Source life
    /// callback finishes. All published car/light pictures still belong to the
    /// preceding complete tail; never resolve their IDs against that partial
    /// roster. The opaque population and sole-step receipt authenticate this
    /// presentation-only hold, including an already acknowledged R2 step.
    fn population_picture_held(&self) -> Result<bool> {
        if self.scene_stop.picture_held(self.scene_epoch,self.city_ids.as_ref(),self.streaming.as_ref().map(|s|s.index()).or_else(||self.mvp.as_ref().map(|m|&m.world.index)))?{return Ok(true);}
        let Some(credit)=self.city_continuation.filter(|c|c.phase==native_city_continuation::Phase::Population) else{return Ok(false);};
        let prefix=self.contact_prefix.as_ref().context("held population picture prefix absent")?;
        anyhow::ensure!(credit.epoch==self.scene_epoch&&prefix.frame.epoch==credit.epoch&&prefix.frame.dt==credit.dt&&prefix.frame.scope.0==u64::from(credit.epoch)&&prefix.frame.scope.1>0&&prefix.frame.initialized&&prefix.frame.receipt.updated,"held population picture epoch/credit");
        let traffic=self.city_traffic.as_ref().context("held population picture Traffic owner absent")?;
        traffic.check_population_picture(prefix.population.as_ref().context("held population picture token absent")?,credit.dt)?;
        let (motion,_)=self.city_motion.as_ref().context("held population picture Motion owner absent")?;
        anyhow::ensure!(motion.fatal().is_none()&&!motion.frame_pending(),"held population picture unfinished Motion");
        if let Some(frame)=&prefix.source_frame{motion.completed_source_frame(frame,credit.epoch).map_err(|e|anyhow::anyhow!("held population picture Source frame: {e:?}"))?;}
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2{anyhow::ensure!(self.physics.r2_contacts_stamp()?==prefix.frame.scope,"held population picture sole R2 receipt");}
        Ok(true)
    }
    fn update_city_traffic(&mut self, dt: f64) -> Result<()> {self.update_city_traffic_mode(dt,false)}
    fn update_city_traffic_initial(&mut self, dt: f64) -> Result<()> {self.update_city_traffic_mode(dt,true)}
    fn update_city_traffic_mode(&mut self, dt: f64, initial_only: bool) -> Result<()> {
        let startup_pending = self.startup_pending();
        let _cpu_phase = native_cpu_phase("city_traffic");
        let subphase = crate::native_cpu_phase("city_prefix");
        if !initial_only&&dt>0.{self.prepare_signal_queries()?;}
        let player_air_resume=self.city_continuation.is_some_and(|c|matches!(c.phase,native_city_continuation::Phase::DriverImpact | native_city_continuation::Phase::PlayerAir));
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2{self.physics.plan_police_sources(u64::from(self.scene_epoch),self.police.owner.iter().filter(|p|p.full_source()).flat_map(|p|p.birth_regions()))?;}
        if let Some(runtime)=self.missions.as_ref()
            && let Some(bounds)=runtime.car_placement_bounds()? {
            self.physics.prepare_car_placement(u64::from(self.scene_epoch),bounds)?;
        }
        let police_air_resume=self.city_continuation.is_some_and(|c|c.phase==native_city_continuation::Phase::Police);
        let refuse_resume=self.refuse.pending();
        let medical_resume=self.medical.pending();
        let brigade_resume=self.fire.credit.is_some();
        let cannon_resume=self.fire.cannon_credit.is_some();
        let population_resume=self.city_continuation.is_some_and(|c|c.phase==native_city_continuation::Phase::Population);
        let fires_resume=self.city_continuation.is_some_and(|c|c.phase==native_city_continuation::Phase::Fires);
        let fires_in_prefix=self.city_continuation.is_none_or(|c|c.phase.runs_fires());
        let contacts_resume=fires_resume||population_resume||self.city_continuation.is_some_and(|c|c.phase==native_city_continuation::Phase::Contacts);
        let doors_resume=self.city_continuation.is_some_and(|c|c.phase==native_city_continuation::Phase::TramDoors);
        let tours_resume=self.city_continuation.is_some_and(|c|c.phase==native_city_continuation::Phase::Tours);
        let tail_resume=contacts_resume||doors_resume||tours_resume;
        let contact_frame=self.contact_prefix.as_ref().map(|p|p.frame);
        anyhow::ensure!(tail_resume==contact_frame.is_some(),"actual contact prefix ownership");
        let city_resume=player_air_resume||police_air_resume||brigade_resume||medical_resume||refuse_resume||cannon_resume||tail_resume;
        if !initial_only && dt == 0. {
            anyhow::ensure!(
                !city_resume,
                "a held Source prefix retains its original positive step credit"
            );
            return Ok(());
        }
        if initial_only && self.city_traffic.as_ref().is_some_and(|t|t.initialized()){return Ok(());}
        let cycle_consumers = self.cycle_consumers_requested();
        if !(self.options.traffic || cycle_consumers) || self.game.paused {
            return Ok(());
        }
        if !tail_resume{self.ensure_shared_book();}
        if !tail_resume&&let Some(owner)=self.police.owner.as_mut(){owner.retired_logical.retain(|r|match r{native_player_vehicle::Retired::City(c)=>self.shared_bikes.as_ref().is_some_and(|book|book.rental_active(match c.key(){native_motion::Key::City(id)=>id,_=>unreachable!()})),_=>false});}
        let foreground_key = self.car_key();
        let hatch_key = self.hatch_key();
        let listener = native_player_air_main::listener(&self.player_air,&self.game, self.camera, foreground_key);
        let (Some(stream), Some(mvp), Some(camera), Some(window), Some(gpu)) = (
            &self.streaming,
            &self.mvp,
            self.camera,
            &self.window,
            &self.gpu,
        ) else {
            return Ok(());
        };
        if !gpu.renderer.city_cars_ready() {
            return Ok(());
        }
        let camera=contact_frame.map_or(camera,|f|f.camera);
        // Requested traffic never treats an unavailable signal table as all green.
        // Hold before population, RNG, loose motion and controller updates.
        let Some(signals) = self.traffic_signals.source() else {
            return Ok(());
        };
        let mut at=contact_frame.map_or_else(||self.player_air.effects.as_ref().map(|c|c.me).or_else(||self.player_air.current().map(|(_,s)|s.point)).unwrap_or(if self.game.driving{[self.game.car.x,self.game.car.y]}else{[self.game.walker.x,self.game.walker.y]}),|f|f.at);
        // Population does not invent an empty graph while tile receipts arrive.
        stream.coverage.around(at, 330., &mut self.city_nearby)?;
        self.city_waiting_graph = stream.navigation.near(&self.city_nearby).is_err();
        if !tail_resume&&self.city_waiting_graph {
            return Ok(());
        }
        let graph = &stream.navigation.drive;
        if self.city_traffic.is_none() {
            let ids = match &self.city_ids {
                Some(ids) => ids.clone(),
                None => sop_core::city_identity::CityIds::new(graph.budget(), 1024)?,
            };
            self.city_traffic = Some(native_traffic::NativeTraffic::new(
                graph,
                ids.clone(),
                Default::default(),
            )?);
            self.city_ids = Some(ids);
            if self.city_motion.is_none() {
                if self.contact_record.is_none(){self.contact_record=Some(graph.budget().reserve_memory(native_city_continuation::contact_record_bytes())?);}
                self.city_motion = Some((
                    native_motion::NativeMotion::with_storage(Default::default(), native_motion::MotionStorage::cache(&stream.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)
                        .map_err(|e| anyhow::anyhow!("native motion owner: {e:?}"))?,
                    native_motion_bridge::NativeMotionBridge::new(graph.budget())
                        .map_err(|e| anyhow::anyhow!("native motion bridge: {e:?}"))?,
                ));
            }
        }
        let traffic = self.city_traffic.as_mut().expect("city owner prepared");
        if !traffic.signal_status().requested {
            traffic.require_signals();
        }
        if !traffic.signal_status().ready {
            traffic.install_signals(signals.clone(), stream.index())?;
        }
        traffic.set_signal_time(self.progress.clock.t)?;
        let world = GroundView::new(&mvp.world, Some(stream));
        if !city_resume&&(self.options.crowd || cycle_consumers) && gpu.renderer.city_avatars_ready() {
            if self.city_crowd.is_none() {
                let ids = self
                    .city_ids
                    .as_ref()
                    .context("shared city IDs absent")?
                    .clone();
                self.city_crowd = Some(if cycle_consumers || self.people_visuals.is_some() {
                    native_crowd::NativeCrowd::new_with_capacity(
                        &stream.navigation.walk,
                        ids,
                        usize::from(self.options.crowd),
                        native_crowd::local_capacity(self.options.trams,self.options.fire_brigade||self.options.player_helicopters),
                    )?
                } else {
                    native_crowd::NativeCrowd::new(&stream.navigation.walk, ids, 1)?
                });
                if cycle_consumers {
                    self.cycle_contacts = Some(
                        native_motion_bridge::cycles::NativeCycleContacts::new(graph.budget())?,
                    );
                }
                if self.person_contacts.is_none() {
                    self.person_contacts = Some(native_person_contacts::NativePersonContacts::new(
                        Default::default(),
                    )?);
                }
            }
            let crowd = self.city_crowd.as_mut().expect("civilian owner prepared");
            crowd.sync_graph(&stream.navigation.walk, stream.navigation.revision())?;
            let season = sop_core::season::Season::at(self.progress.season_day)
                .context("civilian season invalid")?;
            crowd.prepare_first(
                &stream.navigation.walk,
                &world,
                at,
                sop_core::crowd::Wardrobe {
                    cold: season.cold,
                    warm: season.shares()[1],
                },
                &mut || self.random.draw(),
            )?;
            let view = self
                .crowd_visuals
                .as_ref()
                .context("civilian CPU input absent")?;
            let extra=gpu.renderer.simple_people_ready()&&gpu.renderer.simple_people_owns(&mvp.avatar);
            crowd.admit(&world, &mut |p| view.ready_person(p)||extra&&(
                self.cycle_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look))
                ||self.people_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look))))?;
        }
        let traffic = self.city_traffic.as_mut().expect("city owner prepared");
        if let Some(error) = traffic.fault() {
            return Err(error.into());
        }
        let size = window.inner_size();
        // Source offscreen() is a camera-centred radius, not frustum visibility.
        // Freeze both map centre and reach through contact and population holds.
        let aspect = f64::from(size.width.max(1)) / f64::from(size.height.max(1));
        let (centre,radius)=if let Some(f)=contact_frame{(f.centre,f.radius)}else{
            self.street_lamps.city_view(self.scene_epoch,camera,self.overhead_zoom.offscreen_radius(camera.fov,aspect)?)
        };
        let mut offscreen = |x: f64, y: f64| (x-centre[0]).hypot(y-centre[1]) > radius;
        let initial_edges = (!traffic.initialized())
            .then(|| {
                stream
                    .navigation
                    .traffic_edges(&stream.coverage, at, &mut self.city_nearby)
            })
            .transpose()?;
        let courier_mode = native_mission_carry::mode(&self.game);
        let mut carry_ready = native_mission_carry::Ready::from_owners(
            Some(&gpu.renderer), self.cycle_contacts.as_ref(),
            (self.options.cycles || self.options.stream && !self.options.foundation) || self.options.traffic && self.near_traffic_source.is_some(),
        );
        let pistol_blocked=self.pistol.armed&&(self.police.active()||self.recovery.state.wasted_t>0.||self.recovery.state.frozen>0.
            ||self.player_air.active()||self.tram_service.active()||self.boats.active()||self.funicular.active()
            ||self.ferries.active()||self.taxi.riding()||self.bus_service.active()||self.metro_trip.active());
        let mut base_bodies = self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context());
        let mut random = || self.random.draw();
        let mut body_ready = |class| {
            mvp.traffic_bodies
                .as_ref()
                .is_some_and(|b| b.get(class).is_some())
        };
        let (motion, bridge) = self
            .city_motion
            .as_mut()
            .context("city motion owner absent")?;
        if !city_resume&&let Some(bus)=&mut self.bus_service.owner{
            bus.follow_clock(traffic, self.progress.clock.t)?;
            bus.prepare_navigation(traffic,&stream.navigation,&stream.coverage,dt)?;
            if bus.pending_origin().is_some_and(|o|o!=native_buses::Origin::Refill){bus.publish_pending(traffic,&stream.navigation,&stream.coverage,&world,&gpu.renderer,&mut random)?;}
            if traffic.initialized()&&bus.initial_left>0&&bus.can_select(&gpu.renderer){let edges=stream.navigation.traffic_edges(&stream.coverage,at,&mut sop_world::streaming::NearbyTiles::new(128)?)?;let mut avoid=|x,y|sop_core::buses::life_spot(&world,at,[x,y],25.);if !bus.select_random(traffic.core_traffic(),graph,&edges,&mut random,&world,&mut avoid,native_buses::Origin::Initial)?{bus.initial_left-=1;}}
        }
        if !tail_resume{
        traffic.taxi_passenger=self.taxi.riding();
        traffic.set_bus_passenger(self.bus_service.owner.as_ref().map(|o|&o.ride))?;
        if let Some(trams)=&mut self.tram_service.owner{trams.freeze_bodies(at,430.)?;traffic.set_trams(trams.obstacles(),&trams.ride)?;}
        if self.options.funiculars{traffic.set_funicular(self.funicular.contact_frame(),self.funicular.active()||self.ferries.active()||self.boats.active(),at,stream.navigation.drive.budget())?;}
        }
        let initialized=contact_frame.map_or_else(||traffic.initialized(),|f|f.initialized);
        let season = sop_core::season::Season::at(self.progress.season_day)
            .context("cycle season invalid")?;
        let wardrobe = sop_core::crowd::Wardrobe {
            cold: season.cold,
            warm: season.shares()[1],
        };
        let cycle_ready = cycle_consumers
            && self.cycle_visuals.is_some()
            && native_cycle_view::Ready::from_renderer(&gpu.renderer).basic();
        let admission = native_traffic::VehicleAdmission {
            wardrobe,
            spare_ejections: self.city_crowd.as_mut().map_or(0, |c| c.shared_rider_admission(self.options.stop_waiting,self.options.buses,traffic.mounted_riders()+motion.mounted_riders())),
        };
        let heavy_ready = self.options.rapier_r2 && self.heavy_roads.ready(&gpu.renderer, &stream.cache);
        let mut vehicle_ready = |need| native_crowd_main::vehicle_ready(mvp, cycle_ready, heavy_ready, need);
        if !city_resume&&let Some(crowd) = &mut self.city_crowd {
            crowd.prepare_frame(&world)?;
        }
        if !city_resume&&initialized {motion.advance_loose_guarded(&world,dt,base_bodies.game().paused).map_err(|e|anyhow::anyhow!("native loose movement: {e:?}"))?;}
        drop(subphase);
        let subphase = crate::native_cpu_phase("city_air");
        let mut source_frame = if (self.options.fire_brigade||self.options.player_helicopters) && !tail_resume && initialized && dt > 0. {
            Some(motion.retain_source_frame(self.scene_epoch)
                .map_err(|e| anyhow::anyhow!("actual late Source frame credit: {e:?}"))?)
        } else {
            None
        };
        // Road impacts precede aircraft explosions. Reuse the same live
        // recovery owners and support preflight for a fatal seat return.
        if (!city_resume||player_air_resume)&&initialized&&(self.options.player_helicopters||
            (self.options.fire_brigade && self.driver_impact.pending.is_some())) {
            use native_player_air_main::events::{Frame,HealthStage,HealthResult};
            use sop_app::recovery::{Action,Capabilities,Context,HelicopterTransfer};
            use sop_core::network::NetworkError;
            let stamp=motion.source_frame_stamp().context("aircraft actual positive Source effect frame")?;
            #[cfg(feature="rapier-physics")] let air_receipt=self.physics.r2_contacts_stamp()?;
            #[cfg(not(feature="rapier-physics"))] let air_receipt=(0,0);
            let mut refuse_people=self.refuse.owner.as_deref_mut().map(|owner|native_refuse::People{owner,world:&world});
            let mut hosted=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?.with_fire(self.fire.owner.as_deref_mut())?.with_refuse(refuse_people.as_mut().map(|p|p as &mut dyn native_person_contacts::ExternalPeople))?;
            let (Some(sources),Some(fires),Some(particles))=(&mut self.fire.sources,&mut self.fire.fires,&mut self.fire.particles)else{anyhow::bail!("aircraft genuine shared effect owners absent");};
            sources.ensure_live_room(traffic.police_ids())?;fires.prepare_source_union(traffic.police_ids())?;
            let controlled=hosted.controlled_key();let player=hosted.game().driving;
            sources.collect_with_parked(self.scene_epoch,stamp,native_fire_sources::Phase::PlayerAir,&hosted,traffic,motion,|key| key == controlled && player || hosted.service_driven(key),|key|self.missions.as_ref().is_some_and(|m|m.owns_fetch_car(key)),self.parking.live.as_deref())?;
            let environment=native_fire_main::Environment{world:&world,stream,renderer:Some(&gpu.renderer),assets:self.fire.assets.as_deref(),centre,radius,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,waits:&self.fire.waits,population:1024};
            let police_environment=native_police_main::Environment{world:&world,stream,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,centre,radius,nearby:self.police.nearby.as_ref(),tracks:self.police.tracks.as_ref()};
            let mut landing=None;let mut permit=None;
            let mut damage=|stage:HealthStage,host:&mut native_police::Bodies<'_,native_player_vehicle::Bodies<'_>>,traffic:&mut native_traffic::NativeTraffic,motion:&mut native_motion::NativeMotion,air:Option<(sop_core::helicopter::Key,sop_core::helicopter::Snapshot)>,points:f64,random:&mut dyn FnMut()->f64,effect_sources:&mut native_fire_sources::Sources,effect_fires:&mut native_fires::State,mut parked:Option<&mut native_parking_registry::Registry>| -> Result<HealthResult,NetworkError> {
                let fatal=self.recovery.fatal_hit(&self.progress.health,points);
                let run=self.police.inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide);
                let transfer=air.map(|(_,a)|{let surface=sop_core::helicopter::surface(&world,a.point,a.z).map_err(|_|NetworkError::Invalid("aircraft recovery chosen support"))?;Ok::<_,NetworkError>(HelicopterTransfer{east:a.point[0],north:a.point[1],level:Some(surface.level),height:a.z})}).transpose()?;
                if matches!(stage,HealthStage::Prepare){
                    if fatal{
                        if host.game().driving&&let Some(point)=native_player_vehicle::exit_readiness(host.game(),&world).map_err(|_|NetworkError::Invalid("aircraft fatal real car exit"))?{self.fire.waits.borrow_mut().target=Some(point);return Ok(HealthResult::Hold);}
                        match self.bus_service.recovery_landing(traffic,motion,&world,run).map_err(|_|NetworkError::Invalid("aircraft fatal bus support"))?{
                            native_bus_main::RecoveryLanding::Inactive=>{},native_bus_main::RecoveryLanding::Preparing(point)=>{self.fire.waits.borrow_mut().target=Some(point);return Ok(HealthResult::Hold);},native_bus_main::RecoveryLanding::Ready(prepared)=>{if run&&let Some(point)=police_environment.callback_scope(prepared.point(),prepared.point())?{self.fire.waits.borrow_mut().target=Some(point);return Ok(HealthResult::Hold);}landing=Some(prepared);}
                        }
                    }
                    return Ok(HealthResult::Ready{clear_air:false});
                }
                if fatal&&let native_motion::Key::City(id)=host.controlled_key(){permit=Some(native_player_vehicle::ScriptReturn::new(bridge.pre_snapshot_return(motion,u64::from(self.scene_epoch),stamp,id).map_err(|_|NetworkError::Invalid("aircraft actual pre-snapshot car return"))?,u64::from(self.scene_epoch),stamp));}
                let context=Context{mission:self.missions.is_some(),funicular:self.funicular.active(),ferry:self.ferries.active(),bus:self.bus_service.active(),boat:self.boats.active(),helicopter:transfer,car:host.game().driving,inspector:self.police.inspector.is_some(),police:host.police.is_some(),arrest:false};
                let caps=Capabilities{mission:true,funicular:true,ferry:true,bus:true,boat:true,helicopter:true,car_exit:true,inspector:true,police:true,arrest:false};let mut clear_air=false;
                self.recovery.hurt_live(&mut self.progress.health,points,context,caps,random,&mut|action,_,random|{
                    match action{
                        Action::MissionWasted{active:true}=>{
                            let(Some(runtime),Some(projection),Some(places),Some(crowd),Some(figures))=(&mut self.missions,&mut self.mission_progress,&self.mission_places,&mut self.city_crowd,self.people_visuals.as_ref().map(|p|&p.assets.figures).or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures)))else{return Err(NetworkError::Invalid("aircraft live mission dependency"));};
                            let mission_physics=std::cell::RefCell::new(&mut self.physics);
                            let job_offscreen=|p:[f64;2]|offscreen(p[0],p[1]);
                            let retired_cars=&[];
                            let mut fire_jobs=Some(native_fire_jobs::Jobs{epoch:u64::from(self.scene_epoch),fires:effect_fires,sources:effect_sources,physics:&mission_physics,offscreen:&job_offscreen});
                            native_mission_host::run_with_work(native_mission_host::Action::Interrupted(true),runtime,projection,native_mission_host::Frame{retired_parked:None,parked:parked.as_deref_mut(),retired:retired_cars,tram:None,fire:fire_jobs.as_mut().map(|j|j as &mut dyn native_mission_fire::FireJobs),placement:None,epoch:u64::from(self.scene_epoch),ground:&world,graph:&stream.navigation.walk,crowd,bodies:host,traffic,motion,model:&mvp.avatar,figures,renderer:Some(&gpu.renderer),places,wardrobe,random,busy:false,handoff_blocked:false,allowed:true},&mut self.progress.wallet,native_mission_host::CourierResources{carried:&mut self.carried_bag,ready:&mut carry_ready,mode:courier_mode},native_mission_host::TourResources{sights:self.mission_sights.as_ref(),navigation:native_mission_host::FootNavigation{navigation:&stream.navigation,coverage:&stream.coverage}}).map_err(|_|NetworkError::Invalid("aircraft actual mission wasted"))?;
                        }
                        Action::MissionWasted{active:false}=>{},Action::LeaveFunicular=>{self.funicular.owner.leave();self.funicular.permit=None;},Action::LeaveFerry=>{self.ferries.owner.as_mut().ok_or(NetworkError::Invalid("aircraft ferry owner"))?.leave();self.ferries.permit=None;self.ferries.standing=None;},Action::LeavePid=>{if context.funicular{self.funicular.pid.leave();}
                        if context.ferry{self.ferries.pid.leave();}},
                        Action::LeaveBus=>{self.bus_service.publish_recovery_landing(landing.take().ok_or(NetworkError::Invalid("aircraft actual bus exit token"))?,traffic,host.game_mut(),&world).map_err(|_|NetworkError::Invalid("aircraft bus exit"))?;if run&&let(Some(inspector),Some(police),Some(crowd),Some(figures))=(self.police.inspector.as_mut(),host.police.as_deref_mut(),self.city_crowd.as_ref(),self.people_visuals.as_ref().map(|p|&p.assets.figures).or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures))){inspector.update_with_context(u64::from(self.scene_epoch),0.,&*host.base,police,traffic,crowd,&stream.navigation,&stream.coverage,&police_environment,self.visibility_loss,wardrobe,&mvp.avatar,figures,random,&mut self.progress.wallet,false,native_police::inspector::PlayerContext{riding:false,suppress_foot:false,in_vehicle:false,air:None},true)?;}
                        if let Some(inspector)=self.police.inspector.as_mut(){inspector.cancel_trip();}self.native_follow.reset().map_err(|_|NetworkError::Invalid("aircraft bus camera reset"))?;self.eye_camera=Default::default();},
                        Action::ClearBoat{active}=>{if active{self.boats.owner.as_mut().ok_or(NetworkError::Invalid("aircraft boat owner"))?.leave();}},
                        Action::HelicopterToWalker(t)=>{let game=host.game_mut();[game.walker.x,game.walker.y]=[t.east,t.north];game.walker.end_flight();game.walker.z=0.;game.walker.perch=0.;game.walker_support.place(&world,t.east,t.north,t.level.unwrap_or(0));game.walker_support.height=Some(t.height);},Action::ClearHelicopter=>clear_air=true,Action::SyncWalker=>{},
                        Action::ExitCar=>{host.base.arrest_cancel(motion,permit.as_mut()).map_err(|_|NetworkError::Invalid("aircraft real boarding cancel"))?;if host.game().driving{let receipt=host.base.arrest_leave(motion,&world,None,permit.as_mut()).map_err(|_|NetworkError::Invalid("aircraft actual car exit"))?;if let native_motion::Key::City(id)=receipt.key{native_shared_bikes_host::left(&mut self.shared_bikes,&mut self.ticket_notice,id,motion,self.progress.clock.t,self.pause_menu.status().language,&mut self.progress.wallet).map_err(|_|NetworkError::Invalid("aircraft rental return"))?;}
                        if let Some(outcome)=receipt.outcome{outcome.after_hurt(host.game_mut());}}},
                        Action::ShowWalker=>{},Action::ShowWastedBanner=>self.ticket_notice.wasted(self.pause_menu.status().language),Action::Knock{east,north}=>host.game_mut().walker.knock(east,north),Action::Down(t)=>host.game_mut().walker.down=t,Action::ResetInspector{active}=>{if active{self.police.inspector.as_mut().ok_or(NetworkError::Invalid("aircraft inspector owner"))?.wasted();}},Action::ClearInspectorOwed=>{if let Some(i)=self.police.inspector.as_mut(){i.core.owed=0.;}},Action::PoliceForgive{live}=>{if live{host.police.as_deref_mut().ok_or(NetworkError::Invalid("aircraft Police owner"))?.forgive()?;}},_=>return Err(NetworkError::Invalid("aircraft unqualified recovery activity")),
                    }Ok(())
                })?;
                Ok(HealthResult::Ready{clear_air})
            };
            while let Some(points)=self.driver_impact.pending {
                if matches!(damage(HealthStage::Prepare,&mut hosted,traffic,motion,None,points,&mut random,sources,fires,self.parking.live.as_deref_mut())
                    .map_err(|e|anyhow::anyhow!("driver landing support: {e:?}"))?,HealthResult::Hold) {
                    self.driver_impact.credit=Some((dt,stamp,source_frame.take().context("driver landing frame")?));
                    self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::DriverImpact});
                    #[cfg(feature="rapier-physics")]
                    self.physics.r2_consumer_wait(Some("driver_landing_exit_support"));
                    return Ok(());
                }
                damage(HealthStage::Apply,&mut hosted,traffic,motion,None,points,&mut random,sources,fires,self.parking.live.as_deref_mut())
                    .map_err(|e|anyhow::anyhow!("driver landing recovery: {e:?}"))?;
                self.driver_impact.applied();
                self.driver_impact.credit=None;
            }
            let complete=!self.options.player_helicopters||native_player_air_main::events::update(Frame{state:&mut self.player_air,host:&mut hosted,traffic,motion,parked:self.parking.live.as_deref_mut(),sources,fires,particles,world:&world,environment:&environment,epoch:self.scene_epoch,stamp,dt,me:at,receipt:air_receipt,sound:self.sound.as_mut(),ear:listener.right,shake:&mut self.camera_shake,haptics:Some(native_gamepad::BlastSink::new(&mut self.haptics,&mut self.pad_device,self.audio_preferences.haptics()))},&mut random,damage)?;
            if !complete{self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::PlayerAir});#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_player_air_source_effect_support"));return Ok(());}
            if player_air_resume{self.city_continuation=None;}
            base_bodies.set_player_air(self.player_air.player_context());
            at=self.player_air.current().map(|(_,a)|a.point).unwrap_or_else(||{let game=base_bodies.game();if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]}});
        }
        drop(subphase);
        let subphase = crate::native_cpu_phase("city_police");
        if (!city_resume||police_air_resume||player_air_resume)&&initialized && self.options.police
            && let (Some(police),Some(arrest),Some(nearby),Some(crowd))=(&mut self.police.owner,&mut self.police.arrest,&self.police.nearby,&mut self.city_crowd){
                let stamp=motion.source_frame_stamp().context("actual police pre-snapshot stamp")?;
                let phase=*self.police.phase_view.get_or_insert(native_police_main::PhaseView{epoch:self.scene_epoch,dt,source:stamp,centre,radius,clock:self.progress.clock.t,dim:self.visibility_loss,guns:self.audio_preferences.difficulty(),conditions:sop_core::vehicle::RoadConditions{wet:self.progress.weather.conditions().wet,snow:self.progress.weather.conditions().cover,street_snow:1.-self.progress.weather.conditions().cleared,driven:false}});
                anyhow::ensure!(phase.epoch==self.scene_epoch&&phase.dt==dt&&phase.source==stamp,"Police retained actual Source view/clock scope");
                let policy_physics=std::cell::RefCell::new(&mut self.physics);
                #[cfg(feature="rapier-physics")]
                let policy_ids=traffic.police_ids().clone();
                let environment=native_police_main::FullEnvironment{base:native_police_main::Environment{world:&world,stream,signals:self.signal_head_placement.as_ref(),clock:phase.clock,centre:phase.centre,radius:phase.radius,nearby:Some(nearby),tracks:self.police.tracks.as_ref()},#[cfg(feature="rapier-physics")]physics:&policy_physics,#[cfg(feature="rapier-physics")]ids:&policy_ids,#[cfg(feature="rapier-physics")]scope:(self.scene_epoch,stamp),lifetime:std::marker::PhantomData};
                let target = if let Some(target) = police.air_frame_target() {
                    // A suspended police phase owns the original observation.
                    target
                } else if let Some(target) = self.player_air.target(&world)? {
                    sop_core::police::Target { armed: self.pistol.armed, ..target }
                } else {
                    sop_core::police::Target{armed:self.pistol.armed,..native_police_main::target(&base_bodies, &world, self.tram_service.active(),
                        self.bus_service.active(), self.taxi.riding())?}
                };
                let mounted=traffic.mounted_riders().checked_add(motion.mounted_riders()).context("actual police protected actors")?;
                let protected=crowd.primary_actor_protection(traffic.police_ids(),mounted)?;
                let legacy=native_police_view::Ready{renderer:Some(&gpu.renderer),bodies:native_police_view::View::body_count(police,traffic,motion)+usize::from(matches!(base_bodies.controlled_key(),native_motion::Key::City(_))&&base_bodies.body(base_bodies.controlled_key()).is_some_and(|b|sop_core::traffic::CityVehicle::supported_police_body(b.car)))};
                #[cfg(feature="rapier-physics")]
                let pictures=if police.full_source(){let physical=policy_physics.borrow().r2_contacts_stamp()?;native_police_view::NativeReady::Full(native_police_view::SourceReady{renderer:&gpu.renderer,view:self.police.view.as_ref().context("full Police actual view")?,ids:&policy_ids,bodies:legacy.bodies,scene:native_police_view::SourceScene::Native(&policy_physics),epoch:u64::from(self.scene_epoch),sequence:Some(physical.1),map:stream.index()})}else{native_police_view::NativeReady::Historical(legacy,std::marker::PhantomData)};
                #[cfg(not(feature="rapier-physics"))]
                let pictures=native_police_view::NativeReady::Historical(legacy,std::marker::PhantomData);
                let policy_fire=std::cell::RefCell::new((&mut self.fire.sources,&mut self.fire.fires));
                let retirement=std::cell::RefCell::new(|vehicle:sop_core::traffic::CityVehicle,driven:bool|{
                    let mut effects=policy_fire.borrow_mut();let(sources,fires)=&mut*effects;
                    if let(Some(sources),Some(fires))=(sources.as_deref_mut(),fires.as_deref_mut()){let key=sop_core::fire::Key::City(vehicle.id());let referenced=self.fire.owner.as_deref().is_some_and(|f|f.references(key));sources.retire_actual(vehicle,fires,referenced,driven)}else{drop(vehicle);Ok(())}
                });
                let mut transitions=native_police_main::Transitions{pictures:None,retirement:Some(&retirement),inspector:&mut self.police.inspector,recovery:&mut self.recovery,book:&mut self.shared_bikes,book_ui:&mut self.ticket_notice,book_lang:self.pause_menu.status().language,camera_shake:&mut self.camera_shake,renderer:None,contacts:None,epoch:self.scene_epoch};
                police.update(native_police::Frame{epoch:self.scene_epoch,guns:phase.guns,mass:&mut|effect,car|{
                    #[cfg(feature="rapier-physics")]
                    if self.options.rapier_r2{return policy_physics.borrow_mut().r2_police_mass(effect,car).map_err(|error|{tracing::error!(%error,"actual same-body roadblock mass");sop_core::network::NetworkError::Invalid("Source roadblock finite mass transition")});}
                    if !effect.authenticates(car){return Err(sop_core::network::NetworkError::Invalid("Source roadblock logical mass transition"));}Ok(())
                },retirement:Some(&retirement),environment:&environment,bodies:&mut base_bodies,navigation:&stream.navigation,coverage:&stream.coverage,crowd,target,dt,stamp,dim:phase.dim,conditions:phase.conditions,protected_ids:protected},traffic,motion,&pictures,&mut random,&mut |police,host,crowd,traffic,motion,effect,random|{
                    use native_police::arrest::Transitions;
                    let(person,tackled)=match effect{
                        native_police::Effect::Busted{person,tackled}=>(person,tackled),
                        native_police::Effect::Shot{person,shot}|native_police::Effect::CarShot{car:person,shot}=>{
                            use sop_app::recovery::{Action,Capabilities,Context};
                            use sop_core::network::NetworkError;
                            let actual=match effect{native_police::Effect::Shot{..}=>police.officers_mut().iter().any(|o|o.id()==person),native_police::Effect::CarShot{..}=>police.full_source()&&police.vehicle(person).is_some_and(|v|v.police_body_key().is_some()),_=>false};
                            if !actual{return Err(NetworkError::Invalid("police shot full-ID owner"));}
                            let points=if self.player_air.active()||host.game().driving&&host.game().car.two_wheel().is_none(){3.}else if !host.game().driving&&target.armed{22.}else{10.};
                            let fatal=shot.hit&&transitions.recovery.fatal_hit(&self.progress.health,points);
                            let run=transitions.inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide);
                            let mut landing=None;police.shot_readiness(None);
                            if fatal {
                                if host.game().driving&&let Some(point)=native_player_vehicle::exit_readiness(host.game(),&world).map_err(|_|NetworkError::Invalid("police fatal ordinary exit query"))? {police.shot_readiness(Some(point));return Err(NetworkError::Invalid("police shot recovery source pending"));}
                                match self.bus_service.recovery_landing(traffic,motion,&world,run).map_err(|_|NetworkError::Invalid("police fatal bus landing query"))? {
                                    native_bus_main::RecoveryLanding::Inactive=>{},
                                    native_bus_main::RecoveryLanding::Preparing(point)=>{police.shot_readiness(Some(point));return Err(NetworkError::Invalid("police shot recovery source pending"));}
                                    native_bus_main::RecoveryLanding::Ready(prepared)=>{
                                        if run&&let Some(point)=environment.callback_scope(prepared.point(),prepared.point())?{police.shot_readiness(Some(point));return Err(NetworkError::Invalid("police shot recovery source pending"));}
                                        landing=Some(prepared);
                                    },
                                }
                            }
                            let mut permit=if fatal&&let native_motion::Key::City(id)=host.controlled_key(){Some(native_player_vehicle::ScriptReturn::new(bridge.pre_snapshot_return(motion,u64::from(self.scene_epoch),stamp,id).map_err(|_|NetworkError::Invalid("shot actual pre-snapshot return"))?,u64::from(self.scene_epoch),stamp))}else{None};
                            police.tracers.fire(shot)?;crowd.police_shot(shot,random)?;
                            let listener=native_player_air_main::listener(&self.player_air,host.game(),Some(camera),self.audio_events.car_key());
                            if let Some(sound)=&mut self.sound{let dx=shot.from[0]-listener.x;let dy=shot.from[1]-listener.y;sound.shot(dx.hypot(dy),dx,dy,listener.right);}
                            crowd.fire_scare([shot.from[0],shot.from[1]],35.,random)?;
                            if shot.hit {
                                self.statistics.did(native_statistics::Event::PoliceHit);
                                if let Some((key,_))=self.player_air.current(){self.player_air.owner.as_deref_mut().ok_or(NetworkError::Invalid("police shot actual aircraft"))?.hit(key,6.).map_err(|_|NetworkError::Invalid("police shot aircraft health"))?;}
                                else if host.game().driving {let key=host.controlled_key();host.car_mut(key).ok_or(NetworkError::Invalid("police shot controlled body"))?.damage+=6.;}
                                let helicopter=self.player_air.current().map(|(_,a)|{let surface=sop_core::helicopter::surface(&world,a.point,a.z).map_err(|_|NetworkError::Invalid("shot actual aircraft recovery support"))?;Ok::<_,NetworkError>(sop_app::recovery::HelicopterTransfer{east:a.point[0],north:a.point[1],level:Some(surface.level),height:a.z})}).transpose()?;
                                let context=Context{mission:self.missions.is_some(),funicular:self.funicular.active(),ferry:self.ferries.active(),bus:self.bus_service.active(),boat:self.boats.active(),helicopter,car:host.game().driving,inspector:transitions.inspector.is_some(),police:true,arrest:false};
                                let caps=Capabilities{mission:true,funicular:true,ferry:true,bus:true,boat:true,helicopter:true,car_exit:true,inspector:true,police:true,arrest:false};
                                transitions.recovery.hurt_live(&mut self.progress.health,points,context,caps,random,&mut|action,_,random|{
                                    match action {
                                        Action::MissionWasted{active:true}=>{
                                            if let(Some(runtime),Some(projection),Some(places),Some(figures))=(&mut self.missions,&mut self.mission_progress,&self.mission_places,self.people_visuals.as_ref().map(|p|&p.assets.figures).or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures))){
                                                let mut effects=policy_fire.borrow_mut();let(effect_sources,effect_fires)=&mut*effects;
                                                let job_offscreen=|p:[f64;2]|offscreen(p[0],p[1]);
                                                let (mut fire_jobs,retired_cars,retired_parked)=native_fire_jobs::borrow_complete(u64::from(self.scene_epoch),effect_fires.as_deref_mut(),effect_sources.as_deref_mut(),&policy_physics,&job_offscreen);
                                                native_mission_host::run_with_work(native_mission_host::Action::Interrupted(true),runtime,projection,native_mission_host::Frame {retired_parked,parked:self.parking.live.as_deref_mut(),retired:retired_cars,tram:None, fire:fire_jobs.as_mut().map(|j|j as &mut dyn native_mission_fire::FireJobs), placement:None,epoch:u64::from(self.scene_epoch),ground:&world,graph:&stream.navigation.walk,crowd,bodies:host,traffic,motion,model:&mvp.avatar,figures,renderer:Some(&gpu.renderer),places,wardrobe,random,busy:false,handoff_blocked:false,allowed:true},&mut self.progress.wallet,native_mission_host::CourierResources{carried:&mut self.carried_bag,ready:&mut carry_ready,mode:courier_mode},native_mission_host::TourResources{sights:self.mission_sights.as_ref(),navigation:native_mission_host::FootNavigation{navigation:&stream.navigation,coverage:&stream.coverage}}).map_err(|_|NetworkError::Invalid("shot actual mission wasted"))?;
                                            }else{return Err(NetworkError::Invalid("shot live mission owner unavailable"));}
                                        }
                                        Action::MissionWasted{active:false}=>{},
                                        Action::LeaveFunicular=>{self.funicular.owner.leave();self.funicular.permit=None;},
                                        Action::LeaveFerry=>{self.ferries.owner.as_mut().ok_or(NetworkError::Invalid("shot ferry owner"))?.leave();self.ferries.permit=None;self.ferries.standing=None;},
                                        Action::LeavePid=>{if context.funicular{self.funicular.pid.leave();}
                                            if context.ferry{self.ferries.pid.leave();}},
                                        Action::LeaveBus=>{
                                            self.bus_service.publish_recovery_landing(landing.take().ok_or(NetworkError::Invalid("shot actual bus landing token"))?,traffic,host.game_mut(),&world).map_err(|_|NetworkError::Invalid("shot actual bus leave"))?;
                                            if run&&let(Some(inspector),Some(figures))=(transitions.inspector.as_mut(),self.people_visuals.as_ref().map(|p|&p.assets.figures).or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures))){
                                                inspector.update_with_context(u64::from(self.scene_epoch),0.,&*host,police,traffic,crowd,&stream.navigation,&stream.coverage,&environment,self.visibility_loss,wardrobe,&mvp.avatar,figures,random,&mut self.progress.wallet,false,native_police::inspector::PlayerContext{riding:false,suppress_foot:false,in_vehicle:false,air:None},true)?;
                                            }
                                            if let Some(inspector)=transitions.inspector.as_mut(){inspector.cancel_trip();}
                                            self.native_follow.reset().map_err(|_|NetworkError::Invalid("shot bus camera reset"))?;self.eye_camera=Default::default();
                                        }
                                        Action::ClearBoat{active}=>{if active{self.boats.owner.as_mut().ok_or(NetworkError::Invalid("shot boat owner"))?.leave();}},
                                        Action::HelicopterToWalker(t)=>{let game=host.game_mut();[game.walker.x,game.walker.y]=[t.east,t.north];game.walker.end_flight();game.walker.z=0.;game.walker.perch=0.;game.walker_support.place(&world,t.east,t.north,t.level.unwrap_or(0));game.walker_support.height=Some(t.height);},
                                        Action::ClearHelicopter=>{self.player_air.owner.as_deref_mut().ok_or(NetworkError::Invalid("shot live aircraft owner"))?.set_occupied(None).map_err(|_|NetworkError::Invalid("shot aircraft leave"))?;host.set_player_air(None);},Action::SyncWalker=>{},
                                        Action::ExitCar=>{
                                            host.arrest_cancel(motion,permit.as_mut()).map_err(|_|NetworkError::Invalid("shot actual boarding cancellation"))?;
                                            if host.game().driving {
                                                let receipt=host.arrest_leave(motion,&world,None,permit.as_mut()).map_err(|_|NetworkError::Invalid("shot actual ordinary car exit"))?;
                                                if let native_motion::Key::City(id)=receipt.key{native_shared_bikes_host::left(transitions.book,transitions.book_ui,id,motion,self.progress.clock.t,self.pause_menu.status().language,&mut self.progress.wallet).map_err(|_|NetworkError::Invalid("shot actual rental leave"))?;}
                                                if let Some(outcome)=receipt.outcome{*transitions.camera_shake=transitions.camera_shake.max(outcome.shake);outcome.after_hurt(host.game_mut());}
                                            }
                                        }
                                        Action::ShowWalker=>{},
                                        Action::ShowWastedBanner=>transitions.book_ui.wasted(transitions.book_lang),
                                        Action::Knock{east,north}=>host.game_mut().walker.knock(east,north),
                                        Action::Down(t)=>host.game_mut().walker.down=t,
                                        Action::ResetInspector{active}=>{if active{transitions.inspector.as_mut().ok_or(NetworkError::Invalid("shot actual inspector"))?.wasted();}},
                                        Action::ClearInspectorOwed=>{if let Some(inspector)=transitions.inspector.as_mut(){inspector.core.owed=0.;}},
                                        Action::PoliceForgive{live}=>{if live{police.forgive()?;}},
                                        _=>return Err(NetworkError::Invalid("shot unqualified recovery activity")),
                                    }Ok(())
                                })?;
                                self.police.wasted_seen=Some(transitions.recovery.wasted);
                                *transitions.camera_shake=transitions.camera_shake.max(0.3);
                            }
                            return Ok(());
                        }
                    };
                    if transitions.frozen()>0. {return Ok(());}
                    if let Some((_,air))=self.player_air.current(){
                        match native_player_air_main::landed_exit(&world,air,host.game().walker.clone()){
                            Ok((walker,support))=>{self.player_air.owner.as_deref_mut().ok_or(sop_core::network::NetworkError::Invalid("arrest aircraft owner"))?.set_occupied(None).map_err(|_|sop_core::network::NetworkError::Invalid("arrest real aircraft leave"))?;host.game_mut().walker=walker;host.game_mut().walker_support=support;host.set_player_air(None);},
                            Err(sop_core::helicopter::Error::Waiting(point))=>{police.shot_readiness(Some(point));return Err(sop_core::network::NetworkError::Invalid("arrest chosen aircraft exit support preparing"));},
                            Err(_)=>return Err(sop_core::network::NetworkError::Invalid("arrest requires genuine landed aircraft")),
                        }
                    }

                    if let(Some(runtime),Some(projection),Some(places),Some(figures))=(&mut self.missions,&mut self.mission_progress,&self.mission_places, self.people_visuals.as_ref().map(|p|&p.assets.figures).or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures))){
                        let mut effects=policy_fire.borrow_mut();let(effect_sources,effect_fires)=&mut*effects;
                        let job_offscreen=|p:[f64;2]|offscreen(p[0],p[1]);
                        let (mut fire_jobs,retired_cars,retired_parked)=native_fire_jobs::borrow_complete(u64::from(self.scene_epoch),effect_fires.as_deref_mut(),effect_sources.as_deref_mut(),&policy_physics,&job_offscreen);
                        native_mission_host::run_with_work(native_mission_host::Action::Interrupted(false),runtime,projection,native_mission_host::Frame {retired_parked,parked:self.parking.live.as_deref_mut(),retired:retired_cars,tram:None, fire:fire_jobs.as_mut().map(|j|j as &mut dyn native_mission_fire::FireJobs), placement:None,epoch:u64::from(self.scene_epoch),ground:&world,graph:&stream.navigation.walk,crowd,bodies:host,traffic,motion,model:&mvp.avatar,figures,renderer:Some(&gpu.renderer),places,wardrobe,random,busy:false,handoff_blocked:false,allowed:true},&mut self.progress.wallet,native_mission_host::CourierResources{carried:&mut self.carried_bag,ready:&mut carry_ready,mode:courier_mode},native_mission_host::TourResources{sights:self.mission_sights.as_ref(),navigation:native_mission_host::FootNavigation{navigation:&stream.navigation,coverage:&stream.coverage}})
                            .map_err(|_|sop_core::network::NetworkError::Invalid("arrest actual mission interruption"))?;
                    }
                    let permit=if let native_motion::Key::City(id)=host.controlled_key(){Some(native_player_vehicle::ScriptReturn::new(bridge.pre_snapshot_return(motion,u64::from(self.scene_epoch),stamp,id).map_err(|_|sop_core::network::NetworkError::Invalid("arrest actual pre-snapshot return"))?,u64::from(self.scene_epoch),stamp))}else{None};
                    let result=arrest.begin(police,host,traffic,motion,&environment,&mut self.progress,u64::from(self.scene_epoch),permit,person,tackled,&mut transitions,&mut||random());
                    if result.is_ok() {
                        let fare = transitions.inspector.as_ref().and_then(|i| i.arrest_fare_paid());
                        transitions.book_ui.busted(fare, transitions.book_lang);
                    }
                    if result.is_ok()&&arrest.active(){
                        if let Some(tram)=&mut self.tram_service.owner{tram.interrupted();}
                        if let Some(bus)=&mut self.bus_service.owner{bus.interrupted(traffic)?;}
                        self.bus_service.pid.leave();self.boats.reset_scene(self.scene_epoch);if let Some(o)=&mut self.ferries.owner{o.leave();}self.ferries.pid.leave();self.ferries.permit=None;self.ferries.standing=None;self.funicular.owner.leave();self.funicular.pid.leave();self.funicular.permit=None;
                    }result
                })?;
                if police.air_pending(){
                    #[cfg(feature="rapier-physics")]
                    if police.full_source(){let scope=policy_physics.borrow().r2_contacts_stamp()?;self.police.navigation_scope=Some(scope);self.streaming.as_mut().context("Police held navigation")?.navigation.hold_city(scope)?;}
                    self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Police});
                    #[cfg(feature="rapier-physics")] self.physics.r2_consumer_wait(Some("actual_police_air_source_surface_or_picture"));
                    return Ok(());
                }
                self.police.phase_view=None;
                if police_air_resume{self.city_continuation=None;}
                #[cfg(feature="rapier-physics")]
                if self.options.rapier_r2 {native_r2_police::retirements(&mut self.physics,motion,police,u64::from(self.scene_epoch))?;}
        }
        drop(subphase);
        let subphase = crate::native_cpu_phase("city_responders");
        if (!city_resume||police_air_resume||player_air_resume)&&initialized&&let(Some(inspector),Some(police),Some(crowd),Some(nearby),Some(figures))=(&mut self.police.inspector,&mut self.police.owner,&self.city_crowd,&self.police.nearby,self.people_visuals.as_ref().map(|p|&p.assets.figures).or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures))){
            let env=native_police_main::Environment{world:&world,stream,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,centre,radius,nearby:Some(nearby),tracks:self.police.tracks.as_ref()};
            inspector.update_with_context(u64::from(self.scene_epoch),dt,&base_bodies,police,traffic,crowd,&stream.navigation,&stream.coverage,&env,self.visibility_loss,wardrobe,&mvp.avatar,figures,&mut random,&mut self.progress.wallet,false,native_police::inspector::PlayerContext{riding:self.tram_service.active()||self.bus_service.active(),suppress_foot:self.player_air.active()||self.tram_service.active()||self.bus_service.active()||self.taxi.riding()||self.funicular.active()||self.ferries.active()||self.boats.active(),in_vehicle:self.taxi.riding()||base_bodies.game().driving||self.bus_service.active()||self.boats.active()||self.player_air.active(),air:self.player_air.inspector_observer(&world)?},false)?;
            self.ticket_notice.inspection(&mut inspector.notice,self.pause_menu.status().language);
            self.police.inspector_updated=true;
        }
        if !tail_resume&&!cannon_resume&&!medical_resume&&!refuse_resume&&initialized&&self.options.fire_brigade{
            let(Some(fire),Some(assets),Some(fires),Some(sources),Some(crowd))=(&mut self.fire.owner,&self.fire.assets,&mut self.fire.fires,&mut self.fire.sources,&self.city_crowd)else{anyhow::bail!("Fire precredited actual owners absent");};
            sources.ensure_live_room(traffic.police_ids())?;fires.prepare_source_union(traffic.police_ids())?;
            let stamp=motion.source_frame_stamp().context("Fire actual Source stamp")?;
            let conditions=sop_core::vehicle::RoadConditions{wet:self.progress.weather.conditions().wet,snow:self.progress.weather.conditions().cover,street_snow:1.-self.progress.weather.conditions().cleared,driven:false};
            let prefix=if let Some(p)=self.fire.credit{anyhow::ensure!(p.epoch==self.scene_epoch&&p.dt==dt&&p.stamp==stamp,"Fire retained Source prefix");p}else{let p=native_fire_main::Prefix{epoch:self.scene_epoch,dt,stamp,me:at,centre,radius,conditions};self.fire.credit=Some(p);p};
            let hosted=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?;
            let controlled=hosted.controlled_key();let player=hosted.game().driving;
            sources.prune_retired(fires,|key|native_loose_life::service_references(hosted.police.as_deref(),hosted.medical.as_deref(),Some(fire),self.refuse.owner.as_deref(),key)||self.missions.as_ref().is_some_and(|m|m.references_source_car(match key{sop_core::fire::Key::Original=>native_motion::Key::Foreground,sop_core::fire::Key::City(id)=>native_motion::Key::City(id)})))?;
            sources.collect_with_parked(self.scene_epoch,stamp,native_fire_sources::Phase::Brigade,&hosted,traffic,motion,
                |key| key == controlled && player || hosted.service_driven(key),
                |key|self.missions.as_ref().is_some_and(|m|m.owns_fetch_car(key)),self.parking.live.as_deref())?;
            let environment=native_fire_main::Environment{world:&world,stream,renderer:Some(&gpu.renderer),assets:Some(assets),centre:prefix.centre,radius:prefix.radius,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,waits:&self.fire.waits,population:1024};
            let protected=crowd.primary_actor_protection(traffic.police_ids(),traffic.mounted_riders()+motion.mounted_riders()+crowd.future_actor_obligations())?;
            self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Brigade});
            let complete={
                let routes=self.police.owner.as_mut().context("Fire shared emergency network owner")?.medical_routes();
                let mut frame=native_fire::Frame{environment:&environment,navigation:&stream.navigation,coverage:&stream.coverage,traffic,motion,routes,targets:sources.as_mut(),fires,me:prefix.me,radius:prefix.radius,dt:prefix.dt,stamp:prefix.stamp,conditions:prefix.conditions,protected_ids:protected};
                fire.update(&mut frame,&mut random,&base_bodies)?
            };
            let mut hosted=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?;
            sources.flush_with_parked(self.scene_epoch,stamp,native_fire_sources::Phase::Brigade,&mut hosted,traffic,motion,self.parking.live.as_deref_mut())?;
            for(key,impacts)in fire.take_impacts(){let native_motion::Key::City(id)=key else{anyhow::bail!("Fire actual impact full ID");};self.audio_events.crashes(impacts,id.encoded(),listener,self.sound.as_mut()).map_err(anyhow::Error::msg)?;}
            if !complete{#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_fire_source_prefix"));return Ok(());}
            self.fire.credit=None;self.city_continuation=None;
        }
        if !contacts_resume&&!tours_resume&&!cannon_resume&&!refuse_resume&&initialized&&self.options.ambulances{
            let (Some(medical),Some(assets),Some(police),Some(crowd))=(&mut self.medical.owner,&self.medical.assets,&mut self.police.owner,&mut self.city_crowd)else{anyhow::bail!("medical precredited actual owners absent");};
            let stamp=motion.source_frame_stamp().context("medical actual Source stamp")?;
            let conditions=sop_core::vehicle::RoadConditions{wet:self.progress.weather.conditions().wet,snow:self.progress.weather.conditions().cover,street_snow:1.-self.progress.weather.conditions().cleared,driven:false};
            let prefix=if let Some(prefix)=self.medical.credit{anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt&&prefix.stamp==stamp,"medical retained Source tail");prefix}else{
                let prefix=native_medical_main::Prefix{epoch:self.scene_epoch,dt,stamp,me:at,centre,radius,conditions};self.medical.waits.borrow_mut().target=None;self.medical.credit=Some(prefix);prefix
            };
            let env=native_medical_main::Environment{world:&world,stream,renderer:Some(&gpu.renderer),assets,centre:prefix.centre,radius:prefix.radius,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,waits:&self.medical.waits,population:1024};
            let protected=crowd.primary_actor_protection(traffic.police_ids(),traffic.mounted_riders()+motion.mounted_riders()+crowd.future_actor_obligations())?;
            let retirement=std::cell::RefCell::new(|vehicle:sop_core::traffic::CityVehicle,driven:bool|{
                if let(Some(sources),Some(fires))=(&mut self.fire.sources,&mut self.fire.fires){let key=sop_core::fire::Key::City(vehicle.id());let referenced=self.fire.owner.as_deref().is_some_and(|f|f.references(key));sources.retire_actual(vehicle,fires,referenced,driven)}else{drop(vehicle);Ok(())}
            });
            let mut frame=native_medical::Frame{retirement:Some(&retirement),environment:&env,navigation:&stream.navigation,coverage:&stream.coverage,traffic,motion,routes:police.medical_routes(),crowd,me:prefix.me,view_radius:prefix.radius,dt:prefix.dt,stamp:prefix.stamp,conditions:prefix.conditions,protected_ids:protected};
            self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Medical});
            let complete=medical.update(&mut frame,&mut random,&base_bodies)?;
            for (key,impacts) in medical.take_impacts(){let native_motion::Key::City(id)=key else{anyhow::bail!("medical actual impact identity");};self.audio_events.crashes(impacts,id.encoded(),listener,self.sound.as_mut()).map_err(anyhow::Error::msg)?;}
            if !complete{#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_medical_source_prefix"));return Ok(());}
            self.medical.credit=None;self.city_continuation=None;
        }
        if !tail_resume&&!cannon_resume&&initialized&&self.options.refuse {
            let stamp=motion.source_frame_stamp().context("Refuse actual Source stamp")?;
            let physical=self.physics.sealed_placement_stamp(u64::from(self.scene_epoch))?;
            let prefix=self.refuse.credit.unwrap_or(native_refuse_main::Prefix{epoch:self.scene_epoch,dt,stamp,scope:physical,me:at,centre,radius});
            anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt&&prefix.stamp==stamp&&prefix.scope==physical,"Refuse exact retained Source/R2 prefix");
            self.refuse.credit=Some(prefix);
            let waits=std::mem::take(&mut self.refuse.waits);
            waits.borrow_mut().target=None;waits.borrow_mut().scene=None;
            let complete=(||->Result<bool>{
                let environment=native_refuse_main::Environment{retired:self.fire.sources.as_deref().map_or(&[],|s|s.retired()),world:&world,stream,centre:prefix.centre,radius:prefix.radius,waits:&waits,tracks:self.police.tracks.as_ref()};
                let physics=std::cell::RefCell::new(&mut self.physics);
                let queries=native_sealed_placement::Queries::new(&physics,u64::from(self.scene_epoch))?;
                let mut host=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?.with_fire(self.fire.owner.as_deref_mut())?;
                self.refuse.advance(prefix,&environment,&stream.navigation,&self.city_nearby,traffic,motion,&mut host,&queries,self.progress.clock.hour(),false,&mut |class|class==sop_core::vehicle::FourWheelClass::Garbage&&self.heavy_roads.source.as_ref().is_some_and(|a|gpu.renderer.heavy_roads_ready(a)),&mut random)
            })();
            self.refuse.waits=waits;
            let complete=match complete{Ok(complete)=>complete,Err(error)=>{
                let mut host=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?.with_fire(self.fire.owner.as_deref_mut())?;
                self.refuse.cancel_source(traffic,motion,&mut host)?;self.city_continuation=None;
                if self.refuse.navigation_scope.take().or(self.police.navigation_scope.take()).is_some(){self.streaming.as_mut().context("cancelled Refuse actual navigation")?.navigation.cancel_city();}
                return Err(error);
            }};
            if !complete {
                if let Some(bounds)=self.refuse.waits.borrow().scene{self.physics.prepare_sealed_car_placement(prefix.scope,bounds)?;}
                self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Refuse});
                #[cfg(feature="rapier-physics")]
                self.physics.r2_consumer_wait(Some("actual_refuse_source_prefix"));
                self.refuse.navigation_scope=Some(prefix.scope);
                self.streaming.as_mut().context("actual Refuse held navigation")?.navigation.hold_city(prefix.scope)?;
                return Ok(());
            }
            self.refuse.credit=None;self.city_continuation=None;
        }
        drop(subphase);
        let subphase = crate::native_cpu_phase("city_people");
        if !tail_resume&&initialized&&self.options.fire_brigade {
            let mut refuse_people=self.refuse.owner.as_deref_mut().map(|owner|native_refuse::People{owner,world:&world});
            let mut bodies=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?.with_fire(self.fire.owner.as_deref_mut())?.with_refuse(refuse_people.as_mut().map(|p|p as &mut dyn native_person_contacts::ExternalPeople))?;
            let police_environment=native_police_main::Environment{world:&world,stream,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,centre,radius,nearby:self.police.nearby.as_ref(),tracks:self.police.tracks.as_ref()};
            let (Some(assets),Some(fires),Some(sources),Some(crowd))=(&self.fire.assets,&mut self.fire.fires,&mut self.fire.sources,&mut self.city_crowd)else{anyhow::bail!("Cannon actual precredited owners missing");};
            let stamp=motion.source_frame_stamp().context("Cannon Source stamp")?;
            let conditions=sop_core::vehicle::RoadConditions{wet:self.progress.weather.conditions().wet,snow:self.progress.weather.conditions().cover,street_snow:1.-self.progress.weather.conditions().cleared,driven:false};
            // A readiness yield retries the same Source water application, including its original button sample.
            let (prefix,water_held)=self.fire.cannon_credit.unwrap_or_else(||(native_fire_main::Prefix{epoch:self.scene_epoch,dt,stamp,me:at,centre,radius,conditions},self.keys.contains(&KeyCode::KeyF)||self.street_touch.water()));
            anyhow::ensure!(prefix.epoch==self.scene_epoch&&prefix.dt==dt&&prefix.stamp==stamp,"actual Cannon fixed prefix");
            let fire_environment=native_fire_main::Environment{world:&world,stream,renderer:Some(&gpu.renderer),assets:Some(assets),centre,radius,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,waits:&self.fire.waits,population:1024};
            let before_knocked=self.fire.knocked;
            let complete=native_fire_cannon::update(&mut self.fire.cannon,fires,sources,&mut bodies,traffic,motion,self.parking.live.as_deref_mut(),crowd,&police_environment,&fire_environment,&stream.navigation,&stream.coverage,self.visibility_loss,self.scene_epoch,stamp,dt,water_held,&mut self.fire.knocked,&mut random)?;
            self.statistics.knocked(self.fire.knocked.saturating_sub(before_knocked));
            if !complete {self.fire.cannon_credit=Some((prefix,water_held));self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Cannon});#[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_cannon_source_support"));return Ok(());}
            if cannon_resume{self.fire.cannon_credit=None;self.city_continuation=None;}
        }
        let mut refuse_people=self.refuse.owner.as_deref_mut().map(|owner|native_refuse::People{owner,world:&world});
        if !tail_resume && let Some(crowd) = &mut self.city_crowd {
            crowd.gather_traffic_people(&world, traffic);
        }
        let civilian_people:&[native_traffic::PersonObstacle]=self.city_crowd.as_ref().map_or(&[],|c|c.pre_traffic());
        // The original Traffic frame already consumed this snapshot. Contact
        // continuation must not rebuild any earlier actor phase.
        let people=if tail_resume{self.police.people_snapshot.as_slice()}else if let Some(police)=&self.police.owner{police.traffic_people(civilian_people,&mut self.police.people_snapshot)?;
        // main.ts hash order after civilians and officers. Keep ties in Source order.
        if let Some(fire)=&self.fire.owner{for f in fire.crew(){anyhow::ensure!(self.police.people_snapshot.len()<self.police.people_snapshot.capacity()&&self.police.people_snapshot.iter().all(|p|p.id!=f.id()),"Fire actual snapshot full ID/capacity");self.police.people_snapshot.push(native_traffic::PersonObstacle{id:f.id(),x:f.policy.point[0],y:f.policy.point[1],height:f.support.height,vx:f.policy.velocity[0],vy:f.policy.velocity[1]});}}
        if let Some(medical)=&self.medical.owner{for m in medical.crew(){anyhow::ensure!(self.police.people_snapshot.len()<self.police.people_snapshot.capacity()&&self.police.people_snapshot.iter().all(|p|p.id!=m.id()),"medical actual snapshot full ID/capacity");self.police.people_snapshot.push(native_traffic::PersonObstacle{id:m.id(),x:m.policy.point[0],y:m.policy.point[1],height:m.support.height,vx:m.policy.velocity[0],vy:m.policy.velocity[1]});}}
        if let Some(refuse)=&refuse_people{for p in refuse.owner.people(){anyhow::ensure!(self.police.people_snapshot.len()<self.police.people_snapshot.capacity()&&self.police.people_snapshot.iter().all(|other|other.id!=p.id),"Refuse actual snapshot full ID/capacity");self.police.people_snapshot.push(native_traffic::PersonObstacle{id:p.id,x:p.policy.point[0],y:p.policy.point[1],height:None,vx:p.policy.velocity[0],vy:p.policy.velocity[1]});}}
        if let Some(i)=&self.police.inspector&&let (Some(id),Some(p))=(i.id(),i.core.person.as_ref()){
            anyhow::ensure!(self.police.people_snapshot.len()<self.police.people_snapshot.capacity()&&self.police.people_snapshot.iter().all(|p|p.id!=id),"inspector actual snapshot identity/capacity");
            self.police.people_snapshot.push(native_traffic::PersonObstacle{id,x:p.point[0],y:p.point[1],height:i.support.height,vx:p.velocity[0],vy:p.velocity[1]});
        }
        self.police.people_snapshot.as_slice()}else{civilian_people};
        let mut bodies=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?.with_fire(self.fire.owner.as_deref_mut())?.with_refuse(refuse_people.as_mut().map(|p|p as &mut dyn native_person_contacts::ExternalPeople))?;
        let police_environment=native_police_main::Environment{world:&world,stream,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,centre,radius,nearby:self.police.nearby.as_ref(),tracks:self.police.tracks.as_ref()};

        let mut query = || {
            stream
                .navigation
                .traffic_edges(&stream.coverage, at, &mut self.city_nearby)
        };
        drop(subphase);
        let subphase = crate::native_cpu_phase("city_drivers");
        let mut population=None;
        let receipt = if let Some(f) = contact_frame {
            let prefix = self.contact_prefix.take().context("actual contact population owner")?;
            population = prefix.population;
            source_frame = prefix.source_frame;
            f.receipt
        } else {
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r1||self.options.rapier_r2 {
            let pieces=self.physics.police_scene()
                .map(|s|s.loose_pieces(u64::from(self.scene_epoch))).transpose()
                .map_err(|e|anyhow::anyhow!("loose furniture scene: {e:?}"))?;
            traffic.set_pieces(pieces.into_iter().flatten().map(|p|p.map_err(|_|sop_core::network::NetworkError::Invalid("loose furniture readback"))),
                native_physics::NATIVE_R2_PROP_CAPACITY,stream.navigation.drive.budget())?;
        }
        // Sample actual occupancy after aircraft effects. A pilot has no
        // second obstacle on foot. A released walker is visible at flight height.
        traffic.set_standing_passenger(self.funicular.active()||self.ferries.active()||self.boats.active()||self.player_air.active());
        let mut flight_share = || native_country::traffic(stream, at);
        let mut frame = native_traffic::Frame {
            game: bodies.game(),
            dt,
            clock: self.progress.clock.t,
            density: native_traffic::Density {
                graphics: if self.options.traffic {self.population_quality.traffic}else{0.},
                country: 1.,
                quiet: false,
            },
            edges: match &initial_edges {
                Some(edges) => native_traffic::Candidates::Ready(edges),
                None if bodies.player_air().is_some() => native_traffic::Candidates::City(&mut query,&mut flight_share,Some(at)),
                None => native_traffic::Candidates::Query(&mut query),
            },
            offscreen: &mut offscreen,
            profile: native_traffic::Profile::NativeKnownActors,
        };
        if initialized {
            if self.physics.requested() || self.shared_bikes.is_some() || self.options.buses || self.options.trams {
                let _cpu_phase=native_cpu_phase("traffic_controller");
                let mut deferred=bridge.step_traffic_owned_deferred(graph,&world,traffic,motion,&bodies,&mut frame,
                    people,&mut random,admission,&mut vehicle_ready)
                    .map_err(|e|anyhow::anyhow!("R1 deferred traffic: {e:?}"))?;
                let receipt=deferred.receipt();population=deferred.take_population();receipt
            } else if cycle_consumers {
                bridge
                    .step_traffic_owned_with_vehicles(
                        graph,
                        &world,
                        traffic,
                        motion,
                        &bodies,
                        &mut frame,
                        people,
                        &mut random,
                        admission,
                        &mut vehicle_ready,
                    )
                    .map_err(|e| anyhow::anyhow!("native cycle traffic step: {e:?}"))?
            } else {
                bridge
                    .step_traffic_owned_with_people(
                        graph,
                        &world,
                        traffic,
                        motion,
                        &bodies,
                        &mut frame,
                        people,
                        &mut random,
                        &mut body_ready,
                    )
                    .map_err(|e| anyhow::anyhow!("native traffic bridge step: {e:?}"))?
            }
        } else {
            if cycle_consumers {
                traffic.initialize_vehicles(
                    graph,
                    &world,
                    &mut frame,
                    &mut random,
                    admission,
                    &mut vehicle_ready,
                )?
            } else {
                traffic.initialize(graph, &world, &mut frame, &mut random, &mut body_ready)?
            }
        }
        };
        if initial_only{
            // initialize_vehicles constructs the actual initial population only.
            // No loose movement, person update, Bags aging, contact/Scene step,
            // mission, audio or life/refill tail has run in this branch.
            bridge.refresh_poses_owned_with_cycles(motion,traffic,&mut bodies,&world,self.cycle_contacts.as_mut().context("startup cycle consumer absent")?).map_err(|e|anyhow::anyhow!("initial stock consumer poses: {e:?}"))?;
            return Ok(());
        }
        if !tail_resume&&receipt.updated {
            let stamp = sop_app::sound::EventStamp {
                epoch: u64::from(self.scene_epoch),
                sequence: traffic.step_sequence(),
            };
            if cycle_consumers {
                self.traffic_audio.consume_vehicle_honks(
                    stamp,
                    traffic.events(),
                    traffic.honk_origins(),
                    traffic.cycle_honk_origins(),
                    listener,
                    self.sound.as_mut(),
                );
            } else {
                self.traffic_audio.consume_honks(
                    stamp,
                    traffic.events(),
                    traffic.honk_origins(),
                    listener,
                    self.sound.as_mut(),
                );
            }
        }
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 && !tail_resume && receipt.updated && self.options.trams {
            let eye=self.camera.map(|c|self.street_lamps.city_view(self.scene_epoch,c,0.).0);
            self.physics.take_loose_cues(u64::from(self.scene_epoch),true,|cue|{
                self.audio_events.loose_cue(cue,listener,self.sound.as_mut());
                if let (Some(p),Some(eye))=(self.fire.particles.as_deref_mut(),eye){
                    p.loose_hit(cue.hit,eye,&world,&mut random);
                }
            })?;
        }
        if !contacts_resume&&!tours_resume&&initialized&&receipt.updated&&let Some(trams)=&mut self.tram_service.owner{
            let seen=|p:[f64;2]|(p[0]-centre[0]).hypot(p[1]-centre[1])<=radius;
            trams.controls=sop_core::trams::manual::Controls{movement:self.input.throttle,turn:self.input.steer,brake:self.input.handbrake,aim:self.input.aim.map(|a|(a.h,a.mag))};
            if let Some(crowd)=&mut self.city_crowd{
                let protected=traffic.mounted_riders()+motion.mounted_riders();let waiting=trams.ride.vehicle.is_some_and(|id|self.stop_waiting.waiting_for_tram(id));
                let complete=trams.passengers.update(&mut trams.service,trams.ride.vehicle,crowd,&stream.navigation.walk,&world,dt,wardrobe,protected,waiting,&mut random,&mut|p|{
                    gpu.renderer.simple_people_ready()&&(self.people_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look))||self.cycle_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look)))
                })?;
                if !complete{
                    let scope=self.police.navigation_scope.or(self.refuse.navigation_scope).unwrap_or((u64::from(self.scene_epoch),traffic.step_sequence()));
                    self.contact_prefix=Some(native_city_continuation::ContactPrefix{frame:native_city_continuation::ContactFrame{epoch:self.scene_epoch,dt,scope,at,camera,centre,radius,receipt,initialized},population,source_frame:source_frame.take()});
                    self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::TramDoors});
                    #[cfg(feature="rapier-physics")]
                    self.physics.r2_consumer_wait(Some("actual_tram_alighter_source_birth"));
                    self.streaming.as_mut().context("actual tram door held navigation")?.navigation.hold_city(scope)?;
                    return Ok(());
                }
                if doors_resume{self.city_continuation=None;}
            }
            {let scene=native_tram_environment::Environment{host:&bodies,traffic:&*traffic,motion:&*motion,seen:&seen};let hit=trams.step(&self.progress.clock,dt,at,430.,&scene,self.tram_service.waiting_for_tram,&mut random)?;if hit>0.{self.camera_shake=(self.camera_shake+hit*0.06).min(1.2);self.haptics.crash(hit,self.audio_preferences.haptics(),&mut self.pad_device);}}
            if let Some(seat)=trams.seat()?{
                anyhow::ensure!(world.ready(seat.part.x,seat.part.y),"actual ridden tram support is preparing");
                let game=bodies.game_mut();[game.walker.x,game.walker.y]=[seat.part.x,seat.part.y];game.walker.h=seat.part.angle;[game.walker.vx,game.walker.vy]=seat.velocity;game.walker_support.track(&world,seat.part.x,seat.part.y);
            }
        }
        if !contacts_resume&&!tours_resume{
        if let Some(bus)=&mut self.bus_service.owner{bus.remember_runs(traffic);}
        self.taxi.seat(traffic,bodies.game_mut(),&world);
        if let Some(bus)=&self.bus_service.owner{crate::native_bus_passenger::follow_seat(bus,traffic,bodies.game_mut(),&world)?;}
        self.funicular.step(bodies.game_mut(),&world,self.progress.clock.t)?;
        let first_ferry_seat=self.ferries.active()&&self.ferries.standing.is_none();
        self.ferries.update(bodies.game_mut(),&world,self.progress.clock.t,self.progress.season_day,dt)?;
        if first_ferry_seat&&let Some(floor)=self.ferries.standing{anyhow::ensure!(self.eye_camera.reset_height(floor.height+bodies.game().walker.z+1.75),"actual ferry eye attachment");self.native_follow.reset().map_err(|e|anyhow::anyhow!("actual ferry camera attachment: {e:?}"))?;}
        if self.boats.update(bodies.game_mut(),&world,dt,self.input)?{let game=bodies.game();let w=&game.walker;anyhow::ensure!(self.eye_camera.reset_height(game.active_ground(&world).height(w.x,w.y)+w.z+w.perch+1.75),"actual boat eye attachment");self.native_follow.reset().map_err(|e|anyhow::anyhow!("actual boat camera: {e:?}"))?;}
        }
        drop(subphase);
        let subphase = crate::native_cpu_phase("city_stops");
        if !contacts_resume&&!tours_resume&&self.options.stop_waiting && initialized && receipt.updated && let (Some(crowd),Some(prepared))=(&mut self.city_crowd,&self.metro_trip.prepared) {
            let field=prepared.footfall.field(stream.index(),&stream.navigation.walk)?;
            let bus = self.departures.prepared.as_ref().map(|b| {
                self.departures_catalog.context("prepared platform catalogue identity").map(|hash|(b,hash))
            }).transpose()?;
            self.stop_waiting.discover(self.scene_epoch,&stream.navigation.walk,&world,sop_world::timetables::buses::StopView::from_city((centre,radius)),bus,self.tram_service.owner.as_ref(),&self.funicular)?;
            let protected=traffic.mounted_riders().checked_add(motion.mounted_riders()).context("stop waiting rider obligations")?;
            let protected=crowd.waiting_protected(protected,self.options.buses);
            let controlled_id=match bodies.controlled_key(){native_motion::Key::City(id)=>Some(id),_=>None};
            let line=controlled_id.and_then(|id|self.bus_service.owner.as_ref().and_then(|b|b.route_of(id).map(|i|&b.assets.service.lines[i])));
            let driven=controlled_id.filter(|_|sop_core::traffic::CityVehicle::supported_bus_body(&bodies.game().car)).map(|id|{let driving=bodies.game().driving;(id,&mut bodies.game_mut().car,driving,line.map_or("",|l|l.reference.as_str()),line.map_or("",|l|l.destination.as_str()))});
            let result=self.stop_waiting.update(dt,self.progress.clock.t,&world,&stream.navigation.walk,crowd,traffic,self.tram_service.owner.as_mut(),&self.funicular,driven,field,wardrobe,protected,&mut random,&mut offscreen,&mut |p|self.crowd_visuals.as_ref().is_some_and(|v|v.ready_person(p))||cycle_ready);
            if let Err(e)=&result{self.stop_waiting.error=Some(format!("{e:#}"));}result?;
            if let Some(id)=self.stop_waiting.take_closed_bus(){let v=motion.vehicle_mut(id).or_else(||traffic.vehicle_mut(id)).context("actual closed passenger-door bus owner disappeared")?;v.car.passenger_doors(false);}
        }
        if !contacts_resume&&initialized&&receipt.updated&&let Some(crowd)=&mut self.city_crowd {
            let scope=contact_frame.map(|f|f.scope).or(self.police.navigation_scope).or(self.refuse.navigation_scope).unwrap_or((u64::from(self.scene_epoch),traffic.step_sequence()));
            // A Tours hold resumes after the market phase. Do not recruit twice.
            if !tours_resume {
                crowd.update_markets(&stream.navigation.walk,&world,&stream.markets.festive,centre,radius,
                    dt,self.progress.clock.t,season.festive,self.progress.weather.conditions().rain,&mut random,&mut offscreen)?;
            }
            if !crowd.update_tours(&stream.navigation.walk,stream.index(),&stream.cache,[stream.joined(),stream.benches.grid_revision(),stream.close.grid_revision()],&world,scope,dt,at,self.progress.clock.t,self.progress.weather.conditions().rain,&mut random,&mut offscreen,|seed|sop_world::models::umbrellas::bright_serial(seed).map_err(|_|sop_core::network::NetworkError::Invalid("Source Tours bright umbrella")))?{
                self.contact_prefix=Some(native_city_continuation::ContactPrefix{frame:native_city_continuation::ContactFrame{epoch:self.scene_epoch,dt,scope,at,camera,centre,radius,receipt,initialized},population,source_frame:source_frame.take()});
                self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Tours});
                #[cfg(feature="rapier-physics")]
                self.physics.r2_consumer_wait(Some(crowd.tours_wait_reason()));
                self.streaming.as_mut().context("actual guided tour held navigation")?.navigation.hold_city(scope)?;
                return Ok(());
            }
            if tours_resume{self.city_continuation=None;}
        }
        drop(subphase);
        if !contacts_resume&&let Some(crowd) = &mut self.city_crowd {
            let _cpu_phase=native_cpu_phase("crowd_step");
            let turn_density=|edge:&sop_core::network::WalkEdge|{
                let field=self.source_crowd.field.as_ref()
                    .and_then(|f|f.field(stream.index(),&stream.navigation.walk).ok())
                    .ok_or(sop_core::network::NetworkError::Invalid("crowd turn Footfall owner"))?;
                field.pull_with_beyond(edge,|x,y|stream.built_up_busy(x,y))
            };
            let weighted=crowd.source_population_enabled();
            crowd.update_owned_before_contacts(
                &stream.navigation.walk,
                if weighted {Some(&turn_density)} else {None},
                &world,
                &bodies,
                traffic,
                motion,
                dt,
                receipt.updated && initialized,
                if bodies.game().view == View::Overhead {
                    1.35
                } else {
                    1.
                },
                // Same pre-movement footView as gait, including muted play
                // and held city continuations. Eye alone includes passengers.
                self.audio_events.gait_active(),
                &mut random,
                &mut |x, y| !offscreen(x, y),
            )?;
        }
        let subphase = crate::native_cpu_phase("city_contacts");
        if !fires_resume&&!population_resume&&initialized {
            let mission_tram=self.tram_service.mission(self.scene_epoch)?;
            let job_access = native_mission_host::Access {
                taxi_waiting: self.taxi.busy() && !self.taxi.riding(),
                tram_driver: self.tram_service.active() && self.tram_service.driving(),
                other_busy: self.taxi.riding() || self.funicular.active() || self.boats.active()
                    || self.metro_trip.active() || self.menu_loading || startup_pending
                    || self.recovery.pending.is_some() || self.progress.health.dead()
                    || self.audio_settings.is_open() || self.first_person_settings.is_open()
                    || self.pause_menu.is_open() || self.transfer.is_open(),
                frozen: self.recovery.state.frozen,
                wasted: self.recovery.state.wasted_t,
                tram_passenger: self.tram_service.active() && !self.tram_service.driving(),
                bus: self.bus_service.active(),
                ferry: self.ferries.active(),
                deciding: self.police.inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide),
            };
            anyhow::ensure!(self.parking.live.as_deref().is_none_or(|r|r.owns(stream.index(),self.scene_epoch)),"contact parked actual map/epoch");
            let contact_physics=std::cell::RefCell::new(&mut self.physics);
            #[cfg(feature="rapier-physics")]
            let tram_rigid_contacts=native_r2_host::TramContactsCell(&contact_physics);
            #[cfg(feature="rapier-physics")]
            let sealed_placement=if self.options.rapier_r2 {Some(native_sealed_placement::Queries::new(&contact_physics,u64::from(self.scene_epoch))?)}else{None};
            #[cfg(feature="rapier-physics")]
            let contact_placement:&dyn native_mission_fetch::PlacementQueries=sealed_placement.as_ref().map_or(&tram_rigid_contacts as &dyn native_mission_fetch::PlacementQueries,|q|q);

            #[cfg(not(feature="rapier-physics"))] let default_placement=native_fire_jobs::Placement(&contact_physics);
            #[cfg(not(feature="rapier-physics"))] let contact_placement:&dyn native_mission_fetch::PlacementQueries=&default_placement;
            #[cfg(feature="rapier-physics")]
            let job_posts=native_mission_posts::Placement::new(contact_placement,&stream.cache,self.scene_epoch,|bounds,visit|{
                let physics=contact_physics.borrow();
                native_mission_posts::Street{
                    epoch:self.scene_epoch,stream,physics:&physics,lamps:&self.street_lamps,
                    source:self.parking.placement.as_ref().map(|p|p.source.as_ref())
                        .or_else(||self.street_lamp_source.as_ref().map(|s|s.placement.as_ref())),
                    signals:self.signal_head_placement.as_ref(),
                    stops:self.stop_placement.platforms(self.departures.prepared.as_ref(),&self.stop_waiting,self.tram_service.owner.as_ref())?,
                }.visit(bounds,visit)
            });
            #[cfg(feature="rapier-physics")]
            let contact_placement:&dyn native_mission_fetch::PlacementQueries=&job_posts;
            let figures = self.people_visuals.as_ref().map(|p|&p.assets.figures)
                .or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures));
            if !contacts_resume&&(!cycle_consumers || !receipt.updated)
                && let (Some(runtime),Some(projection),Some(crowd),Some(places),Some(figures)) = (
                self.missions.as_mut(), self.mission_progress.as_mut(), self.city_crowd.as_mut(),
                self.mission_places.as_ref(), figures,
            ) {
                let mission_body_busy=bodies.player_scripted()||bodies.game().paused;
                let job_offscreen=|p:[f64;2]|offscreen(p[0],p[1]);
                let (mut fire_jobs,retired_cars,retired_parked)=native_fire_jobs::borrow_complete(u64::from(self.scene_epoch),self.fire.fires.as_deref_mut(),self.fire.sources.as_deref_mut(),&contact_physics,&job_offscreen);
                native_mission_host::run_with_work(native_mission_host::Action::Update(dt),runtime,projection,native_mission_host::Frame {retired_parked,parked:self.parking.live.as_deref_mut(),retired:retired_cars,tram:mission_tram, fire:fire_jobs.as_mut().map(|j|j as &mut dyn native_mission_fire::FireJobs), placement:Some(contact_placement),
                    epoch:u64::from(self.scene_epoch), ground:&world, graph:&stream.navigation.walk,
                    crowd, bodies:&mut bodies, traffic, motion, model:&mvp.avatar, figures, renderer:Some(&gpu.renderer),
                    places, wardrobe, random:&mut random,
                    handoff_blocked:job_access.handoff_blocked(mission_body_busy),
                    busy:job_access.busy(mission_body_busy),
                    // JOBS.taxi has no minimum-standing requirement.
                    allowed:true,
                },&mut self.progress.wallet,native_mission_host::CourierResources {
                    carried:&mut self.carried_bag, ready:&mut carry_ready, mode:courier_mode,
                },native_mission_host::TourResources {sights:self.mission_sights.as_ref(),navigation:native_mission_host::FootNavigation { navigation:&stream.navigation, coverage:&stream.coverage }})?;
                self.ticket_notice.job(runtime.take_banner(), self.pause_menu.status().language);
                self.mission_updated=true;
            }
            if cycle_consumers {
                let crowd = self.city_crowd.as_mut().context("cycle Crowd absent")?;
                let contacts = self
                    .cycle_contacts
                    .as_mut()
                    .context("cycle effects absent")?;
                let ambient = self
                    .crowd_visuals
                    .as_ref()
                    .context("cycle civilian source absent")?;
                let collision=bridge
                    .collide_owned_with_parked_provider(
                        motion,
                        traffic,
                        &mut bodies,
                        &world,
                        Some((contacts,
                        &mut native_motion_bridge::cycles::Inputs {
                            crash:Some(&mut |hit,random|{
                                if let Some(particles)=self.fire.particles.as_deref_mut(){
                                    let hit=match hit {
                                        native_motion::Smash::Road{event,car,level,velocity_b,paint}=>{
                                            let key=native_fire_sources::source_key(event.a);
                                            let paint=paint.or_else(||(key==sop_core::fire::Key::Original).then_some(mvp.car_paint.as_str()));
                                            native_fire_particles::Hit{key,car:Some(car),paint,other_velocity:Some(velocity_b),
                                                point:event.contact.point,speed:event.contact.hit,metal:true,level}
                                        }
                                        native_motion::Smash::Rail{point,speed}=>native_fire_particles::Hit::rail(point,speed),
                                    };
                                    particles.hit(hit,centre,&world,random);
                                }
                            }),
                            crowd,
                            graph: &stream.navigation.walk,
                            wardrobe,
                            random: &mut random,
                            ready: &mut |p| ambient.ready_person(p) || cycle_ready,
                        })),
                        |input,host,traffic,motion,parked| {
                            if let (Some(runtime),Some(projection),Some(places),Some(figures)) = (
                                self.missions.as_mut(), self.mission_progress.as_mut(),self.mission_places.as_ref(),figures,
                            ) {
                                let mission_body_busy=host.player_scripted()||host.game().paused;
                                let job_offscreen=|p:[f64;2]|offscreen(p[0],p[1]);
                                let (mut fire_jobs,retired_cars,retired_parked)=native_fire_jobs::borrow_complete(u64::from(self.scene_epoch),self.fire.fires.as_deref_mut(),self.fire.sources.as_deref_mut(),&contact_physics,&job_offscreen);
                                native_mission_host::run_with_work(native_mission_host::Action::Update(dt),runtime,projection,native_mission_host::Frame {retired_parked,parked:parked.as_deref_mut(),retired:retired_cars,tram:mission_tram, fire:fire_jobs.as_mut().map(|j|j as &mut dyn native_mission_fire::FireJobs), placement:Some(contact_placement),
                                    epoch:u64::from(self.scene_epoch), ground:&world, graph:&stream.navigation.walk,
                                    crowd:input.crowd, bodies:host, traffic, motion, model:&mvp.avatar, figures, renderer:Some(&gpu.renderer),
                                    places, wardrobe, random:input.random,
                                    handoff_blocked:job_access.handoff_blocked(mission_body_busy),
                                    busy:job_access.busy(mission_body_busy),
                                    allowed:true,
                                },&mut self.progress.wallet,native_mission_host::CourierResources {
                                    carried:&mut self.carried_bag, ready:&mut carry_ready, mode:courier_mode,
                                },native_mission_host::TourResources {sights:self.mission_sights.as_ref(),navigation:native_mission_host::FootNavigation { navigation:&stream.navigation, coverage:&stream.coverage }}).map_err(|error| {
                                    tracing::error!(%error,"mission update before body contacts failed");
                                    native_motion_bridge::Error::BeforeContacts
                                })?;
                                self.ticket_notice.job(runtime.take_banner(), self.pause_menu.status().language);
                                self.mission_updated=true;
                            }
                            // Source shootStep follows bags and mission updates. The bridge
                            // skips this callback on continuation of a held contact.
                            if self.pistol.armed {
                                let game = host.game();
                                let allowed = !pistol_blocked && !game.boarding.active()
                                    && game.walker.down <= 0. && host.police.is_some()
                                    && !self.missions.as_ref().is_some_and(|m|m.dialog_active());
                                let held = self.keys.contains(&KeyCode::KeyF) || self.street_touch.shoot();
                                if self.pistol.step(dt, held, game.driving, allowed) {
                                    let fires = self.fire.fires.as_deref_mut()
                                        .ok_or(native_motion_bridge::Error::BeforeContacts)?;
                                    native_pistol::shoot(&mut self.pistol, host, traffic, motion,
                                        parked.as_deref_mut(), self.scene_epoch, &police_environment,
                                        self.tram_service.owner.as_ref(), self.player_air.owner.as_deref_mut(),
                                        fires, input.crowd, self.visibility_loss, &mut || (input.random)(),
                                        || { if let Some(sound) = &mut self.sound { sound.shot(0.,0.,0.,None); } },
                                        &mut self.statistics,
                                    ).map_err(|error| {
                                        tracing::error!(%error,"developer shot before body contacts failed");
                                        native_motion_bridge::Error::BeforeContacts
                                    })?;
                                }
                            }
                            #[cfg(feature="rapier-physics")]
                            if self.options.player_helicopters {native_player_air_main::contacts(&mut self.player_air,&mut contact_physics.borrow_mut(),host,(traffic,parked.as_deref().map(|p|p as &dyn native_motion::RestingBodies)),motion,&world,(self.scene_epoch,at)).map_err(|error|{tracing::error!(%error,"actual aircraft contact phase");native_motion_bridge::Error::BeforeContacts})?;}
                            Ok(())
                        },
                        |input,host,traffic,motion,event|{
                            use native_motion_bridge::SourceContact;
                            let notice = match event {
                                SourceContact::Road(pair) => {
                                    // main.ts apply only in the non-traffic branch.
                                    // A released/shunted agent has its own effects.
                                    if pair.phase == native_motion::PairPhase::Resolved
                                        && !pair.traffic && !pair.shunted && pair.hit > 6.
                                        && (host.controls(pair.a) || host.controls(pair.b))
                                    {
                                        self.camera_shake=(self.camera_shake+pair.hit*0.04).min(1.2);
                                        self.haptics.crash(pair.hit,self.audio_preferences.haptics(),&mut self.pad_device);
                                    }
                                    if pair.phase == native_motion::PairPhase::Released
                                        && !matches!(pair.a, native_motion::Key::City(id)
                                            if host.police.as_deref().is_some_and(|p| p.vehicle(id).is_some()))
                                    {
                                        self.wrecked += 1;
                                    }
                                    pair
                                }
                                SourceContact::RiddenTramRelease(at) => {
                                    self.wrecked += 1;
                                        if let Some(police) = host.police.as_deref_mut() {
                                            let input = input.ok_or(native_motion_bridge::Error::BeforeContacts)?;
                                            police.crime(sop_core::police::Crime::Wreck,at,None,&police_environment,
                                                traffic,motion,input.crowd,&stream.navigation,&stream.coverage,
                                                self.visibility_loss,&mut ||(input.random)())
                                                .map_err(|error|{tracing::error!(?error,"driven tram release");native_motion_bridge::Error::BeforeContacts})?;
                                        }
                                    return Ok(());
                                }
                            };
                            if host.police.is_some(){
                                let input=input.ok_or(native_motion_bridge::Error::BeforeContacts)?;
                                native_police::PairInput{environment:&police_environment,navigation:&stream.navigation,coverage:&stream.coverage,crowd:input.crowd,random:input.random,dim:self.visibility_loss}
                                    .apply(host,traffic,motion,notice).map_err(|error|{tracing::error!(?error,"actual police pair callback");native_motion_bridge::Error::BeforeContacts})?;
                            }
                            Ok(())
                        },
                        self.tram_service.owner.as_ref().map(|t|{
                            let frame=t.contact_frame();
                            #[cfg(feature="rapier-physics")]
                            let frame=if self.options.rapier_r2{frame.with_rigid(&tram_rigid_contacts)}else{frame};
                            frame
                        }),
                        &mut self.parking.live,
                        |p|p.as_deref().map(|r|r as &dyn native_motion::RestingBodies),
                    )
                    ;
                if matches!(collision,Err(native_motion_bridge::Error::Held)){
                    let scope=contacts.held_scope().context("actual held rider linear scope")?;
                    self.contact_prefix=Some(native_city_continuation::ContactPrefix{frame:native_city_continuation::ContactFrame{epoch:self.scene_epoch,dt,scope,at,camera,centre,radius,receipt,initialized},population,source_frame:source_frame.take()});
                    self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Contacts});
                    #[cfg(feature="rapier-physics")]
                    self.physics.r2_consumer_wait(Some("actual_contact_source_readiness"));
                    self.streaming.as_mut().context("actual held navigation")?.navigation.hold_city(scope)?;
                    return Ok(());
                }
                collision.map_err(|e|anyhow::anyhow!("native cycle contacts: {e:?}"))?;
                if contacts_resume{self.city_continuation=None;}
                if receipt.updated
                    && let Some(view) = &mut self.cycle_visuals
                {
                    for event in contacts.events() {
                        view.transfer_ejected(event.car, event.person)?;
                    }
                }
            } else {
                #[cfg(feature="rapier-physics")]
                if self.options.player_helicopters {native_player_air_main::contacts(&mut self.player_air,&mut contact_physics.borrow_mut(),&mut bodies,(traffic,self.parking.live.as_deref().map(|p|p as &dyn native_motion::RestingBodies)),motion,&world,(self.scene_epoch,at))?;}
                bridge
                    .collide_owned_without_cycles_with_parked(motion, traffic, &mut bodies, &world, self.parking.live.as_deref().map(|r|r as &dyn native_motion::RestingBodies))
                    .map_err(|e| anyhow::anyhow!("native city contacts: {e:?}"))?;
            }
            #[cfg(feature="rapier-physics")]
            if receipt.updated&&self.options.rapier_r2{native_r2_host::tram_shoves(&mut self.physics,self.tram_service.owner.as_ref(),motion,&mut bodies,traffic)?;}
            if receipt.updated&&let Some(frame)=self.funicular.contact_frame(){
                let sequence=if self.options.rapier_r2{
                    #[cfg(feature="rapier-physics")]
                    {self.physics.r2_contacts_stamp()?.1}
                    #[cfg(not(feature="rapier-physics"))]
                    {unreachable!("validated Rapier feature")}
                }else{traffic.step_sequence()};
                #[cfg(feature="rapier-physics")]
                let solved=self.physics.r2_contacts().filter_map(|c|{if let native_physics::actors::Key::Funicular(key)=c.key{Some(native_motion::funicular::Solved{epoch:key.epoch(),sequence,source:c.source.map_or(native_motion::Key::Foreground,native_motion::Key::City),car:key.car(),hit:c.closing_speed,point:[c.point[0],-c.point[2]]})}else{None}});
                #[cfg(not(feature="rapier-physics"))]
                let solved=std::iter::empty();

                let hit=motion.collide_funicular(&mut bodies,&mut native_motion_bridge::Access(traffic,self.parking.live.as_deref().map(|r|r as &dyn native_motion::RestingBodies)),&world,frame,sequence,solved,|point,speed|{
                    if let Some(particles)=self.fire.particles.as_deref_mut(){
                        particles.hit(native_fire_particles::Hit::rail(point,speed),centre,&world,&mut random);
                    }
                }).map_err(|e|anyhow::anyhow!("actual funicular car contacts: {e:?}"))?;
                if hit.controlled_hit>6.{self.camera_shake=(self.camera_shake+hit.controlled_hit*0.04).min(1.2);self.haptics.crash(hit.controlled_hit,self.audio_preferences.haptics(),&mut self.pad_device);}
            }
            if receipt.updated{for hit in motion.tram_events(){
                if hit.contact.hit==0. {continue;} // stationary shove carries no crash
                if hit.controlled&&hit.contact.hit>6.{self.camera_shake=(self.camera_shake+hit.contact.hit*0.04).min(1.2);self.haptics.crash(hit.contact.hit,self.audio_preferences.haptics(),&mut self.pad_device);}
                if let Some(sound)=&mut self.sound{let l=native_player_air_main::listener(&self.player_air,bodies.game(),self.camera,foreground_key);let car=match hit.car{native_motion::Key::Foreground=>hatch_key,native_motion::Key::City(id)=>id.encoded()};sound.crash(audio::CrashInput{a:car,b:None,speed:hit.contact.hit,kind:audio::CrashKind::Tram,x:hit.contact.point[0],y:hit.contact.point[1],mass:hit.mass},audio::CrashListener{x:l.x,y:l.y,occupied:l.occupied.map(|c|c.key),right:l.right});}
            }}
            if receipt.updated {
                let contact_sequence=traffic.step_sequence();
                #[cfg(feature="rapier-physics")]
                let contact_sequence=if self.options.rapier_r2{self.physics.r2_contacts_stamp()?.1}else{contact_sequence};
                self.contact_audio.consume_contacts(
                    sop_app::sound::EventStamp {
                        epoch: u64::from(self.scene_epoch),
                        sequence: contact_sequence,
                    },
                    motion.events(),
                    hatch_key,
                    native_player_air_main::listener(&self.player_air,bodies.game(), self.camera, foreground_key),
                    self.sound.as_mut(),
                );
            }
        }
        // Crash listeners observe the mounted actor above. Only now publish the
        // source throw transition, returning that same body to the loose owner.
        let thrown=if !fires_resume&&!population_resume&&self.player_vehicle.contact_throw_required(&self.game) {
            let outcome = self
                .player_vehicle
                .quick_exit(
                    &mut self.game,
                    motion,
                    &world,
                    native_player_vehicle::ExitCause::ContactThrow,
                )
                .map_err(|e| anyhow::anyhow!("cycle contact throw: {e:?}"))?;
            native_shared_bikes_host::left(&mut self.shared_bikes,&mut self.ticket_notice,outcome.vehicle,motion,self.progress.clock.t,self.pause_menu.status().language,&mut self.progress.wallet)?;
            Some(outcome)
        }else{None};
        let arrest_active=self.police.active();
        let mut random = || self.random.draw();
        let mut base_bodies=self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context());
        let mut bodies=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?.with_fire(self.fire.owner.as_deref_mut())?.with_refuse(refuse_people.as_mut().map(|p|p as &mut dyn native_person_contacts::ExternalPeople))?;
        let mut left_car=false;
        let mut hurt_player = |notice:&mut native_ticket_notice::TicketNotice,points:f64,
            bodies:&mut native_police::Bodies<'_,native_player_vehicle::Bodies<'_>>,
            crowd:Option<&mut native_crowd::NativeCrowd>,traffic:&mut native_traffic::NativeTraffic,
            motion:&mut native_motion::NativeMotion,physics:&mut native_physics_main::State,
            inspector:Option<&mut native_police::inspector::Inspector>,missions:Option<&mut native_mission_runtime::NativeMissionRuntime>,
            parked:Option<&mut native_parking_registry::Registry>, fires:Option<&mut native_fires::State>,
            sources:Option<&mut native_fire_sources::Sources>,draw:&mut dyn FnMut()->f64|->Result<()> {
            let mission=missions.as_ref().is_some_and(|m|m.snapshot().state!=sop_core::taxi_mission::State::Idle);
            let mut crowd=crowd;
            let mut missions=missions;
            let (mut parked,mut fires,mut sources)=(parked,fires,sources);
            native_foot_injury::contact(native_foot_injury::Contact{
                recovery:&mut self.recovery,health:&mut self.progress.health,bodies,inspector,
                wasted_seen:&mut self.police.wasted_seen,mission,arrest:arrest_active,
            },points,draw,|action,bodies,draw|{
                if matches!(action,sop_app::recovery::Action::ShowWastedBanner) {
                    notice.wasted(self.pause_menu.status().language);
                    return Ok(());
                }
                if matches!(action,sop_app::recovery::Action::ExitCar) {
                    bodies.base.arrest_cancel(motion,None).map_err(|e|anyhow::anyhow!("recovery boarding cancel {e:?}"))?;
                    let receipt=bodies.base.arrest_leave(motion,&world,None,None).map_err(|e|anyhow::anyhow!("recovery car exit {e:?}"))?;
                    if let native_motion::Key::City(id)=receipt.key {
                        native_shared_bikes_host::left(&mut self.shared_bikes,notice,id,motion,self.progress.clock.t,self.pause_menu.status().language,&mut self.progress.wallet)?;
                    }
                    sources.as_deref_mut().context("driver recovery fire sources")?.player_left(receipt.key)?;
                    left_car=true;
                    return Ok(());
                }
                let figures=self.people_visuals.as_ref().map(|p|&p.assets.figures)
                    .or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures)).context("contact mission figures")?;
                let physics=std::cell::RefCell::new(&mut *physics);
                let job_offscreen=|p:[f64;2]|offscreen(p[0],p[1]);
                let (mut jobs,retired,retired_parked)=native_fire_jobs::borrow_complete(u64::from(self.scene_epoch),
                    fires.as_deref_mut(),sources.as_deref_mut(),&physics,&job_offscreen);
                let mode=native_mission_carry::mode(bodies.game());
                let frame=native_mission_host::Frame {
                    epoch:u64::from(self.scene_epoch),ground:&world,graph:&stream.navigation.walk,
                    crowd:crowd.as_deref_mut().context("contact mission crowd")?,bodies,traffic,motion,
                    model:&mvp.avatar,figures,renderer:Some(&gpu.renderer),
                    places:self.mission_places.as_ref().context("contact mission places")?,
                    wardrobe,random:draw,busy:false,handoff_blocked:false,allowed:true,
                    parked:parked.as_deref_mut(),retired,retired_parked,
                    tram:self.tram_service.mission(self.scene_epoch)?,placement:None,
                    fire:jobs.as_mut().map(|j|j as &mut dyn native_mission_fire::FireJobs),
                };
                native_mission_host::run_with_work(native_mission_host::Action::Interrupted(true),
                    missions.as_deref_mut().context("contact mission")?,
                    self.mission_progress.as_mut().context("contact mission progress")?,frame,&mut self.progress.wallet,
                    native_mission_host::CourierResources{carried:&mut self.carried_bag,ready:&mut carry_ready,mode},
                    native_mission_host::TourResources{sights:self.mission_sights.as_ref(),navigation:native_mission_host::FootNavigation{
                        navigation:&stream.navigation,coverage:&stream.coverage}})?;
                Ok(())
            })
        };
        if let Some(outcome)=thrown{
            self.statistics.exited(&outcome);
            if outcome.hurt_points>0. {
                hurt_player(&mut self.ticket_notice,outcome.hurt_points,&mut bodies,self.city_crowd.as_mut(),traffic,motion,&mut self.physics,self.police.inspector.as_mut(),self.missions.as_mut(),self.parking.live.as_deref_mut(),self.fire.fires.as_deref_mut(),self.fire.sources.as_deref_mut(),&mut random)?;
            }
            self.camera_shake = self.camera_shake.max(outcome.shake);
            outcome.after_hurt(bodies.game_mut());
            self.controlled_appearance = None;
            self.foreground_bodies = None;
        }
        #[cfg(feature="rapier-physics")]
        if !fires_resume&&!population_resume&&self.options.rapier_r2 {
            let stamp=self.physics.r2_contacts_stamp()?;
            if self.r2_person_stamp!=Some(stamp){
                let impact=native_r2_host::person_contacts(&self.physics,self.city_crowd.as_mut(),Some(traffic),bodies.game_mut(),&mut random)?;
                self.r2_person_stamp=Some(stamp);
                if let Some(hit)=impact{
                    let hurt=hit.damage();
                    hurt_player(&mut self.ticket_notice,hurt,&mut bodies,self.city_crowd.as_mut(),traffic,motion,&mut self.physics,self.police.inspector.as_mut(),self.missions.as_mut(),self.parking.live.as_deref_mut(),self.fire.fires.as_deref_mut(),self.fire.sources.as_deref_mut(),&mut random)?;
                    self.camera_shake=self.camera_shake.max(0.6);
                    native_audio::person_crash(hit.crash(),self.scene_epoch,hatch_key,
                        native_player_air_main::listener(&self.player_air,bodies.game(),self.camera,foreground_key),
                        self.sound.as_mut(),&mut self.person_crashes,&mut self.last_person_crash);
                }
            }
        }
        drop(subphase);
        if !fires_resume&&!population_resume&&let Some((crowd, contacts)) = self.city_crowd.as_mut().zip(self.person_contacts.as_mut())
        {
            contacts.set_bus_passenger(self.bus_service.owner.as_ref().and_then(|o|o.ride.vehicle));
            contacts.set_funicular_passenger(self.funicular.passenger().or_else(||self.ferries.passenger()).or_else(||self.boats.passenger()).or_else(||self.player_air.passenger()),self.scene_epoch)?;
            contacts.set_funicular_frame(self.funicular.contact_frame(),self.scene_epoch)?;
            let mut person_owner=native_police::ContactOwner{inspector:self.police.inspector.as_mut(),bodies:&mut bodies,environment:&police_environment,traffic,navigation:&stream.navigation,coverage:&stream.coverage,dim:self.visibility_loss};
            let _contacts_phase=native_cpu_phase("person_contacts");
            contacts.step_owner_with_trams(
                crowd,
                &mut person_owner,
                traffic,
                motion,
                &world,
                dt,
                receipt.updated && initialized,
                &mut random,
                self.tram_service.owner.as_ref().map(|t|t.contact_frame()),
            )?;
            #[cfg(feature="rapier-physics")]
            if self.options.rapier_r2 {native_r2_police::effects(&self.physics,&mut person_owner,contacts,crowd,motion,&world,&mut random)?;}
            for event in contacts.events() {
                match *event {
                    native_person_contacts::Event::PlayerHurt { points } => {
                        hurt_player(&mut self.ticket_notice,points,&mut bodies,Some(crowd),traffic,motion,&mut self.physics,self.police.inspector.as_mut(),self.missions.as_mut(),self.parking.live.as_deref_mut(),self.fire.fires.as_deref_mut(),self.fire.sources.as_deref_mut(),&mut random)?;
                    }
                    native_person_contacts::Event::Shake { amount } => self.camera_shake = amount,
                    crash @ native_person_contacts::Event::PersonCrash { .. } =>
                        native_audio::person_crash(crash,self.scene_epoch,hatch_key,
                            native_player_air_main::listener(&self.player_air,bodies.game(),self.camera,foreground_key),
                            self.sound.as_mut(),&mut self.person_crashes,&mut self.last_person_crash),
                }
            }
            crowd.refresh(&world)?;
        }
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2 && initialized && receipt.updated && self.audio_events.loose_pending() {
            let eye=self.camera.map(|c|self.street_lamps.city_view(self.scene_epoch,c,0.).0);
            native_r2_host::finish_loose(&mut self.physics,&mut self.audio_events,self.sound.as_mut(),
                self.fire.particles.as_deref_mut(),listener,eye,&world,&mut random)?;
        }
        let subphase = crate::native_cpu_phase("city_fires");
        // Source Fires follows the actual contacts and precedes Scene's final
        // acknowledgement. A held chosen birth retains THIS Population token;
        // resume cannot run another Game/Scene/Traffic/Crowd/contact prefix.
        if fires_in_prefix&&initialized&&dt>0.&&(self.options.fire_brigade||self.options.player_helicopters) {
            let (Some(fires),Some(sources),Some(particles),Some(crowd))=(&mut self.fire.fires,&mut self.fire.sources,&mut self.fire.particles,&mut self.city_crowd)else{anyhow::bail!("Fire actual late owners absent");};
            sources.ensure_live_room(traffic.police_ids())?;fires.prepare_source_union(traffic.police_ids())?;
            let frame = source_frame.as_ref().context("Fires actual retained Source frame")?;
            let stamp = motion.completed_source_frame(frame, self.scene_epoch)
                .map_err(|e| anyhow::anyhow!("Fires completed Source frame: {e:?}"))?;
            let controlled=bodies.controlled_key();let player=bodies.game().driving;
            if player&&!fires_resume{
                for e in motion.events(){
                    let other=if e.a==controlled&&(e.detached.is_some()||e.contact.hit>8.&&!e.kinematic_b){Some(e.b)}
                        else if e.b==controlled&&e.contact.hit>8.&&!e.kinematic_a{Some(e.a)}else{None};
                    if let Some(other)=other{fires.blame(native_fire_sources::source_key(other))?;}
                }
            }
            sources.collect_with_parked(self.scene_epoch,stamp,native_fire_sources::Phase::Fires,&bodies,traffic,motion,
                |key| key == controlled && player || bodies.service_driven(key),
                |key|self.missions.as_ref().is_some_and(|m|m.owns_fetch_car(key)),self.parking.live.as_deref())?;
            let fire_environment=native_fire_main::Environment{world:&world,stream,renderer:Some(&gpu.renderer),assets:self.fire.assets.as_deref(),centre,radius,signals:self.signal_head_placement.as_ref(),clock:self.progress.clock.t,waits:&self.fire.waits,population:1024};
            let mut ready_picture=|p:&sop_core::crowd::Person|self.crowd_visuals.as_ref().is_some_and(|v|v.ready_person(p))||cycle_ready&&(self.cycle_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look))||self.people_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look)));
            let fire_passenger=self.player_air.active()||self.tram_service.active()||self.bus_service.active()||self.taxi.riding()||self.funicular.active()||self.ferries.active()||self.boats.active();
            let mut complete=if fires_resume&&fires.finished(stamp){true}else{loop{
                let mut events=native_fire_callbacks::Events{statistics:&mut self.statistics,notice:&mut self.ticket_notice,lang:self.pause_menu.status().language,missions:self.missions.as_ref(),parked:self.parking.live.as_deref_mut(),player_air:self.player_air.owner.as_deref_mut(),epoch:self.scene_epoch,stamp,bodies:&mut bodies,sources,traffic,motion,crowd,inspector:self.police.inspector.as_mut(),environment:&police_environment,fire_environment:&fire_environment,navigation:&stream.navigation,coverage:&stream.coverage,dim:self.visibility_loss,physics:&mut self.physics,particles,birth:&mut self.fire.birth,wardrobe,ready_picture:&mut ready_picture,shake:&mut self.camera_shake,riding:fire_passenger,sound:self.sound.as_mut(),ear:listener.right,haptics:Some(native_gamepad::BlastSink::new(&mut self.haptics,&mut self.pad_device,self.audio_preferences.haptics()))};
                if fires.update(self.scene_epoch,stamp,dt,centre,radius+40.,&mut events,&mut random)? { break true; }
                let Some(points)=fires.take_injury(self.scene_epoch,stamp)? else {break false;};
                hurt_player(&mut self.ticket_notice,points,&mut bodies,Some(crowd),traffic,motion,&mut self.physics,self.police.inspector.as_mut(),
                    self.missions.as_mut(),self.parking.live.as_deref_mut(),Some(fires),Some(sources),&mut random)?;
            }};
            if left_car {self.controlled_appearance=None;self.foreground_bodies=None;}
            if complete&&self.bus_service.active(){
                let figures=self.people_visuals.as_ref().map(|p|&p.assets.figures).or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures)).context("late bus actual Source figures")?;
                complete=native_bus_main::late_fire_alight(&mut self.bus_service,&mut bodies,traffic,motion,&world,&mut self.police.inspector,&police_environment,&fire_environment,crowd,&mvp.avatar,figures,wardrobe,u64::from(self.scene_epoch),self.visibility_loss,&mut random,&mut self.progress.wallet,&mut self.native_follow,&mut self.eye_camera)?;
                if complete&&!self.bus_service.active(){self.ticket_notice.bus_lost(self.pause_menu.status().language);}
            }
            if !complete {
                let scope=if let Some(f)=contact_frame{f.scope}else{
                    #[cfg(feature="rapier-physics")]{self.physics.r2_contacts_stamp()?}
                    #[cfg(not(feature="rapier-physics"))]{(u64::from(self.scene_epoch),stamp)}
                };
                self.contact_prefix=Some(native_city_continuation::ContactPrefix{frame:native_city_continuation::ContactFrame{epoch:self.scene_epoch,dt,scope,at,camera,centre,radius,receipt,initialized},population,source_frame:source_frame.take()});
                self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Fires});
                #[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some("actual_fire_late_source_birth"));
                self.streaming.as_mut().context("Fire actual held navigation")?.navigation.hold_city(scope)?;
                return Ok(());
            }
            if fires_resume{self.city_continuation=None;}
        }
        drop(subphase);
        let _subphase = crate::native_cpu_phase("city_population");
        // Actual correction is complete; props publish BEFORE the deferred
        // Source life/refill tail. The caller fallback is once-only for early exits.
        if !population_resume{
            #[cfg(feature="rapier-physics")]
            if bodies.body(native_motion::Key::Foreground).is_none()&&let Some(anchor)=self.player_air.anchor(){self.physics.finish_r2_anchor(u64::from(self.scene_epoch),native_physics_main::DT,anchor)?;}
            else{native_physics_host::finish_owned(&mut self.physics,u64::from(self.scene_epoch),&bodies,&world)?;}
            #[cfg(not(feature="rapier-physics"))]
            native_physics_host::finish_owned(&mut self.physics,u64::from(self.scene_epoch),&bodies,&world)?;
        }
        if let Some(population)=population {
            let (pending,original_boundary) = {
            let protected=if traffic.initialized()&&traffic.fault().is_none()&&motion.fatal().is_none(){
                traffic.mounted_riders().checked_add(motion.mounted_riders()).ok_or(native_shared_bikes::Error::Limit)
                    .and_then(|mounted|self.city_crowd.as_ref().map_or(Ok(mounted),|crowd|crowd.primary_actor_protection(traffic.police_ids(),mounted).map_err(native_shared_bikes::Error::Graph)))
            }else{Err(native_shared_bikes::Error::Unready)};
            let mut random=||self.random.draw();
            let mut query=||stream.navigation.traffic_edges(&stream.coverage,at,&mut self.city_nearby);
            let mut share=||native_country::traffic(stream,at);
            let mut post_frame=native_traffic::Frame {game:bodies.game(),dt,clock:self.progress.clock.t,
                density:native_traffic::Density{graphics:if self.options.traffic{self.population_quality.traffic}else{0.},country:1.,quiet:false},
                edges:native_traffic::Candidates::City(&mut query,&mut share,bodies.player_air().map(|(_,point)|point)),offscreen:&mut offscreen,
                profile:native_traffic::Profile::NativeKnownActors};
            let admission=native_traffic::VehicleAdmission{wardrobe,spare_ejections:self.city_crowd.as_mut().map_or(0,|c|c.shared_rider_admission(self.options.stop_waiting||self.options.trams,self.options.buses||self.options.trams,traffic.mounted_riders()+motion.mounted_riders()))};
            let life_physics=std::cell::RefCell::new(&mut self.physics);
            let life_parking=std::cell::RefCell::new(&mut self.parking);
            let life_sources=std::cell::RefCell::new((&mut self.fire.sources,&mut self.fire.fires));
            #[cfg(feature="rapier-physics")]
            let physical=if self.options.rapier_r2{Some(life_physics.borrow().r2_contacts_stamp()?)}else{None};
            #[cfg(not(feature="rapier-physics"))]
            let physical=None;
            let mut original_retirement=None;
            let on_city_life=|life:&native_traffic::CityLife,random:&mut dyn FnMut()->f64,motion:&mut native_motion::NativeMotion,actual:&mut native_traffic::NativeTraffic,bridge:&mut native_motion_bridge::NativeMotionBridge|{
                    {
                        let mut parking=life_parking.borrow_mut();
                        let mut storage=life_sources.borrow_mut();let (sources,fires)=&mut *storage;
                        let mut prepare_original=||bodies.base.prepare_source_original_retirement(u64::from(self.scene_epoch));
                        let mut life_offscreen=|x:f64,y:f64|(x-centre[0]).hypot(y-centre[1])>radius;
                        let result=native_loose_life::run(life,stream.index(),&stream.cache,self.scene_epoch,physical,&life_physics,&bodies,actual,motion,bridge,
                            parking.live.as_deref_mut(),self.shared_bikes.as_deref_mut(),sources.as_deref_mut(),fires.as_deref_mut(),self.missions.as_ref(),
                            |key|bodies.references_source_car(match key{sop_core::fire::Key::Original=>native_motion::Key::Foreground,sop_core::fire::Key::City(id)=>native_motion::Key::City(id)}),&mut life_offscreen,&mut prepare_original)
                            .map_err(|error|{tracing::error!(%error,"Source loose-car maintenance");sop_core::network::NetworkError::Invalid("actual Source loose-car maintenance")})?;
                        if let Some(proof)=result{original_retirement=Some(proof);return Ok(false);}
                    }
                    if let Some(crowd)=self.city_crowd.as_mut() && crowd.source_population_enabled(){
                        let field=self.source_crowd.field.as_ref().ok_or(sop_core::network::NetworkError::Invalid("actual Source Footfall absent"))?;
                        if crowd.street_cycles.pass.is_none() && !native_crowd_main::scatter(crowd,stream,mvp,field,at,centre,radius,true,wardrobe,random).map_err(|e|{tracing::error!(%e,"Source scatter life");sop_core::network::NetworkError::Invalid("actual Source scatter life")})?{return Ok(false);}
                        let mut loose = [None;2];
                        for (slot,key) in bodies.keys().into_iter().enumerate() {
                            if let Some(key)=key {
                                loose[slot]=Some(bodies.body(key).ok_or(sop_core::network::NetworkError::Invalid("street cycle loose peer"))?.car);
                            }
                        }
                        let ready=self.cycle_visuals.is_some() && native_cycle_view::Ready::from_renderer(&gpu.renderer).basic();
                        if !native_crowd_main::street_cycles::advance(crowd,actual,motion,stream,&world,loose,life_parking.borrow().live.as_deref(),Some(life.sequence()),
                            at,centre,radius,ready,random,&mut|b|world.source_crowd_region_ready(b))? { return Ok(false); }
                    }
                    if let Some(book)=self.shared_bikes.as_mut(){
                        let source=self.cycle_visuals.as_ref().ok_or(sop_core::network::NetworkError::Invalid("actual bike source absent"))?;
                        let mut pictures=native_shared_bikes_ready::Pictures{renderer:Some(&gpu.renderer),assets:&source.assets,model:&mvp.avatar};
                        let before=book.event_sequence();
                        let result=book.on_city_life(life,&mvp.world.index,&stream.navigation,&stream.coverage,&world,&bodies,motion,&mut self.progress.wallet,random,protected,&mut pictures);
                        if book.event_sequence()!=before{self.ticket_notice.bike_events(book,self.pause_menu.status().language).map_err(|_|sop_core::network::NetworkError::Invalid("actual bike notice receipt"))?;}
                        result.map_err(|error|{tracing::error!(%error,"shared-bike maintenance failed");sop_core::network::NetworkError::Invalid("actual shared-bike maintenance")})?;
                    }Ok(true)
                };

            let mut retired=|vehicle:sop_core::traffic::CityVehicle|{
                let mut storage=life_sources.borrow_mut();let (sources,fires)=&mut *storage;
                let key=sop_core::fire::Key::City(vehicle.id());
                let referenced=bodies.references_source_car(native_motion::Key::City(vehicle.id()))||self.missions.as_ref().is_some_and(|m|m.references_source_car(native_motion::Key::City(vehicle.id())));
                if let Some(sources)=sources.as_deref_mut(){let driven=sources.driven(key);sources.retire_source(vehicle,fires.as_deref_mut(),referenced,driven)}
                else{if referenced{return Err(sop_core::network::NetworkError::Invalid("Source semantic retirement owner absent"));}drop(vehicle);Ok(())}
            };
            let platforms=self.stop_placement.platforms(self.departures.prepared.as_ref(),&self.stop_waiting,self.tram_service.owner.as_ref())?;
            let mut pavement=|life:&native_traffic::CityLife,rng:&mut dyn FnMut()->f64,motion:&mut native_motion::NativeMotion,actual:&mut sop_core::traffic::Traffic,available:usize,bridge:&mut native_motion_bridge::NativeMotionBridge|{
                let physics=life_physics.borrow();
                let context=native_parking_context::DepartureContext{loose_original:bodies.body(native_motion::Key::Foreground).filter(|_|!(bodies.game().driving&&bodies.controlled_key()==native_motion::Key::Foreground)).map(|b|b.car),epoch:self.scene_epoch,stream,ground:&world,lamps:&self.street_lamps,signals:self.signal_head_placement.as_ref(),physics:&physics,stops:platforms};
                life_parking.borrow_mut().on_pavement_life(life,actual,motion,bridge,graph,&world,at,available,rng,&mut|x,y|(x-centre[0]).hypot(y-centre[1])<=radius,&context)
                    .map_err(|error|{tracing::error!(%error,"actual pavement departure");sop_core::network::NetworkError::Invalid("actual pavement departure")})
            };
            let pending=if let Some(bus)=&mut self.bus_service.owner {
                bus.preflight_refill(&stream.navigation,&stream.coverage,at)?;
                let mut refill = |t: &mut sop_core::traffic::Traffic, rng: &mut dyn FnMut()->f64,
                    avoid: &mut dyn FnMut(f64,f64)->bool, protected: usize,
                    phase: Option<(&native_traffic::CityLife, [f64; 2])>| {
                    let result = if let Some((life, centre)) = phase {
                        let stops = if bodies.game().driving || self.player_air.active() { None }
                            else { self.departures.prepared.as_ref().map(|p| &p.stops) };
                        bus.dispatch(life, centre, stops,
                            t, &stream.navigation, &stream.coverage, &world, &gpu.renderer, rng, avoid, protected)
                    } else {
                        bus.refill(t, &stream.navigation, &stream.coverage, &world, &gpu.renderer,
                            at, rng, avoid, protected)
                    };
                    result.map_err(|error| {
                        tracing::error!(%error, "actual source bus dispatch");
                        sop_core::network::NetworkError::Invalid("actual source bus dispatch failed")
                    })
                };
                bridge.finish_population_polling(traffic,motion,population,graph,&world,&mut post_frame,&mut random,admission,&mut vehicle_ready,on_city_life,Some(&mut refill),&mut retired,&mut pavement)
            }else{bridge.finish_population_polling(traffic,motion,population,graph,&world,&mut post_frame,&mut random,admission,&mut vehicle_ready,on_city_life,None,&mut retired,&mut pavement)}.map_err(|e|anyhow::anyhow!("deferred city population: {e:?}"))?;
            let original_boundary=original_retirement.is_some();
            if let Some((proof,removal))=original_retirement{
                match bodies.base.source_original_retirement_current(u64::from(self.scene_epoch),&proof){
                    Ok(())=>{
                        native_loose_life::retire_scene(&life_physics,physical,None)?;
                        let proof=bodies.base.retire_source_original(u64::from(self.scene_epoch),&mut Some(proof)).map_err(|e|anyhow::anyhow!("Source Original splice: {e:?}"))?;
                        traffic.mark_source_original_retired(u64::from(self.scene_epoch),&proof,removal)?;
                    }
                    Err(native_player_vehicle::Error::InvalidGame)=>{}
                    Err(e)=>anyhow::bail!("Source Original current owner: {e:?}"),
                }
            }
            (pending,original_boundary)
            };
            if let Some(population)=pending {
                let scope=if let Some(f)=contact_frame{f.scope}else{
                    #[cfg(feature="rapier-physics")]{self.physics.r2_contacts_stamp()?}
                    #[cfg(not(feature="rapier-physics"))]{(u64::from(self.scene_epoch),traffic.step_sequence())}
                };
                self.contact_prefix=Some(native_city_continuation::ContactPrefix{frame:native_city_continuation::ContactFrame{epoch:self.scene_epoch,dt,scope,at,camera,centre,radius,receipt,initialized},population:Some(population),source_frame:source_frame.take()});
                self.city_continuation=Some(native_city_continuation::CityContinuation{epoch:self.scene_epoch,dt,phase:native_city_continuation::Phase::Population});
                #[cfg(feature="rapier-physics")]self.physics.r2_consumer_wait(Some(if original_boundary{"actual_source_loose_original_retirement"}else{"actual_source_crowd_place"}));
                if original_boundary&&bodies.body(native_motion::Key::Foreground).is_none(){self.gpu.as_mut().context("Source retired Original picture owner")?.renderer.original_hatch_visible(false);}
                self.streaming.as_mut().context("Source population navigation")?.navigation.hold_city(scope)?;
                return Ok(());
            }
            #[cfg(not(feature="rapier-physics"))]let _=original_boundary;
            if population_resume{self.city_continuation=None;}

        }
        // A missing picture is retried by stage_picture on refresh. The
        // population and contact phases above have already completed.
        bridge.publish_city_picture(motion, traffic, &mut bodies, &world, self.cycle_contacts.as_mut())
            .map_err(|e| anyhow::anyhow!("native city presentation: {e:?}"))?;
        if let Some((view, crowd)) = self.crowd_visuals.as_mut().zip(self.city_crowd.as_ref()) {
            let umbrella=native_umbrellas::rig_target(crowd,view,self.progress.weather.conditions().rain,&self.weather.borrow(),bodies.game().view!=View::Overhead)?;
            view.update_with_umbrella(crowd, camera, dt,umbrella)?;
        }
        native_inspector_main::picture(self.crowd_visuals.as_mut(),self.police.inspector.as_ref(),Some(camera),dt,bodies.game().view!=View::Overhead,bodies.game().view!=View::Overhead)?;
        Ok(())
    }
    // Source only enables automatic captures after the ordinary start
    // screen. A --go session may still make explicit manual saves.
    fn autosave_enabled(&self) -> bool {
        self.saves.enabled() && !self.options.go
    }
    fn request_save(&mut self, slot: Option<String>) -> Result<()> {
        self.request_save_for_menu(slot, None)
    }
    fn request_save_for_menu(&mut self, slot: Option<String>, menu: Option<native_live_new_game::Stamp>) -> Result<()> {
        anyhow::ensure!(!self.player_air.active(),"Get out of the helicopter before saving");
        anyhow::ensure!(!self.player_air.pending(),"aircraft Source phase is preparing");
        anyhow::ensure!(!self.profile_frame_pending(),"city Source phase is preparing");
        anyhow::ensure!(
            !self.transfer.busy() && !self.transfer.is_open(),
            "save transfer is pending"
        );
        anyhow::ensure!(!self.menu_loading, "saved game is restoring");
        anyhow::ensure!(self.saved_io.is_none(), "saved games operation is busy");
        anyhow::ensure!(
            self.save_settled(),
            "cannot save during death or hospital placement"
        );
        // An unplayed scene under the start screen never replaces the auto slot.
        anyhow::ensure!(!self.start.holds(), "the start screen holds an unplayed scene");
        anyhow::ensure!(
            self.started.is_some() && !self.startup_pending(),
            "game is preparing or restoring"
        );
        self.refresh_street()?;
        let mvp = self.mvp.as_ref().context("game is not ready")?;
        let at = self.civil_clock.now()?.at_millis as f64;
        let occupied = saves::Session::captures_car(&self.game);
        let mut snapshot = if occupied && self.player_vehicle.city_id().is_some() {
            let paint = self
                .player_vehicle
                .city_paint()
                .context("controlled paint absent")?;
            if let Some(car) = self.game.car.four_wheel() {
                saves::Session::snapshot_owned_four_wheel(
                    at,
                    &self.game,
                    &self.progress,
                    saves::four_wheel::Descriptor {
                        key: self.car_key(),
                        class: car.class,
                        paint,
                    },
                )?
            } else {
                saves::Session::snapshot_cycle(
                    at,
                    &self.game,
                    &self.progress,
                    saves::cycle::Descriptor {
                        key: self.car_key(),
                        paint,
                    },
                )?
            }
        } else if occupied && let Some(paint)=mvp.formed_hatch.as_ref().and_then(|model|self.player_vehicle.source_original(&self.game,model)) {
            saves::Session::snapshot_owned_four_wheel(at,&self.game,&self.progress,saves::four_wheel::Descriptor{key:self.car_key(),class:sop_core::vehicle::FourWheelClass::Hatch,paint})?
        } else {
            saves::Session::snapshot(
                at,
                &self.game,
                &self.progress,
                self.player_vehicle.original_paint().unwrap_or(&mvp.car_paint),
                self.car_key(),
            )?
        };
        snapshot.street = self.street.name.clone();
        if let Some(anchor)=self.funicular.capture_anchor().or_else(||self.ferries.capture_anchor()).or_else(||self.boats.capture_anchor()){snapshot=snapshot.with_funicular_anchor(anchor)?;}
        if occupied
            && self.game.car.two_wheel().is_none()
            && let Some((key, _, data)) = &self.radio_remembered
            && *key == self.car_key()
        {
            snapshot = snapshot.with_preserved_radio(*key, data)?;
        }
        if occupied
            && self.game.car.two_wheel().is_none()
            && let Some(station) = self
                .radio
                .as_ref()
                .and_then(|r| r.remembered(self.car_key()))
        {
            snapshot = snapshot.with_radio_station(self.car_key(), station)?;
        }
        if let Some(capture) = self.mission_progress.as_ref().and_then(|p|p.capture()) {
            snapshot = snapshot.with_mission_progress(capture)?;
        }
        if self.options.police {snapshot=snapshot.with_police_heat(self.police.owner.as_ref().map_or(self.police.heat,|p|p.wanted.heat()))?;}
        let job = self.saves.begin(mvp.world.index.clone(), snapshot, slot)?;
        let proxy = self.proxy.clone();
        self.runtime.spawn_blocking(move || {
            let _ = proxy.send_event(Event::Saved(job.run(), menu));
        });
        Ok(())
    }
    // Never capture a partially solved frame. Coalesce F5 repeats while the
    // current Source credit waits for support, then run normal validation
    // and capture exactly once at the first complete frame in this scene.
    fn manual_save_key(&mut self) {
        if !self.options.scripted && self.saves.enabled() && !self.saves.busy()
            && (self.retained_r2_frame() || self.metro_trip.arrival.is_some()) && !self.fixed_frame_held()
            && self.options.rapier_r1
            && self.started.is_some() && self.player_settled() && !self.player_air.active()
            && !self.start.holds() && !self.exit_requested && self.exit_after_source.is_none()
            && !self.transfer.busy() && !self.transfer.is_open() && self.saved_io.is_none()
        {
            tracing::info!(epoch=self.scene_epoch, "manual save queued behind retained Source frame");
            self.manual_after_source = Some(self.scene_epoch);
            return;
        }
        self.manual_after_source = None;
        self.begin_manual_save();
    }
    fn begin_manual_save(&mut self) {
        if self.player_air.active() && self.saves.enabled() {
            self.ticket_notice.aircraft_save(self.pause_menu.status().language);
            return;
        }
        if let Err(error) = self.request_save(None) {
            tracing::warn!(%error,"manual save unavailable");
            if self.saves.enabled() && !self.saves.busy() {
                self.saves.message = "SAVE FAILED   F5 RETRY".into();
            }
        }
    }
    fn release_manual_save(&mut self) {
        let Some(epoch) = self.manual_after_source else { return };
        if epoch != self.scene_epoch || self.menu_loading || self.start.holds()
            || self.exit_requested || self.exit_after_source.is_some()
            || self.transfer.is_open() || self.transfer.busy() || self.saved_io.is_some()
        {
            self.manual_after_source = None;
        } else if !self.profile_frame_pending() {
            tracing::info!(epoch, "manual save released retained Source frame");
            self.manual_after_source = None;
            self.begin_manual_save();
        }
    }
    // main.ts updates the wallet, captures the five-second slot, then
    // advances PID, trips and the world. Only a fresh frame owns this edge.
    fn begin_passenger_frame(&mut self, dt:f64) -> Result<()> {
        anyhow::ensure!(dt.is_finite() && (0. ..=0.25).contains(&dt),"invalid passenger frame");
        self.progress.wallet.update(dt);
        if self.autosave_enabled() && dt>0. {
            self.saves.interval += dt;
            if self.saves.interval > 5. { self.maybe_autosave(); }
        }
        if let Some(owner)=&mut self.tram_service.owner {owner.begin_real_frame(dt)?;}
        if self.bus_service.owner.is_some() {self.bus_service.pid.update(dt);}
        if self.ferries.active() {self.ferries.pid.update(dt);}
        if self.funicular.active() {self.funicular.pid.update(dt);}
        Ok(())
    }
    fn maybe_autosave(&mut self) {
        self.flush_hidden_save();
        if self.autosave_enabled()
            && !self.profile_frame_pending()
            && !self.menu_loading
            && self.saved_io.is_none()
            && !self.saves.busy()
            && self.manual_after_source.is_none()
            && self.saves.interval > 5.
            && !self.exit_requested
            && self.exit_after_source.is_none()
        {
            self.saves.interval = 0.;
            if !self.save_settled() {
                return;
            }
            if let Err(error) = self.request_save(Some("auto".into())) {
                tracing::warn!(%error,"autosave unavailable");
            }
        }
    }
    fn start_exit_save(&mut self) {
        self.exit_write_started = true;
        if let Err(error) = self.request_save(Some("auto".into())) {
            tracing::warn!(%error,"final autosave unavailable");
            self.saves.message = "EXIT NOT SAVED   F5 RETRY".into();
            self.cancel_exit();
        }
    }
    fn cancel_exit(&mut self) {
        self.exit_requested = false;
        self.exit_write_started = false;
        self.frame_edges = Default::default();
        self.exit_after_frame=None;
        self.game.paused = self.exit_previous_pause;
        if let Some(stream) = &mut self.streaming { stream.start_navigation(&self.runtime, &self.proxy); }
        self.pistol.clear();self.keys.clear();
        self.keyboard_keys.clear();
        self.pad.suspend();self.street_touch.cancel();
        self.input = Controls::default();
        self.sync_audio_state();
    }
    fn cancel_source_exit(&mut self) {
        if let Some(epoch) = self.exit_after_source.take() {
            tracing::info!(epoch, "cancelled pending Source exit");
            self.saves.message = "EXIT CANCELLED".into();
            self.clear_play_input();
            // The retained frame did not consume normal gameplay edges.
            // Suppress any held fare, jump or pedal on the first resumed read.
            self.pad.focus_lost();
        }
    }
    // A profile completion can start a follow-up read (e.g. after deletion).
    // Only resume once the original worker and every successor have drained.
    fn resume_profile_exit(&mut self, event_loop: &ActiveEventLoop) {
        if self.exit_requested && !self.exit_write_started && !self.saves.busy()
            && self.saved_io.is_none() && !self.transfer.busy()
        {
            self.exit_requested = false;
            self.game.paused = self.exit_previous_pause;
            self.request_exit(event_loop);
        }
    }
    fn request_exit(&mut self, event_loop: &ActiveEventLoop) {
        if self.exit_requested || self.exit_after_source.is_some() {
            return;
        }
        // Pausing or retiring navigation here would strand the current credit.
        // Keep its inputs and resource owners until the ordinary scheduler
        // releases it. Scripted clocks cannot advance from redraw.
        if !self.exit_requested && !self.options.scripted && self.options.rapier_r1
            && (self.retained_r2_frame() || self.metro_trip.arrival.is_some()) && !self.fixed_frame_held()
            && self.started.is_some() && self.autosave_enabled() && !self.start.holds()
            && !self.options.foundation && !self.transfer.busy() && !self.transfer.is_open()
            && self.saved_io.is_none() && !self.player_air.active()
            && !self.photo.active() && (!self.metro_trip.active() || self.metro_trip.arrival.is_some()) && !self.navigation_map.active()
            && self.player_settled()
        {
            tracing::info!(epoch=self.scene_epoch, elapsed=self.game.elapsed,
                aircraft=self.player_air.pending(), "exit waiting for retained Source frame");
            self.exit_after_source = Some(self.scene_epoch);
            self.saves.message = "FINISHING SAVE   ESC CANCEL".into();
            return;
        }
        // A visible pause menu cannot drain this credit. Keep the game
        // open and explain how to finish instead of silently abandoning
        // the latest progress or serializing half of a simulation tick.
        if self.autosave_enabled() && !self.options.scripted && !self.suspended && !self.occluded
            && self.visible_panel(true) == native_pointer::Panel::Pause
            && self.pause_snapshot().save == native_pause_menu::Gate::ResumeFirst
            && !self.player_air.active() && self.player_settled()
        {
            self.pause_menu.report(native_pause_menu::Notice::Unavailable(native_pause_menu::Gate::ResumeFirst));
            self.saves.message = "EXIT CANCELLED".into();
            return;
        }
        self.cancel_auto_quality_for_exit();
        // A cancelled read still owns its worker until its matching receipt.
        self.transfer.cancel_read();
        if self.transfer.busy() || self.saved_io.is_some() {
            self.exit_previous_pause = self.game.paused;
            self.exit_requested = true;
            self.live_status.begin(false);
            self.game.paused = true;
            self.clear_play_input();
            return;
        }
        if self.menu_loading
            || !self.saves.enabled()
            || self.options.foundation
            || self.started.is_none()
            || self.startup_pending()
            || self.start.holds()
        {
            event_loop.exit();
            return;
        }
        if !self.autosave_enabled() || !self.save_settled() {
            // Source settled guard retains the last good slot. A currently
            // owned valid write still finishes before closing.
            if !self.saves.busy() {
                event_loop.exit();
                return;
            }
            self.exit_write_started = true;
        }
        self.exit_requested = true;
        self.live_status.begin(false);
        self.exit_previous_pause = self.game.paused;
        self.game.paused = true;
        self.sync_audio_state();
        if !self.saves.busy() {
            self.start_exit_save();
        }
    }
    fn save_settled(&self) -> bool {
        // main.ts settled excludes inHeli. An OS close during a flight
        // keeps the last good save and awaits any already owned write.
        !self.profile_frame_pending() && self.player_settled() && !self.player_air.active()
    }
    fn player_settled(&self) -> bool {
        !self.cycle_take.active()&&self.tram_service.takeover.is_none()&&!self.police.active() && self.recovery.state.wasted_t <= 0.
            && !self.progress.health.dead()
            && self.recovery.pending.is_none()
    }
    fn maybe_prepare_restore(&mut self) {
        // The start screen holds the unpublished startup scene until its choice.
        if self.start.holds() {return;}
        if self.cold_startup.is_some(){if let Err(error)=self.maybe_commit_cold_startup(){self.failure=Some(format!("Source startup: {error:#}"));}return;}
        // Candidate construction may finish after Ready. Its retained Source
        // population must finish before the single auto-write can start; only
        // polling on Ready/that write's completion would wait for an event
        // which has never been launched. Resume this same candidate each frame.
        if let Some(candidate) = &self.menu_candidate {
            let startup = candidate.startup;
            if let Err(error) = self.maybe_commit_menu_load() {
                if startup {
                    self.failure = Some(format!("resume publication: {error:#}"));
                } else {
                    self.menu_load_failed(saves::load::Kind::Unsupported, error);
                }
            }
            return;
        }
        match self.startup_stock_ready(){
            Ok(false)=>return,Ok(true)=>{},Err(error)=>{
                if let Some(resume)=&mut self.pending_restore && !resume.placing {resume.placing=true;let _=self.proxy.send_event(Event::RestorePlaced(Err(format!("startup stock: {error:#}"))));}return;
            }
        }
        if self.restore_resources_pending() {
            return;
        }
        if let Some(result) = self.restore_placed.take() {
            let _ = self.proxy.send_event(Event::RestorePlaced(result));
            return;
        }
        let Some(resume) = self.pending_restore.as_mut() else {
            return;
        };
        if resume.placing || self.gpu.is_none() {
            return;
        }
        let Some(mvp) = &self.mvp else { return };
        let worlds = if let Some(stream) = &self.streaming {
            match native_restore_readiness::ready(
                &stream.cache,
                &stream.coverage,
                resume.target,
                &mut self.city_nearby,
            ) {
                Ok(true) => {}
                Ok(false) => return,
                Err(error) => {
                    resume.placing = true;
                    let _ = self.proxy.send_event(Event::RestorePlaced(Err(format!(
                        "restore query: {error:#}"
                    ))));
                    return;
                }
            }
            self.city_nearby
                .entries()
                .iter()
                .map(|(_, id)| {
                    (
                        *id,
                        stream
                            .cache
                            .resident(*id)
                            .expect("validated restore tile")
                            .payload
                            .as_ref()
                            .expect("playable restore payload")
                            .world
                            .clone(),
                    )
                })
                .collect()
        } else {
            mvp.world
                .tiles
                .iter()
                .map(|t| {
                    (
                        sop_world::streaming::TileId(t.metadata.i, t.metadata.j),
                        mvp.world.clone(),
                    )
                })
                .collect()
        };
        let snapshot = saves::restore::CollisionSnapshot {
            coverage: self.streaming.as_ref().map(|s|s.coverage.clone()).unwrap_or_else(||Arc::new(sop_world::streaming::Coverage::new(&mvp.world.index))),
            worlds,
        };
        let target = resume.target;
        resume.placing = true;
        let proxy = self.proxy.clone();
        let map_scope=self.streaming.as_ref().and_then(Streaming::physics_map_scope).cloned();
        self.runtime.spawn_blocking(move || {
            let _map_scope=map_scope;
            let result = snapshot.place(target).map_err(|e| format!("{e:#}"));
            let _ = proxy.send_event(Event::RestorePlaced(result));
        });
    }
    fn begin_hospital(&mut self) {
        self.tram_interrupt();
        let Some(target) = self.recovery.pending else {
            return;
        };
        if self.missions.as_ref().is_some_and(|m|m.snapshot().state != sop_core::taxi_mission::State::Idle)
            && let Err(error)=self.mission_action(native_mission_host::Action::Interrupted(true)) {
            self.failure=Some(format!("mission hospital interruption: {error:#}"));
            return;
        }
        self.hospital_error = None;
        let available = self
            .streaming
            .as_ref()
            .is_some_and(|s| s.coverage.at(target.local).is_some());
        if !available {
            self.recovery.pending = None;
            self.hospital_error =
                Some("hospital target needs available streamed map coverage".into());
            return;
        }
        if let Err(e) = self.hospital_prefix(target.local) {
            self.failure = Some(format!("hospital arrival prefix: {e:#}"));
            return;
        }
        self.street.clear();
        self.game.camera.fresh = true;
        if let Some(stream) = &mut self.streaming {
            stream.invalidate();
        }
    }
    fn maybe_prepare_hospital(&mut self) {
        let Some(target) = self.recovery.pending else {
            return;
        };
        if self.hospital_placing || self.gpu.is_none() {
            return;
        }
        let (Some(stream), Some(_mvp)) = (&self.streaming, &self.mvp) else {
            return;
        };
        let c = stream.cache.counts();
        // Support-only tiles keep collision payloads without ever uploading
        // a picture. Require all payloads and every requested render page.
        if c.wanted == 0 || c.pending_jobs != 0 || c.failed != 0
            || c.collision_ready != c.wanted
            || stream.cache.residents().any(|r| r.gpu_requested() && !stream.cache.playable(r.ticket.tile))
        {
            return;
        }
        if !stream
            .coverage
            .at(target.local)
            .is_some_and(|id| stream.cache.playable(id))
        {
            return;
        }
        if self.hospital.arrival.is_some() {
            if let Err(e)=self.hospital_population() {
                let why=format!("hospital population: {e:#}");
                self.hospital_error=Some(why.clone());
                self.failure=Some(why);
            }
            return;
        }
        let snapshot = saves::restore::CollisionSnapshot {
            coverage: stream.coverage.clone(),
            worlds: stream
                .cache
                .residents()
                .filter_map(|r| r.payload.as_ref().map(|p| (r.ticket.tile, p.world.clone())))
                .collect(),
        };
        self.hospital_placing = true;
        let proxy = self.proxy.clone();
        let epoch = self.scene_epoch;
        let map_scope=stream.physics_map_scope().cloned();
        self.runtime.spawn_blocking(move || {
            let _map_scope=map_scope;
            let result = snapshot.place(target.local).map_err(|e| format!("{e:#}"));
            let _ = proxy.send_event(Event::HospitalPlaced(epoch, result));
        });
    }
    fn recover_observed_device_loss(&mut self) -> bool {
        if let Some((generation,observer,_queue))=&self.retired_device_loss {
            match observer.observe_retired() {
                Ok(Some(loss))=>{
                    if let Some(fault)=&mut self.last_device_fault
                        && fault["generation"].as_u64()==Some(*generation){
                        fault["callback"]=serde_json::json!({"reason":format!("{:?}",loss.reason),"message":loss.message});
                    }
                    self.retired_device_loss=None;
                }
                Ok(None)=>{},
                Err(error)=>tracing::warn!(%error,"retired device callback unavailable"),
            }
        }
        let fault = self.gpu.as_ref().and_then(|gpu| {
            let polled = gpu.renderer.poll_device_loss();
            let loss = gpu.renderer.device_loss().snapshot()?;
            Some(serde_json::json!({
                "generation": self.generation,
                "error": polled.err().map(|error| format!("{error:#}")),
                "callback": { "reason": format!("{:?}", loss.reason), "message": loss.message },
            }))
        });
        let Some(fault) = fault else { return false };
        self.statistics.fault(native_statistics::Fault::Device);
        self.statistics.graphics_lost(fault["callback"]["reason"].as_str().unwrap_or("unknown"),
            self.streaming.as_ref().map(|s|(s.cache.counts().gpu_bytes,s.cache.gpu_capacity())));
        self.profiler.marker("device_lost", fault.clone());
        self.last_device_fault = Some(fault);
        let retired=native_gpu_retirement::take(&mut self.gpu,&mut self.generation).expect("GPU generation exhausted");
        if let Some((_, gpu)) = retired { self.retire_car_picture(gpu); }
        // The dead renderer's pages no longer own GPU resources. Release their
        // ledger charges before admitting the replacement's cold M013 uploads.
        if let Some(stream) = &mut self.streaming { stream.device_reset(); }
        self.initialize();
        true
    }
    fn initialize(&mut self) {
        if self.hold_auto_cold_recovery(){return;}
        if self.suspended || self.initializing || self.gpu.is_some() {
            return;
        }
        // GPU creation needs a camera before streamed pages can become playable.
        // The seed already owns collision/support; bootstrap only presentation
        // from it, while simulation stays gated by streamed render readiness.
        if self.camera.is_none()
            && let Some(mvp) = &self.mvp
        {
            let prepared = PreparedGround::new(&mvp.world, self.streaming.as_ref());
            self.player_vehicle.refresh_support(&mut self.game,&prepared);
            if self.game.view == View::Third || (self.game.view == View::Eye && self.game.driving) {
                match self
                    .native_follow
                    .frame(&mut self.game, &prepared, None, 0.)
                {
                    Ok(camera) => self.camera = Some(camera),
                    Err(error) => {
                        tracing::warn!(?error, "initial follow camera support unavailable");
                        return;
                    }
                }
            } else {
                self.camera = Some(self.game.camera(&prepared, 0.));
            }
        }
        if self.options.source_atmosphere {
            self.refresh(0.);
        }
        let Some(window) = &self.window else {
            return;
        };
        if self.scene.is_none() && self.mvp.is_none() {
            return;
        }
        self.initializing = true;
        let window = window.clone();
        let show_loading = self.generation==0 && self.loading_page.is_some() && self.mvp.is_some();
        if show_loading { self.loading_rows(Some(sop_app::load_progress::Stage::Graphics)); }
        let scene = self.scene.clone();
        let mvp = self.mvp.clone();
        let proxy = self.proxy.clone();
        let generation = self.generation;
        let profiling = self.profiler.trace.enabled && self.options.diagnostics != "basic";
        let trace_preparation = self.options.scripted || profiling;
        let immediate = self.options.present == "immediate";
        let mailbox = self.options.present == "mailbox";
        let repeat = self.options.diagnostic_repeat;
        let streamed = self.streaming.is_some();
        let source_atmosphere = self.options.source_atmosphere;
        let initial_lighting = if streamed {
            let sampled = if source_atmosphere {
                self.camera
                    .context("initial atmosphere camera absent")
                    .and_then(|camera| {
                        lighting::sky_with_policy_view(
                            &self.progress,
                            self.render_life_size(), self.photo.picture().map_or(self.render_life_size(),|p|p.sky()),
                            self.weather.borrow().time,
                            self.weather_view(camera).1,
                            (self.graphics_settings.inputs().look, self.picture_tune.grade(),self.mist_tune.haze()), self.graphics_settings.inputs().view,
                        )
                    })
                    .and_then(|sky| {
                        self.sky_state = Some(sky);
                        Ok((
                            sky.lighting,
                            sop_render::shared_lighting::LightingUniform::from_snapshot(
                                &sky.lighting,
                            )?.with_look(self.graphics_settings.inputs().look),
                        ))
                    })
            } else {
                lighting::sample_with_street_look(
                    &self.progress,
                    self.render_life_size(),
                    self.weather.borrow().time,
                    self.graphics_settings.inputs().look, self.picture_tune.grade(),
                )
            };
            match sampled {
                Ok((state, uniform)) => {
                    self.visibility_loss=native_weather::visibility_loss(state.dark,self.progress.weather.conditions());
                    self.lighting_state = Some(state);
                    Some(uniform)
                }
                Err(error) => {
                    let _ = proxy.send_event(Event::Failed(
                        Some(generation),
                        format!("source lighting inputs: {error:#}"),
                    ));
                    return;
                }
            }
        } else {
            None
        };
        let source_lighting = self.options.source_lighting;
        let umbrella_capacity=self.options.crowd.then(||self.source_crowd_settings().capacity());
        let shadow_quality=self.effective_shadow_quality();
        let texture_filtering=self.graphics_settings.filtering();
        let image_quality=self.image_quality;
        let picture_rows=if image_quality.half(){match self.streaming.as_ref().map(|s|sop_render::texture_resolution::Rows::reserve(&s.cache)).transpose(){Ok(rows)=>rows,Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source picture row admission: {error:#}")));return;}}}else{None};
        let material_controls=self.graphics_settings.ground();
        // Owned accepted descriptor: the Send task must not borrow the App.
        // Keep roof/clutter/canopy from the same candidate snapshot.
        let roof_quality={let q=self.options.drawn_graphics(self.graphics_settings.inputs());(q.roofs,q.clutter,self.render_models())};
        let initial_sky = self.sky_state;
        let initial_camera = self.camera;
        let initial_wet = self.progress.weather.conditions().wet as f32;
        let initial_paint = lighting::paint_input(&self.progress).ok();
        let material_assets = self.options.assets.clone();
        let prepare_city = self.options.traffic || (self.options.cycles || self.options.stream && !self.options.foundation);
        let civilian_source = self.crowd_visuals.as_ref().map(|v| v.prepared.clone());
        // A single M013 bank holds the Source-selected civilian/inspector and
        // ejected/mounted riders. Reservations are subtracted before selection:
        // combined <= tier.avatars (or at most three reserved tiny-tier roles).
        let source_people_bank = civilian_source.is_some() && self.streaming.is_some();
        let city_people_credit = if source_people_bank {
            let prepared = civilian_source.as_ref().expect("checked M013 source");
            let reservation = (|| -> Result<_> {
                let cpu = sop_render::city_avatars::source_people_cpu_capacity_bytes(prepared, 48)?;
                let gpu = sop_render::city_avatars::source_people_gpu_bytes(prepared, &wgpu::Limits::default(), 48)?;
                native_gpu_retirement::CityPeopleCredit::reserve(&self.streaming.as_ref().expect("checked Cache").cache, cpu, usize::try_from(gpu.total())?+sop_render::city_avatars::packed_queue_ceiling(48)?-48*sop_render::city_avatars::PACKED_POSE_BYTES, 48 * sop_render::city_avatars::PACKED_POSE_BYTES)
            })();
            match reservation {
                Ok(credit) => Some(credit),
                Err(error) => { let _ = proxy.send_event(Event::Failed(Some(generation), format!("Source M013 picture admission: {error:#}"))); return; }
            }
        } else { None };
        let foreground_credit=match (||->Result<_>{
            match self.streaming.as_ref().zip(mvp.as_ref().and_then(|m|m.detailed_avatar.as_ref())){
                Some((stream,source))=>Ok(Some(native_service_gpu::Credit::reserve_cache(&stream.cache,native_service_gpu::Quote::foreground_cold(source)?)?)),
                None=>Ok(None),
            }
        })(){Ok(credit)=>credit,Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source SELF picture admission: {error:#}")));return;}};
        let inspector_requested=self.options.police;
        let cycle_source = self.cycle_visuals.as_ref().map(|v| v.assets.clone());
        let external_bike=self.options.rapier_r2;
        let people_source = self.people_visuals.as_ref().map(|v| v.assets.clone());
        let source_people = self.streaming.as_ref().filter(|_|self.options.crowd).map(|s|(self.source_crowd_settings().capacity()+64+2,s.navigation.drive.budget().clone()));
        let street_crowd=source_people.is_some() && self.options.source_lighting && self.cycle_visuals.as_ref().is_some_and(|v|v.natural_enabled());
        let simple_funding=(||->Result<_>{
            if !streamed||!self.options.source_lighting||(cycle_source.is_none()&&people_source.is_none()){return Ok(None);}
            let capacity=source_people.as_ref().map_or(sop_render::simple_people::MAX_INSTANCES,|v|v.0);
            let parts=cycle_source.as_ref().map(|s|&s.figures).or_else(||people_source.as_ref().map(|s|&s.figures)).context("Source simple authenticated figure PARTS")?;
            Ok(Some(native_simple_people_gpu::Credit::reserve(&self.streaming.as_ref().expect("Source Cache").cache,parts.parts().len(),capacity,street_crowd)?))
        })();
        let simple_people_credit=match simple_funding{Ok(credit)=>credit,Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source simple admission: {error:#}")));return;}};
        let near_traffic_source = self.near_traffic_source.clone();
        // Host census vectors survive device loss; replacement model banks start
        // at1024. Fund and rebuild that SAME complete room before Event::Ready.
        let mut city_picture_recovery = match self.streaming.as_ref().map(|stream|
            native_parking_picture::Recovery::reserve(&stream.cache, self.near_instances.capacity(), near_traffic_source.is_some())
        ).transpose() {
            Ok(credit) => credit.flatten(),
            Err(error) => { let _ = proxy.send_event(Event::Failed(Some(generation), format!("city picture recovery admission: {error:#}"))); return; }
        };
        let formed_sedan_source = self.formed_sedan_source.clone();
        let formed_coupe_source = self.formed_coupe_source.clone();
        let prepare_festive=self.streaming.as_ref().is_some_and(|s|!s.markets.festive.is_empty() || !s.index().is_source_anywhere());
        let prepare_terraces=self.terraces.places()>0 || (source_atmosphere && self.bin_source.is_some() && self.streaming.as_ref().is_some_and(|s|!s.index().is_source_anywhere()));
        let bin_source = self.bin_source.clone();
        let signal_head_source = self.signal_head_source.clone();
        let metro_source = self.metro.as_ref().and_then(|m| m.source().cloned());
        let traffic_driver_source = self.traffic_driver_source.clone();
        let stop_sign_source = self.stop_sign_source.clone();
        let lamp_source=self.street_lamp_source.clone();
        let prepare_stone = (self.options.facade_cache.is_some() || self.options.stream) && source_atmosphere;
        let cached_sky = self.sky_source.clone();
        let cached_displays = self.display_source.clone();
        let cached_facade_atlas = self.facade_atlas_source.clone();
        let cached_masonry = self.masonry_source.clone();
        let cached_asphalt=self.asphalt_source.clone();
        let cached_water=self.water_source.clone();
        let cached_fences=self.mapped_fences_source.clone();
        let cached_ironwork=self.ironwork_source.clone();
        let cached_castle=self.castle_source.clone();
        let cached_vegetation=self.street_vegetation_source.clone();
        let vegetation_credit=self.streaming.as_ref().and_then(|s|s.street_vegetation.as_ref()).map(|s|s.asset_credit.clone());
        let cached_pavement=self.pavement_source.clone();
        let cached_passages=self.passage_source.clone();
        let cached_setts=self.setts_source.clone();
        let cached_standing=self.standing_source.clone();let cached_tree_pixels=self.standing_pixels.clone();let cached_tree_wood=self.standing_wood.clone();
        let prepare_asphalt=self.options.stream&&source_atmosphere;
        let wood_funding=(||->Result<_>{if !prepare_asphalt{return Ok(None);}let stream=self.streaming.as_ref().context("Source treeWood current Cache")?;if let Some(wood)=&cached_tree_wood{anyhow::ensure!(wood.owned(&stream.cache),"Source treeWood same Cache retained owner");Ok(None)}else{Ok(Some(stream.cache.reserve_temporary_cpu(native_standing_trees::COLD_BYTES).context("Source treeWood cold CPU prepayment")?))}})();
        let wood_cold=match wood_funding{Ok(v)=>v,Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source treeWood admission: {error:#}")));return;}};
        let ironwork_funding=(||->Result<_>{if !prepare_asphalt{return Ok((None,None));}let stream=self.streaming.as_ref().context("Source ironwork current Cache")?;let kit=native_street_ironwork::GpuCredit::reserve(&stream.cache)?;let cold=if cached_ironwork.is_none(){Some(stream.cache.reserve_temporary_cpu(sop_render::street_ironwork::assets::CPU_COLD_BYTES).context("ironwork canonical image cold CPU credit")?)}else{None};Ok((Some(kit),cold))})();
        let(ironwork_credit,ironwork_cold)=match ironwork_funding{Ok(v)=>v,Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source ironwork admission: {error:#}")));return;}};
        let castle_funding=(||->Result<_>{if !prepare_asphalt{return Ok((None,None,None));}let stream=self.streaming.as_ref().context("castle Source Cache")?;let binding=sop_render::castle_horizon::MapBinding::prepare(stream.index())?;let kit=native_castle_horizon::Credit::reserve(&stream.cache)?;let cold=if cached_castle.is_none(){Some(stream.cache.reserve_temporary_cpu(sop_render::castle_horizon::assets::CPU_COLD_BYTES).context("castle canonical cold CPU credit")?)}else{None};Ok((Some(kit),cold,Some(binding)))})();
        let(castle_credit,castle_cold,castle_binding)=match castle_funding{Ok(v)=>v,Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source castle admission: {error:#}")));return;}};
        // Source High/Ultra post is prepared whenever it could be turned on, so a
        // later settings change never needs a pipeline build mid-play. Custom
        // ambient shading (GTAO) is prepared with it when asked for; recovery
        // re-reads the current settings through this same path.
        let (prepare_post,prepare_ambient)=self.post_preparation(source_atmosphere);
        let strict_manual_quality=self.audio_preferences.graphics().choice!=sop_app::persistence::graphics::Choice::Auto;
        let strict_manual_post=strict_manual_quality&&self.post.settings().on();
        // Source Full mirror (wet streets): its owner is prepared with the scene
        // when chosen; every target then carries its mirror (same order on recovery).
        let prepare_mirror=self.mirror_preparation(source_atmosphere);
        // Source RIVER_MIRROR (river models, read by the open water): its owner
        // is prepared with the scene unless the reflections are 'none'.
        let prepare_river=self.river_preparation(source_atmosphere);
        let cached_shop_signs = self.shop_signs_source.clone();
        let encoded_sky = self.sky_encoded.clone();
        let source_state = self
            .options
            .source_lighting
            .then_some(self.lighting_state)
            .flatten();
        let initial_avatar = match self.poses.as_ref().zip(self.mvp.as_ref()) {
            Some((poses, mvp)) => match poses.avatar_packet(mvp) {
                Ok(packet) => packet,
                Err(error) => {
                    let _ = proxy.send_event(Event::Failed(
                        Some(generation),
                        format!("initial avatar: {error:#}"),
                    ));
                    return;
                }
            },
            None => None,
        };
        let hatch_budget=self.streaming.as_ref().map(|s|s.navigation.drive.budget().clone());
        let initial_hatch = self
            .mvp
            .as_ref()
            // Before restore/startup commits, Game.car is provisional storage.
            // GPU resources must bootstrap streaming without querying its pose.
            .filter(|m| m.formed_hatch.is_some() && self.pending_restore.is_none() && self.cold_startup.is_none())
            .map(|mvp| {
                self.foreground_body_frame(&PreparedGround::new(
                    &mvp.world,
                    self.streaming.as_ref(),
                ))
                .map(|bodies| (bodies.hatch, bodies.frame))
            })
            .transpose();
        let initial_hatch = match initial_hatch {
            Ok(value) => value,
            Err(error) => {
                let _ = proxy.send_event(Event::Failed(
                    Some(generation),
                    format!("initial car presentation: {error:?}"),
                ));
                return;
            }
        };
        let profile = if self.options.profile == "native" {
            if self.profiler.trace.enabled && self.options.diagnostics == "gpu" {
                Profile::NativeTimed
            } else {
                Profile::Native
            }
        } else {
            Profile::Portable
        };
        // winit window handles must be accessed on the event-loop thread.
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(self.display.clone()));
        descriptor.flags = sop_render::native_device_flags(self.options.debug_shaders);
        match self.options.gpu_backend.as_str() {
            "dx12" => descriptor.backends = wgpu::Backends::DX12,
            "vulkan" => descriptor.backends = wgpu::Backends::VULKAN,
            _ => {}
        }
        // FIFO still paces Present at the configured queue depth. On DX12
        // the additional pre-acquire wait stalled every other frame on
        // Lidická. Keep the waitable path available for driver comparisons.
        let dx_wait = immediate || mailbox || matches!(
            wgpu::Dx12UseFrameLatencyWaitableObject::from_env(),
            Some(wgpu::Dx12UseFrameLatencyWaitableObject::Wait)
        );
        if !dx_wait {
            descriptor.backend_options.dx12.latency_waitable_object =
                wgpu::Dx12UseFrameLatencyWaitableObject::None;
        }
        let instance = wgpu::Instance::new(descriptor);
        let size = window.inner_size();
        let device_ratio=window.scale_factor();
        let target_inputs=(||->Result<_>{
            let render_samples=if source_atmosphere{sop_render::antialiasing::Choice::from_source(self.graphics_settings.inputs().samples)?.physical_samples()}else{1};
            let resolution=sop_render::render_resolution::Resolution::new(self.graphics_settings.inputs().max_ratio,self.options.dpr)?;
            let extent=resolution.extent(SourceExtent::new(size.width.max(1),size.height.max(1))?,device_ratio)?;
            let credit=if source_lighting{self.streaming.as_ref().map(|stream|native_render_targets::Credit::reserve(&stream.cache,sop_render::source_scene::TargetQuote::new(extent,render_samples,prepare_post,prepare_ambient,prepare_mirror)?)).transpose()?}else{None};
            let auxiliary=if source_lighting{self.streaming.as_ref().map(|stream|native_graphics_settings::AuxiliaryCredit::reserve(&stream.cache,sop_render::manual_quality::auxiliary_quote(render_samples,prepare_post,prepare_ambient,prepare_river)?,if prepare_ambient{sop_render::source_post::AMBIENT_COLD_QUEUE_BYTES as usize}else{0})).transpose()?}else{None};
            let metrics=if source_lighting{self.streaming.as_ref().map(|stream|native_auto_metrics::Metrics::new(&stream.cache)).transpose()?}else{None};
            Ok((resolution,extent,credit,render_samples,auxiliary,metrics))
        })();
        let (resolution,target_extent,target_credit,render_samples,auxiliary_credit,auto_metrics)=match target_inputs{Ok(v)=>v,Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source target admission: {error:#}")));return;}};
        // Immutable accepted request captured BEFORE spawn: no non-Send App
        // borrow enters the constructor future. Both complete loans precede GPU.
        let requested_probe=self.graphics_settings.inputs().probe;
        let cold_auto=self.audio_preferences.graphics().choice==sop_app::persistence::graphics::Choice::Auto;
        let probe_credit=if (requested_probe||cold_auto)&&source_atmosphere{
            match self.streaming.as_ref().context("Source probe needs the actual Cache").and_then(|s|sop_render::car_probe::Reservation::reserve(&s.cache)){
                Ok(c)=>Some(c),Err(error)=>{let _=proxy.send_event(Event::Failed(Some(generation),format!("Source probe admission: {error:#}")));return;}
            }
        }else{None};
        // Source blinkers (Native only): funded in the same Cache BEFORE the
        // kit exists. Refusal prepares no kit; the rest of the GPU is unchanged.
        let indicator_credit=if source_lighting{self.streaming.as_ref().and_then(|s|match native_navigation_indicators::Credit::reserve(&s.cache){Ok(c)=>Some(c),Err(error)=>{tracing::warn!(%error,"Source indicators unfunded; no kit prepared");None}})}else{None};
        let surface = match instance.create_surface(window) {
            Ok(surface) => surface,
            Err(error) => {
                let _ = proxy.send_event(Event::Failed(
                    Some(generation),
                    format!("create window surface: {error}"),
                ));
                return;
            }
        };
        let startup = self.profiler.trace.clone();
        let preload = if prepare_stone && prepare_asphalt && cached_facade_atlas.is_none()
            && cached_asphalt.is_none() && cached_water.is_none() && cached_pavement.is_none()
            && cached_passages.is_none() && cached_setts.is_none()
            && let Ok(local @ assets::Assets::Local(_))=assets::Assets::new(&material_assets)
        {
            self.streaming.as_ref().and_then(|stream| stream.cache.reserve_temporary_cpu(native_materials::OVERLAP))
                .map(|credit| self.runtime.spawn(native_materials::Batch::cold(local,credit,startup.clone())))
        } else { None };
        let wood_cold=wood_cold.map(|credit| self.runtime.spawn(native_standing_trees::cold_wood(credit)));
        let early = if source_lighting && prepare_stone && prepare_asphalt && cached_displays.is_none()
            && cached_vegetation.is_none() && vegetation_credit.is_some()
            && let Ok(local @ assets::Assets::Local(_))=assets::Assets::new(&material_assets)
        {
            self.streaming.as_ref().and_then(|stream| stream.cache.reserve_temporary_cpu(native_materials::early::BYTES))
                .map(|credit| self.runtime.spawn(native_materials::early::cold(local,credit,startup.clone())))
        } else { None };
        let mut cold_poster=if show_loading { self.cold_start_poster() } else {None};
        self.runtime.spawn(async move {
            let result: Result<Gpu> = async {
                let mut began = Instant::now();
                let mut stage = |name: &'static str| {
                    // A process abort cannot flush the final profile. Keep the
                    // last completed startup phase in the existing native log.
                    if trace_preparation {
                        tracing::info!(generation, stage=name, elapsed_ms=began.elapsed().as_millis() as u64, "GPU preparation");
                    }
                    startup.span(name, began, None);
                    began = Instant::now();
                };
                // Declared before Renderer: failed candidates drop resources first.
                let mut target_credit=target_credit;
                let mut auxiliary_credit=auxiliary_credit;
                let mut ironwork_credit=ironwork_credit;
                let mut castle_credit=castle_credit;
                let mut city_people_credit = city_people_credit;
                let mut foreground_credit=foreground_credit;
                let mut simple_people_credit=simple_people_credit;
                let mut indicator_credit = indicator_credit;
                let mesh = if let Some(mvp) = &mvp {
                    &mvp.world.mesh
                } else {
                    &scene.as_ref().context("no scene")?.mesh
                };
                let resident_pages = !streamed
                    && (!mesh.materials.is_empty()
                        || !mesh.double_sided.is_empty()
                        || !mesh.visibility.is_empty());
                let empty_mesh = sop_world::Mesh::default();
                let mut renderer = Renderer::new(
                    &instance, Some(&surface),
                    if resident_pages { &empty_mesh } else { mesh }, profile,
                ).await?;
                stage("gpu_device_base");
                if generation==0 && streamed {
                    let _=proxy.send_event(Event::ColdAdapter(renderer.adapter.clone()));
                }
                anyhow::ensure!(!requested_probe||renderer.car_probe_supported(),"saved Source car reflection probe requires CubeArray/HDR capabilities on this Native adapter; request not silently disabled");
                if resident_pages {
                    let tile = if let Some(mvp) = &mvp {
                        let first = mvp.world.index.tiles.first()
                            .context("resident world has no tile")?;
                        sop_world::streaming::TileId(i32::try_from(first[0])?, i32::try_from(first[1])?)
                    } else {
                        let tile = &scene.as_ref().context("resident scene absent")?.tile;
                        sop_world::streaming::TileId(tile.i, tile.j)
                    };
                    renderer.prepare_resident_world(
                        mesh,
                        sop_world::streaming::Ticket { tile, generation: 1 },
                        256 * 1024 * 1024,
                    ).await?;
                }
                renderer.configure_shadow_quality(shadow_quality)?;
                renderer.configure_texture_filtering(texture_filtering)?;
                renderer.configure_image_quality(image_quality,picture_rows)?;
                if prepare_asphalt {
                    renderer.prepare_material_mips().await?;
                }
                if streamed {
                    renderer.prepare_streaming().await?;
                    let uniform = initial_lighting
                        .as_ref()
                        .context("source lighting packet absent")?;
                    let ready = renderer.prepare_lighting(uniform).await?;
                    renderer.install_lighting(ready)?;
                }
                let mut display_source = cached_displays;
                let mut early = match early {
                    Some(task) => task.await.context("local early materials worker")?,
                    None => native_materials::early::Early::default(),
                };
                let dimension = renderer.device.limits().max_texture_dimension_2d;
                // Source loadStrips(): the cars' street strips (reflections.ts),
                // prepared before any car family; the facade displays adopt the
                // same texture. Without them the cars keep the made-up street.
                if source_lighting {
                    let strips = async {
                        if display_source.is_none() {
                            anyhow::ensure!(dimension >= 1024,"Source display texture dimension");
                            display_source = Some(match early.displays.take() {
                                Some(decoded) => decoded?,
                                None => native_materials::early::displays(&assets::Assets::new(&material_assets)?,None,dimension).await?,
                            });
                        }
                        renderer.prepare_car_environment(display_source.as_deref()).await
                    }
                    .await;
                    if let Err(error) = strips {
                        tracing::warn!(%error, "car environment strips unavailable; cars keep the made-up street");
                    }
                }
                if let Some(mvp) = &mvp {
                    if let Some([wall, soffit]) = &mvp.tunnel_finishes {
                        renderer.prepare_tunnel_finishes(wall, soffit).await?;
                    }
                    stage("gpu_world");
                    renderer.prepare_foreground(&mvp.avatar, &mvp.car).await?;
                    renderer.prepare_canopy().await?;
                    if let Some(source) = &mvp.detailed_avatar {
                        if let Some(credit)=&mut foreground_credit{credit.begin(&renderer.device);}
                        let ready = renderer.prepare_avatar(source).await?;
                        renderer.wait_source_preparation().await?;
                        let actual=ready.retained_bytes();
                        renderer.install_avatar(
                            ready,
                            &source.source,
                            initial_avatar
                                .as_ref()
                                .context("initial avatar packet absent")?,
                        )?;
                        renderer.wait_source_preparation().await?;
                        if let Some(credit)=&mut foreground_credit{credit.acknowledged(actual)?;}
                    }
                    if let Some(source) = &mvp.formed_hatch {
                        let ready = match &hatch_budget{Some(b)=>renderer.prepare_hatch_pair(source,b).await?,None=>renderer.prepare_hatch(source).await?};
                        if let Some((input, frame)) = initial_hatch {
                            let (pose,external) = presentation::initial_hatch_picture(mvp, input, frame)?;
                            renderer.install_hatch(ready, &source.model, &pose)?;
                            renderer.hatch_pose_with_damage(&source.model,&pose,external,input.damage_picture())?;
                        } else {
                            renderer.install_hatch_unposed(ready, &source.model)?;
                        }
                    }
                }
                stage("gpu_player");
                if prepare_city {
                    renderer.prepare_city_cars(mvp.as_ref().and_then(|m|m.traffic_bodies.as_deref()).context("ordinary traffic bodies absent")?).await?;
                }
                let mut config = surface
                    .get_default_config(&renderer.adapter, size.width.max(1), size.height.max(1))
                    .context("surface capabilities")?;
                config.format = renderer.format;
                if immediate {
                    anyhow::ensure!(
                        surface
                            .get_capabilities(&renderer.adapter)
                            .present_modes
                            .contains(&wgpu::PresentMode::Immediate),
                        "immediate presentation unsupported; no silent FIFO fallback"
                    );
                }
                if mailbox {
                    anyhow::ensure!(surface.get_capabilities(&renderer.adapter)
                        .present_modes.contains(&wgpu::PresentMode::Mailbox),
                        "mailbox presentation unsupported");
                }
                config.present_mode = if mailbox {
                    wgpu::PresentMode::Mailbox
                } else if immediate {
                    wgpu::PresentMode::Immediate
                } else {
                    wgpu::PresentMode::Fifo
                };
                if source_lighting {
                    let view_format = config.format.remove_srgb_suffix();
                    anyhow::ensure!(
                        matches!(
                            view_format,
                            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                        ),
                        "source surface UNORM view unsupported"
                    );
                    if view_format != config.format && !config.view_formats.contains(&view_format) {
                        config.view_formats.push(view_format);
                    }
                }
                if show_loading {surface.configure(&renderer.device,&config);}
                let mut surface = native_loading::Surface::Ready(surface);
                if show_loading {surface=native_loading::show(&proxy,sop_app::load_progress::Stage::Models,&mut renderer,surface,&mut cold_poster).await?;}
                let mut sky_source = cached_sky;
                let mut facade_atlas_source = cached_facade_atlas;
                let mut masonry_source = cached_masonry;
                let mut asphalt_source=cached_asphalt;
                let mut water_source=cached_water;let mut water_error=None;
                let mut ironwork_source=cached_ironwork;
                let mut castle_source=cached_castle;
                let mut street_vegetation_source=cached_vegetation;let mut mapped_fences_source=cached_fences;let mut mapped_fences_error=None;let mut static_tram_error=None;
                let mut pavement_source=cached_pavement;
                let mut passage_source=cached_passages;
                let mut setts_source=cached_setts;
                let mut setts_error=None;let mut land_use_error=None;
                let mut standing_source=cached_standing;let mut standing_pixels=cached_tree_pixels;let mut standing_wood=cached_tree_wood;let standing_error=None;
                let mut pavement_error=None;
                let mut passage_error=None;
                let mut asphalt_error=None;
                let mut masonry_error = None;
                let mut metals_error = None;
                let mut finish_error = None;
                let mut foot_shade_error=None;
                let mut paint_error = None;
                let mut shop_signs_source = cached_shop_signs;
                let mut shop_signs_error = None;
                let source_target = if source_lighting {
                    let state = source_state.context("requested source lighting inputs absent")?;
                    let extent = target_extent;
                    let packet = if source_atmosphere {
                        lighting::sky_frame_with_surfaces(
                            initial_sky.as_ref().context("initial sky absent")?,
                            initial_camera.context("initial sky camera absent")?,
                            extent,
                            initial_wet,
                            initial_paint,
                            None,
                        )?
                    } else {
                        lighting::frame(&state)?
                    };
                    let packet=packet.with_building_view(material_controls,roof_quality.0,roof_quality.1,roof_quality.2);
                    let profile = if source_atmosphere {
                        if sky_source.is_none() {
                            sky_source = Some(Arc::new(
                                sop_render::sky_admission::CanonicalSkyTextures::decode(
                                    encoded_sky
                                        .as_deref()
                                        .context("canonical sky bytes absent")?,
                                    renderer.device.limits().max_texture_dimension_2d,
                                )?,
                            ));
                        }
                        let ready = renderer
                            .prepare_atmosphere(
                                sky_source.as_deref().context("canonical sky absent")?,
                                &packet,
                            )
                            .await?;
                        renderer.install_atmosphere(ready)?;
                        stage("gpu_city_atmosphere");
                if show_loading {surface=native_loading::show(&proxy,sop_app::load_progress::Stage::Streets,&mut renderer,surface,&mut cold_poster).await?;}
                        let mut materials = match preload {
                            Some(task) => {
                                let result=task.await.context("local production materials worker")?;
                                stage("gpu_materials_wait");
                                result
                            }
                            None => native_materials::Batch::default(),
                        };
                        let street_work = if mapped_fences_source.is_none() && standing_source.is_none() && standing_pixels.is_none()
                            && let Ok(local @ assets::Assets::Local(_))=assets::Assets::new(&material_assets) {
                            materials.streets(local,startup.clone())
                        } else { None };
                    if let Some(source)=lamp_source {renderer.prepare_street_lamps(Arc::clone(&source.models),Arc::clone(&source.banners),render_samples).await?;}
                        if prepare_stone {
                            let stone = async {
                                anyhow::ensure!(dimension >= sop_render::building_plaster_base::WIDTH,"Source plaster dimension");
                                let base = match early.stone.take() {
                                    Some(decoded) => decoded?,
                                    None => native_materials::early::stone(&assets::Assets::new(&material_assets)?,None,dimension).await?,
                                };
                                let frame = sop_render::native_stone::NativeStoneFrame::new(
                                    initial_camera.context("initial stone camera absent")?,
                                    extent.width() as f32 / extent.height() as f32,
                                    initial_lighting.as_ref().context("initial stone lighting absent")?,
                                    initial_wet,
                                    material_controls.look,
                                )?;
                                renderer.prepare_native_stone_with_samples(&base, &frame, render_samples).await
                            }
                            .await;
                            if let Err(error) = stone {
                                tracing::warn!(%error, "native stone unavailable; retaining flat facade shading");
                            }
                            if renderer.native_stone_ready() {
                                let displays = async {
                                    if display_source.is_none() {
                                        display_source = Some(native_materials::early::displays(&assets::Assets::new(&material_assets)?,None,dimension).await?);
                                    }
                                    if shop_signs_source.is_none(){
                                        shop_signs_source=Some(tokio::task::spawn_blocking(||sop_render::shop_signs::PreparedShopSigns::embedded().map(Arc::new)).await??);
                                    }
                                    renderer.prepare_native_displays_mask(
                                        display_source.as_deref().context("canonical displays absent")?,
                                        packet.native_display_frame().context("initial display frame absent")?,
                                        shop_signs_source.as_deref().context("shop print source absent")?,
                                    ).await
                                }.await;
                                if let Err(error) = displays {
                                    tracing::warn!(%error, "native displays unavailable; retaining flat facade shading");
                                }
                                if renderer.native_displays_ready() {
                                    let windows = async {
                                        if facade_atlas_source.is_none() {
                                            facade_atlas_source = Some(match materials.windows.take() {
                                                Some(result) => result?,
                                                None => native_materials::windows(&assets::Assets::new(&material_assets)?,None).await?,
                                            });
                                        }
                                        renderer.prepare_native_windows(
                                            facade_atlas_source.as_deref().context("canonical facade atlas absent")?,
                                            packet.native_window_frame().context("initial window frame absent")?,
                                        ).await
                                    }.await;
                                    if let Err(error) = windows {
                                        tracing::warn!(%error, "native windows unavailable; retaining flat facade shading");
                                    }
                                }
                            }
                        }
                        if renderer.native_windows_ready()
                            && let Err(error) = native_masonry_main::prepare(
                                &mut renderer, &mut masonry_source, &material_assets,
                            ).await
                        {
                            masonry_error = Some(format!("{error:#}"));
                            tracing::warn!(%error, "native masonry unavailable; retaining FlatLit source geometry");
                        }
                        if renderer.native_windows_ready() && let Err(error)=renderer.prepare_facade_materials().await {
                            tracing::warn!(%error,"combined facade preparation failed, retrying individual materials");
                        }
                        if renderer.native_windows_ready() && !renderer.native_metals_ready()
                            && let Err(error) = renderer.prepare_native_metals().await
                        {
                            metals_error = Some(format!("{error:#}"));
                            tracing::warn!(%error,"native metalwork unavailable; retaining FlatLit source geometry");
                        }
                        if renderer.native_windows_ready()
                            && let Err(error)=renderer.prepare_foot_shade().await {
                            foot_shade_error=Some(format!("{error:#}"));
                            tracing::warn!(%error,"native contact shade unavailable; preserving actual ground");
                        }
                        if renderer.native_windows_ready() && !renderer.native_finish_ready()
                            && let Err(error) = renderer.prepare_native_finish().await
                        {
                            finish_error = Some(format!("{error:#}"));
                            tracing::warn!(%error,"native facade finish unavailable; retaining FlatLit source geometry");
                        }
                        if renderer.native_windows_ready()
                            && let Err(error) = native_shop_signs_main::prepare(
                                &mut renderer, &mut shop_signs_source,
                            ).await
                        {
                            shop_signs_error = Some(format!("{error:#}"));
                            tracing::warn!(%error, "native shop signs unavailable; retaining FlatLit source geometry");
                        }
                        if renderer.native_windows_ready() && !renderer.native_paint_ready()
                            && let Err(error) = renderer.prepare_native_paint().await
                        {
                            paint_error = Some(format!("{error:#}"));
                            tracing::warn!(%error, "native paint unavailable; retaining FlatLit source geometry");
                        }
                        // Source ground relief/sky view: its atlas is group 2 of every
                        // ground material below, so it is prepared first, at the
                        // streaming page capacity on the actual map tile grid.
                        stage("gpu_lamps_facades");
                    if prepare_asphalt&&let Some(mvp)=&mvp{let i=&mvp.world.index;renderer.prepare_ground_relief(crate::streaming::GROUND_RELIEF_CAPACITY,[-i.origin[0],-i.origin[1],i.tile]).await.context("required Source ground relief/sky-view atlas")?;}
                        if prepare_asphalt && let Err(error)=native_asphalt_main::prepare(&mut renderer,&mut asphalt_source,&material_assets,render_samples,materials.asphalt.take()).await{asphalt_error=Some(format!("{error:#}"));tracing::warn!(%error,"native asphalt unavailable; retaining ground fallback");}
                        stage("gpu_asphalt");
                        let mut landmark_result=None;
                        if renderer.native_asphalt_ready() && let Err(error)=native_pavement_main::prepare(&mut renderer,&mut pavement_source,&material_assets,render_samples,materials.pavement.take(),&mut landmark_result).await{pavement_error=Some(format!("{error:#}"));tracing::warn!(%error,"native pavement unavailable; retaining ground fallback");}
                        if let Err(error)=native_passages_main::prepare(&mut renderer,&mut passage_source,&material_assets,render_samples,materials.passages.take()).await{passage_error=Some(format!("{error:#}"));tracing::warn!(%error,"native passage material unavailable; retaining blocked coarse scope");}
                        let landmarks=match landmark_result {Some(result)=>result,None=>renderer.prepare_native_landmarks(render_samples).await};
                        if let Err(error)=landmarks{tracing::warn!(%error,"native authored landmarks unavailable; retaining actual coarse IPR");}
                        if renderer.native_asphalt_ready() && let Err(error)=native_setts_main::prepare(&mut renderer,&mut setts_source,&material_assets,render_samples,materials.setts.take()).await{setts_error=Some(format!("{error:#}"));tracing::warn!(%error,"native setts unavailable; retaining ground fallback");}
                        if renderer.native_asphalt_ready()&&let Err(error)=renderer.prepare_land_use(render_samples).await{land_use_error=Some(format!("{error:#}"));tracing::warn!(%error,"native land patterns unavailable; retaining ground fallback");}
                        stage("gpu_ground_materials");
                        if renderer.native_asphalt_ready()&&let Err(error)=native_water_main::prepare(&mut renderer,&mut water_source,&material_assets,render_samples,materials.water.take()).await{water_error=Some(format!("{error:#}"));tracing::warn!(%error,"native mapped water unavailable");}
                        drop(materials);
                        if renderer.native_asphalt_ready()&&renderer.native_pavement_ready()&&let Err(error)=renderer.prepare_static_tram(render_samples).await{static_tram_error=Some(format!("{error:#}"));tracing::warn!(%error,"native static tram surfaces unavailable");}
                        if prepare_asphalt{renderer.prepare_precipitation(render_samples).await.context("required precipitation picture bank")?;renderer.prepare_umbrellas(umbrella_capacity.unwrap_or(1),render_samples).await.context("required Source umbrella picture bank")?;native_birds::prepare(&mut renderer,&material_assets).await?;}
                        let mut streets=match street_work {
                            Some(task)=>task.await.context("local street banks worker")?,
                            None=>native_materials::Streets::default(),
                        };
                        if prepare_asphalt&&let Err(error)=native_mapped_fences::prepare(&mut renderer,&mut mapped_fences_source,&material_assets,render_samples,streets.fences.take()).await{mapped_fences_error=Some(format!("{error:#}"));tracing::warn!(%error,"native mapped fences unavailable; retaining Source static panels");}
                        if let Some(decoded)=early.vegetation.take() {
                            street_vegetation_source=Some(decoded.context("required Source street vegetation")?);
                        }
                        if prepare_asphalt&&let Some(credit)=vegetation_credit.as_ref(){native_street_vegetation::prepare(&mut renderer,&mut street_vegetation_source,&material_assets,render_samples,credit).await.context("required Source street vegetation")?;}
                        drop(early);
                        drop(vegetation_credit);
                        if prepare_asphalt {
                            if let Some(task)=wood_cold {standing_wood=Some(task.await.context("Source treeWood worker")??);}
                            let wood=standing_wood.as_ref().context("Source treeWood cold CPU credit")?;
                            native_standing_trees::prepare(&mut renderer,&mut standing_source,&mut standing_pixels,wood,&mut streets,&material_assets,render_samples).await.context("required standing tree picture bank")?;
                        }
                        SourceProfile::BaseLightingAtmosphereNoPost
                    } else {
                        SourceProfile::BaseLightingNoPost
                    };
                    stage("gpu_streets");
                if show_loading {surface=native_loading::show(&proxy,sop_app::load_progress::Stage::Setup,&mut renderer,surface,&mut cold_poster).await?;}
                    let ready = renderer.prepare_source_scene_with_samples(
                        profile, &packet, render_samples,
                    ).await?;
                    stage("gpu_scene");
                    // Before the target: its bloom chain and sampled depth follow.
                    // Recovery reuses this order; failure keeps the plain grade.
                    if prepare_post {
                        let mut post = renderer.prepare_source_post(ready.sample_count(), prepare_ambient).await;
                        if !strict_manual_post&&prepare_ambient && let Err(error) = &post {
                            tracing::warn!(%error, "Source ambient shading unavailable; retaining post without it");
                            post = renderer.prepare_source_post(ready.sample_count(), false).await;
                        }
                        match post {
                            Ok(post) => renderer.install_source_post(post)?,
                            Err(error) if !strict_manual_post=>tracing::warn!(%error, "Source post unavailable; retaining plain grade output"),
                            Err(error)=>return Err(error.context("saved manual Quality requires its actual Source post owner")),
                        }
                    }
                    // Before the target too: its half-size mirror follows. Failure
                    // keeps the ground's own mirror of the sky (Source MIRROR = 0).
                    if prepare_mirror {
                        match renderer.prepare_source_mirror(ready.sample_count()).await {
                            Ok(mirror) => renderer.install_source_mirror(mirror)?,
                            Err(error) if !strict_manual_quality=>tracing::warn!(%error, "Source wet-street mirror unavailable; retaining the sky reflection"),
                            Err(error)=>return Err(error.context("saved manual Quality requires its actual wet-street mirror owner")),
                        }
                    }
                    // The river mirror owner (its camera and attachments; the water
                    // owns the sink). Failure keeps the water's sky and banks.
                    if prepare_river {
                        match renderer.prepare_source_river_mirror(ready.sample_count()).await {
                            Ok(river) => renderer.install_source_river_mirror(river)?,
                            Err(error) if !strict_manual_quality=>tracing::warn!(%error, "Source river mirror unavailable; retaining the water's sky and banks"),
                            Err(error)=>return Err(error.context("saved manual Quality requires its actual river mirror owner")),
                        }
                    }
                    let target = renderer
                        .prepare_source_target(
                            &ready,
                            target_extent,
                        )
                        .await?;
                    renderer.wait_source_preparation().await?;
                    if let Some(credit)=&mut target_credit{credit.prepared(&target)?;}
                    if let Some(credit)=&mut auxiliary_credit{credit.prepared_bytes(renderer.retained_manual_auxiliary_gpu_bytes()?)?;}
                    renderer.install_source_scene(ready)?;
                    if prepare_asphalt{let ironwork_assets=assets::Assets::new(&material_assets)?;native_street_ironwork::prepare(&mut renderer,&mut ironwork_source,&ironwork_assets,ironwork_cold).await.context("actual Source close ironwork")?;ironwork_credit.as_mut().context("ironwork candidate kit credit")?.prepared(&renderer)?;}
                    if prepare_asphalt{let castle_assets=assets::Assets::new(&material_assets)?;native_castle_horizon::prepare(&mut renderer,&mut castle_source,&castle_assets,castle_cold,castle_binding.context("castle accepted map binding")?).await.context("actual Source CastleHorizon")?;castle_credit.as_mut().context("castle candidate kit credit")?.prepared(&renderer)?;}
                    stage("gpu_post_shadows");
                    // Spray authenticates the actual installed Source scene.
                    // This same preparation order is reused for GPU recovery.
                    if prepare_asphalt {
                        let samples=renderer.source_scene().context("required Source effects scene")?.sample_count();
                        renderer.prepare_native_spray(samples).await.context("required Source tyre spray bank")?;
                        renderer.prepare_chimney_smoke(samples).await.context("required Source chimney vapour bank")?;
                        renderer.prepare_light_fx(samples).await.context("required Source LIGHT_FX bank")?;
                    }
                    // Source Streaks are made at startup whatever the setting
                    // (streaks.ts); a failure keeps the ground's own lamp mirror.
                    if prepare_asphalt && let Some(samples)=renderer.source_scene().map(|s|s.sample_count())
                        && let Err(error)=renderer.prepare_source_streaks(samples).await {
                        tracing::warn!(%error, "Source wet-street streaks unavailable");
                    }
                    // Source blinkers kit, prewarmed in this cold phase (also
                    // GPU recovery), never compiled during play. Its Queue
                    // invoice assumes the surface's own frame-latency bound.
                    if let Some(credit)=indicator_credit.as_mut() {
                        if u64::from(config.desired_maximum_frame_latency)+1>sop_render::navigation_indicators::QUEUE_IMAGES {
                            tracing::warn!("Source indicators: surface frame latency exceeds the funded Queue images; no kit");
                        } else {
                            match renderer.prepare_road_indicators().await {
                                Ok(())=>credit.prepared(&renderer)?,
                                // Nothing installed; the credit stays with this Gpu until it retires.
                                Err(error)=>tracing::warn!(%error,"Source indicators unavailable"),
                            }
                        }
                    }
                    Some(target)
                } else {
                    None
                };
                if streamed {
                    // Pipelines share this renderer's actual scene/light target.
                    // Tile workers publish standing geometry only after coverage
                    // and the unchanged cache budgets admit it.
                    let ready = renderer.prepare_native_wires().await?;
                    renderer.install_native_wires(ready)?;
                }
                stage("gpu_effects");
                if show_loading {surface=native_loading::show(&proxy,sop_app::load_progress::Stage::View,&mut renderer,surface,&mut cold_poster).await?;}
                if let Some(source) = stop_sign_source {
                    let ready = renderer.prepare_stop_signs(&source).await?;
                    renderer.install_stop_signs(ready, &source)?;
                }
                if let Some(source) = civilian_source {
                    let ready = if source_people_bank {
                        renderer.prepare_source_civilian_people(&source, 48).await?
                    } else {
                        renderer.prepare_city_avatars(&source, if cycle_source.is_some() {if inspector_requested{3}else{2}} else {1}).await?
                    };
                    if let Some(credit) = city_people_credit.as_mut() { credit.prepared(ready.retained_cpu_bytes(), usize::try_from(ready.retained_bytes())?)?;credit.actual_pose_queue(usize::try_from(ready.queue_bytes())?)?; }
                    renderer.install_city_avatars(ready, &source.source)?;
                    stage("gpu_civilian");
                }
                if let Some(source) = cycle_source {
                    let model = &mvp.as_ref().context("cycle foreground model absent")?.avatar;
                    let ready = renderer.prepare_city_cycles_with_ridden(&source.bodies, &source.parts,external_bike,source.ridden_wheels.as_ref()).await?;
                    renderer.install_city_cycles(ready, &source.bodies)?;
                    stage("gpu_cycles");
                    let ready = if let Some((capacity,budget))=&source_people {renderer.prepare_source_people(model,&source.figures,*capacity,budget).await?}else{renderer.prepare_simple_people(model,&source.figures).await?};
                    renderer.install_simple_people(ready, model)?;
                    let ready = renderer.prepare_ground_bags(&source.parts).await?;
                    renderer.install_ground_bags(ready, &source.parts)?;
                }
                if let Some(source) = people_source {
                    anyhow::ensure!(!renderer.simple_people_ready(), "two simple-person source owners");
                    let model = &mvp.as_ref().context("extra Crowd model absent")?.avatar;
                    let ready = if let Some((capacity,budget))=&source_people {renderer.prepare_source_people(model,&source.figures,*capacity,budget).await?}else{renderer.prepare_simple_people(model,&source.figures).await?};
                    renderer.install_simple_people(ready, model)?;
                }
                if street_crowd {
                    let source=assets::Assets::new(&material_assets)?;
                    let motion=source.read_bounded("rocketbox/crowd.bin.gz",3*1024*1024).await?;
                    let atlas=source.read_bounded("rocketbox/crowd.webp",1024*1024).await?;
                    renderer.prepare_street_crowd(&motion,&atlas).await?;
                }
                if let Some(credit)=simple_people_credit.as_mut(){renderer.wait_source_preparation().await?;credit.prepared(&renderer)?;}
                stage("gpu_people_and_transport");
                let mut near_traffic_error=None;
                let mut formed_sedan_error=None;
                let mut formed_coupe_error=None;
                let mut traffic_driver_error=None;
                let mut bin_error=None;
                let mut signal_head_error=None;
                let mut metro_error = None;
                if let Some(source)=near_traffic_source {
                    match renderer.prepare_near_city_cars(&source).await
                        .and_then(|ready|renderer.install_near_city_cars(ready,&source)) {
                        Ok(())=>{},
                        Err(error)=>{
                            near_traffic_error=Some(format!("{error:#}"));
                            tracing::warn!(%error,"near traffic GPU bank unavailable; retaining far bodies");
                        },
                    }
                }
                stage("gpu_city_cars");
                if let Some(recovery) = &city_picture_recovery {
                    recovery.prepare(&mut renderer).await.context("complete retained city picture recovery")?;
                }
                if renderer.near_city_cars_ready() && let Some(source)=traffic_driver_source {
                    match renderer.prepare_near_city_drivers(&source).await
                        .and_then(|ready|renderer.install_near_city_drivers(ready,&source)) {
                        Ok(())=>{},
                        Err(error)=>{
                            traffic_driver_error=Some(format!("{error:#}"));
                            tracing::warn!(%error,"near traffic drivers unavailable");
                        },
                    }
                }
                if source_lighting && renderer.near_city_cars_ready()
                    && let Some(source) = formed_sedan_source
                {
                    match renderer.prepare_formed_sedan(&source).await
                        .and_then(|ready| renderer.install_formed_sedan(source, ready))
                    {
                        Ok(()) => {},
                        Err(error) => {
                            formed_sedan_error=Some(format!("{error:#}"));
                            tracing::warn!(%error,"formed Sedan unavailable; retaining prepared source body");
                        }
                    }
                }
                if source_lighting && renderer.near_city_cars_ready()
                    && let Some(source) = formed_coupe_source
                {
                    match renderer.prepare_formed_coupe(&source).await
                        .and_then(|ready| renderer.install_formed_coupe(source, ready))
                    {
                        Ok(()) => {},
                        Err(error) => {
                            formed_coupe_error=Some(format!("{error:#}"));
                            tracing::warn!(%error,"formed Coupe unavailable; retaining prepared source body");
                        }
                    }
                }
                if let Some(source) = bin_source {
                    match renderer.prepare_furniture_bins(&source.model, &source.atlas).await
                        .and_then(|ready| renderer.install_furniture_bins(&source.model, &source.atlas, ready)) {
                        Ok(()) => {},
                        Err(error) => bin_error = Some(format!("{error:#}")),
                    }
                    if bin_error.is_none(){match renderer.prepare_furniture_benches(&source.benches).await.and_then(|ready|renderer.install_furniture_benches(&source.benches,ready)){Ok(())=>{},Err(error)=>bin_error=Some(format!("bench material/model: {error:#}")),}}
                }
                if prepare_terraces {
                    let (geometry,markets)=tokio::task::spawn_blocking(||->Result<_>{
                        Ok((sop_world::terraces::geometry()?,sop_world::terraces::market_geometry()?))
                    }).await??;
                    renderer.prepare_terraces(&geometry,&markets,render_samples).await.context("Source terraces")?;
                    if prepare_festive{
                        let models=tokio::task::spawn_blocking(sop_render::umbrellas::festive::load).await??;
                        renderer.prepare_festive(models,render_samples).await.context("Source Christmas markets")?;
                    }
                }
                if let Some(source) = signal_head_source {
                    match renderer.prepare_signal_heads(&source).await
                        .and_then(|ready| renderer.install_signal_heads(&source, ready)) {
                        Ok(()) => {},
                        Err(error) => signal_head_error = Some(format!("{error:#}")),
                    }
                }
                if let Some(source) = metro_source {
                    match renderer.prepare_metro_markers(&source).await
                        .and_then(|ready| renderer.install_metro_markers(ready, &source))
                    {
                        Ok(()) => {},
                        Err(error) => metro_error = Some(format!("{error:#}")),
                    }
                }
                if let Some(credit)=probe_credit&&renderer.car_probe_supported(){
                    let at=Instant::now();
                    if trace_preparation {
                        tracing::info!(generation, requested_probe, "preparing car reflection probe");
                    }
                    renderer.prepare_car_probe(credit).await?;
                    startup.span("mirror_probe_within_retained_actors",at,None);
                }
                stage("gpu_retained_actors");
                renderer.set_profiling(profiling, repeat);
                let surface = surface.reclaim(&mut renderer).await?;
                if !show_loading {surface.configure(&renderer.device, &config);}
                let info = renderer.adapter.get_info();
                let software_graphics = native_start_screen::software_adapter(info.device_type, &info.name);
                let surface = native_surface::Surface::new(surface,info.backend,config.present_mode,dx_wait)?;
                stage("gpu_surface_ready");
                let depth = if source_target.is_some() {
                    None
                } else {
                    Some(
                        renderer
                            .texture(config.width, config.height, true)
                            .create_view(&Default::default()),
                    )
                };
                let (parking_picture_cpu, parking_picture_gpu) = city_picture_recovery.take()
                    .map(native_parking_picture::Recovery::into_loans).unwrap_or_default();
                Ok(Gpu {
                    software_graphics,
                    minimap_publication: Default::default(),
                    renderer,
                    surface,
                    config,
                    depth,
                    source_target,resolution,device_ratio,target_credit,target_failed_credit:None,aa_failed_credit:None,auxiliary_credit,auto_metrics,
                    sky_source,
                    display_source,
                    facade_atlas_source,
                    masonry_source,
                    asphalt_source,water_source,water_error,
                    pavement_source,
                    passage_source,
                    setts_source,
                    ironwork_source,ironwork_credit,castle_source,castle_credit,
                    setts_error,land_use_error,street_vegetation_source,mapped_fences_source,mapped_fences_error,static_tram_error,
                    standing_source,standing_pixels,standing_wood,standing_error,
                    pavement_error,
                    passage_error,
                    asphalt_error,
                    masonry_error,
                    metals_error,
                    finish_error,
                    foot_shade_error,
                    paint_error,
                    shop_signs_source,
                    shop_signs_error,
                    near_traffic_error,
                    formed_sedan_error,
                    formed_coupe_error,
                    bin_error,
                    signal_head_error,
                    metro_error,
                    traffic_driver_error,
                    city_people_credit,foreground_credit,foreground_candidate_credit:None,bridge_programs:Default::default(),donor_credit:None,service_credit:std::array::from_fn(|_|None),service_candidate_credit:std::array::from_fn(|_|None),simple_people_credit,
                    police_credit:None,police_air_credit:None,police_air_failed_credit:None,
                    indicator_credit,
                    parking_picture_cpu,parking_picture_gpu,
                })
            }
            .await;
            let event = match result {
                Ok(gpu) => Event::Ready(generation, Box::new(gpu)),
                Err(e) => Event::Failed(Some(generation), format!("{e:#}")),
            };
            let _ = proxy.send_event(event);
        });
    }
    fn set_camera(&mut self, mode: &str) {
        if let Some(scene) = &self.scene {
            let mut camera = scene.camera(mode == "eye");
            if self.options.at.len() == 2 {
                let [x, y] = [self.options.at[0], self.options.at[1]];
                let b = scene.tile.r#box;
                let h = scene.grid.sample(x - b[0], y - b[1]);
                let delta = [
                    x - camera.target[0],
                    h - camera.target[1],
                    -y - camera.target[2],
                ];
                if mode == "eye" {
                    camera = Camera {
                        eye: [x, h + 1.6, -y],
                        target: [x + 40.0, h + 1.6, -y - 25.0],
                        up: [0.0, 1.0, 0.0],
                        fov: 55.,
                        near: 0.1,
                    };
                } else {
                    for (k, d) in delta.iter().enumerate() {
                        camera.eye[k] += d;
                        camera.target[k] += d;
                    }
                }
            }
            if mode == "top" {
                camera.eye = [
                    camera.target[0],
                    camera.target[1] + sop_core::camera::WALK_CAMERA_HEIGHT,
                    camera.target[2] + 0.001,
                ];
                camera.up = [0.0, 0.0, -1.0];
                camera.fov = sop_app::overhead_zoom::OVERHEAD_FOV;
            }
            if mode == "eye" {
                let bearing = self.options.heading.to_radians();
                camera.target = [
                    camera.eye[0] + bearing.sin() * 40.0,
                    camera.eye[1],
                    camera.eye[2] - bearing.cos() * 40.0,
                ];
            }
            self.camera = Some(camera);
        }
    }
    fn update_city_view(
        gpu: Option<&mut Gpu>,
        traffic: Option<&native_traffic::NativeTraffic>,
        bridge: Option<&native_motion_bridge::NativeMotionBridge>,
        parking:Option<&native_parking_registry::Registry>,
        scratch: &mut Vec<sop_render::near_city_cars::Instance>,
        driver_roles: &mut Vec<sop_render::near_city_drivers::DriverInstance>,
        view: CityView<'_>,
    ) -> Result<()> {
        let CityView { areas, ground, .. } = view;
        let Some(gpu) = gpu else {
            return Ok(());
        };
        // Clear the previous original-body mask before publishing any city
        // cohort. Re-enable it only after that cohort clears its own city mask.
        let source_id=gpu.renderer.source_hatch_id();
        if !gpu.renderer.city_cars_ready() {
            gpu.renderer.set_original_hatch_cockpit(false)?;
            anyhow::ensure!(
                !matches!(view.cockpit, Some(CockpitBody::City(id)) if source_id!=Some(id)),
                "city cockpit requires the actual prepared family"
            );
            if matches!(view.cockpit, Some(CockpitBody::OriginalHatch)) {
                gpu.renderer.set_original_hatch_cockpit(true)?;
            }
            return Ok(());
        }
        anyhow::ensure!(
            traffic.is_some() == bridge.is_some(),
            "city presentation owners disagree"
        );
        let camera = view.camera.context("city render camera absent")?;
        let aspect = view.width.max(1) as f32 / view.height.max(1) as f32;
        if !view.held {
            let _gather = native_cpu_phase("city_car_instances");
            scratch.clear();
            for p in traffic
                .zip(bridge)
                .into_iter()
                .flat_map(|(t, b)| b.merged_poses(t))
            {
                if source_id==Some(p.id) || !p.class.ordinary() || view.player.is_some_and(|player| player.id() == p.id) || !view.peers.pose(p) {
                    continue;
                }
                anyhow::ensure!(scratch.len() < scratch.capacity(), "near traffic actual paid host instance budget");
                let on = view.lamps_on && !(p.loose && p.vx.hypot(p.vy) < 0.5);
                let lamps = u32::from(p.broken)
                    + if on { 16 } else { 0 }
                    + if p.braking && !p.loose {
                        64
                    } else if on {
                        32
                    } else {
                        0
                    };
                let lamps = match ground {
                    Some(g) => areas.pack(p.id.encoded(), [p.x, p.y], lamps, g)?,
                    None => lamps,
                };
                scratch.push(sop_render::near_city_cars::Instance {
                    id: p.id,
                    class: p.class,
                    model: p.transform.render_matrix(),
                    paint: p.paint,
                    lamps,
                    position: [p.x, p.y],
                    heading: p.h,
                    forward_speed: p.vx * p.h.cos() + p.vy * p.h.sin(),
                    angular_velocity: p.angular_velocity,
                    occupied: !p.loose || p.seated_after_crash,
                    wheel_picture: p.wheel_picture.map(Into::into),
                });
            }
            for p in parking.into_iter().flat_map(|r| r.parked_instances(view.peers)) {
                if source_id == Some(p.id) || !p.class.ordinary()
                    || view.player.is_some_and(|player| player.id() == p.id)
                {
                    continue;
                }
                anyhow::ensure!(scratch.len() < scratch.capacity(), "near traffic actual paid host instance budget");
                let lamps = match ground {
                    Some(g) => areas.pack(p.id.encoded(), p.position, p.lamps, g)?,
                    None => p.lamps,
                };
                scratch.push(sop_render::near_city_cars::Instance { lamps, ..*p });
            }
        }
        // Refuse a genuinely dense selection before changing any accepted
        // cockpit/body mask or uploading a partial picture.
        let capacity = native_cpu_phase("city_car_capacity");
        gpu.renderer.preflight_city_car_near(camera,sop_render::near_city_cars::NearView{street:view.street,reach:view.car_reach,cockpit:None},scratch.iter().map(|p|sop_render::city_cars::capacity::Selection{id:Some(p.id),position:p.position,ordinary:p.paint[3]==1.&&p.lamps&128==0}),view.player)?;
        drop(capacity);
        gpu.renderer.set_original_hatch_cockpit(false)?;
        gpu.renderer.source_hatch_cockpit(match view.cockpit{Some(CockpitBody::City(id))if source_id==Some(id)=>Some(id),_=>None})?;
        if gpu.renderer.near_city_cars_ready() {
            let picture = native_cpu_phase("city_car_buffers");
            gpu.renderer.update_city_cars_with_player_and_weather(
                camera,
                aspect,
                sop_render::near_city_cars::NearView {
                    street: view.street,
                    reach: view.car_reach,
                    cockpit: match view.cockpit {
                        Some(CockpitBody::City(id)) if source_id!=Some(id) => Some(id),
                        _ => None,
                    },
                },
                scratch,
                view.player,
                sop_render::formed_sedan::Weather::new(
                    view.weather.wet as f32,
                    view.weather.cover as f32,
                )?,
            )?;
            drop(picture);
            if gpu.renderer.near_city_drivers_ready() {
                if !view.held{driver_roles.clear();
                for p in traffic.into_iter().flat_map(|t| t.poses()) {
                    if source_id==Some(p.id) || !p.class.ordinary() || view.player.is_some_and(|player| player.id() == p.id) || !view.peers.pose(p) {
                        continue;
                    }
                    anyhow::ensure!(driver_roles.len() < 1024, "traffic driver host role budget");
                    driver_roles.push(sop_render::near_city_drivers::DriverInstance {
                        id: p.id,
                        role: sop_render::near_city_drivers::DriverRole::Civilian,
                    });
                }
                if let Some(p) = view.entry.as_ref()
                    && view.player.is_some_and(|body| body.id() == p.id && body.near())
                {
                    anyhow::ensure!(driver_roles.len() < driver_roles.capacity(), "entry driver role budget");
                    driver_roles.push(sop_render::near_city_drivers::DriverInstance {
                        id: p.id, role: sop_render::near_city_drivers::DriverRole::Entering,
                    });
                }
                }
                gpu.renderer.update_near_city_drivers(driver_roles)?;
                if let Some(p) = view.entry && let Some(s) = gpu.renderer.near_city_entry_seat()
                    && s.id == p.id
                {
                    p.driver.remember_seat(s.donor, s.seat);
                }
            }
            if matches!(view.cockpit, Some(CockpitBody::OriginalHatch)) {
                gpu.renderer.set_original_hatch_cockpit(true)?;
            }
            return Ok(());
        }
        anyhow::ensure!(
            !matches!(view.cockpit, Some(CockpitBody::City(id)) if source_id!=Some(id)),
            "city cockpit requires the actual near family"
        );
        gpu.renderer.update_city_cars(
            camera,
            aspect,
            scratch.iter().map(|p|sop_render::city_cars::Instance{class:p.class,paint:p.paint,model:p.model}),
        )?;
        if matches!(view.cockpit, Some(CockpitBody::OriginalHatch)) {
            gpu.renderer.set_original_hatch_cockpit(true)?;
        }
        Ok(())
    }
    fn capture(&mut self, path: &Path) -> Result<()> { self.capture_frame(path,false) }
    fn capture_photo(&mut self, path: &Path) -> Result<()> { self.capture_frame(path,true) }
    fn capture_frame(&mut self,path:&Path,clean:bool)->Result<()>{self.capture_frame_sink(path,clean,None,false)}
    fn random_stream_status(&self) -> serde_json::Value {
        serde_json::json!({
            "session": {"seed":self.options.test_session_seed.unwrap_or(11), "state":self.random.state(), "draws":self.random.draws()},
            "transit": self.transit_random.status(),
            // JavaScript integers cannot represent every launch draw.
            "place_entropy": self.start.place.launch_entropy().map(|n| n.to_string()),
        })
    }

    fn capture_frame_sink(&mut self, path: &Path, clean: bool, feedback:Option<&mut Vec<u8>>, all_street_chunks:bool) -> Result<()> {
        anyhow::ensure!(!self.manual_quality_pending(),"manual Quality transaction retains accepted canvas; capture after publication or rollback");
        anyhow::ensure!(self.presentation_frame_ready,"native presentation is preparing; retained packets do not yet share the current camera");
        if let Some(gpu)=&self.gpu&& !gpu.renderer.source_simple_queue_ready(){self.runtime.block_on(gpu.renderer.wait_source_preparation())?;}
        let render_detail=self.render_models();
        let model_reach=self.model_quality().car_reach as f32;
        let life_size=self.render_life_size();
        let street_surface=self.render_detail();
        self.update_bins()?;
        self.update_signal_heads()?;
        self.refresh_street_lamps(0.);
        self.update_metro_markers()?;
        self.update_standing_trees(self.standing_tree_cut()?)?;
        let dimensions = self
            .gpu
            .as_ref()
            .map(|g| (g.config.width, g.config.height))
            .context("GPU not ready")?;
        let ground = self.mvp.as_ref().map(|m| GroundView::new(&m.world, self.streaming.as_ref()));
        let city_held=self.population_picture_held()?;
        let peers=self.street_lamps.peer_view(self.scene_epoch,self.source_cutaway_picture().cut_option());
        Self::update_city_view(
            self.gpu.as_deref_mut(),
            self.city_traffic.as_ref(),
            self.city_motion.as_ref().map(|(_, b)| b),
            self.parking.live.as_deref(),
            &mut self.near_instances,
            &mut self.traffic_driver_roles,
            CityView {
                held:city_held, peers,
                entry:self.traffic_take.pending.as_deref_mut().filter(|_| self.game.boarding.entry_driver && !self.game.driving),
                areas: &mut self.car_areas,
                ground: ground.as_ref(),
                cockpit: self.cockpit.map(|c| c.body),
                weather: self.progress.weather.conditions(),
                player: self.controlled_view.packet(),
                camera: self.camera,
                width: dimensions.0,
                height: dimensions.1,
                street: render_detail,
                car_reach: model_reach,
                lamps_on: self
                    .lighting_state
                    .map_or(self.progress.clock.night(), |s| s.dark > 0.005),
            },
        )?;
        Self::render_city_people(
            self.gpu.as_deref_mut(),
            self.crowd_visuals.as_ref(),
            self.cycle_visuals.as_mut(),
            self.people_visuals.as_ref(),self.police.inspector.as_ref(),
            self.mvp.as_deref(),
            self.cycle_error.as_deref(),
            self.foreground_bodies.as_ref(),
            render_detail, life_size,
            self.lighting_state
                .map_or(self.progress.clock.night(), |s| s.dark > 0.005),
            (&mut self.car_areas,ground.as_ref()),
        )?;
        self.refresh_umbrella_picture()?;
        self.refresh_birds(0.)?;
        self.refresh_seasonal_streets(0.)?;
        self.refresh_vehicle_light_picture()?;self.refresh_car_shade_picture()?;
        // Source streaks for exactly the camera this capture draws.
        self.refresh_streaks();
        self.refresh_car_environment();
        self.refresh_street_vegetation()?;
        self.refresh_fallen_fences()?;
        let page_view=self.street_view_descriptor(self.graphics_settings.inputs().view)?;
        let overhead = self.source_overhead_history()?;
        if let Some(gpu)=&mut self.gpu{gpu.renderer.source_page_view_with_overhead(page_view, overhead);}
        let gpu = self.gpu.as_ref().context("GPU not ready")?;
        let r = &gpu.renderer;
        anyhow::ensure!(!clean || r.source_scene().is_some(),"Photo clean framebuffer requires the actual source scene");
        let (width, height) = (gpu.config.width, gpu.config.height);
        let (texture, capture_format, source_capture_target, capture_draw) = if r.source_scene().is_some() {
            let extent = gpu.render_extent()?;
            let target=gpu.source_target.as_ref().context("capture actual current Source target unavailable")?;
            let texture = r.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("encoded source capture UNORM"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let packet = if self.options.source_atmosphere {
                lighting::sky_frame_with_surfaces(
                    self.sky_state.as_ref().context("source sky absent")?,
                    self.camera.context("source sky camera absent")?,
                    extent,
                    self.progress.weather.conditions().wet as f32,
                    lighting::paint_input(&self.progress).ok(),
                    native_asphalt_main::input(&self.progress,street_surface).and_then(|i|i.with_visual_time(self.weather.borrow().time)).ok(),
                )?
            } else {
                lighting::frame(
                    self.lighting_state
                        .as_ref()
                        .context("source frame absent")?,
                )?
            };
            let packet=self.cutaway_packet(packet)?.with_building_view(self.graphics_settings.ground(),self.graphics_settings.inputs().roofs,self.options.clutter.unwrap_or(self.graphics_settings.inputs().clutter),self.render_models());
            let packet=self.charles_arches_packet(packet)?;
            let packet=self.charles_statues_packet(packet)?;
            let packet=self.charles_stone_packet(packet)?;
            let packet=self.street_lamp_packet(packet)?;
            let packet=self.land_use_packet(packet)?;
            let packet=self.road_signs_packet(packet)?;
            let packet=self.mapped_fence_packet(packet)?;
            let packet=self.street_vegetation_packet(packet)?;
            let packet=self.static_tram_packet(packet)?;let packet=self.water_packet(packet)?;
            let packet=self.weather_packet(packet,extent)?;
            let packet=self.sun_shadow_packet(packet,extent)?;
            // The Source canvas capture is the post-processed picture.
            let packet=self.post_packet_for(packet,extent,Some(target))?;
            let packet=self.mirror_packet_for(packet,extent,Some(target))?;
            // Its own river picture for exactly this camera and drawing buffer.
            let packet=self.river_packet_for(packet,extent,true)?;
            let packet=packet.with_all_street_chunks(all_street_chunks).with_screen_fade(if clean{0.}else{self.police.fade_at(self.launched.elapsed().as_secs_f64())})?.with_overlays(if clean {sop_render::source_scene::SourceOverlays::None}else{self.photo_overlays()}).with_metro_ride(self.metro_trip.trip.is_some()).with_navigation_map(self.navigation_map.active());
            let draw = r.draw_source_frame(
                target,
                OutputAttachment {
                    view: &view,
                    extent:extent.viewport(),
                    format: OutputFormat::Rgba8Unorm,
                },
                self.camera.context("no camera")?,
                &packet,
            )?;
            tracing::debug!(
                temporary_hdr_bytes = 0,
                reused_world_target_bytes=target.resource_bytes(),
                retained_window_hdr_bytes = gpu.source_target.as_ref().map(|t| t.texture_bytes()),
                "reused accepted Source capture target"
            );
            (
                texture,
                wgpu::TextureFormat::Rgba8Unorm,
                Some(target),
                Some(draw),
            )
        } else {
            let texture = r.texture(width, height, false);
            let depth = r.texture(width, height, true);
            r.draw(
                &texture.create_view(&Default::default()),
                &depth.create_view(&Default::default()),
                self.camera.context("no camera")?,
                width,
                height,
            );
            (texture, r.format, None, None)
        };
        let stride = (width * 4).div_ceil(256) * 256;
        let pixel_bytes = u64::from(stride) * u64::from(height);
        // QA capture only. Normal Photo/feedback and legacy non-Cache captures
        // keep their existing path; no invented credit for a missing owner.
        let hdr_preflight=if !clean&&source_capture_target.is_some_and(ReadySourceTarget::primary_hdr_readback_supported){
            Some(r.primary_hdr_capture_plan(source_capture_target.expect("checked Source target"),capture_draw.as_ref().is_some_and(|d|d.post_passes>0)))
        }else{None};
        let hdr_plan_failed=hdr_preflight.as_ref().is_some_and(Result::is_err);
        let hdr_plan=hdr_preflight.and_then(Result::ok);
        let hdr_charge=hdr_plan.as_ref().and_then(|p|self.streaming.as_ref().and_then(|s|native_capture_hdr::Charge::reserve(&s.cache,p.readback_bytes()).ok()));
        let hdr_plan=if hdr_charge.is_some(){hdr_plan}else{None};
        let readback_bytes=pixel_bytes.checked_add(hdr_plan.as_ref().map_or(0,|p|p.readback_bytes() as u64)).context("capture readback byte overflow")?;
        let buffer = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture readback"),
            size: readback_bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = r.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: Default::default(),
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        if let Some(plan)=&hdr_plan{r.copy_primary_hdr_samples(source_capture_target.expect("funded Source capture target"),plan,&mut encoder,&buffer,pixel_bytes)?;}
        let hdr_hold = hdr_charge.as_ref().map(|c| c.hold(&r.queue));
        r.queue.submit([encoder.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // Timeout/cancel cannot refund the raw readback's real loan
                // before this same map completion/device cancellation.
                if let Some(hold) = hdr_hold { hold.mapped(result.is_ok()); }
                let _ = send.send(result);
            });
        r.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(10)),
            })
            .context("capture GPU wait")?;
        recv.recv().context("capture callback")??;
        let mapped = buffer.slice(..).get_mapped_range()?;
        let hdr_snapshot = hdr_plan.as_ref().map(|p| p.decode(&mapped[pixel_bytes as usize..])).transpose()?;
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for row in mapped[..pixel_bytes as usize].chunks_exact(stride as usize) {
            pixels.extend_from_slice(&row[..width as usize * 4]);
        }
        if matches!(
            capture_format,
            wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm
        ) {
            for p in pixels.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
        }
        drop(mapped);
        buffer.unmap();
        if let Some(output)=feedback {native_feedback::picture(&pixels,width,height,output)?;return Ok(());}
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let mut encoder = png::Encoder::new(
            std::io::BufWriter::new(if clean {std::fs::OpenOptions::new().write(true).create_new(true).open(path)?}else{std::fs::File::create(path)?}),
            width,
            height,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer=encoder.write_header()?;
        writer.write_image_data(&pixels)?;writer.finish()?;
        if clean {
            self.photo_export=Some(serde_json::json!({"path":path,"width":width,"height":height,"draw":capture_draw,"hud_omitted":true,"minimap_omitted":true,"full_framebuffer":true}));
            return Ok(());
        }
        let camera = self.camera.context("no camera")?;
        let mut record = if let Some(mvp) = &self.mvp {
            serde_json::json!({"area":mvp.world.index.area,"built":mvp.world.index.built,"tiles":mvp.world.tiles.len(),"terrain_triangles":mvp.world.terrain_triangles,"building_triangles":mvp.world.building_triangles,"surface_triangles":mvp.world.surface_triangles,"game":self.game})
        } else {
            let scene = self.scene.as_ref().context("no scene")?;
            serde_json::json!({"area":scene.index.area,"built":scene.index.built,"tile":[scene.tile.i,scene.tile.j],"box":scene.tile.r#box,"terrain_triangles":scene.terrain_triangles,"building_triangles":scene.building_triangles})
        };
        record["all_street_chunks"]=all_street_chunks.into();
        record["photo"]=self.photo_status();
        record["metro_trip"]=self.metro_trip_status();record["police"]=self.police_status();record["player_air"]=self.player_air_status();record["medical"]=self.medical_status();record["refuse"]=self.refuse_status();record["heavy_roads"]=self.heavy_road_status();record["fire"]=self.fire_status();
        record["lane_assist"]=self.lane_assist.status();record["satnav"]=self.satnav_status();record["navigation_map"]=self.navigation_map_status();record["navigation_line"]=self.navigation_line.status();record["navigation_line"]["error"]=serde_json::json!(self.navigation_line_error);record["navigation_line"]["render"]=serde_json::json!(self.gpu.as_ref().and_then(|g|g.renderer.navigation_route_status()));record["navigation_indicators"]=self.navigation_indicators_status();
        record["camera"] = serde_json::json!({"eye":camera.eye,"target":camera.target,"up":camera.up,"fov":camera.fov,"near":camera.near});
        record["size"] = serde_json::json!([width, height]);
        record["frames"] = self.frames.into();
        record["test_render_hz"] = serde_json::json!(self.options.test_render_hz);
        record["traffic"] = serde_json::json!({"state":self.city_traffic.as_ref().map(|t|t.status()),
            "poses":self.city_traffic.as_ref().map(|t|t.poses()),"cycle_poses":self.city_motion.as_ref().map(|(_,b)|b.traffic_cycle_poses()),"render":r.city_car_status(),
            "gpu_buffer_bytes":r.retained_city_car_buffer_bytes(),"gpu_texture_bytes":r.retained_city_car_texture_bytes(),"render_cpu_bytes":r.retained_city_car_cpu_bytes()});
        record["traffic_signals"] = self.traffic_signals.status();
        record["stopped_scene"]=self.scene_stop.status();
        record["parking"]=self.parking.status([self.game.walker.x,self.game.walker.y],self.city_motion.as_ref().map(|(m,_)|m));
        record["street_lamps"]=self.street_lamp_status();
        record["signal_heads"] = self.signal_heads_status();
        record["presentation_frame_ready"] = self.presentation_frame_ready.into();
        record["metro_markers"] = self.metro_status();
        record["motion"] = self.city_motion.as_ref().map(|(m, b)| b.status(m)).into();
        record["crowd"] = self.crowd_status();
        record["extra_people"] = self.people_status();
        record["mission_places"] = self.mission_places_status();
        record["taxi_mission"] = self.mission_status();
        record["route_navigation"] = self.streaming.as_ref().map(Streaming::navigation_route_status).into();
        record["startup_stock"] = self.startup_stock.as_ref().map(|s|s.status()).into();
        record["near_traffic"] = self.near_traffic_status();
        record["cycles"] = self.cycle_status();
        record["departures"] = self.departures_status();
        record["funicular"]=self.funicular_status();record["ferry"]=self.ferry_status();record["boat"]=self.boat_status();
        record["stop_waiting"]=self.stop_waiting.status();record["stop_waiting"]["requested"]=self.options.stop_waiting.into();
        record["player_vehicle"] = self.player_vehicle_status();
        record["cycle_take"] = self.cycle_take.status();
        record["minimap"] = self.minimap_status();
        record["hud"] =
            serde_json::json!({"state":r.hud_status(),"cpu_bytes":r.retained_hud_cpu_bytes()});
        record["traffic_audio"] = self.traffic_audio.status(self.sound.as_ref());
        record["audio_preferences"] = self.audio_preferences_status();
        record["first_person_settings"] = self.first_person_status();
        record["settings"] = self.settings_status();
        record["start_screen"] = self.start_screen_status();
        if self.options.test_port.is_some() {
            record["random_streams"] = self.random_stream_status();
        }
        record["contact_audio"] = self.contact_audio.status(self.sound.as_ref());
        record["vehicle_damage"] = self.vehicle_damage_status();
        record["adapter"] = format!("{:?}", r.adapter.get_info()).into();
        record["profile"] = format!("{:?}", r.capabilities.profile).into();
        record["capture_draw"] = serde_json::to_value(capture_draw)?;
        record["stone_material"] = serde_json::json!({"ready":r.native_stone_ready(),"gpu_bytes":r.retained_native_stone_bytes(),"chunks":r.world_stone_chunks()});
        record["display_material"] = serde_json::json!({"ready":r.native_displays_ready(),"gpu_bytes":r.retained_native_display_bytes(),"chunks":r.world_display_chunks(),
            "cpu_bytes":self.display_source.as_ref().map(|s|s.retained_cpu_bytes())});
        record["masonry_material"] = self.masonry_status();
        record["metal_material"] = self.metals_status();
        record["finish_material"] = self.finish_status();
        record["asphalt_material"] = self.asphalt_status();
        record["pavement_material"] = self.pavement_status();
        record["passages"] = self.passage_status();
        record["paved_material"] = self.setts_status();
        record["land_use_material"]=self.land_use_status();
        record["mapped_fences"]=self.mapped_fence_status();
        record["street_detail"]=self.street_vegetation_status();
        record["static_tram"]=self.static_tram_status();record["mapped_water"]=self.water_status();
        record["weather_fx"]=self.weather_status();
        record["spray_sample"]=self.capture_spray_rows().into();
        record["skid_sample"]=self.capture_skid_rows().into();
        record["ironwork"]=self.street_ironwork_status();
        record["castle_horizon"]=self.castle_horizon_status();
        record["standing_trees"]=self.standing_tree_status();
        record["foot_shade"] = self.foot_shade_status();
        record["shelters"]=self.streaming.as_ref().map(|s|s.shelter_status(self.fire.particles.as_deref())).into();
        record["sheds"]=self.streaming.as_ref().map(Streaming::shed_status).into();
        record["sports_ground"]=self.streaming.as_ref().map(Streaming::sports_status).into();
        record["utility_covers"]=self.streaming.as_ref().map(Streaming::utility_status).into();
        record["traffic_signs"]=self.streaming.as_ref().map(|s|s.road_signs_status(Some(r))).into();
        record["landmarks"]=self.streaming.as_ref().map(|s|s.landmark_status()).into();
        record["sun_shadows"]=serde_json::json!({"gpu":r.sun_shadow_status(u64::from(self.scene_epoch)),"coverage":self.streaming.as_ref().map(|s|s.sun_shadow_status(self.scene_epoch))});
        record["landmark_pages"]=serde_json::to_value(r.landmark_pages_status()).expect("serializable landmark page status");
        record["close_facades"]=self.streaming.as_ref().map_or(serde_json::Value::Null,|s|s.close.status(&s.cache));
        if record["close_facades"].is_object(){record["close_facades"]["board_gpu_bytes"]=r.frontage_board_buffer_bytes().into();record["close_facades"]["board_materials_ready"]=r.close_materials_ready().into();}
        record["paint_material"] = self.paint_status();
        record["shop_sign_material"] = self.shop_signs_status();
        record["window_material"] = serde_json::json!({"ready":r.native_windows_ready(),"gpu_bytes":r.retained_native_window_bytes(),"chunks":r.world_atlas_chunks(),"shell_chunks":r.world_shell_chunks(),
            "cpu_bytes":self.facade_atlas_source.as_ref().map(|s|s.retained_cpu_bytes())});
        record["scene_samples"] = r.source_scene().map(|s| s.sample_count()).into();
        record["capture_reuses_window_target"] = source_capture_target.is_some().into();
        record["capture_samples"] = source_capture_target
            .map(|s| s.sample_count())
            .into();
        record["traffic_bodies_cpu_bytes"] = self
            .mvp
            .as_ref()
            .and_then(|m| m.traffic_bodies.as_ref())
            .map(|b| b.retained_bytes())
            .into();
        record["lifecycle_step"] = self.smoke_step.into();
        if let Some(poses) = &self.poses {
            record["pose_cpu_bytes"] = poses.retained_bytes().into();
        }
        record["actor_texture_gpu_bytes"] = r.retained_actor_texture_bytes().into();
        record["hatch_active"] = r.hatch_active().into();
        record["hatch_pose_ready"] = r.hatch_pose_ready().into();
        record["charles_arches"]=self.charles_arches_status();
        record["charles_statues"]=self.charles_statues_status();
        record["charles_stone"]=self.charles_stone_status();
        record["source_hatch"] = serde_json::json!({"id":r.source_hatch_id(),"binding_ready":r.source_hatch_ready(),"extra_gpu_bytes":sop_render::hatch::HATCH_INSTANCE_GPU_BYTES,"extra_cpu_invoice":sop_render::hatch::hatch_instance_cpu_bytes(),"view_bytes":self.source_hatch.as_ref().map(|_|native_source_hatch::State::bytes())});
        record["detailed_avatar"] = self.detailed_avatar_status();
        record["game_hud"] = self.game_hud_status();
        record["trams"] = self.tram_status();
        record["taxi"] = self.taxi.status(self.city_traffic.as_ref());
        record["buses"] = self.bus_status();
        record["tram_audio"]["live_producer"]=self.tram_service.owner.is_some().into();
        record["controls_help"] = self.controls_help.status();
        record["pointer_ui"]=self.pointer_status();
        record["source_links"]=self.source_links.status();
        record["native_build"]=native_build_identity::value();
        record["shared_bikes"]=self.shared_bikes_status();
        record["cockpit"] = self.cockpit_status();
        record["shared_lighting"] = self.lighting_status();
        record["retained_texture_bytes"] = r.retained_texture_bytes().into();
        record["capture_hdr_texture_bytes"] = source_capture_target
            .map_or(0, ReadySourceTarget::texture_bytes)
            .into();
        record["capture_post_texture_bytes"] = source_capture_target
            .map_or(0, ReadySourceTarget::post_texture_bytes)
            .into();
        record["capture_primary_hdr_omission"] = if source_capture_target.is_some() && hdr_charge.is_none() {
            serde_json::json!(if !source_capture_target.is_some_and(ReadySourceTarget::primary_hdr_readback_supported) {"diagnostic format COPY_SRC unsupported; PNG unchanged"}else if hdr_plan_failed {"diagnostic checked HDR/bloom layout unsupported; PNG unchanged"}else if self.streaming.is_some() {"diagnostic temporary CPU/GPU credit unavailable; PNG unchanged"}else{"diagnostic has no same-Cache owner; PNG unchanged"})
        } else { serde_json::Value::Null };
        record["window_hdr_texture_bytes"] = gpu
            .source_target
            .as_ref()
            .map_or(0, ReadySourceTarget::texture_bytes)
            .into();
        record["capture_output_format"] = format!("{capture_format:?}").into();
        record["hatch_buffer_gpu_bytes"] = r.retained_hatch_buffer_bytes().into();
        record["hatch_texture_gpu_bytes"] = r.retained_hatch_texture_bytes().into();
        record["formed_hatch_cpu_bytes"] = self
            .mvp
            .as_ref()
            .and_then(|m| m.formed_hatch.as_ref())
            .map_or(0, |h| h.retained_bytes())
            .into();
        record["canopy_buffer_bytes"] = r.retained_canopy_buffer_bytes().into();
        record["tunnel_texture_gpu_bytes"] = r.retained_tunnel_texture_bytes().into();
        record["tunnel_preparation_chain_bytes"] = r.tunnel_preparation_chain_bytes().into();
        record["world_material_chunks"] = serde_json::to_value(r.world_material_chunks().as_slice())?;
        if let Some(mvp) = &self.mvp {
            record["actor_atlas_cpu_bytes"] =
                (mvp.avatar.retained_atlas_bytes() + mvp.car.retained_atlas_bytes()).into();
        }
        if let Some(mvp) = &self.mvp {
            let world = GroundView::new(&mvp.world, self.streaming.as_ref());
            record["foreground"] = serde_json::to_value(self.foreground_body_frame(&world)?.frame)?;
        }
        if let Some(stream) = &self.streaming {
            record["streaming"] = serde_json::to_value(stream.cache.counts())?;
            record["tile_sound"] = stream.sound_status();
            record["facades"] = stream.facade_status();
            record["wires"] = self.wires_status();
            record["bins"] = self.bins_status();
            record["benches"] = self.streaming.as_ref().map(|s|s.benches.status()).into();
            record["physics"] = self.physics_status();
            record["save_transfer"] = self.transfer.status();
            record["tiles"] = stream.cache.counts().coarse_ready.into();
            record["world_triangles"] = r.world_triangles().into();
        }
        if let (Some(charge), Some(hdr)) = (&hdr_charge, &hdr_snapshot) {
            charge.write(&path.with_extension("json"), &record, hdr)?;
        } else {
            std::fs::write(path.with_extension("json"), serde_json::to_vec_pretty(&record)?)?;
        }
        tracing::info!(path=%path.display(),width,height,"capture saved");
        Ok(())
    }
    fn lighting_status(&self) -> serde_json::Value {
        let mut status=serde_json::json!({"active":self.gpu.as_ref().is_some_and(|g|g.renderer.source_scene().is_some()),"requested":self.options.source_lighting,"profile":self.gpu.as_ref().and_then(|g|g.renderer.source_scene().map(|s|format!("{:?}",s.profile()))),"gpu_timing_qualified":false,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.retained_lighting_bytes()>0),
            "source_gpu_timing":self.gpu.as_ref().map(|g|g.renderer.source_gpu_status()),
            "buffer_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_lighting_buffer_bytes()),
            "texture_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_lighting_texture_bytes()),
            "grade_buffer_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_source_scene_buffer_bytes()),
            "hdr_target_bytes":self.gpu.as_ref().and_then(|g|g.source_target.as_ref()).map(|t|t.texture_bytes()),
            "post":self.post_status(),
            "hdr_extent":self.gpu.as_ref().and_then(|g|g.source_target.as_ref()).map(|t|[t.extent().width(),t.extent().height()]),
            "hdr_samples":self.gpu.as_ref().and_then(|g|g.source_target.as_ref()).map(|t|t.sample_count()),
            "stone_samples":self.gpu.as_ref().and_then(|g|g.renderer.native_stone_samples()),
            "static_source_bytes":sop_render::shared_lighting::STATIC_SOURCE_BYTES,"atmosphere":{
 "requested":self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.retained_atmosphere_bytes()>0),
 "buffer_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_atmosphere_buffer_bytes()),"texture_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_atmosphere_texture_bytes()),
 "canonical_cpu_bytes":self.sky_source.as_ref().map(|s|s.retained_cpu_bytes()),"encoded_cpu_bytes":self.sky_encoded.as_ref().map(|s|s.len()),
 "asset_version":self.sky_source.as_ref().map(|s|s.version().id()),"eye_reach":self.graphics_settings.inputs().view,"mist_haze":0.06,
 "state":self.sky_state.map(|s|serde_json::json!({"show_dome":s.atmosphere.show_dome,"plain_background":s.atmosphere.plain_background,
 "fog":{"color":s.atmosphere.fog.color,"near":s.atmosphere.fog.near,"far":s.atmosphere.fog.far,"enabled":s.atmosphere.fog.enabled},
 "dome":{"zenith":s.atmosphere.dome.zenith,"horizon":s.atmosphere.dome.horizon,"cloud_lit":s.atmosphere.dome.cloud_lit,"cloud_base":s.atmosphere.dome.cloud_base,"disc":s.atmosphere.dome.disc,"glow":s.atmosphere.dome.glow,"dusk":s.atmosphere.dome.dusk,"sun":s.atmosphere.dome.sun,"shade":s.atmosphere.dome.shade,"air":s.atmosphere.dome.air}}))},
            "source":self.lighting_state.map(|s|serde_json::json!({"sun_direction":s.sun_direction,"sun_radiance":s.sun_radiance,"hemi_sky":s.hemi_sky,"hemi_ground":s.hemi_ground,"cloud":s.cloud,"exposure":s.exposure,"night":s.night,"dark":s.dark,"windows":s.windows,"look":{"shadow":s.look.shadow,"light":s.look.light,"sat":s.look.sat,"contrast":s.look.contrast},"diagnostic_background_linear":(!self.options.source_atmosphere).then_some([0.38,0.55,0.72])}))});
        status["cutaway"]=self.cutaway_status();
        status["resolution"]=self.sharpness_status();
        // (Attached after: the object above is at json! macro recursion depth.)
        status["mirror"]=self.mirror_status();
        status["river_mirror"]=self.river_status();
        status["streaks"]=self.streak_status();
        status["car_environment"]=self.car_environment_status();
        status
    }
    fn detailed_avatar_status(&self) -> serde_json::Value {
        serde_json::json!({
            "prepared": self.mvp.as_ref().is_some_and(|m|m.detailed_avatar.is_some()),
            "gpu_ready": self.gpu.as_ref().is_some_and(|g|g.renderer.detailed_avatar_active()),
            "foreground_claimed": self.gpu.as_ref().is_some_and(|g|g.renderer.detailed_avatar_claimed()),
            "street_view": self.game.view != View::Overhead,
            "cpu_bytes": self.mvp.as_ref().and_then(|m|m.detailed_avatar.as_ref()).map(|p|p.retained_bytes()),
            "cpu_texture_bytes": self.mvp.as_ref().and_then(|m|m.detailed_avatar.as_ref()).map(|p|p.texture_bytes()),
            "driver_seat_bytes": self.mvp.as_ref().and_then(|m|m.driver_seats.as_ref()).map(|p|p.retained_bytes()),
            "buffer_gpu_bytes": self.gpu.as_ref().map(|g|g.renderer.retained_detailed_avatar_buffer_bytes()),
            "texture_gpu_bytes": self.gpu.as_ref().map(|g|g.renderer.retained_detailed_avatar_texture_bytes()),
            "pose": self.poses.as_ref().and_then(|p|p.detailed_status()),
            // The actual prepared body (start-screen Character may replace 0).
            "choice": self.mvp.as_ref().and_then(|m|m.detailed_avatar.as_ref()).map(|p|p.source.choice.index()),
            "body": self.mvp.as_ref().and_then(|m|m.detailed_avatar.as_ref()).map(|p|p.source.choice.id()),
            // The colourway actually prepared (Source dresses the player with
            // avatarDyes.outfit(body, Walker look); -1 = the original clothes).
            "outfit": self.mvp.as_ref().and_then(|m|m.detailed_avatar.as_ref()).map(|p|p.appearance.outfit),
        })
    }
    fn crowd_status(&self) -> serde_json::Value {
        // Move the existing full pose tree into the reply. Embedding it
        // inside json! would serialize every pose a second time.
        let mut status = serde_json::json!({"requested":self.options.crowd,
            "source":self.source_crowd_status(),
            "sequence":self.city_crowd.as_ref().map(|c|c.step_sequence()),
            "person_contacts":self.person_contacts.as_ref().map(|c|c.status()),
            "contact_mutations":self.person_contacts.as_ref().map(|c|c.mutations().len()),
            "person_crashes":self.person_crashes,"last_person_crash":self.last_person_crash.map(|s|format!("{s:?}")),
            "camera_shake":self.camera_shake,
            "visual":self.crowd_visuals.as_ref().map(|v|v.status()),
            "avatar_donor_warm":self.avatar_donor_warm.as_ref().map(|v|v.status()),
            "render":self.gpu.as_ref().map(|g|g.renderer.city_avatar_status()),
            "packed_ids":self.gpu.as_ref().map(|g|g.renderer.city_avatar_ids()),
            "gpu_buffer_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_city_avatar_buffer_bytes()),
            "gpu_texture_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_city_avatar_texture_bytes())});
        status["state"] = self.city_crowd.as_ref().map(|c| c.status()).into();
        status
    }
    fn prepare_cockpit(
        &self,
        ground: &impl Ground,
    ) -> Result<Option<Cockpit>, native_vehicle_eye::Error> {
        use native_vehicle_eye::{Cabin, Error};
        if self.police.active()||self.game.view != View::Eye || !self.game.driving || self.game.boarding.play.is_some() {
            return Ok(None);
        }
        // Cycles use the ordinary chase path. Reject the unsupported cabin
        // before BodyFrame, whose rider pose is initialized later this refresh.
        if self.game.car.two_wheel().is_some() {
            return Err(Error::UnsupportedBody);
        }
        let Some(gpu) = &self.gpu else {
            return Err(Error::Unready);
        };
        if !ground.ready(self.game.car.x, self.game.car.y) {
            return Err(Error::Unready);
        }
        // Same genuine actor transform as foreground rendering; no fitted
        // avatar/skin matrix or substituted outside-tile height.
        let bodies = self
            .foreground_body_frame(ground)
            .map_err(|_| Error::InvalidTransform)?;
        if sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)&&let Some(id)=self.player_vehicle.city_id(){
            let assets=self.police.assets.as_ref().filter(|a|gpu.renderer.police_cars_ready(&a.bodies)).ok_or(Error::Unready)?;
            let paint=self.player_vehicle.city_paint().ok_or(Error::InvalidCabin)?;
            let key=sop_core::traffic::CityVehicle::police_body_key_for(&self.game.car,paint).ok_or(Error::InvalidCabin)?;
            let transform=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|_|Error::InvalidTransform)?;
            let frame=native_vehicle_eye::frame(&self.game,Cabin::Police(assets.bodies.get(key)),transform)?;
            return Ok(Some(Cockpit{frame,body:CockpitBody::Police(id)}));
        }
        if sop_core::traffic::CityVehicle::supported_ambulance_body(&self.game.car)&&let Some(id)=self.player_vehicle.city_id(){
            let assets=self.medical.assets.as_ref().filter(|a|gpu.renderer.ambulances_ready(&a.body)).ok_or(Error::Unready)?;
            let transform=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|_|Error::InvalidTransform)?;
            let frame=native_vehicle_eye::frame(&self.game,Cabin::Ambulance(&assets.body),transform)?;
            return Ok(Some(Cockpit{body:CockpitBody::Medical(id),frame}));
        }
        if sop_core::traffic::CityVehicle::supported_fire_body(&self.game.car)&&let Some(id)=self.player_vehicle.city_id(){
            let assets=self.fire.assets.as_ref().filter(|a|gpu.renderer.fire_engines_ready(&a.body)).ok_or(Error::Unready)?;
            let transform=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|_|Error::InvalidTransform)?;
            let frame=native_vehicle_eye::frame(&self.game,Cabin::Fire(&assets.body),transform)?;
            return Ok(Some(Cockpit{body:CockpitBody::Fire(id),frame}));
        }
        if sop_core::traffic::CityVehicle::supported_heavy_road_body(&self.game.car)&&let Some(id)=self.player_vehicle.city_id(){
            let bank=self.heavy_roads.source.as_ref().filter(|s|gpu.renderer.heavy_roads_ready(s)).ok_or(Error::Unready)?;let body=bank.body(self.game.car.four_wheel().unwrap().class).ok_or(Error::Unready)?;
            let transform=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|_|Error::InvalidTransform)?;let frame=native_vehicle_eye::frame(&self.game,Cabin::Heavy(body),transform)?;
            return Ok(Some(Cockpit{body:CockpitBody::Heavy(id),frame}));
        }
        if sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car)&&let Some(id)=self.player_vehicle.city_id(){
            let bank=self.bus_service.restore_bank().filter(|b|gpu.renderer.buses_ready(&b.models)).ok_or(Error::Unready)?;
            let transform=sop_core::presentation::car_transform(&self.game.car,&self.game.car_support,ground).map_err(|_|Error::InvalidTransform)?;
            let frame=native_vehicle_eye::frame(&self.game,Cabin::Bus(&bank.models),transform)?;
            return Ok(Some(Cockpit{body:CockpitBody::Bus(id),frame}));
        }
        let (body, transform, cabin) = if self.player_vehicle.city_id().is_some() {
            let Some(city) = bodies.city_four_wheel else {
                return Err(Error::UnsupportedBody);
            };
            if !matches!(city.role, presentation::ControlledRole::Seated) {
                return Ok(None);
            }
            let cabin = if city.class==sop_core::vehicle::FourWheelClass::Hatch {self.mvp.as_ref().and_then(|m|m.formed_hatch.as_ref()).filter(|_|gpu.renderer.hatch_active()).map_or(Cabin::Unavailable,Cabin::Hatch)} else if city.class==sop_core::vehicle::FourWheelClass::Sedan {self
                .formed_sedan_source
                .as_ref()
                .filter(|s| gpu.renderer.formed_sedan_owns(s))
                .map_or(Cabin::Unavailable, |s| Cabin::Sedan(s))} else {self.near_traffic_source.as_ref().filter(|s|gpu.renderer.near_city_cars_owns(s)).and_then(|s|s.get(city.class)).map_or(Cabin::Unavailable,Cabin::Ordinary)};
            (CockpitBody::City(city.id), city.transform, cabin)
        } else {
            let cabin = self
                .mvp
                .as_ref()
                .and_then(|m| m.formed_hatch.as_ref())
                .filter(|_| gpu.renderer.hatch_active())
                .map_or(Cabin::Unavailable, Cabin::Hatch);
            (
                CockpitBody::OriginalHatch,
                bodies.frame.actors[1].transform,
                cabin,
            )
        };
        let frame = native_vehicle_eye::frame(&self.game, cabin, transform)?;
        Ok(Some(Cockpit { body, frame }))
    }
    fn cockpit_status(&self) -> serde_json::Value {
        serde_json::json!({"profile":self.cockpit.map(|_|native_vehicle_eye::PROFILE),
            "body":self.cockpit.map(|c|c.body),"refusal":self.cockpit_refusal.map(|e|format!("{e:?}")),
            "local_eye":self.cockpit.map(|c|c.frame.local_eye),
            "hide_self":self.cockpit.is_some_and(|c|c.frame.visibility.hide_self),
            "hide_own_glazing":self.cockpit.is_some_and(|c|c.frame.visibility.hide_own_glazing),
            "render":self.gpu.as_ref().map(|g|g.renderer.cockpit_visibility())})
    }
    fn game_hud_status(&self) -> serde_json::Value {
        serde_json::json!({"language":self.pause_menu.status().language,
            "published_heading":self.gpu.as_ref().and_then(|g|g.renderer.hud_lines()).and_then(|lines|self.hud_heading.published(lines)),
            "revision":self.game_hud.revision(),"rows":native_game_hud::ROWS,"visible_rows":self.game_hud.visible_rows(),"columns":native_game_hud::WIDTH,
            "visible":self.mvp.is_some() && !self.controls_help.is_open() && !self.audio_settings.is_open() && !self.first_person_settings.is_open() && !self.saved_games.is_open()
                && !self.pause_menu.is_open() && self.departures_hud.is_empty()})
    }
    fn wires_status(&self) -> serde_json::Value {
        let mut status = self
            .streaming
            .as_ref()
            .map_or_else(|| serde_json::json!({}), |s| s.wire_status());
        status["requested"] = self.streaming.is_some().into();
        status["gpu"] = serde_json::json!(
            self.gpu
                .as_ref()
                .and_then(|g| g.renderer.native_wire_status())
        );
        status
    }
    fn signal_heads_status(&self) -> serde_json::Value {
        serde_json::json!({"source_ready":self.signal_head_source.is_some(),
            "source_error":self.signal_head_source_error,
            "source_cpu_bytes":self.signal_head_source.as_ref().map(|source|source.retained_bytes()),
            "gpu_ready":self.gpu.as_ref().is_some_and(|gpu|gpu.renderer.signal_heads_ready()),
            "gpu_error":self.gpu.as_ref().and_then(|gpu|gpu.signal_head_error.as_deref()),
            "gpu_bytes":self.gpu.as_ref().map_or(0,|gpu|gpu.renderer.retained_signal_head_gpu_bytes()),
            "render_cpu_bytes":self.gpu.as_ref().map_or(0,|gpu|gpu.renderer.retained_signal_head_cpu_bytes()),
            "view_error":self.signal_head_view_error,
            "placement":self.signal_head_placement.as_ref().map(|placement|placement.status()),
            "render":self.gpu.as_ref().and_then(|gpu|gpu.renderer.signal_head_status()),
            "instances":self.signal_head_instances.iter().map(|instance|serde_json::json!({"key":instance.key,
                "root":instance.root,"phase":instance.phase,"walk":instance.walk})).collect::<Vec<_>>()})
    }
    fn bins_status(&self) -> serde_json::Value {
        serde_json::json!({"cpu":self.streaming.as_ref().map(Streaming::bin_status),
            "source_error":self.bin_source_error,
            "view_error":self.bin_view_error,
            "source_cpu_bytes":self.bin_source.as_ref().map(|source|source.retained_bytes()),
            "gpu":self.gpu.as_ref().map(|gpu|serde_json::json!({
                "ready":gpu.renderer.furniture_bins_ready(),"error":gpu.bin_error,
                "bytes":gpu.renderer.retained_furniture_bin_gpu_bytes(),
                "cpu_bytes":gpu.renderer.retained_furniture_bin_cpu_bytes(),
                "frame":gpu.renderer.furniture_bin_status()}))})
    }
    fn update_bins(&mut self) -> Result<()> {
        use sop_world::streaming::Readiness;
        let Some(camera) = self.camera else {
            return Ok(());
        };
        let held_start_preview=self.held_start_preview();
        let sign_street=self.render_models();
        let sign_walker=(!self.game.driving&&!self.game.boarding.active()&&!self.play_options().external_walker_motion).then_some([self.game.walker.x,self.game.walker.y]);
        #[cfg(feature="rapier-physics")]
        let pole_walker=(!self.game.driving&&!self.game.boarding.active()&&!self.play_options().external_walker_motion).then_some([self.game.walker.x,self.game.walker.y]);
        let Some(gpu) = self.gpu.as_mut() else {
            return Ok(());
        };
        // Independent source-family pressure must not skip the final-camera
        // bin prefix / retained bench projection. Preserve authority order and
        // return the first real refusal after both camera consumers ran.
        let mut source_error=None;
        if let Some(stream)=&mut self.streaming&&stream.signs_requested(){
            let runtime=&self.runtime;
            let _sign_phase = native_cpu_phase("extract_road_signs");
            let stops=self.stop_bank.post_sources(self.departures.prepared.as_ref(),self.departures_catalog,
                &self.stop_waiting,self.tram_service.owner.as_ref(),sop_world::timetables::buses::StopView::from_city(self.street_lamps.city_view(self.scene_epoch,camera,250.)))?;
            if let (Some(source),Some(mvp))=(self.traffic_signals.source(),self.mvp.as_ref()) {
                let graph=&stream.navigation.drive;
                if self.signal_head_placement.is_none() {
                    self.signal_head_placement=Some(native_signal_placement::State::new(source.clone(),stream.index(),graph)?);
                }
                let placement=self.signal_head_placement.as_mut().unwrap();
                placement.sync_graph(graph,stream.navigation.revision())?;
                placement.prepare_parking_region(&streaming::GroundView::new(&mvp.world,Some(stream)),[f64::NEG_INFINITY,f64::NEG_INFINITY,f64::INFINITY,f64::INFINITY])?;
            }
            source_error=stream.update_road_signs(u64::from(self.scene_epoch),&mut self.physics,&mut gpu.renderer,runtime,sign_walker,sign_street,held_start_preview,stops,self.signal_head_placement.as_ref()).err();
        }else{gpu.renderer.hide_road_signs();}
        if !gpu.renderer.furniture_bins_ready() {
            return source_error.map_or(Ok(()),Err);
        }
        let tiles = self
            .streaming
            .iter()
            .flat_map(|stream| stream.cache.residents())
            .filter(|resident| matches!(resident.readiness, Readiness::Coarse | Readiness::Fine))
            .filter_map(|resident| {
                resident
                    .payload
                    .as_ref()
                    .and_then(|tile| tile.bins.as_ref().ok())
                    .and_then(Option::as_ref)
                    .map(|receipt| sop_render::furniture_bins::TileView {
                        ticket: resident.ticket,
                        receipt,
                    })
            });
        // Same standing catalogue rows are replaced once by the CPU rigid owner.
        let bin_phase = native_cpu_phase("extract_furniture_bins");
        let bin_picture=self.physics.with_render_poses(u64::from(self.scene_epoch), |rigid| gpu.renderer.update_furniture_bins_with_rigid(
            camera,
            gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32,
            sign_street,
            1.,
            tiles,
            rigid,
            [self.progress.clock.t,self.lighting_state.map_or_else(||f64::from(self.progress.clock.night()),|s|s.dark)],
        )).and_then(std::convert::identity);
        // This core result contains actual epoch/owner/render faults. The
        // surrounding signs/poles/benches aggregate also uses Err for loading
        // and credit holds, so it must retain its existing retry semantics.
        if self.options.scripted && let Err(error)=&bin_picture {
            self.scripted_product_fault.record_error("bin rigid picture",error);
        }
        bin_picture?;
        drop(bin_phase);

        #[cfg(feature="rapier-physics")]
        if !held_start_preview && let Some(stream)=&mut self.streaming{let _pole_phase = native_cpu_phase("extract_wire_poles");let result=stream.update_wire_poles(u64::from(self.scene_epoch),&mut self.physics,&mut gpu.renderer,pole_walker);if source_error.is_none(){source_error=result.err();}}
        if let (Some(stream),Some(source))=(&mut self.streaming,&self.bin_source){
            let _bench_phase = native_cpu_phase("extract_benches");
            self.physics.enable_benches(true);
            let result=if held_start_preview {
                stream.benches.preview(&stream.cache,&mut gpu.renderer,&source.benches,camera,gpu.config.width.max(1) as f32/gpu.config.height.max(1) as f32,sign_street)
            }else{stream.benches.update(u64::from(self.scene_epoch),&stream.cache,&mut self.physics,&mut gpu.renderer,&source.benches,camera,gpu.config.width.max(1) as f32/gpu.config.height.max(1) as f32,sign_street,[self.game.walker.x,self.game.walker.y])};
            if !held_start_preview {self.physics.hold_benches(result.is_err());}
            stream.benches.error=result.as_ref().err().map(|e|format!("{e:#}"));if source_error.is_none(){source_error=result.err();}
        }
        source_error.map_or(Ok(()),Err)
    }
    fn near_traffic_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.options.near_traffic_cache.is_some(),"cache_error":self.near_traffic_error,
            "prepared_cpu_bytes":self.near_traffic_source.as_ref().map(|p|p.retained_bytes()),
            "formed_coupe":{"cache_error":self.formed_coupe_error,
                "prepared_cpu_bytes":self.formed_coupe_source.as_ref().map(|source|source.retained_bytes()),
                "ready":self.gpu.as_ref().is_some_and(|g|g.renderer.formed_coupe_ready()),
                "owns_source":self.gpu.as_ref().zip(self.formed_coupe_source.as_ref()).is_some_and(|(g,s)|g.renderer.formed_coupe_owns(s)),
                "instances":self.gpu.as_ref().map(|g|g.renderer.formed_coupe_instance_count()),
                "status":self.gpu.as_ref().and_then(|g|g.renderer.formed_coupe_status()),
                "gpu_error":self.gpu.as_ref().and_then(|g|g.formed_coupe_error.as_deref()),
                "gpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_formed_coupe_bytes()),
                "renderer_cpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_formed_coupe_cpu_bytes())},
            "formed_sedan":{"cache_error":self.formed_sedan_error,
                "prepared_cpu_bytes":self.formed_sedan_source.as_ref().map(|p|p.retained_bytes()),
                "ready":self.gpu.as_ref().is_some_and(|g|g.renderer.formed_sedan_ready()),
                "owns_source":self.gpu.as_ref().zip(self.formed_sedan_source.as_ref()).is_some_and(|(g,s)|g.renderer.formed_sedan_owns(s)),
                "instances":self.gpu.as_ref().map(|g|g.renderer.formed_sedan_instance_count()),
                "gpu_error":self.gpu.as_ref().and_then(|g|g.formed_sedan_error.as_deref()),
                "gpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_formed_sedan_bytes()),
                "renderer_cpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_formed_sedan_cpu_bytes())},
            "host_staging_bytes":self.near_instances.capacity()*std::mem::size_of::<sop_render::near_city_cars::Instance>(),
            "logical_capacity":self.gpu.as_ref().map(|g|g.renderer.city_car_logical_capacity()),
            "logical_cpu_reserved":self.gpu.as_ref().and_then(|g|g.parking_picture_cpu.as_ref()).map(|m|m.bytes()),
            "logical_gpu_buffer_and_upload_reserved":self.gpu.as_ref().and_then(|g|g.parking_picture_gpu.as_ref()).map(|m|m.bytes()),
            "service_gpu_credit":self.gpu.as_ref().map(|gpu|gpu.service_credit.iter().map(|p|p.as_ref().map(|p|p.bytes())).collect::<Vec<_>>()),
            "avatar_immutable_gpu_bytes":self.gpu.as_ref().map(|g|g.renderer.source_avatar_immutable_gpu_bytes()),
            "city_people_picture_reserved":self.gpu.as_ref().and_then(|g|g.city_people_credit.as_ref()).map(|p|p.bytes()),
            "hatch_picture_cpu_reserved":self.hatch_picture_credit.as_ref().map(|p|p.bytes()),
            "ordinary_picture_cpu_reserved":self.hatch_picture_credit.as_ref().map(|p|p.bytes()),
            "ordinary_picture_payload_bytes":sop_render::near_city_cars::BODY_PICTURE_PAYLOAD_BYTES,
            "ordinary_picture_upload_overlap_bytes":sop_render::near_city_cars::BODY_PICTURE_UPLOAD_BYTES,
            "ready":self.gpu.as_ref().is_some_and(|g|g.renderer.near_city_cars_ready()),
            "gpu_error":self.gpu.as_ref().and_then(|g|g.near_traffic_error.as_deref()),
            "render":self.gpu.as_ref().and_then(|g|g.renderer.near_city_car_status()),
            "gpu_buffer_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_near_city_car_buffer_bytes()),
            "gpu_texture_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_near_city_car_texture_bytes()),
            "renderer_cpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_near_city_car_cpu_bytes()),
            "drivers":{"cache_error":self.traffic_driver_error,
                "prepared_cpu_bytes":self.traffic_driver_source.as_ref().map(|p|p.retained_bytes()),
                "host_staging_bytes":self.traffic_driver_roles.capacity()*std::mem::size_of::<sop_render::near_city_drivers::DriverInstance>(),
                "ready":self.gpu.as_ref().is_some_and(|g|g.renderer.near_city_drivers_ready()),
                "gpu_error":self.gpu.as_ref().and_then(|g|g.traffic_driver_error.as_deref()),
                "render":self.gpu.as_ref().and_then(|g|g.renderer.near_city_driver_status()),
                "gpu_buffer_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_near_city_driver_buffer_bytes()),
                "renderer_cpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_near_city_driver_cpu_bytes())}})
    }
    fn mission_places_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.options.stream && self.options.crowd,
            "ready":self.mission_places.is_some(), "error":self.mission_places_error,
            "places":self.mission_places.as_ref().map(|p|p.items().len()),
            "cpu_bytes":self.mission_places.as_ref().map(|p|p.retained_bytes()),
            "sights_ready":self.mission_sights.is_some(),"sights_error":self.mission_sights_error,
            "sights":self.mission_sights.as_ref().map(|p|p.items().len()),
            "sights_cpu_bytes":self.mission_sights.as_ref().map(|p|p.retained_bytes()),
            "taxi_runtime_available":self.missions.is_some() && self.mission_progress.is_some()})
    }
    fn people_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.options.crowd && !self.options.cycles,
            "state":self.people_visuals.as_ref().map(|p|p.status()),
            "prepared_cpu_bytes":self.people_visuals.as_ref().map(|p|p.assets.retained_bytes()),
            "view_cpu_bytes":self.people_visuals.as_ref().map(|p|p.retained_bytes()),
            "gpu_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.simple_people_ready()),
            "render":self.gpu.as_ref().and_then(|g|g.renderer.simple_people_status())})
    }
    fn launch_mission(&mut self) {
        use sop_core::taxi_mission::{Family, Key};
        if self.awaiting_launch_vehicle() || (!self.options.dialog && self.options.mission.is_none()) {return;}
        if self.start.holds() || self.startup_pending() || self.game.paused || self.menu_loading
            || self.suspended || self.occluded || self.exit_requested || self.city_continuation.is_some()
            || self.fixed_frame_held() || !self.mission_ready() {
            return;
        }
        if std::mem::take(&mut self.options.dialog)
            && let Some(runtime)=self.missions.as_mut()
            && let Err(error)=runtime.preview_dialog(u64::from(self.scene_epoch)) {
            tracing::warn!(%error,"launch dialogue unavailable");
        }
        if self.missions.as_ref().is_some_and(|m|m.dialog_active()) {return;}
        let Some(family)=self.options.mission else {return;};
        match family {
            Family::Tour if self.mission_sights.is_none() && self.mission_sights_error.is_none() => return,
            Family::Courier if !self.cycle_contacts.as_ref().is_some_and(|c|c.bag_interaction_ready())
                || !self.gpu.as_ref().is_some_and(|g|g.renderer.ground_bags_ready()) => return,
            Family::Fire if self.fire.fires.is_none() || self.camera.is_none() => return,
            _ => {}
        }
        // Planning may consume the gameplay stream even when no route exists.
        self.options.mission = None;
        match self.mission_action(native_mission_host::Action::Key(Key::Start(family))) {
            Ok(true) => return,
            Ok(false) => {}
            Err(error) => tracing::warn!(?family, %error, "launch job unavailable"),
        }
        let cs = self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs;
        self.ticket_notice.show(if cs {"Teď tu žádná práce není"} else {"No work around here right now"});
    }
    fn mission_ready(&self) -> bool {
        let (Some(mvp), Some(gpu), Some(traffic), Some(_), Some(_), Some(runtime), Some(_)) = (
            self.mvp.as_ref(), self.gpu.as_ref(), self.city_traffic.as_ref(), self.city_motion.as_ref(),
            self.city_crowd.as_ref(), self.missions.as_ref(), self.mission_progress.as_ref(),
        ) else { return false; };
        let figures = self.people_visuals.as_ref().map(|p|&p.assets.figures)
            .or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures));
        self.mission_places.is_some() && self.mission_unavailable.is_none()
            && runtime.fault().is_none() && runtime.receipt().is_none()
            && traffic.initialized() && gpu.renderer.simple_people_ready()
            && figures.is_some_and(|p|p.owns(&mvp.avatar))
    }
    fn require_taxi_missions(&self, seed:Result<saves::mission::Seed,saves::mission::Unavailable>)->Result<()> {
        anyhow::ensure!(self.options.stream && self.options.traffic && self.options.crowd,
            "use city-life play to load a taxi with its jobs and pedestrians");
        seed?;
        anyhow::ensure!(self.mission_places.is_some(), "taxi job places are unavailable");
        let mvp=self.mvp.as_ref().context("taxi world is preparing")?;
        let gpu=self.gpu.as_ref().context("taxi passenger pictures are preparing")?;
        let figures=self.people_visuals.as_ref().map(|p|&p.assets.figures)
            .or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures));
        anyhow::ensure!(gpu.renderer.simple_people_ready() && figures.is_some_and(|p|p.owns(&mvp.avatar)),
            "all taxi passenger appearances must be prepared before loading");
        Ok(())
    }
    fn mission_status(&self) -> serde_json::Value {
        let marked=self.missions.as_ref().and_then(|m|m.marked_source_car()).and_then(|key|{
            let parked=match key{native_motion::Key::City(id)=>self.parking.live.as_deref().and_then(|p|p.mission_body(id)),_=>None};
            let body=self.player_vehicle.body(&self.game,key).or_else(||parked.map(|b|(b.car,b.support))).or_else(||match key{native_motion::Key::City(id)=>self.city_motion.as_ref().and_then(|m|m.0.vehicle(id)).or_else(||self.city_traffic.as_ref().and_then(|t|t.vehicle(id))).map(|v|(&v.car,&v.support)).or_else(||self.fire.sources.as_deref().and_then(|s|s.retained_body(id))),native_motion::Key::Foreground=>Some(self.player_vehicle.original_storage(&self.game))});
            body.map(|(car,support)|serde_json::json!({"key":key,"car":car,"support":support,"logical_parked":parked.is_some()}))
        });
        let portrait=self.mission_portraits.status(self.gpu.as_ref().map(|g|&g.renderer),self.missions.as_ref(),self.scene_epoch);
        let runtime=self.missions.as_ref().map(|m|{let mut status=m.status();status["dialog"]["portrait_ready"]=portrait["ready"].clone();status});
        serde_json::json!({"requested":self.options.stream && self.options.traffic && self.options.crowd,
            "available":self.missions.is_some() && self.mission_progress.is_some(),
            "ready":self.mission_ready(), "unavailable":self.mission_unavailable,
            "runtime":runtime,"marked_car":marked,
            "portrait":portrait,
            "progress":self.mission_progress.as_ref().map(|p|p.status())})
    }
    fn mission_action(&mut self, action:native_mission_host::Action) -> Result<bool> {
        self.mission_request(MissionRequest::Run(action))
    }
    fn mission_request(&mut self, request:MissionRequest) -> Result<bool> {
        let startup_pending = self.startup_pending();
        let mvp = self.mvp.as_ref().context("mission world is preparing")?;
        let stream = self.streaming.as_ref().context("missions need streamed streets")?;
        let gpu = self.gpu.as_ref();
        let traffic = self.city_traffic.as_mut().context("mission traffic owner is preparing")?;
        let (motion,_) = self.city_motion.as_mut().context("mission loose-body owner is preparing")?;
        let crowd = self.city_crowd.as_mut().context("mission pedestrians are preparing")?;
        let runtime = self.missions.as_mut().context("missions are unavailable for this profile")?;
        let projection = self.mission_progress.as_mut().context("mission progress is unavailable")?;
        let places = self.mission_places.as_ref().context("job places are preparing")?;
        let figures = self.people_visuals.as_ref().map(|p|&p.assets.figures)
            .or_else(||self.cycle_visuals.as_ref().map(|p|&p.assets.figures))
            .context("all passenger appearances are preparing")?;
        let season = sop_core::season::Season::at(self.progress.season_day).context("mission season")?;
        let job_access = native_mission_host::Access {
            taxi_waiting: self.taxi.busy() && !self.taxi.riding(),
            tram_driver: self.tram_service.active() && self.tram_service.driving(),
            other_busy: self.taxi.riding() || self.funicular.active() || self.boats.active()
                || self.metro_trip.active() || self.menu_loading || startup_pending
                || self.recovery.pending.is_some() || self.progress.health.dead()
                || self.audio_settings.is_open() || self.first_person_settings.is_open()
                || self.pause_menu.is_open() || self.transfer.is_open(),
            frozen: self.recovery.state.frozen,
            wasted: self.recovery.state.wasted_t,
            tram_passenger: self.tram_service.active() && !self.tram_service.driving(),
            bus: self.bus_service.active(),
            ferry: self.ferries.active(),
            deciding: self.police.inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide),
        };
        let mission_body_busy=self.game.paused || self.police.active();
        let busy=job_access.busy(mission_body_busy);
        let ground = GroundView::new(&mvp.world,Some(stream));
        let courier_mode = native_mission_carry::mode(&self.game);
        let mut carry_ready = native_mission_carry::Ready::from_owners(
            gpu.map(|g|&g.renderer), self.cycle_contacts.as_ref(),
            (self.options.cycles || self.options.stream && !self.options.foundation) || self.options.traffic && self.near_traffic_source.is_some(),
        );
        let mut base_bodies = self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context());
        let mut bodies=native_police::Bodies::optional(&mut base_bodies,self.police.owner.as_mut())?;
        let mission_physics=std::cell::RefCell::new(&mut self.physics);
        let placement=native_fire_jobs::Placement(&mission_physics);
        #[cfg(feature="rapier-physics")]
        let placement=native_mission_posts::Placement::new(&placement,&stream.cache,self.scene_epoch,|bounds,visit|{
            let physics=mission_physics.borrow();
            native_mission_posts::Street{
                epoch:self.scene_epoch,stream,physics:&physics,lamps:&self.street_lamps,
                source:self.parking.placement.as_ref().map(|p|p.source.as_ref())
                    .or_else(||self.street_lamp_source.as_ref().map(|s|s.placement.as_ref())),
                signals:self.signal_head_placement.as_ref(),
                stops:self.stop_placement.platforms(self.departures.prepared.as_ref(),&self.stop_waiting,self.tram_service.owner.as_ref())?,
            }.visit(bounds,visit)
        });

        let fire_view=self.camera.zip(gpu).map(|(camera,gpu)|self.overhead_zoom.offscreen_radius(camera.fov,gpu.config.width.max(1) as f64/gpu.config.height.max(1) as f64).map(|r|self.street_lamps.city_view(self.scene_epoch,camera,r))).transpose()?;
        let job_offscreen=|p:[f64;2]|fire_view.is_some_and(|(centre,radius)|(p[0]-centre[0]).hypot(p[1]-centre[1])>radius);
        let (mut fire_jobs,retired_cars,retired_parked)=native_fire_jobs::borrow_complete(u64::from(self.scene_epoch),if fire_view.is_some(){self.fire.fires.as_deref_mut()}else{None},self.fire.sources.as_deref_mut(),&mission_physics,&job_offscreen);
        let frame = native_mission_host::Frame {retired_parked,parked:self.parking.live.as_deref_mut(),retired:retired_cars,tram:self.tram_service.mission(self.scene_epoch)?, fire:fire_jobs.as_mut().map(|j|j as &mut dyn native_mission_fire::FireJobs), placement:Some(&placement),
            epoch:u64::from(self.scene_epoch), ground:&ground, graph:&stream.navigation.walk,
            crowd, bodies:&mut bodies, traffic, motion, model:&mvp.avatar, figures, renderer:gpu.map(|g|&g.renderer),
            places, wardrobe:sop_core::crowd::Wardrobe { cold:season.cold, warm:season.shares()[1] },
            random:&mut ||self.random.draw(), busy,
            handoff_blocked:job_access.handoff_blocked(mission_body_busy), allowed:true,
        };
        let resources = native_mission_host::CourierResources {
            carried:&mut self.carried_bag, ready:&mut carry_ready, mode:courier_mode,
        };
        let navigation = native_mission_host::FootNavigation {
            navigation:&stream.navigation, coverage:&stream.coverage,
        };
        match request {
            MissionRequest::Run(action) => native_mission_host::run_with_work(
                action,runtime,projection,frame,&mut self.progress.wallet,resources,native_mission_host::TourResources {sights:self.mission_sights.as_ref(),navigation}),
            MissionRequest::Exchange => native_mission_host::exchange_with_courier(
                runtime,projection,frame,resources,navigation),
        }.map_err(Into::into)
    }
    fn native_key(
        &mut self,
        event_loop: &ActiveEventLoop,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
        from_pad: bool,
    ) {
        self.pointer.invalidate();
        if state==ElementState::Pressed && !repeat && self.game_hud.stations().is_some(){
            self.game_hud.show_stations(None);
            if key==KeyCode::Escape {
                if let Some(window)=&self.window{window.request_redraw();}
                return;
            }
        }
        if !from_pad {
            if state == ElementState::Pressed {
                self.pad.keyboard_used();
                self.keyboard_keys.insert(key);
            } else {
                self.keyboard_keys.remove(&key);
            }
        }
        // A release from one device must not release another device's held key.
        let held_elsewhere = state == ElementState::Released
            && if from_pad {
                self.keyboard_keys.contains(&key)
            } else {
                self.pad.key_down(key)
            };
        let state = if held_elsewhere {
            ElementState::Pressed
        } else {
            state
        };
        let repeat = repeat || held_elsewhere;
        // A dialogue or overlay can consume a key-up after a genuine press.
        // Release before dispatch, once the last physical device lets go.
        if key==KeyCode::KeyQ && state==ElementState::Released && self.streaming.is_some() && !self.street_touch.horn() {
            self.horn_input(false);
        }
        if self.exit_requested {
            return;
        }
        if self.shortcut_holds_picture(){
            if state==ElementState::Pressed && !repeat && matches!(key,KeyCode::Escape|KeyCode::KeyP) {
                self.cancel_graphics_shortcut();
            }
            return;
        }
        if !from_pad && key==KeyCode::Tab && state==ElementState::Pressed
            && (self.keyboard_keys.contains(&KeyCode::ControlLeft)||self.keyboard_keys.contains(&KeyCode::ControlRight))
            && (repeat || self.cycle_settings_tab(event_loop))
        { return; }
        let (key, repeat) = if !from_pad && !held_elsewhere && state == ElementState::Pressed {
            self.panel_key(key, repeat)
        } else {
            (key, repeat)
        };
        // Source start screen: the keyboard and controller panel keys reach it
        // first; nothing else (play, F1/F10/F11, pause) acts underneath.
        if self.start.screen.is_open() {
            // Source pickStart: the start map is modal over the screen.
            if self.start_map_up() {
                self.start_map_key(key, state, repeat, from_pad);
            } else if state == ElementState::Pressed && !repeat {
                use sop_app::mvp::StartScreenAction as A;
                if key == KeyCode::Escape && self.start.screen.phase() == sop_app::start::Phase::Starting {
                    // As before the screen: Escape while the game prepares quits.
                    self.request_exit(event_loop);
                    return;
                }
                let action = match key {
                    KeyCode::ArrowUp => Some(A::Up),
                    KeyCode::ArrowDown => Some(A::Down),
                    KeyCode::ArrowLeft => Some(A::Left),
                    KeyCode::ArrowRight => Some(A::Right),
                    KeyCode::Enter | KeyCode::Space => Some(A::Activate),
                    KeyCode::Escape | KeyCode::Backspace => Some(A::Back),
                    KeyCode::KeyL => Some(A::Language),
                    KeyCode::KeyN | KeyCode::KeyG | KeyCode::KeyB => {
                        use sop_app::credits::Destination;
                        self.start_link(match key {
                            KeyCode::KeyN => Destination::Newsletter,
                            KeyCode::KeyG => Destination::Source,
                            _ => Destination::PublishedGame,
                        });
                        None
                    }
                    _ => None,
                };
                if let Some(action) = action
                    && let Err(error) = self.start_screen_action(action)
                {
                    tracing::warn!(%error, "start screen input unavailable");
                }
            }
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }
        if self.menu_loading {
            return;
        }
        if self.startup_pending() {
            if state == ElementState::Pressed && key == KeyCode::Escape {
                self.request_exit(event_loop);
            }
            return;
        }
        let key = if key == KeyCode::KeyH && (self.pointer.board_help() || self.controls_help.is_open()) {
            KeyCode::F1
        } else { key };
        if key==KeyCode::F1 || self.controls_help.is_open() {
            if state==ElementState::Pressed&&!repeat {
                let action=match key {KeyCode::F1=>Some(sop_app::mvp::ControlsHelpAction::Toggle),KeyCode::KeyD if self.controls_help.credits_open() || self.controls_help.services_open() || self.controls_help.privacy_open() => Some(sop_app::mvp::ControlsHelpAction::Privacy),
                    KeyCode::KeyC=>Some(sop_app::mvp::ControlsHelpAction::Credits),KeyCode::KeyW=>Some(sop_app::mvp::ControlsHelpAction::Services),KeyCode::KeyU if self.controls_help.services_open()=>Some(sop_app::mvp::ControlsHelpAction::Updates),KeyCode::KeyA if self.controls_help.updates_open()=>Some(sop_app::mvp::ControlsHelpAction::ToggleWebChecks),KeyCode::KeyR if self.controls_help.updates_open()=>Some(sop_app::mvp::ControlsHelpAction::CheckUpdates),KeyCode::KeyB if self.controls_help.updates_open()=>Some(sop_app::mvp::ControlsHelpAction::OpenPublishedGame),KeyCode::KeyN if self.controls_help.services_open()=>Some(sop_app::mvp::ControlsHelpAction::OpenNewsletter),KeyCode::KeyF if self.controls_help.services_open()=>Some(sop_app::mvp::ControlsHelpAction::PrepareFeedback),KeyCode::KeyB if self.controls_help.services_open()=>Some(sop_app::mvp::ControlsHelpAction::OpenFeedback),KeyCode::KeyL if self.controls_help.credits_open()=>Some(sop_app::mvp::ControlsHelpAction::Authors),
                    KeyCode::Enter if self.controls_help.authors_open()=>Some(sop_app::mvp::ControlsHelpAction::OpenArtwork),
                    KeyCode::Enter if self.controls_help.credits_open()=>Some(sop_app::mvp::ControlsHelpAction::OpenCredits),KeyCode::KeyS if self.controls_help.credits_open()=>Some(sop_app::mvp::ControlsHelpAction::OpenSource),KeyCode::KeyA if self.controls_help.credits_open() || self.controls_help.authors_open()=>Some(sop_app::mvp::ControlsHelpAction::OpenAudio),KeyCode::Escape|KeyCode::KeyP=>Some(sop_app::mvp::ControlsHelpAction::Close),_=>None};
                if let Some(action)=action&&let Err(error)=self.controls_help_action(action){tracing::warn!(%error,"controls help unavailable");}
            }
            self.window.as_ref().unwrap().request_redraw();return;
        }
        if self.weather.borrow().open {
            if state==ElementState::Pressed&&!repeat {
                let action=match key{KeyCode::Escape|KeyCode::KeyP=>Some(native_weather::Action::Close),KeyCode::ArrowUp=>Some(native_weather::Action::Up),KeyCode::ArrowDown=>Some(native_weather::Action::Down),KeyCode::Enter=>Some(native_weather::Action::Activate),_=>None};
                if let Some(action)=action&&let Err(error)=self.weather_action(action){tracing::warn!(%error,"weather control unavailable");}
            }
            self.window.as_ref().unwrap().request_redraw();return;
        }
        if self.map_key(key,state,repeat,from_pad){return;}
        if self.transfer.is_open() {
            if state == ElementState::Pressed && !repeat {
                let transfer_key = match key {
                    KeyCode::Enter => Some(native_save_transfer::Key::Confirm),
                    KeyCode::Escape | KeyCode::KeyP => Some(native_save_transfer::Key::Cancel),
                    _ => None,
                };
                if let Some(key) = transfer_key
                    && let Err(error) = self.transfer_key(key)
                {
                    tracing::warn!(%error,"save transfer input unavailable");
                }
            }
            self.window.as_ref().unwrap().request_redraw();
            return;
        }
        if self.photo.active() {
            if state == ElementState::Pressed && !repeat {
                self.photo_error=self.photo_key(key).err().map(|e|format!("{e:#}"));
            }
            return;
        }
        if key == KeyCode::KeyC && state == ElementState::Pressed && !repeat && self.photo_available() {
            self.photo_error=self.photo_action(sop_app::mvp::PhotoAction::Toggle).err().map(|e|format!("{e:#}"));
            return;
        }
        self.profiler.input(if from_pad {"gamepad"} else {"keyboard"});
        if key == KeyCode::F11 || self.first_person_settings.is_open() {
            if state == ElementState::Pressed && !repeat {
                let action = match key {
                    KeyCode::F11 => Some(FirstPersonSettingsAction::Toggle),
                    KeyCode::Escape => Some(FirstPersonSettingsAction::Close),
                    KeyCode::ArrowUp => Some(FirstPersonSettingsAction::Up),
                    KeyCode::ArrowDown => Some(FirstPersonSettingsAction::Down),
                    KeyCode::ArrowLeft => Some(FirstPersonSettingsAction::Left),
                    KeyCode::ArrowRight => Some(FirstPersonSettingsAction::Right),
                    KeyCode::Enter => Some(FirstPersonSettingsAction::Activate),
                    _ => None,
                };
                if let Some(action) = action
                    && let Err(error) = self.first_person_settings_action(action)
                {
                    tracing::warn!(%error,"camera setting unavailable");
                }
            }
            self.window.as_ref().unwrap().request_redraw();
            return;
        }
        if key == KeyCode::F10 || self.audio_settings.is_open() {
            if state == ElementState::Pressed && !repeat {
                let action = match key {
                    KeyCode::F10 => Some(AudioSettingsAction::Toggle),
                    KeyCode::Escape => Some(AudioSettingsAction::Close),
                    KeyCode::ArrowUp => Some(AudioSettingsAction::Up),
                    KeyCode::ArrowDown => Some(AudioSettingsAction::Down),
                    KeyCode::ArrowLeft => Some(AudioSettingsAction::Left),
                    KeyCode::ArrowRight => Some(AudioSettingsAction::Right),
                    KeyCode::Enter => Some(AudioSettingsAction::Activate),
                    KeyCode::KeyM => Some(AudioSettingsAction::Mute),
                    _ => None,
                };
                if let Some(action) = action
                    && let Err(error) = self.settings_action(action)
                {
                    tracing::warn!(%error,"audio setting unavailable");
                }
            }
            self.window.as_ref().unwrap().request_redraw();
            return;
        }
        if self.saved_games.is_open() {
            if matches!(key, KeyCode::KeyE | KeyCode::KeyI) && state == ElementState::Pressed && !repeat {
                let transfer = if key == KeyCode::KeyI {
                    self.choose_import_path()
                } else {
                    self.transfer_export(None)
                };
                if let Err(error) = transfer {
                    tracing::warn!(%error,"save transfer unavailable");
                }
                self.window.as_ref().unwrap().request_redraw();
                return;
            }
            if state == ElementState::Pressed && !repeat {
                let action = match key {
                    KeyCode::Escape | KeyCode::KeyP => Some(SavedGamesAction::Back),
                    KeyCode::ArrowUp => Some(SavedGamesAction::Up),
                    KeyCode::ArrowDown => Some(SavedGamesAction::Down),
                    KeyCode::ArrowLeft => Some(SavedGamesAction::Left),
                    KeyCode::ArrowRight => Some(SavedGamesAction::Right),
                    KeyCode::Enter => Some(SavedGamesAction::Activate),
                    KeyCode::KeyD | KeyCode::Delete => Some(SavedGamesAction::Delete),
                    KeyCode::KeyR => Some(SavedGamesAction::Refresh),
                    _ => None,
                };
                if let Some(action) = action
                    && let Err(error) = self.saved_input(action, from_pad)
                {
                    tracing::warn!(%error,"saved games action unavailable");
                }
            }
            self.window.as_ref().unwrap().request_redraw();
            return;
        }
        // Pause-menu Settings: Escape/P (controller B/Menu) go back to the menu.
        if self.settings_panel.is_open() {
            if state == ElementState::Pressed && !repeat {
                let action = match key {
                    KeyCode::Escape | KeyCode::KeyP => Some(SettingsAction::Back),
                    KeyCode::ArrowUp => Some(SettingsAction::Up),
                    KeyCode::ArrowDown => Some(SettingsAction::Down),
                    KeyCode::ArrowLeft => Some(SettingsAction::Left),
                    KeyCode::ArrowRight => Some(SettingsAction::Right),
                    KeyCode::Enter => Some(SettingsAction::Activate),
                    _ => None,
                };
                if let Some(action) = action
                    && let Err(error) = self.settings_panel_action(action)
                {
                    tracing::warn!(%error,"settings action unavailable");
                }
            }
            self.window.as_ref().unwrap().request_redraw();
            return;
        }
        // Keep the existing ordinary save and native pause-menu dispatch reachable.
        // Escape remains Metro Back, while P opens the normal pause/menu.
        if self.metro_trip.active() && !self.pause_menu.is_open() && !matches!(key,KeyCode::F5|KeyCode::KeyP) {
            if state==ElementState::Pressed && let Err(e)=self.metro_key(key,repeat){tracing::warn!(%e,"Metro input refused");}
            self.pistol.clear();self.keys.clear();self.input=Default::default();if let Some(w)=&self.window{w.request_redraw();}return;
        }
        if self.missions.as_ref().is_some_and(|m| m.dialog_active()) && !self.pause_menu.is_open() {
            if state == ElementState::Pressed && !repeat {
                let dialog_key = match key {
                    KeyCode::KeyE => native_mission_dialog::Key::E,
                    KeyCode::Enter => native_mission_dialog::Key::Enter,
                    KeyCode::Space => native_mission_dialog::Key::Space,
                    _ => native_mission_dialog::Key::Other,
                };
                if let Err(error) = self.mission_dialog_key(dialog_key) {
                    tracing::warn!(%error,"phone input unavailable");
                }
            }
            native_desktop::phone_key(&mut self.keys, key, state);
            self.key_controls();
            self.window.as_ref().unwrap().request_redraw();
            return;
        }
        // P is also the native pause shortcut and the controller Start tap.
        // Shift+P cycles Source weather in gameplay without stealing either.
        if key==KeyCode::KeyP && !from_pad && !self.pause_menu.is_open() && !self.game.paused
            && !self.metro_trip.active() && self.options.source_atmosphere
            && (self.keyboard_keys.contains(&KeyCode::ShiftLeft)||self.keyboard_keys.contains(&KeyCode::ShiftRight)) {
            if state==ElementState::Pressed && !repeat && self.require_weather_picture().is_ok(){
                self.ticket_notice.cycle_weather(&mut self.progress.weather,self.pause_menu.status().language);
                self.statistics.setting("Weather",sop_app::weather_settings::Choice::Fixed(self.progress.weather.kind()).id());
                self.poll_live_weather();
                self.sync_audio_state();
            }
            return;
        }
        if key == KeyCode::Escape || key == KeyCode::KeyP || self.pause_menu.is_open() {
            if state == ElementState::Pressed && !repeat {
                let action = match key {
                    KeyCode::Escape if self.pause_menu.is_open() => Some(PauseMenuAction::Close),
                    KeyCode::Escape | KeyCode::KeyP => Some(PauseMenuAction::Toggle),
                    KeyCode::ArrowUp => Some(PauseMenuAction::Up),
                    KeyCode::ArrowDown => Some(PauseMenuAction::Down),
                    KeyCode::Enter => Some(PauseMenuAction::Activate),
                    KeyCode::KeyL => Some(PauseMenuAction::Language),
                    KeyCode::KeyD => Some(PauseMenuAction::Difficulty),
                    KeyCode::KeyV | KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                        // Native seam for Source's touch-only Vibration row: V and
                        // a click on its footer span (pointer sends V) flip it;
                        // LEFT/RIGHT (controller D-pad/stick taps) is a two-way
                        // switch, so held-stick repeat cannot flicker or rewrite.
                        // Pause input is consumed while a load owns the pause.
                        if !(self.controls_help.is_open() || self.weather.borrow().open
                            || self.first_person_settings.is_open() || self.transfer.is_open()
                            || self.settings_panel.is_open() || self.saved_games.is_open()
                            || self.audio_settings.is_open()
                            || self.pause_snapshot().operation == native_pause_menu::Operation::Loading)
                        {
                            let on = match key {
                                KeyCode::ArrowLeft => false,
                                KeyCode::ArrowRight => true,
                                _ => !self.audio_preferences.haptics(),
                            };
                            self.set_haptics(on);
                        }
                        None
                    }
                    _ => None,
                };
                if let Some(action) = action
                    && let Err(error) = self.pause_action(action, event_loop)
                {
                    tracing::warn!(%error,"pause menu action unavailable");
                }
            }
            self.window.as_ref().unwrap().request_redraw();
            return;
        }
        // Menus, Metro and dialogue retain Enter. In live gameplay Source
        // sends both Enter and E through the same interaction priority.
        let action_key=if key==KeyCode::Enter { KeyCode::KeyE } else { key };
        let repeat_stop = repeat && state == ElementState::Pressed
            && native_transit_input::repeat_stop(key, held_elsewhere, from_pad);
        if action_key != KeyCode::KeyE && state == ElementState::Pressed
            && (!repeat || repeat_stop && matches!(key, KeyCode::ArrowUp | KeyCode::ArrowDown))
            && self.taxi_key(action_key) {
            return;
        }
        // A consumed press (for example Space confirming a destination)
        // cannot become a fresh held movement key on a repeat or pad release.
        if repeat && !self.keys.contains(&key) { return; }
        if state == ElementState::Pressed {
            self.keys.insert(key);
        } else {
            self.keys.remove(&key);
        }
        self.key_controls();
        if repeat_stop && !self.game.paused && self.tram_service.takeover.is_none() {
            let result = if self.bus_active() {
                self.bus_key(key)
            } else if self.tram_service.active() && !self.tram_service.driving() {
                self.tram_key(key)
            } else {
                return;
            };
            if let Err(error) = result { tracing::warn!(%error, "passenger stop selection unavailable"); }
            return;
        }
        if state == ElementState::Pressed && !repeat {
            let key=action_key;
            if self.options.developer_controls && !from_pad && self.developer_key(key) {return;}
            if self.options.developer_pistol && key==KeyCode::F9 && !self.game.paused {
                self.toggle_developer_pistol();
                return;
            }
            if self.pistol.armed && key==KeyCode::KeyF && !self.game.paused {
                self.pistol.pulled = !self.game.driving;
            }
            if key==KeyCode::KeyE {
                if let Err(error)=self.interact_native(){tracing::warn!(%error,"interaction refused");}
                return;
            }
            if self.player_air.pending()&&matches!(key,KeyCode::KeyE|KeyCode::KeyF|KeyCode::KeyR){return;}
            if self.player_air.active()&&matches!(key,KeyCode::KeyF|KeyCode::KeyR){return;}
            match self.boat_key(key){Ok(true)=>return,Err(error)=>{tracing::warn!(%error,"boat input unavailable");return},Ok(false)=>{}}
            match self.ferry_key(key){Ok(true)=>return,Err(error)=>{tracing::warn!(%error,"ferry input unavailable");return},Ok(false)=>{}}
            match self.funicular_key(key){Ok(true)=>return,Err(error)=>{tracing::warn!(%error,"funicular input unavailable");return},Ok(false)=>{}}
            if key==KeyCode::KeyF && self.city_continuation.is_some() && self.bus_active() && !self.game.paused {
                if let Err(error)=self.bus_takeover(){tracing::warn!(%error,"bus takeover unavailable");}
                return;
            }
            if (self.city_continuation.is_some()||self.tram_service.takeover.is_some())&&matches!(key,KeyCode::KeyE|KeyCode::KeyF|KeyCode::KeyR){return;}
            if self.police_key(key)||self.medical_key(key)||self.fire_key(key){return;}
            // R3 opens vehicle doors only in a cab. At a platform it can
            // cycle calls without taking the D-pad away from walking.
            if from_pad && key==KeyCode::KeyX && self.page_board(native_departures::Page::Cycle){return;}
            if matches!(key,KeyCode::KeyB|KeyCode::Digit1|KeyCode::Digit2|KeyCode::Digit3|KeyCode::Digit4)
                && self.fare_visible(native_fares::Seat::Street,false) {
                if let Err(error)=self.seat_fare(native_fares::Seat::Street,key) {
                    tracing::warn!(%error,"ticket machine input unavailable");
                }
                return;
            }
            match self.bus_key(key){Ok(true)=>return,Err(error)=>{tracing::warn!(%error,"bus input unavailable");return},Ok(false)=>{}}
            match self.tram_key(key){Ok(true)=>return,Err(error)=>{tracing::warn!(%error,"tram input unavailable");return},Ok(false)=>{}}
            match key {
                KeyCode::KeyB => {if let Err(error)=self.inspector_pay(){tracing::warn!(%error,"inspector payment unavailable");}}
                KeyCode::KeyJ | KeyCode::KeyK => {
                    let action = if key == KeyCode::KeyJ {
                        sop_app::mvp::MissionAction::Job
                    } else {
                        sop_app::mvp::MissionAction::Another
                    };
                    if let Err(error) = self.mission_input(action) {
                        tracing::warn!(%error,"job input unavailable");
                    }
                }
                KeyCode::KeyQ => {
                    if self.streaming.is_some() {
                        self.horn_input(true);
                    } else {
                        self.game.orbit_yaw += 0.4;
                        self.native_follow.looked();
                    }
                }
                KeyCode::KeyM if self.streaming.is_some() => self.toggle_street_sound(),
                KeyCode::Space if !self.game.driving && !self.game.paused && !self.player_air.active()
                    && (self.game.walker.flight.is_some() || !self.taxi.coming()) => { self.input.jump = true; self.statistics.did(native_statistics::Event::Jump); },
                KeyCode::Escape => self.request_exit(event_loop),
                KeyCode::F5 => self.manual_save_key(),
                KeyCode::KeyP => self.game.paused = !self.game.paused,
                KeyCode::KeyR
                    if self.game.driving
                        && self.game.car.two_wheel().is_none()
                        && self.radio.is_some() =>
                {
                    let previous = self.keys.contains(&KeyCode::ShiftLeft)
                        || self.keys.contains(&KeyCode::ShiftRight);
                    if let Err(error) = self.radio_tune(previous) {
                        tracing::warn!(%error,"radio station change refused");
                    }
                }
                KeyCode::KeyH if !self.game.paused => {
                    self.settings_receipt = Some(self.audio_preferences.toggle_help());
                }
                KeyCode::KeyG => self.cycle_graphics(),
                KeyCode::KeyV | KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3
                    if self.settings_view_available() && !self.game.paused => {
                    self.select_player_view(match key {
                        KeyCode::Digit1 => View::Third,
                        KeyCode::Digit2 => View::Overhead,
                        KeyCode::Digit3 => View::Eye,
                        _ => native_photo_main::next_view(self.game.view),
                    });
                }
                KeyCode::KeyC => {
                    self.game.orbit_yaw = 0.;
                    self.game.orbit_pitch = 0.;
                    self.native_follow.looked();
                }
                KeyCode::F12 => {
                    self.refresh(0.);
                    if let Err(error) = self.capture(Path::new("../screenshots/rust-stage2.png")) {
                        tracing::error!(%error);
                    }
                }
                _ => {}
            }
        }
    }

    // Source wheel lives on the game canvas; native modal surfaces retain their
    // own scrolling. The factor is App-local, so R/view/GPU/load do not reset it.
    fn overhead_input_available(&self) -> bool {
        self.input_focused && !self.visibility.hidden() && !self.occluded && !self.suspended && !self.exit_requested
            && !self.menu_loading && !self.startup_pending() && self.mvp.is_some()
            && !self.pause_menu.is_open() && !self.audio_settings.is_open()
            && !self.controls_help.is_open()
            && !self.first_person_settings.is_open() && !self.saved_games.is_open() && !self.transfer.is_open()
    }
    fn overhead_wheel(&mut self, delta_y: f64) -> Result<bool, native_overhead_zoom::Error> {
        if !delta_y.is_finite() { return Err(native_overhead_zoom::Error::Input); }
        // The start screen's map zooms with the wheel, as the satnav map does.
        if self.start_map_up() || self.navigation_map.active() {
            if !self.start_map_up() && (self.pointer_panel()!=native_pointer::Panel::None || self.occluded || self.suspended) {return Ok(false);}
            if delta_y!=0. && self.navigation_map.active() && !self.navigation_map.search_active() {
                self.navigation_map.wheel(delta_y<0.,self.pointer.map_position()).map_err(|_|native_overhead_zoom::Error::Input)?;
                self.pointer.invalidate();
                self.game.paused=true;
                self.refresh(0.);
                if let Some(window)=&self.window{window.request_redraw();}
            }
            return Ok(true);
        }
        if self.photo.active() {
            if self.pointer_panel()!=native_pointer::Panel::None || self.occluded || self.suspended {return Ok(false);}
        } else if !self.overhead_input_available() { return Ok(false); }
        self.pad.keyboard_used();
        if self.photo.free() {
            self.photo.wheel(self.scene_epoch,delta_y).map_err(|_|native_overhead_zoom::Error::Input)?;
            self.refresh(0.);return Ok(true);
        }
        if delta_y!=0. && self.scroll_board(delta_y>0.) {return Ok(true);}
        self.overhead_zoom.wheel(delta_y)
    }

    fn apply_gamepad(
        &mut self,
        event_loop: &ActiveEventLoop,
        raw: Option<native_gamepad::Raw>,
        focused: bool,
        dt: f64,
    ) {
        if self.exit_after_source.is_some() {
            if self.pad.exit_back(raw, focused) { self.cancel_source_exit(); }
            return;
        }
        let start = self.start.screen.is_open();
        let photo = self.photo.active();
        let other_panel = start || photo || self.navigation_map.active() || self.pause_menu.is_open()
            || self.settings_panel.is_open() || self.weather.borrow().open
            || self.controls_help.is_open()
            || self.audio_settings.is_open()
            || self.first_person_settings.is_open()
            || self.saved_games.is_open()
            || self.transfer.is_open();
        let context = if other_panel {
            native_gamepad::Context::Panel
        } else if self.metro_trip.active() {
            native_gamepad::Context::Metro
        } else {
            native_gamepad::Context::Gameplay
        };
        let panel = context != native_gamepad::Context::Gameplay;
        let frame = self.pad.poll(
            raw,
            focused
                && !self.exit_requested
                && (start
                    || (self.mvp.is_some()
                        && !self.menu_loading
                        && !self.startup_pending())),
            context,
            self.game.view != View::Overhead,
            dt,
        );
        // Resolve only the visible page before delivering any releases.
        // Panel presses are edge-triggered and cannot also confirm or move.
        let shortcut = frame.panel_shortcut().and_then(|button| match self.visible_panel(focused) {
            native_pointer::Panel::Start if button == 3 && !self.start.screen.picker_open() => Some(KeyCode::KeyL),
            native_pointer::Panel::Start => match button {
                4 => Some(KeyCode::KeyN),
                5 => Some(KeyCode::KeyG),
                2 => Some(KeyCode::KeyB),
                _ => None,
            },
            native_pointer::Panel::StartMap => native_satnav_main::pad_map_shortcut(button, true, false),
            native_pointer::Panel::MapSearch => native_satnav_main::pad_map_shortcut(button, false, true),
            native_pointer::Panel::None if self.navigation_map.active() =>
                native_satnav_main::pad_map_shortcut(button, false, false),
            native_pointer::Panel::Help => self.controls_help.pad_shortcut(button),
            native_pointer::Panel::Pause if self.pause_snapshot().operation != native_pause_menu::Operation::Loading =>
                native_controls_help::pause_shortcut(button),
            _ => None,
        });
        if shortcut.is_some() || frame.changes().any(|change| change.down) {
            self.audio_gesture();
        }
        for change in frame.changes() {
            self.native_key(
                event_loop,
                change.key,
                if change.down {
                    ElementState::Pressed
                } else {
                    ElementState::Released
                },
                false,
                true,
            );
            if photo && !self.photo.active() { break; }
        }
        if let Some(key) = shortcut {
            self.native_key(event_loop, key, ElementState::Pressed, false, true);
            self.native_key(event_loop, key, ElementState::Released, false, true);
        }
        if photo && self.photo.active() && self.visible_panel(focused) == native_pointer::Panel::None {
            match self.photo.pad_motion(self.scene_epoch, frame.panel_shortcut(), frame.panel_drag) {
                Ok(true) => {
                    self.photo_error = None;
                    self.refresh(0.);
                }
                Ok(false) => {}
                Err(error) => self.photo_error = Some(error.to_string()),
            }
        } else if !photo && shortcut.is_none() && let Some(button @ (2 | 3)) = frame.panel_shortcut()
            && let Err(error) = self.camera_panel_pad(button, focused)
        {
            tracing::warn!(%error, "camera controller action unavailable");
        }
        if !panel && focused && !self.photo.active() {
            // Source mapping is already computed by the same pad state.
            if self.overhead_input_available() && let Err(error) = self.overhead_zoom.pad(frame.zoom) {
                tracing::debug!(%error,"pad overhead zoom refused");
            }
            let [right, down] = frame.look_degrees;
            if right != 0. || down != 0. {
                self.street_look(right,down);
            }
            self.key_controls();
        }
    }
    fn poll_gamepad(&mut self, event_loop: &ActiveEventLoop, dt: f64) {
        if self.options.scripted {
            self.sync_haptics();
            return;
        }
        let raw = self.pad_device.poll();
        self.sync_haptics();
        self.apply_gamepad(
            event_loop,
            raw,
            self.input_focused && !self.visibility.hidden() && !self.occluded && !self.suspended,
            dt,
        );
    }
    fn key_controls(&mut self) {
        self.input = self.pad.merge(Controls {
            throttle:(self.keys.contains(&KeyCode::KeyW) || self.keys.contains(&KeyCode::ArrowUp)) as u8 as f64
                -(self.keys.contains(&KeyCode::KeyS) || self.keys.contains(&KeyCode::ArrowDown)) as u8 as f64,
            steer:(self.keys.contains(&KeyCode::KeyA) || self.keys.contains(&KeyCode::ArrowLeft)) as u8 as f64
                -(self.keys.contains(&KeyCode::KeyD) || self.keys.contains(&KeyCode::ArrowRight)) as u8 as f64,
            handbrake:(self.game.driving||self.player_air.active()||self.tram_service.owner.as_ref().is_some_and(|o|o.driving())) && self.keys.contains(&KeyCode::Space),
            run:self.keys.contains(&KeyCode::ShiftLeft) || self.keys.contains(&KeyCode::ShiftRight), jump:self.input.jump, ..Default::default()
        });
        let wheel=self.render_life_size() || (self.options.heading_up && !self.photo.active());
        self.merge_street_touch(wheel);
        if wheel {
            let nose=self.tram_service.owner.as_ref().filter(|o|o.driving())
                .and_then(|o|o.service.actor(o.ride.vehicle?)).map(|v|v.parts[0].angle);
            sop_app::touch::wheel_controls(&mut self.input,self.game.driving||self.player_air.active(),nose);
        }
    }
    fn mission_dialog_key(&mut self,key:native_mission_dialog::Key)->Result<bool> {
        if self.profile_frame_pending() { return self.retain_line(key); }
        let runtime=self.missions.as_mut().context("missions are unavailable for this profile")?;
        let projection=self.mission_progress.as_mut().context("mission progress is unavailable")?;
        let result=runtime.handle_dialog(u64::from(self.scene_epoch),key);
        if matches!(key,native_mission_dialog::Key::E|native_mission_dialog::Key::Enter|native_mission_dialog::Key::Space|native_mission_dialog::Key::Pointer){
            self.mission_portraits.published=false;
            self.mission_portraits.dialogue=None;
            if let Some(gpu)=&mut self.gpu{gpu.renderer.hide_mission_portraits();}
        }
        native_mission_host::observe(runtime,projection)?;
        result.map_err(Into::into)
    }
    fn mission_input(&mut self, action:sop_app::mvp::MissionAction) -> Result<bool> {
        anyhow::ensure!(!self.police.active() && !self.metro_trip.active() && !self.game.paused && !self.suspended && !self.occluded
            && !self.menu_loading && !self.startup_pending() && !self.pause_menu.is_open()
            && !self.audio_settings.is_open() && !self.first_person_settings.is_open() && !self.transfer.is_open(), "job input is currently held");
        if matches!(action,sop_app::mvp::MissionAction::Next) {
            return self.mission_dialog_key(native_mission_dialog::Key::Enter);
        }
        if self.profile_frame_pending() { return self.retain_job(action); }
        // Unknown courier progress keeps the legacy Taxi-only admission. The
        // full host proves actual pedestrian resources separately and refuses
        // every unported job definition before accepting a new plan.
        if self.missions.as_ref().is_some_and(|m|m.snapshot().state==sop_core::taxi_mission::State::Idle)
            && !(self.game.driving && self.game.car.four_wheel().is_some_and(|c|c.class==sop_core::vehicle::FourWheelClass::Taxi))
            && self.missions.as_ref().is_none_or(|m|m.courier_done().is_none()) {
            return Ok(false);
        }
        self.mission_action(native_mission_host::Action::Key(match action {
            sop_app::mvp::MissionAction::Job=>sop_core::taxi_mission::Key::J,
            sop_app::mvp::MissionAction::Another=>sop_core::taxi_mission::Key::K,
            sop_app::mvp::MissionAction::Next=>unreachable!(),
        }))
    }
    fn stop_missions_for_scene(&mut self) -> Result<()> {
        anyhow::ensure!(self.city_continuation.is_none()&&!self.medical.pending()&&!self.fire.pending()&&!self.refuse.pending(),"settle actual city Source prefix before semantic reset");
        if self.missions.as_ref().is_some_and(|m|m.snapshot().state != sop_core::taxi_mission::State::Idle
            || m.dialog_active() || m.owns_handoff()) {
            self.mission_action(native_mission_host::Action::Stop)?;
        }
        Ok(())
    }
    fn prepare_mission_sources(&self,epoch:u64,mission_available:bool)->Result<Option<Box<native_fire_sources::Sources>>>{
        let scene_epoch=u32::try_from(epoch)?;
        let primary=self.city_ids.as_ref().map_or_else(||native_traffic::Limits::default().agents,|ids|ids.capacity());
        let ids=self.menu_candidate.as_ref().filter(|c|c.epoch==scene_epoch).and_then(|c|c.ids.as_ref()).or(self.city_ids.as_ref());
        self.prepare_mission_sources_for(epoch,mission_available,primary,ids)
    }
    fn mission_sources_requested(&self,mission_available:bool)->bool{
        let services=self.options.fire_brigade||self.options.player_helicopters||self.options.police||self.options.ambulances||self.options.refuse;
        self.options.stream&&self.options.traffic&&self.options.crowd&&(mission_available||services)
    }
    fn prepare_mission_sources_for(&self,epoch:u64,mission_available:bool,primary:usize,ids:Option<&sop_core::city_identity::CityIds>)->Result<Option<Box<native_fire_sources::Sources>>>{
        if !self.mission_sources_requested(mission_available){return Ok(None);}
        let scene_epoch=u32::try_from(epoch)?;
        if self.fire.source_epoch()==Some(scene_epoch)&&self.fire.sources.is_some(){return Ok(None);}
        let stream=self.streaming.as_ref().context("Source reference graph not prepared")?;
        // Initial prepare_app runs before its issuer exists. This is the SAME
        // declared primary room used by fresh_city_ids/NativeTraffic, not a new pool.
        let source=if let Some(ids)=ids{native_fire_sources::Sources::new_with_cache(&stream.navigation.drive,ids,&stream.cache)?}
            else{native_fire_sources::Sources::new_primary_with_cache(&stream.navigation.drive,primary,&stream.cache)?};
        Ok(Some(Box::new(source.context("Source semantic candidate Cache prepayment unavailable")?)))
    }
    fn install_mission_seed(&mut self, seed:Result<saves::mission::Seed,saves::mission::Unavailable>, epoch:u64)->Result<()> {
        let sources=self.prepare_mission_sources(epoch,seed.is_ok())?;
        self.install_mission_seed_prepared(seed,epoch,sources)
    }
    fn install_mission_seed_prepared(&mut self,seed:Result<saves::mission::Seed,saves::mission::Unavailable>,epoch:u64,sources:Option<Box<native_fire_sources::Sources>>)->Result<()> {
        if !(self.options.stream && self.options.traffic && self.options.crowd) { return Ok(()); }
        let scene_epoch=u32::try_from(epoch)?;
        if self.fire.source_epoch()!=Some(scene_epoch){self.fire.replace_scene(scene_epoch);}
        if let Some(sources)=sources{self.fire.sources=Some(sources);}
        let seed=match seed {
            Ok(seed)=>seed,
            Err(error)=> {
                self.missions=None;
                self.mission_progress=None;
                self.mission_unavailable=Some(error.to_string());
                self.mission_portrait_context_changed();
                return Ok(());
            }
        };
        let lang=self.pause_menu.status().language;
        // An unsupported unowned field remains opaque in the source save.
        // Disable this family explicitly rather than inventing a zero counter.
        let courier_done=seed.courier_done().ok();
        let tour_done=seed.tour_done().ok();
        let fetch_done=seed.fetch_done().ok();
        let wreck_done=seed.wreck_done().ok();
        let getaway_done=seed.getaway_done().ok();
        let ambulance_done=seed.ambulance_done().ok();
        let fire_done=seed.fire_done().ok();
        let tram_done=seed.tram_done().ok();
        let fire_credit=if fire_done.is_some()&&self.streaming.is_some(){Some(native_mission_fire::Credit::prepare(self.streaming.as_ref().context("mission Fire credit navigation")?.navigation.drive.budget())?)}else{None};
        // Complete immutable Source hospital catalogue, prepaid before any
        // scheduler/seed publication. This does not start an AI medical call.
        let hospitals=if ambulance_done.is_some()&&self.streaming.is_some(){
            let stream=self.streaming.as_ref().context("mission canonical hospital map/navigation")?;
            let index=stream.index();
            let owner=native_mission_runtime::Hospitals::prepare(index,stream.navigation.drive.budget())?;
            anyhow::ensure!(owner.owns(index),"mission foreign hospital map owner");Some(owner)
        }else{None};
        if let Some(runtime)=&mut self.missions {
            runtime.replace_progress_with_work_after_stop(runtime.epoch(),epoch,seed.progress(),courier_done,tour_done,fetch_done)?;
            runtime.replace_wreck_after_stop(wreck_done)?;
            runtime.replace_getaway_after_stop(getaway_done)?;
            runtime.enable_tram_after_stop(tram_done)?;
            if self.streaming.is_some(){runtime.replace_ambulance_after_stop(ambulance_done,hospitals)?;}else{runtime.stage_ambulance_counter_after_stop(ambulance_done)?;}
            if self.streaming.is_some(){runtime.replace_fire_after_stop(fire_done,fire_credit)?;}else{runtime.stage_fire_counter_after_stop(fire_done)?;}
            runtime.set_language(epoch,lang)?;
            self.mission_progress=Some(native_mission_progress::State::new_with_service_work(seed,runtime.scope().clone()));
        } else {
            let mut runtime=native_mission_runtime::NativeMissionRuntime::new_with_work(epoch,seed.progress(),courier_done,tour_done,fetch_done,lang)?;
            runtime.replace_wreck_after_stop(wreck_done)?;
            runtime.replace_getaway_after_stop(getaway_done)?;
            runtime.enable_tram_after_stop(tram_done)?;
            if self.streaming.is_some(){runtime.replace_ambulance_after_stop(ambulance_done,hospitals)?;}else{runtime.stage_ambulance_counter_after_stop(ambulance_done)?;}
            if self.streaming.is_some(){runtime.replace_fire_after_stop(fire_done,fire_credit)?;}else{runtime.stage_fire_counter_after_stop(fire_done)?;}
            self.mission_progress=Some(native_mission_progress::State::new_with_service_work(seed,runtime.scope().clone()));
            self.missions=Some(runtime);
        }
        if let Some(runtime)=self.missions.as_mut(){runtime.set_automatic(!self.options.go);}
        self.mission_unavailable=None;
        self.mission_portrait_context_changed();
        Ok(())
    }
    fn cycle_status(&self) -> serde_json::Value {
        let renderer = self.gpu.as_ref().map(|g| &g.renderer);
        serde_json::json!({"requested":self.options.cycles,"consumers_requested":self.cycle_consumers_requested(),"assets_ready":self.cycle_visuals.is_some(),
            "ready":renderer.is_some_and(|r|native_cycle_view::Ready::from_renderer(r).basic()),"error":self.cycle_error,
            "view":self.cycle_visuals.as_ref().map(|v|v.status()),"contacts":self.cycle_contacts.as_ref().map(|c|c.status()),
            "render":renderer.and_then(|r|r.city_cycle_status()),"simple_people":renderer.and_then(|r|r.simple_people_status()),"natural_m013":self.cycle_visuals.as_ref().and_then(|v|v.natural_status()),
            "environment_ready":renderer.is_some_and(|r|r.city_cycle_environment_ready()),
            "ground_bags":renderer.and_then(|r|r.ground_bag_status()),
            "carried_bag":{"carried":self.carried_bag.carried(),"parcel":self.carried_bag.parcel(),
                "back":self.carried_bag.back(),"interaction_ready":self.cycle_contacts.as_ref().is_some_and(|c|c.bag_interaction_ready())},
            "gpu_buffer_bytes":renderer.map(|r|r.retained_city_cycle_buffer_bytes()+r.retained_simple_people_buffer_bytes()+r.retained_ground_bag_buffer_bytes()),
            "prepared_cpu_bytes":self.cycle_visuals.as_ref().map(|v|v.assets.retained_bytes()),
            "view_cpu_bytes":self.cycle_visuals.as_ref().map(|v|v.retained_bytes()),"parked_picture_credit":self.cycle_visuals.as_ref().map(|v|v.parked_credit_bytes()),
            "renderer_cpu_bytes":renderer.map(|r|r.retained_city_cycle_cpu_bytes()+r.retained_simple_people_cpu_bytes()+r.retained_ground_bag_cpu_bytes())})
    }
    fn departures_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":self.options.departures.is_some(),"availability":self.departures.availability,
            "error":self.departures.error,"name":self.departures.name,"platform":self.departures.platform,
            "rows":self.departures.rows,"revision":self.departures.revision(),"catalog_sha256":self.departures_catalog,
            "encoded_catalogue_bytes":self.departures_encoded,
            "catalogue_credit_bytes":self.departures.catalogue_credit.as_ref().map_or(0,|c|c.bytes()),
            "scheduled_book":self.departures.prepared.as_ref().map(|p|p.book.stats()),
            "pilot227_catalogue_trips":self.departures.prepared.as_ref().and_then(|p|p.routes.pilot.as_ref()).map_or(0,|p|p.trips().len()),
            "stop_count":self.departures.prepared.as_ref().map(|p|p.stops.stops.len()),
            "placed":self.departures.prepared.as_ref().map(|p|p.stops.stops.iter().filter(|s|s.placed).count()),
            "sign_source_ready":self.stop_sign_source.is_some(),"sign_cpu_bytes":self.stop_sign_source.as_ref().map(|s|s.retained_bytes()),
            "sign_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.stop_signs_ready()),
            "sign_render":self.gpu.as_ref().and_then(|g|g.renderer.stop_sign_status()),
            "sign_gpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_stop_sign_buffer_bytes()+g.renderer.retained_stop_sign_texture_bytes()),
            "sign_renderer_cpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_stop_sign_cpu_bytes()),
            "sign_placements":self.stop_sign_source.as_ref().map(|source|source.signs().iter().filter_map(|sign|self.departures.prepared.as_ref()?.stops.stops.get(sign.key as usize).map(|s|serde_json::json!({"key":sign.key,"placed":s.placed,"x":s.x,"y":s.y,"angle":s.angle}))).collect::<Vec<_>>()),
            "hud_lines":self.departures_hud,"placement":self.stop_placement.status(),
            "bank":self.stop_bank.status(self.gpu.as_ref().map(|g|&g.renderer))})
    }
    // Both surface and underground extraction use the same presentation RNG.
    // Repainting a paused frame applies the existing offset without a draw.
    fn camera_shake_step(dt:f64, shake:&mut f64, jitter:&mut [f64;2],
        random:&mut native_crash_camera::CameraRandom, overhead:Option<&mut sop_core::Camera>) {
        if dt>0. {
            *shake*=(-6.*dt).exp();
            // Source draws the pair even on an unshaken street picture.
            // Retained frames reuse the last pair without advancing the stream.
            *jitter=std::array::from_fn(|_| (random.draw()-0.5) * *shake * 2.);
        }
        Self::apply_camera_jitter(*jitter,overhead);
    }
    fn apply_camera_jitter(jitter:[f64;2],overhead:Option<&mut sop_core::Camera>){
        if let Some(camera)=overhead {
            for (i,d) in [(0,jitter[0]),(2,jitter[1])] {
                camera.eye[i]+=d;
                camera.target[i]+=d;
            }
        }
    }

    fn refresh(&mut self, dt: f64) {
        self.latch_scripted_product_error();
        self.refresh_inner(dt);
        // A support/lifecycle hold retains the preceding coherent surface, but
        // extraction can already have queued real buffer/texture writes. No
        // draw submission will flush them on this path. Acknowledge that paid
        // prefix before another retry can create a second staging owner.
        if (!self.presentation_frame_ready || self.suspended || self.occluded)
            && let Some(gpu)=&self.gpu
            && let Err(error)=self.runtime.block_on(gpu.renderer.wait_source_preparation())
            && !self.recover_observed_device_loss()
        {
            self.scripted_product_fault.record_error("held Source Queue",&error);
            self.failure=Some(format!("held Source Queue acknowledgement: {error:#}"));
        }
        self.latch_scripted_product_error();
    }
    fn refresh_inner(&mut self, dt: f64) {
        if !self.controls_help.updates_open(){self.update_notice.leave_panel();}
        if let Err(error)=self.finish_stopped_picture(){tracing::error!(%error,"stopped picture completion");}
        if self.scene_stop.pending_reset&&self.pending_restore.is_none()&&self.cold_startup.is_none()&&!self.menu_loading&&let Err(error)=self.reset_game_when_ready(){self.scene_stop.pending_reset=false;tracing::warn!(%error,"deferred native reset refused");}
        if let Some(opened)=self.source_links.poll()&&self.controls_help.accepts_link(self.source_links.last_destination()){self.controls_help.report_link(opened);}
        self.poll_live_weather();
        if self.manual_quality_pending(){
            self.presentation_frame_ready=false;
            self.refresh_manual_quality_hud();
            return;
        }
        // A normal support hold may return after computing a new camera but
        // before refreshing all retained draw packets. Keep the last presented
        // surface until this complete extraction reaches its publication point.
        self.presentation_frame_ready = false;
        let extract_phase = native_cpu_phase("extract_areas");
        match self.prepare_car_areas(){Ok(true)=>{},Ok(false)=>return,Err(error)=>{tracing::warn!(%error,"car area Source preparation held");return;}}
        // A CPU view survives recovery; its prior-device base packet does not.
        // Only the final successful static update may republish this input.
        self.street_lamps.input = None;
        if self.recover_observed_device_loss(){return;}
        self.mission_portraits_frame();
        if self.cycle_take.active(){return;}
        self.update_satnav(0.);
        self.refresh_navigation_line();
        if let Err(error)=self.refresh_navigation_map(){tracing::debug!(%error,"map picture is preparing");}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_bridge_arches");
        if let Err(error)=self.prepare_charles_arches(){self.charles_arches.error=Some(format!("{error:#}"));}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_bridge_statues");
        if let Err(error)=self.prepare_charles_statues(){self.charles_statues.error=Some(format!("{error:#}"));}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_bridge_stone");
        if let Err(error)=self.prepare_charles_stone(){self.charles_stone.error=Some(format!("{error:#}"));}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_responders");
        self.prepare_source_footfall();self.maybe_prepare_metro_trip();self.prepare_metro_trip_gpu();self.prepare_police();self.prepare_player_air();self.prepare_police_air();self.prepare_police_tracks();
        if let Err(error)=self.prepare_heavy_roads(){self.heavy_roads.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_medical(){self.medical.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_refuse(){self.refuse.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_fire(){self.fire.error=Some(format!("{error:#}"));}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_transport");
        if let Err(error)=self.prepare_tram_service(){self.tram_service.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_bus_service(){self.bus_service.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_stop_bank(){self.stop_bank.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_ferries(){self.ferries.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_boats(){self.boats.error=Some(format!("{error:#}"));}
        if let Err(error)=self.prepare_funicular(){self.funicular.error=Some(format!("{error:#}"));}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_donors");
        match self.join_probe_families(){Ok(true)=>{},Ok(false)=>return,Err(error)=>{
            if self.recover_observed_device_loss(){return;}
            self.failure=Some(format!("Source probe family publication: {error:#}"));return;
        }}
        match self.prepare_civilian_donors(){Ok(true)=>{},Ok(false)=>return,Err(error)=>{self.cycle_error=Some(format!("actual donor preparation: {error:#}"));if self.crowd_visuals.as_ref().is_some_and(|view|view.donors.is_some()){return;}}}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_map");
        let place_point = self.place_point();
        self.metro_trip.inspector_option(self.police.inspector.is_some());
        // Hidden updates retire the published frame without advancing the 12 Hz clock.
        self.refresh_minimap(dt);
        if self.started.is_some() && !self.start.holds() && !self.menu_loading
            && self.pending_restore.is_none() && self.cold_startup.is_none()
            && let Err(error) = self.refresh_street()
        {
            self.minimap_error = Some(format!("street name: {error:#}"));
        }
        let pause_snapshot = self.pause_snapshot();
        let saved_snapshot = self.saved_snapshot();
        self.sync_audio_state();
        self.sync_touch_horn();
        if self.audio_events.horn_held() && !self.game.driving {
            self.horn_input(false);
        }
        // A retired/preparing device has no visual consumer. Preserve the CPU
        // pose/history and render clocks until its resources are installed.
        // Cold Game.car storage is not a world actor until real stock/restore
        // commits. Keep its GPU bank unposed while streaming resolves readiness.
        if self.gpu.is_none() || self.initializing
            || self.startup_pending() && !self.held_start_preview() {
            return;
        }
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_camera");
        let settings_now = self.settings_panel.is_open().then(|| self.settings_snapshot());
        let map_walking=self.map_walking();
        let pad_camera = self.pad.using_pad() && self.settings_view_available() && self.first_person_settings.is_open()
            && self.camera_panel_ready(self.input_focused || self.options.scripted);
        let pad_photo = pad_camera && self.photo_scene_available();
        let metro_footer=self.metro_trip.active().then(||self.metro_save_footer()).flatten();
        // Both views must paint the same modal rows and hit regions, even
        // after streaming retires the station where the passenger boarded.
        let modal=self.controls_help.is_open() || self.navigation_map.active() || self.photo.active()
            || self.transfer.is_open() || self.first_person_settings.is_open() || self.audio_settings.is_open()
            || settings_now.is_some() || self.saved_games.is_open() || self.weather.borrow().open || self.pause_menu.is_open();
        macro_rules! paint_modal {
            ($gpu:ident,$layout:ident) => {{
                let clock=&self.progress.clock;
                if self.controls_help.is_open() {
                    let rows = if self.pad.using_pad() {
                        self.pad_hints.controls_card(self.controls_help.pad_lines())
                    } else {
                        self.controls_help.rows()
                    };
                    // The pad card has different glyph positions and actions. A
                    // pointer takeover must first paint the clickable keyboard rows.
                    $layout = $gpu.renderer.hud_with_layout(rows, $gpu.config.width, $gpu.config.height)
                        .filter(|_| !self.pad.using_pad());
                } else if self.navigation_map.active() {
                    let rows=self.navigation_map.rows(self.pause_menu.status().language,map_walking,self.pad.using_pad(),self.satnav.target().is_some());$layout=$gpu.renderer.hud_with_layout(rows,$gpu.config.width,$gpu.config.height);
                } else if self.photo.active() {
                    let rows=self.photo.rows((clock.hour()*60.+clock.minute()) as u32,self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs,self.pad.using_pad(),self.photo_error.as_deref());
                    $layout=$gpu.renderer.hud_with_layout(rows,$gpu.config.width,$gpu.config.height);
                } else if self.transfer.is_open() {
                    $layout=$gpu.renderer.hud_with_layout(self.pad_hints.panel(self.transfer.rows(),self.pad.using_pad(),12), $gpu.config.width, $gpu.config.height);
                } else if self.first_person_settings.is_open() {
                    let rows = self.first_person_settings.rows(native_first_person_settings::Snapshot {
                        prefs: self.audio_preferences.first_person(),
                        profile: self.audio_preferences.profile_mode(),
                        last: self.first_person_receipt,
                        reduced_motion: self.reduced_motion.value,
                    });
                    let hints = if pad_camera {
                        self.pad_hints.controls_card(native_photo_main::camera_pad_rows(rows, self.game.view,
                            self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs, pad_photo))
                    } else {
                        self.pad_hints.panel(rows, self.pad.using_pad(), 8)
                    };
                    $layout=$gpu.renderer.hud_with_layout(hints, $gpu.config.width, $gpu.config.height);
                } else if self.audio_settings.is_open() {
                    use native_audio_settings::{Output, Snapshot};
                    let output = if self.audio_error.is_some() {
                        Output::Error
                    } else if self.sound.as_ref().is_some_and(|s| !s.output_online()) {
                        Output::Reconnecting
                    } else if self.sound.is_some() {
                        Output::Ready
                    } else if self.audio_pending.is_some() {
                        Output::AwaitingGesture
                    } else {
                        Output::Loading
                    };
                    let rows = self.audio_settings.rows(Snapshot {
                        prefs: self.audio_preferences.audio(),
                        effective_on: self.audio_preferences.effective_on(),
                        output,
                        profile: self.audio_preferences.profile_mode(),
                        last: self.audio_preference_receipt,
                    });
                    $layout=$gpu.renderer.hud_with_layout(self.pad_hints.panel(rows,self.pad.using_pad(),12), $gpu.config.width, $gpu.config.height);
                } else if let Some(snapshot) = settings_now {
                    let rows = self.settings_panel.rows(snapshot);
                    $layout=$gpu.renderer.hud_with_layout(self.pad_hints.panel(rows,self.pad.using_pad(),0), $gpu.config.width, $gpu.config.height);
                } else if self.saved_games.is_open() {
                    self.saved_games.sync_controller(self.pad.using_pad(), saved_snapshot);
                    let rows = self
                        .saved_games
                        .rows(saved_snapshot, self.launched.elapsed());
                    // This panel renders its own localized device hints. Leave save text intact.
                    $layout=$gpu.renderer.hud_with_layout(rows, $gpu.config.width, $gpu.config.height);
                } else if self.weather.borrow().open {
                    let mut weather=self.weather.borrow_mut();let rows=weather.rows(self.pause_menu.status().language,self.progress.weather.kind(),self.progress.weather.fixed,self.progress.weather.live);$layout=$gpu.renderer.hud_with_layout(self.pad_hints.panel(rows,self.pad.using_pad(),10),$gpu.config.width,$gpu.config.height);
                } else if self.pause_menu.is_open() {
                    let rows = self.pause_menu.rows(pause_snapshot);
                    $layout=$gpu.renderer.hud_with_layout(self.pad_hints.panel(rows,self.pad.using_pad(),13), $gpu.config.width, $gpu.config.height)
                        .filter(|_| !self.pad.using_pad());
                }
            }};
        }
        let tram_detail=self.render_models();
        let Some(mvp) = &self.mvp else {
            return;
        };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        self.presentation_error = None;
        // A re-aimed unpublished start can switch to Overhead before its
        // genuine SELF page arrives. Keep the retained canvas, just as Third's
        // camera does, rather than asking live extraction for a provisional
        // Original/SELF pose. This does not admit a frame or release the start.
        if self.held_start_preview()&&!world.ready(self.game.walker.x,self.game.walker.y){return;}
        if self.metro_trip.trip.is_some() && !world.ready(self.game.walker.x,self.game.walker.y) {
            let dt=if self.game.paused||self.suspended||self.occluded {0.}else{dt};
            if let Err(e)=self.refresh_metro_picture(true,dt){self.metro_trip.gpu_error=Some(format!("{e:#}"));}
            let panel=self.pointer_panel();
            let lang=self.pause_menu.status().language;
            let gpu=self.gpu.as_mut().unwrap();
            let mut layout=None;
            if modal {
                paint_modal!(gpu,layout);
            } else {
                match self.metro_trip.rows_with_status(lang,&self.progress.wallet,self.pad.using_pad(),
                    (gpu.config.height.saturating_sub(16)/20) as usize,metro_footer) {
                    Ok(rows)=>gpu.renderer.hud(rows,gpu.config.width,gpu.config.height),
                    Err(e)=>{self.failure=Some(format!("Metro UI: {e:#}"));return;}
                }
            }
            self.pointer.publish(panel,layout);
            self.pointer.publish_corners(None);
            self.pointer.job=None;
            self.pointer.controls=None;
            self.transit_card=None;
            self.live_status.language(lang);
            if self.live_status.begin(self.input_focused && !self.options.scripted
                && !self.suspended && !self.occluded && !self.exit_requested) {
                let visible=gpu.renderer.hud_lines().unwrap_or_default();
                if modal {
                    self.live_status.panel(panel,false,visible);
                } else {
                    self.live_status.transit(&self.metro_trip,None,None,visible);
                }
            }
            if let Err(error)=self.refresh_cutaway(){tracing::warn!(%error,"Source Metro cutaway proof held");}
            return;
        }
        let door_dt=if self.game.paused||self.suspended||self.occluded {0.}else{dt};
        if let Some(traffic)=&mut self.city_traffic&&let Err(error)=traffic.advance_bus_doors(door_dt){self.bus_service.error=Some(format!("{error:?}"));}
        let shut=self.player_vehicle.advance_car_presentation(&mut self.game,door_dt);
        self.player_vehicle.refresh_support(&mut self.game,&world);
        let previous_camera = self.camera;
        let camera_dt = if self.game.paused || self.suspended || self.occluded {
            0.
        } else {
            dt
        };
        self.follow_error = None;
        let walking_eye = self.walking_eye();
        native_desktop::constrain_pitch(self.game.view, walking_eye, &mut self.game.orbit_pitch);
        let previous_cockpit = self.cockpit.take();
        self.cockpit_refusal = None;
        match self.prepare_cockpit(&world) {
            Ok(cockpit) => self.cockpit = cockpit,
            Err(
                error @ (native_vehicle_eye::Error::Unready
                | native_vehicle_eye::Error::UnsupportedBody
                | native_vehicle_eye::Error::Inactive),
            ) => {
                self.cockpit_refusal = Some(error);
            }
            Err(error) => {
                self.cockpit_refusal = Some(error);
                self.cockpit = previous_cockpit;
                self.camera = previous_camera;
                return;
            }
        }
        if previous_cockpit.is_some()
            && self.cockpit.is_none()
            && let Err(error) = self.native_follow.reset()
        {
            self.follow_error = Some(error);
            self.cockpit = previous_cockpit;
            self.camera = previous_camera;
            return;
        }
        use sop_app::overhead_zoom::Subject;
        let metro_watch=self.metro_trip.trip.is_some();
        let watching=self.approaching();
        if metro_watch || self.player_air.active(){self.waiting_view=Default::default();}
        let turning=self.options.heading_up && self.game.view==View::Overhead && !metro_watch
            && !self.player_air.active() && !self.photo.free();
        let driving_subject=if turning {Subject::CentredDrive} else {Subject::Drive};
        if metro_watch || watching.is_some() || self.waiting_view.platform.is_some(){
            self.photo.end_return();
        }
        let mapped=|p|self.streaming.as_ref().is_some_and(|s|s.coverage.at(p).is_some());
        let surface_dt=if self.photo.running_preview(self.scene_epoch) && !self.suspended && !self.occluded {
            dt.min(0.05)
        }else{camera_dt};
        let mut surface=native_photo_main::Surface{zoom:&mut self.overhead_zoom,epoch:self.scene_epoch,
            photo:&mut self.photo,missing:&mut self.waiting_view.missing};
        let overhead = if self.metro_trip.trip.is_some() {
            Ok(())
        } else if let Some((_, air)) = self.player_air.current() {
            let [x,y]=air.point;
            if let Some(h) = native_overhead_zoom::flight_height(&world,x,y) {
                let subject=Subject::Helicopter{speed:air.speed(),above_ground:air.z-h};
                surface.follow(subject,[air.point,air.velocity],surface_dt,
                    |x,y|native_overhead_zoom::flight_height(&world,x,y),mapped)
            } else { Err(native_overhead_zoom::Error::Camera) }
        } else {
            let w=&self.game.walker;
            let (point,velocity,support,subject)=if self.game.driving {
                let c=&self.game.car;
                ([c.x,c.y],[c.vx,c.vy],&self.game.car_support,driving_subject(c.speed()))
            } else {
                let subject=if self.tram_service.driving(){
                    let Some(actual)=self.tram_service.owner.as_ref().and_then(|o|o.ride.actual(&o.service).ok()) else {
                        self.overhead_zoom_error=Some(native_overhead_zoom::Error::Camera);
                        self.camera=previous_camera;
                        return;
                    };
                    Subject::TramDriver{speed:actual.speed,centred:turning}
                }else if let Some(o)=self.tram_service.owner.as_ref().filter(|o|o.active()){
                    Subject::Tram(o.ride.scale)
                }else{Subject::Foot};
                ([w.x,w.y],[w.vx,w.vy],&self.game.walker_support,subject)
            };
            let view=support.view(&world);
            let above=if !self.game.driving && (w.flight.is_some() || support.level==Some(sop_core::support::ROOFTOP)) {
                world.ready(w.x,w.y).then(||view.height(w.x,w.y)+w.visual_offset())
            }else if support.level.is_some_and(|level|level<0) && world.ready(point[0],point[1]){
                let terrain=world.terrain_height(point[0],point[1]);
                support.height.filter(|z|terrain-z>sop_core::support::CLIMB).map(|z|terrain.max(z))
            }else{None};
            let floor=|x,y|above.or_else(||world.ready(x,y).then(||view.height(x,y)));
            if watching.is_some() || self.waiting_view.platform.is_some(){
                let follow=native_waiting_view::Follow{subject,point,velocity,target:watching};
                self.waiting_view.step(&mut self.overhead_zoom,self.scene_epoch,follow,camera_dt,&world,floor)
            }else{
                surface.follow(subject,[point,velocity],surface_dt,floor,mapped)
            }
        };
        self.overhead_zoom_error=overhead.err();
        if self.overhead_zoom_error.is_some() && self.game.view==View::Overhead && !self.photo.free(){
            self.camera=previous_camera;
            return;
        }
        if self.photo.free() {
            match self.photo.frame(self.scene_epoch, |x,y|world.ready(x,y).then(||world.ground(x,y))) {
                Ok(Some(camera))=>{
                    if self.overhead_zoom.viewpoint(self.scene_epoch).is_some()
                        && let Err(error)=self.overhead_zoom.cut_centre(self.scene_epoch,
                            [camera.target[0],-camera.target[2]],Some(camera.target[1])) {
                        self.overhead_zoom_error=Some(error);self.camera=previous_camera;return;
                    }
                    self.camera=Some(camera);
                },
                Ok(None)=>{self.camera=previous_camera;},
                Err(error)=>{self.photo_error=Some(error.to_string());self.camera=previous_camera;return;},
            }
        } else if self.metro_trip.trip.is_some() {
            match self.metro_trip.camera(camera_dt,&mut self.overhead_zoom,self.game.view!=View::Overhead) {
                Ok(Some(camera))=>self.camera=Some(camera),
                Ok(None)=>self.camera=previous_camera,
                Err(e)=>{self.metro_trip.gpu_error=Some(e.to_string());self.camera=previous_camera;return;}
            }
        // Taxi.seat already moved the walker to the passenger position.
        // Only a bus or tram passenger becomes a chase subject in Third.
        } else if self.bus_service.active() && self.game.view==View::Third {
            let id=self.bus_service.owner.as_ref().unwrap().ride.vehicle.unwrap();
            let v=self.city_traffic.as_ref().and_then(|t|t.vehicle(id)).or_else(||self.city_motion.as_ref().and_then(|(m,_)|m.vehicle(id))).expect("actual bus camera body");
            match self.native_follow.transit_frame(&mut self.game,&world,native_follow::Transit::Bus(&v.car),previous_camera,camera_dt){Ok(camera)=>self.camera=Some(camera),Err(error)=>{self.follow_error=Some(error);self.camera=previous_camera;return;}}
        } else if self.tram_service.active() && self.game.view==View::Third {
            let owner=self.tram_service.owner.as_ref().unwrap();
            let actual=owner.ride.actual(&owner.service).expect("owned tram camera");
            match self.native_follow.transit_frame(&mut self.game,&world,native_follow::Transit::Tram(actual.parts[2],actual.speed),previous_camera,camera_dt){Ok(camera)=>self.camera=Some(camera),Err(error)=>{self.follow_error=Some(error);self.camera=previous_camera;return;}}
        } else if let Some((_,air))=self.player_air.current(){
            if self.game.view==View::Overhead{
                match self.overhead_zoom.scene_frame(){
                    Ok(camera)=>self.camera=Some(camera),
                    Err(error)=>{self.overhead_zoom_error=Some(error);self.camera=previous_camera;return;}
                }
            }else{
                match self.native_follow.aircraft_frame(&mut self.game,air,previous_camera,camera_dt){Ok(camera)=>self.camera=Some(camera),Err(error)=>{self.follow_error=Some(error);self.camera=previous_camera;return;}}
            }
        } else if let Some(cockpit) = self.cockpit {
            self.native_follow.rest();
            self.camera = Some(cockpit.frame.camera);
        } else if self.game.view == View::Third
            || (self.game.view == View::Eye && self.game.driving)
        {
            let frame=if let Some(view)=self.ferries.camera_ground(&world,self.scene_epoch){self.native_follow.frame(&mut self.game,&view,previous_camera,camera_dt)}else if let Some(view)=self.boats.camera_ground(&world,self.scene_epoch,&self.game){self.native_follow.frame(&mut self.game,&view,previous_camera,camera_dt)}else{self.native_follow.frame(&mut self.game,&world,previous_camera,camera_dt)};
            match frame {
                Ok(camera) => self.camera = Some(camera),
                Err(error) => {
                    self.follow_error = Some(error);
                    self.camera = previous_camera;
                    // Keep the last coherent presentation until support is ready.
                    // A failed frame must not feed invalid heights into eye/pose extraction.
                    return;
                }
            }
        } else {
            self.native_follow.rest();
            self.camera = if self.game.view == View::Overhead {
                let zoomed=self.overhead_zoom.scene_frame();
                match zoomed {
                    Ok(camera) => { self.overhead_zoom_error = None; Some(camera) },
                    Err(error) => { self.overhead_zoom_error = Some(error); self.camera = previous_camera; return; }
                }
            } else { Some(self.game.camera(&world,camera_dt)) };
        }
        if self.camera.is_none() {
            return;
        }
        if !self.photo.free() && (self.game.view==View::Overhead || metro_watch) {
            let nose=self.game.driving.then_some(self.game.car.h);
            match self.compass.advance(turning,nose,camera_dt) {
                Ok(up)=>self.camera.as_mut().unwrap().up=up,
                Err(error)=>{self.overhead_zoom_error=Some(error);self.camera=previous_camera;return;}
            }
        }
        let shake_view=(self.game.view==View::Overhead || metro_watch) && !self.photo.free();
        Self::camera_shake_step(camera_dt,&mut self.camera_shake,&mut self.camera_jitter,
            &mut self.camera_random,None);
        if self.game.driving && self.render_life_size() && self.crash_camera.pending_cut() {
            let key=self.car_key();
            if let Some(camera)=&mut self.camera {
                native_crash_camera::frame(camera,&mut self.crash_camera,&world,&self.game,key,camera_dt,&mut self.camera_random);
                if self.crash_camera.angle().is_some(){self.cockpit=None;}
            }
        }
        let transit_view=self.street_lamps.city_view(self.scene_epoch,self.camera.unwrap(),250.);
        let transit_quality=self.model_quality();
        if let Err(error)=native_tram_main::refresh(self.tram_service.owner.as_mut(),&mut self.gpu.as_mut().unwrap().renderer,&world,transit_view,tram_detail,transit_quality.few_reach,camera_dt.min(0.25)){self.tram_service.gpu_error=Some(format!("{error:#}"));}
        self.car_areas.begin();
        Self::apply_camera_jitter(self.camera_jitter,self.camera.as_mut().filter(|_|shake_view));
        self.eye_error = None;
        if self.game.view != View::Overhead && self.metro_trip.trip.is_none() {
            let g = &self.game;
            let w = &g.walker;
            let air_z = self.player_air.current().map(|(_, air)| air.z);
            let base = native_follow::eye_base(g, &world, air_z);
            assert!(
                self.eye_camera.follow_height(base, camera_dt),
                "finite authoritative eye base"
            );
            if g.view == View::Eye && !g.driving && air_z.is_none() {
                let aspect = self
                    .window
                    .as_ref()
                    .map(|w| w.inner_size())
                    .filter(|s| s.height > 0)
                    .map_or(1., |s| f64::from(s.width) / f64::from(s.height));
                let motion = self.audio_events.gait_motion();
                let ferry_view=self.ferries.camera_ground(&world,self.scene_epoch);
                let boat_view=self.boats.camera_ground(&world,self.scene_epoch,&self.game);
                let ferry_eye_height=self.eye_camera.height();
                // Source: gait motion is also gated by Walking camera
                // (gentle / steady / device reduce-motion request).
                let eye_motion = walking_eye && self.walking_motion();
                self.eye_motion = Some(eye_motion);
                let result = self.eye_camera.frame_with_clearance(
                    sop_core::camera::EyeInput {
                        x: w.x,
                        y: w.y,
                        heading: w.h,
                        yaw: g.orbit_yaw,
                        pitch: g.orbit_pitch,
                        dt: camera_dt,
                        aspect,
                        wall_probe: ferry_view.is_some() || boat_view.is_some() || walking_eye && w.flight.is_none()
                            && g.walker_support.level != Some(sop_core::support::ROOFTOP)
                            && w.perch < 0.4,
                        gait_active: walking_eye && self.audio_events.gait_active(),
                        motion: eye_motion,
                        rise: motion[0],
                        sway: motion[1],
                    },
                    |x, y| {
                        if let Some(view)=&boat_view{return Ok(view.blocked([x,ferry_eye_height,-y]));}
                        if let Some(view)=&ferry_view{return Ok(view.blocked([x,ferry_eye_height,-y]));}
                        if world.ready(x, y) {
                            Ok(world.cell_at(
                                x,
                                y,
                                g.walker_support.level.unwrap_or(0),
                                g.walker_support.height.unwrap_or(0.),
                            ) != 0)
                        } else {
                            Err("first-person camera probe tile is not ready")
                        }
                    },
                );
                match result {
                    Ok(Some(mut frame)) => {
                        frame.camera.fov = native_desktop::seat_or_walking_fov(
                            walking_eye, self.audio_preferences.first_person().fov,
                        );
                        self.camera = Some(frame.camera);
                    }
                    Ok(None) => self.eye_error = Some("invalid first-person camera inputs"),
                    Err(error) => self.eye_error = Some(error),
                }
                if self.eye_error.is_some() {
                    self.camera = previous_camera;
                    return;
                }
            }
        }
        if self.game.view==View::Eye&&let Some(owner)=self.tram_service.owner.as_ref().filter(|o|o.driving()){
            match owner.driver_eye(&world){Ok(Some(eye))=>{let v=owner.ride.actual(&owner.service).expect("actual cab owner");let h=v.parts[2].angle+self.game.orbit_yaw;let pitch=self.game.orbit_pitch;let mut camera=self.camera.unwrap();camera.eye=eye;camera.target=[eye[0]+h.cos()*pitch.cos(),eye[1]+pitch.sin(),eye[2]-h.sin()*pitch.cos()];camera.up=[0.,1.,0.];self.camera=Some(camera);},Ok(None)=>{self.camera=previous_camera;return;},Err(e)=>{self.tram_service.gpu_error=Some(format!("{e:#}"));self.camera=previous_camera;return;}}
        }
        // Source upgrades can replace a Scene ticket while an unrelated car
        // still awaits presentation support. Publish the matching bench/static
        // generation first, against this FINAL camera. Otherwise ready() waits
        // for benches which the car-picture early return can never advance.
        // The surface remains retained until every later consumer completes.
        if self.game.view!=View::Overhead&&let Some(view)=self.ferries.camera_ground(&world,self.scene_epoch)&&let Some(camera)=self.camera{if let Some(camera)=view.clamp(camera){self.camera=Some(camera);}else{self.follow_error=Some(sop_core::follow_camera::Error::Unready);self.camera=previous_camera;return;}}
        if self.game.view!=View::Overhead&&let Some(view)=self.boats.camera_ground(&world,self.scene_epoch,&self.game)&&let Some(camera)=self.camera{if let Some(camera)=view.clamp(camera){self.camera=Some(camera);}else{self.follow_error=Some(sop_core::follow_camera::Error::Unready);self.camera=previous_camera;return;}}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_bodies");
        self.bin_view_error = self.update_bins().err().map(|error| format!("{error:#}"));
        let Some(mvp) = &self.mvp else { return; };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let mut staged_picture = None;
        if let Some((motion, bridge)) = &mut self.city_motion {
            let bodies = self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context());
            if let Some(traffic) = &mut self.city_traffic {
                match bridge.stage_picture(motion, traffic, &bodies, &world) {
                    Ok(Some(ready)) => staged_picture = Some(ready),
                    Ok(None) => return,
                    Err(error) => {
                        self.cycle_error.get_or_insert_with(||format!("owned presentation readiness: {error:?}"));
                        return;
                    }
                }
            }
        }
        if self.player_vehicle.city_id().is_some() {
            let result = self
                .player_vehicle
                .advance_presentation(&mut self.game, camera_dt);
            if let Err(error) = result {
                self.cycle_error = Some(format!("controlled rider clock: {error:?}"));
                return;
            }
            if self.controlled_appearance.is_none() {
                match presentation::ControlledAppearance::from_owner(
                    &self.game,
                    &self.player_vehicle,
                ) {
                    Ok(appearance) => self.controlled_appearance = Some(appearance),
                    Err(error) => {
                        self.cycle_error = Some(format!("controlled appearance: {error:#}"));
                        return;
                    }
                }
            }
        }
        let door_ear = self.source_listener();
        self.audio_events.doors_at(shut, [self.game.car.x, self.game.car.y], door_ear, self.sound.as_mut());
        let door_result = (|| -> Result<()> {
            {
                let events = &mut self.audio_events;
                let sound = &mut self.sound;
                let mut notify = |e: native_motion::DoorShut| {
                    events.doors_at(e.count, [e.x, e.y], door_ear, sound.as_mut());
                };
                self.player_vehicle
                    .advance_parked_doors(camera_dt, &mut notify)
                    .map_err(|e| anyhow::anyhow!("parked doors: {e:?}"))?;
                if let Some((motion, _)) = &mut self.city_motion {
                    motion
                        .advance_loose_doors(camera_dt, &mut notify)
                        .map_err(|e| anyhow::anyhow!("loose doors: {e:?}"))?;
                }
            }
            if let Some((motion, bridge)) = &mut self.city_motion {
                bridge
                    .refresh_loose_wheel_pictures_owned(
                        motion,
                        &self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context()),
                    )
                    .map_err(|e| anyhow::anyhow!("loose wheel picture: {e:?}"))?;
            }
            Ok(())
        })();
        if let Err(error) = door_result {
            self.cycle_error = Some(format!("{error:#}"));
            return;
        }
        let held_start_preview = self.held_start_preview();
        let bodies = match self.foreground_body_frame(&world).and_then(|mut bodies| {
            // Source CarPool.areaOf for the Original Hatch and the driven city car.
            if !held_start_preview {
                native_car_environment_main::pack_bodies(&mut self.car_areas, &mut bodies, &world)?;
            }
            Ok(bodies)
        }) {
            Ok(frame) => frame,
            Err(error) => {
                if self.player_vehicle.city_id().is_some() {
                    self.cycle_error = Some(format!("controlled foreground: {error:#}"));
                } else {
                    self.presentation_error =
                        sop_core::presentation::try_extract(&self.game, &world).err();
                }
                return;
            }
        };
        self.original_hatch_pose = (self.player_vehicle.original_present() && !held_start_preview)
            .then_some((self.scene_epoch, bodies.frame.actors[1].transform));
        self.foreground_bodies = Some(bodies);
        let bag_life_size = bodies.detailed_view && mvp.detailed_avatar.is_some()
            && self.gpu.as_ref().is_some_and(|gpu|gpu.renderer.detailed_avatar_active());
        let carried = match presentation::carried_bag_instance(&self.game, &self.carried_bag, &bodies.frame,bag_life_size) {
            Ok(instance) => instance,
            Err(error) => {
                self.cycle_error = Some(format!("carried bag pose: {error:#}"));
                return;
            }
        };
        if let Some(view)=&mut self.source_hatch {
            let result=(||->Result<()>{view.picture((self.scene_epoch,self.progress.clock.night()),mvp.formed_hatch.as_ref().context("Source Hatch model")?,(&self.game,&self.player_vehicle),&self.city_motion.as_ref().context("Source Hatch Motion")?.0,&world,(&mut self.gpu.as_mut().context("Source Hatch GPU")?.renderer,&mut self.car_areas))})();
            if let Err(e)=result{self.cycle_error=Some(format!("Source Hatch picture: {e:#}"));return;}
        }
        let render_detail=self.render_models();
        let model_quality=self.model_quality();
        let near_eye=self.camera.map(|c|self.model_eye(c));
        if self.controlled_view.id().is_some() || self.controlled_view.has_external_history() || bodies.city_four_wheel.is_some_and(|b|!self.source_hatch.as_ref().is_some_and(|v|v.owns(self.scene_epoch,b.id))) {
            let returned_id = self.returned_controlled_id();
            let result = (|| -> Result<()> {
                let source = self
                    .near_traffic_source
                    .as_ref()
                    .context("controlled body source absent")?;
                let gpu = self.gpu.as_mut().context("controlled body GPU preparing")?;
                self.controlled_view
                    .prepare(native_controlled_view::Inputs {
                        epoch: self.scene_epoch,
                        source,
                        body: bodies.city_four_wheel,
                        returned_id,
                        renderer: &mut gpu.renderer,
                        camera: self.camera.context("controlled body camera absent")?,
                        aspect: gpu.config.width.max(1) as f32 / gpu.config.height.max(1) as f32,
                        view: sop_render::near_city_cars::NearView {
                            cockpit: match self.cockpit.map(|c| c.body) {
                                Some(CockpitBody::City(id)) => Some(id),
                                _ => None,
                            },
                            street: render_detail,
                            reach: model_quality.car_reach as f32,
                        },
                    })
            })();
            if let Err(error) = result {
                self.cycle_error = Some(format!("controlled body picture: {error:#}"));
                return;
            }
        }
        let sample = (!self.photo.active() && walking_eye
            && self.audio_events.gait_active()
            && self.game.walker.flight.is_none())
        .then(|| {
            let w = &self.game.walker;
            sop_world::sound_surface::PassageSample {
                x: w.x,
                y: w.y,
                mesh_y: self.game.walker_support.view(&world).height(w.x, w.y) + w.visual_offset(),
                joined: self.streaming.as_ref().map_or(0, Streaming::joined),
            }
        });
        self.audio_events.refresh_shelter(
            sample,
            |x, y| {
                self.streaming
                    .as_ref()
                    .ok_or(sop_world::sound_surface::Error::Missing(
                        sop_world::sound_surface::Missing::Tile,
                    ))?
                    .passage_at(x, y)
            },
            |x,y| {self.streaming.as_ref().and_then(|s|s.precipitation_roof(x,y)).ok_or(sop_world::sound_surface::Error::Missing(sop_world::sound_surface::Missing::RoofCoverage))},
        );
        let render_life_size=!self.photo.active() && self.game.view != View::Overhead;
        let show_sky=self.photo.picture().map_or(render_life_size,|p|p.sky());
        let play_options = self.play_options();
        let map_available=self.map_available();
        let jobs_available = self.mission_ready() && self.missions.as_ref().is_some_and(|runtime| {
            let taxi = self.game.driving && self.game.car.four_wheel()
                .is_some_and(|car|car.class==sop_core::vehicle::FourWheelClass::Taxi);
            taxi || runtime.courier_done().is_some()
                && ((self.options.cycles || self.options.stream && !self.options.foundation) || self.options.traffic && self.near_traffic_source.is_some())
                && self.cycle_contacts.as_ref().is_some_and(|contacts|contacts.bag_interaction_ready())
                && self.gpu.as_ref().is_some_and(|gpu|gpu.renderer.ground_bags_ready())
        });
        // Settings rows read the owners' readiness; built only while open.
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_hud");
        let hud_phase = native_cpu_phase("hud_prompt_sky");
        let parcel_prompt = self.missions.as_ref().and_then(|m|m.handoff_prompt());
        let handoff = parcel_prompt.is_some();
        let boarding = self.platform_eligible() && !self.police.active()
            && !self.game.paused && !self.metro_trip.active() && !self.player_air.pending()
            && !self.progress.health.dead() && self.recovery.state.frozen <= 0.
            && self.city_continuation.is_none() && !self.cycle_take.active() && !self.traffic_take.active();
        let foot_prompt=if handoff {
            None // Source gives the parcel handoff priority over vehicle or bag offers.
        }else{self.foot_prompt(&world)};
        let pointer_panel=self.pointer_panel();
        let corner_buttons=self.street_corners(pointer_panel);
        let street_foot=render_life_size && self.transit_on_foot() && !self.metro_trip.active();
        let inside_view=self.inside_view();
        let through_deck=self.cut_through_deck();
        let street_lens=self.render_detail();
        let touch_overlay=self.touch_overlay();
        let transport_buttons=self.touch_transport(touch_overlay);
        let touch_foot=touch_overlay.is_some() && self.transit_on_foot();
        let touch_taxi=(touch_foot && self.options.rapier_r2 && self.city_traffic.is_some()
            && (self.options.buses||self.options.trams||self.options.funiculars||self.options.ferries))
            .then(||self.taxi.busy());
        let goals=self.road_goals(&world);
        let walker_ring = if let Some(depth_test)=self.picture_detail().ring_depth(self.game.view)
            && bodies.frame.actors[0].visible && self.metro_trip.trip.is_none()
            && !self.menu_loading && !self.held_start_preview()
        {
            let w = &self.game.walker;
            world.ready(w.x,w.y).then(|| sop_render::navigation_indicators::WalkerRing {
                point: [w.x,w.y], heading: w.h, perch: w.perch, depth_test,
                ground: self.game.walker_support.view(&world).height(w.x,w.y),
                fog: None,
            })
        } else { None };
        let ready_goals=goals.map(|g|g.filter(|d|world.ready(d.at[0],-d.at[2])));
        let mut pointer_layout=None;
        let mut job_card=None;
        let mut street=None;
        let page_sign=self.page_sign();
        let mut transit_card=None;
        let mut fare_card=None;
        let mut spoken_ride=None;
        let mut spoken_taxi=false;
        let radio_car=self.game.driving.then(||self.car_key());
        let machine_sale=!modal && self.fare_visible(native_fares::Seat::Street,false);
        let touch_hints=touch_overlay.is_some() && !self.pad.using_pad();
        // Choosing a firm hides the street controls but still receives HUD taps.
        let taxi_touch=touch_hints || (self.taxi.choosing_firm() && self.street_touch.enabled() && !self.pad.using_pad());
        let stop=native_touch_timetable::Stop::current(self);
        let timetable=self.timetable.select(stop,touch_hints && touch_foot && boarding);
        let mut timetable_button=None;
        if let Some(m)=&mut self.missions {m.card_device(touch_hints,self.pad.using_pad());}
        let card_id=self.missions.as_ref().and_then(|m|m.pointer_card());
        let idle_work=jobs_available && card_id.is_some() && self.missions.as_ref()
            .is_some_and(|m|m.snapshot().state==sop_core::taxi_mission::State::Idle);
        // missions.card() is independent of the platform and passenger HUD.
        // Idle work needs an admitted input owner, terminal notes do not.
        let alongside_work=!self.progress.health.dead() && self.recovery.pending.is_none()
            && self.missions.as_ref().is_some_and(|m| {
                let snapshot=m.snapshot();
                snapshot.state!=sop_core::taxi_mission::State::Idle || snapshot.note_left>0.
                    || idle_work && self.recovery.state.frozen<=0.
            });
        let job_tone=self.missions.as_ref().and_then(|m|m.job_tone());
        let page_view=self.street_view_descriptor(self.graphics_settings.inputs().view).ok().flatten();
        let overhead = self.source_overhead_history().ok().flatten();
        let weather_height = self.camera.map(|camera| self.weather_view(camera).1);
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        if let Some(camera)=self.camera {
            let dpr=self.window.as_ref().map_or(1.,|w|w.scale_factor());
            let viewport=[gpu.config.width,gpu.config.height].map(|n|(f64::from(n)/dpr).round() as u32);
            gpu.renderer.destination_edges(goals,camera,viewport);
        }
        let notice=self.ticket_notice.picture();
        let district_title=if self.game.paused || self.photo.active() {None}
            else if notice.is_some() {notice}
            else if self.metro_trip.active() || self.missions.as_ref().is_some_and(|m| m.dialog_active()) {None}
            else {self.car_areas.title()};
        gpu.renderer.district_title(district_title);
        gpu.renderer.first_person_avatar(self.game.view==View::Eye && !self.game.driving && !self.photo.active());
        gpu.renderer.cinema_bars(self.crash_camera.bars(camera_dt,self.game.driving&&self.game.view!=View::Overhead&&!self.photo.active()));
        gpu.renderer.source_page_view_with_overhead(page_view, overhead);
        if self.streaming.is_some() {
            if self.options.source_atmosphere {
                let sky = lighting::sky_with_policy_view(
                    &self.progress,
                    render_life_size, show_sky,
                    self.weather.borrow().time,
                    weather_height.expect("refreshed actual camera"),
                    (self.graphics_settings.inputs().look, self.picture_tune.grade(),self.mist_tune.haze()), self.graphics_settings.inputs().view,
                )
                .expect("validated source atmosphere owners");
                self.lighting_state = Some(sky.lighting);
                self.sky_state = Some(sky);
            } else {
                let (state, uniform) = lighting::sample_with_street_look(
                    &self.progress,
                    render_life_size,
                    self.weather.borrow().time,
                    self.graphics_settings.inputs().look, self.picture_tune.grade(),
                )
                .expect("validated source lighting owners");
                if !self.options.source_lighting {
                    gpu.renderer
                        .lighting_uniform(&uniform)
                        .expect("prepared lighting owner");
                }
                self.lighting_state = Some(state);
            }
            if let Some(sky)=self.lighting_state.as_ref(){
                self.visibility_loss=native_weather::visibility_loss(sky.dark,self.progress.weather.conditions());
            }
        }
        let g = &self.game;
        // Source tunnelEarthView only removes the bore when the current
        // street subject is physically inside it. The hidden walker does
        // not supply a tunnel level to overhead or aircraft views.
        let level = if !inside_view || metro_watch || watching.is_some() || self.player_air.active() {
            None
        } else if g.driving {
            g.car_support.level
        } else {
            g.walker_support.level
        };
        let (x,y)=if g.driving {(g.car.x,g.car.y)}else{(g.walker.x,g.walker.y)};
        let cut_earth=level.is_some_and(|l|world.needs_tunnel_cut(x,y,l));
        gpu.renderer.world_view_with_ground_picture(render_detail,cut_earth,inside_view||through_deck);
        gpu.renderer.ground_depth_view(street_lens||through_deck);
        if render_life_size && !self.options.no_street_culling && !self.metro_trip.active()
            && level.is_none_or(|l|l>=0) && let Some(camera)=self.camera && let Some(stream)=&self.streaming {
            let _phase=native_cpu_phase("street_visibility");
            gpu.renderer.prepare_street_visibility(camera,&stream.cache,self.game.paused);
        }
        let progress_hud = self.progress.hud();
        self.live_status.language(self.pause_menu.status().language);
        let listening=self.live_status.begin(self.input_focused && !self.options.scripted
            && !self.suspended && !self.occluded && !self.exit_requested);
        let mut live=(listening && !self.game.paused && !self.photo.active()
            && !self.start.screen.is_open()).then(||native_live_status::Frame {
                epoch:self.scene_epoch,lang:self.pause_menu.status().language,money:progress_hud.rounded_money,
                stars:0,radio:None,directions:None,title:district_title.as_ref().map_or("",|t|t.text()),action:"",work:"",offer:None,job:None,
            });
        if !self.game.paused && !self.photo.active() {
            let tank=(g.driving&&sop_core::traffic::CityVehicle::supported_fire_body(&g.car))
                .then_some(self.fire.cannon.tank/sop_core::cannon::TANK);
            let mut feedback=native_game_hud::feedback(progress_hud,tank,self.pause_menu.status().language);
            let (stars,seen)=self.police.owner.as_ref().map_or((0,false),|p|(p.wanted.stars(),p.wanted.seen()));
            feedback.stars=stars;
            if let Some(frame)=&mut live {frame.stars=stars;}
            feedback.blink_dim=self.game_hud.wanted(stars,seen,self.launched.elapsed());
            // index.html hides #tally on the street and on all touch layouts.
            if !street_foot && !self.street_touch.enabled() {
                feedback.tally=[self.wrecked,self.police.arrest.as_ref().map_or(0,|a|a.busted),self.recovery.wasted];
            }
            self.live_status.gauges(if self.start.screen.is_open() { Default::default() } else { feedback });
            gpu.renderer.gameplay_feedback(feedback);
        } else {
            self.live_status.gauges(Default::default());
            gpu.renderer.gameplay_feedback(Default::default());
        }
        let clock = &self.progress.clock;
        drop(hud_phase);
        let hud_phase = native_cpu_phase("hud_foreground");
        if let Some(poses) = &mut self.poses {
            poses
                .update_with_bodies(&mut gpu.renderer, mvp, &bodies)
                .expect("foreground evaluator/input ownership checked at readiness");
            let input = presentation::VisualInput {
                camera: self.camera.expect("camera prepared above"),
                bodies: &bodies,
                dt: if g.paused || self.suspended || self.occluded {
                    0.
                } else {
                    dt
                },
            };
            poses.source_hatch=self.source_hatch.as_ref().filter(|v|self.player_vehicle.city_id()==Some(v.id())).map(|v|(v.id(),v.registration()));
            let result = if let Some(packet) = self.controlled_view.packet() {
                poses.update_detailed_with_city_body(
                    &mut gpu.renderer,
                    mvp,
                    g,
                    &world,
                    input,
                    presentation::CityBodyVisual {
                        source: self
                            .near_traffic_source
                            .as_ref()
                            .expect("controlled packet source checked"),
                        packet,
                    },
                )
            } else {
                poses.update_detailed_with_bodies(&mut gpu.renderer, mvp, g, &world, input)
            };
            result.expect("prepared detailed foreground ownership and finite source inputs");
        }
        // Publish after posing the actual spine, before the same frame is drawn.
        let worn = if gpu.renderer.detailed_avatar_claimed() {
            if bodies.cycle.is_some() {g.car.courier} else {carried.map(|c|c.colour)}
        } else {None};
        let bag_result=if let Some(colour)=worn {
            self.poses.as_ref().context("courier pose missing")
                .and_then(|poses|poses.worn_bag(mvp,colour))
                .and_then(|bag|gpu.renderer.wear_player_bag(bag))
        } else if carried.is_some() || gpu.renderer.ground_bag_status().is_some_and(|s|s.carried_visible) {
            gpu.renderer.update_carried_bag(carried)
        } else { Ok(()) };
        if let Err(e)=bag_result {self.cycle_error=Some(format!("carried bag publication: {e:#}"));return;}
        drop(hud_phase);
        let hud_phase = native_cpu_phase("hud_departures");
        if self.options.departures.is_some() {
            if let Some(prepared) = &mut self.departures.prepared
                && let Some(stream) = &self.streaming
                && let Err(error) = self.stop_placement.update(
                    camera_dt,
                    sop_world::timetables::buses::StopView::from_city(transit_view),
                    prepared,
                    stream,
                    &world,
                )
            {
                self.departures
                    .failed(format!("stop pavement placement: {error:#}"));
            }
            if self.bus_service.owner.is_none() && let Err(error) = self.departures.update(
                camera_dt,
                &self.progress.clock,
                g.walker.x,
                g.walker.y,
                !g.driving
                    && g.walker.flight.is_none()
                    && g.walker_support.level != Some(sop_core::support::ROOFTOP),
            ) {
                self.departures.failed(error.to_string());
            }
            if self.departures_hud_revision != Some(self.departures.revision()) {
                self.departures_hud.clear();
                self.departures_hud.extend(
                    self.departures
                        .lines()
                        .iter()
                        .map(|s| departure_hud_line(s)),
                );
                self.departures_hud_revision = Some(self.departures.revision());
            }
        }
        if let Some(source) = &self.stop_sign_source
            && gpu.renderer.stop_signs_ready()
            && let Err(error) = native_stop_view::update(
                &mut gpu.renderer,
                source,
                self.departures.prepared.as_ref(),
                &world,
                self.camera.expect("actual refreshed camera"),
                gpu.config.width as f32 / gpu.config.height as f32,
                render_detail,
                self.graphics_settings.inputs().look,
            )
        {
            self.departures
                .failed(format!("stop sign presentation: {error:#}"));
            let _ = gpu.renderer.update_stop_signs(
                source,
                self.camera.unwrap(),
                gpu.config.width as f32 / gpu.config.height as f32,
                g.view != View::Overhead,
                f32::from(self.graphics_settings.inputs().look),
                &[],
            );
        }
        if let Some(owner)=&mut self.stop_bank.owner
            && self.stop_bank.error.is_none() && self.stop_bank.gpu_error.is_none()
            && gpu.renderer.stop_bank_ready(&owner.bank)
            && let Some(prepared)=&self.departures.prepared
            && let Some(catalog)=self.departures_catalog
        {
            let sites = if owner.bank.tram_shared.is_some() {
                self.stop_waiting.tram_sites(self.tram_service.owner.as_ref())
            } else {Ok(&[][..])};
            let delta=|key| match self.streaming.as_ref(){
                Some(s)=>s.stop_post_pose(u64::from(self.scene_epoch),&self.physics,key),
                None=>Ok(None),
            };
            let result=sites.and_then(|trams|owner.refresh_with_look(prepared,catalog,&world,&mut gpu.renderer,self.camera.expect("actual refreshed camera"),gpu.config.width as f32/gpu.config.height as f32,render_detail,self.graphics_settings.inputs().look,camera_dt,sop_world::timetables::buses::StopView::from_city(transit_view),trams,&delta));
            if let Err(error)=result{self.stop_bank.error=Some(format!("stop bank presentation: {error:#}"));}
            if let Some(stream)=&self.streaming{for _ in 0..2{match owner.work(&stream.cache){Ok(Some(work))=>{let proxy=self.proxy.clone();self.runtime.spawn_blocking(move||{let done=work.run();let _=proxy.send_event(Event::StopImagePrepared(Box::new(done)));});},Ok(None)=>break,Err(e)=>{self.stop_bank.error=Some(format!("stop image reservation: {e:#}"));break;}}}}
        }
        if self.options.ferries&&let Err(e)=self.ferries.picture(&mut gpu.renderer,&world,near_eye.unwrap(),render_detail,model_quality){self.ferries.gpu_error=Some(format!("{e:#}"));}
        if self.options.boats&&let Err(e)=self.boats.picture(&mut gpu.renderer,near_eye.unwrap(),render_detail,model_quality){self.boats.gpu_error=Some(format!("{e:#}"));}
        if self.options.funiculars&&let Err(e)=self.funicular.picture(&mut gpu.renderer,&world,self.progress.clock.t,near_eye.unwrap(),render_detail,model_quality){self.funicular.gpu_error=Some(format!("{e:#}"));}
        let c = &g.car;
        drop(hud_phase);
        let hud_phase = native_cpu_phase("hud_panels");
        let heading = self.hud_heading.format(
            gpu.config.width,
            self.street.name.as_ref().map_or(mvp.world.index.area.as_str(), |s| s.name.as_ref()),
            g.driving.then(|| (c.logical_key(), c.four_wheel().and_then(|v| v.variant.as_ref()).map(|v| v.name.as_str()))),
            self.pause_menu.status().language,
        );
        // Keep the ordinary heading for notices that fit the title buffer.
        let heading = if notice.is_some(){heading}else{self.ticket_notice.message().unwrap_or(heading)};
        let passenger_hud = native_passenger_hud::PassengerHud {
            lang: self.pause_menu.status().language,
            pad: self.pad.using_pad(),
            touch: touch_hints,
            decision: self.police.inspector.as_ref()
                .filter(|i| i.core.phase == sop_core::inspector::Phase::Decide)
                .map(|i| i.core.left),
        };
        if machine_sale {passenger_hud.machine(&mut self.machine_fares);}
        gpu.renderer.stage_machine_fares(machine_sale.then_some(&self.machine_fares));
        // Source interact exchanges first. A platform still publishes its
        // live departures while the same nearby handoff owns the key.
        let tram_board = self.tram_service.owner.as_ref().is_some_and(|o|o.board.selected().is_some());
        let board = (page_sign.is_some() || tram_board).then_some((tram_board, self.tram_service.wait_scale));
        let mut touch_tram=false;
        let mut touch_bus=false;
        let door = if let Some(parcel) = parcel_prompt.filter(|_| boarding && board.is_some()) {
            self.boarding_hint.clear();
            parcel.write_action(&mut self.boarding_hint, passenger_hud.lang, passenger_hud.pad, passenger_hud.touch);
            Some(self.boarding_hint.as_str())
        } else if boarding && !handoff {
            native_transit_input::boarding_hint(&mut self.boarding_hint,
                passenger_hud.lang, passenger_hud.pad, board, foot_prompt,
                || {
                    let owner = self.bus_service.owner.as_ref()?;
                    let id = owner.boardable(g, self.city_traffic.as_ref()?, &gpu.renderer).ok()??;
                    let line = owner.assets.service.lines.get(owner.route_of(id)?)?;
                    touch_bus=true;
                    Some((&line.reference, &line.destination))
                },
                || {
                    let owner = self.tram_service.owner.as_ref()?;
                    let actor = owner.service.actor(owner.boardable(g)?)?;
                    let line = owner.service.line_for(actor);
                    touch_tram=true;
                    Some((&line.reference, line.headsign(owner.service.front(actor))))
                })
        } else { None };
        // Keep the live door queries above for the touch action. On touch
        // the timetable itself owns the accelerated wait status.
        let door = (door.is_some() && !touch_hints).then_some(self.boarding_hint.as_str());
        let nearby=native_interaction::nearby_offer(
            boarding && !handoff && !touch_bus && !matches!(foot_prompt,Some(native_game_hud::FootPrompt::Helicopter)),
            || self.boats.owner.as_ref().is_some_and(|o|o.near([g.walker.x,g.walker.y],g.active_ground(&world).height(g.walker.x,g.walker.y)+g.walker.z+g.walker.perch,&world.boat_waters()).is_some()),
            || self.funicular.boardable([g.walker.x,g.walker.y],true).is_some(),
            || self.ferries.near([g.walker.x,g.walker.y],true).is_some(),
        );
        let boat_near=nearby==Some(native_interaction::Offer::Boat);
        let mut touch_buttons=native_street_touch::buttons(touch_overlay,foot_prompt,parcel_prompt,touch_bus||touch_tram,touch_foot,touch_taxi);
        transport_buttons.foot_action(boarding,touch_bus,foot_prompt,boat_near)
            .attach(&mut touch_buttons,board.is_some(),touch_foot);
        if touch_overlay.is_some() && let Some((_,air))=self.player_air.current()
            && !air.wrecked && sop_core::helicopter::surface(&world,air.point,air.z)
                .is_ok_and(|under|air.z-under.height>=2.) {
            touch_buttons.action=Some(sop_render::street_touch::Action::BailOut);
        }
        gpu.renderer.hide_mission_portraits();self.mission_portraits.published=false;
        self.mission_portraits.dialogue=None;
        if self.start.screen.is_open() && self.start.place.map_up() {
            // Source startmap.ts over the screen: the map picture is drawn by
            // the existing navigation-map pass; these are its words and keys.
            let rows = native_start_place_main::map_rows(&mut self.start.place, &self.navigation_map, self.pause_menu.status().language, self.pad.using_pad());
            pointer_layout=gpu.renderer.hud_with_layout(self.pad_hints.panel(rows,self.pad.using_pad(),5), gpu.config.width, gpu.config.height);
        } else if self.start.screen.is_open() {
            let ready = self.mvp.is_some() && self.started.is_some();
            self.start.screen.software_graphics(gpu.software_graphics);
            let first = if self.start.screen.picker_open() { 4 } else { sop_app::start::ROWS - 4 };
            let illustrated = !self.start.screen.picker_open() && (self.start.screen.phase()==sop_app::start::Phase::Choosing
                || gpu.renderer.start_poster_status().is_some_and(|s|s.quads!=0));
            let cs=self.start.screen.language()==sop_app::persistence::preferences::Lang::Cs;
            let rows = if illustrated||self.start.screen.picker_open(){self.start.screen.portrait_rows(ready)}else{self.start.screen.rows(ready)};
            let rows=self.pad_hints.rows(rows,self.pad.using_pad(),first);
            pointer_layout=if illustrated {
                gpu.renderer.start_hud(rows,gpu.config.width,gpu.config.height,cs)
            }else{
                gpu.renderer.hud_with_layout(rows,gpu.config.width,gpu.config.height)
            };
            native_character_portraits_main::present(&mut self.start, &mut gpu.renderer, gpu.config.width, gpu.config.height);
        } else if modal {
            paint_modal!(gpu,pointer_layout);
        } else if self.metro_trip.active() {
            let riding = self.metro_trip.phase() == Some(native_metro_trip::Phase::Ride);
            match self.metro_trip.ride_rows(self.pause_menu.status().language, &self.progress.wallet, self.pad.using_pad(), (gpu.config.height.saturating_sub(16)/20) as usize,metro_footer) {
                Ok((rows,badges)) if riding => {
                    gpu.renderer.stage_departures(badges,rows.len());
                    gpu.renderer.gameplay_hud(heading, rows, gpu.config.width, gpu.config.height);
                }
                Ok((rows,_))=>gpu.renderer.hud(rows,gpu.config.width,gpu.config.height),
                Err(e)=>{self.failure=Some(format!("Metro UI: {e:#}"));return;}
            }
        } else if self.police.active() {
            if let Some(rows)=self.police.rows(self.pause_menu.status().language){gpu.renderer.hud(rows,gpu.config.width,gpu.config.height);}
        } else if let Some(rows)=self.police.inspector_rows(self.pause_menu.status().language,&self.progress.wallet,touch_hints){
            gpu.renderer.hud(rows,gpu.config.width,gpu.config.height);
                fare_card=native_fares::Card::published(&gpu.renderer,rows,native_fares::Seat::Street,passenger_hud.decision.is_some());
        } else if let Some(runtime) = self.missions.as_ref().filter(|m|m.dialog_active()) {
            self.mission_portraits.dialogue=runtime.picture_key();
            let tap=touch_overlay.is_some() && !self.pad.using_pad();
            if let Some(stream)=&self.streaming{
                let dpr=self.window.as_ref().map_or(1.,|w|w.scale_factor());
                if let Err(error)=native_mission_portraits::present(&mut self.mission_portraits,runtime,&mut gpu.renderer,(gpu.config.width,gpu.config.height),(dpr,self.pad.using_pad(),tap),&stream.cache,&mut self.pad_hints){
                    gpu.renderer.hud(self.pad_hints.dialogue(runtime.dialog_rows(),self.pad.using_pad(),tap),gpu.config.width,gpu.config.height);
                    tracing::warn!(%error,"mission portrait layout retained text fallback");
                }
            }else{gpu.renderer.hud(self.pad_hints.dialogue(runtime.dialog_rows(),self.pad.using_pad(),tap),gpu.config.width,gpu.config.height);}
        } else if let Some(t)=&self.city_traffic && let Some((rows,badges))=self.taxi.hud(t,g,self.progress.wallet.balance,self.pad.using_pad(),self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs,taxi_touch){
            let clock=&self.progress.clock;
            gpu.renderer.stage_departures(badges.clock(clock.day() as u8,clock.hour() as u8,clock.minute() as u8),rows.len());
            gpu.renderer.gameplay_hud(heading,rows,gpu.config.width,gpu.config.height);
            if gpu.renderer.hud_lines().is_some_and(|lines| lines.ends_with(rows)) {
                if listening && (pointer_panel==native_pointer::Panel::Taxi ||
                    (live.is_some() && pointer_panel==native_pointer::Panel::None && rows.len()==2)) {
                    // Dispatch, kerb and cancellation are status-only rows.
                    // Never grant them the choice panel's pointer ownership.
                    self.live_status.panel(native_pointer::Panel::Taxi,false,rows);
                    spoken_taxi=true;
                }
                pointer_layout = gpu.renderer.hud_layout();
            }
        } else if self.player_air.active(){if let Some(rows)=self.player_air.rows(&world,self.progress.health.value,passenger_hud){let rows=self.police.hud(rows,self.pause_menu.status().language);job_card=match native_pointer::JobCard::alongside(&mut gpu.renderer,heading,rows,[gpu.config.width,gpu.config.height],
                    self.missions.as_mut().filter(|_|alongside_work),None,None){
                    Ok(card)=>card,Err(error)=>{self.failure=Some(format!("passenger mission card: {error}"));return;}
                };
                if listening {spoken_ride=native_live_panel::Ride::vehicle(gpu.renderer.hud_lines().unwrap_or_default(),rows,true);}}
        } else if self.boats.active()||boat_near{if let Some(rows)=self.boats.rows(&world,g,passenger_hud){job_card=match native_pointer::JobCard::alongside(&mut gpu.renderer,heading,rows,[gpu.config.width,gpu.config.height],
                    self.missions.as_mut().filter(|_|alongside_work),None,None){
                    Ok(card)=>card,Err(error)=>{self.failure=Some(format!("passenger mission card: {error}"));return;}
                };
                if listening {spoken_ride=native_live_panel::Ride::vehicle(gpu.renderer.hud_lines().unwrap_or_default(),rows,false);}}
        } else if self.ferries.active()||nearby==Some(native_interaction::Offer::Ferry){if let Some(rows)=self.ferries.rows([g.walker.x,g.walker.y],self.progress.season_day,self.progress.wallet.balance,passenger_hud){job_card=match native_pointer::JobCard::alongside(&mut gpu.renderer,heading,rows,[gpu.config.width,gpu.config.height],
                    self.missions.as_mut().filter(|_|alongside_work),None,None){
                    Ok(card)=>card,Err(error)=>{self.failure=Some(format!("passenger mission card: {error}"));return;}
                };
                fare_card=native_fares::Card::published(&gpu.renderer,rows,native_fares::Seat::Ferry,passenger_hud.decision.is_some());
                if listening && passenger_hud.decision.is_none(){
                    spoken_ride=native_live_panel::Ride::published(gpu.renderer.hud_lines().unwrap_or_default(),rows,native_fares::Seat::Ferry,false);
                }}
        } else if self.funicular.active()||nearby==Some(native_interaction::Offer::Funicular){if let Some(rows)=self.funicular.rows([g.walker.x,g.walker.y],self.progress.wallet.balance,passenger_hud){job_card=match native_pointer::JobCard::alongside(&mut gpu.renderer,heading,rows,[gpu.config.width,gpu.config.height],
                    self.missions.as_mut().filter(|_|alongside_work),None,None){
                    Ok(card)=>card,Err(error)=>{self.failure=Some(format!("passenger mission card: {error}"));return;}
                };
                fare_card=native_fares::Card::published(&gpu.renderer,rows,native_fares::Seat::Funicular,passenger_hud.decision.is_some());
                if listening && passenger_hud.decision.is_none(){
                    spoken_ride=native_live_panel::Ride::published(gpu.renderer.hud_lines().unwrap_or_default(),rows,native_fares::Seat::Funicular,false);
                }}
        } else if (g.driving&&sop_core::traffic::CityVehicle::supported_bus_body(&g.car))||self.bus_service.active() || (!self.tram_service.owner.as_ref().is_some_and(|o|o.active()||o.board.selected().is_some())&&self.bus_service.owner.as_ref().is_some_and(|o|o.board.selected.is_some())) {
            let driven=self.player_vehicle.city_id().filter(|_|g.driving&&sop_core::traffic::CityVehicle::supported_bus_body(&g.car)).map(|id|(id,g.car.forward().abs(),self.stop_waiting.driven_doors_open(id)));
            let mission=if driven.is_some() {
                match self.missions.as_mut().map(|m|m.rows()).transpose() {
                    Ok(rows)=>rows,
                    Err(error)=>{self.failure=Some(format!("bus mission card: {error}"));return;}
                }
            }else{None};
            let riding=self.bus_service.active();
            let choices=if !riding || driven.is_some(){None}else{
                self.bus_service.owner.as_ref().zip(self.city_traffic.as_ref()).and_then(|(o,t)|native_transit_input::Choices::bus(o,t))
            };
            if let Some(traffic)=&self.city_traffic&&let Some((rows,badges))=self.bus_service.rows(traffic,native_bus_main::Platform{
                board:timetable,departures:&self.departures,door,wait_scale:self.tram_service.wait_scale,
                driven_stop:driven.and_then(|_|self.stop_waiting.driven_stop(&g.car)),assist:self.lane_assist.hint(),
            },passenger_hud,self.progress.wallet.balance,driven,mission){
                let rows=self.pad_hints.transit(rows,self.pad.using_pad(),false,driven.is_some(),riding);
                if let (Some(tone),Some(card))=(job_tone,mission) {
                    gpu.renderer.stage_job_tone(tone,card,false,0);
                }
                if driven.is_some(){
                    gpu.renderer.transit_hud(heading,rows,gpu.config.width,gpu.config.height);
                }else{
                    job_card=match native_pointer::JobCard::alongside(&mut gpu.renderer,heading,rows,[gpu.config.width,gpu.config.height],
                    self.missions.as_mut().filter(|_|alongside_work),door.map(|_|1),Some(badges.clock(self.progress.clock.day() as u8,self.progress.clock.hour() as u8,self.progress.clock.minute() as u8))){
                    Ok(card)=>card,Err(error)=>{self.failure=Some(format!("passenger mission card: {error}"));return;}
                };
                }
                fare_card=native_fares::Card::published(&gpu.renderer,rows,native_fares::Seat::Bus,passenger_hud.decision.is_some());
                if listening && (riding || driven.is_some()) && passenger_hud.decision.is_none(){
                    spoken_ride=native_live_panel::Ride::published(gpu.renderer.hud_lines().unwrap_or_default(),rows,native_fares::Seat::Bus,driven.is_some());
                } else if listening && passenger_hud.decision.is_none() {
                    spoken_ride=native_live_panel::Ride::platform(gpu.renderer.hud_lines().unwrap_or_default(),rows,native_fares::Seat::Bus);
                }
                let choices=choices.or_else(||native_transit_input::Choices::board(page_sign,rows));
                transit_card=native_transit_input::Card::published(&gpu.renderer,rows,choices);
                timetable_button=timetable.and_then(|board|board.published(&gpu.renderer,rows,passenger_hud.lang==sop_app::persistence::preferences::Lang::Cs));
                if driven.is_some() && let Some(offset)=rows.len().checked_sub(native_mission_hud::ROWS) {
                    job_card=native_pointer::JobCard::published(&gpu.renderer,rows,offset,card_id);
                }
            }
        } else if self.tram_service.owner.as_ref().is_some_and(|o|o.active()||o.board.selected().is_some()) {
            let mission = if self.tram_service.owner.as_ref().is_some_and(|o|o.driving()) {
                match self.missions.as_mut().map(|m|m.rows()).transpose() {
                    Ok(rows) => rows,
                    Err(error) => { self.failure=Some(format!("tram mission card: {error}")); return; }
                }
            } else { None };
            let driving=self.tram_service.driving();
            let riding=self.tram_service.active();
            let choices=native_transit_input::Choices::tram(&self.tram_service);
            if let Some((rows,badges))=self.tram_service.rows(door,timetable,passenger_hud,self.progress.wallet.balance,mission){
                let rows=self.pad_hints.transit(rows,self.pad.using_pad(),true,driving,riding);
                if let (Some(tone),Some(card))=(job_tone,mission) {
                    gpu.renderer.stage_job_tone(tone,card,false,0);
                }
                if driving{
                    gpu.renderer.stage_departures(badges,rows.len());
                    gpu.renderer.transit_hud(heading,rows,gpu.config.width,gpu.config.height);
                }else{
                    job_card=match native_pointer::JobCard::alongside(&mut gpu.renderer,heading,rows,[gpu.config.width,gpu.config.height],
                    self.missions.as_mut().filter(|_|alongside_work),door.map(|_|2),Some(badges.clock(self.progress.clock.day() as u8,self.progress.clock.hour() as u8,self.progress.clock.minute() as u8))){
                    Ok(card)=>card,Err(error)=>{self.failure=Some(format!("passenger mission card: {error}"));return;}
                };
                }
                fare_card=native_fares::Card::published(&gpu.renderer,rows,native_fares::Seat::Tram,passenger_hud.decision.is_some());
                if listening && (riding || driving) && passenger_hud.decision.is_none(){
                    spoken_ride=native_live_panel::Ride::published(gpu.renderer.hud_lines().unwrap_or_default(),rows,native_fares::Seat::Tram,driving);
                } else if listening && passenger_hud.decision.is_none() {
                    spoken_ride=native_live_panel::Ride::platform(gpu.renderer.hud_lines().unwrap_or_default(),rows,native_fares::Seat::Tram);
                }
                transit_card=native_transit_input::Card::published(&gpu.renderer,rows,choices);
                timetable_button=timetable.and_then(|board|board.published(&gpu.renderer,rows,passenger_hud.lang==sop_app::persistence::preferences::Lang::Cs));
                if driving && let Some(offset)=rows.len().checked_sub(native_mission_hud::ROWS) {
                    job_card=native_pointer::JobCard::published(&gpu.renderer,rows,offset,card_id);
                }
            }
        } else if !self.departures_hud.is_empty() {
            gpu.renderer.gameplay_hud(heading, &self.departures_hud, gpu.config.width, gpu.config.height);
        } else {
            use native_game_hud::{Actor, Audio, Input, Phase, Radio, Save};
            let phase = if self
                .streaming
                .as_ref()
                .is_some_and(|s| !s.can_tick_with_options(g, play_options))
            {
                Phase::Loading
            } else if self.recovery.pending.is_some() {
                Phase::Hospital
            } else if g.paused {
                Phase::Paused
            } else if self.recovery.state.wasted_t > 0. {
                Phase::Wasted
            } else {
                Phase::Active
            };
            let actor = if !g.driving {
                Actor::Foot
            } else if c.logical_key() == "bike" {
                Actor::Bike
            } else if c.logical_key() == "moto" {
                Actor::Moto
            } else {
                Actor::Car
            };
            let audio = if self.options.mute || !self.audio_preferences.effective_on() {
                Audio::Muted
            } else if self.audio_error.is_some() || self.sound.as_ref().is_some_and(|s| !s.output_online()) {
                Audio::Unavailable
            } else if self.sound.is_some() {
                Audio::Ready
            } else if self.audio_pending.is_some() {
                Audio::AwaitingGesture
            } else {
                Audio::Loading
            };
            let radio_status = self.radio.as_ref().map(|live| live.status());
            let radio = match radio_status.as_ref() {
                None => Radio::Unavailable { can_tune: false },
                Some(r) if r.native_gate.is_some() => Radio::Unavailable { can_tune: true },
                Some(r) if r.failed_station.is_some() => Radio::Failed,
                Some(r) => match r.station {
                    Some(name) => Radio::Station {
                        name,
                        loading: r.loading_static,
                    },
                    None => Radio::Off,
                },
            };
            let controlled=self.player_vehicle.city_id().map_or(sop_core::fire::Key::Original,sop_core::fire::Key::City);
            let car_fire=(g.driving||g.boarding.active())&&self.fire.fires.as_ref().is_some_and(|f|f.on_fire(controlled,c.burnt==Some(true)));
            let fire_notice=self.fire.owner.as_deref_mut().and_then(|owner|owner.hud_line(car_fire,g.driving&&sop_core::traffic::CityVehicle::supported_fire_body(c),&self.fire.cannon,self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs,self.pad.using_pad(),touch_hints));
            let notice=fire_notice.or_else(||self.graphics_settings.automatic_notice(self.pause_menu.status().language, gpu.software_graphics));
            if self.game_hud.stations().is_some_and(|s|Some(s.owner)!=radio_car ||
                self.radio.as_ref().is_none_or(|r|r.station_policy()!=s.policy)){
                self.game_hud.show_stations(None);
            }
            // Use the same live job card as the stop board. Keep the compact
            // shortcut for narrow windows, touch and gamepads.
            let street_work=idle_work && alongside_work && door.is_none() && phase==Phase::Active
                && !touch_hints && !self.pad.using_pad()
                && self.recovery.state.frozen<=0. && gpu.config.width>=640 && gpu.config.height>=420;
            self.game_hud.touch_hints(touch_hints,idle_work);
            let (rows,radio_row) = self.game_hud.street_picture(Input {
                lang: self.pause_menu.status().language,
                area:self.streaming.as_ref().and_then(|s|s.country_place(place_point)).unwrap_or(&mvp.world.index.area),
                phase,
                actor,
                flight: g.walker.flight.map(|f| f.open),
                speed_kmh: native_game_hud::road_speed(c),
                lane_assist: self.lane_assist.hint(),
                fire_engine:g.driving && self.options.fire_brigade && sop_core::traffic::CityVehicle::supported_fire_body(&g.car),
                beacon:(g.driving&&(sop_core::traffic::CityVehicle::supported_police_body(&g.car)||sop_core::traffic::CityVehicle::supported_ambulance_body(&g.car)||sop_core::traffic::CityVehicle::supported_fire_body(&g.car))).then(||g.car.beacon.unwrap_or(sop_core::driving::Beacon::Lights)),
                enter_vehicle: self.options.cycles,
                offer: if g.driving && c.overturned() {
                    Some(native_game_hud::FootPrompt::Overturned(self.driver_impact.tumbling))
                } else { foot_prompt.filter(|_|door.is_none()) },
                streaming: self.streaming.is_some(),
                view: g.view,
                audio,
                day: clock.day() as u8,
                hour: clock.hour() as u8,
                minute: clock.minute() as u8,
                rounded_money: progress_hud.rounded_money,
                hp: progress_hud.health_visible.then_some(progress_hud.hp),
                save: if self.exit_after_source == Some(self.scene_epoch) { Save::FinishingExit }
                    else if self.manual_after_source == Some(self.scene_epoch) { Save::Queued }
                    else { Save::from_message(&self.saves.message) },
                map_available,
                jobs_available: jobs_available && !street_work && phase==Phase::Active && self.recovery.state.frozen<=0.,
                radio,
                rental:self.shared_bikes.as_ref().zip(self.city_motion.as_ref()).and_then(|(book,(motion,_))|book.hint(motion,&self.player_vehicle,g)).map(|h|native_game_hud::Rental{name:h.name,seconds:h.seconds,paid:h.paid,parked:h.parked}),
                notice,
            }, self.pad.using_pad(), self.audio_preferences.help_folded());
            let action = foot_prompt.filter(|_| door.is_none() && phase == Phase::Active && actor == Actor::Foot)
                .map(|offer| offer.action_cells(self.pause_menu.status().language));
            if let Some(frame)=&mut live && phase==Phase::Active && !touch_hints {
                frame.action=door.or_else(||action.and_then(|n|{
                    let row=rows.get(1)?;
                    let end=row.char_indices().nth(n).map_or(row.len(),|(i,_)|i);
                    row.get(..end)
                })).unwrap_or("");
            }
            let first=rows.len();
            let buttons=radio_car.filter(|_|phase==Phase::Active).and_then(|id|{
                Some((radio_row?,id,self.radio.as_ref()?.station_index()))
            });
            let rows=self.satnav.rows(rows,self.pause_menu.status().language);
            let nav=native_pointer::nav_rows(first,rows);
            let mut weather=self.weather.borrow_mut();
            let rows=weather.hud(rows,self.pause_menu.status().language,self.progress.weather.conditions());
            let rows=self.police.hud(rows,self.pause_menu.status().language);
            // Source shows the job alongside the ordinary speed, wallet,
            // radio, rental, assistance, hazard notices and navigation.
            if let Some(runtime) = self.missions.as_mut().filter(|m| {
                let s=m.snapshot();
                !self.progress.health.dead() && self.recovery.pending.is_none()
                    && (street_work || s.state != sop_core::taxi_mission::State::Idle || s.note_left > 0.)
            }) {
                let desktop_offer=!touch_hints && phase==Phase::Active && runtime.snapshot().offer_left.is_some();
                let card=match runtime.rows() {
                    Ok(card)=>self.pad_hints.job(card,self.pad.using_pad()),
                    Err(error)=> { self.failure=Some(format!("mission card: {error}")); return; }
                };
                if let Some(tone)=job_tone {gpu.renderer.stage_job_tone(tone,card,true,rows.len());}
                // The live handoff outranks street offers. Both compact and
                // full running cards keep the give-up footer below row six.
                let parcel = handoff && phase == Phase::Active && actor == Actor::Foot;
                if parcel {
                    gpu.renderer.stage_row_action(rows.len() + 1, &card[6]);
                } else {
                    gpu.renderer.stage_foot_action(rows.len(), action);
                }
                let offer_rows=if desktop_offer {card.iter().filter(|line|!line.is_empty()).count()}else{0};
                gpu.renderer.stage_street_status(rows.len(),offer_rows);
                if let Some(count)=gpu.renderer.gameplay_cards(heading,card,rows,gpu.config.width,gpu.config.height){
                    job_card=native_pointer::JobCard::above_street(&gpu.renderer,count,rows,card_id);
                } else {
                    gpu.renderer.stage_foot_action(0, None);
                    gpu.renderer.stage_street_status(0,0);
                    if let Some(tone)=job_tone {gpu.renderer.stage_job_tone(tone,card,false,0);}
                    if parcel {gpu.renderer.stage_row_action(1, &card[6]);}
                    gpu.renderer.gameplay_hud(heading,card,gpu.config.width,gpu.config.height);
                    job_card=native_pointer::JobCard::published(&gpu.renderer,card,0,card_id);
                }
            } else {
                gpu.renderer.stage_street_status(rows.len(),0);
                if let Some(line) = door {
                    // A long tram can still be within reach between timetable
                    // samples. Keep wallet, navigation and save feedback live.
                    gpu.renderer.stage_row_action(rows.len(), line);
                    let card = std::slice::from_ref(&self.boarding_hint);
                    if gpu.renderer.gameplay_cards(heading,card,rows,gpu.config.width,gpu.config.height).is_none() {
                        gpu.renderer.stage_foot_action(0, None);
                        gpu.renderer.stage_street_status(rows.len(),0);
                        gpu.renderer.gameplay_hud(heading, rows, gpu.config.width, gpu.config.height);
                    }
                } else {
                    gpu.renderer.stage_foot_action(rows.len(), action);
                    gpu.renderer.gameplay_hud(heading, rows, gpu.config.width, gpu.config.height);
                }
            }
            if idle_work && !street_work && (touch_hints || self.pad.using_pad() || !self.audio_preferences.help_folded())
                && phase==Phase::Active && self.recovery.state.frozen<=0. {
                job_card=native_pointer::JobCard::shortcut(&gpu.renderer,rows,card_id);
            }
            let hints=(!self.pad.using_pad() && phase==Phase::Active && self.recovery.state.frozen<=0.)
                .then(||self.audio_preferences.help_folded());
            street=native_pointer::Street::published(&gpu.renderer,rows,nav,hints,buttons);
        }
        if machine_sale {
            fare_card=native_fares::Card::machine(&gpu.renderer,&self.machine_fares);
            gpu.renderer.stage_machine_fares(None);
        }
        if listening {
            if let Some(mut frame)=live {
                if let Some(job)=job_card
                    && let Some(runtime)=self.missions.as_ref()
                    && let Some(layout)=gpu.renderer.hud_layout()
                    && let Some((id,shown))=job.spoken(gpu.renderer.hud_lines().unwrap_or_default(),layout.revision)
                {
                    use sop_core::taxi_mission::State;
                    match runtime.snapshot().state {
                        State::Offer => frame.offer=Some((id,shown)),
                        State::On => frame.running_job(id,shown,runtime.occupied_job_rows()),
                        State::Idle => {}
                    }
                }
                if idle_work && let Some(card)=job_card && let Some(layout)=gpu.renderer.hud_layout() {
                    frame.work=card.work_prompt(gpu.renderer.hud_lines().unwrap_or_default(),layout.revision).unwrap_or_default();
                }
                frame.radio=street.and_then(|s|s.published_radio(gpu.renderer.hud_lines()?));
                if let Some(s)=street && let Some(lines)=gpu.renderer.hud_lines() {
                    frame.directions=s.published_directions(lines,self.satnav.spoken_turn());
                }
                self.live_status.publish(frame);
            }
            let start_map=pointer_panel==native_pointer::Panel::StartMap;
            let plain=pointer_panel==native_pointer::Panel::None;
            let visible=gpu.renderer.hud_lines().unwrap_or_default();
            if pointer_layout.is_some() && (start_map || (plain && self.navigation_map.active() && !self.navigation_map.search_active())) {
                self.live_status.map(start_map,visible,&self.navigation_map,&gpu.renderer,self.pause_menu.status().language);
            } else if plain && self.photo.active() && !self.navigation_map.active() {
                self.live_status.photo(&self.photo,visible);
            } else if plain && !self.navigation_map.active() && (self.metro_trip.active() || fare_card.is_some() || spoken_ride.is_some()) {
                self.live_status.transit(&self.metro_trip,fare_card,spoken_ride,gpu.renderer.hud_lines().unwrap_or_default());
            } else if pointer_panel==native_pointer::Panel::Start && pointer_layout.is_some()
                && let Some(choices)=self.start.screen.choice_rows(){
                self.live_status.start_choices(visible,choices);
            } else if !spoken_taxi {
                let panel=if pointer_panel==native_pointer::Panel::Taxi {native_pointer::Panel::None} else {pointer_panel};
                self.live_status.panel(panel,self.mission_portraits.dialogue.is_some(),gpu.renderer.hud_lines().unwrap_or_default());
            }
        }
        gpu.renderer.job_offer_meter(job_card.and_then(|card| {
            card.offer_meter(self.missions.as_ref()?.snapshot().offer_left)
        }));
        self.street_touch.draw(&mut gpu.renderer,touch_overlay,touch_buttons,
            self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs);
        let corners=corner_buttons.and_then(|c|
            gpu.renderer.street_corners(c,touch_overlay.map(|s|(s.layout,touch_buttons)),
                (heading,&self.progress.clock,self.progress.wallet.balance)));
        let inspector_life_size=self.render_life_size();let inspector_detail=self.render_models();
        self.pointer.publish(pointer_panel,pointer_layout);
        self.pointer.publish_corners(corners);
        self.live_status.corners(if listening {corners.zip(self.pointer.map_position())} else {None},
            self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs);
        self.pointer.job=job_card;
        self.pointer.controls=native_pointer::Controls::published(street, fare_card)
            .or_else(||timetable_button.map(native_pointer::Controls::Timetable));
        self.transit_card=transit_card;
        if !street.is_some_and(native_pointer::Street::radio_visible){self.game_hud.show_stations(None);}
        if let Err(error)=native_inspector_main::picture(self.crowd_visuals.as_mut(),self.police.inspector.as_ref(),self.camera,0.,inspector_life_size,inspector_detail){self.cycle_error=Some(format!("inspector presentation: {error:#}"));}
        if let Some(view)=&mut self.crowd_visuals && let Err(error)=view.picture_scale(if self.photo.active(){1.35}else{1.}) {
            self.cycle_error=Some(format!("civilian picture scale: {error:#}"));
        }
        drop(hud_phase);
        // Publish the current camera and cutaway before the first CarPool
        // consumer. Static and dynamic lamp uploads still share late composition.
        let lamp_phase = native_cpu_phase("extract_lamps");
        if let Err(error)=self.refresh_cutaway(){tracing::warn!(%error,"Source cutaway proof held");}
        self.refresh_street_lamps(camera_dt);
        drop(lamp_phase);
        // Keep the advertised route, vehicle, driver and lamp membership on
        // the same camera. Caption leases and uploads still cover all records.
        let peers = self.street_lamps.peer_view(self.scene_epoch, self.source_cutaway_picture().cut_option());
        let bus_camera = self.camera.map(|c| (c, self.fleet_view(c)));
        if let (Some(bus), Some(traffic), Some((motion, _)), Some(gpu), Some(mvp), Some((camera, fleet))) = (
            &mut self.bus_service.owner, &self.city_traffic, &self.city_motion, &mut self.gpu, &self.mvp, bus_camera,
        ) {
            let world = GroundView::new(&mvp.world, self.streaming.as_ref());
            let owned = self.player_vehicle.city_id()
                .filter(|_| sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car))
                .and_then(|id| self.player_vehicle.retained_transform(native_motion::Key::City(id))
                    .map(|pose| (id, &self.game.car, pose, self.bus_service.driver.is_some())));
            let cockpit = match self.cockpit.map(|c| c.body) { Some(CockpitBody::Bus(id)) => Some(id), _ => None };
            if let Err(error) = bus.update_pictures(
                &mut gpu.renderer, traffic, motion, &world, sop_core::Camera { eye: fleet.eye, ..camera }, fleet.detail, fleet.reach,
                self.progress.clock.night(), self.game.driving, owned, cockpit, &|v| peers.vehicle(v),
                &mut |id, at, lamps| self.car_areas.pack(id.encoded(), at, lamps, &world),
            ) {
                self.bus_service.gpu_error = Some(format!("{error:#}"));
            }
        }
        let hud_phase = native_cpu_phase("hud_cycle_view");
        if let Err(error) = self.refresh_cycle_view(staged_picture) {
            self.cycle_error = Some(format!("{error:#}"));
        }
        drop(hud_phase);
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_police");
        // Police effects and player/patrol aircraft write the same funded
        // bank. Fence both at the end of one packet, including camera replay.
        let full_police = self.police.owner.as_ref().is_some_and(|p| p.full_source());
        // Source holds one funded write per family through the same draw
        // callback. Only immediate renderers need independent refresh packets.
        let staged_services = self.gpu.as_ref().is_some_and(|gpu| gpu.renderer.has_source_people_queue());
        let police_packet = if full_police && !staged_services
            && let (Some(stream), Some(gpu)) = (&self.streaming, &self.gpu)
            && let Some(credit) = &gpu.police_credit
        {
            match credit.begin_packet(&gpu.renderer, &stream.cache, gpu.police_air_credit.as_ref(), &self.runtime) {
                Ok(packet) => Some(packet),
                Err(error) => { self.police.gpu_error = Some(format!("{error:#}")); return; }
            }
        } else { None };
        if let Err(error)=self.refresh_police_view(camera_dt){self.police.gpu_error=Some(format!("{error:#}"));}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_vehicles");
        if let Err(error)=self.refresh_aircraft_view(){self.police.gpu_error=Some(format!("{error:#}"));}
        if full_police && !staged_services && police_packet.is_none()
            && let Some(gpu) = &self.gpu
            && let Err(error) = self.runtime.block_on(gpu.renderer.wait_source_preparation())
        {
            self.police.gpu_error = Some(format!("{error:#}"));
            return;
        }
        drop(police_packet);
        if let Err(error)=self.refresh_heavy_road_view(){self.heavy_roads.gpu_error=Some(format!("{error:#}"));return;}
        if let Err(error)=self.refresh_medical_view(){self.medical.gpu_error=Some(format!("{error:#}"));}
        if let Err(error)=self.refresh_fire_view(){self.fire.gpu_error=Some(format!("{error:#}"));}
        match self.refresh_refuse_view(){Ok(true)=>(),Ok(false)=>return,Err(error)=>{self.refuse.gpu_error=Some(format!("{error:#}"));return;}}
        drop(extract_phase);
        let extract_phase = native_cpu_phase("extract_trees");
        if let Err(error)=self.refresh_seasonal_streets(camera_dt){
            if self.options.scripted {self.scripted_product_fault.record_error("seasonal_streets",&error);}
            tracing::warn!(%error,"seasonal street picture");
        }
        if let Err(error)=self.refresh_birds(camera_dt){
            if self.options.scripted {self.scripted_product_fault.record_error("birds",&error);}
            tracing::warn!(%error,"bird picture");
        }
        self.standing_view_error=self.standing_tree_cut().and_then(|cut|self.update_standing_trees(cut)).err().map(|e|format!("{e:#}"));
        if let (Some(stream),Some(gpu),Some(camera))=(&mut self.streaming,&mut self.gpu,self.camera){
            let result=stream.shelter_effects.refresh(self.scene_epoch,camera,gpu.config.width as f32/gpu.config.height as f32,&mut gpu.renderer);
            if self.options.scripted && let Err(error)=&result {
                self.scripted_product_fault.record_error("shelter effects",error);
            }
            stream.shelter_effects.error=result.err().map(|e|format!("{e:#}"));
        }
        drop(extract_phase);
        let _extract_phase = native_cpu_phase("extract_signals");
        self.signal_head_view_error = self
            .update_signal_heads()
            .err()
            .map(|error| format!("{error:#}"));
        if let Err(error) = self.update_metro_markers() {
            self.metro_error = Some(format!("{error:#}"));
        }
        if let Err(e)=self.refresh_metro_picture(false,0.){self.metro_trip.gpu_error=Some(format!("{e:#}"));}
        // Source blinkers.update "after the cars are drawn": every body picture
        // of this frame is published now. BodyFrame.controlled is used only
        // when the bank drawing that body holds this exact id at that pose.
        {
            // Ordinary retry of the Ready adoption: a kit still funded by an
            // older Cache is prepaid here against the current one first.
            let funded = match (&mut self.gpu, &self.streaming) {
                (Some(g), Some(s)) => native_navigation_indicators::adopt(&s.cache, g),
                _ => false,
            };
            self.navigation_indicators.adopted(funded);
            self.publish_steer_guide(funded,dt);
            let marker = self.city_traffic.as_ref()
                .filter(|_| funded && !self.menu_loading && !self.held_start_preview())
                .and_then(|_| self.taxi.marker());
            if let Some(gpu) = &mut self.gpu {
                gpu.renderer.update_road_markers(marker,if funded{ready_goals}else{[None;2]});
            }
            let input = self.navigation_indicator_input();
            let pose = input.on.and_then(|_| self.navigation_indicator_pose());
            native_navigation_indicators::publish(
                &mut self.navigation_indicators,
                input,
                pose,
                funded,
                &self.game.car,
                self.gpu.as_mut().map(|g| &mut g.renderer),
            );
            if let Some(gpu) = &mut self.gpu {
                gpu.renderer.update_walker_ring(walker_ring.filter(|_| funded).map(|mut ring| {
                    ring.fog = self.sky_state.map(|sky|sky.atmosphere.fog);
                    ring
                }));
            }
        }
        if self.held_start_preview() {
            if self.bin_view_error.is_some() {return;}
            // Keep the loading canvas until SELF actually has a street.
            // The independent place picker must still draw while re-aiming.
            if !self.navigation_map.active() && let Some(stream) = &self.streaming
                && !stream.preview_home_ready([self.game.walker.x,self.game.walker.y], &self.gpu.as_ref().unwrap().renderer)
            {return;}
        }
        if self.streaming.as_mut().is_some_and(|s| !s.recovered_picture_ready()) { return; }
        self.presentation_frame_ready = true;
    }
    fn refresh_people_view(&mut self) -> Result<()> {
        let detail=self.render_models();let life_size=self.render_life_size();
        let (Some(view), Some(mvp), Some(gpu)) = (
            self.people_visuals.as_mut(), self.mvp.as_ref(), self.gpu.as_ref(),
        ) else { return Ok(()); };
        view.update_with_life_size(
            &mvp.avatar,
            self.city_crowd.iter().flat_map(|c|c.poses()).map(|p|native_people_view::PersonPose {
                id:p.id, revision:p.revision, appearance:p.appearance, rider_seed:p.rider_seed,
                animation:p.animation, transform:p.transform, held:p.held,
            }),
            native_people_view::Input { street:detail },
            gpu.renderer.simple_people_ready(), life_size,
        )?;
        Ok(())
    }
    fn refresh_cycle_view(&mut self, staged: Option<native_motion_bridge::ReadyPicture>) -> Result<()> {
        if self.population_picture_held()?{return Ok(());}
        if self.city_continuation.is_some(){return Ok(());}
        let elapsed=self.game.elapsed;
        let peers = self.street_lamps.peer_view(self.scene_epoch, self.source_cutaway_picture().cut_option());
        let visible = |p: &native_traffic::CyclePose| peers.includes([p.x, p.y], p.height);
        let tier=self.model_quality();
        let detail=self.render_models();let life_size=self.render_life_size();
        if !(self.options.cycles || self.options.stream && !self.options.foundation) {
            return self.refresh_people_view();
        }
        let (
            Some(view),
            Some(traffic),
            Some((motion, bridge)),
            Some(contacts),
            Some(camera),
            Some(gpu),
            Some(mvp),
        ) = (
            self.cycle_visuals.as_mut(),
            self.city_traffic.as_mut(),
            self.city_motion.as_mut(),
            self.cycle_contacts.as_mut(),
            self.camera,
            self.gpu.as_ref(),
            self.mvp.as_ref(),
        )
        else {
            return Ok(());
        };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        // Use the live Scene roster, never a proposed admission or a slot alone.
        #[cfg(feature = "rapier-physics")]
        let owns = |id| self.physics.r2_ridden_ids().any(|key| key == id);
        #[cfg(not(feature = "rapier-physics"))]
        let owns = |_| false;
        let Some(dt) = bridge.prepare_cycle_frame(
            staged.context("missing current vehicle picture admission")?,
            motion,
            traffic,
            &mut self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context()),
            &world,
            contacts,
            || {
                if !native_cycle_view::Ready::from_renderer(&gpu.renderer).basic() {return Ok(None);}
                view.consume_gameplay_elapsed(elapsed).map(Some)
            },
            &|v| peers.vehicle(v),
            &owns,
        )? else {return Ok(())};
        view.set_natural_inspector(self.crowd_visuals.as_ref().and_then(|v|v.inspector.as_ref().filter(|i|i.owns(&v.prepared)&&i.ready(&gpu.renderer))).and_then(|i|i.offer()));
        // Full Source population has no legacy single-M013 preview. Count the
        // current SELF claim before its civilian/role offers, including Eye
        // fragment hiding; the historical preview path keeps its own slot.
        let foreground=if self.city_crowd.as_ref().is_some_and(|c|c.source_population_enabled()){
            gpu.renderer.detailed_avatar_claimed()
        }else{self.crowd_visuals.as_ref().is_some_and(|v|v.instance().is_some())};
        view.set_natural_foreground(foreground);
        view.middle.bind(gpu.renderer.street_crowd_ready() && self.metro_trip.trip.is_none(),f64::from(gpu.config.width)/f64::from(gpu.config.height.max(1)));
        view.plan_claims_with_life_size(
            bridge.merged_cycle_poses(traffic).copied().chain(self.parking.live.iter().flat_map(|r|r.cycle_poses())).filter(visible),
            native_cycle_view::Input {
                camera,
                street: detail,
                bag_life_size: detail && !self.photo.active() && self.metro_trip.trip.is_none() && mvp.detailed_avatar.is_some()
                    && gpu.renderer.detailed_avatar_active(),
                car_reach: tier.car_reach,
                avatar_reach: tier.avatar_reach, avatar_budget:if view.natural_enabled(){tier.avatars}else{tier.avatars.saturating_sub(u8::from(self.crowd_visuals.as_ref().is_some_and(|v|v.instance().is_some()))+u8::from(self.crowd_visuals.as_ref().and_then(|v|v.inspector.as_ref()).is_some_and(|i|i.instance().is_some())))},
                night: self
                    .lighting_state
                    .map_or(self.progress.clock.night(), |s| s.dark > 0.005),
            },
            native_cycle_view::Ready::from_renderer(&gpu.renderer), life_size,
        )?;
        let mut claim = |id, car: &mut sop_core::driving::Car| {
            view.commit_claim(id, car)
                .map_err(|_| sop_core::network::NetworkError::Invalid("native cycle claim"))
        };
        traffic.visit_cycle_cars_mut(&mut claim)?;
        motion
            .visit_cycle_cars_mut(&mut claim)
            .map_err(|e| anyhow::anyhow!("loose cycle claim: {e:?}"))?;
        // Pre-claim poses already include the advanced rider clock. The
        // visits above only write a seed for an actual pending claim. Keep
        // both owner checks and finish even when no rider changed.
        let claimed = view.claims().next().is_some();
        view.finish_claims()?;
        if claimed {
            bridge
                .refresh_poses_owned_with_cycles(
                    motion,
                    traffic,
                    &mut self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context()),
                    &world,
                    contacts,
                )
                .map_err(|e| anyhow::anyhow!("cycle post-claim poses: {e:?}"))?;
        }
        let rain=self.progress.weather.conditions().rain;let weather=self.weather.borrow();
        // Same Source first16 Refuse roots, prepared once before the selection
        // pass. No actor, support or action is reconstructed from a coarse slot.
        let refuse_figures=if let Some(owner)=self.refuse.owner.as_mut(){
            let mut base=self.player_vehicle.bodies(&mut self.game).with_player_air(self.player_air.player_context());
            let host=native_police::Bodies::optional(&mut base,self.police.owner.as_mut())?.with_medical(self.medical.owner.as_deref_mut())?.with_fire(self.fire.owner.as_deref_mut())?;
            owner.figures(traffic,motion,&host,&world)?
        }else{[None;sop_core::refuse::FIGURES]};
        let mut roles=|tail:bool,offer:&mut dyn FnMut(sop_core::presentation::avatar_claims::Offer)|->Result<()>{
            use sop_core::presentation::avatar_claims::{Key,Offer,Revision};
            if tail{
                for f in refuse_figures.iter().flatten(){let member=f.policy.logical_id as usize%2;let root=f.root.matrix(&f.policy)?;offer(Offer{key:Key::role(f.id,Revision::Refuse(f.revision),member),point:[root.w_axis.x,-root.w_axis.z],warm:self.refuse.owner.as_ref().is_some_and(|o|gpu.renderer.refuse_people_ready(member,&o.assets.workers[member].source,sop_core::refuse::FIGURES))});}
            }else{
                if let Some(owner)=&self.police.owner{for o in owner.contact_officers().iter().filter(|o|o.state.out<=0.4){offer(Offer{key:Key::role(o.id(),Revision::Police(o.avatar_id()),o.role()),point:o.actor.point,warm:gpu.renderer.police_people_ready_for(&owner.assets().role(o.role()).source)});}}
                if let Some(owner)=&self.fire.owner{for f in owner.crew(){let member=usize::from(f.policy.member)%2;offer(Offer{key:Key::role(f.id(),Revision::Fire(f.revision),member),point:f.policy.point,warm:gpu.renderer.fire_people_ready(member,&owner.assets().fighters[member].source,1024)});}}
                if let Some(owner)=&self.medical.owner{for m in owner.crew(){let member=usize::from(m.policy.member);offer(Offer{key:Key::role(m.id(),Revision::Medical(m.revision),member),point:m.policy.point,warm:gpu.renderer.medical_people_ready(member,&owner.assets().medics[member].source,1024)});}}
            }Ok(())
        };
        let cold=sop_core::season::Season::at(self.progress.season_day).context("crowd wardrobe")?.cold>0.5;
        view.shared_systems=["rekola","nextbike_tg"].map(|id|
            self.shared_bikes_source.as_ref()?.systems().iter().position(|s|s.id==id));
        view.update_global_people(
            &mvp.avatar,
            claimed.then(|| bridge.merged_cycle_poses(traffic).copied()
                .chain(self.parking.live.iter().flat_map(|r|r.cycle_poses())).filter(visible)),
            self.city_crowd
                .iter()
                .flat_map(|c| c.poses())
                .map(|p| native_cycle_view::PersonPose {
                    id: p.id,
                    revision: p.revision,
                    // Only the visual donor changes. Driver overrides happen at
                    // claim time and dismounted riders retain their seeded donor.
                    appearance: if cold && p.rider_seed.is_none() {
                        let mut look=p.appearance;
                        look.choice=match look.choice {0=>4,1=>5,3=>2,7=>8,id=>id};
                        look
                    } else { p.appearance },
                    rider_seed: p.rider_seed,
                    animation: p.animation,
                    transform: p.transform,
                    held: p.held,
                }),
            contacts.bags(),
            dt,
            &mut|id,at,lamps|self.car_areas.pack(id.encoded(),at,lamps,&world),
            &mut|p|{let crowd=self.city_crowd.as_ref().context("same M013 Crowd umbrella owner")?;
                anyhow::ensure!(crowd.contact_revision(p.id)==Some(p.revision),"M013 umbrella full ID/revision");
                let (person,_)=crowd.contact_person(p.id).context("M013 actual umbrella person")?;
                sop_world::models::umbrellas::eligible_with_override(person.state,person.serial,crowd.tour_umbrella_serial(p.id),rain,life_size,||weather.umbrella_sheltered(p.transform.origin[0],p.transform.origin[1],p.transform.origin[2]+1.8))},
            &mut roles,
            &|p|self.city_crowd.as_ref()?.driver_picture(p.id,p.revision),
        )?;
        if let Some(selected)=view.natural_inspector_selected()&&let Some(i)=self.crowd_visuals.as_mut().and_then(|v|v.inspector.as_mut()){i.source_claim(selected);}
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Explicit same-frame owners and profile keep one aggregate bank update"
    )]
    fn render_city_people(
        gpu: Option<&mut Gpu>,
        civilian: Option<&native_crowd_view::CivilianView>,
        cycles: Option<&mut native_cycle_view::CycleView>,
        people: Option<&native_people_view::PeopleView>,
        inspector:Option<&native_police::inspector::Inspector>,
        mvp: Option<&Mvp>,
        error: Option<&str>,
        bodies: Option<&presentation::BodyFrame>,
        street: bool,
        life_size: bool,
        night: bool,
        environment:(&mut native_car_environment::CarAreas,Option<&GroundView<'_>>),
    ) -> Result<()> {
        if let Some(error) = error {
            anyhow::bail!("cycle presentation: {error}");
        }
        let Some(gpu) = gpu else {
            return Ok(());
        };
        let Some(civilian) = civilian else {
            return Ok(());
        };
        anyhow::ensure!(cycles.is_some() || inspector.is_none_or(|i|i.id().is_none()),"actual inspector cohort unavailable");
        if let Some(view) = cycles {
            let mvp = mvp.context("cycle model absent")?;
            let cycle = bodies.and_then(|b| b.cycle);
            let rider_life_size = bodies.is_some_and(|b| b.detailed_view);
            let mut cycle_packet = cycle.map(|c| c.cycle_instance_with_policy(street, rider_life_size, night)).transpose()?;
            if let Some(packet)=&mut cycle_packet{if rider_life_size && mvp.detailed_avatar.is_some(){packet.key.courier=None;}let c=cycle.unwrap();let world=environment.1.context("actual SELF cycle environment ground")?;packet.lamps=environment.0.pack(c.id.encoded(),[c.frame.origin[0],c.frame.origin[1]],packet.lamps,world)?;}
            let simple_packet = cycle
                .filter(|_| !rider_life_size || mvp.detailed_avatar.is_none())
                .map(|c| c.simple_instance(&mvp.avatar, rider_life_size))
                .transpose()?;
            let detailed= civilian.inspector.as_ref().filter(|i|i.owns(&civilian.prepared)&&i.ready(&gpu.renderer)).and_then(|i|i.instance());
            // Validate and publish all actual same-model roles in ONE retained
            // cohort; the coarse inspector is suppressed only for that same ID.
            {let roles=civilian.instance().into_iter().chain(view.instances_with_inspector(detailed));
            let mut roles=roles.peekable();
            if let Some(first)=roles.peek().copied(){let mut cohort=[first;50];let mut count=0;for role in roles{anyhow::ensure!(count<cohort.len(),"actual shared avatar packet capacity");cohort[count]=role;count+=1;}anyhow::ensure!(count<=48,"Source tier shared M013 reservation bound");if let Some(donors)=&civilian.donors{let first=cohort[0];let donor=|packet:&sop_world::models::avatar::AvatarDrawPacket|donors.sources.iter().position(|source|packet.owns(&source.source)).context("actual full packet donor absent");let initial=sop_render::city_avatars::DonorInstance{donor:donor(first.packet)? as u8,id:first.id,packet:first.packet};let mut rows=[initial;48];for (dst,input)in rows.iter_mut().zip(&cohort[..count]){*dst=sop_render::city_avatars::DonorInstance{donor:donor(input.packet)? as u8,id:input.id,packet:input.packet};}gpu.renderer.update_source_civilian_donors(&donors.sources,&rows[..count])?;}else{gpu.renderer.update_warming_city_avatars(&civilian.prepared.source,&cohort[..count])?;}}else{gpu.renderer.clear_city_avatars();}}
            let inspector=inspector.map(|i|i.picture(&mvp.avatar,life_size)).transpose()?.flatten().filter(|p|!gpu.renderer.city_avatar_ids().contains(&p.id.encoded()));
            view.render_with_player_and_inspector(&mut gpu.renderer,&mvp.avatar,cycle_packet,simple_packet,inspector)
        } else {
            if let Some(people) = people {
                people.render(&mut gpu.renderer, &mvp.context("extra Crowd model absent")?.avatar)?;
            }
            civilian.render(&mut gpu.renderer)
        }
    }
    // The SAME producers feed full replies and the existing exact compact
    // validation. No event/tick/refresh can intervene between this and fallback.
    fn append_command_validation(&self,value:&mut serde_json::Value){
        value["trams"] = self.tram_status();
        if self.options.watch_transit {
            value["waiting_view"]=serde_json::json!({"origin":self.waiting_view.platform,"approaching":self.waiting_view.target,"missing":self.waiting_view.missing});
        }
        if let Some(stream)=&self.streaming{value["passenger_path"]=stream.passenger_path_status();}
        value["taxi"] = self.taxi.status(self.city_traffic.as_ref());
        value["buses"] = self.bus_status();
        value["police"]=self.police_status();value["player_air"]=self.player_air_status();value["medical"]=self.medical_status();value["refuse"]=self.refuse_status();value["fire"]=self.fire_status();
        value["settings"] = self.settings_status();
        value["presentation_error"] = self.presentation_error.map(|e| format!("{e:?}")).into();
        value["motion"] = self.city_motion.as_ref().map(|(m, b)| b.status(m)).into();
        value["crowd"] = self.crowd_status();
        value["cycles"] = self.cycle_status();
        value["funicular"]=self.funicular_status();value["ferry"]=self.ferry_status();value["boat"]=self.boat_status();
        value["player_vehicle"] = self.player_vehicle_status();
        value["physics"] = self.physics_status();
        value["traffic"] = serde_json::json!({"requested":self.options.traffic,"waiting_graph":self.city_waiting_graph,
        "state":self.city_traffic.as_ref().map(|t|t.status()),"poses":self.city_traffic.as_ref().map(|t|t.poses()),
        "cycle_poses":self.city_motion.as_ref().map(|(_,b)|b.traffic_cycle_poses()),
        "events":self.city_traffic.as_ref().map(|t|t.events()),"available_ids":self.city_ids.as_ref().map(|ids|ids.available()),
        "render":self.gpu.as_ref().and_then(|g|g.renderer.city_car_status())});
    }
    fn source_queue_needs_redraw(&mut self)->bool{
        // Inspect loss AFTER the nonblocking poll: its callback is a signal,
        // and a redraw still owns recovery. Only an actually submitted current
        // bank can wait on its existing callback without submitting a new frame.
        if !self.options.scripted {
            return !self.gpu.as_ref().is_some_and(|gpu|native_surface::poll_before_redraw(
                self.last_frame.elapsed(), gpu.renderer.source_simple_queue_waiting_on_gpu(),
                gpu.renderer.device_loss().is_lost()));
        }
        let poll_only=self.gpu.as_ref().is_some_and(|gpu|native_scripted_batch::queue_poll_only(
            self.options.scripted,self.options.mute,self.options.test_render_hz.is_some(),
            gpu.renderer.source_simple_queue_waiting_on_gpu(),gpu.renderer.device_loss().is_lost(),self.options.test_queue_redraw));
        self.scripted_queue_poll.record(poll_only)
    }
    fn replay_boundary(&self) -> Option<(u64,u64,bool)> {
        let target = u64::from(self.options.test_startup_publications?);
        if self.start.screen.is_open() || self.menu_loading || self.startup_pending()
            || self.started.is_none() { return None; }
        let count = self.tram_service.owner.as_ref().map_or(0, |o| o.pictures.published());
        Some((target, count, self.replay_busy()))
    }

    fn replay_start_ready(&self, target:u64, count:u64, busy:bool) -> bool {
        count == target && !busy && self.physics.ready() && self.presentation_frame_ready
            && self.input_focused && !self.game.paused && !self.tram_service.frame_pending()
            && !self.frame_edges.any() && matches!(self.pointer_panel(), native_pointer::Panel::None)
            && self.streaming.as_ref().is_some_and(|s|s.filtering_quiescent()
                && s.cache.counts().pending_jobs == 0 && s.cache.counts().required_missing == 0)
    }

    fn command(&mut self, command: Command, event_loop: &ActiveEventLoop) -> serde_json::Value {
        if let Some((target, count, busy)) = self.replay_boundary()
            && !matches!(&command,Command::Status|Command::Shutdown|Command::Metrics)
        {
            if !self.replay_start_ready(target,count,busy) {
                return serde_json::json!({"error":"replay startup boundary not ready"});
            }
            self.replay_epoch = Some(self.scene_epoch);
            self.options.test_startup_publications = None;
        }
        self.latch_scripted_product_error();
        // A command may arrive before the next redraw after actual destruction.
        // Retire the observed device before capture/refresh or any upload.
        self.recover_observed_device_loss();
        let step_reply=matches!(&command,Command::Step{..});
        let brief_wait = matches!(&command,Command::Step{brief_when_waiting:true,..});
        let brief_drive = matches!(&command,Command::Step{brief_owned_drive:true,..});
        let brief_product=matches!(&command,Command::Step{brief_product_step:true,count:Some(1),..})
            &&self.options.scripted&&self.options.mute&&self.options.rapier_r1&&self.options.rapier_r2&&self.streaming.is_some();
        let mut value = self.execute_command(command, event_loop);
        self.latch_scripted_product_error();
        if let Some(fault)=self.scripted_product_fault.get() {
            if value["error"].is_null() { value["error"]=fault.into(); }
            else { value["scripted_first_producer_error"]=fault.into(); }
        }
        let outer_status_at=(step_reply&&value.get("batch").is_some_and(serde_json::Value::is_object)).then(Instant::now);
        if value.get("game").is_some() {
            self.append_command_validation(&mut value);
            native_scripted_wait::record_outer_status(&mut value,outer_status_at);
            if let Some(wait)=native_scripted_wait::take_waiting_reply(&mut value,brief_wait){return wait;}
            // Same Status refresh(0) and validation producers above; only the
            // unused JSON enrichment below is skipped for this explicit scope.
            if let Some(mut step)=native_scripted_wait::take_product_step_reply(&mut value,brief_product){
                native_scripted_wait::record_outer_status(&mut step,outer_status_at);
                return step;
            }
            value["photo"] = self.photo_status();
            value["parking"] = self.parking.status([self.game.walker.x,self.game.walker.y],self.city_motion.as_ref().map(|(m,_)|m));
            value["stopped_scene"] = self.scene_stop.status();
            value["tram_audio"]["live_producer"]=self.tram_service.owner.is_some().into();value["traffic_take"]=self.traffic_take.status();value["cycle_take"]=self.cycle_take.status();
            value["metro_trip"] = self.metro_trip_status();value["heavy_roads"]=self.heavy_road_status();
            value["lane_assist"] = self.lane_assist.status();
            value["street_touch"]=self.street_touch.status();
            value["street_sweep"]=self.gpu.as_ref().and_then(|gpu|gpu.renderer.street_sweep_status(self.camera?))
                .map(|(eye,tiles,settled)|serde_json::json!({"eye":eye,"tiles":tiles,"settled":settled})).unwrap_or_default();
            value["gamepad"] = serde_json::json!({"using":self.pad.using_pad(),"connected":self.pad.connected(),
                "device_reader":self.pad_device.enabled(),"error":self.pad_device.error(),"event_backpressure":self.pad_device.saturated,
                "controls":self.pad.controls,"hardware_qualified":false,"overhead_zoom":true,"pad_hints":true,
                "haptics":self.haptics.status(self.audio_preferences.haptics()),"rumble":self.pad_device.rumble_status(),
                "haptics_persistence":self.haptics_receipt.map(|p|format!("{p:?}"))});
            value["overhead_zoom"] = serde_json::json!({"profile":"native_overhead_source_input","heading_up":self.options.heading_up,"screen_up":self.compass.screen_up(),"factor":self.overhead_zoom.factor(),"height":self.overhead_zoom.height(),"min":0.5,"max":4.0,"normal_height":sop_core::camera::WALK_CAMERA_HEIGHT,"source_camera_parity":false,"error":self.overhead_zoom_error.map(|e|format!("{e:?}"))});
            value["mission_places"] = self.mission_places_status();
            value["extra_people"] = self.people_status();
            value["taxi_mission"] = self.mission_status();
            value["route_navigation"] = self.streaming.as_ref().map(Streaming::navigation_route_status).into();
            value["startup_stock"] = self.startup_stock.as_ref().map(|s|s.status()).into();
            value["graphics"] = serde_json::json!({
                "generation": self.generation,
                "ready": self.gpu.is_some(),
                "initializing": self.initializing,
                "observed_lost": self.gpu.as_ref().is_some_and(|g| g.renderer.device_loss().is_lost()),
                "last_fault": self.last_device_fault,
                "retired_callback_pending":self.retired_device_loss.is_some(),
                "surface_fault_drains": self.surface_fault_drains,
            });
            value["test_render_hz"] = serde_json::json!(self.options.test_render_hz);
            value["scripted_queue_poll"] = serde_json::json!(&self.scripted_queue_poll);
            value["recovery"] = self.recovery.status(&self.random);
            value["tally"] = serde_json::json!({"wrecked":self.wrecked,"busted":self.police.arrest.as_ref().map_or(0,|a|a.busted),"wasted":self.recovery.wasted});
            value["audio_settings"] = serde_json::json!({"open":self.audio_settings.is_open(),"selection":self.audio_settings.selection(),"stations":self.radio.as_ref().map(|r|{let p=r.station_policy();serde_json::json!({"allowed":p.allowed,"distribution":format!("{:?}",p.distribution)})}),"revision":self.audio_settings.revision()});
            value["first_person_settings"] = self.first_person_status();
            value["start_screen"] = self.start_screen_status();
            value["random_streams"] = self.random_stream_status();
            if let Some((target,count,busy)) = self.replay_boundary() {
                let ready = self.replay_start_ready(target,count,busy);
                value["replay_startup"] = serde_json::json!({"target":target,"published":count,"workers_busy":busy,"ready":ready});
            }
            if self.options.test_replay_trace {
                if let Some(traffic) = self.city_traffic.as_ref()
                    && let Some(cab) = self.taxi.agent(traffic)
                {
                    let p = &cab.vehicle().car;
                    value["pickup_traffic"] = serde_json::Value::Array(traffic.agents().iter()
                        .filter(|a| {
                            let c = &a.vehicle().car;
                            (c.x-p.x).hypot(c.y-p.y) <= 32.
                        })
                        .map(|a| serde_json::json!({
                            "id":a.vehicle().id(), "key":a.vehicle().id().encoded().to_string(),
                            "controller":a.source_state(), "intent":a.motion_intent(),
                            "edge":a.route().head().raw().id, "station":a.route().station(),
                            "queue":a.queue_observation(),
                        })).collect());
                }
                if let Some((motion, _)) = &self.city_motion {
                    value["tram_detachments"] = serde_json::Value::Array(motion.tram_events().iter().filter(|e| e.detached.is_some())
                        .map(|event| serde_json::json!({
                            "tram": event.tram.id().0, "epoch": event.tram.epoch(),
                            "car": format!("{:?}",event.car), "detached":event.detached,
                            "shove":event.rigid_shove, "hit":event.contact.hit,
                            "point":event.contact.point, "normal":event.contact.normal,
                        })).collect());
                }
            }
            value["controls_help"] = self.controls_help.status();
            value["pointer_ui"]=self.pointer_status();
            if let Some(digest) = self.random.draw_digest() {
                use std::fmt::Write as _;
                let mut hex = String::with_capacity(64);
                for byte in digest { write!(&mut hex, "{byte:02x}").unwrap(); }
                let pending = self.tram_service.frame_pending() || self.frame_edges.any()
                    || self.r2_prefix.is_some() || self.city_continuation.is_some()
                    || value["pointer_ui"]["pressed"] != false;
                let owner = if !self.input_focused { "unfocused" }
                    else if self.pad.using_pad() { "pad" }
                    else if self.start.screen.is_open() { "start" }
                    else if self.game.paused { "pause" }
                    else { "scripted" };
                value["replay_checkpoint"] = serde_json::json!({
                    "version":1,"epoch":self.scene_epoch,
                    "start_synchronized":self.replay_epoch==Some(self.scene_epoch) || value["replay_startup"]["ready"]==true,
                    "world_steps":self.tram_service.completed_world_steps(),
                    "real_frames":value["trams"]["time"]["real_frames"],
                    "draw_order_sha256":hex,"session_draws":self.random.draws(),
                    "input_owner":owner,"pending_input":pending
                });
            }
            // Same call as WalkRoute, before the next presentation pass.
            // Its temporary search never replaces the live guidance or steering line.
            if step_reply && value["batch"]["completed"] == 1
                && let Some(tick) = self.options.test_walk_query_step
                && tick == self.tram_service.completed_world_steps()
                && value["replay_checkpoint"]["pending_input"] == false
                && !self.game.driving && !self.game.boarding.active() && self.game.walker.flight.is_none()
                && let (Some(stream),Some(mvp),Some(pin)) = (&self.streaming,&self.mvp,self.satnav.goal())
            {
                let [x,y] = pin.point();
                let world = GroundView::new(&mvp.world,Some(stream));
                let observed = native_walk_observation::Observation::new(&world);
                let query = native_mission_walk::query(&stream.navigation,&stream.coverage,&observed,&self.game,
                    sop_core::routing::WalkSpot { x,y,level:None });
                value["walk_ground"] = observed.finish();
                value["walk_route"] = match serde_json::to_value(query) {
                    Ok(route) => route,
                    Err(error) => return serde_json::json!({"error":format!("walking response: {error}")}),
                };
                value["replay_walk_query"] = serde_json::json!({"world_steps":tick,"epoch":self.scene_epoch,"x":x,"y":y});
            }
            value["source_links"]=self.source_links.status();
            value["native_build"]=native_build_identity::value();
            value["native_feedback"]=serde_json::json!({"exported":self.feedback.exported,"bytes":self.feedback.bytes,"attachment_extent":[self.feedback.width,self.feedback.height],"page":native_feedback::PAGE,"hosted_import_qualified":false,"submitted_by_native":false});
            let semantic_candidate=self.menu_candidate.as_ref().filter(|c|matches!(c.prepared,native_live_new_game_main::Session::Restored(_))).map(|c|serde_json::json!({"stage":"source_bank","prepared":c.semantic_sources.ready(),"wait":c.semantic_sources.wait()}))
                .or_else(||{
                    self.pending_restore.as_ref()?;if self.restore_placed.as_ref()?.is_err(){return None;}
                    let stream=self.streaming.as_ref()?;
                    native_fire_sources::Candidate::header_wait(&stream.navigation.drive,&stream.cache).map(|wait|serde_json::json!({"stage":"candidate_header","prepared":false,"wait":wait}))
                });
            value["pause_menu"] = serde_json::json!({"state":self.pause_menu.status(),"operation":self.pause_snapshot().operation,"loading":self.menu_loading,"load_serial":self.menu_load_serial,"scene_epoch":self.scene_epoch,"semantic_candidate":semantic_candidate});
            value["saved_games"] = serde_json::json!({"state":self.saved_games.status(),"operation":self.saved_snapshot().operation});
            value["restoring"] = (self.menu_loading || self.startup_pending()).into();
            value["countryside"] = self.streaming.as_ref().map(Streaming::countryside_status).into();
            let density_point=if self.game.driving{[self.game.car.x,self.game.car.y]}else{[self.game.walker.x,self.game.walker.y]};
            value["road_markings"]=self.streaming.as_ref().map(Streaming::road_marking_status).into();
            value["road_paint"]=self.streaming.as_ref().map(Streaming::road_paint_status).into();
            value["sheds"]=self.streaming.as_ref().map(Streaming::shed_status).into();
            value["sports_ground"]=self.streaming.as_ref().map(Streaming::sports_status).into();
            value["utility_covers"]=self.streaming.as_ref().map(Streaming::utility_status).into();
            value["traffic_signs"]=self.streaming.as_ref().map(|s|s.road_signs_status(self.gpu.as_ref().map(|g|&g.renderer))).into();
            value["country_density"]=self.streaming.as_ref().map(|s|s.built_up_status(density_point)).into();
            value["traffic_audio"] = self.traffic_audio.status(self.sound.as_ref());
            value["contact_audio"] = self.contact_audio.status(self.sound.as_ref());
            value["vehicle_damage"] = self.vehicle_damage_status();
            value["hospital_error"] = serde_json::json!(self.hospital_error);
            value["hospital_arrival"] = serde_json::json!({"hold":self.hospital.hold,"pending":self.hospital.arrival.is_some(),"completed":self.hospital.completed,"traffic_released":self.hospital.released});
            value["presentation_frame_ready"] = self.presentation_frame_ready.into();
            value["traffic_signals"] = self.traffic_signals.status();
            value["street_lamps"]=self.street_lamp_status();
            value["signal_heads"] = self.signal_heads_status();
            value["metro_markers"] = self.metro_status();
            value["near_traffic"] = self.near_traffic_status();
            value["departures"] = self.departures_status();
            value["stop_waiting"]=self.stop_waiting.status();value["stop_waiting"]["requested"]=self.options.stop_waiting.into();
            value["minimap"] = self.minimap_status();value["satnav"]=self.satnav_status();value["navigation_map"]=self.navigation_map_status();value["navigation_line"]=self.navigation_line.status();value["navigation_line"]["error"]=serde_json::json!(self.navigation_line_error);value["navigation_line"]["render"]=serde_json::json!(self.gpu.as_ref().and_then(|g|g.renderer.navigation_route_status()));value["navigation_indicators"]=self.navigation_indicators_status();
            value["hud"] = self.gpu.as_ref().map(|g|serde_json::json!({"state":g.renderer.hud_status(),"cpu_bytes":g.renderer.retained_hud_cpu_bytes()})).into();
            value["tile_sound"] = self.streaming.as_ref().map(|s| s.sound_status()).into();
            value["facades"] = self.streaming.as_ref().map(|s| s.facade_status()).into();
            value["wires"] = self.wires_status();
            value["bins"] = self.bins_status();
            value["benches"] = self.streaming.as_ref().map(|s|s.benches.status()).into();
            value["save_transfer"] = self.transfer.status();
            value["game_hud"] = self.game_hud_status();
            value["shared_bikes"]=self.shared_bikes_status();
            value["cockpit"] = self.cockpit_status();
            value["display_material"] = self.gpu.as_ref().map(|gpu|serde_json::json!({
                "ready":gpu.renderer.native_displays_ready(),"gpu_bytes":gpu.renderer.retained_native_display_bytes(),"chunks":gpu.renderer.world_display_chunks(),
                "cpu_bytes":self.display_source.as_ref().map(|s|s.retained_cpu_bytes())})).into();
            value["masonry_material"] = self.masonry_status();
            value["metal_material"] = self.metals_status();
            value["finish_material"] = self.finish_status();
            value["asphalt_material"] = self.asphalt_status();
            value["pavement_material"] = self.pavement_status();
            value["passages"] = self.passage_status();
            value["paved_material"] = self.setts_status();
            value["land_use_material"]=self.land_use_status();
            value["mapped_fences"]=self.mapped_fence_status();
            value["street_detail"]=self.street_vegetation_status();
            value["static_tram"]=self.static_tram_status();value["mapped_water"]=self.water_status();
            value["weather_fx"]=self.weather_status();
            value["ironwork"]=self.street_ironwork_status();
            value["castle_horizon"]=self.castle_horizon_status();
            value["standing_trees"]=self.standing_tree_status();
            value["foot_shade"] = self.foot_shade_status();
            value["shelters"]=self.streaming.as_ref().map(|s|s.shelter_status(self.fire.particles.as_deref())).into();
            value["landmarks"]=self.streaming.as_ref().map(|s|s.landmark_status()).into();
            value["sun_shadows"]=serde_json::json!({"gpu":self.gpu.as_ref().and_then(|g|g.renderer.sun_shadow_status(u64::from(self.scene_epoch))),"coverage":self.streaming.as_ref().map(|s|s.sun_shadow_status(self.scene_epoch))});
            value["landmark_pages"]=serde_json::to_value(self.gpu.as_ref().map(|g|g.renderer.landmark_pages_status())).expect("serializable landmark page status");
            value["close_facades"]=self.streaming.as_ref().map_or(serde_json::Value::Null,|s|s.close.status(&s.cache));
            if value["close_facades"].is_object(){value["close_facades"]["board_gpu_bytes"]=self.gpu.as_ref().map_or(0,|g|g.renderer.frontage_board_buffer_bytes()).into();value["close_facades"]["board_materials_ready"]=self.gpu.as_ref().is_some_and(|g|g.renderer.close_materials_ready()).into();}
            value["paint_material"] = self.paint_status();
            value["shop_sign_material"] = self.shop_signs_status();
            value["window_material"] = self.gpu.as_ref().map(|gpu|serde_json::json!({
                "ready":gpu.renderer.native_windows_ready(),"gpu_bytes":gpu.renderer.retained_native_window_bytes(),"chunks":gpu.renderer.world_atlas_chunks(),"shell_chunks":gpu.renderer.world_shell_chunks(),
                "cpu_bytes":self.facade_atlas_source.as_ref().map(|s|s.retained_cpu_bytes())})).into();
            value["stone_material"] = self
                .gpu
                .as_ref()
                .map(|gpu| {
                    serde_json::json!({
                        "ready":gpu.renderer.native_stone_ready(),
                        "gpu_bytes":gpu.renderer.retained_native_stone_bytes(),
                        "chunks":gpu.renderer.world_stone_chunks(),
                    })
                })
                .into();
        }
        // A positive owned-drive reply never replaces the existing zero-step
        // wait projection. Both optional requests retain their original scope.
        native_scripted_wait::record_outer_status(&mut value,outer_status_at);
        let value = native_scripted_wait::owned_drive_reply(value,brief_drive);
        native_scripted_wait::reply(value,brief_wait)
    }
    /// Scripted batches must observe real cached producer failures on every
    /// tick, before later Source ticket reconciliation can remove the row.
    /// Readiness/backpressure is not an error and full JSON remains at replies.
    fn scripted_product_error(&self) -> Option<(&'static str, &str)> {
        if let Some(gpu) = &self.gpu {
            if let Some(error) = gpu.water_error.as_deref() { return Some(("water atlas",error)); }
            if let Some(error) = gpu.static_tram_error.as_deref() { return Some(("static tram atlas",error)); }
        }
        let stream=self.streaming.as_ref()?;
        for resident in stream.cache.residents() {
            if let Some(packet)=&resident.payload
                && let Err(error)=&packet.static_tram { return Some(("static tram packet",error)); }
        }
        for (family,error) in [
            ("close facade",stream.close.first_error(&stream.cache)),
            ("water packet",stream.water.first_error(&stream.cache)),
            ("tram rail projection",stream.tram_rails.first_error(&stream.cache)),
            ("tram bed projection",stream.tram_bed.first_error(&stream.cache)),
        ] { if let Some(error)=error { return Some((family,error)); } }
        None
    }
    fn latch_scripted_product_error(&mut self) {
        if !self.options.scripted||self.scripted_product_fault.get().is_some() { return; }
        if let Some((family,message))=self.scripted_product_error() {
            let mut witness=native_scripted_fault::Fault::default();
            witness.record(family,message);
            self.scripted_product_fault=witness;
        }
    }
    fn scripted_steps(
        &mut self,
        dt: f64,
        input: Controls,
        count: Option<u16>,
        event_loop: &ActiveEventLoop,
        pad: Option<(Option<native_gamepad::Raw>, bool)>,
        foot_raw:Option<serde_json::Value>,
    ) -> serde_json::Value {
        let mut error: Option<String> = None;
        let guarded=foot_raw.is_some();
        let mut foot_guard=match foot_raw.map(native_scripted_foot_guard::Guard::parse).transpose(){Ok(g)=>g,Err(e)=>{error=Some(e.into());None}};
        let mut _guard_credit=None;
        if guarded&&error.is_none(){
            if !self.options.scripted||!self.options.mute||!self.options.rapier_r1||!self.options.rapier_r2||pad.is_some()||count.is_none()||count.is_some_and(|n|!(1..=120).contains(&n))||dt!=1./60.||!valid_controls(&input)||self.suspended||self.occluded{
                error=Some("unsupported product Foot guard request".into());
            }else{
                let body_capacity=foot_guard.as_ref().map_or(0,|g|g.expected.body.capacity());
                _guard_credit=self.streaming.as_ref().and_then(|s|s.cache.reserve_temporary_cpu(16*1024+std::mem::size_of::<native_scripted_foot_guard::Guard>()+body_capacity));
                if _guard_credit.is_none(){error=Some("product Foot guard working credit refused".into());}
                else if !self.observe_foot_guard(&mut foot_guard,native_scripted_foot_guard::Phase::Entry){error=Some("product Foot guard baseline mismatch".into());}
            }
        }
        if let Some(error)=error.take(){
            let mut result=self.execute_command_timed(Command::Status,event_loop,None);
            self.observe_foot_guard(&mut foot_guard,native_scripted_foot_guard::Phase::FinalStatus);
            result["error"]=error.into();result["batch"]=serde_json::json!({"requested":count.unwrap_or(1),"completed":0,"reason":"guard","dt":dt,"simulation_seconds":0.});
            if let Some(g)=&foot_guard{result["batch"]["product_foot_guard"]=g.receipt();}return result;
        }
        self.physics.set_solve_timing(self.options.scripted&&self.options.diagnostics=="cpu");
        if pad.is_none(){self.scripted_pad_clock.complete();}
        let explicit_count = count.is_some();
        let count = count.unwrap_or(1);
        if !self.options.scripted {
            error = Some("step requires --scripted".into());
        } else if self.suspended || self.occluded {
            error = Some("application audio/simulation clock is held".into());
        } else if !(1..=120).contains(&count) || (count > 1 && !self.options.mute) {
            error = Some("batch count must be1..120; multiple steps require --mute".into());
        } else if self.options.rapier_r1 && native_physics_main::clock::FixedClock::scripted(dt).is_err() {
            error=Some("R1 scripted steps require exactly1/60s".into());
        } else if dt.is_finite() && dt > 0. && dt <= 0.05 && valid_controls(&input) {
            if native_scripted_batch::structured(explicit_count,count,self.options.test_render_hz.is_some(),pad.is_some()) {
                let budget=match native_scripted_batch::budget(self.options.test_step_budget_ms,self.options.scripted,self.options.mute){Ok(v)=>v,Err(error)=>return serde_json::json!({"error":error})};
                let at = Instant::now();
                let elapsed_before = self.game.elapsed;
                let (mut tick_wall,mut refresh_wall,mut audio_wall)=(Duration::ZERO,Duration::ZERO,Duration::ZERO);
                let mut completed = 0;
                let mut reason = "complete";
                let foot_start = (self.options.test_replay_trace && count == 1 && !self.game.driving
                    && self.game.walker.flight.is_none()).then_some([self.game.walker.x,self.game.walker.y]);
                let mut trace = self.options.test_replay_trace.then(|| Vec::with_capacity(usize::from(count)));
                for _ in 0..count {
                    if !self.observe_foot_guard(&mut foot_guard,native_scripted_foot_guard::Phase::BeforeAttempt){error=Some("product Foot guard pre-attempt failure".into());break;}
                    self.latch_scripted_product_error();
                    if let Some(fault)=self.scripted_product_fault.get() {
                        error=Some(fault.to_owned());break;
                    }
                    if let Some((raw, focused)) = pad {
                        let input_dt=self.scripted_pad_clock.sample(self.scene_epoch,raw,focused,dt);
                        self.apply_gamepad(event_loop, raw, focused, input_dt);
                    }
                    if self.exit_requested || self.menu_loading || self.startup_pending() {
                        reason = "lifecycle";
                        break;
                    }
                    if self
                        .streaming
                        .as_ref()
                        .is_some_and(|s| !s.can_tick_with_options(&self.game, self.play_options()))
                    {
                        reason = "ground";
                        break;
                    }
                    if pad.is_none() {
                        self.input = if self.photo.active(){Controls::default()}else{input};
                    }
                    if let Some(g)=&mut foot_guard{g.attempt();}
                    let phase_at=Instant::now();let tick=self.tick_game(dt);tick_wall+=phase_at.elapsed();
                    if guarded&&let Err(e)=&tick{self.scripted_product_fault.record_error("native tick",e);}
                    let tick_guard=self.observe_foot_guard(&mut foot_guard,native_scripted_foot_guard::Phase::AfterTick);
                    if !tick_guard{error=Some("product Foot guard post-tick failure".into());}
                    match tick {
                        Err(e) => {
                            error = Some(format!("{e:#}"));
                            break;
                        }
                        Ok(false) if !self.game.paused => {
                            reason = "preparing";
                            break;
                        }
                        Ok(_) => {}
                    }
                    self.maybe_autosave();
                    let phase_at=Instant::now();self.refresh(dt);refresh_wall+=phase_at.elapsed();
                    let phase_at=Instant::now();self.update_audio_frame(dt);audio_wall+=phase_at.elapsed();
                    self.scripted_pad_clock.complete();
                    if let Some(trace) = &mut trace {
                        trace.push((self.replay_controls.take(),self.random.draws(),self.random.state()));
                    }
                    completed += 1;
                    if let Some(g)=&mut foot_guard{g.complete();}
                    if !self.observe_foot_guard(&mut foot_guard,native_scripted_foot_guard::Phase::AfterRefresh){error.get_or_insert_with(||"product Foot guard post-refresh failure".into());break;}
                    self.latch_scripted_product_error();
                    if let Some(fault)=self.scripted_product_fault.get() {
                        error=Some(fault.to_owned());break;
                    }
                    if self.follow_error.is_some() || self.presentation_error.is_some() {
                        error = Some("batched source presentation lost ready support".into());
                        break;
                    }
                    if at.elapsed() >= budget && completed < count {
                        reason = "yield";
                        break;
                    }
                }
                // Submit retained-buffer writes without forcing a FIFO
                // present. World workers and UI get the next event turn.
                if let Some(gpu) = &self.gpu {
                    gpu.renderer.queue.submit([]);
                }
                if matches!(reason, "ground" | "preparing")
                    && let Some(window) = &self.window
                {
                    window.request_redraw();
                }
                let work_wall_ms=at.elapsed().as_secs_f64()*1000.;
                let status_at=Instant::now();
                let mut status_timing=native_scripted_batch::StatusTiming::default();
                let mut result = self.execute_command_timed(Command::Status, event_loop,Some(&mut status_timing));
                let status_wall_ms=status_at.elapsed().as_secs_f64()*1000.;
                if !self.observe_foot_guard(&mut foot_guard,native_scripted_foot_guard::Phase::FinalStatus)&&error.is_none(){error=Some("product Foot guard final Status failure".into());}
                result["batch"] = serde_json::json!({"requested":count,"completed":completed,"reason":reason,
                    "dt":dt,"simulation_seconds":self.game.elapsed-elapsed_before,"wall_ms":at.elapsed().as_secs_f64()*1000.,"budget_ms":budget.as_millis(),"work_wall_ms":work_wall_ms,"status_wall_ms":status_wall_ms,
                    "tick_wall_ms":tick_wall.as_secs_f64()*1000.,"refresh_wall_ms":refresh_wall.as_secs_f64()*1000.,"audio_wall_ms":audio_wall.as_secs_f64()*1000.,
                    "status_refresh_wall_ms":status_timing.refresh.map(|d|d.as_secs_f64()*1000.),"status_projection_wall_ms":status_timing.projection.map(|d|d.as_secs_f64()*1000.)});
                if let Some(trace) = trace {
                    result["batch"]["controls_draws_state"] = serde_json::json!(trace);
                    if completed == 1 && !self.game.driving && self.game.walker.flight.is_none()
                        && let Some(before) = foot_start && let Some(world) = &self.streaming
                    {
                        result["batch"]["post_tick_foot_probes"] =
                            native_scripted_batch::foot_probes(&self.game, world, before, dt);
                    }
                }
                if let Some(g)=&foot_guard{result["batch"]["product_foot_guard"]=g.receipt();}
                if let Some(error) = error {
                    result["error"] = error.into();
                }
                return result;
            }
            error = Some("batch helper requires a batch or explicit controller input".into());
        } else {
            error = Some("invalid step or controls".into());
        }

        serde_json::json!({"error":error.unwrap_or_else(||"batch helper did not produce a receipt".into())})
    }
    fn execute_command(
        &mut self,
        command: Command,
        event_loop: &ActiveEventLoop,
    ) -> serde_json::Value {
        self.execute_command_timed(command,event_loop,None)
    }
    fn execute_command_timed(
        &mut self,
        command: Command,
        event_loop: &ActiveEventLoop,
        mut status_timing: Option<&mut native_scripted_batch::StatusTiming>,
    ) -> serde_json::Value {
        // A replay startup poll must observe the last real extraction. Even a
        // zero-dt refresh publishes a picture, making network latency an input.
        let observe_start = matches!(&command, Command::Status) && self.options.test_startup_publications.is_some();
        // Scope preflight precedes any input/Step mutation, including malformed
        // present JSON. Its full refusal still runs ordinary Status refresh(0).
        if let Command::Step{dt,input,count,product_foot_guard:Some(raw),..}=command{
            return self.scripted_steps(dt,input,count,event_loop,None,Some(raw));
        }
        if let Command::StreetTouch{id,phase,x,y}=command{
            if !self.options.scripted || !x.is_finite() || !y.is_finite(){
                return serde_json::json!({"error":"street_touch needs scripted mode and finite physical coordinates"});
            }
            let consumed=self.street_touch_event(id,phase,[x,y],event_loop);
            let mut value=self.execute_command(Command::Status,event_loop);
            value["touch_consumed"]=consumed.into();
            return value;
        }
        if let Command::Pointer{input}=command{
            if !self.options.scripted{return serde_json::json!({"error":"pointer harness requires scripted mode"});}
            let result=self.pointer_input(input,event_loop);
            let mut value=self.execute_command(Command::Status,event_loop);
            match result{Ok(consumed)=>value["pointer_consumed"]=consumed.into(),Err(error)=>value["error"]=format!("{error:#}").into()}
            return value;
        }
        // The choosing start screen owns the unpublished startup, just as in
        // native_key. Its panel actions must run before the general restore
        // guard; gameplay and the pending scene remain held by their owners.
        if self.start.screen.is_open()
            && let Command::StartScreen { action } = command
        {
            let result = self.start_screen_action(action);
            let mut value = self.execute_command(Command::Status, event_loop);
            if let Err(error) = result { value["error"] = format!("{error:#}").into(); }
            return value;
        }
        if self.controls_help.is_open()&&!matches!(command,Command::Status|Command::Metrics|Command::Step{..}|Command::Capture{..}|Command::GpuDestroy|Command::ControlsHelp{..}|Command::FeedbackExport{..}|Command::PauseMenu{..}|Command::PadStep{..}|Command::Shutdown) {
            return serde_json::json!({"error":"Close controls help first"});
        }
        if let Command::PadStep {connected, focused, axes, buttons, triggers, count} = command {
            let count = count.unwrap_or(1);
            let raw = native_gamepad::Raw {id:0, axes, buttons, triggers};
            if !self.options.scripted || !(1..=120).contains(&count) || (count>1 && !self.options.mute) || !raw.valid() {
                return serde_json::json!({"error":"pad_step needs scripted mode, valid standard axes/triggers and1..120 steps (batch requires mute)"});
            }
            if self.exit_requested || self.menu_loading || self.startup_pending() || self.suspended || self.occluded {
                return serde_json::json!({"error":"pad input/simulation lifecycle is held"});
            }
            return self.scripted_steps(1./60.,self.input,Some(count as u16),event_loop,Some((connected.then_some(raw),focused)),None);
        }
        if matches!(command, Command::Shutdown) {
            self.request_exit(event_loop);
            return serde_json::json!({"ok":true});
        }
        if (self.exit_requested || self.exit_after_source.is_some())
            && !matches!(
                command,
                Command::Status
                    | Command::Metrics
                    | Command::Surface { .. }
                    | Command::Capture { .. }
            )
        {
            return serde_json::json!({"error":"final save is in progress"});
        }
        if (self.startup_pending() || self.menu_loading)
            && !self.start.place.owns_map_command(&self.start.screen,self.start.holds(),self.game.paused,self.navigation_map.active(),self.cold_startup.is_some()&&self.pending_restore.is_none()&&!self.menu_loading&&self.start.reading.is_none(),&command)
            && !matches!(
                command,
                Command::Status
                    | Command::Metrics
                    | Command::Surface { .. }
                    | Command::Capture { .. }
            )
        {
            return serde_json::json!({"error":"saved game is restoring"});
        }
        if let Command::SourceVehicle{slot,generation}=command{return match self.source_vehicle_status(slot,generation){Ok(value)=>value,Err(error)=>serde_json::json!({"error":format!("{error:#}")})};}
        if let Command::MapSearch{input}=command{let error=self.map_search_action(input).err().map(|e|format!("{e:#}"));let mut value=self.execute_command(Command::Status,event_loop);if let Some(error)=error{value["error"]=error.into();}return value;}
        if let Command::Map{action}=command{let error=self.map_action(action).err().map(|e|format!("{e:#}"));let mut value=self.execute_command(Command::Status,event_loop);if let Some(error)=error{value["error"]=error.into();}return value;}
        if let Command::MapPointer{x,y}=command{let result=self.map_pointer(x,y);let mut value=self.execute_command(Command::Status,event_loop);match result{Ok(accepted)=>value["map_pointer_accepted"]=accepted.into(),Err(error)=>value["error"]=format!("{error:#}").into()}return value;}
        if self.navigation_map.active()&&!matches!(command,Command::Status|Command::Metrics|Command::Surface{..}|Command::Capture{..}|Command::Wheel{..}|Command::GpuDestroy|Command::Step{..}|Command::Save{..}|Command::StartScreen{..}){return serde_json::json!({"error":"Close the map to resume gameplay"});}
        if let Command::Photo {action} = command {
            let error=self.photo_action(action).err().map(|e|format!("{e:#}"));
            self.photo_error=error.clone();
            let mut value=self.execute_command(Command::Status,event_loop);
            value["photo"]=self.photo_status();if let Some(error)=error {value["error"]=error.into();}return value;
        }
        if self.photo.active() && !matches!(command,Command::Status|Command::Metrics|Command::Surface{..}|Command::Capture{..}|Command::Wheel{..}|Command::GpuDestroy|Command::Step{..}) {
            return serde_json::json!({"error":"Photo consumes gameplay input; C/Back restores the game","photo":self.photo_status()});
        }
        if let Command::Save { slot } = command {
            return match self.request_save(slot) {
                Ok(()) => serde_json::json!({"save":self.saves.status()}),
                Err(error) => serde_json::json!({"error":format!("{error:#}")}),
            };
        }
        if let Command::DriveRoute { x, y } = command {
            if !self.game.driving {
                return serde_json::json!({"error":"directions require an occupied car"});
            }
            let Some(stream) = &self.streaming else {
                return serde_json::json!({"error":"directions require streaming"});
            };
            let reply = native_mission_route::query(
                &stream.navigation,
                &stream.coverage,
                sop_core::routing::Driver {
                    x: self.game.car.x,
                    y: self.game.car.y,
                    h: self.game.car.h,
                },
                [x, y],
            );
            let route = match serde_json::to_value(reply) {
                Ok(value) => value,
                Err(error) => return serde_json::json!({"error":format!("directions serialization: {error}")}),
            };
            let mut status = self.execute_command(Command::Status, event_loop);
            status["drive_route"] = route;
            return status;
        }
        if self.metro_trip.active() && matches!(command,Command::Reset|Command::Place{..}|Command::Travel{..}|Command::View{..}) {
            return serde_json::json!({"error":"Finish the Metro ride or return to the street first","metro_trip":self.metro_trip_status()});
        }
        if let Command::Boat{key}=command{let error=self.boat_command(key).err().map(|e|e.to_string());let mut value=self.execute_command(Command::Status,event_loop);if let Some(e)=error{value["error"]=e.into();}return value;}
        if let Command::Ferry{key}=command {let error=self.ferry_command(key).err().map(|e|e.to_string());let mut value=self.execute_command(Command::Status,event_loop);if let Some(e)=error{value["error"]=e.into();}return value;}
        if let Command::Funicular{key}=command {let error=self.funicular_command(key).err().map(|e|e.to_string());let mut value=self.execute_command(Command::Status,event_loop);if let Some(e)=error{value["error"]=e.into();}return value;}
        if let Command::Bus{key}=command {
            let error=self.bus_command(key).err().map(|e|e.to_string());let mut value=self.execute_command(Command::Status,event_loop);if let Some(e)=error{value["error"]=e.into();}return value;
        }
        if let Command::Tram{key}=command {
            let error=self.tram_command(key).err().map(|e|e.to_string());let mut value=self.execute_command(Command::Status,event_loop);if let Some(e)=error{value["error"]=e.into();}return value;
        }
        if let Command::Metro {key,repeat} = command {
            let error=self.metro_action(key,repeat).err().map(|e|e.to_string());
            let mut value=self.execute_command(Command::Status,event_loop);if let Some(e)=error{value["error"]=e.into();}return value;
        }
        if let Command::BoatApproach{id,epoch}=command{
            if epoch!=self.scene_epoch{return serde_json::json!({"error":"boat approach epoch changed"});}
            let Some(id)=id else{self.boats.cancel_approach();return self.execute_command(Command::Status,event_loop);};
            if self.game.driving||self.game.boarding.active()||self.game.walker.flight.is_some(){return serde_json::json!({"error":"boat approach requires ordinary on-foot controls"});}
            let (Some(stream),Some(mvp))=(&self.streaming,&self.mvp)else{return serde_json::json!({"error":"boat approach requires streamed ground"});};
            let world=GroundView::new(&mvp.world,Some(stream));
            let reply=self.boats.query_approach(id,epoch,&stream.navigation.walk,&stream.coverage,&world,stream.navigation.revision());
            let mut status=self.execute_command(Command::Status,event_loop);
            match reply{Ok(reply)=>{status["boat_approach"]=serde_json::json!({"epoch":epoch,"id":id,"query":reply});},Err(e)=>{status["error"]=format!("boat approach: {e:#}").into();}}
            return status;
        }
        if let Command::WalkRoute { x, y, level } = command {
            if self.game.driving || self.game.boarding.active() || self.game.walker.flight.is_some() {
                return serde_json::json!({"error":"walking directions require an on-foot walker"});
            }
            let (Some(stream),Some(mvp)) = (&self.streaming,&self.mvp) else {
                return serde_json::json!({"error":"walking directions require streamed ground"});
            };
            let world = GroundView::new(&mvp.world,Some(stream));
            let goal = sop_core::routing::WalkSpot { x,y,level };
            let (reply, probes) = if self.options.test_walk_query_step.is_some() {
                let observed = native_walk_observation::Observation::new(&world);
                let answer = native_mission_walk::query(&stream.navigation,&stream.coverage,&observed,&self.game,goal);
                (answer, Some(observed.finish()))
            } else {
                (native_mission_walk::query(&stream.navigation,&stream.coverage,&world,&self.game,goal), None)
            };
            let route = match serde_json::to_value(reply) {
                Ok(value)=>value,
                Err(error)=>return serde_json::json!({"error":format!("walking directions serialization: {error}")}),
            };
            let mut status = self.execute_command(Command::Status,event_loop);
            status["walk_route"] = route;
            if let Some(probes) = probes { status["walk_ground"] = probes; }
            return status;
        }
        if let Command::Mission { action } = command {
            let result=self.mission_input(action);
            let mut status=self.execute_command(Command::Status,event_loop);
            match result {
                Ok(consumed)=>status["mission_consumed"]=serde_json::json!(consumed),
                Err(error)=>status["error"]=serde_json::json!(format!("{error:#}")),
            }
            return status;
        }
        if self.player_vehicle.city_id().is_some()
            && matches!(
                command,
                Command::Reset | Command::Place { .. } | Command::Travel { .. }
            )
        {
            return serde_json::json!({"error":"exit the controlled city vehicle before replacing the scene"});
        }
        if (self.recovery.state.wasted_t > 0. || self.recovery.pending.is_some())
            && matches!(
                command,
                Command::Reset | Command::Place { .. } | Command::Travel { .. } | Command::Interact
            )
        {
            return serde_json::json!({"error":"player is recovering"});
        }
        if matches!(command, Command::Metrics) {
            let mut sorted = self.frame_times.clone();
            sorted.sort_by(f64::total_cmp);
            let at = |q: f64| {
                sorted
                    .get(((sorted.len().saturating_sub(1)) as f64 * q).ceil() as usize)
                    .copied()
                    .unwrap_or(0.)
            };
            return serde_json::json!({"ready_ms":self.ready_ms,"size":self.gpu.as_ref().map(|g|[g.config.width,g.config.height]),"p95_ms":at(0.95),"p99_ms":at(0.99),"max_ms":sorted.last(),"over_50_ms":sorted.iter().filter(|&&t|t>50.).count(),"raw_frame_ms":self.frame_times});
        }
        if matches!(command, Command::GpuDestroy) {
            if !self.options.scripted {
                return serde_json::json!({"error":"device destruction requires the opt-in scripted lifecycle harness"});
            }
            if self.retired_device_loss.is_some(){
                return serde_json::json!({"error":"previous destroyed device callback is still pending"});
            }
            let Some((generation,mut gpu))=native_gpu_retirement::take(&mut self.gpu,&mut self.generation).expect("GPU generation exhausted") else {
                return serde_json::json!({"error":"no ready device to destroy"});
            };
            // Detach BEFORE actual destruction: no queued event/redraw can
            // borrow this known-dead renderer while its callback is pending.
            let observer=gpu.renderer.device_loss().clone();
            gpu.destroy_device();
            let _=observer.observe_retired();
            let loss=observer.snapshot();
            self.last_device_fault=Some(serde_json::json!({"generation":generation,"source":"explicit_device_destroy","error":null,
                "callback":loss.as_ref().map(|l|serde_json::json!({"reason":format!("{:?}",l.reason),"message":l.message}))}));
            if loss.is_none(){self.retired_device_loss=Some((generation,observer,gpu.renderer.queue.clone()));}
            self.retire_car_picture(gpu);
            if let Some(stream) = &mut self.streaming { stream.device_reset(); }
            self.initialize();
            return serde_json::json!({"destroy_requested":true,"generation":generation});
        }
        if matches!(command,Command::Reset){
            let result=self.reset_game_when_ready();self.refresh(0.);let mut value=self.execute_command(Command::Status,event_loop);
            match result{Ok(done)=>value["reset_pending"]=(!done).into(),Err(error)=>value["error"]=format!("{error:#}").into()}return value;
        }
        if matches!(command,Command::Place{..}|Command::Travel{..}){
            match self.prepare_scene_stop(){Ok(true)=>{},Ok(false)=>return serde_json::json!({"error":"Actual Source scene is preparing; replacement deferred before mutation"}),Err(error)=>return serde_json::json!({"error":format!("{error:#}")})}
        }
        let Some(mvp) = &self.mvp else {
            return serde_json::json!({"ready":false});
        };
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let mut error = None;
        let mut camera_dt = 0.;
        let previous_lamp_point=native_street_lamps::player_point(&self.game);
        let mut car_replaced = false;
        let mut audio_dt = None;
        match command {
            Command::Navigation { x, y, radius } => {
                let Some(stream) = &self.streaming else {
                    return serde_json::json!({"ready":false,"error":"streamed navigation unavailable"});
                };
                let mut tiles =
                    sop_world::streaming::NearbyTiles::new(4096).expect("bounded query");
                if let Err(error) = stream.coverage.around([x, y], radius, &mut tiles) {
                    return serde_json::json!({"ready":false,"error":error.to_string()});
                }
                return match stream.navigation.near(&tiles) {
                    Ok(near) => {
                        serde_json::json!({"ready":true,"tiles":tiles.entries().iter().map(|(_,t)|t).collect::<Vec<_>>(),"drive":near.drive().map(|e|e.raw().id.as_str()).collect::<Vec<_>>(),"walk":near.walk().map(|e|e.raw().id.as_str()).collect::<Vec<_>>()})
                    }
                    Err(tile) => serde_json::json!({"ready":false,"missing_tile":tile}),
                };
            }
            Command::Surface { x, y, level } => {
                if !x.is_finite() || !y.is_finite() {
                    return serde_json::json!({"error":"nonfinite surface point"});
                }
                let mut layers = Vec::new();
                world.each_level(x,y,&mut|l,h|layers.push(serde_json::json!({"level":l,"height":h,"raw":world.raw_level_height(x,y,l)})));
                let guessed = sop_core::support::guess(&world, x, y);
                let number = level.unwrap_or(guessed.0);
                let h = sop_core::support::surface(&world, x, y, number);
                let ready = self
                    .streaming
                    .as_ref()
                    .is_none_or(|s| s.coverage.at([x, y]).is_some_and(|id| s.cache.playable(id)));
                let sound = self
                    .streaming
                    .as_ref()
                    .map(|s| s.sound_probe(x, y, number, ready && h.is_finite()));
                return serde_json::json!({"ready":ready,"sound":sound,"terrain":world.ground(x,y),"water":world.water_at(x,y),"water_height":world.water_height(x,y),"rooftop":world.rooftop_at(x,y),"level":number,"height":h,"level_height":world.level_height(x,y,number),"cell":world.cell_at(x,y,number,h),"base_cell":world.base_cell(x,y),"layers":layers});
            }
            Command::Input { input } => {
                if valid_controls(&input) {
                    self.input = if self.photo.active(){Controls::default()}else{input};
                    self.profiler.input("api");
                } else {
                    error = Some("controls/aim must be finite and within input ranges".to_string());
                }
            }
            Command::Audio { on } => {
                if let Err(e) = self.set_audio_on(on) {
                    error = Some(e.to_string());
                }
            }
            Command::AudioVolume { bus, value } => {
                if let Err(e) = self.audio_preference(
                    sop_app::persistence::preferences::PreferenceEdit::Volume(bus, value),
                ) {
                    error = Some(e.to_string());
                }
            }
            Command::AudioAnc { on } => {
                if let Err(e) = self
                    .audio_preference(sop_app::persistence::preferences::PreferenceEdit::Anc(on))
                {
                    error = Some(e.to_string());
                }
            }
            Command::AudioRadio { on } => {
                if let Err(e) = self
                    .audio_preference(sop_app::persistence::preferences::PreferenceEdit::Radio(on))
                {
                    error = Some(e.to_string());
                }
            }
            Command::AudioStation { previous } => {
                if let Err(e) = self.radio_tune(previous) {
                    error = Some(e.to_string());
                }
            }
            Command::AudioStart => self.audio_gesture(),
            Command::AudioSettings { action } => {
                if let Err(e) = self.settings_action(action) {
                    error = Some(e.to_string());
                }
            }
            Command::FirstPersonSettings { action } => {
                if let Err(e) = self.first_person_settings_action(action) {
                    error = Some(e.to_string());
                }
            }
            Command::StartScreen { action } => {
                if let Err(e) = self.start_screen_action(action) {
                    error = Some(format!("{e:#}"));
                }
            }
            Command::Settings { action } => {
                if let Err(e) = self.settings_panel_action(action) {
                    error = Some(format!("{e:#}"));
                }
            }
            Command::InspectorPay => {if let Err(e)=self.inspector_pay(){error=Some(format!("{e:#}"));}}
            Command::FeedbackExport { path } => {if let Err(e)=self.export_native_feedback(Some(&path)){error=Some(e.to_string());}}
            Command::ControlsHelp { action } => {
                if let Err(e)=self.controls_help_action(action) {error=Some(e.to_string());}
            }
            Command::SaveTransfer { action } => {
                use sop_app::mvp::SaveTransferAction;
                let result = if !self.options.scripted {
                    Err(anyhow::anyhow!(
                        "explicit transfer paths require scripted mode"
                    ))
                } else {
                    match action {
                        SaveTransferAction::Import { path } => self.transfer_import(path),
                        SaveTransferAction::Export { path } => self.transfer_export(Some(path)),
                        SaveTransferAction::Confirm => {
                            self.transfer_key(native_save_transfer::Key::Confirm)
                        }
                        SaveTransferAction::Cancel => {
                            self.transfer_key(native_save_transfer::Key::Cancel)
                        }
                    }
                };
                if let Err(failure) = result {
                    error = Some(format!("{failure:#}"));
                }
            }
            Command::SavedGames { action } => {
                if let Err(e) = self.saved_action(action) {
                    error = Some(format!("{e:#}"));
                }
            }
            Command::WeatherSettings {action}=>{let action=match action{sop_app::mvp::WeatherSettingsAction::Close=>native_weather::Action::Close,sop_app::mvp::WeatherSettingsAction::Up=>native_weather::Action::Up,sop_app::mvp::WeatherSettingsAction::Down=>native_weather::Action::Down,sop_app::mvp::WeatherSettingsAction::Activate=>native_weather::Action::Activate};if let Err(e)=self.weather_action(action){error=Some(format!("{e:#}"));}}
            Command::PauseMenu { action } => {
                if let Err(e) = self.pause_action(action, event_loop) {
                    error = Some(format!("{e:#}"));
                }
            }
            Command::Horn { on:true } if self.tram_service.driving() && !self.game.paused => {
                if let Err(e)=self.tram_driver_key(KeyCode::KeyQ){error=Some(format!("{e:#}"));}
            }
            Command::Horn { on } => self.horn_input(on),
            Command::Step { dt, input, count, .. } => {
                let explicit_count = count.is_some();
                let count = count.unwrap_or(1);
                if !self.options.scripted {
                    error = Some("step requires --scripted".into());
                } else if self.suspended || self.occluded {
                    error = Some("application audio/simulation clock is held".into());
                } else if !(1..=120).contains(&count) || (count > 1 && !self.options.mute) {
                    error = Some("batch count must be1..120; multiple steps require --mute".into());
                } else if dt.is_finite() && dt > 0. && dt <= 0.05 && valid_controls(&input) {
                    if native_scripted_batch::structured(explicit_count,count,self.options.test_render_hz.is_some(),false) {
                        return self.scripted_steps(dt,input,Some(count),event_loop,None,None);
                    }
                    self.input = input;
                    if self
                        .streaming
                        .as_ref()
                        .is_none_or(|s| s.can_tick_with_options(&self.game, self.play_options()))
                    {
                        if let Err(e) = self.tick_game(dt) {
                            error = Some(format!("{e:#}"));
                        }
                        audio_dt = Some(dt);
                    } else {
                        error = Some("streamed ground is preparing".into());
                    }
                    camera_dt = dt;
                } else {
                    error = Some("invalid step or controls".into());
                }
            }
            Command::Tram {..}|Command::Bus {..}|Command::Funicular{..}|Command::Ferry{..}|Command::Boat{..}=>unreachable!("handled before ordinary commands"),
            Command::Metro {..} => unreachable!("handled before ordinary commands"),
            Command::Photo {..} |Command::Map{..}|Command::MapPointer{..}|Command::MapSearch{..} => unreachable!("handled before ordinary commands"),
            Command::PadStep {..}|Command::StreetTouch{..}|Command::Pointer{..} => unreachable!("handled before ordinary commands"),
            Command::Wheel { delta_y } => {
                if !self.options.scripted { error = Some("wheel harness requires scripted mode".into()); }
                else if let Err(e) = self.overhead_wheel(delta_y) { error = Some(e.to_string()); }
            }
            Command::Interact => match self.interact_native() {
                Ok(true) => {}
                Ok(false) => error = Some("interaction blocked, too far away or moving".into()),
                Err(e) => error = Some(format!("{e:#}")),
            },
            Command::Pause { value } => {
                if self.start.holds() {
                    error = Some("the start screen holds the pause".into());
                } else {
                    self.game.paused = value.unwrap_or(!self.game.paused);
                }
            }
            Command::Reset|Command::Place{..} if self.traffic_take.active()=>{error=Some("Finish getting into the car first".into());},
            Command::Place{..} if self.player_air.active()||self.player_air.pending()||self.tram_service.active()||self.bus_service.active()||self.taxi.riding()||(self.funicular.active()||self.ferries.active()||self.boats.active())=>{error=Some("Leave the vehicle before replacing the player".into());},
            Command::Reset if self.player_air.active()||self.player_air.pending()||self.tram_service.active()||self.bus_service.active()||self.taxi.riding()||(self.funicular.active()||self.ferries.active()||self.boats.active())=>{error=Some("Leave the vehicle before resetting".into());},
            Command::Reset => {
                if let Err(error) = self.stop_missions_for_scene() {
                    return serde_json::json!({"error":format!("reset mission cleanup: {error:#}")});
                }
                self.game.reset();
                car_replaced = true;
                self.input = Controls::default();
            }
            Command::View { view } => {
                self.game.view = view;
                self.game.camera.fresh = true;
            }
            Command::Orbit { yaw, pitch } => {
                if yaw.is_finite() && pitch.is_finite() {
                    self.game.orbit(yaw, pitch);
                    self.native_follow.looked();
                } else {
                    error = Some("nonfinite camera".into());
                }
            }
            Command::Place {
                x,
                y,
                h,
                driving,
                level,
            } => {
                let mut support = sop_core::support::Support::default();
                support.hint = level.map(sop_core::support::Hint::Number);
                if world.ready(x, y) && h.is_finite() && x.is_finite() && y.is_finite() {
                    if level == Some(sop_core::support::ROOFTOP) {
                        support.hint = None;
                        support.place(&world, x, y, sop_core::support::ROOFTOP);
                    } else {
                        support.track(&world, x, y);
                    }
                }
                if h.is_finite() && world.ready(x, y) && !support.view(&world).solid(x, y) {
                    if let Err(error) = self.stop_missions_for_scene() {
                        return serde_json::json!({"error":format!("placement mission cleanup: {error:#}")});
                    }
                    if let Err(error)=self.reset_refuse_policy().and_then(|_|self.commit_scene_stop()){return serde_json::json!({"error":format!("placement stop: {error:#}")});}
                    self.game.reset();
                    car_replaced = true;
                    self.game.driving = driving;
                    if driving {
                        self.game.car = sop_core::driving::Car::new(x, y, h);
                        self.game.car_support = support;
                    } else {
                        self.game.walker.x = x;
                        self.game.walker.y = y;
                        self.game.walker.h = h;
                        self.game.walker_support = support;
                    }
                } else {
                    error = Some("placement is outside safe ground".into());
                }
            }
            Command::Capture { path, all_street_chunks } => {
                self.refresh(0.);
                if let Err(e) = self.capture_frame_sink(Path::new(&path),false,None,all_street_chunks) {
                    error = Some(format!("{e:#}"));
                }
            }
            Command::Travel { x, y, h, level } => {
                if self.streaming.is_some() {
                    if h.is_finite() && self.streaming.as_ref().is_some_and(|s|s.coverage.at([x,y]).is_some()) {
                        if let Err(error) = self.stop_missions_for_scene() {
                            return serde_json::json!({"error":format!("travel mission cleanup: {error:#}")});
                        }
                        if let Err(error)=self.reset_refuse_policy().and_then(|_|self.commit_scene_stop()){return serde_json::json!({"error":format!("travel stop: {error:#}")});}
                        self.tram_interrupt();
                        self.game.reset();
                        car_replaced = true;
                        self.game.walker.x = x;
                        self.game.walker.y = y;
                        self.game.walker.h = h;
                        self.game.car = sop_core::driving::Car::new(x - 2., y + 5., h);
                        self.game.walker_support.hint = level.map(sop_core::support::Hint::Number);
                        self.game.car_support.hint = level.map(sop_core::support::Hint::Number);
                        self.input = Controls::default();
                        if let Some(stream) = &mut self.streaming {
                            stream.invalidate();
                        }
                    } else {
                        error = Some("destination outside map or nonfinite".into());
                    }
                } else {
                    error = Some("travel requires --stream".into());
                }
            }
            Command::RetryTiles => {
                if let Some(s) = &mut self.streaming {
                    s.retry();
                }
            }
            Command::Status
            | Command::Shutdown
            | Command::Metrics
            | Command::Save { .. }
            | Command::Mission { .. }
            | Command::SourceVehicle { .. }
            | Command::DriveRoute { .. }
            | Command::WalkRoute { .. }
            | Command::BoatApproach { .. }
            | Command::GpuDestroy => {}
        }
        if !car_replaced{self.scene_stop.discard_prepared();}
        if let Some(error) = error {
            return serde_json::json!({"error":error});
        }
        if car_replaced && let Err(e) = self.reset_car_presentation(previous_lamp_point) {
            return serde_json::json!({"error":format!("{e:#}")});
        }
        self.maybe_autosave();
        let status_refresh_at=status_timing.as_ref().map(|_|Instant::now());
        if !observe_start { self.refresh(camera_dt); }
        if let (Some(timing),Some(started))=(status_timing.as_deref_mut(),status_refresh_at){timing.refresh=Some(started.elapsed());}
        if let Some(dt) = audio_dt {
            self.update_audio_frame(dt);
        }
        let status_projection_at=status_timing.as_ref().map(|_|Instant::now());
        let mvp = self.mvp.as_ref().unwrap();
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let (x, y) = if self.game.driving {
            (self.game.car.x, self.game.car.y)
        } else {
            (self.game.walker.x, self.game.walker.y)
        };
        let support = self.game.active_ground(&world);
        let camera_blocked=self.camera.map(|c|{
            // Known river water is a walking exclusion, not an infinite camera wall.
            // Use the same actual volume as Follow/Eye, including from overhead;
            // dry land retains the existing prepared precipitation-top proof.
            if let Some(view)=self.boats.camera_ground(&world,self.scene_epoch,&self.game)&&(self.game.view!=View::Overhead||world.water_at(c.eye[0],-c.eye[2])==Some(true)){return view.blocked(c.eye);}
            if let Some(view)=self.ferries.camera_ground(&world,self.scene_epoch)&&(self.game.view!=View::Overhead||world.water_at(c.eye[0],-c.eye[2])==Some(true)){return view.blocked(c.eye);}
            let footprint=support.solid(c.eye[0],-c.eye[2]);
            let metro_watch = !self.photo.active() && self.metro_trip.trip.is_some();
            if !native_follow::overhead_clearance(self.game.view,metro_watch,c)||!footprint{return footprint}
            let top=if let Some(stream)=&self.streaming{stream.precipitation_top(c.eye[0],-c.eye[2])}else{
                let terrain=world.terrain_height(c.eye[0],-c.eye[2]);let roof=world.rooftop_at(c.eye[0],-c.eye[2]);let mut valid=terrain.is_finite()&&!roof.is_nan();let mut top=terrain.max(roof);
                world.each_level(c.eye[0],-c.eye[2],&mut |level,h|{if level>0{valid &= h.is_finite();top=top.max(h);}});
                (world.ready(c.eye[0],-c.eye[2])&&valid).then_some(top)
            };
            native_follow::overhead_eye_blocked(c,top)
        });
        let value = serde_json::json!({"ready":self.gpu.is_some(),"handling":"physical","game":self.game,"progress":self.progress.snapshot(),"audio":self.audio_events.status(self.sound.as_ref()),"horn_gameplay":self.horn_gameplay.status(),"ambience":self.ambience.status(self.sound.as_ref()),"tram_audio":self.tram_audio.status(self.sound.as_ref()),"audio_on":self.audio_clock.on(),"audio_preferences":self.audio_preferences_status(),"audio_context":serde_json::json!({"output_online":self.sound.as_ref().is_some_and(|s|s.output_online()),"present":self.audio_clock.context().is_some(),"running":self.audio_clock.running(),"held":self.audio_clock.last_game_pause(),"hidden":self.audio_hidden,"start_listener":self.audio_start_listener,"pending_device":self.audio_pending.is_some(),"clock_frames":self.sound.as_ref().map(|s|s.clock_frames()),"error":self.audio_error}),"save":self.saves.status(),"restoring":self.startup_pending(),"exit_pending":self.exit_requested,"wall_time_ms":self.civil_clock.now().ok().map(|n|n.at_millis),"player_outcomes":self.game.player_outcomes,"source_hatch":serde_json::json!({"id":self.source_hatch.as_ref().map(|v|v.id()),"picture_id":self.gpu.as_ref().and_then(|g|g.renderer.source_hatch_id()),"car":self.source_hatch.as_ref().and_then(|v|if self.player_vehicle.city_id()==Some(v.id()){Some(&self.game.car)}else{self.city_motion.as_ref().and_then(|(m,_)|m.vehicle(v.id())).map(|v|&v.car)}),"binding_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.source_hatch_ready())}),"hatch_active":self.gpu.as_ref().is_some_and(|g|g.renderer.hatch_active()),"hatch_pose_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.hatch_pose_ready()),"hatch_gpu_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_hatch_bytes()),"hatch_registration":self.poses.as_ref().and_then(|p|p.hatch_registration()),"hatch_pose":self.poses.as_ref().and_then(|p|p.hatch_pose_status()),"detailed_avatar":self.detailed_avatar_status(),"shared_lighting":self.lighting_status(),"follow_camera":serde_json::json!({"profile":"native_collision","error":self.follow_error.map(|e|format!("{e:?}")),"state":self.native_follow.snapshot()}),"eye_camera":serde_json::json!({"height":self.eye_camera.height(),"ahead":self.eye_camera.ahead(),"error":self.eye_error}),"canopy_ready":self.gpu.as_ref().is_some_and(|g|g.renderer.canopy_prepared()),"canopy_buffer_bytes":self.gpu.as_ref().map(|g|g.renderer.retained_canopy_buffer_bytes()),"terrain":world.ground(x,y),"level":support.level,"ground":support.height(x,y),"blocked":support.solid(x,y),"camera_blocked":camera_blocked,"camera":self.camera.map(|c|serde_json::json!({"eye":c.eye,"target":c.target,"up":c.up,"fov":c.fov,"near":c.near})),"frames":self.frames,"streaming":self.streaming.as_ref().map(|s|s.cache.counts()),"navigation":self.streaming.as_ref().map(|s|s.navigation.status()),"tile_errors":self.streaming.as_ref().map(|s|s.errors()),"ground_ready":self.streaming.as_ref().is_none_or(|s|s.can_tick_with_options(&self.game, self.play_options()))});
        if let (Some(timing),Some(started))=(status_timing,status_projection_at){timing.projection=Some(started.elapsed());}
        value
    }
    fn fail(&mut self, event_loop: &ActiveEventLoop, message: String) {
        // Ordinary OS-driven failures need the same actual pre-destruction
        // ownership evidence as command failures. This is read-only: do not
        // refresh, retry, advance or clean up before preserving it.
        tracing::error!(%message, physics = %self.physics_status());
        self.statistics.milestone(native_statistics::Milestone::Failed);
        self.statistics.fault(if self.started.is_none(){native_statistics::Fault::Startup}else{native_statistics::Fault::Runtime});
        self.failure = Some(message);
        event_loop.exit();
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.retire_auto_quality_device();
        self.retire_audio_context();
    }
}
impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.suspended = false;
        self.observe_visibility();
        if self.window.is_none() {
            match event_loop.create_window(
                Window::default_attributes()
                    .with_title("Streets of Prague — loading tile")
                    .with_inner_size(PhysicalSize::new(self.options.width, self.options.height)),
            ) {
                Ok(window) => {
                    self.live_status.attach(&window);
                    self.window = Some(Arc::new(window));
                },
                Err(e) => {
                    self.fail(event_loop, e.to_string());
                    return;
                }
            }
        }
        self.initialize();
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.statistics.collect(&mut self.progress.wallet);
        self.statistics.flush(&self.runtime);
        self.cancel_desktop_input();
        self.cancel_source_exit();
        self.retire_auto_quality_device();
        self.pad.focus_lost();
        self.suspended = true;
        self.live_status.begin(false);
        self.loading_page = None;
        self.observe_visibility();
        self.generation += 1;
        self.initializing = false;
        if let Some(gpu) = self.gpu.take() { self.retire_car_picture(gpu); }
        tracing::info!("suspended: surface released");
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        self.latch_scripted_product_error();
        self.recover_observed_device_loss();
        let Some(event)=self.defer_auto_map(event)else{return;};
        match event {
            Event::LiveWeather(result)=>{
                if let Some(kind)=self.live_weather.complete(result,self.scene_epoch){
                    if self.start.holds(){
                        if let Ok(now)=self.civil_clock.now(){self.start.screen.offer_live(kind,f64::from(now.season_day));}
                    }else if let Err(e)=self.progress.weather.follow(kind,native_weather::wall_ms()){
                        self.fail(event_loop,format!("live forecast: {e:?}"));return;
                    }
                }
                if let Some(window)=&self.window{window.request_redraw();}},
            Event::SaveCatalog(serial, catalog) => {
                if self.saved_io == Some((serial, native_saved_games::Operation::Reading)) {
                    self.saved_io = None;
                    self.saved_games.install(catalog);
                    self.resume_profile_exit(event_loop);
                }
            }
            Event::SaveTransfer(completion) => {
                if let Err(error) = self.transfer_completed(completion, event_loop) {
                    tracing::warn!(%error,"native save transfer unavailable");
                }
            }
            Event::NewGameAutoCleared(stamp,result)=>{if let Err(error)=self.live_new_game_cleared(stamp,result){self.menu_load_failed(saves::load::Kind::Unsupported,error);}}
            Event::SaveDeleted(serial, result) => {
                if self.saved_io == Some((serial, native_saved_games::Operation::Deleting)) {
                    self.saved_io = None;
                    if let Err(error) = result {
                        self.saved_games
                            .report(native_saved_games::Notice::WriteFailed);
                        tracing::warn!(%error,"saved game deletion failed");
                        if self.exit_requested { self.cancel_exit(); }
                    } else {
                        self.saved_games.report(native_saved_games::Notice::Deleted);
                        if let Err(error) = self.refresh_saved_catalog() {
                            self.saved_games
                                .report(native_saved_games::Notice::ReadFailed);
                            tracing::warn!(%error,"saved games refresh unavailable");
                            if self.exit_requested { self.cancel_exit(); }
                        }
                    }
                }
            }
            Event::Saved(written, menu) => {
                let manual = written.slot.starts_with("hand:");
                let returning = menu.is_some() && written.slot == "auto";
                let full = written.storage_full();
                let (saved, retired) = self.saves.finish(written);
                if manual {
                    if saved{self.statistics.did(native_statistics::Event::Saved);}
                    self.pause_menu.report(if saved {
                        native_pause_menu::Notice::Saved
                    } else if full {
                        native_pause_menu::Notice::StorageFull
                    } else {
                        native_pause_menu::Notice::WriteFailed
                    });
                }
                if let Some(retired) = retired {
                    self.runtime.spawn_blocking(move || drop(retired));
                }
                // Finish the real writer/retired ownership first, including
                // stale receipts. Only the authenticated Return launch may
                // release its prepared fresh scene into publication.
                if returning { self.return_menu_saved(menu, "auto", saved); }
                if self.exit_requested {
                    if !saved {
                        self.cancel_exit();
                    } else if self.exit_write_started {
                        event_loop.exit();
                    } else {
                        self.start_exit_save();
                    }
                }
            }
            Event::Command(command, reply) => {
                self.replay_command(command,reply,event_loop);
            }
            Event::RestorePlaced(result) => {
                let result=if result.is_ok(){match self.startup_stock_ready(){Ok(false)=>{self.restore_placed=Some(result);return;},Ok(true)=>result,Err(error)=>Err(format!("startup stock: {error:#}"))}}else{result};
                // The placement worker may complete during device retirement.
                // Keep its genuine result and source document until the same
                // renderer resources are restored; this is not Unsupported.
                if result.is_ok() && self.restore_resources_pending() {
                    self.restore_placed = Some(result);
                    return;
                }
                let candidate=self.pending_restore.as_ref().is_some_and(|r|self.menu_loading||r.is_cycle()||r.is_owned_four_wheel()||self.options.stream&&!self.options.foundation&&r.plan.car.is_none());
                if result.is_ok()&&!candidate{match self.prepare_scene_stop(){Ok(true)=>{},Ok(false)=>{self.restore_placed=Some(result);return;},Err(error)=>{self.fail(event_loop,format!("resume stop: {error:#}"));return;}}}
                let mut semantic_sources=native_fire_sources::Candidate::default();
                if result.is_ok()&&candidate&&let Some(stream)=&self.streaming{
                    match semantic_sources.prepay_header(&stream.navigation.drive,&stream.cache){
                        Ok(true)=>{},
                        Ok(false)=>{self.restore_placed=Some(result);return;},
                        Err(error)=>{if self.menu_loading{self.menu_load_failed(saves::load::Kind::Unsupported,error);}else{self.fail(event_loop,format!("resume header: {error:#}"));}return;}
                    }
                }
                let Some(resume) = self.pending_restore.take() else {
                    return;
                };
                // Cold Foot must publish the same geographic stock/starter
                // transaction; Loaded only installed an unpublished placeholder.
                if self.menu_loading || resume.is_cycle() || resume.is_owned_four_wheel()
                    || self.options.stream && !self.options.foundation && resume.plan.car.is_none() {
                    let startup = !self.menu_loading;
                    let result = result
                        .map_err(anyhow::Error::msg)
                        .and_then(|foot| self.prepare_menu_candidate(resume, foot,semantic_sources));
                    if let Err(error) = result {
                        if startup {
                            self.fail(event_loop, format!("resume failed: {error:#}"));
                        } else {
                            self.menu_load_failed(saves::load::Kind::Unsupported, error);
                        }
                    }
                    return;
                }
                let result = (|| -> Result<()> {
                    let foot = result.map_err(anyhow::Error::msg)?;
                    let had_car = resume.plan.car.is_some();
                    let remembered = resume.remembered_station.source_value();
                    self.stop_missions_for_scene()?;
                    let mission_seed=resume.mission_seed();
                    let police_heat=resume.police_heat();
                    self.reset_refuse_policy()?;self.commit_scene_stop()?;
                    let mvp = self.mvp.as_ref().context("resume model not ready")?;
                    let world = GroundView::new(&mvp.world, self.streaming.as_ref());
                    let previous_lamp_point=native_street_lamps::player_point(&self.game);
                    let data = resume.apply(&mut self.game, &mut self.progress, foot, &world)?;
                    self.reset_car_presentation(previous_lamp_point)?;
                    self.police.reset_scene(police_heat);self.player_air=Default::default();
                    self.radio_remembered = if had_car {
                        remembered.map(|station| (self.car_key(), station, data.clone()))
                    } else {
                        None
                    };
                    self.saves
                        .install_restored(data, had_car.then(|| self.car_key()))?;
                    self.install_mission_seed(mission_seed,u64::from(self.scene_epoch))?;
                    self.game.paused = false;
                    self.input = Controls::default();
                    Ok(())
                })();
                if let Err(error) = result {
                    self.fail(event_loop, format!("resume failed: {error:#}"));
                }
            }
            Event::StartSaveRead(serial,epoch,saved) => {
                if self.start.serial!=serial||self.scene_epoch!=epoch||!self.start.holds(){return;}
                self.start.screen.saved_read(saved);
                if let Some(window) = &self.window { window.request_redraw(); }
            }
            Event::StartContinueRead(serial, result) => self.start_continue_read(serial, result),
            Event::ParkingPictureReady(done)=>{if let Err(error)=self.parking_picture_finished(*done){self.fail(event_loop,format!("parking car picture capacity: {error:#}"));return;}
                if let Some(window)=&self.window{window.request_redraw();}},
            Event::PublishedVersion(done)=>{self.published_version_finished(*done);},
            Event::MapPaste(request, text) => self.finish_map_paste(request, text),
            Event::MapSearch(done)=>{if let Some(search)=self.navigation_map.search_mut(){search.finish(*done);}self.refresh(0.);if let Some(window)=&self.window{window.request_redraw();}},
            Event::CharacterPrepared(serial, result) => self.character_prepared(serial, result),
            Event::MissionPortraitDecoded(decoded)=>self.mission_portrait_decoded(*decoded),
            Event::PortraitsDecoded(decoded) => self.portraits_decoded(*decoded),
            Event::MenuLoadRead(serial, result) => {
                if !self.menu_loading || serial != self.menu_load_serial {
                    return;
                }
                match result {
                    Ok(resume) => {
                        self.pending_restore = Some(*resume);
                        if let Some(stream) = &mut self.streaming {
                            stream.invalidate();
                        }
                    }
                    Err(error) => self.menu_load_failed(error.kind(), error),
                }
            }
            Event::MenuLoadWritten(serial, result) => {
                if !self.menu_loading || serial != self.menu_load_serial {
                    return;
                }
                let startup = self.menu_candidate.as_ref().is_some_and(|c| c.startup);
                match result {
                    Ok(data) => {
                        if let Some(candidate) = &mut self.menu_candidate {
                            let native_live_new_game_main::Session::Restored(prepared)=&candidate.prepared else{return;};
                            if !Arc::ptr_eq(&data, &prepared.data) {
                                self.menu_load_failed(
                                    saves::load::Kind::Unsupported,
                                    "load writer returned another document",
                                );
                                return;
                            }
                            candidate.written = true;
                        }
                        if let Err(error) = self.maybe_commit_menu_load() {
                            self.menu_load_failed(saves::load::Kind::Unsupported, error);
                        }
                    }
                    Err(error) if startup => {
                        self.fail(event_loop, format!("resume auto write failed: {error:#}"))
                    }
                    Err(error) => self.menu_load_failed(error.kind(), error),
                }
            }
            Event::HospitalPlaced(epoch, result) => {
                if epoch != self.scene_epoch || self.recovery.pending.is_none() {
                    return;
                }
                self.hospital_placing = false;
                match result {
                    Ok([x, y]) => {
                        if let Some(police)=&mut self.police.owner && let Err(error)=police.reset_for_arrival(){self.fail(event_loop,format!("police hospital cleanup: {error:?}"));return;}
                        self.game.walker.x = x;
                        self.game.walker.y = y;
                        if let Some(mvp) = &self.mvp {
                            let world = GroundView::new(&mvp.world, self.streaming.as_ref());
                            self.game.walker_support.place(&world, x, y, 0);
                        }
                        self.finish_hospital();
                        return;
                    }
                    Err(error) => {
                        self.recovery.pending = None;
                        tracing::warn!(%error,"hospital placement failed");
                        self.hospital_error = Some(error);
                    }
                }
                self.sync_audio_state();
            }
            Event::AmbienceReady(result) => {
                self.ambience.loaded(result.map(|p| *p));
                self.ambience.attach(self.sound.as_mut());
            }
            Event::HeavyRoadPrepared(done)=>{let current=self.streaming.as_ref().is_some_and(|s|done.owned_by(&s.cache));self.heavy_roads.complete(*done,current);if let Some(window)=&self.window{window.request_redraw();}},
            Event::RefusePrepared(done)=>{self.refuse.complete(*done,self.scene_epoch);if let Some(window)=&self.window{window.request_redraw();}},
            Event::MedicalPrepared(done)=>{self.medical.complete(*done,self.scene_epoch);if let Some(window)=&self.window{window.request_redraw();}},
            Event::FirePrepared(done)=>{self.fire.complete(*done,self.scene_epoch);if let Some(window)=&self.window{window.request_redraw();}},
            Event::PoliceTracksReady(done)=>{self.police.complete_tracks(*done,self.streaming.as_ref());if let Some(window)=&self.window{window.request_redraw();}},
            Event::PoliceAssetsReady(result)=>{self.police.complete(result);if let Some(window)=&self.window{window.request_redraw();}}
            Event::CharlesArchesReady(done)=>{self.complete_charles_arches(done);},
            Event::CharlesStatuesReady(done)=>{self.complete_charles_statues(done);},
            Event::CharlesStoneReady(done)=>{self.complete_charles_stone(done);},
            Event::PlayerAirAssetsReady(done)=>{self.player_air.complete(done,self.streaming.as_ref());if let Some(window)=&self.window{window.request_redraw();}}
            Event::MissionSightsReady(result)=>{match result {Ok(sights)=>self.mission_sights=Some(sights),Err(error)=>self.mission_sights_error=Some(error)}}
            Event::SharedBikesPrepared(result)=>{
                self.shared_bikes_loading=false;self.shared_bikes_loaded=true;
                match result{
                    Ok(Some(source))=>{if self.mvp.as_ref().zip(self.streaming.as_ref()).is_some_and(|(m,s)|source.owns_map(&m.world.index)&&source.owns_budget(s.navigation.drive.budget())){self.shared_bikes_source=Some(source);self.shared_bikes_error=None;}else{self.shared_bikes_error=Some("shared-bike source owner changed".into());}}
                    Ok(None)=>{},Err(error)=>self.shared_bikes_error=Some(error),
                }
            }
            Event::ParkingPlacement(done)=>{if let Err(error)=self.parking_placement_finished(*done){self.fail(event_loop,format!("parking source placements: {error:#}"));}}
            Event::ParkingReady(done)=>{if let Err(error)=self.parking_finished(*done){self.fail(event_loop,format!("parking source constructor: {error:#}"));}}
            Event::CrowdFootfallReady(key,result) => { self.source_footfall_ready(key,result); }
            Event::MetroTripReady(key,result)=>{
                if let (Some(mvp),Some(stream),Some(metro))=(&self.mvp,&self.streaming,&self.metro)
                    && let Err(e)=self.metro_trip.complete(key,result,self.scene_epoch,&mvp.world.index,&stream.navigation.walk,&metro.prepared().catalogue){tracing::warn!(%e,"Metro data unavailable");}
                self.prepare_metro_trip_gpu();if let Some(w)=&self.window{w.request_redraw();}
            }
            Event::MetroPrint(completed) => {
                if let Some(metro) = &mut self.metro
                    && let Err(error) = metro.complete(completed)
                { self.metro_error = Some(format!("{error:#}")); }
                if let Some(window) = &self.window { window.request_redraw(); }
            }
            Event::MissionPlacesReady(result) => {
                match result {
                    Ok(places) => self.mission_places = Some(places),
                    Err(error) => self.mission_places_error = Some(error),
                }
            }
            Event::BusServicePrepared(done)=>{self.bus_service.complete(*done,self.streaming.as_ref().map(|s|s.index()),self.scene_epoch);}
            Event::StopBankPrepared(done)=>{self.stop_bank.complete(*done,self.streaming.as_ref().map(|s|s.index()));}
            Event::StopImagePrepared(done)=>{self.stop_bank.image_complete(*done);}
            Event::FerriesPrepared(done)=>{if let Err(error)=self.finish_ferry_preparation(*done){self.ferries.error=Some(format!("{error:#}"));}}
            Event::BoatsPrepared(done)=>{if let Err(error)=self.finish_boat_preparation(*done){self.boats.error=Some(format!("{error:#}"));}}
            Event::FunicularPrepared(done)=>{self.funicular.complete(*done,self.streaming.as_ref().map(|s|s.index()));}
            Event::BusCaptionPrepared(done)=>{
                // Live and staged scenes share the same caption atlas. The
                // pool checks its own scope and exact lease before accepting.
                let owner = self.menu_candidate.as_mut().and_then(|c| c.buses.as_deref_mut())
                    .or_else(|| self.source_crowd.cold.as_mut().and_then(|c| c.buses.as_deref_mut()))
                    .or(self.bus_service.owner.as_mut());
                if let Some(owner) = owner && let Err(error) = owner.caption_complete(*done) {
                    self.bus_service.error = Some(format!("{error:#}"));
                }
            }
            Event::TramServicePrepared(done)=>{self.tram_service.complete(*done,self.streaming.as_ref().map(|s|s.index()),self.scene_epoch);}
            Event::TramReady(result) => {
                self.tram_audio.loaded(result);
                self.tram_audio.attach(self.sound.as_mut());
            }
            Event::LoadedMvp(
                mvp,
                locations,
                clips,
                seed,
                resume,
                sky_encoded,
                civilian_source,
                near_source,
                cycle_source,
                people_source,
                departures,
                bin_source,
                signal_head_source,
                terraces,
                metro_source,
                street_lamp_source,
            ) => {
                self.start.place.resolve_locations(locations);
                self.terraces=terraces;
                // The new scene cancels unpublished warming. An in-flight CPU
                // decode keeps its loan. Paid Renderer resources stay owned and
                // accepted complete donor data stays in the old owners to handoff.
                self.avatar_donor_warm=None;
                let mut ironwork_handoff=None;
                let mut castle_handoff=None;
                let mut wood_handoff=None;
                if let Some(result)=street_lamp_source {match result {Ok(source)=>self.street_lamp_source=Some(source),Err(error)=>self.street_lamp_error=Some(error)}}
                if let Some(result) = metro_source {
                    match result {
                        Ok(source) => self.metro = Some(native_metro::State::new(source)),
                        Err(error) => self.metro_error = Some(error),
                    }
                }

                if let Some(source) = signal_head_source {
                    match source {
                        Ok(source) => self.signal_head_source = Some(source),
                        Err(error) => self.signal_head_source_error = Some(error),
                    }
                }
                if let Some(source) = bin_source {
                    match source {
                        Ok(source) => self.bin_source = Some(source),
                        Err(error) => self.bin_source_error = Some(error),
                    }
                }
                if let Some(result) = departures {
                    match result {
                        Ok(loaded) => {
                            self.departures_catalog = Some(loaded.catalog_sha256);
                            self.departures_encoded = loaded.encoded_bytes;
                            self.stop_sign_source = loaded.signs;
                            self.stop_placement.reset_scene();
                            self.departures.install(loaded.prepared);
                        }
                        Err(error) => self.departures.failed(error),
                    }
                }
                if !self.crowd_visuals.as_ref().zip(civilian_source.as_ref()).is_some_and(|(old,new)|Arc::ptr_eq(&old.prepared,new)){self.crowd_visuals=civilian_source.map(native_crowd_view::CivilianView::new);}
                if let Some(source) = near_source {
                    match source {
                        Ok(source) => {
                            self.near_traffic_source = Some(source.bodies);
                            match source.formed_sedan_cpu {
                                Ok(formed) => self.formed_sedan_source = Some(formed),
                                Err(error) => self.formed_sedan_error = Some(error),
                            }
                            match source.formed_coupe_cpu {
                                Ok(formed) => self.formed_coupe_source = Some(formed),
                                Err(error) => self.formed_coupe_error = Some(error),
                            }
                            match source.drivers {
                                Ok(drivers) => self.traffic_driver_source = Some(drivers),
                                Err(error) => {
                                    tracing::warn!(%error,"traffic driver source unavailable");
                                    self.traffic_driver_error = Some(error);
                                }
                            }
                        }
                        Err(error) => {
                            tracing::warn!(%error,"near traffic cache unavailable");
                            self.near_traffic_error = Some(error);
                        }
                    }
                }
                self.sky_encoded = sky_encoded;
                if let Some(seed) = seed {
                    match Streaming::new_with_shadow_quality(
                        *seed,
                        &self.options.data,
                        self.options.facade_cache.as_deref(),
                        self.profiler.trace.clone(),
                        self.physics.requested(),
                        self.options.rapier_r2,
                        self.effective_shadow_quality(),
                        self.gpu.as_ref().map(|g| &g.renderer.adapter),
                    ).and_then(|stream|if self.options.dynamic_countryside {stream.with_dynamic_country(&self.options.data,self.options.countryside_archive.as_deref().context("country archive absent")?,self.options.countryside_elevation.as_deref())}else{stream.with_countryside(&self.options.data,self.options.countryside_cache.as_deref())}) {
                        Ok(mut stream) => {
                            let departures_bytes = self.departures.retained_catalogue_bytes();
                            if departures_bytes > 0 {
                                let Some(credit) = stream.cache.reserve_temporary_cpu(departures_bytes) else {
                                    self.fail(event_loop, "Source timetable catalogue CPU credit".into());
                                    return;
                                };
                                self.departures.catalogue_credit = Some(credit);
                            }
                            // Eight bounded1,024-row vectors grow256B each (2MiB);
                            // near/formed upload overlap adds512KiB. The remaining
                            // 512KiB covers packet copies and fixed motion recovery.
                            // Far blow mirror, queue overlap and sparse links are additional.
                            // Charge before births,
                            // host staging or GPU Frame allocations, same Cache.
                            match stream.cache.reserve_temporary_cpu(sop_render::near_city_cars::BODY_PICTURE_CPU_BYTES){Some(credit)=>self.hatch_picture_credit=Some(credit),None=>{self.fail(event_loop,"Ordinary body picture CPU credit unavailable".into());return;}}
                            if let Err(e)=self.near_instances.try_reserve_exact(1024usize.saturating_sub(self.near_instances.len())){self.fail(event_loop,format!("Ordinary body host picture allocation: {e}"));return;}
                            match native_street_ironwork::CacheHandoff::prepare(&stream.cache,self.ironwork_source.as_ref(),self.gpu.as_deref()){Ok(h)=>ironwork_handoff=Some(h),Err(error)=>{self.fail(event_loop,format!("ironwork incoming Cache: {error:#}"));return;}}
                            match native_standing_trees::CacheHandoff::prepare(&stream.cache,self.standing_wood.as_ref(),self.gpu.as_deref()){Ok(h)=>wood_handoff=Some(h),Err(error)=>{self.fail(event_loop,format!("Source treeWood incoming Cache: {error:#}"));return;}}
                            match native_castle_horizon::CacheHandoff::prepare(&stream.cache,stream.index(),self.castle_source.as_ref(),self.gpu.as_deref()){Ok(h)=>castle_handoff=Some(h),Err(error)=>{self.fail(event_loop,format!("castle incoming Cache: {error:#}"));return;}}
                            // The retained Gpu's indicator kit is prepaid against this
                            // incoming Cache BEFORE publication; swapped infallibly after.
                            self.car_areas.poll_loaded();
                            let parking_handoff=match native_parking_picture::CacheHandoff::prepare(&stream.cache,self){Ok(h)=>h,Err(e)=>{self.fail(event_loop,format!("retained car picture incoming Cache: {e:#}"));return;}};
                            let target_handoff=match native_render_targets::CacheHandoff::prepare(&stream.cache,self.gpu.as_deref()){Ok(h)=>h,Err(e)=>{self.fail(event_loop,format!("Source target incoming Cache prepayment: {e:#}"));return;}};
                            let probe_handoff=match sop_render::car_probe::CacheHandoff::prepare(&stream.cache,self.gpu.as_ref().map(|g|&g.renderer)){Ok(h)=>h,Err(e)=>{self.fail(event_loop,format!("Source car probe incoming Cache prepayment: {e:#}"));return;}};
                            let indicator_handoff=match native_navigation_indicators::CacheHandoff::prepare(&stream.cache,self.gpu.as_deref()){Ok(h)=>h,Err(e)=>{self.fail(event_loop,format!("Source indicator incoming Cache prepayment: {e:#}"));return;}};
                            if let Err(e)=stream.enable_landmarks(&self.options.assets,self.profiler.trace.clone()){self.fail(event_loop,format!("landmark asset source: {e:#}"));return;} self.streaming = Some(stream);parking_handoff.publish(self);self.check_visible_version();target_handoff.publish(self.gpu.as_deref_mut());indicator_handoff.publish(self.gpu.as_deref_mut());probe_handoff.publish(self.gpu.as_mut().map(|g|&mut g.renderer));},
                        Err(e) => {
                            self.fail(event_loop, format!("{e:#}"));
                            return;
                        }
                    }
                    // The initial seed is installed before async map loading;
                    // only NOW does the genuine graph/Cache exist. Pay the full
                    // Source-reference owner before cold constructors or a step.
                    match self.prepare_mission_sources(u64::from(self.scene_epoch),self.missions.is_some()) {
                        Ok(Some(sources)) => self.fire.sources=Some(sources),
                        Ok(None) => {},
                        Err(error) => {self.fail(event_loop,format!("initial Source references: {error:#}"));return;}
                    }
                    let at = startup_position(&self.options.at, resume.as_ref().map(|r| r.target))
                        .or_else(|| locations.initial(self.start.screen.is_open()));
                    // Source randomStart: where the loader seeded this map (same pure draw).
                    let at = match at {
                        None if resume.is_none() => match self.start.place.resolve_random(mvp.world.index.bbox_wgs84) {
                            Ok(random) => random,
                            Err(error) => { self.start.place.error = Some(format!("{error:#}")); None }
                        },
                        at => at,
                    };
                    if let Some(at) = at {
                        self.game.walker.x = at[0];
                        self.game.walker.y = at[1];
                        if !resume.as_ref().is_some_and(|r| r.is_cycle()) {
                            self.game.car = sop_core::driving::Car::new(
                                at[0] - 2.,
                                at[1] + 5.,
                                self.game.walker.h,
                            );
                        }
                    }
                }
                if let Some(source) = people_source {
                    let result=if let Some(stream)=&self.streaming{if self.options.crowd {native_people_view::PeopleView::new_population(source,&mvp.avatar,self.source_crowd_settings().capacity(),stream.navigation.drive.budget())}else{native_people_view::PeopleView::new_bounded(source,&mvp.avatar,stream.navigation.drive.budget())}}else{native_people_view::PeopleView::new(source,&mvp.avatar)};
                    match result {
                        Ok(view) => self.people_visuals = Some(view),
                        Err(error) => {
                            self.fail(event_loop, format!("extra Crowd source: {error:#}"));
                            return;
                        }
                    }
                }
                if let Some(source) = cycle_source {
                    let prepared=self.crowd_visuals.as_ref().expect("cycles require prepared civilian").prepared.clone();
                    let result=if let Some(stream)=&self.streaming{if self.options.crowd {native_cycle_view::CycleView::new_population(source,&mvp.avatar,prepared,native_crowd_view::outfit,self.source_crowd_settings().capacity(),stream.navigation.drive.budget())}else{native_cycle_view::CycleView::new_source_bounded(source,&mvp.avatar,prepared,native_crowd_view::outfit,stream.navigation.drive.budget())}}else{native_cycle_view::CycleView::new(source,&mvp.avatar,prepared,native_crowd_view::outfit)};
                    match result {
                        Ok(view) => self.cycle_visuals = Some(view),
                        Err(error) => {
                            self.fail(event_loop, format!("cycle source: {error:#}"));
                            return;
                        }
                    }
                }
                self.cold_startup = (self.options.stream && resume.is_none()).then_some([self.game.walker.x,self.game.walker.y]);
                if resume.is_some() || self.cold_startup.is_some() {
                    self.game.paused = true;
                } else {
                    if !self.options.rapier_r1 { self.game.tick(&mvp.world, Controls::default(), 1. / 60.); }
                }
                self.pending_restore = resume;
                match presentation::ForegroundPoses::new(
                    &mvp,
                    presentation::HatchInput::from_game(&self.game, self.progress.clock.night()),
                ) {
                    Ok(poses) => {
                        tracing::info!(
                            pose_cpu_bytes = poses.retained_bytes(),
                            "foreground evaluators ready"
                        );
                        self.poses = Some(poses);
                    }
                    Err(error) => {
                        self.fail(event_loop, format!("foreground input: {error:#}"));
                        return;
                    }
                }
                if let Some(stream) = &self.streaming {
                    self.traffic_signals.request(
                        self.options.data.clone(),
                        stream.index().clone(),
                        stream.navigation.drive.budget().clone(),
                        &self.runtime,
                        self.proxy.clone(),
                    );
                }
                self.mvp = Some(mvp);
                if let Some(handoff)=ironwork_handoff{handoff.publish(self);}
                if let Some(handoff)=castle_handoff{handoff.publish(self);}
                if let Some(handoff)=wood_handoff{handoff.publish(self);}
                // Source main.ts: setCentre(Old Town Square), then the area's
                // districts for the cars' kinds of area (reflections.ts kindAt).
                if let Some(m) = &self.mvp
                    && let Err(error) = self.car_areas.set_centre(&m.world.index)
                {
                    tracing::warn!(%error, "car environment centre unavailable");
                }
                if let Err(error)=self.prepare_car_areas(){tracing::warn!(%error,"car area Source preparation refused");}
                // Initial progress was seeded before async loading. Bind only
                // the real paid catalogue now, without replaying that seed.
                if let Some(runtime)=self.missions.as_mut()&&let Some(done)=runtime.ambulance_done(){
                    let result=(||->Result<()>{
                        let stream=self.streaming.as_ref().context("mission canonical hospital map/navigation")?;
                        let index=stream.index();
                        let owner=native_mission_runtime::Hospitals::prepare(index,stream.navigation.drive.budget())?;
                        anyhow::ensure!(owner.owns(index),"mission foreign hospital map owner");
                        runtime.replace_ambulance_after_stop(Some(done),Some(owner))?;Ok(())
                    })();
                    if let Err(error)=result{self.fail(event_loop,format!("mission hospital startup: {error:#}"));return;}
                }
                if let Some(runtime)=self.missions.as_mut()&&let Some(done)=runtime.fire_done(){
                    let result=(||->Result<()>{let stream=self.streaming.as_ref().context("mission Fire credit navigation")?;
                        let credit=native_mission_fire::Credit::prepare(stream.navigation.drive.budget())?;
                        runtime.replace_fire_after_stop(Some(done),Some(credit))?;Ok(())})();
                    if let Err(error)=result{self.fail(event_loop,format!("mission Fire startup: {error:#}"));return;}
                }
                self.request_shared_bikes();
                // Plain launches can decode now. Illustrated cold launches
                // reserve after mandatory device kits in initialize.
                if self.start.holds() { self.start_poster_frame(); }
                if !self.options.mute {
                    self.audio_source = Some(clips.clone());
                    self.audio_pending = Some(clips);
                    self.audio_request(self.audio_clock.start());
                }
                self.initialize();
            }
            Event::SignalsReady(completed) => {
                self.traffic_signals
                    .complete(completed, self.streaming.as_ref().map(Streaming::index));
            }
            Event::CountryPlaces(done)=>{if let Some(stream)=&mut self.streaming{stream.complete_country_places(*done);}}
            Event::NavigationMetadata(finished) => {
                if let Some(stream) = &mut self.streaming {
                    stream.complete_navigation(*finished);
                    if !self.exit_requested { stream.start_navigation(&self.runtime, &self.proxy); }
                }
            }
            Event::NavigationMetadataFailed(key, error) => {
                if let Some(stream) = &mut self.streaming {
                    stream.navigation_worker_failed(key, error);
                    if !self.exit_requested { stream.start_navigation(&self.runtime, &self.proxy); }
                }
            }
            Event::StreamWater(done)=>{if let Some(stream)=&mut self.streaming && let Err(error)=stream.complete_water(*done){tracing::debug!(%error,"retired water completion");}}
            Event::StreamWaterFailed(key,error)=>{if let Some(stream)=&mut self.streaming{let _=stream.fail_water(&key,error);}}
            Event::StreamStaticTram(done)=>{if let Some(stream)=&mut self.streaming{match stream.complete_static_tram(*done){Ok(accepted)=>self.profiler.marker("static_tram_projection",serde_json::json!({"accepted":accepted})),Err(error)=>tracing::debug!(%error,"retired static tram projection")}}}
            Event::StreamStaticTramFailed(key,error)=>{if let Some(stream)=&mut self.streaming{let _=stream.fail_static_tram(&key,error);}}
            Event::CloseFacade(done)=>{if let Some(stream)=&mut self.streaming&&let Err(error)=stream.finish_close(*done,self.gpu.as_mut().map(|g|&mut g.renderer)){tracing::warn!(%error,"close source completion refused; preserving current page");}}
            Event::StreamFootShade(done) => {
                if let Some(stream)=&mut self.streaming {
                    match stream.complete_foot_shade(*done) {
                        Ok(accepted)=>self.profiler.marker("foot_shade_result",serde_json::json!({"accepted":accepted})),
                        Err(error)=>tracing::warn!(%error,"contact shade result unavailable"),
                    }
                }
            }
            Event::StreamFootShadeFailed(key,error) => {
                if let Some(stream)=&mut self.streaming {let _=stream.fail_foot_shade(&key,error);}
            }
            Event::StreamWires(done) => {
                if let Some(stream) = &mut self.streaming {
                    match stream.complete_wires(*done) {
                        Ok(accepted) => self
                            .profiler
                            .marker("wire_result", serde_json::json!({"accepted":accepted})),
                        Err(error) => {
                            self.fail(event_loop, format!("wire publication: {error:#}"));
                        }
                    }
                }
            }
            Event::StreamWiresFailed(key, error) => {
                if let Some(stream) = &mut self.streaming {
                    let accepted = stream.wire_worker_failed(key, error);
                    self.profiler.marker(
                        "wire_worker_failure",
                        serde_json::json!({"ticket":key.ticket(),"accepted":accepted}),
                    );
                }
            }
            Event::PhysicsCook(done) => {
                if let Some(stream)=&self.streaming
                    && let Err(e)=self.physics.complete(&stream.cache,*done){self.fail(event_loop,format!("R1 cook publication: {e:#}"));}
            }
            Event::PhysicsCookFailed(key,error) => {self.physics.worker_failed(key,error);}
            Event::ColdDonor(done) => {
                let pending=self.startup_pending()&&!self.exit_requested&&!self.suspended&&!self.occluded;
                if let Some(stream)=&mut self.streaming {stream.complete_donor(done,pending);}
            }
            Event::StreamPhysicsTile(retry_download, done) => {
                if let Some(stream)=&mut self.streaming {
                    let (ticket,accepted)=(*done).publish(&mut stream.cache);
                    stream.physics_tile_complete(ticket);
                    if accepted {
                        stream.track_tile_result(ticket, retry_download, &mut self.statistics);
                        if stream.cache.resident(ticket.tile).is_some_and(|r|r.payload.is_some()){stream.geometry_changed();}
                        stream.navigation.queue(ticket);
                    }
                    self.profiler.marker("reserved_tile_result",serde_json::json!({"ticket":ticket,"accepted":accepted,"counts":stream.cache.counts()}));
                    #[cfg(feature="rapier-physics")]
                    if accepted { self.parking_world_joined(ticket); }
                }
            }
            Event::PhysicsUpgrade(done) => {
                if let Some(stream)=&mut self.streaming {
                    let result=stream.complete_r1_upgrade(&mut self.physics,*done);
                    // A failed/stale completion may release its borrowed
                    // envelope. Restore it before another tile event runs.
                    stream.restore_r1_worker();
                    if let Err(error)=result {
                        self.fail(event_loop,format!("R1 upgrade completion: {error:#}"));
                    }
                }
            }
            Event::StreamTile(retry_download, ticket, result, _map_scope) => {
                if let Some(stream) = &mut self.streaming {
                    if _map_scope.as_ref().is_some_and(|scope|!scope.uses_cache(&stream.cache)) {drop(result);return;}
                    let accepted = stream.cache.finish(
                        ticket,
                        result
                            .map(|t| {
                                let bytes = t.cpu_budget_bytes;
                                (t, bytes)
                            })
                            .map_err(anyhow::Error::msg),
                    );
                    if accepted {
                        stream.track_tile_result(ticket, retry_download, &mut self.statistics);
                        if stream
                            .cache
                            .resident(ticket.tile)
                            .is_some_and(|r| r.payload.is_some())
                        {
                            stream.geometry_changed();
                        }
                        stream.navigation.queue(ticket);
                    }
                    self.profiler.marker("tile_result",serde_json::json!({"ticket":ticket,"accepted":accepted,"counts":stream.cache.counts()}));
                }else{
                    drop(result);
                }
            }
            Event::Loaded(scene) => {
                self.scene = Some(scene);
                let mode = self.options.camera.clone();
                self.set_camera(&mode);
                self.initialize();
            }
            Event::ColdPage(page) => self.cold_page(*page),
            Event::ColdAdapter(adapter) => {
                if self.generation==0 && self.initializing && !self.exit_requested && !self.suspended
                    && self.options.rapier_r2 && !self.options.foundation && !self.menu_loading
                    && self.startup_pending() && let Some(stream)=&mut self.streaming {
                    let point=if self.game.driving{[self.game.car.x,self.game.car.y]}else{[self.game.walker.x,self.game.walker.y]};
                    // All initialization loans have been reserved before spawn.
                    // Retry at normal publication if the early sample has no room.
                    if stream.bind_memory(&adapter).is_ok(){
                        stream.refresh_memory(&adapter,self.audio_preferences.graphics().choice,
                            &self.options.drawn_graphics(self.graphics_settings.inputs()),self.image_quality.half(),self.audio_preferences.streaming_memory,Instant::now());
                        if let Err(e)=stream.queue_cold_view(point){self.fail(event_loop,format!("cold view: {e:#}"));return;}
                    }
                }
            }
            Event::Ready(generation, mut gpu) => {
                // Canonical CPU pixels have asset-version ownership, independent
                // of a stale/lost renderer. Retain them before rejecting its GPU.
                if self.sky_source.is_none() {
                    self.sky_source = gpu.sky_source.clone();
                }
                if self.display_source.is_none() {
                    self.display_source = gpu.display_source.clone();
                }
                if self.shop_signs_source.is_none() {
                    self.shop_signs_source = gpu.shop_signs_source.clone();
                }
                if self.pavement_source.is_none(){self.pavement_source=gpu.pavement_source.clone();}
                if self.passage_source.is_none(){self.passage_source=gpu.passage_source.clone();}
                if self.setts_source.is_none(){self.setts_source=gpu.setts_source.clone();}
                if self.standing_source.is_none(){self.standing_source=gpu.standing_source.clone();}
                if self.standing_pixels.is_none(){self.standing_pixels=gpu.standing_pixels.clone();}
                if self.asphalt_source.is_none(){self.asphalt_source=gpu.asphalt_source.clone();}
                if self.water_source.is_none(){self.water_source=gpu.water_source.clone();}
                if self.ironwork_source.is_none(){self.ironwork_source=gpu.ironwork_source.clone();}
                if self.castle_source.is_none(){self.castle_source=gpu.castle_source.clone();}
                if self.street_vegetation_source.is_none(){self.street_vegetation_source=gpu.street_vegetation_source.clone();}
                if let Some(state)=self.streaming.as_mut().and_then(|s|s.street_vegetation.as_mut())&&let Some(source)=self.street_vegetation_source.as_ref()&&let Err(error)=state.shrink_asset(source){self.fail(event_loop,format!("street vegetation actual retained source credit: {error:#}"));return;}
                if self.mapped_fences_source.is_none(){self.mapped_fences_source=gpu.mapped_fences_source.clone();}
                if self.masonry_source.is_none() {
                    self.masonry_source = gpu.masonry_source.clone();
                }
                if self.facade_atlas_source.is_none() {
                    self.facade_atlas_source = gpu.facade_atlas_source.clone();
                }
                if generation != self.generation || self.suspended {
                    return;
                }
                if let Some(stream) = &mut self.streaming
                    && let Err(error) = stream.bind_memory(&gpu.renderer.adapter)
                {
                    self.fail(event_loop, format!("Native device memory admission: {error:#}"));
                    return;
                }
                if let Some(stream)=&self.streaming&&let Err(error)=native_standing_trees::adopt(&stream.cache,&mut gpu,&mut self.standing_wood){self.fail(event_loop,format!("Source treeWood GPU adoption: {error:#}"));return;}
                self.initializing = false;
                if let Some(stream) = &mut self.streaming {
                    gpu.renderer.begin_streaming();
                    stream.device_reset();
                }
                if let Some(window) = &self.window {
                    if let Err(error) = gpu.resize(window.inner_size(), &self.runtime,self.streaming.as_ref().map(|s|&s.cache),window.scale_factor()) {
                        self.fail(event_loop, format!("source target preparation: {error:#}"));
                        return;
                    }
                    window.request_redraw();
                }
                self.profiler.marker("gpu_ready",serde_json::json!({"size":[gpu.config.width,gpu.config.height],"gpu_timing":gpu.renderer.gpu_status().0}));
                self.profiler.memory(
                    "ready",
                    &gpu.renderer,
                    gpu.source_target
                        .as_ref()
                        .map_or(0, ReadySourceTarget::texture_bytes),
                );
                if let Some(metro) = &mut self.metro { metro.gpu_reset(); }
                // Adoption boundary: a cold task may have reserved its indicator
                // credit before LoadedMvp published another Cache. Prepay the
                // installed kit against the current Cache before publication; a
                // refusal keeps its old loan and the per-frame retry continues.
                if let Some(stream) = &self.streaming {
                    let funded = native_navigation_indicators::adopt(&stream.cache, &mut gpu);
                    self.navigation_indicators.adopted(funded);
                }
                if let Err(e) = self.adopt_car_picture(&mut gpu) {
                    self.fail(event_loop, format!("Recovering city vehicle motion: {e:#}"));
                    return;
                }
                self.adopt_start_poster(&mut gpu.renderer);
                self.gpu = Some(gpu);
                self.prepare_metro_trip_gpu();
                if let Err(error) = self.maybe_commit_menu_load() {
                    self.menu_load_failed(saves::load::Kind::Unsupported, error);
                }
                self.last_frame = Instant::now();
                self.refresh(0.);
                self.counter = Instant::now();
                self.counter_frames = 0;
                if self.started.is_none() {
                    self.started = Some(Instant::now());
                    self.statistics.milestone(native_statistics::Milestone::Menu);
                    self.ready_ms = Some(self.launched.elapsed().as_secs_f64() * 1000.);
                    self.finish_loading_page();
                }
            }
            Event::Failed(generation, message) => {
                if generation.is_none_or(|generation| generation == self.generation) {
                    self.fail(event_loop, message);
                }
            }
        }
        self.latch_scripted_product_error();
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        self.latch_scripted_product_error();
        if let WindowEvent::KeyboardInput { event, is_synthetic, .. } = &event
            && !self.desktop.keyboard_event(
                event.physical_key, event.state, event.repeat, *is_synthetic,
                self.input_focused && !self.visibility.hidden() && !self.occluded && !self.suspended,
            )
        {
            return;
        }
        if self.exit_after_source.is_some() {
            match &event {
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.physical_key == PhysicalKey::Code(KeyCode::Escape)
                        && event.state == ElementState::Pressed && !event.repeat {
                        self.cancel_source_exit();
                    }
                    return;
                }
                WindowEvent::MouseInput { .. } | WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseWheel { .. } | WindowEvent::Touch(_)
                | WindowEvent::DroppedFile(_) => return,
                WindowEvent::Occluded(true) => self.cancel_source_exit(),
                _ => {}
            }
        }
        if self.visibility.hidden() && matches!(event,
            WindowEvent::Touch(_) | WindowEvent::MouseInput { .. } |
            WindowEvent::MouseWheel { .. } | WindowEvent::CursorMoved { .. }) {
            return;
        }
        if self.street_touch_window(&event,event_loop){return;}
        if self.pistol.armed { self.pistol_pointer(&event); }
        if self.desktop_event(&event) || self.pointer_window(&event,event_loop){return;}
        if self.map_search_window(&event){return;}
        if self.controls_help.is_open()&&matches!(event,WindowEvent::MouseInput{..}|WindowEvent::CursorMoved{..}|WindowEvent::MouseWheel{..}|WindowEvent::Touch(_)|WindowEvent::DroppedFile(_)) {return;}
        match &event {
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.audio_gesture()
            }
            WindowEvent::DroppedFile(path) => {
                if let Err(error) = self.transfer_import(path.clone()) {
                    tracing::debug!(%error,"save drop refused");
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                ..
            } => { self.pad.keyboard_used(); self.audio_gesture(); },
            _ => {}
        }
        match event {
            WindowEvent::KeyboardInput {event,..} if self.settings_panel.population_entry_active()=>{
                self.clear_play_input();self.pointer.invalidate();
                if event.state==ElementState::Pressed{
                    let action=match event.physical_key{
                        PhysicalKey::Code(KeyCode::Enter|KeyCode::NumpadEnter)=>Some(SettingsAction::Activate),
                        PhysicalKey::Code(KeyCode::Escape)=>Some(SettingsAction::Back),
                        PhysicalKey::Code(KeyCode::ArrowLeft)=>Some(SettingsAction::Left),
                        PhysicalKey::Code(KeyCode::ArrowRight)=>Some(SettingsAction::Right),
                        PhysicalKey::Code(KeyCode::ArrowUp)=>Some(SettingsAction::Up),
                        PhysicalKey::Code(KeyCode::ArrowDown)=>Some(SettingsAction::Down),
                        PhysicalKey::Code(KeyCode::Backspace)=>{self.settings_panel.population_backspace();None},
                        _=>{if let Some(text)=event.text.as_deref(){self.settings_panel.population_text(text);}None}
                    };
                    if let Some(action)=action&&let Err(error)=self.settings_panel_action(action){tracing::debug!(%error,"population input held");}
                }
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dpr = self.window.as_ref().map_or(1., |w|w.scale_factor());
                match native_overhead_zoom::wheel_delta(delta,dpr).and_then(|y|self.overhead_wheel(y)) {
                    Ok(_) => {}, Err(error) => tracing::debug!(%error,"mouse overhead zoom refused"),
                }
            }
            WindowEvent::CloseRequested => self.request_exit(event_loop),
            WindowEvent::CursorMoved{position,..} if self.navigation_map.active()=>{self.mouse_position=Some((position.x,position.y));}
            WindowEvent::MouseInput{..} if self.navigation_map.active()=>{},
            WindowEvent::MouseInput {state,button:MouseButton::Right,..} if self.photo.active() => {
                use sop_app::mvp::PointerInput;
                self.photo_pointer(if state==ElementState::Pressed {PointerInput::Press}else{PointerInput::Release}, true);
            }
            WindowEvent::ScaleFactorChanged{..}=>{
                if let Some(metrics)=self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()){metrics.block(native_auto_metrics::Blocked::Loading);}
                if self.cancel_auto_quality_for_resize_or_manual(){return;}
                if let(Some(gpu),Some(window))=(&mut self.gpu,&self.window){
                    if let Err(error)=gpu.resize(window.inner_size(),&self.runtime,self.streaming.as_ref().map(|s|&s.cache),window.scale_factor()){
                        self.graphics_settings.refuse(sop_app::settings::Row::Sharpness,&error);
                        tracing::warn!(%error,"pixel ratio resize refused; previous complete Source target retained");
                    }
                    window.request_redraw();
                }
            }
            WindowEvent::Resized(size) => {
                self.observe_visibility();
                if let Some(metrics)=self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()){metrics.block(if size.width==0||size.height==0{native_auto_metrics::Blocked::Minimized}else{native_auto_metrics::Blocked::Loading});}
                if self.cancel_auto_quality_for_resize_or_manual(){return;}
                let begin = Instant::now();
                if let Some(gpu) = &mut self.gpu {
                    if let Err(error) = gpu.resize(size, &self.runtime,self.streaming.as_ref().map(|s|&s.cache),self.window.as_ref().map_or(1.,|w|w.scale_factor())) {
                        self.graphics_settings.refuse(sop_app::settings::Row::Sharpness,&error);
                        tracing::warn!(%error,"resize refused; previous complete Source target retained");
                        return;
                    }
                    self.profiler.trace.span("resize", begin, None);
                    self.profiler.memory(
                        "resize",
                        &gpu.renderer,
                        gpu.source_target
                            .as_ref()
                            .map_or(0, ReadySourceTarget::texture_bytes),
                    );
                }
            }
            WindowEvent::Occluded(value) => {
                if let Some(metrics)=self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()){metrics.block(if value{native_auto_metrics::Blocked::Hidden}else{native_auto_metrics::Blocked::Loading});}
                self.occluded = value;
                if value { self.statistics.collect(&mut self.progress.wallet);self.statistics.flush(&self.runtime);self.live_status.begin(false); }
                self.observe_visibility();
                self.profiler.marker("occlusion", serde_json::json!(value));
                tracing::info!(value, "window occlusion");
            }
            WindowEvent::Focused(true) => {
                self.input_focused = true;
                self.observe_visibility();
                // An OS animation change made while away applies on return.
                self.reduced_motion.refresh(&self.runtime);
            }
            WindowEvent::Focused(false) => {
                self.statistics.collect(&mut self.progress.wallet);
                self.statistics.flush(&self.runtime);
                self.input_focused = false;
                self.live_status.begin(false);
                self.observe_visibility();
                self.sync_haptics();
                self.pad.focus_lost();
                self.profiler.marker("focus_lost", serde_json::Value::Null);
                self.clear_play_input();
                self.last_frame = Instant::now();
            }
            WindowEvent::MouseInput {state:ElementState::Pressed,button:button @ (MouseButton::Left|MouseButton::Right),..}=>{
                self.begin_look(button);
            }
            WindowEvent::CursorMoved {position,..}=>self.drag_look(position.x,position.y),
            WindowEvent::KeyboardInput { event, .. } if self.mvp.is_some() => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    self.native_key(event_loop, key, event.state, event.repeat, false);
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    match key {
                        KeyCode::Escape => event_loop.exit(),
                        KeyCode::Digit1 => self.set_camera("tile"),
                        KeyCode::Digit2 => self.set_camera("eye"),
                        KeyCode::Digit3 => self.set_camera("top"),
                        KeyCode::F12 => {
                            if let Err(e) =
                                self.capture(Path::new("../screenshots/rust-phase1.png"))
                            {
                                self.fail(event_loop, format!("{e:#}"));
                            }
                        }
                        _ => {
                            if let Some(c) = &mut self.camera {
                                let delta = match key {
                                    KeyCode::KeyW => [0.0, 0.0, -5.0],
                                    KeyCode::KeyS => [0.0, 0.0, 5.0],
                                    KeyCode::KeyA => [-5.0, 0.0, 0.0],
                                    KeyCode::KeyD => [5.0, 0.0, 0.0],
                                    _ => [0.0; 3],
                                };
                                for (k, d) in delta.iter().enumerate() {
                                    c.eye[k] += d;
                                    c.target[k] += d;
                                }
                                if key == KeyCode::Equal || key == KeyCode::Minus {
                                    let scale = if key == KeyCode::Equal { 0.85 } else { 1.15 };
                                    for k in 0..3 {
                                        c.eye[k] = c.target[k] + (c.eye[k] - c.target[k]) * scale;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some((target,count,busy)) = self.replay_boundary() {
                    let since = self.replay_start.get_or_insert_with(Instant::now);
                    if since.elapsed() > Duration::from_secs(150) || count > target {
                        self.fail(event_loop,format!("replay startup missed boundary {count}/{target}, workers busy={busy}"));
                        return;
                    }
                    // Yield to real worker completions without pumping another
                    // demand pass or advancing any simulation or picture clock.
                    if busy || count == target { return; }
                }
                // During setup, receiver demand also depends on which real
                // tile jobs have joined. Let a whole worker wave return first.
                if self.options.test_startup_publications.is_some() && self.start.screen.is_open()
                    && self.replay_busy() { return; }
                if !self.admit_replay_draw() { return; }
                let mut redraw = self.profiler.redraw();
                self.hold_manual_quality_pause();
                // Poll delivers the actual callback even when an idle lost
                // device reports QueueEmpty. Retire before streaming uploads.
                if self.recover_observed_device_loss() {
                    return;
                }
                self.poll_auto_quality();
                if self.options.rapier_r2 && !self.manual_quality_pending() && !self.auto_quality_pending()
                    && let (Some(stream),Some(gpu))=(&mut self.streaming,&self.gpu) {
                    stream.refresh_memory(&gpu.renderer.adapter,self.audio_preferences.graphics().choice,
                        &self.options.drawn_graphics(self.graphics_settings.inputs()),self.image_quality.half(),self.audio_preferences.streaming_memory,Instant::now());
                }
                if let Some(event)=self.take_auto_deferred(){self.user_event(event_loop,event);return;}
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f64();
                self.last_frame = now;
                let timing_block=if self.suspended||self.occluded{native_auto_metrics::Blocked::Hidden}
                    else if self.manual_quality_pending(){native_auto_metrics::Blocked::ManualQuality}
                    else if self.started.is_none()||self.menu_loading||self.startup_pending(){native_auto_metrics::Blocked::Loading}
                    else{native_auto_metrics::Blocked::Ready};
                let report_play=timing_block==native_auto_metrics::Blocked::Ready && self.input_focused && !self.start.screen.is_open();
                if report_play{self.sample_statistics(dt);}
                self.statistics.feedback_level(now,self.audio_preferences.graphics().tier().as_str());
                let mut measure=self.statistics.begin_measure(report_play,self.game.paused,
                    now, dt, self.generation, self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref()));
                let mut timing_frame=self.gpu.as_ref().and_then(|g|g.auto_metrics.as_ref().map(|m|m.begin_source(
                    native_auto_metrics::Context{device:self.generation,scene:self.scene_epoch,viewport:[g.config.width,g.config.height]},timing_block,now,dt*1000.,self.streaming.as_ref().is_some_and(|s|s.cache.counts().pending_jobs>0||s.optional_source_jobs()>0),
                    self.audio_preferences.graphics().choice==sop_app::persistence::graphics::Choice::Auto)));
                self.poll_gamepad(event_loop, dt);
                if self.started.is_some()
                    && self.gpu.is_some()
                    && !self.occluded
                    && !self.suspended
                    && self.frame_times.len() < 216_000
                {
                    self.frame_times.push(dt * 1000.);
                }
                let frame_interval = self
                    .last_redraw
                    .map(|t| now.duration_since(t).as_secs_f64() * 1000.);
                let mut sample = Frame {
                    frame: self.frames,
                    interval_valid: frame_interval.is_some(),
                    interval_ms: frame_interval.unwrap_or(0.),
                    simulation_dt_ms: dt.min(0.05) * 1000.,
                    ..Default::default()
                };
                let driver_clock = self.profiler.clock();
                if self.options.diagnostic_stall_ms > 0
                    && !self.injected_stall
                    && self.started.is_some_and(|t| t.elapsed().as_secs_f64() > 1.)
                {
                    self.profiler.marker(
                        "controlled_stall",
                        serde_json::json!(self.options.diagnostic_stall_ms),
                    );
                    std::thread::sleep(Duration::from_millis(self.options.diagnostic_stall_ms));
                    self.injected_stall = true;
                }
                if let Some(bench) = &mut self.benchmark {
                    let old = bench.phase;
                    let (input, resize, interact) = bench.update(
                        &mut self.game,
                        self.started
                            .map(|t| t.elapsed().as_secs_f64())
                            .unwrap_or(0.),
                        dt,
                    );
                    self.input = input;
                    if old != bench.phase {
                        self.profiler
                            .marker("phase", serde_json::json!(bench.phase));
                        self.profiler.input("benchmark");
                    }
                    if let Some(size) = resize
                        && let Some(w) = &self.window
                    {
                        let _ = w.request_inner_size(PhysicalSize::new(size[0], size[1]));
                    }
                    if interact {
                        let success = self.interact_native().unwrap_or_else(|error| {
                            tracing::warn!(%error,"benchmark interaction refused");
                            false
                        });
                        self.profiler.marker(
                            "interaction",
                            serde_json::json!({"success":success,"driving":self.game.driving}),
                        );
                    }
                }
                if self.profiler.trace.enabled {
                    sample.phase = self
                        .benchmark
                        .as_ref()
                        .map(|b| b.phase)
                        .unwrap_or("interactive")
                        .into();
                }
                sample.driver_ms = elapsed(driver_clock);
                self.sync_view_distance();
                self.sync_car_probe_interest();
                self.sync_stored_ground_spacing();
                if let Some(m)=&mut measure {m.tiles();}
                let stream_clock = self.profiler.clock();
                // Cold restore can redraw without presenting thousands of times.
                // Keep timing scope on actual interactive play.
                let profiling_world = native_cpu_spans_enabled() && !self.fixed_frame_held();
                let stream_phase=|name| if profiling_world {native_cpu_phase(name)} else {None};
                let sync_phase=stream_phase("physics_sync");
                if let Err(e)=self.synchronize_r1(){self.fail(event_loop,format!("R1 source admission: {e:#}"));return;}
                drop(sync_phase);

                let from=self.navigation_actor().point;
                let city_phase=stream_phase("stream_city");
                let play_options = self.play_options();
                if let Some(stream) = &mut self.streaming {
                    let target = (!self.exit_requested)
                        .then(|| self.navigation_map.interest().or_else(||self.satnav.target()))
                        .flatten();
                    if let(Some(metadata),Some(owner))=(&mut self.police.metadata,&self.police.owner){
                        match metadata.reconcile(stream.index(),&stream.navigation,&stream.coverage,u64::from(self.scene_epoch),from,owner){
                            Ok(_)=>{self.police.metadata_error=None;},Err(error)=>{self.police.metadata_error=Some(format!("{error:?}"));}
                        }
                    }
                    // Traffic's real330m graph is metadata interest, separate
                    // from full render/physics packets. Reserved cook headroom
                    // must not make an otherwise supported nearby car lose its
                    // genuine streets just because optional scenery is queued.
                    if self.city_continuation.is_none_or(|c|!matches!(c.phase,native_city_continuation::Phase::Contacts|native_city_continuation::Phase::TramDoors|native_city_continuation::Phase::Tours|native_city_continuation::Phase::Population)){
                        let result=(||->anyhow::Result<()>{
                            let nearby=self.options.traffic || self.options.cycles || self.options.stream && !self.options.foundation;
                            if nearby {stream.coverage.around(from,500.,&mut self.city_nearby)?;}
                            let medical=self.medical.navigation_tiles();
                            let fire=self.fire.navigation_tiles();
                            let responders=self.police.metadata.iter().flat_map(|m|m.responder_tiles())
                                .chain(medical.iter()).chain(fire.iter()).copied();
                            let traffic=nearby.then(||self.city_nearby.entries()).into_iter().flatten().map(|&(_,tile)|tile);
                            let buses=self.bus_service.owner.iter()
                                .chain(self.menu_candidate.iter().filter_map(|c|c.buses.as_deref()))
                                .chain(self.source_crowd.cold.iter().filter_map(|c|c.buses.as_deref()))
                                .flat_map(|o|o.metadata_tiles()).copied();
                            let startup=self.startup_stock.iter().flat_map(|s|s.wanted()).copied();
                            stream.stage_city_interests(responders.chain(traffic).chain(buses).chain(startup))
                        })();
                        if let Err(error)=result {
                            if self.startup_stock.is_some() && self.menu_loading {
                                self.menu_load_failed(saves::load::Kind::Unsupported,error);
                            } else {
                                self.fail(event_loop,format!("city metadata interest: {error:#}"));
                            }
                            return;
                        }
                        stream.update_navigation_with_interests(u64::from(self.scene_epoch),from,target,
                            self.navigation_map.active() && self.navigation_map.pending(),
                            self.missions.as_ref().and_then(|m|m.target()),&self.runtime,&self.proxy);
                    }
                }
                let photo_interest=match self.photo.streaming(self.scene_epoch) {
                    Ok(interest)=>interest,
                    Err(error)=>{self.photo_error=Some(error.to_string());None},
                };
                debug_assert!(photo_interest.iter().all(|p|p.epoch==self.scene_epoch));
                // Source uses viewRadius() from the gameplay zoom even while
                // the free camera orbits or changes its own height.
                let photo_target=if let (Some(p),Some(gpu))=(photo_interest,self.gpu.as_ref()){
                    let aspect=f64::from(gpu.config.width.max(1))/f64::from(gpu.config.height.max(1));
                    match self.overhead_zoom.offscreen_radius(native_photo::FOV,aspect){
                        Ok(r)=>Some((p.terrain,r+220.)),
                        Err(error)=>{self.photo_error=Some(error.to_string());None}
                    }
                }else{None};
                // A Source tail can need a NEW query tile before its existing
                // solved contacts can be acknowledged. Authenticate its actual
                // credit/stamp; keep semantic retirement held independently.
                #[cfg(feature="rapier-physics")]
                let source_continuation=if self.options.rapier_r2&&let Some(held)=self.city_continuation{
                    let proof=(||->Result<_>{let scope=self.city_continuation_scope(held)?;if self.physics.police_scene().is_none_or(|s|s.steps()==0){return Ok(None);}let stamp=self.physics.r2_contacts_stamp()?;anyhow::ensure!(stamp.0==u64::from(held.epoch)&&scope.is_none_or(|s|s==stamp),"Source continuation additive publication scope");Ok(Some(stamp))})();
                    match proof{Ok(s)=>s,Err(error)=>{self.fail(event_loop,format!("Source continuation publication: {error:#}"));return;}}
                }else{None};
                #[cfg(not(feature="rapier-physics"))]
                let source_continuation=None;
                #[cfg(feature="rapier-physics")]
                if let Err(error)=self.prepare_refuse_birth_source(source_continuation){self.fail(event_loop,format!("Refuse birth Source demand: {error:#}"));return;}
                #[cfg(feature="rapier-physics")]
                if self.options.rapier_r2&&self.physics.epoch()==u64::from(self.scene_epoch)&&self.parking.live.is_some(){
                    let ready=match self.retire_parking_tiles(){Ok(ready)=>ready,Err(error)=>{self.fail(event_loop,format!("Source parking semantic lifetime: {error:#}"));return;}};
                    if let Some(stream)=&mut self.streaming{stream.set_source_retirement_ready(ready);}
                }
                drop(city_phase);
                let world_phase=stream_phase("stream_world");
                let service_region = self.service_driver().and_then(|d| d.service_region());
                let precipitation_origin=self.precipitation_origin();
                let overhead_load=match self.source_overhead_load(){Ok(v)=>v,Err(e)=>{self.fail(event_loop,format!("Source overhead keep: {e:#}"));return;}};
                if let (Some(stream), Some(gpu)) = (&mut self.streaming, &mut self.gpu) {
                    if let Err(error)=stream.retain_platform(self.waiting_view){self.fail(event_loop,format!("waiting platform retention: {error:#}"));return;}
                    let eye = photo_interest.map(|p|p.eye).or_else(||self
                        .camera
                        .map(|c| [c.eye[0], -c.eye[2]]))
                        .unwrap_or([self.game.walker.x, self.game.walker.y]);
                    #[cfg(feature="rapier-physics")]
                    if self.options.rapier_r2&&let Err(error)=self.physics.plan_police_sources(u64::from(self.scene_epoch),self.police.owner.iter().filter(|p|p.full_source()).flat_map(|p|p.birth_regions())){self.fail(event_loop,format!("Police source support: {error:#}"));return;}
                    let tram_region=self.police.take_support.or_else(||self.cycle_take.support_region()).or_else(||self.traffic_take.support_region()).or(service_region).or_else(||self.tram_service.takeover.as_ref().and_then(|t|t.support_region())).or_else(||self.tram_service.takeover_requested.and_then(|t|t.region)).or_else(||self.city_crowd.as_ref().and_then(|c|c.tram_support_region()));
                    #[cfg(feature="rapier-physics")]
                    let prefix_support=self.r2_prefix.filter(|p|p.epoch==self.scene_epoch).and_then(|p|p.support);
                    #[cfg(feature="rapier-physics")]
                    let tram_region=self.cycle_contacts.as_ref().and_then(|c|c.support_region()).or_else(||prefix_support.filter(|p|!p.cpu_only()).map(|p|p.region)).or(tram_region);
                    let population_region=self.parking.support_region()
                        .or_else(||self.menu_candidate.as_ref()?.buses.as_ref()?.pending_region())
                        .or_else(||self.source_crowd.cold.as_ref()?.buses.as_ref()?.pending_region())
                        .or_else(||self.source_crowd.cold.as_ref().and_then(|c|c.support_region()))
                        .or_else(||self.menu_candidate.as_ref().and_then(|c|c.traffic.as_ref()).and_then(|t|t.population_support_region()))
                        .or_else(||self.city_traffic.as_ref().and_then(|t|t.population_support_region()))
                        .or_else(||self.menu_candidate.as_ref().and_then(|c|c.startup_contacts.as_ref()).and_then(|c|c.0.source_support_region()))
                        .or_else(||self.city_crowd.as_ref().and_then(|c|c.source_support_region()));
                    let constructor_required=true; // Current accepted constructor cohort, then real scatter support.
                    if let Err(error)=self.parking.follow_published(stream){self.fail(event_loop,format!("parking source support publication: {error:#}"));return;}
                    let pins=self.source_crowd.sync_support(stream,self.scene_epoch,self.menu_candidate.as_ref().map(|c|c.epoch),population_region)
                        .and_then(|tickets|stream.set_crowd_constructor_tickets(tickets,constructor_required,
                            self.city_crowd.as_ref().is_some_and(|c|c.source_scatter_active()),self.startup_stock.as_ref().and_then(|stock|stock.load_now_target())));
                    if let Err(e)=pins{self.fail(event_loop,format!("Source constructor support: {e:#}"));return;}
                    if let Some(bounds)=population_region { stream.set_source_crowd_support(bounds); }
                    else if let Some(bounds)={#[cfg(feature="rapier-physics")]{prefix_support.filter(|p|p.cpu_only()).map(|p|p.region).or_else(||self.city_continuation.filter(|p|p.epoch==self.scene_epoch).and_then(|_|stream.consumer_support()))}#[cfg(not(feature="rapier-physics"))]{None}} {stream.set_consumer_support(bounds);}
                    else if let Some(bounds) = self.refuse.target().map(|p|[[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]]).or(tram_region).or(self.ferries.needed) {
                        stream.set_rider_support(Some(bounds));
                    } else if let Some(bounds) = self.boats.needed {
                        stream.set_boat_support(bounds);
                    } else {
                        stream.set_rider_support(self.boats.approach_region());
                    }
                    let update_result = {
                    #[cfg(feature="rapier-physics")]
                    let consumer_stamp=self.physics.r2_contacts_stamp().ok().filter(|(epoch,_)|*epoch==u64::from(self.scene_epoch));
                    #[cfg(feature="rapier-physics")]
                    let consumer_plan=&self.r2_ridden_plan.membership();
                    #[cfg(feature="rapier-physics")]
                    let consumer_regions=self.city_traffic.iter().filter(|_|self.options.rapier_r2).flat_map(|t|
                        t.agents().iter().filter(move |a|!t.actor_held(a.vehicle().id())&&consumer_plan(a.vehicle().id())
                            &&a.vehicle().car.external_motion.is_some_and(|m|Some((m.owner,m.sequence))==consumer_stamp))
                        .map(|a|crate::native_physics::actors::legacy_car_consumer_region(&a.vehicle().car)
                            .map_err(|e|anyhow::anyhow!("actual retained Traffic consumer footprint: {e:?}"))));
                    #[cfg(not(feature="rapier-physics"))]
                    let consumer_regions=std::iter::empty();
                    // An R2-relevant pedestrian can be outside camera demand.
                    // Keep the exact pedestrian floor alongside all car queries.
                    #[cfg(feature="rapier-physics")]
                    let consumer_regions = consumer_regions.chain(
                        self.r2_prefix.filter(|p| p.epoch == self.scene_epoch)
                            .and_then(|p| p.person_floor)
                            .map(|(_, point)| Ok(Some(native_crowd::support_bounds(point))))
                    );
                    // A car search extends 52m on each side. The ordinary
                    // passenger target only requests 24m and is speculative.
                    let consumer_regions=consumer_regions.chain(self.missions.iter()
                        .map(|m|m.car_placement_bounds().map_err(anyhow::Error::from)))
                        .chain(self.shared_bikes.iter().map(|book| Ok(book.stock_support())));
                    if let Some(point)=self.car_areas.take_place_query() {
                        stream.request_country_place(u64::from(self.scene_epoch),point);
                    }
                    if self.options.test_startup_publications.is_some() || self.replay_epoch==Some(self.scene_epoch) {
                        stream.replay_demand();
                    }
                    stream.update_with_physics(
                        &mut self.game,
                        StreamView {
                            eye,
                            overhead_load,
                            precipitation_origin,
                            photo_target,
                            precredit_pages:Some(&self.fire.precredit_pages),
                            support_target:self.player_air.demand().or(self.police.sight_target).or_else(||self.police.owner.as_ref().and_then(|p|p.response_demand())).or_else(||self.police.owner.as_ref().and_then(|p|p.air()).and_then(|a|a.demand())).or_else(||self.refuse.target()).or_else(||self.medical.source_target()).or_else(||self.fire.source_target()),
                            activity_target: self.missions.as_ref().and_then(|m|m.demand()),
                            load_target: self
                                .pending_restore
                                .as_ref()
                                .filter(|_| self.menu_loading)
                                .map(|r| (r.target,150.))
                                .or_else(||self.police.demand().or_else(||self.hospital.arrival.as_ref().map(|a|a.target))
                                    .map(|target|(target,native_restore_readiness::TELEPORT_RADIUS))),
                        },
                        self.city_traffic
                            .iter()
                            // During a held Contacts prefix, draw poses still
                            // describe the previous frame. Support follows the
                            // actual bodies which Population must finish.
                            .flat_map(|t| t.agents().iter().map(|a| a.vehicle()))
                            .chain(self.city_motion.iter().flat_map(|(m, _)|
                                m.loose().iter().map(|a| a.vehicle())))
                            .filter(|v| Some(v.id()) != self.player_vehicle.city_id())
                            .map(|v| {
                                let c = &v.car;
                                ([c.x, c.y], [c.x + c.vx * 3., c.y + c.vy * 3.])
                            })
                            .chain(
                                self.city_crowd
                                    .iter()
                                    .flat_map(|c| c.poses())
                                    .map(|p| ([p.x, p.y], [p.x, p.y])),
                            )
                            .chain(
                                self.city_crowd
                                    .iter()
                                    .filter_map(|c| c.pending())
                                    .map(|p| ([p.x, p.y], [p.x, p.y])),
                            )
                            .chain(self.parking.live.iter().filter(|_|self.scene_stop.holds_picture()).flat_map(|r|r.stopped_interests()))
                            .chain(self.medical.owner.iter().flat_map(|m|m.rigs()).map(|r|{let c=&r.vehicle.car;([c.x,c.y],[c.x+c.vx*3.,c.y+c.vy*3.])}))
                            .chain(self.medical.owner.iter().flat_map(|m|m.crew()).map(|p|(p.policy.point,p.policy.point)))
                            .chain(self.fire.owner.iter().flat_map(|m|m.rigs()).map(|r|{let c=&r.vehicle.car;([c.x,c.y],[c.x+c.vx*3.,c.y+c.vy*3.])}))
                            .chain(self.fire.owner.iter().flat_map(|m|m.crew()).map(|p|(p.policy.point,p.policy.point)))
                            .chain(self.taxi.interests(self.city_traffic.as_ref()))
                            .chain(self.tram_service.interests())
                            .chain(self.bus_service.interests()).chain(self.funicular.interests()).chain(self.ferries.interests()).chain(self.boats.interests())
                            .chain(self.startup_stock.iter().flat_map(|s|[s.position(),s.needed_position()]).flatten().map(|p|(p,p)))
                            .chain(self.player_vehicle.parked().map(|p| {
                                let c = &p.car;
                                ([c.x, c.y], [c.x + c.vx * 3., c.y + c.vy * 3.])
                            })),
                        play_options,
                        &mut gpu.renderer,
                        &self.runtime,
                        &self.proxy,
                        Some(&mut self.physics),
                        source_continuation,
                        consumer_regions,
                        self.options.scripted.then_some(&mut self.scripted_product_fault),
                    )
                    };
                    if let Err(e) = update_result {
                        if self.recover_observed_device_loss(){return;}
                        self.fail(event_loop, format!("{e:#}"));
                        return;
                    }
                    // Follow the checked same-Source publication before the next
                    // fixed prefix or semantic onDrop can inspect these homes.
                    if let Err(error)=self.parking.follow_published(stream){self.fail(event_loop,format!("parking published Source transfer: {error:#}"));return;}
                }
                drop(world_phase);
                let close_phase=stream_phase("stream_close");
                let close_eye=self.camera.map(|c|self.model_eye(c));
                let close_quality=self.model_quality();
                let close_active=self.game.view!=sop_core::play::View::Overhead || self.render_models();
                if let(Some(stream),Some(gpu),Some(eye))=(&mut self.streaming,&mut self.gpu,close_eye){let walker=(!self.game.driving&&self.game.boarding.play.is_none()&&self.game.walker_support.level.unwrap_or(0)==0&&self.game.walker.flight.is_none()&&!self.tram_service.active()&&!self.bus_service.active()&&!self.taxi.riding()&&!(self.funicular.active()||self.ferries.active()||self.boats.active())&&!self.metro_trip.active()&&!self.player_air.active()).then_some([self.game.walker.x,self.game.walker.y]);if let Err(error)=stream.update_close(u64::from(self.scene_epoch),eye,close_quality,close_active,walker,&mut self.physics,&mut gpu.renderer,&self.runtime,&self.proxy){self.fail(event_loop,format!("complete close facade publication: {error:#}"));return;}}
                drop(close_phase);
                let graphics_phase=stream_phase("stream_quality");
                self.poll_manual_quality();
                self.finish_graphics_shortcut();
                self.poll_ground_spacing();
                self.poll_shadow_edit();
                self.poll_view_distance();
                self.poll_car_probe();
                drop(graphics_phase);
                sample.stream_install_ms = elapsed(stream_clock);
                if let Some(m)=&mut measure {m.installed();}
                self.maybe_prepare_restore();
                self.start_screen_frame();
                if let Err(e) = self.apply_launch_situation() {
                    self.fail(event_loop, format!("launch situation: {e:#}"));
                    return;
                }
                self.launch_mission();
                self.maybe_prepare_hospital();
                let sim_at = Instant::now();
                let sim_clock = self.profiler.clock();
                if !self.options.scripted && self.options.rapier_r1 {
                    if let Some(epoch) = self.exit_after_source
                        && (epoch != self.scene_epoch || self.fixed_frame_held()) {
                        self.cancel_source_exit();
                    }
                    if let Err(e)=self.advance_r1_frame(dt){self.fail(event_loop,format!("R1 fixed step: {e:#}"));return;}
                    self.release_manual_save();
                    if let Some(epoch) = self.exit_after_source && !self.retained_r2_frame() && self.metro_trip.arrival.is_none() {
                        if epoch != self.scene_epoch {
                            self.cancel_source_exit();
                        } else {
                            tracing::info!(epoch, elapsed=self.game.elapsed, "exit released retained Source frame");
                            self.exit_after_source = None;
                            self.request_exit(event_loop);
                        }
                    }
                } else if !self.options.scripted
                    && !self.suspended
                    && !self.occluded
                    && self
                        .streaming
                        .as_ref()
                        .is_none_or(|s| s.can_tick_with_options(&self.game, self.play_options()))
                    && self.mvp.is_some()
                    && let Err(e) = self.tick_game(dt)
                {
                    self.fail(event_loop, format!("native player step: {e:#}"));
                    return;
                }
                sample.simulation_ms = elapsed(sim_clock);
                self.maybe_autosave();
                let extract_clock = self.profiler.clock();
                if self.mvp.is_some() {
                    self.refresh(if self.options.scripted {
                        0.
                    } else {
                        dt.min(0.05)
                    });
                }
                sample.extraction_ms = elapsed(extract_clock);
                let audio_clock = self.profiler.clock();
                if !self.options.scripted {
                    self.update_audio_frame(dt.min(0.05));
                } else {
                    self.sync_audio_state();
                    // A paused scripted settings panel can replace the radio
                    // repeatedly without a Step. Retire completed generations
                    // and deliver real media notices just as on a paused live
                    // redraw, without advancing the simulation or audio clock.
                    self.poll_radio_media();
                }
                sample.audio_ms = elapsed(audio_clock);
                let paint_clock = self.profiler.clock();
                let Some(window) = self.window.clone() else {
                    return;
                };
                let size = window.inner_size();
                if self.suspended
                    || self.occluded
                    || window.is_minimized() == Some(true)
                    || size.width == 0
                    || size.height == 0
                {
                    return;
                }
                // Early redraws can precede asynchronous map/model/light input
                // preparation. No source packet is required before GPU readiness.
                if self.gpu.is_none() || self.camera.is_none() || (!self.presentation_frame_ready&&!self.manual_quality_canvas_current()) {
                    if self.camera.is_some() && self.mvp.is_some() && let Some(timing)=timing_frame.take() {
                        timing.preparing();
                    }
                    return;
                }
                // Poll BEFORE this pending gate. A skipped draw submits no old
                // buffer with the latest CPU count; simulation stays unchanged.
                let poses = &self.gpu.as_ref().unwrap().renderer;
                let mut pose_loan = None;
                self.pose_credit_wait = false;
                let pose_ready = {
                    let _phase = stream_phase("pose_poll");
                    poses.poll_source_simple_people()
                };
                match pose_ready {
                    Ok(true)=>{},
                    Ok(false) if !self.options.scripted && (poses.resident_pose_slot_free() || {
                        pose_loan = self.streaming.as_ref().and_then(|stream| poses.source_pose_loan(&stream.cache));
                        pose_loan.is_some()
                    }) => {let _phase = stream_phase("pose_overlap");},
                    Ok(false)=>{
                        self.pose_credit_wait = !self.options.scripted && !poses.pose_staging_full();
                        let _phase = stream_phase(if self.pose_credit_wait { "pose_credit_wait" } else { "pose_pending" });
                        if let Some(timing)=timing_frame.take(){timing.preparing();}
                        if self.source_queue_needs_redraw(){window.request_redraw();}
                        event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(8)));
                        return;
                    },Err(error)=>{self.fail(event_loop,format!("Source simple Queue: {error:#}"));return;}
                }
                sample.pose_poll_ms = elapsed(paint_clock);
                if let Some(m)=&mut measure {m.render();}
                let mut picture_phase = self.profiler.clock();
                let photo_life_size=self.render_life_size();
                if !self.manual_quality_pending(){
                let dimensions = self
                    .gpu
                    .as_ref()
                    .map(|g| (g.config.width, g.config.height))
                    .expect("checked GPU");
                let photo_detail=self.render_models();
                let model_reach=self.model_quality().car_reach as f32;
                let ground = self.mvp.as_ref().map(|m| GroundView::new(&m.world, self.streaming.as_ref()));
                let _paint_city=stream_phase("paint_city");
                let city_held=match self.population_picture_held(){Ok(held)=>held,Err(error)=>{self.fail(event_loop,format!("city accepted picture: {error:#}"));return;}};
                let peers=self.street_lamps.peer_view(self.scene_epoch,self.source_cutaway_picture().cut_option());
                if let Err(error) = Self::update_city_view(
                    self.gpu.as_deref_mut(),
                    self.city_traffic.as_ref(),
                    self.city_motion.as_ref().map(|(_, b)| b),
                    self.parking.live.as_deref(),
                    &mut self.near_instances,
                    &mut self.traffic_driver_roles,
                    CityView {
                        held:city_held, peers,
                        entry:self.traffic_take.pending.as_deref_mut().filter(|_| self.game.boarding.entry_driver && !self.game.driving),
                        areas: &mut self.car_areas,
                        ground: ground.as_ref(),
                        cockpit: self.cockpit.map(|c| c.body),
                        weather: self.progress.weather.conditions(),
                        player: self.controlled_view.packet(),
                        camera: self.camera,
                        width: dimensions.0,
                        height: dimensions.1,
                        street: photo_detail,
                        car_reach: model_reach,
                        lamps_on: self
                            .lighting_state
                            .map_or(self.progress.clock.night(), |s| s.dark > 0.005),
                    },
                ) {
                    if error.downcast_ref::<sop_render::city_cars::capacity::NearCapacity>().is_some(){self.parking.wait=Some("actual selected near car picture capacity");self.presentation_frame_ready=false;if let Some(timing)=timing_frame.take(){timing.preparing();}return;}
                    self.fail(event_loop, format!("city render extraction: {error:#}"));
                    return;
                }
                drop(_paint_city);
                sample.city_picture_ms = elapsed(picture_phase);
                picture_phase = self.profiler.clock();
                let _paint_people=stream_phase("paint_people");
                if let Err(error) = Self::render_city_people(
                    self.gpu.as_deref_mut(),
                    self.crowd_visuals.as_ref(),
                    self.cycle_visuals.as_mut(),
                    self.people_visuals.as_ref(),self.police.inspector.as_ref(),
                    self.mvp.as_deref(),
                    self.cycle_error.as_deref(),
                    self.foreground_bodies.as_ref(),
                    photo_detail, photo_life_size,
                    self.lighting_state
                        .map_or(self.progress.clock.night(), |s| s.dark > 0.005),
            (&mut self.car_areas,ground.as_ref()),
                ) {
                    self.fail(event_loop, format!("civilian render extraction: {error:#}"));
                    return;
                }
                drop(_paint_people);
                sample.people_picture_ms = elapsed(picture_phase);
                picture_phase = self.profiler.clock();
                let _paint_surfaces=stream_phase("paint_surfaces");
                if let Err(error)=self.refresh_umbrella_picture(){self.fail(event_loop,format!("umbrella render extraction: {error:#}"));return;}
                if let Err(error)=self.refresh_vehicle_light_picture(){self.fail(event_loop,format!("vehicle light extraction: {error:#}"));return;}
                if let Err(error)=self.refresh_car_shade_picture(){self.fail(event_loop,format!("Source under-car picture: {error:#}"));return;}
                // Source streaks.update after the lights as drawn, for this frame's camera.
                self.refresh_streaks();
                if let Err(error)=self.refresh_castle_horizon(){self.fail(event_loop,format!("Source castle picture: {error:#}"));return;}
                if let Err(error)=self.refresh_street_ironwork(){self.fail(event_loop,format!("Source close ironwork picture: {error:#}"));return;}
                if let Err(error)=self.refresh_fallen_fences(){self.fail(event_loop,format!("fallen fence picture: {error:#}"));return;}
                if let Err(error)=self.refresh_street_vegetation(){self.fail(event_loop,format!("street vegetation picture: {error:#}"));return;}
                // Source car environment frame (strips on, street view, wet, snow).
                self.refresh_car_environment();
                sample.surface_picture_ms = elapsed(picture_phase);
                picture_phase = self.profiler.clock();
                }
                if self.manual_quality_pending()&&!self.manual_quality_canvas_current(){return;}
                let packets=stream_phase("paint_packets");
                let source_packet = if self.options.source_lighting&&!self.manual_quality_pending() {
                    let packet = if self.options.source_atmosphere {
                        let gpu = self.gpu.as_ref().expect("checked GPU");
                        gpu.render_extent().and_then(|extent| {
                            lighting::sky_frame_with_surfaces(
                                self.sky_state.as_ref().context("source sky absent")?,
                                self.camera.context("source sky camera absent")?,
                                extent,
                                self.progress.weather.conditions().wet as f32,
                                lighting::paint_input(&self.progress).ok(),
                                native_asphalt_main::input(&self.progress,self.render_detail()).and_then(|i|i.with_visual_time(self.weather.borrow().time)).ok(),
                            )
                        })
                    } else {
                        self.lighting_state
                            .as_ref()
                            .context("source frame absent")
                            .and_then(lighting::frame)
                    };
                    match packet.and_then(|packet|self.cutaway_packet(packet)).map(|packet|packet.with_building_view(self.graphics_settings.ground(),self.graphics_settings.inputs().roofs,self.options.clutter.unwrap_or(self.graphics_settings.inputs().clutter),self.render_models())).and_then(|packet|packet.with_screen_fade(self.police.fade_at(self.launched.elapsed().as_secs_f64()))).and_then(|packet|self.charles_arches_packet(packet)).and_then(|packet|self.charles_statues_packet(packet)).and_then(|packet|self.charles_stone_packet(packet)).and_then(|packet|self.street_lamp_packet(packet)).and_then(|packet|self.land_use_packet(packet)).and_then(|packet|self.road_signs_packet(packet)).and_then(|packet|self.mapped_fence_packet(packet)).and_then(|packet|self.street_vegetation_packet(packet)).and_then(|packet|self.static_tram_packet(packet)).and_then(|packet|self.water_packet(packet)).and_then(|packet|self.weather_packet(packet,self.gpu.as_ref().unwrap().render_extent()?)).and_then(|packet|self.sun_shadow_packet(packet,self.gpu.as_ref().unwrap().render_extent()?)).and_then(|packet|self.post_packet(packet,self.gpu.as_ref().unwrap().render_extent()?)).and_then(|packet|self.mirror_packet(packet,self.gpu.as_ref().unwrap().render_extent()?)).and_then(|packet|self.river_packet(packet,self.gpu.as_ref().unwrap().render_extent()?)) {
                        Ok(packet) => Some(packet.with_overlays(self.photo_overlays()).with_metro_ride(self.metro_trip.trip.is_some()).with_navigation_map(self.navigation_map.active())),
                        Err(error) => {
                            self.fail(event_loop, format!("source frame: {error:#}"));
                            return;
                        }
                    }
                } else {
                    None
                };
                let retained_display=self.graphics_settings.manual_display();
                let (Some(gpu), Some(camera)) = (&mut self.gpu, self.camera) else {
                    return;
                };
                drop(packets);
                sample.packet_ms = elapsed(picture_phase);
                sample.picture_ms = elapsed(paint_clock);
                let acquire_clock = self.profiler.clock();
                let (texture, worker_ms) = match gpu.surface.acquire() {
                    Ok(value) => value,
                    Err(error) => {
                        self.fail(event_loop, format!("surface acquisition: {error:#}"));
                        return;
                    }
                };
                sample.fifo_worker_ms = worker_ms;
                sample.acquire_ms = elapsed(acquire_clock);
                if let Some(r) = &mut redraw { r.acquire_ms = sample.acquire_ms; }
                match texture {
                    wgpu::CurrentSurfaceTexture::Success(frame)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                        let profile =
                            self.profiler.trace.enabled && self.options.diagnostics != "basic";
                        let draw = (|| -> Result<sop_render::diagnostics::DrawStats> {
                            let view = gpu.output_view(&frame.texture)?;
                            if let Some(target) = &gpu.source_target {
                                let output = OutputAttachment {
                                    view: &view,
                                    extent: SourceExtent::new(gpu.config.width, gpu.config.height)?,
                                    format: gpu.output_format()?,
                                };
                                if let Some(held)=retained_display{return gpu.renderer.draw_retained_source_display(target,held,output);}
                                let packet =
                                    source_packet.as_ref().context("source packet absent")?;
                                gpu.renderer.draw_source_frame_staged(
                                    target, output, camera, packet, profile.then_some(self.frames), pose_loan,
                                )
                            } else {
                                Ok(gpu.renderer.draw_frame(
                                    &view,
                                    gpu.depth.as_ref().context("legacy depth absent")?,
                                    camera,
                                    gpu.config.width,
                                    gpu.config.height,
                                    profile.then_some(self.frames),
                                ))
                            }
                        })();
                        sample.draw = match draw {
                            Ok(stats) => stats,
                            Err(error) => {
                                self.fail(event_loop, format!("native frame: {error:#}"));
                                return;
                            }
                        };
                        if source_packet.is_some()&&retained_display.is_none()
                            &&let Some(timing)=timing_frame.take()
                            &&let Some(completion)=timing.submitted(Instant::now()){
                            let feedback=measure.as_mut().and_then(|m|m.submitted(self.generation,completion.identity()));
                            gpu.renderer.queue.on_submitted_work_done(move||{
                                let now=Instant::now();
                                completion.complete(now);
                                if let Some(ack)=feedback {ack.complete(now);}
                            });
                        }
                        let present_clock = self.profiler.clock();
                        gpu.renderer.queue.present(frame);
                        sample.present_ms = elapsed(present_clock);
                        if report_play {self.statistics.milestone(native_statistics::Milestone::Playable);}
                        if let Some(m)=measure.take(){m.finish(&mut self.statistics,self.scene_epoch,self.streaming.as_ref().map_or(0,|s|s.joined()));}
                        if let Err(error) = gpu.surface.presented() {
                            self.fail(event_loop, format!("surface successor: {error:#}"));
                            return;
                        }
                        if self.profiler.trace.enabled {
                            sample.pose_uploads_after_present = gpu.renderer.outstanding_pose_uploads();
                            sample.latest_queue_ack = gpu.auto_metrics.as_ref().and_then(|m| m.latest_ack());
                            sample.scene_epoch = self.scene_epoch;
                            #[cfg(feature="rapier-physics")]
                            {
                                sample.physics_step = self.physics.scripted_sequence();
                                sample.consumer_wait = self.physics.consumer_wait_reason(self.r2_prefix.is_some() || self.city_continuation.is_some());
                            }
                            if self.options.trams || self.options.buses || self.options.funiculars || self.options.ferries {
                                sample.completed_world_steps = Some(self.tram_service.completed_world_steps());
                            }
                            sample.graphics_choice = self.audio_preferences.graphics().choice.as_str();
                            sample.graphics_tier = self.graphics_settings.inputs().tier.as_str();
                            sample.fixed_step_held = self.r2_prefix.is_some() || self.city_continuation.is_some();
                            sample.required_tiles_missing = self.streaming.as_ref().map_or(0, |s| s.cache.counts().required_missing);
                        }
                        sample.cpu_work_ms = sample.driver_ms
                            + sample.stream_install_ms
                            + sample.simulation_ms
                            + sample.extraction_ms
                            + sample.audio_ms
                            + sample.draw.total_cpu_ms
                            + sample.present_ms;
                        sample.size = [gpu.config.width, gpu.config.height];
                        if self.profiler.trace.enabled
                            && let Some(mvp) = &self.mvp
                        {
                            let world = GroundView::new(&mvp.world, self.streaming.as_ref());
                            let (x, y) = if self.game.driving {
                                (self.game.car.x, self.game.car.y)
                            } else {
                                (self.game.walker.x, self.game.walker.y)
                            };
                            sample.position = [x, y];
                            let support = self.game.active_ground(&world);
                            sample.ground = support.height(x, y);
                            sample.ground_valid = sample.ground.is_finite() && !support.solid(x, y);
                            sample.camera_clear = !support.solid(camera.eye[0], -camera.eye[2]);
                        }
                        if self.profiler.trace.enabled {
                            let poll_clock = self.profiler.clock();
                            self.profiler.collect_gpu(gpu.renderer.gpu_samples());
                            self.profiler
                                .collect_source_gpu(gpu.renderer.source_gpu_samples());
                            sample.diagnostics_ms = elapsed(poll_clock);
                            sample.cpu_work_ms += sample.diagnostics_ms;
                        }
                        if let Some(mut work) = redraw.take() {
                            work.record(&mut sample);
                        }
                        self.profiler.frame(sample, sim_at, &gpu.renderer.queue);
                        self.last_redraw = Some(now);
                        self.frames += 1;
                        self.counter_frames += 1;
                    }
                    wgpu::CurrentSurfaceTexture::Outdated => {
                        if self.graphics_settings.defer_resize_for_auto(){return;}
                        if let Err(error) = gpu.resize(size, &self.runtime,self.streaming.as_ref().map(|s|&s.cache),self.window.as_ref().map_or(1.,|w|w.scale_factor())) {
                            self.graphics_settings.refuse(sop_app::settings::Row::Sharpness,&error);
                            tracing::warn!(%error,"outdated resize pending; previous complete Source target retained");
                            return;
                        }
                    }
                    wgpu::CurrentSurfaceTexture::Lost => {
                        self.surface_fault_drains = self.surface_fault_drains.saturating_add(1);
                        let _ = gpu.renderer.device.poll(wgpu::PollType::Wait {
                            submission_index: None,
                            timeout: Some(Duration::from_secs(5)),
                        });
                        if self.recover_observed_device_loss() {
                            return;
                        }
                        self.retire_auto_quality_device();
                        self.generation += 1;
                        if let Some(gpu) = self.gpu.take() { self.retire_car_picture(gpu); }
                        self.initialize();
                        return;
                    }
                    wgpu::CurrentSurfaceTexture::Timeout
                    | wgpu::CurrentSurfaceTexture::Occluded => return,
                    wgpu::CurrentSurfaceTexture::Validation => {
                        // Device destruction invalidates the surface before its
                        // loss callback is delivered if prior work is pending.
                        // Drain only this fault path, with a finite timeout;
                        // without an actual loss observation validation stays fatal.
                        self.surface_fault_drains = self.surface_fault_drains.saturating_add(1);
                        let drained = gpu.renderer.device.poll(wgpu::PollType::Wait {
                            submission_index: None,
                            timeout: Some(Duration::from_secs(5)),
                        });
                        if self.recover_observed_device_loss() {
                            return;
                        }
                        self.fail(event_loop, format!("surface validation error without observed device loss after bounded drain: {drained:?}"));
                        return;
                    }
                }
                if self.counter.elapsed() >= Duration::from_secs(1) {
                    let fps = self.counter_frames as f64 / self.counter.elapsed().as_secs_f64();
                    window.set_title(&format!(
                        "Streets of Prague | {} | {:.0} km/h | {:.0} fps | {} triangles",
                        if self.game.driving {
                            "Physical driving"
                        } else {
                            "Walking"
                        },
                        self.game.car.speed() * 3.6,
                        fps,
                        gpu.renderer.world_triangles()
                    ));
                    tracing::info!(
                        frames = self.frames,
                        fps,
                        triangles = gpu.renderer.world_triangles(),
                        "frame counters"
                    );
                    self.counter = Instant::now();
                    self.counter_frames = 0;
                }
                let done = if self.benchmark.is_some() {
                    self.started
                        .is_some_and(|s| s.elapsed().as_secs_f64() >= self.options.seconds)
                } else if self.options.lifecycle_smoke {
                    self.smoke_step >= 5
                } else {
                    self.options.frames > 0 && self.frames >= self.options.frames
                };
                if done && self.benchmark.is_some() && self.options.capture.is_none() {
                    event_loop.exit();
                }
                if !self.capture_done
                    && (done
                        || (self.options.capture.is_some()
                            && self.options.frames == 0
                            && self.benchmark.is_none()
                            && !self.options.lifecycle_smoke))
                {
                    if let Some(path) = self.options.capture.clone()
                        && let Err(e) = self.capture(&path)
                    {
                        self.fail(event_loop, format!("{e:#}"));
                        return;
                    }
                    self.capture_done = true;
                    if done {
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }
    fn device_event(&mut self,_:&ActiveEventLoop,_:winit::event::DeviceId,event:winit::event::DeviceEvent){
        if let winit::event::DeviceEvent::MouseMotion{delta}=event {self.relative_look(delta);}
    }
    fn exiting(&mut self,_:&ActiveEventLoop){
        self.statistics.collect(&mut self.progress.wallet);
        self.statistics.milestone(native_statistics::Milestone::Left);
        self.statistics.finish(&self.runtime);
        // A rejected final write returns to the same live city.
        self.shared_bikes_cancel.store(true,std::sync::atomic::Ordering::Release);
        if let Some(stream) = &mut self.streaming { stream.cancel_navigation(); }
        self.release_look();
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(windows)]
        self.uia_settings(event_loop);
        self.statistics.retry_pending(&self.runtime);
        #[cfg(windows)]
        if self.live_status.take_settings_change() {
            self.reduced_motion.refresh(&self.runtime);
        }
        #[cfg(not(windows))]
        self.reduced_motion.poll(&self.runtime);
        self.check_look();
        self.idle_cursor();
        self.flush_hidden_save();
        self.latch_scripted_product_error();
        if self.failure.is_some() { event_loop.exit(); return; }
        let startup_pending = self.startup_pending();
        if let Some(stream) = &mut self.streaming {
            if self.exit_requested || self.suspended || self.occluded
                || streaming::replacing_live_scene(self.menu_loading, startup_pending) {
                stream.release_donors();
            } else if !startup_pending {
                stream.handoff_donors(Instant::now());
            }
        }
        // No regular redraw is requested until gpu.is_some(). Adapter and
        // worker events still reach this boundary. Refill the same CPU job
        // window after those events without polling or advancing the game.
        if self.generation==0 && self.initializing && self.gpu.is_none() && !self.exit_requested
            && !self.suspended && !self.menu_loading && self.startup_pending()
            && let Some(stream)=&mut self.streaming
            && let Err(e)=stream.pump_cold_view(&self.game,&self.physics,&self.runtime,&self.proxy){
            self.fail(event_loop,format!("cold World preparation: {e:#}"));return;
        }
        if self.options.lifecycle_smoke
            && let Some(start) = self.started
        {
            let elapsed = start.elapsed().as_millis();
            match self.smoke_step {
                0 if elapsed > 500 => {
                    if let Some(w) = &self.window {
                        let _ = w.request_inner_size(PhysicalSize::new(960, 540));
                    }
                    self.smoke_step = 1;
                }
                1 if elapsed > 1000 => {
                    if let Some(w) = &self.window {
                        w.set_minimized(true);
                    }
                    self.smoke_step = 2;
                    tracing::info!("smoke: minimized");
                }
                2 if elapsed > 1500 => {
                    if let Some(w) = &self.window {
                        w.set_minimized(false);
                    }
                    self.smoke_step = 3;
                    tracing::info!("smoke: restored");
                }
                3 if elapsed > 2000 => {
                    self.suspended(event_loop);
                    self.smoke_step = 4;
                }
                4 if elapsed > 2200 => {
                    self.resumed(event_loop);
                    self.smoke_step = 5;
                }
                _ => {}
            }
        }
        // Keep the existing event-loop wake alive through an actual Queue ACK,
        // including paused/minimized windows with no further input events.
        if let Some(gpu)=&self.gpu&& !gpu.renderer.source_simple_queue_ready(){
            match gpu.renderer.poll_source_simple_people(){
                // The next interactive draw may use the other staging
                // allowance. Capture, lifecycle holds and scripted checks
                // still pump the ACK without submitting additional writes.
                Ok(false) if !self.options.scripted && self.presentation_frame_ready
                    && !self.suspended && !self.occluded && !self.exit_requested
                    && !self.pose_credit_wait && !gpu.renderer.pose_staging_full()
                    && self.window.as_ref().is_some_and(|w| w.is_minimized()!=Some(true)
                        && w.inner_size().width>0 && w.inner_size().height>0) => {},
                Ok(false) => {
                    let delay = if self.options.scripted { 8 } else { 1 };
                    event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(delay)));
                    if self.source_queue_needs_redraw() && let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return;
                }
                Ok(true)=>{},Err(error)=>{self.fail(event_loop,format!("Source simple Queue poll: {error:#}"));return;}
            }
        }
        if self.wait_replay_draw(event_loop) { return; }
        // Use the same native size/minimize observation for rendering,
        // autosave, input and sound. Some desktops deliver no occlusion
        // event when minimizing, or restore size before focus returns.
        if self.gpu.is_some() {
            self.observe_visibility();
        }
        let rendering = !self.visibility.hidden() && self.gpu.is_some() && self.window.is_some();
        if rendering {
            // Before the first actor exists no swapchain present can pace
            // this wait. Pump uploads and readiness regularly, but let tile
            // workers run between polls. Explicit event redraws still win.
            if !self.options.scripted && self.startup_pending()
                && !self.held_start_preview() && !self.presentation_frame_ready
                && !self.retained_r2_frame() && !self.exit_requested
            {
                let due = self.last_frame + Duration::from_millis(4);
                if Instant::now() < due {
                    event_loop.set_control_flow(ControlFlow::WaitUntil(due));
                    return;
                }
            }
            if let Some((target,count,busy)) = self.replay_boundary()
                && (busy || count == target)
                && self.replay_start.is_some_and(|at|at.elapsed() <= Duration::from_secs(150)) {
                event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(8)));
                return;
            }
            if let Some(hz) = self.options.test_render_hz {
                // Optional detail work must not turn a scripted presentation
                // limit into FIFO rendering. Actual required pages/lifecycle
                // retain the fast pump; explicit preparation redraws and the
                // Source simple Queue ACK poll above remain independent.
                let settled = native_scripted_batch::presentation_settled(
                    self.started.is_some(),
                    self.initializing || self.menu_loading || self.startup_pending()
                        // A retained real fixed credit still needs required
                        // preparation even after the menu/Cache gates clear.
                        || self.r2_prefix.is_some() || self.city_continuation.is_some()
                        // The resident page can still be drawable while its
                        // mandatory successor needs actual per-frame uploads.
                        || self.streaming.as_ref().is_some_and(|s| s.required_upload_pending()),
                    self.streaming.as_ref().map_or(0, |s| s.cache.counts().required_missing),
                );
                if settled {
                    let period = Duration::from_secs_f64(1. / hz);
                    let due = self.last_redraw.map_or(Instant::now(), |at| at + period);
                    let now = Instant::now();
                    if now >= due {
                        self.window.as_ref().unwrap().request_redraw();
                    }
                    event_loop.set_control_flow(ControlFlow::WaitUntil(if due > now {
                        due
                    } else {
                        now + period
                    }));
                    return;
                }
            }
            self.window.as_ref().unwrap().request_redraw();
            // FIFO presentation paces rendering; an extra timer would add latency.
            event_loop.set_control_flow(ControlFlow::Poll);
        } else if self.loading_page.is_some() && self.generation==0 && !self.suspended && !self.exit_requested {
            self.tick_loading();
            if let Some(load)=&self.loading_page {event_loop.set_control_flow(ControlFlow::WaitUntil(load.next));}
        } else if self.options.lifecycle_smoke {
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + Duration::from_millis(16),
            ));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}
// App construction contains large fixed owner records. Finish and unwind that
// frame before entering callbacks on Windows' actual 1 MiB main-thread stack.
fn native_cpu_spans_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("SOP_NATIVE_CPU_SPANS").is_some_and(|v|v=="1"))
}
fn native_cpu_phase(phase: &'static str) -> Option<tracing::span::EnteredSpan> {
    native_cpu_spans_enabled().then(||tracing::info_span!("native_cpu_phase",phase).entered())
}
#[inline(never)]
fn prepare_app() -> Result<Option<(EventLoop<Event>, Box<App>)>> {
    tracing_subscriber::fmt()
        .json()
        .with_span_events(if native_cpu_spans_enabled(){tracing_subscriber::fmt::format::FmtSpan::CLOSE}else{tracing_subscriber::fmt::format::FmtSpan::NONE})
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "sop_native=info,sop_app=info,sop_render=info,sop_physics::standing=warn,wgpu_core=warn,wgpu_hal=warn".into()
            }),
        )
        .init();
    let mut options = Options::parse();
    if options.scripted {
        tracing::debug!(target: "sop_physics::wall_contact",
            "controlled lateral contact tracing enabled");
    }
    options.situation.shot=native_start_location::Shot::parse(&options.camera)
        .map_err(anyhow::Error::msg)?;
    anyhow::ensure!(options.situation.shot.is_none() || options.stream,"a geographic camera requires --stream");
    options.resolve_road_physics(cfg!(feature="rapier-physics"))?;
    anyhow::ensure!(!options.player_helicopters || options.rapier_r2 && options.stream, "--player-helicopters requires the streamed Rapier R2 foundation");
    sop_core::crowd::population::Settings::new(options.crowd_factor.unwrap_or(1.),options.crowd_room)?;
    native_physics_main::validate_request(options.rapier_r1)?;
    if options.source_atmosphere {
        options.source_lighting = true;
    }
    anyhow::ensure!(
        !options.stream || (!options.foundation && options.benchmark.is_none()),
        "--stream is separate from the foundation and Stage 3 benchmark baseline"
    );
    options.validate_resume()?;
    native_scripted_batch::budget(options.test_step_budget_ms,options.scripted,options.mute).map_err(anyhow::Error::msg)?;
    let trace = Arc::new(Trace::new(options.metrics_out.is_some()));
    anyhow::ensure!(
        options
            .test_render_hz
            .is_none_or(|hz| hz.is_finite() && (1. ..=60.).contains(&hz) && options.mute),
        "--test-render-hz requires --scripted --mute and1..60Hz; it is not a performance mode"
    );
    anyhow::ensure!(
        options.diagnostic_stall_ms <= 500
            && (options.diagnostic_stall_ms == 0 || options.benchmark.is_some()),
        "diagnostic stalls require a benchmark and must be <=500 ms"
    );
    anyhow::ensure!(
        options.seconds.is_finite() && options.seconds > 0. && options.seconds <= 3600.,
        "--seconds must be in 0..3600"
    );
    anyhow::ensure!(
        (1..=16).contains(&options.diagnostic_repeat),
        "--diagnostic-repeat must be 1..16"
    );
    anyhow::ensure!(
        options.benchmark.is_none()
            || (!options.scripted && !options.foundation && options.metrics_out.is_some()),
        "--benchmark needs --metrics-out and the ordinary MVP frame loop"
    );
    let (i, j) = options.tile.split_once('_').context("--tile must be i_j")?;
    let (i, j) = (i.parse::<i32>()?, j.parse::<i32>()?);
    anyhow::ensure!(
        (options.at.is_empty() || options.at.len() == 2)
            && options.at.iter().all(|v| v.is_finite())
            && options.heading.is_finite(),
        "--at must contain two finite coordinates: east,north; --heading must be finite"
    );

    let runtime = tokio::runtime::Runtime::new()?;
    let assets=if options.dynamic_countryside {
        let anywhere=options.country_centre()?;
        runtime.block_on(assets::Assets::with_dynamic_country(&options.data,options.countryside_archive.as_deref().context("country archive absent")?,options.countryside_elevation.as_deref(),anywhere))?
    }else{match(&options.countryside_cache,&options.countryside_archive){
        (Some(cache),Some(archive))=>runtime.block_on(assets::Assets::with_country(&options.data,cache,archive))?,
        (None,None)=>assets::Assets::new(&options.data)?,
        _=>anyhow::bail!("country requires prepared cache or dynamic generation and actual archive"),
    }};
    let source_anywhere=sop_world::AssetSource::countryside(&assets).is_some_and(|c|c.recipe().base.area=="anywhere");
    anyhow::ensure!(!source_anywhere||options.resume.is_none(),"Source anywhere does not restore persistent slots");
    if options.inspect {
        let scene = runtime.block_on(sop_app::load_scene(&assets, i, j))?;
        println!(
            "{} {}_{}: {} terrain, {} building triangles; box {:?}",
            scene.index.area,
            i,
            j,
            scene.terrain_triangles,
            scene.building_triangles,
            scene.tile.r#box
        );
        return Ok(None);
    }
    let assets = profiling::TrackedAssets {
        inner: assets,
        trace: trace.clone(),
        kind: "data",
    };
    let event_loop = EventLoop::<Event>::with_user_event().build()?;
    let proxy = event_loop.create_proxy();
    let loader_proxy = proxy.clone();
    if let Some(port) = options.test_port {
        let proxy = proxy.clone();
        runtime.spawn(async move {
            if let Err(error) = test_server::serve(port, proxy.clone()).await {
                let _ = proxy.send_event(Event::Failed(None, format!("test API: {error:#}")));
            }
        });
    }
    let model_assets = profiling::TrackedAssets {
        inner: assets::Assets::new(&options.assets)?,
        trace: trace.clone(),
        kind: "asset",
    };
    let loader_trace = trace.clone();
    let foundation = options.foundation;
    let mute = options.mute;
    let streamed = options.stream;
    let preview = native_bridge_preview::Request {
        roads: options.road_surveys,
        power: !options.nopower && streamed,
        bridges: options.bridgesurfaces && streamed,
        station: options.stationtracks && streamed,
    };
    let capture_physics=options.rapier_r1;
    let prepare_ridden=options.rapier_r2;
    let starter = options.stream && !options.foundation;
    let prepare_crowd = options.crowd || starter;
    let prepare_cycles = options.cycles || starter;
    let prepare_missions = options.crowd;
    let departures_dir = options.departures.clone();
    let stop_sign_cache = options.stop_sign_cache.clone();
    let near_cache = options.near_traffic_cache.clone();
    let source_atmosphere = options.source_atmosphere;
    let facade_cache = options
        .facade_cache
        .as_deref()
        .map(assets::Assets::new)
        .transpose()?;
    if streamed && !mute {
        let samples = profiling::TrackedAssets {
            inner: assets::Assets::new(&options.assets)?,
            trace: trace.clone(),
            kind: "tram_asset",
        };
        let handle = runtime.handle().clone();
        let proxy = proxy.clone();
        let audio_trace = trace.clone();
        runtime.spawn_blocking(move || {
            let begin = Instant::now();
            let result = handle.block_on(native_tram::prepare(&samples));
            audio_trace.span("tram_optional_prepare", begin, None);
            let _ = proxy.send_event(Event::TramReady(result));
        });
    }
    if streamed && !mute {
        let data = profiling::TrackedAssets {
            inner: assets::Assets::new(&options.data)?,
            trace: trace.clone(),
            kind: "ambience_data",
        };
        let samples = profiling::TrackedAssets {
            inner: assets::Assets::new(&options.assets)?,
            trace: trace.clone(),
            kind: "ambience_asset",
        };
        let handle = runtime.handle().clone();
        let proxy = proxy.clone();
        let audio_trace = trace.clone();
        runtime.spawn_blocking(move || {
            let begin = Instant::now();
            let result = handle
                .block_on(native_ambience::prepare(&data, &samples, source_anywhere))
                .map(Box::new);
            audio_trace.span("ambience_optional_prepare", begin, None);
            let _ = proxy.send_event(Event::AmbienceReady(result));
        });
    }
    let police=options.police;let police_r2=options.rapier_r2;
    let ground_work=native_physics_main::source_work_for_mode(capture_physics,police_r2);
    let resume_input = options.resume.clone().zip(options.save_dir.clone());
    let standing_request=if streamed&&options.source_atmosphere{sop_world::standing_trees::Request::Requested}else{sop_world::standing_trees::Request::Unrequested};
    let start = startup_position(&options.at, None).unwrap_or(if source_anywhere{[0.,0.]}else{[2.7,-184.]});
    // Source start screen on ordinary interactive launches; harnesses keep
    // their direct start unless they opt in with --start-screen on.
    let start_screen_wanted = !options.go && native_start_screen::wanted(&options.start_screen, native_start_screen::Launch {
        scripted: options.scripted,
        test_api: options.test_port.is_some(),
        frames: options.frames > 0,
        capture: options.capture.is_some(),
        benchmark: options.benchmark.is_some(),
        metrics: options.metrics_out.is_some(),
        lifecycle: options.lifecycle_smoke,
        foundation: options.foundation,
        resume: options.resume.is_some(),
    }).map_err(anyhow::Error::msg)?;
    // Source main.ts randomStart: one draw per launch from process entropy
    // (never a game stream), only where the start screen can offer places.
    let place_entropy = ((start_screen_wanted || options.go) && streamed && !foundation).then(|| options.test_place_entropy.unwrap_or_else(native_start_place::draw_entropy));
    // Without a link the map loads round this launch's random street, as Source does.
    let random_seed = place_entropy.filter(|_| options.at.is_empty());
    let location = options.location;
    runtime.spawn(async move {
        let result: Result<Event> = async {
            if foundation {
                Ok(Event::Loaded(Arc::new(
                    sop_app::load_scene(&assets, i, j).await?,
                )))
            } else {
                let begin = Instant::now();
                let launch_index = if streamed || resume_input.is_some() || random_seed.is_some() {
                    Some(preview.index(&assets, streamed && capture_physics).await?)
                } else { None };
                let resume = if let Some((slot, root)) = resume_input {
                    let index = launch_index.clone().context("resume index")?;
                    Some(
                        tokio::task::spawn_blocking(move || {
                            saves::restore::Resume::read(&root, &slot, &index).map(|r|r.with_police(police).with_r2_police(police_r2))
                        })
                        .await??,
                    )
                } else {
                    None
                };
                let locations = location.resolve(launch_index.as_deref())?;
                let start = match (&resume, locations.initial(start_screen_wanted), random_seed) {
                    (None, Some(at), _) => at,
                    // The same pure draw the App resolves at LoadedMvp.
                    (None, None, Some(entropy)) => {
                        let index = launch_index.as_ref().context("random launch index")?;
                        native_start_place::random_local(index.bbox_wgs84, entropy)?.map_or(start, |(_, at)| at)
                    }
                    _ => startup_position(&start, resume.as_ref().map(|r| r.target)).unwrap_or(start),
                };
                let (mvp, seed) = if streamed {
                    let (mvp, seed) = native_physics_io::load_seed(
                        launch_index.context("streamed seed index")?,
                        &assets,
                        &model_assets,
                        start,
                        facade_cache.as_ref(),
                        capture_physics,
                        standing_request,if source_atmosphere{sop_world::building_shell::Request::Requested}else{Default::default()},ground_work,
                    )
                    .await?;
                    (mvp, Some(Box::new(seed)))
                } else {
                    (sop_app::mvp::load(&assets, &model_assets).await?, None)
                };
                let terraces = if streamed && source_atmosphere && !mvp.world.index.is_source_anywhere(){
                    native_terraces::load(&assets.inner).await.context("Source terrace catalogue")?
                }else{Default::default()};
                let metro_source = if streamed {
                    Some(native_metro_main::prepare(&assets, mvp.world.index.clone()).await
                        .map_err(|e| format!("{e:#}")))
                } else { None };
                let street_lamp_source=if streamed&&source_atmosphere{Some(async {let raw=if mvp.world.index.is_source_anywhere(){Vec::new()}else{assets.inner.read_bounded("lamps.bin.gz",sop_world::street_lamps::MAX_ENCODED).await?};let lit=match assets.inner.read_bounded("lit.bin.gz",sop_world::street_lamps::lit::MAX_ENCODED).await {Ok(bytes)=>Ok(Some(bytes)),Err(error) if error.chain().any(|cause|cause.downcast_ref::<std::io::Error>().is_some_and(|e|e.kind()==std::io::ErrorKind::NotFound)||cause.downcast_ref::<reqwest::Error>().is_some_and(|e|e.status()==Some(reqwest::StatusCode::NOT_FOUND)))=>Ok(None),Err(error)=>Err(format!("{error:#}"))};native_street_lamps::Loaded::prepare(raw,lit,Arc::clone(&mvp.world.index)).await}.await.map_err(|e|format!("{e:#}")))}else{None};
                let signal_head_source = streamed.then(|| {
                    sop_world::models::signal_heads::PreparedSignalHeads::prepare()
                        .map(Arc::new)
                        .map_err(|error| format!("{error:#}"))
                });
                let bin_source = if seed
                    .as_ref()
                    .is_some_and(|tile| tile.bin_catalogue().is_some())
                {
                    Some(
                        native_bin_assets::prepare(&model_assets)
                            .await
                            .map(Arc::new)
                            .map_err(|error| format!("{error:#}")),
                    )
                } else {
                    None
                };
                let resume=resume.map(|r|r.with_original_paint(&mvp.car_paint)).transpose()?;
                if let Some(resume) = &resume {
                    resume.qualify(&mvp.car_paint)?;
                    anyhow::ensure!(!resume.weather_requires_picture()||source_atmosphere,"saved weather requires actual Source atmosphere profile");
                }
                loader_trace.span("world_models_prepare", begin, None);
                let begin = Instant::now();
                let clips = if mute {
                    Vec::new()
                } else {
                    audio::clips(&model_assets).await?
                };
                loader_trace.span("audio_prepare", begin, None);
                let sky_encoded = if source_atmosphere {
                    let bytes = model_assets.read("cloud-bank.webp").await?;
                    anyhow::ensure!(
                        bytes.len()
                            == sop_render::sky_admission::canonical_version().encoded_bytes(),
                        "canonical sky encoded length differs"
                    );
                    Some(Arc::<[u8]>::from(bytes))
                } else {
                    None
                };
                let civilian_source = if prepare_crowd {
                    Some(native_crowd_view::prepare(&model_assets).await?)
                } else {
                    None
                };
                let cycle_source = if prepare_cycles {
                    Some(native_cycle_view::CycleAssets::prepare_with_ridden(
                        &mvp.avatar,
                        &model_assets.read("figures.glb").await?,
                        prepare_ridden,
                    )?)
                } else {
                    None
                };
                let people_source = if prepare_crowd && !prepare_cycles {
                    Some(native_people_view::Assets::prepare(
                        &mvp.avatar,
                        &model_assets.read("figures.glb").await?,
                    )?)
                } else {
                    None
                };
                let near_source = if let Some(path) = near_cache {
                    Some(
                        native_near_traffic::prepare(&path, &model_assets)
                            .await
                            .map_err(|e| format!("{e:#}")),
                    )
                } else {
                    None
                };
                let departures = if let Some(directory) = departures_dir {
                    Some(
                        native_departures_io::prepare(
                            &directory,
                            stop_sign_cache.as_deref(),
                            &mvp.world.index.area,
                        )
                        .await
                        .map_err(|e| format!("{e:#}")),
                    )
                } else {
                    None
                };
                if streamed && prepare_missions {
                    let sights=sop_world::mission_places::prepare_sights(&mvp.world.index).map_err(|e|format!("{e:#}"));
                    let _=loader_proxy.send_event(Event::MissionSightsReady(sights));
                    let begin = Instant::now();
                    let result: Result<Arc<sop_core::taxi_mission::Places>> = async {
                        let raw = assets.inner.read_bounded("lines.json", 16 * 1024 * 1024).await?;
                        let lines = sop_world::timetables::parse_trams(&raw, Default::default())?;
                        sop_world::mission_places::prepare(&mvp.world.index, &lines)
                    }.await;
                    loader_trace.span("mission_places_prepare", begin, None);
                    let _ = loader_proxy.send_event(Event::MissionPlacesReady(result.map_err(|e|format!("{e:#}"))));
                }
                Ok(Event::LoadedMvp(
                    Arc::new(mvp),
                    locations,
                    clips,
                    seed,
                    resume,
                    sky_encoded,
                    civilian_source,
                    near_source,
                    cycle_source,
                    people_source,
                    departures,
                    bin_source,
                    signal_head_source,
                    terraces,
                    metro_source,
                    street_lamp_source,
                ))
            }
        }
        .await;
        let event = match result {
            Ok(event) => event,
            Err(e) => Event::Failed(None, format!("{e:#}")),
        };
        let _ = loader_proxy.send_event(event);
    });
    let civil_clock = civil_time::PragueClock::new()?;
    let civil_now = if let Some(ms)=options.test_initial_time_ms { civil_clock.at_millis(ms)? } else { civil_clock.now()? };
    let progress =
        options.launch.new_game(civil_now, options.source_atmosphere)?;
    let saves = saves::Session::new(if source_anywhere{None}else{options.save_dir.clone()});
    let mut audio_preferences = native_audio_preferences::Session::load(
        options.save_dir.as_deref(),
        options.mute,
        sop_app::persistence::preferences::LoadContext {
            lang_query: options.lang.as_deref(),
            host_language: &native_locale::display_language(),
            view_flags: sop_app::persistence::preferences::ViewFlags {
                vr: false,
                tps: options.tps,
                fps: options.fps,
            },
        },
    );
    let armed=options.developer_pistol&&audio_preferences.developer_pistol();
    audio_preferences.launch_graphics(options.graphics,options.water);
    let image_quality=sop_render::texture_resolution::ImageQuality::from_half(audio_preferences.graphics().textures_at_start());
    let population_quality=native_population_quality::State::new(audio_preferences.graphics(),options.crowd_factor,options.crowd_room)?;
    let audio_clock = sop_app::sound::SourceContextClock::new(audio_preferences.audio().on);
    tracing::info!(
        at_millis = civil_now.at_millis,
        prague_day = civil_now.time.day,
        prague_seconds = civil_now.time.seconds,
        "native civil clock ready"
    );
    let pad_device = native_gamepad::Device::new(!options.scripted);
    let mut post_state = native_post_main::PostState::from_options(&options.post, &options.motion_blur, &options.ao)?;
    let mist_saved=if options.developer_controls {audio_preferences.mist_controls()}else{None};
    let mist_tune=native_mist_tune::Mist::load(mist_saved.as_deref(),options.mist_mode);
    let driving_tune = if options.developer_controls {
        native_driving_tune::Driving::load(audio_preferences.driving_controls().as_deref())
    } else { Default::default() };
    let picture_tune = if options.developer_controls {
        let (saved, legacy) = audio_preferences.picture_controls();
        native_picture_tune::Picture::load(saved.as_deref(), legacy.as_deref())
    } else {
        native_picture_tune::Picture::default()
    };
    picture_tune.apply_post(&mut post_state);
    let reflection_state = native_mirror_main::ReflectionState::from_option(&options.reflections)?;
    let rapier_r1 = options.rapier_r1;
    let rapier_r2 = options.rapier_r2;
    let street_lamps=native_street_lamps::State::for_profile(options.stream&&options.source_atmosphere)?;
    let lamp_shadows=native_lamp_shadows::State::new(options.stream&&options.source_atmosphere)?;
    let car_areas=if options.stream{native_car_environment_main::CarAreas::deferred()}else{native_car_environment_main::CarAreas::new()?};
    let reduced_motion = native_reduced_motion::Preference::start(&runtime);
    let session_random = options.initial_session_random();
    let mut app = App {
        camera_random: native_crash_camera::CameraRandom::new(options.scripted),
        police:Default::default(),
        player_air:Default::default(),
        charles_arches:Default::default(),
        charles_statues:Default::default(),
        charles_stone:Default::default(),
        medical:Default::default(),
        refuse:Default::default(),
        heavy_roads:Default::default(),
        fire:Default::default(),service_packets:None,
        city_continuation:None,contact_prefix:None,contact_record:None,hatch_picture_credit:None,
        profiler: Profiler::new(trace.clone(), options.diagnostics != "basic"),
        benchmark: options.benchmark.clone().map(benchmark::Benchmark::new),
        last_redraw: None,
        pose_credit_wait: false,
        scripted_queue_poll: Default::default(),
        scripted_pad_clock: Default::default(),
        replay_controls: None,
        replay_start: None,
        replay_epoch: None,
        replay_pump: Default::default(),
        injected_stall: false,
        options,
        runtime,
        display: event_loop.owned_display_handle(),
        proxy,
        window: None,
        live_status: Default::default(),
        scene: None,
        mvp: None,
        streaming: None,
        game: Game::default(),
        input: Controls::default(),
        pad: Default::default(),
        street_touch: Default::default(),
        photo: Default::default(),
        photo_drag: None,
        photo_export: None,
        photo_error: None,
        terraces: Default::default(),
        birds: Default::default(),
        overhead_zoom: Default::default(),
        waiting_view:Default::default(),
        compass: Default::default(),
        overhead_zoom_error: None,
        pointer:Default::default(),
        timetable:Default::default(),
        transit_card:None,
        pad_hints: Default::default(),
        pad_device,
        haptics: Default::default(),
        haptics_receipt: None,
        keyboard_keys: Default::default(),
        input_focused: true,
        progress,
        civil_clock,
        saves,
        exit_requested: false,
        exit_after_source: None,
        manual_after_source: None,
        visibility: native_visibility::Visibility::default(),
        exit_write_started: false,
        exit_previous_pause: false,
        pending_restore: None,
        startup_stock: None,
        source_crowd: Default::default(),
        parking:Default::default(),
        scene_stop:Default::default(),
        cold_startup: None,
        restore_placed: None,
        poses: None,
        keys: std::collections::HashSet::new(),
        last_frame: Instant::now(),
        sound: None,
        radio: None,
        radio_error: None,
        radio_remembered: None,
        audio_events: native_audio::Events::default(),
        horn_gameplay: Default::default(),
        traffic_audio: native_traffic_audio::State::new(),
        contact_audio: native_contact_audio::State::default(),
        ambience: native_ambience::State::new(streamed && !mute),
        tram_audio: native_tram::State::new(streamed && !mute),
        tram_service:Default::default(),
        taxi:Default::default(),
        bus_service:Default::default(),
        traffic_take:Default::default(),
        cycle_take:Default::default(),
        scene_epoch: 1,
        exit_after_frame: None,
        cutaway:Default::default(),
        audio_clock,
        audio_preferences,
        audio_preference_receipt: None,
        audio_settings: Default::default(),
        controls_help: Default::default(),feedback:Default::default(),
        update_notice:Default::default(),
        source_links:Default::default(),
        first_person_settings: Default::default(),
        first_person_receipt: None,
        pistol: native_pistol::Trigger::new(armed),
        #[cfg(feature="rapier-physics")]
        developer_vehicle: 0,
        #[cfg(feature="rapier-physics")]
        launch_drive: None,
        statistics: Default::default(),
        settings_panel: Default::default(),
        start: Default::default(),
        character_ready: None,
        settings_receipt: None,
        settings_motion_blur: None,
        graphics_settings: Default::default(),population_quality,view_distance:Default::default(),probe_request:Default::default(),image_quality,
        reduced_motion,
        eye_motion: None,
        pause_menu: native_pause_menu::Menu::default(),
        weather:std::cell::RefCell::new(native_weather::State::default()),
        live_weather:native_live_weather::State::default(),
        game_hud: Default::default(),
        machine_fares:Default::default(),
        hud_heading: Default::default(),
        ticket_notice: Default::default(),
        saved_games: Default::default(),
        transfer: Default::default(),
        saved_io: None,
        saved_serial: 0,
        menu_loading: false,
        menu_load_serial: 0,
        menu_candidate: None,
        audio_hidden: false,
        audio_start_listener: true,
        audio_pending: None,
        audio_source: None,
        audio_error: None,
        recovery: recovery::Recovery::default(),
        wrecked: 0,
        random: session_random,
        hospital_placing: false,
        hospital: Default::default(),
        hospital_error: None,
        desktop:Default::default(),
        mouse_position: None,
        gpu: None,
        retired_motion: None,
        initializing: false,
        generation: 0,
        last_device_fault: None,
        retired_device_loss: None,
        surface_fault_drains: 0,
        suspended: false,
        occluded: false,
        camera: None,
        driver_impact: Default::default(),
        crash_camera: Default::default(),
        crash_scale: 1.,
        native_follow: native_follow::NativeFollow::new(1).expect("nonzero native camera host"),
        minimap: native_minimap::State::new()?,
        minimap_nearby: sop_world::streaming::NearbyTiles::new(4096)?,
        street: Default::default(),
        minimap_error: None,
        follow_error: None,
        presentation_error: None,
        presentation_frame_ready: false,
        scripted_product_fault: Default::default(),
        player_vehicle: Default::default(),
        carried_bag: Default::default(),
        controlled_appearance: None,
        controlled_view: Default::default(),
        source_hatch:None,
        foreground_bodies: None,
        car_areas,
        original_hatch_pose: None,
        city_ids: None,
        near_traffic_source: None,
        near_traffic_error: None,
        formed_sedan_source: None,
        formed_sedan_error: None,
        formed_coupe_source: None,
        formed_coupe_error: None,
        physics: native_physics_main::State::new_mode(rapier_r1,rapier_r2)?,
        #[cfg(feature="rapier-physics")]
        r2_input: None,
        #[cfg(feature="rapier-physics")]
        r2_prefix: None,
        #[cfg(feature="rapier-physics")]
        r2_people: None,
        #[cfg(feature="rapier-physics")]
        r2_ridden_plan:Default::default(),
        #[cfg(feature="rapier-physics")]
        r2_person_stamp: None,
        bin_source: None,
        bin_source_error: None,
        bin_view_error: None,
        lamp_shadows,street_lamps,street_lamp_source:None,street_lamp_error:None,
        signal_head_source: None,
        metro: None,
        metro_error: None,
        metro_trip: Default::default(),
        lane_assist: Default::default(),
        satnav:Default::default(),
        navigation_map:Default::default(),
        map_search_rate:None,
        navigation_line:Default::default(),
        navigation_line_error:None,
        indicator_glows: false,
        navigation_indicators:Default::default(),
        steer_guide:Default::default(),
        signal_head_source_error: None,
        signal_head_view_error: None,
        signal_head_placement: None,
        signal_head_instances: Vec::with_capacity(sop_render::signal_heads::MAX_HEADS),
        traffic_driver_source: None,
        traffic_driver_error: None,
        near_instances: Vec::new(),
        traffic_driver_roles: Vec::with_capacity(1024),
        city_crowd: None,
        mission_places: None,
        mission_places_error: None,
        mission_sights:None,
        mission_sights_error:None,
        shared_bikes:None,
        shared_bikes_source:None,
        shared_bikes_loading:false,
        shared_bikes_loaded:false,
        shared_bikes_error:None,
        shared_bikes_cancel:Arc::new(std::sync::atomic::AtomicBool::new(false)),
        shared_bikes_budget_attempt:None,
        missions: None,
        frame_edges: Default::default(),
        mission_portraits:Default::default(),
        mission_progress: None,
        mission_unavailable: None,
        mission_updated: false,
        person_contacts: None,
        person_crashes: 0,
        last_person_crash: None,
        camera_shake: 0.,
        camera_jitter: [0.; 2],
        transit_random: Default::default(),
        crowd_visuals: None,avatar_donor_warm:None,
        cycle_visuals: None,
        people_visuals: None,
        cycle_contacts: None,
        cycle_error: None,
        departures: Default::default(),
        stop_placement: Default::default(),
        departures_catalog: None,
        departures_encoded: 0,
        boarding_hint: String::with_capacity(256),
        departures_hud: Vec::with_capacity(8),
        departures_hud_revision: None,
        stop_sign_source: None,
        stop_bank:Default::default(),
        funicular:Default::default(),
        ferries:Default::default(),
        boats:Default::default(),
        stop_waiting:Default::default(),
        city_traffic: None,
        traffic_signals: Default::default(),
        city_motion: None,
        city_nearby: sop_world::streaming::NearbyTiles::new(4096)
            .expect("bounded city nearby tiles"),
        city_waiting_graph: false,
        eye_camera: Default::default(),
        cockpit: None,
        cockpit_refusal: None,
        eye_error: None,
        lighting_state: None,
        visibility_loss: 0.,
        mist_tune,
        driving_tune,
        picture_tune,
        post: post_state,
        reflections: reflection_state,
        river_mirror: Default::default(),
        streak_error: None,
        sky_state: None,
        sky_encoded: None,
        sky_source: None,
        display_source: None,
        facade_atlas_source: None,
        masonry_source: None,
        asphalt_source:None,water_source:None,mapped_fences_source:None,street_vegetation_source:None,ironwork_source:None,castle_source:None,
        pavement_source:None,
        passage_source:None,
        setts_source:None,
        standing_source:None,standing_pixels:None,standing_wood:None,standing_view_error:None,water_banks:std::cell::RefCell::new(native_water_banks::State::default()),
        shop_signs_source: None,
        frames: 0,
        counter: Instant::now(),
        counter_frames: 0,
        started: None,
        smoke_step: 0,
        capture_done: false,
        failure: None,
        launched: trace.start,
        loading_page: None,
        ready_ms: None,
        frame_times: Vec::new(),
    };
    let language = app.audio_preferences.startup_language();
    app.pause_menu.set_language(language);
    app.saved_games.set_language(language);
    app.audio_settings.set_language(language);
    app.first_person_settings.set_language(language);
    app.settings_panel.set_language(language);
    if let Some(on)=app.statistics.configure(app.options.go,app.audio_preferences.statistics_enabled()){
        app.statistics.launched(app.launched);
        app.statistics.observe(&mut app.progress.wallet);
        app.settings_panel.expose_statistics(on);
    }
    if app.options.touch || (app.options.stream && !app.options.scripted && native_street_touch::primary_touch()) {
        app.street_touch.enable();
        app.settings_panel.expose_touch_drive(app.audio_preferences.touch_stick());
    }
    app.transfer.set_language(language);
    // Source initialView: an explicit launch or stored camera choice; otherwise the
    // native TPV default remains (ViewOrigin::SourceDefault / imported VR).
    if let Some(view) = app.audio_preferences.startup_view() {
        app.game.view = view;
        app.game.camera.fresh = true;
    }
    // Source graphics.ts/post.ts read graphics, graphicsCustom, reflections and
    // motionBlur once at start; the owners get them before the device, so
    // initialize() and every GPU recovery prepare what was chosen.
    app.apply_graphics_preferences().context("Source graphics preferences")?;
    // Source savedCharacter() and this launch's `anyone` (never the game stream).
    app.character_launch();
    // Source Place: this launch's random-street draw (decided above, before the
    // loader) and the link (native --at, map metres).
    let link = <[f64; 2]>::try_from(app.options.at.as_slice()).ok();
    app.start.place.launch(place_entropy, link);
    if start_screen_wanted {
        app.open_start_screen().context("start screen")?;
        if streamed && app.options.source_atmosphere && !app.options.scripted {
            app.loading_page=Some(native_loading::Loading::new(app.launched, app.audio_preferences.load_times().as_deref()));
        }
    }
    if app.options.stream && app.options.traffic && app.options.crowd {
        // Only progress/policy exists before LoadedMvp. Its real Streaming
        // graph must fund Source references before the first cold actor, below.
        app.install_mission_seed_prepared(Ok(saves::mission::Seed::fresh()),u64::from(app.scene_epoch),None)
            .context("mission startup")?;
    }
    Ok(Some((event_loop, Box::new(app))))
}
fn main() -> Result<()> {
    #[cfg(not(windows))]
    if let Some(result) = audio::resolver_helper() {
        return result.map_err(Into::into);
    }
    if std::env::args_os().skip(1).any(|s|s=="--version"){println!("Streets of Prague Native {}",native_build_identity::VERSION);return Ok(());}
    if std::env::args_os().skip(1).any(|s|s=="--build-identity"){println!("{}",native_build_identity::json());return Ok(());}
    audio::install_data_dns();
    let Some((event_loop, mut app)) = prepare_app()? else { return Ok(()); };
    event_loop.run_app(app.as_mut())?;
    if let Some(path) = &app.options.metrics_out {
        if let Some(gpu) = &app.gpu {
            let _ = gpu.renderer.device.poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(5)),
            });
            app.profiler.collect_gpu(gpu.renderer.gpu_samples());
            app.profiler
                .collect_source_gpu(gpu.renderer.source_gpu_samples());
            app.profiler.memory(
                "final",
                &gpu.renderer,
                gpu.source_target
                    .as_ref()
                    .map_or(0, ReadySourceTarget::texture_bytes),
            );
        }
        let gpu = app.gpu.as_ref();
        let detailed_avatar = app.detailed_avatar_status();
        let shared_lighting = app.lighting_status();
        let mut metadata = serde_json::json!({"handling":"physical","area":app.mvp.as_ref().map(|m|&m.world.index.area),"data_built":app.mvp.as_ref().map(|m|&m.world.index.built),"tiles":app.mvp.as_ref().map(|m|m.world.tiles.len()),"benchmark":app.options.benchmark,"seconds":app.options.seconds,"diagnostics":app.options.diagnostics,"present":app.options.present,"repeat":app.options.diagnostic_repeat,"ready_ms":app.ready_ms,"adapter":gpu.map(|g|format!("{:?}",g.renderer.adapter.get_info())),"profile":gpu.map(|g|format!("{:?}",g.renderer.capabilities.profile)),"enabled_features":gpu.map(|g|format!("{:?}",g.renderer.capabilities.enabled_features())),"gpu_timing":gpu.map(|g|g.renderer.gpu_status()),"preparation_ms":gpu.map(|g|&g.renderer.preparation_ms),"world_triangles":gpu.map(|g|g.renderer.world_triangles()),"distance":app.benchmark.as_ref().map(|b|b.distance),"game":app.game,"failure":app.failure});
        if let Some(stream) = &app.streaming {
            metadata["streaming"] = serde_json::to_value(stream.cache.counts())?;
            metadata["tile_sound"] = stream.sound_status();
            metadata["wires"] = app.wires_status();
            metadata["bins"] = app.bins_status();
            metadata["benches"] = app.streaming.as_ref().map(|s|s.benches.status()).into();
            metadata["physics"] = app.physics_status();
            metadata["save_transfer"] = app.transfer.status();
        }
        metadata["debug_shaders"] = app.options.debug_shaders.into();
        metadata["instance_flags"] = format!("{:?}",sop_render::native_device_flags(app.options.debug_shaders)).into();
        metadata["benchmark_driver_version"] = benchmark::DRIVER_VERSION.into();
        metadata["detailed_avatar"] = detailed_avatar;
        metadata["shared_lighting"] = shared_lighting;
        metadata["audio_preferences"] = app.audio_preferences_status();
        metadata["tram_audio"] = app.tram_audio.status(app.sound.as_ref());
        metadata["retained_texture_bytes"] =
            gpu.map(|g| g.renderer.retained_texture_bytes()).into();
        metadata["tunnel_texture_gpu_bytes"] = gpu
            .map(|g| g.renderer.retained_tunnel_texture_bytes())
            .into();
        metadata["tunnel_preparation_chain_bytes"] = gpu
            .map(|g| g.renderer.tunnel_preparation_chain_bytes())
            .into();
        metadata["actor_texture_gpu_bytes"] = gpu
            .map(|g| g.renderer.retained_actor_texture_bytes())
            .into();
        if let Some(mvp) = &app.mvp {
            metadata["actor_atlas_cpu_bytes"] =
                (mvp.avatar.retained_atlas_bytes() + mvp.car.retained_atlas_bytes()).into();
        }
        if let Some(poses) = &app.poses {
            metadata["pose_cpu_bytes"] = poses.retained_bytes().into();
        }
        app.profiler.write(path, metadata)?;
    }
    if let Some(error) = app.failure.take() {
        anyhow::bail!(error);
    }
    Ok(())
}

#[cfg(test)]
mod startup_tests {
    use super::{Options, startup_position};
    use clap::Parser;

    #[test]
    fn shader_debug_switch_keeps_the_native_profile() {
        let ordinary = Options::try_parse_from(["sop-native"]).unwrap();
        assert_eq!(ordinary.debug_shaders, cfg!(debug_assertions));
        let explicit = Options::try_parse_from(["sop-native", "--debug-shaders"]).unwrap();
        assert!(explicit.debug_shaders);
        assert_eq!(ordinary.profile, explicit.profile);
        assert!(!ordinary.bridgesurfaces && !ordinary.stationtracks);
        let station = Options::try_parse_from(["sop-native", "--stationtracks"]).unwrap();
        assert!(station.stationtracks && !station.bridgesurfaces);
        let bridge = Options::try_parse_from(["sop-native", "--bridgesurfaces"]).unwrap();
        assert!(bridge.bridgesurfaces && !bridge.stationtracks);
    }

    #[test]
    fn production_state_layout() {
        use std::mem::size_of;
        eprintln!("Native production App={} Event={} Gpu={} physicsState={}",size_of::<super::App>(),size_of::<super::Event>(),size_of::<super::Gpu>(),size_of::<super::native_physics_main::State>());
        #[cfg(feature="rapier-physics")]
        eprintln!("Native production physicsScene={} R2Contact={} propBatch={} npcPropBatch={}",size_of::<super::native_physics::Scene>(),size_of::<Option<super::native_physics::actors::Contact>>(),size_of::<super::native_physics::prop_impacts::Batch>(),size_of::<super::native_physics::npc_prop_impacts::Batch>());
    }

    #[test]
    fn live_population_replay_requires_instrumented_audible_resume() {
        let args = ["sop-native", "--save-dir", "private", "--resume", "auto", "--test-port", "41999",
            "--metrics-out", "live.json", "--profile-population-time-ms", "1797232486000"];
        let opt = Options::try_parse_from(args).unwrap();
        assert_eq!(opt.profile_population_time_ms, Some(1797232486000));
        let civil = crate::civil_time::PragueClock::new().unwrap();
        let night = crate::native_startup_stock_main::parking_night;
        assert!(!night(&civil, opt.profile_population_time_ms, true).unwrap());
        assert!(night(&civil, Some(1797284997146), false).unwrap());
        assert!(night(&civil, None, true).unwrap());
        assert!(!night(&civil, None, false).unwrap());
        assert_eq!(opt.test_initial_time_ms, None);
        for remove in [1, 3, 5, 7] {
            let mut missing = args.to_vec();
            missing.drain(remove..remove+2);
            assert!(Options::try_parse_from(missing).is_err());
        }
        for conflict in ["--scripted", "--mute"] {
            assert!(Options::try_parse_from(args.into_iter().chain([conflict])).is_err());
        }
        assert_eq!(Options::try_parse_from(["sop-native"]).unwrap().profile_population_time_ms, None);
    }
    #[test]
    fn startup_observer_tracks_only_committed_session_consumers() {
        let args = ["sop-native","--scripted","--mute","--test-port","17001",
                    "--test-replay-trace","--trams","--stream","--traffic","--crowd","--cycles",
                    "--source-atmosphere","--near-traffic-cache","cars.bin","--police",
                    "--tram-model-cache","trams.bin","--test-initial-time-ms","1796731200000",
                    "--test-render-hz","60","--test-startup-publications","1024"];
        assert!(Options::try_parse_from(["sop-native","--test-reload-publications","1024"]).is_err());
        let reload = |n| Options::try_parse_from(args.into_iter().chain(["--test-reload-publications",n]));
        assert_eq!(reload("1024").unwrap().test_reload_publications,Some(1024));
        assert!(reload("0").is_err() && reload("4097").is_err());
        assert!(Options::try_parse_from(["sop-native","--test-walk-query-step","164"]).is_err());
        let query = |n| Options::try_parse_from(args.into_iter().chain(["--test-walk-query-step",n]));
        assert_eq!(query("164").unwrap().test_walk_query_step,Some(164));
        assert!(query("0").is_err());
        let initial = Options::try_parse_from(args).unwrap().initial_session_random();
        let mut plain = Options::try_parse_from(["sop-native"]).unwrap().initial_session_random();
        assert_eq!(plain.draw_digest(),None);
        let mut forks = [initial; 2];
        let expected = plain.draw();
        for r in &mut forks { assert_eq!(r.draw(),expected); }
        assert_eq!(forks[0].draw_digest(),forks[1].draw_digest());
        let mut other = initial;
        assert_eq!(other.draw(),expected);
        assert_ne!(other.draw_digest(),forks[0].draw_digest());
        assert_ne!(initial.draw_digest(),forks[0].draw_digest());
        for omitted in ["--test-replay-trace","--scripted","--mute","--trams","--stream"] {
            assert!(Options::try_parse_from(args.into_iter().filter(|a|*a!=omitted)).is_err());
        }
    }

    #[test]
    fn robustness_seed_requires_a_traced_silent_observer() {
        let args = ["sop-native","--scripted","--mute","--test-port","17001",
                    "--test-replay-trace","--test-session-seed","42"];
        let mut rng = Options::try_parse_from(args).unwrap().initial_session_random();
        assert_eq!((rng.state(),rng.draws()), (42,0));
        rng.draw();
        assert_eq!((rng.state(),rng.draws()), (705894,1));
        for omitted in [1,2,3,5] {
            let mut bad = args.to_vec();
            if omitted==3 { bad.remove(4); }
            bad.remove(omitted);
            assert!(Options::try_parse_from(bad).is_err());
        }
        for seed in ["0","2147483647","4294967295"] {
            let mut bad=args;
            bad[7]=seed;
            assert!(Options::try_parse_from(bad).is_err());
        }
        let ordinary = Options::try_parse_from(["sop-native"]).unwrap();
        assert_eq!(ordinary.initial_session_random().state(),11);
    }
    #[test]
    fn silent_scripted_batch_cli_is_explicit_and_bounded(){
        let ordinary=Options::try_parse_from(["sop-native"]).unwrap();assert_eq!(ordinary.test_step_budget_ms,None);
        assert_eq!(ordinary.test_initial_time_ms,None);
        let selected=Options::try_parse_from(["sop-native","--scripted","--mute","--test-step-budget-ms","250"]).unwrap();assert_eq!(selected.test_step_budget_ms,Some(250));
        for args in [vec!["sop-native","--scripted","--test-step-budget-ms","250"],vec!["sop-native","--mute","--test-step-budget-ms","250"],vec!["sop-native","--scripted","--mute","--test-step-budget-ms","251"]]{assert!(Options::try_parse_from(args).is_err());}
        let replay = ["sop-native","--scripted","--mute","--test-port","17001","--test-place-entropy","18446744073709551615"];
        assert_eq!(Options::try_parse_from(replay).unwrap().test_place_entropy, Some(u64::MAX));
        for omitted in [1,2,3] {
            let mut args = replay.to_vec();
            if omitted == 3 { args.remove(4); }
            args.remove(omitted);
            assert!(Options::try_parse_from(args).is_err());
        }
        assert!(Options::try_parse_from(replay.into_iter().chain(["--at=1,2"])).is_err());
        assert_eq!(Options::try_parse_from(["sop-native","--scripted","--mute","--test-initial-time-ms","1796764525000"]).unwrap().test_initial_time_ms,Some(1796764525000));
        for args in [vec!["sop-native","--scripted","--test-initial-time-ms","1796764525000"],vec!["sop-native","--mute","--test-initial-time-ms","1796764525000"]]{assert!(Options::try_parse_from(args).is_err());}
        assert!(Options::try_parse_from(["sop-native","--scripted","--mute","--test-render-hz","5","--test-queue-redraw"]).unwrap().test_queue_redraw);
        for args in [vec!["sop-native","--test-queue-redraw"],vec!["sop-native","--scripted","--mute","--test-queue-redraw"]]{assert!(Options::try_parse_from(args).is_err());}
    }
    #[test]
    fn source_default_uses_r2_before_planning_and_preserves_explicit_qualification(){
        let mut normal=Options::try_parse_from(["sop-native","--stream"]).unwrap();
        assert!(!normal.rapier_r1&&!normal.rapier_r2&&!normal.source_atmosphere);
        assert!(normal.resolve_road_physics(false).unwrap_err().to_string().contains("--features rapier-physics"));
        assert!(!normal.rapier_r1&&!normal.rapier_r2,"refusal must precede any dispatch mutation");
        normal.resolve_road_physics(true).unwrap();normal.validate_resume().unwrap();
        assert!(normal.rapier_r1&&normal.rapier_r2&&!normal.source_atmosphere);
        let mut historical=Options::try_parse_from(["sop-native","--stream","--rapier-r1","--source-atmosphere"]).unwrap();
        historical.resolve_road_physics(true).unwrap();assert!(historical.rapier_r1&&!historical.rapier_r2);
        let mut missing=Options::try_parse_from(["sop-native","--stream","--rapier-r1"]).unwrap();
        assert!(missing.resolve_road_physics(true).is_err());assert!(!missing.rapier_r2);
        assert!(Options::try_parse_from(["sop-native","--stream","--rapier-r2"]).is_err(),"explicit R2 retains its explicit R1 dependency");
        assert!(Options::try_parse_from(["sop-native","--rapier-r1","--source-atmosphere"]).is_err(),"historical R1 still requires a genuine streamed world");
        let mut explicit=Options::try_parse_from(["sop-native","--stream","--rapier-r1","--rapier-r2"]).unwrap();
        explicit.resolve_road_physics(true).unwrap();assert!(explicit.rapier_r1&&explicit.rapier_r2);
        for args in [vec!["sop-native"],vec!["sop-native","--foundation"],vec!["sop-native","--benchmark","walk","--metrics-out","out.json"]]{
            let mut demo=Options::try_parse_from(args).unwrap();demo.resolve_road_physics(false).unwrap();assert!(!demo.rapier_r1&&!demo.rapier_r2);
        }
    }
    #[test]
    fn source_default_keeps_real_service_dependencies_without_explicit_physics_flags(){
        let args=["sop-native","--stream","--traffic","--crowd","--cycles","--source-atmosphere","--near-traffic-cache","cars.bin","--police","--ambulances","--fire-brigade","--refuse","--player-helicopters"];
        let mut normal=Options::try_parse_from(args).unwrap();normal.resolve_road_physics(true).unwrap();normal.validate_resume().unwrap();assert!(normal.rapier_r2);
        assert!(Options::try_parse_from(["sop-native","--stream","--ambulances"]).is_err(),"the real Police/crew/assets dependency remains");
        let mut historical=args.to_vec();historical.push("--rapier-r1");
        assert!(Options::try_parse_from(historical).unwrap().resolve_road_physics(true).is_err(),"R1 cannot silently claim complete R2 services");
    }
    #[test]
    fn local_police_and_bus_rapier_requires_complete_r2_consumers(){
        let args=["sop-native","--stream","--traffic","--crowd","--cycles","--source-atmosphere","--near-traffic-cache","cars.bin","--police","--departures","data","--bus-model-cache","buses.bin","--buses","--rapier-r1"];
        assert!(Options::try_parse_from(args).unwrap().validate_resume().is_err());
        let mut complete=args.to_vec();complete.push("--rapier-r2");
        assert!(Options::try_parse_from(complete.clone()).unwrap().validate_resume().is_ok());
        let mut missing_bank=complete.clone();missing_bank.push("--trams");
        assert!(Options::try_parse_from(missing_bank).is_err(),"the complete scheduled Tram model bank remains required");
        let mut missing_service=complete.clone();missing_service.extend(["--tram-model-cache","trams.bin"]);
        assert!(Options::try_parse_from(missing_service).is_err(),"a model cache alone cannot activate the Tram service");
        complete.extend(["--trams","--tram-model-cache","trams.bin"]);
        // The complete five-kind/full-route bank is loaded and authenticated by
        // NativeTram's actual prepared-service worker. Parsing a filename does
        // not qualify its contents, but all real consumer flags now exist.
        assert!(Options::try_parse_from(complete).unwrap().validate_resume().is_ok());
    }

    #[test]
    fn actual_saved_foot_seed_requires_neighbor_for_provisional_hatch_but_never_invents_pose() {
        use sop_core::{play::Ground, presentation::ExtractError};
        use sop_world::{AssetSource, MapIndex, streaming::{Coverage, TileId}, tile_job::TileBytes};
        use std::{path::PathBuf, sync::Arc, task::{Context, Poll, Waker}};
        struct Files(PathBuf);
        impl AssetSource for Files {
            async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
            async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
        }
        fn ready<F:std::future::Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,_=>panic!("local files")}}
        // Exact fresh-child location from failed genuine14ed rider receipt
        // 1796226123803-15168. This is the pre-restore provisional storage,
        // not an authored original-car placement or a synthetic saved actor.
        let at=[-4191.300302264855,2175.1526944033358];
        let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let coverage=Coverage::new(&index);assert_eq!(coverage.at(at),Some(TileId(52,60)));
        let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let tile=ready(TileBytes::fetch(&files,&index,TileId(52,60))).unwrap().build_with_sources(index.clone(),Some(sources)).unwrap();
        let mut game=sop_core::play::Game::default();game.walker.x=at[0];game.walker.y=at[1];
        game.car=sop_core::driving::Car::new(at[0]-2.,at[1]+5.,game.walker.h);game.paused=true;
        let before=serde_json::to_value(&game).unwrap();
        let ground=super::streaming::PreparedGround::new(&tile.world,None);
        assert!(ground.ready(at[0],at[1])&&ground.ready(game.car.x,game.car.y));
        let corner=[game.car.x+game.car.h.cos()*game.car.dimensions().length/2.,game.car.y+game.car.h.sin()*game.car.dimensions().length/2.];
        assert_eq!(coverage.at(corner),Some(TileId(52,61)));assert!(!ground.ready(corner[0],corner[1]));
        assert!(matches!(sop_core::presentation::car_transform(&game.car,&game.car_support,&ground),Err(ExtractError::Unready)));
        let owner=super::native_player_vehicle::NativePlayerVehicle::default();
        let failed=super::presentation::BodyContext::from_owner(&game,&owner,None,None).unwrap().extract(&ground,false).err().unwrap();
        assert!(format!("{failed:#}").contains("ordinary foreground pose: Unready"));
        assert_eq!(serde_json::to_value(&game).unwrap(),before);
        eprintln!("actual seed={:?}, provisional centre={:?}, missing corner={corner:?}, seed bounds={:?}; centre readiness does not authorize a body pose",TileId(52,60),[game.car.x,game.car.y],tile.world.bounds);
    }

    #[test]
    fn summer_grass_uses_source_query_number_rules() {
        for (value, expected) in [("",1.), ("no",1.), ("Infinity",1.), (" ",0.), ("-2",0.), (".45",0.45), ("2",1.)] {
            let option = format!("--straw={value}");
            assert_eq!(Options::try_parse_from(["sop-native", &option]).unwrap().straw, expected);
        }
    }

    #[test]
    fn daily_country_accepts_one_coordinate_pair_and_rejects_partial_centres() {
        let parse = |value:&str| Options::try_parse_from([
            "sop-native","--stream","--dynamic-countryside","--countryside-archive=protomaps:live",value,
        ]).map_err(anyhow::Error::from).and_then(|options|options.country_centre());
        assert_eq!(parse("--anywhere=-33.92,18.42").unwrap(),Some([-33.92,18.42]));
        assert!(parse("--anywhere=50").is_err());
        assert!(parse("--anywhere=50,14,7").is_err());
        assert!(parse("--anywhere=NaN,14").is_err());
    }

    #[test]
    fn launch_graphics_override_memory_inputs_without_mutating_the_preset(){
        use sop_app::persistence::graphics::{Tier,Choice};
        let options=Options::try_parse_from(["sop-native","--graphics=high","--clutter=off","--water=on"]).unwrap();
        assert_eq!(options.graphics,Some(Choice::High));
        assert_eq!(options.water,Some(true));
        let high=Tier::High.settings();
        assert!(high.clutter);
        assert!(!options.drawn_graphics(&high).clutter);
        assert!(Options::try_parse_from(["sop-native","--graphics=unknown"]).is_err());
    }
    #[test]
    fn streamed_launcher_default_does_not_override_saved_location() {
        let options = Options::try_parse_from([
            "sop-native",
            "--stream",
            "--at=-4191,2248",
            "--save-dir=profile",
            "--resume=auto",
        ])
        .unwrap();
        options.validate_resume().unwrap();
        assert_eq!(startup_position(&options.at, None), Some([-4191., 2248.]));
        assert_eq!(
            startup_position(&options.at, Some([17., -42.])),
            Some([17., -42.])
        );
        assert_eq!(startup_position(&[], None), None);
    }

    #[test]
    fn resume_keeps_diagnostic_and_benchmark_exclusions() {
        let mut options = Options::try_parse_from([
            "sop-native",
            "--at=1,2",
            "--save-dir=profile",
            "--resume=auto",
        ])
        .unwrap();
        assert!(options.validate_resume().is_err());
        options.at.clear();
        options.validate_resume().unwrap();
        options.stream = true;
        options.foundation = true;
        assert!(options.validate_resume().is_err());
        options.foundation = false;
        options.benchmark = Some("walk".into());
        assert!(options.validate_resume().is_err());
    }
}

#[cfg(test)]
mod audio_probe {
    use rodio::Source;
    #[test]
    fn native_pcm_decoder_preserves_rate_and_samples() {
        let samples = [0_i16, 8192, -8192, 0];
        let mut wav = Vec::from(&b"RIFF"[..]);
        wav.extend(44_u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(16000_u32.to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(8_u32.to_le_bytes());
        for sample in samples {
            wav.extend(sample.to_le_bytes());
        }
        let decoder = rodio::Decoder::try_from(std::io::Cursor::new(wav)).unwrap();
        assert_eq!(decoder.channels().get(), 1);
        assert_eq!(decoder.sample_rate().get(), 8000);
        assert_eq!(decoder.collect::<Vec<_>>(), [0.0, 0.25, -0.25, 0.0]);
    }
}
