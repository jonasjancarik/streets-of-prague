//! Source tiles.ts opt-ins. A failed optional load leaves the ordinary city
//! available. Once accepted the whole map, including R1, uses one revision.
use crate::profiling::TrackedAssets;
use anyhow::Result;
use sop_world::{
    MapIndex,
    bridge_preview::{FILE_LIMIT, Preview},
};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum Corridors {
    On,
    Trial,
}

#[derive(Clone, Copy, Debug, Default, clap::Args)]
pub(super) struct RoadSurveys {
    /// Select matching Source road surveys, falling back to road-surfaces.json.
    #[arg(long, requires = "stream")]
    roadsurfaces: bool,
    /// Try the Source longitudinal profile when road surfaces are disabled.
    #[arg(long, requires = "stream")]
    roadprofiles: bool,
    #[arg(long, requires = "roadsurfaces")]
    roadfit: bool,
    #[arg(long, requires = "roadsurfaces")]
    roadshelves: bool,
    #[arg(long, requires="roadsurfaces",num_args=0..=1,default_missing_value="on",require_equals=true)]
    roadcorridors: Option<Corridors>,
    #[arg(long, requires = "roadsurfaces")]
    roadcorridor: bool,
    #[arg(long, requires = "roadsurfaces")]
    roadjunctions: bool,
}
impl RoadSurveys {
    fn paths(self) -> impl Iterator<Item = &'static str> {
        [
            self.roadfit.then_some("road-fit.json"),
            self.roadshelves.then_some("road-shelves.json"),
            self.roadcorridors.map(|c| match c {
                Corridors::On => "road-corridors.json",
                Corridors::Trial => "road-corridors-trial.json",
            }),
            self.roadcorridor.then_some("road-corridor.json"),
            self.roadjunctions.then_some("road-junctions.json"),
            Some("road-surfaces.json"),
        ]
        .into_iter()
        .flatten()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Request {
    pub roads: RoadSurveys,
    pub power: bool,
    pub bridges: bool,
    pub station: bool,
}

use crate::native_urgent::Urgent;
impl Request {
    pub(super) async fn index(self, data: &TrackedAssets, capped: bool) -> Result<Arc<MapIndex>> {
        let mut index = if capped {
            MapIndex::fetch_survey(&Urgent(&crate::native_physics_io::Capped(data)), self.power).await?
        } else {
            MapIndex::fetch_survey(&Urgent(data), self.power).await?
        };
        index.bridge_preview = self
            .resolve(&index, |path| async move {
                let start = Instant::now();
                let bytes = crate::native_urgent::read(|| data.inner.read_bounded(path, FILE_LIMIT)).await;
                data.trace.span(
                    format!("survey:{path}"),
                    start,
                    bytes.as_ref().ok().map(Vec::len),
                );
                bytes
            })
            .await
            .map(Arc::new);
        if self.roads.roadsurfaces && !index.built.is_empty() {
            for path in self.roads.paths() {
                let start = Instant::now();
                let limit = if path == "road-fit.json" {
                    sop_world::road_surfaces::SURVEY_LIMIT
                } else {
                    sop_world::MAX_ASSET_BYTES
                };
                let bytes = crate::native_urgent::read(|| data.inner.read_bounded(path, limit)).await;
                data.trace.span(
                    format!("survey:{path}"),
                    start,
                    bytes.as_ref().ok().map(Vec::len),
                );
                let Ok(bytes) = bytes else { continue };
                match sop_world::road_surfaces::Survey::read(&bytes, &index) {
                    Ok(trial) => {
                        tracing::info!(
                            path,
                            bytes = trial.retained_bytes(),
                            "accepted Source road trial"
                        );
                        index.road_trial = Some(Arc::new(trial));
                        break;
                    }
                    Err(error) => {
                        tracing::warn!(path,%error,"road survey unavailable, invalid or stale")
                    }
                }
            }
        }
        if self.roads.roadprofiles && !self.roads.roadsurfaces && !index.built.is_empty() {
            let path = "road-profile.json";
            let start = Instant::now();
            let bytes = crate::native_urgent::read(|| data.inner.read_bounded(path, 2 * 1024 * 1024)).await;
            data.trace.span(
                format!("survey:{path}"),
                start,
                bytes.as_ref().ok().map(Vec::len),
            );
            if let Ok(bytes) = bytes {
                match sop_world::road_surfaces::Survey::read_profile(&bytes, &index) {
                    Ok(trial) => index.road_trial = Some(Arc::new(trial)),
                    Err(error) => {
                        tracing::warn!(path,%error,"road profile unavailable, invalid or stale")
                    }
                }
            }
        }
        Ok(Arc::new(index))
    }

    async fn resolve<F: Future<Output = Result<Vec<u8>>>>(
        self,
        index: &MapIndex,
        mut read: impl FnMut(&'static str) -> F,
    ) -> Option<Preview> {
        let station = self.station && index.area == "praha";
        if !(self.bridges || station) || index.built.is_empty() {
            return None;
        }
        let Some(mut preview) = read("bridge-surfaces.json")
            .await
            .ok()
            .and_then(|b| Preview::read(&b, &index.area, &index.built))
        else {
            tracing::warn!(area=%index.area,built=%index.built,"bridge survey unavailable, invalid or stale");
            return None;
        };
        if station {
            if let Ok(bytes) = read("station-tracks.json").await {
                preview = preview.with_station(&bytes);
            }
            if !preview.station_ready() {
                tracing::warn!(
                    "station tracks unavailable, invalid or stale; using bridge survey alone"
                );
            }
        }
        tracing::info!(area=%index.area,built=%index.built,station=preview.station_ready(),
            bytes=preview.retained_bytes(),"accepted Source bridge survey");
        Some(preview)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_matching_prague_survey_can_request_station_tracks() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut index: MapIndex = serde_json::from_value(serde_json::json!({
            "area":"praha","built":"trial","format":2,"size":[10,10],"origin":[0,0],
            "tile":10,"cols":1,"rows":1,"tiles":[[0,0]],"terrain":{"n":3,"step":5.}
        }))
        .unwrap();
        let valid =
            br#"{"version":1,"area":"praha","built":"trial","decks":{},"tracks":{},"ground":[]}"#;
        let station = br#"{"version":1,"area":"praha","built":"trial","tiles":{}}"#;
        for (bridges, tracks, city, base, extra, count, accepted) in [
            (false, false, "praha", true, true, 0, None),
            (false, true, "other", true, true, 0, None),
            (true, false, "praha", true, true, 1, Some(false)),
            (false, true, "praha", false, true, 1, None),
            (false, true, "praha", true, false, 2, Some(false)),
            (true, true, "praha", true, true, 2, Some(true)),
        ] {
            index.area = city.into();
            let mut paths = Vec::new();
            let actual = rt.block_on(
                Request {
                    bridges,
                    roads: Default::default(),
                    power: true,
                    station: tracks,
                }
                .resolve(&index, |path| {
                    paths.push(path);
                    std::future::ready(match path {
                        "bridge-surfaces.json" if base => Ok(valid.to_vec()),
                        "station-tracks.json" if extra => Ok(station.to_vec()),
                        _ => Err(anyhow::anyhow!("fixture absent")),
                    })
                }),
            );
            assert_eq!(
                paths,
                ["bridge-surfaces.json", "station-tracks.json"][..count]
            );
            assert_eq!(actual.as_ref().map(Preview::station_ready), accepted);
        }
    }
}
