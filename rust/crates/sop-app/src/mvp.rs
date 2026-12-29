use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sop_core::{driving::Controls, play::View};
use sop_world::{
    AssetSource, HeightGrid, MapIndex, Mesh, TileMetadata,
    bounded::{Tile, World},
    models::{Model, PreparedHatch},
    unpack,
};
use std::sync::Arc;
pub struct Mvp {
    pub world: Arc<World>,
    pub avatar: Model,
    pub car: Model,
    /// Native hatch paint qualified from the canonical base asset and genuinely
    /// applied to the white formed geometry when that prepared path is active.
    pub car_paint: String,
    pub formed_hatch: Option<PreparedHatch>,
    pub tunnel_finishes: Option<[Vec<u8>; 2]>,
    /// Street-level foreground; the simple kit remains resident for overhead.
    pub detailed_avatar: Option<sop_world::models::avatar::PreparedAvatar>,
    pub driver_seats: Option<sop_world::models::avatar::AvatarDriverSeats>,
    /// Shared ordinary traffic geometry, separate from the occupied close car.
    pub traffic_bodies: Option<Arc<sop_world::models::traffic::PreparedTrafficBodies>>,
}
pub async fn load(data: &impl AssetSource, assets: &impl AssetSource) -> Result<Mvp> {
    let index = MapIndex::fetch(data).await?;
    ensure!(
        index.area == "ujezd" && index.tiles.len() <= 25,
        "Stage 2 requires the bounded Újezd map (at most 25 tiles)"
    );
    let mut tiles = Vec::new();
    let mut mesh = Mesh::default();
    let mut terrain_triangles = 0;
    let mut building_triangles = 0;
    for entry in &index.tiles {
        let (i, j) = (i32::try_from(entry[0])?, i32::try_from(entry[1])?);
        let base = format!("tiles/{i}_{j}");
        let suffix = if index.gzip { ".gz" } else { "" };
        let m = TileMetadata::decode(&data.read(&format!("{base}.json")).await?, &index, i, j)
            .with_context(|| base.clone())?;
        let grid = HeightGrid::decode(
            &unpack(&data.read(&format!("{base}.height.bin{suffix}")).await?)?,
            &index.terrain,
            index.reference(),
        )?;
        let corner = [m.r#box[0], m.r#box[1]];
        let terrain = Mesh::terrain_clipped(&grid, m.r#box);
        terrain_triangles += terrain.vertices.len() / 3;
        mesh.vertices.extend(terrain.vertices);
        if let Some(counts) = &m.ipr {
            let ipr = Mesh::ipr(
                &unpack(&data.read(&format!("{base}.ipr.bin{suffix}")).await?)?,
                corner,
                counts,
            )?;
            building_triangles += ipr.vertices.len() / 3;
            mesh.vertices.extend(ipr.vertices);
        }
        tiles.push(Tile { metadata: m, grid });
    }
    let world = World::new(index, tiles, mesh, terrain_triangles, building_triangles)?;
    let mut avatar = Model::decode(&assets.read("figures.glb").await?, true)
        .context("existing walking avatar")?;
    avatar
        .prepare_actions()
        .context("source foreground action bank")?;
    let car_bytes = assets.read("cars.glb").await?;
    let car = Model::decode(&car_bytes, false).context("existing hatchback")?;
    let car_paint = sop_world::models::fallback_hatch_paint(&car_bytes)?;
    tracing::info!(
        tiles = world.tiles.len(),
        terrain_triangles,
        building_triangles,
        surface_triangles = world.surface_triangles,
        avatar_vertices = avatar.vertices.len(),
        car_vertices = car.vertices.len(),
        "native MVP ready"
    );
    Ok(Mvp {
        world: Arc::new(world),
        avatar,
        car,
        car_paint,
        formed_hatch: None,
        tunnel_finishes: None,
        detailed_avatar: None,
        driver_seats: None,
        traffic_bodies: None,
    })
}
/// Start from one tile; independently completed jobs expand residency later.
pub async fn load_streamed<D: AssetSource, A: AssetSource>(
    data: &D,
    assets: &A,
    at: [f64; 2],
) -> Result<(Mvp, sop_world::tile_job::PreparedTile)> {
    load_streamed_with_facades(data, assets, at, None::<&D>).await
}
/// Optional versioned native facade cache; absent or rejected tiles retain coarse IPR.
pub async fn load_streamed_with_facades<D: AssetSource, A: AssetSource, C: AssetSource>(
    data: &D,
    assets: &A,
    at: [f64; 2],
    facades: Option<&C>,
) -> Result<(Mvp, sop_world::tile_job::PreparedTile)> {
    load_streamed_with_facades_and_bins(data, assets, at, facades, false).await
}
/// Native mapped furniture shares this exact index and world preparation.
/// Optional source failures retain their diagnostic without blocking coarse ground.
pub async fn load_streamed_with_facades_and_bins<D: AssetSource, A: AssetSource, C: AssetSource>(
    data: &D,
    assets: &A,
    at: [f64; 2],
    facades: Option<&C>,
    prepare_bins: bool,
) -> Result<(Mvp, sop_world::tile_job::PreparedTile)> {
    load_streamed_with_facades_and_bins_and_physics(data, assets, at, facades, prepare_bins, false)
        .await
}
/// Additive native R1 capture. Default/browser callers keep the old None path.
pub async fn load_streamed_with_facades_and_bins_and_physics<
    D: AssetSource,
    A: AssetSource,
    C: AssetSource,
>(
    data: &D,
    assets: &A,
    at: [f64; 2],
    facades: Option<&C>,
    prepare_bins: bool,
    capture_physics: bool,
) -> Result<(Mvp, sop_world::tile_job::PreparedTile)> {
    load_streamed_with_facades_bins_physics_and_standing(data,assets,at,facades,prepare_bins,capture_physics,Default::default()).await
}
/// Native standing request. GPU scene admission must require its actual bank;
/// ordinary/default/browser callers do not request or block on this family.
#[allow(clippy::too_many_arguments)]
pub async fn load_streamed_with_facades_bins_physics_and_standing<D:AssetSource,A:AssetSource,C:AssetSource>(data:&D,assets:&A,at:[f64;2],facades:Option<&C>,prepare_bins:bool,capture_physics:bool,standing:sop_world::standing_trees::Request)->Result<(Mvp,sop_world::tile_job::PreparedTile)> {
    load_streamed_with_native_shell(data,assets,at,facades,prepare_bins,capture_physics,standing,Default::default()).await
}
#[allow(clippy::too_many_arguments)]
pub async fn load_streamed_with_native_shell<D:AssetSource,A:AssetSource,C:AssetSource>(data:&D,assets:&A,at:[f64;2],facades:Option<&C>,prepare_bins:bool,capture_physics:bool,standing:sop_world::standing_trees::Request,shell:sop_world::building_shell::Request)->Result<(Mvp,sop_world::tile_job::PreparedTile)> {
    load_streamed_with_native_shell_work(data,assets,at,facades,prepare_bins,capture_physics,standing,shell,sop_world::ground_work::Profile::Shared).await
}
#[allow(clippy::too_many_arguments)]
pub async fn load_streamed_with_native_shell_work<D:AssetSource,A:AssetSource,C:AssetSource>(data:&D,assets:&A,at:[f64;2],facades:Option<&C>,prepare_bins:bool,capture_physics:bool,standing:sop_world::standing_trees::Request,shell:sop_world::building_shell::Request,ground_work:sop_world::ground_work::Profile)->Result<(Mvp,sop_world::tile_job::PreparedTile)> {
    load_streamed_from_index(Arc::new(MapIndex::fetch(data).await?), data,assets,at,
        facades,prepare_bins,capture_physics,standing,shell,ground_work,false).await
}

/// Reuse the launch owner's authenticated map for both the seed and later
/// workers. This includes any validated, opt-in survey inputs.
#[allow(clippy::too_many_arguments)]
pub async fn load_streamed_from_index<D:AssetSource,A:AssetSource,C:AssetSource>(
    index: Arc<MapIndex>, data:&D, assets:&A, at:[f64;2], facades:Option<&C>,
    prepare_bins:bool, capture_physics:bool, standing:sop_world::standing_trees::Request,
    shell:sop_world::building_shell::Request, ground_work:sop_world::ground_work::Profile,
    overhead_windows: bool,
) -> Result<(Mvp,sop_world::tile_job::PreparedTile)> {
    let coverage = sop_world::streaming::Coverage::new(&index);
    let id = coverage
        .at(at)
        .context("initial position outside available map tiles")?;
    let sources = match sop_world::tile_sources::TileSources::fetch(data).await {
        Ok(sources) => sources,
        Err(error) if standing == sop_world::standing_trees::Request::Requested => {
            return Err(error.context("initial map sources required for traffic signs"));
        }
        Err(error) => {
            tracing::warn!(%error,"effective source evidence unavailable; footing stays unready");
            Default::default()
        }
    };
    let mut bytes = sop_world::tile_job::TileBytes::fetch(data, &index, id).await?.with_standing_request(standing).with_static_tram_request(if standing==sop_world::standing_trees::Request::Requested{sop_world::static_tram::Request::Requested}else{Default::default()}).with_mapped_fences_request(if standing==sop_world::standing_trees::Request::Requested{sop_world::mapped_fences::Request::Requested}else{Default::default()}).with_land_use_request(if standing==sop_world::standing_trees::Request::Requested{sop_world::land_use::Request::Requested}else{sop_world::land_use::Request::Unrequested});
    if standing==sop_world::standing_trees::Request::Requested{bytes.fetch_traffic_signs(data,&index,&sources,Default::default(),&||false).await?;}
    bytes.fetch_shell(data,&index,shell).await;
    // Source ground relief/sky view with the same Source-world profile; after
    // the shell, whose neighbour shapes it reuses. Streaming inherits it.
    if standing==sop_world::standing_trees::Request::Requested{
        bytes=bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        bytes.fetch_ground_relief(data,&index).await;
    }
    if let Some(cache) = facades {
        bytes.fetch_facades(cache, data).await;
    }
    let catalogue = if prepare_bins && index.is_source_anywhere() {
        Some(sop_world::native_bins::Catalogue::source_anywhere_absent(index.clone()).map(Arc::new).map_err(|e|format!("{e:#}")))
    } else if prepare_bins {
        Some(
            async {
                let mapped = data.read("street-furniture.json").await?;
                let survey = data.read("lamps.bin.gz").await?;
                sop_world::native_bins::Catalogue::from_map(index.clone(), mapped, &survey)
                    .map(Arc::new)
            }
            .await
            .map_err(|error| format!("mapped bin catalogue: {error:#}")),
        )
    } else {
        None
    };
    let catalogue_owner = catalogue.as_ref().and_then(|r| r.as_ref().ok()).cloned();
    // The home tile is itself a render page. Match the later streaming workers
    // before installing the wall masks, including when we start in the street.
    let bytes=bytes.with_ground_work(ground_work).with_overhead_windows(overhead_windows);
    let mut tile = if capture_physics {
        bytes.build_r1(index, Some(Arc::new(sources)), catalogue_owner, || false)?
    } else {
        bytes.build_with_sources_and_coverage_and_bins(index, Some(Arc::new(sources)), &[], catalogue_owner, || false)?
    };
    if let Some(Err(error)) = catalogue {
        tile.bins = Err(error);
    }
    finish_prepared_home(assets, tile).await
}
mod foreground;
pub use foreground::{ForegroundRequest,prepare_character,source_self_appearance};
/// Shared foreground preparation for a host which already owns an authenticated
/// prepared home. This does not fetch another map or eagerly build its neighbours.
pub async fn finish_prepared_home<A: AssetSource>(assets: &A, tile: sop_world::tile_job::PreparedTile) -> Result<(Mvp, sop_world::tile_job::PreparedTile)> {
    #[cfg(not(target_arch="wasm32"))]
    let request=ForegroundRequest::Detailed{character:0};
    #[cfg(target_arch="wasm32")]
    let request=ForegroundRequest::PortableCanonical;
    finish_prepared_home_with_foreground(assets,tile,request).await
}
/// Explicit host contract; unsupported detailed assets fail before publication.
pub async fn finish_prepared_home_with_foreground<A: AssetSource>(assets:&A,tile:sop_world::tile_job::PreparedTile,request:ForegroundRequest)->Result<(Mvp,sop_world::tile_job::PreparedTile)>{
    let mut avatar = Model::decode(&assets.read("figures.glb").await?, true)?;
    avatar
        .prepare_actions()
        .context("source foreground action bank")?;
    let car_bytes = assets.read("cars.glb").await?;
    let car = Model::decode(&car_bytes, false)?;
    let car_paint = sop_world::models::fallback_hatch_paint(&car_bytes)?;
    let traffic_bodies = Some(Arc::new(
        sop_world::models::traffic::PreparedTrafficBodies::decode(&car_bytes)?,
    ));
    let (formed_hatch,detailed_avatar,driver_seats)=match request {
        ForegroundRequest::PortableCanonical=>(None,None,None),
        ForegroundRequest::Detailed{character}=>{
            let formed=Model::prepare_formed_hatch(&car_bytes,&assets.read("hatch-street.glb").await?)?;
            let detailed=prepare_character(assets,character).await?;
            let seats=sop_world::models::avatar::AvatarDriverSeats::prepare(&assets.read("car-drivers.glb").await?)?;
            (Some(formed),Some(detailed),Some(seats))
        }
    };
    let mvp = Mvp {
        world: tile.world.clone(),
        avatar,
        car,
        car_paint,
        formed_hatch,
        detailed_avatar,
        driver_seats,
        traffic_bodies,
        tunnel_finishes: Some([
            assets.read("tunnel-wall.webp").await?,
            assets.read("tunnel-soffit.webp").await?,
        ]),
    };
    Ok((mvp, tile))
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum TouchPhase { Start, Move, End, Cancel }
#[derive(Clone,Copy,Debug,Deserialize)]
#[serde(tag="kind",rename_all="snake_case")]
pub enum PointerInput {Move{x:f64,y:f64},Press,Release,Wheel{delta_y:f64},Leave,Cancel}
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SaveTransferAction {
    Import { path: std::path::PathBuf },
    Export { path: std::path::PathBuf },
    Confirm,
    Cancel,
}
/// Local street-map controls. Selection uses the same visible viewport as
/// ordinary pointer input and never assigns a body position.
#[derive(Clone,Copy,Debug,serde::Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum MapAction {Open,Close,Confirm,Stop,Left,Right,Up,Down,ZoomIn,ZoomOut}
/// Native adaptation of Source place lookup; selection stays with the map.
#[derive(Debug,Deserialize)]
#[serde(tag="action",rename_all="snake_case")]
pub enum MapSearchInput { Open, Close, Text{value:String}, Backspace, Clear, Submit, Next, Previous, Choose{index:usize} }
/// Installed native Photo bar/pointer actions. No actor/camera assignment API.
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PhotoAction {
    Toggle, Back, Hide,
    Drag { dx: f64, dy: f64, #[serde(default)] turn: bool },
    Time { minutes: f64 }, Tilt { degrees: f64 }, Rotation { degrees: f64 },
    Save { path: Option<std::path::PathBuf> },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    Status,
    /// Read-only Native Source ownership inspection; never constructs an actor ID.
    SourceVehicle {slot:u32,generation:u32},
    Map{action:MapAction},
    MapPointer{x:f64,y:f64},
    MapSearch{#[serde(flatten)] input:MapSearchInput},
    /// Ordinary physical-pixel UI input; no game/UI state or action injection.
    Pointer { #[serde(flatten)] input: PointerInput },
    /// A physical-pixel street contact. Same hit tests and capture as winit.
    StreetTouch { id: u64, phase: TouchPhase, x: f64, y: f64 },
    /// Same active Metro menu W/S/A/D/E/Escape/number key path; never remote travel.
    Metro { key:sop_core::metro_trip::Key, #[serde(default)] repeat:bool },
    /// Checks and pictures inside a metro station: place, look, or press the action key there.
    MetroWalk {
        #[serde(default)] enter: Option<usize>,
        #[serde(default)] stand: Option<[f32; 3]>,
        #[serde(default)] look: Option<f32>,
        #[serde(default)] pitch: Option<f32>,
        #[serde(default)] act: bool,
        /// platform, stairs, machine, or door and car once a train stands with open doors.
        #[serde(default)] spot: Option<String>,
    },
    /// Same ordinary tram E/B/W/S/number-key handler; no remote travel.
    Tram { key:TramKey },
    /// Same ordinary Source bus E/B/W/S/number-key handler, no actor injection.
    Bus { key:BusKey },
    Funicular{key:TramKey},
    Ferry{key:TramKey},
    Boat{key:TramKey},
    Photo { #[serde(flatten)] action: PhotoAction },
    /// Input-only native wheel harness, browser positive-down CSS pixels.
    Wheel { delta_y: f64 },
    /// Input-only native pad harness. The actual native key/action/simulation
    /// path consumes these standard device values; no bodies or outcomes are set.
    PadStep {
        connected: bool,
        focused: bool,
        #[serde(default)]
        axes: [f64; 4],
        #[serde(default)]
        buttons: u16,
        #[serde(default)]
        triggers: [f64; 2],
        count: Option<u32>,
    },
    /// Manual save, or explicit source slot in an opt-in native profile.
    Save {
        slot: Option<String>,
    },
    Metrics,
    /// Opt-in scripted native lifecycle harness; destroys this app's actual device.
    GpuDestroy,
    /// Source on/mute toggle; distinct from pausing the audio clock.
    Audio {
        on: bool,
    },
    /// Source sound settings; storage is opt-in through the native profile.
    AudioVolume {
        bus: crate::persistence::preferences::Bus,
        value: f64,
    },
    AudioAnc {
        on: bool,
    },
    /// Retains source intent; a live radio producer is a separate admission.
    AudioRadio {
        on: bool,
    },
    /// Same next/previous station action as the native in-car R key.
    AudioStation {
        #[serde(default)]
        previous: bool,
    },
    /// Opt-in harness equivalent of the constructor's actual start gesture.
    AudioStart,
    /// Same installed keyboard settings actions, for integrated native checks.
    AudioSettings {
        action: AudioSettingsAction,
    },
    /// The installed native F11 first-person camera controls.
    FirstPersonSettings {
        action: FirstPersonSettingsAction,
    },
    /// Pause-menu Settings panel (Source Display/Controls rows), same keys.
    Settings {
        action: SettingsAction,
    },
    /// Source start screen (start/continue/new game), the same keys as the
    /// ordinary keyboard/controller routing; only while the screen is open.
    StartScreen {
        action: StartScreenAction,
    },
    /// Same native F1 keyboard controls card; no actor/state injection.
    ControlsHelp { action: ControlsHelpAction },
    FeedbackExport { path:String },
    InspectorPay,
    PauseMenu {
        action: PauseMenuAction,
    },
    SavedGames {
        action: SavedGamesAction,
    },
    SaveTransfer {
        #[serde(flatten)]
        action: SaveTransferAction,
    },
    /// Same native J/K job actions and active phone-dialog Enter action.
    Mission {
        action: MissionAction,
    },
    /// Same held/release input as the source foreground horn key.
    Horn {
        on: bool,
    },
    /// Read-only source-ordered graph candidates; absence stays explicit.
    Navigation {
        x: f64,
        y: f64,
        radius: f64,
    },
    /// Read-only directions from the actual occupied car and installed graph.
    DriveRoute {
        x: f64,
        y: f64,
    },
    /// Read-only directions from the actual walker and installed walk graph.
    WalkRoute {
        x: f64,
        y: f64,
        /// Explicit source-authored destination level; omitted keeps Source's
        /// unspecified-level goal semantics for existing mission callers.
        #[serde(default)]
        level: Option<i32>,
    },
    /// Read-only current mooring access; publishes no graph edge or movement.
    BoatApproach {id:Option<usize>,epoch:u32},
    /// Read-only layer/height/collision probe; never repositions the player.
    Surface {
        x: f64,
        y: f64,
        level: Option<i32>,
    },
    Input {
        #[serde(default)]
        input: Controls,
    },
    Step {
        dt: f64,
        #[serde(default)]
        input: Controls,
        /// Silent native harness: repeat unchanged fixed steps, returning once.
        #[serde(default)]
        count: Option<u16>,
        /// Opt-in diagnostic transport; never changes readiness or step counts.
        #[serde(default)]
        brief_when_waiting: bool,
        /// Opt-in positive parked-drive transport; simulation and controls are unchanged.
        #[serde(default)]
        brief_owned_drive: bool,
        /// Optional transport for a line 9 driver between calls. No change
        /// to the input, fixed-step cadence or simulation owners.
        #[serde(default)]
        brief_tram_drive: bool,
        /// Opt-in positive single-tick ordinary Foot correctness transport.
        #[serde(default)]
        brief_product_step: bool,
        /// Explicit native correctness contract; preserve present null/malformed
        /// values for a full native preflight refusal, distinct from absence.
        #[serde(default,deserialize_with="present_product_foot_guard")]
        product_foot_guard: Option<serde_json::Value>,
    },
    Interact,
    Pause {
        value: Option<bool>,
    },
    /// Native diagnostic scene relocation; not the ordinary Source R binding.
    Reset,
    View {
        view: View,
    },
    Orbit {
        yaw: f64,
        pitch: f64,
        /// Optional vertical degrees for the walking camera. Omission preserves the lens.
        fov: Option<f64>,
    },
    /// Same session-only switch as F9. Repeatable for a fixed-camera comparison.
    ProbeGi { enabled: bool },
    /// Test-only placement, validated against the same collision/ground data.
    Place {
        x: f64,
        y: f64,
        h: f64,
        #[serde(default)]
        driving: bool,
        level: Option<i32>,
    },
    Capture {
        path: String,
        /// Omit the HUD and minimap from this picture only.
        #[serde(default)]
        hide_hud: bool,
        /// Diagnostic reference using the same view without building occlusion.
        #[serde(default)]
        all_street_chunks: bool,
    },
    /// Hold simulation until the streamed destination has collision/coarse data.
    Travel {
        x: f64,
        y: f64,
        h: f64,
        level: Option<i32>,
    },
    RetryTiles,
    WeatherSettings {action: WeatherSettingsAction},
    Shutdown,
}
fn present_product_foot_guard<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<serde_json::Value>,D::Error>{
    <serde_json::Value as serde::Deserialize>::deserialize(d).map(Some)
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeatherSettingsAction {Close,Up,Down,Activate}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum AudioSettingsAction {
    Toggle,
    Close,
    Up,
    Down,
    Left,
    Right,
    Activate,
    Mute,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstPersonSettingsAction {
    Toggle,
    Close,
    Up,
    Down,
    Left,
    Right,
    Activate,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsAction {
    /// Ordinary numeric entry events, only while the real Other field is focused.
    Digit(u8),
    Decimal,
    Erase,
    /// From the pause menu to the Display tab, for scripted checks.
    Open,
    Back,
    Up,
    Down,
    Left,
    Right,
    Activate,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartScreenAction {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Back,
    Language,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionAction {
    Job,
    Another,
    Next,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseMenuAction {
    Difficulty,
    Toggle,
    Close,
    Up,
    Down,
    Activate,
    Left,
    Right,
    Vibration,
    Sound,
    Language,
}
#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlsHelpAction { Toggle, Close, More, Back, Up, Down, Activate, Credits, Services, Privacy, Authors, OpenArtwork, OpenCredits, OpenSource, OpenAudio, OpenNewsletter, PrepareFeedback, OpenFeedback, Updates, CheckUpdates, ToggleWebChecks, OpenPublishedGame }
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedGamesAction {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Delete,
    Refresh,
    Back,
}

#[derive(Clone,Copy,Debug,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum TramKey{Interact,Ticket,Ticket30,Ticket90,TicketDay,TicketThreeDays,Next,Previous,Duty,Takeover,Doors,Left,Straight,Right,Bell}

#[derive(Clone,Copy,Debug,serde::Serialize,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum BusKey{Interact,Ticket,Ticket30,Ticket90,TicketDay,TicketThreeDays,Next,Previous,Takeover,Doors}

#[cfg(test)]
mod scripted_wait_protocol_tests {
    use super::*;
    #[test]
    fn scripted_capture_leaves_the_hud_in_place_unless_requested() {
        for (request, expected) in [
            (r#"{"op":"capture","path":"scene.png"}"#, false),
            (r#"{"op":"capture","path":"scene.png","hide_hud":true}"#, true),
        ] {
            let Command::Capture {hide_hud, all_street_chunks, ..} = serde_json::from_str(request).unwrap() else { panic!() };
            assert_eq!(hide_hud, expected);
            assert!(!all_street_chunks);
        }
    }
    #[test]
    fn scripted_wait_transport_is_explicit_and_old_requests_stay_full() {
        for (raw,expected,drive) in [
            (r#"{"op":"step","dt":0.016666666666666666,"count":1}"#,false,false),
            (r#"{"op":"step","dt":0.016666666666666666,"count":1,"brief_when_waiting":false}"#,false,false),
            (r#"{"op":"step","dt":0.016666666666666666,"count":1,"brief_when_waiting":true}"#,true,false),
            (r#"{"op":"step","dt":0.016666666666666666,"count":1,"brief_owned_drive":true}"#,false,true),
            (r#"{"op":"step","dt":0.016666666666666666,"count":1,"brief_owned_drive":false}"#,false,false),
            (r#"{"op":"step","dt":0.016666666666666666,"count":1,"brief_when_waiting":true,"brief_owned_drive":true}"#,true,true),
        ] {
            let Command::Step{dt,count,brief_when_waiting,brief_owned_drive,..}=serde_json::from_str(raw).unwrap() else{panic!("actual Step command")};
            assert_eq!(dt,1./60.);assert_eq!(count,Some(1));assert_eq!(brief_when_waiting,expected);assert_eq!(brief_owned_drive,drive);
        }
    }
    #[test]
    fn product_step_transport_is_additive_and_explicit(){
        for (extra,expected) in [("",false),(r#", "brief_product_step":false"#,false),(r#", "brief_product_step":true"#,true)]{
            let raw=format!(r#"{{"op":"step","dt":0.016666666666666666,"count":1,"brief_when_waiting":true,"brief_owned_drive":true{extra}}}"#);
            let Command::Step{dt,count,brief_product_step,brief_when_waiting,brief_owned_drive,..}=serde_json::from_str(&raw).unwrap() else{panic!("actual Step command")};
            assert_eq!(dt,1./60.);assert_eq!(count,Some(1));assert_eq!(brief_product_step,expected);assert!(brief_when_waiting&&brief_owned_drive);
        }
        assert!(serde_json::from_str::<Command>(r#"{"op":"step","dt":0.016666666666666666,"count":1,"brief_product_step":"true"}"#).is_err());
    }
    #[test]
    fn product_foot_guard_preserves_absence_and_malformed_present_values(){
        for(extra,present)in [("",false),(r#", "product_foot_guard":null"#,true),(r#", "product_foot_guard":{}"#,true),(r#", "product_foot_guard":"invalid""#,true)]{
            let raw=format!(r#"{{"op":"step","dt":0.016666666666666666,"count":1{extra}}}"#);
            let Command::Step{product_foot_guard,..}=serde_json::from_str(&raw).unwrap()else{panic!("actual Step")};assert_eq!(product_foot_guard.is_some(),present);
        }
    }
}
