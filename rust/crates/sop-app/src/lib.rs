use anyhow::{Context, Result, ensure};
use sop_core::Camera;
use sop_world::{AssetSource, HeightGrid, MapIndex, Mesh, TileMetadata, unpack};
/// Canonical linear road owners; application scheduling remains in each host.
#[path="road/native_motion.rs"]
pub mod road_motion;
#[path="road/native_player_vehicle.rs"]
pub mod road_player;
// Compatibility names used by the canonical modules and Native CPU carriers.
#[doc(hidden)] pub use road_motion as native_motion;
#[doc(hidden)] pub use road_player as native_player_vehicle;
pub mod road_people;
#[path="road/startup.rs"]
pub mod road_startup;
#[path="road/horn.rs"]
pub mod road_horn;
pub mod police_presentation;
pub mod character;
pub mod gamepad;
pub mod ground_controls;
pub mod credits;
pub mod controls_help;
pub mod first_person;
pub mod hud;
pub mod live_weather;
pub mod load_progress;
pub mod minimap;
pub mod mvp;
pub mod overhead_zoom;
pub mod persistence;
pub mod progress;
pub mod recovery;
pub mod settings;
pub mod start;
pub mod sound;
pub mod sound_settings;
pub mod touch;
pub mod weather_settings;
pub mod precipitation_cover;

/// Prove text/layout/tessellation without choosing final native UI styling.
#[cfg(feature = "ui-probe")]
pub fn probe_ui() -> usize {
    let context = egui::Context::default();
    let output = context.run(Default::default(), |context| {
        egui::CentralPanel::default().show(context, |ui| {
            ui.heading("Streets of Prague — Újezd");
            ui.label("Příští zastávka · Settings · 60 km/h");
            let _ = ui.button("Continue");
        });
    });
    context
        .tessellate(output.shapes, output.pixels_per_point)
        .len()
}

#[cfg(all(test, feature = "ui-probe"))]
#[test]
fn native_ui_text_tessellates() {
    assert!(probe_ui() > 0);
}

pub struct Scene {
    pub index: MapIndex,
    pub tile: TileMetadata,
    pub grid: HeightGrid,
    pub mesh: Mesh,
    pub terrain_triangles: usize,
    pub building_triangles: usize,
}
impl Scene {
    pub fn camera(&self, eye_height: bool) -> Camera {
        let b = self.tile.r#box;
        let (x, y) = ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
        let height = self.grid.sample(x - b[0], y - b[1]);
        if eye_height {
            Camera {
                eye: [x, height + 1.6, -y],
                target: [x + 40.0, height + 1.6, -y - 25.0],
                up: [0.0, 1.0, 0.0],
                fov: 55.,
                near: 0.1,
            }
        } else {
            Camera {
                eye: [x, height + 290.0, -y + 175.0],
                target: [x, height, -y],
                up: [0.0, 1.0, 0.0],
                fov: 55.,
                near: 0.1,
            }
        }
    }
}
pub async fn load_scene(source: &impl AssetSource, i: i32, j: i32) -> Result<Scene> {
    let index = MapIndex::fetch(source).await.context("index.json")?;
    ensure!(
        index.contains_tile(sop_world::streaming::TileId(i,j)),
        "tile {i}_{j} not in map index"
    );
    let key = format!("tiles/{i}_{j}");
    let tile = TileMetadata::decode(
        &source
            .read(&format!("{key}.json"))
            .await
            .context(format!("{key}.json"))?,
        &index,
        i,
        j,
    )
    .with_context(|| format!("{key}.json"))?;
    let suffix = if index.gzip { ".gz" } else { "" };
    let heights = format!("{key}.height.bin{suffix}");
    let bytes = source
        .read(&heights)
        .await
        .with_context(|| heights.clone())?;
    let grid = HeightGrid::decode(
        &unpack(&bytes).with_context(|| heights.clone())?,
        &index.terrain,
        index.reference(),
    )
    .with_context(|| heights)?;
    let corner = [tile.r#box[0], tile.r#box[1]];
    let mut mesh = Mesh::terrain(&grid, corner);
    let terrain_triangles = mesh.vertices.len() / 3;
    let mut building_triangles = 0;
    if let Some(counts) = &tile.ipr {
        let name = format!("{key}.ipr.bin{suffix}");
        let ipr = Mesh::ipr(
            &unpack(&source.read(&name).await.with_context(|| name.clone())?)?,
            corner,
            counts,
        )
        .with_context(|| name)?;
        building_triangles = ipr.vertices.len() / 3;
        mesh.vertices.extend(ipr.vertices);
    }
    tracing::info!(area=%index.area, built=%index.built, tile=%key, terrain_triangles, building_triangles, "tile decoded");
    Ok(Scene {
        index,
        tile,
        grid,
        mesh,
        terrain_triangles,
        building_triangles,
    })
}

pub mod player_visual;
pub mod tram_passenger;
