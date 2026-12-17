//! Shared authenticated Source Metro timetable/track/underground preparation.
//! The caller prepays the existing cold parse overlap; output owns exact Graph
//! allocations. There is no ticket, actor, clock, RNG or host IO here.
use crate::{metro_markers::Catalogue,models::metro_ride::PreparedMetroRide,timetables,asset_hash::sha256};
use anyhow::{Context,Result,ensure};
use sop_core::{metro_trip::{Line,Network,Stop,Track},network::GraphBudget};
use std::sync::Arc;
pub const JSON_LIMIT:usize=1024*1024;
const PARSE_NODES:usize=16_384;
pub const STAGING_BYTES:usize=8*1024*1024;

pub fn decode(catalogue:&Arc<Catalogue>,raw:&[u8],budget:&GraphBudget,cancel:&impl Fn()->bool)->Result<(Arc<Network>,Arc<PreparedMetroRide>)>{
        ensure!(
            !cancel(),
            "Metro preparation cancelled"
        );
        ensure!(
            raw.len() <= JSON_LIMIT && sha256(raw) == catalogue.source_hash(),
            "Metro source owner/digest"
        );
        let doc = timetables::parse_metro(
            raw,
            timetables::Limits {
                bytes: JSON_LIMIT,
                depth: 32,
                nodes: PARSE_NODES,
                lines: sop_core::metro_trip::MAX_LINES,
            },
        )?.with_rail(catalogue.index(), catalogue.rail_input.as_deref())?;
        let mut lines = Vec::new();
        lines.try_reserve_exact(doc.lines().len())?;
        for (i, raw) in doc.lines().iter().enumerate() {
            let pts = raw
                .get("path")
                .and_then(serde_json::Value::as_array)
                .context("native paid Metro requires actual tracked line")?;
            ensure!(
                pts.len() <= sop_core::metro_trip::MAX_POINTS,
                "Metro track profile bound"
            );
            let mut points = Vec::new();
            points.try_reserve_exact(pts.len())?;
            for p in pts {
                let p = p
                    .as_array()
                    .filter(|p| p.len() == 2)
                    .context("Metro track point")?;
                points.push([
                    p[0].as_f64().context("Metro track x")?,
                    p[1].as_f64().context("Metro track y")?,
                ]);
            }
            let source = raw["stations"].as_array().unwrap();
            let mut stops = Vec::new();
            stops.try_reserve_exact(source.len())?;
            for s in source {
                let p = s["at"].as_array().unwrap();
                stops.push(Stop {
                    name: s["name"].as_str().unwrap().into(),
                    at: [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()],
                    time: s["t"].as_f64().unwrap(),
                    distance: s["d"]
                        .as_f64()
                        .context("native paid Metro requires real station track distances")?,
                });
            }
            let colour = raw["colour"].as_str().context("Metro line colour")?;
            ensure!(
                colour.len() == 7 && colour.starts_with('#'),
                "Metro colour profile"
            );
            let rail = if raw["kind"] == "train" {
                Some(sop_core::metro_trip::Rail {
                    tunnels: serde_json::from_value(raw["tunnels"].clone())?,
                    refs: serde_json::from_value(raw["refs"].clone())?,
                    towards: serde_json::from_value(raw["towards"].clone())?,
                })
            } else { None };
            lines.push(Line {
                rail,
                reference: raw["ref"].as_str().unwrap().into(),
                colour: u32::from_str_radix(&colour[1..], 16)?,
                stops,
                track: Track::new(points)?,
                schedule: doc.timetable(i)?,
            });
        }
        let mut changes = Vec::new();
        if let Some(list) = doc.raw()["transfers"].as_array() {
            ensure!(list.len() <= sop_core::metro_trip::MAX_STOPS, "rail transfer count");
            changes.try_reserve_exact(list.len())?;
            for walk in list {
                changes.push((walk["train"].as_str().context("rail interchange")?,
                    walk["metro"].as_str().context("Metro interchange")?,
                    walk["s"].as_f64().context("interchange duration")?));
            }
        }
        let network = Arc::new(Network::with_transfers(budget, lines, &changes)?);
        ensure!(
            network.stations().len() == catalogue.stations().len()
                && network
                    .stations()
                    .iter()
                    .zip(catalogue.stations())
                    .all(|(a, b)| a.name == b.name),
            "Metro canonical station order owner"
        );
        ensure!(
            !cancel(),
            "Metro preparation cancelled"
        );
        let geometry = Arc::new(PreparedMetroRide::prepare(network.clone())?);
        ensure!(
            !cancel(),
            "Metro preparation cancelled"
        );
        Ok((network, geometry))
    
}
