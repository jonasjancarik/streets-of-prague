//! Source tiles.ts opt-ins. A failed optional load leaves the ordinary city
//! available. Once accepted the whole map, including R1, uses one revision.
use crate::profiling::TrackedAssets;
use anyhow::Result;
use sop_world::{
    MapIndex,
    bridge_preview::{FILE_LIMIT, Preview},
};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy)]
pub(super) struct Request {
    pub power: bool,
    pub bridges: bool,
    pub station: bool,
}

impl Request {
    pub(super) async fn index(self, data: &TrackedAssets, capped: bool) -> Result<Arc<MapIndex>> {
        let mut index = if capped {
            MapIndex::fetch_survey(&crate::native_physics_io::Capped(data), self.power).await?
        } else {
            MapIndex::fetch_survey(data, self.power).await?
        };
        index.bridge_preview = self
            .resolve(&index, |path| async move {
                let start = Instant::now();
                let bytes = data.inner.read_bounded(path, FILE_LIMIT).await;
                data.trace.span(
                    format!("survey:{path}"),
                    start,
                    bytes.as_ref().ok().map(Vec::len),
                );
                bytes
            })
            .await
            .map(Arc::new);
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
