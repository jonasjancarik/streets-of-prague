//! ground.ts station layers are ordinary terrain, independent of elevated bridge tracks.
use super::*;

pub(crate) fn station_ground(
    station: &StationDeckTracks,
    limit: usize,
    prior: usize,
    cancel: &dyn Fn() -> bool,
    mut append: impl FnMut(usize, geometry::Geometry, usize) -> Result<usize>,
) -> Result<Stats> {
    let mut m = Meter {
        budget: Budget {
            preparation_bytes: limit,
            retained_bytes: 0,
        },
        profile: crate::ground_work::Profile::NativeFullCityCache49,
        stats: Stats::default(),
        cancel,
        external_bytes: 0,
    };
    m.phase(prior)?;
    let tracks = &station.rails;
    let edges = &station.platform_edges;
    let platforms = &station.platforms;
    ensure!(
        tracks.len() + edges.len() + platforms.len() <= 4096,
        "station line count"
    );
    let mut count = 0;
    for (line, min) in tracks
        .iter()
        .chain(edges)
        .map(|l| (l, 2))
        .chain(platforms.iter().flatten().map(|l| (l, 3)))
    {
        count += line.len();
        m.work(line.len() as u64)?;
        ensure!(
            count <= 32768
                && line.len() >= min
                && line
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 1e6),
            "station coordinates"
        );
    }
    ensure!(platforms.iter().all(|p| !p.is_empty()), "empty platform");
    let mut resident = prior;
    let mut peak = prior;
    let mut emit = |layer, g: geometry::Geometry, m: &mut Meter<'_>| -> Result<()> {
        m.phase(g.retained_bytes())?;
        peak = peak.max(resident + m.stats.preparation_peak);
        resident = append(layer, g, m.external_bytes)?;
        // The next layer shares the parent's remaining allocation with
        // completed parts. railway::layers retains only the line references.
        m.budget.preparation_bytes = limit
            .checked_sub(resident)
            .context("station layer memory")?;
        m.stats.preparation_peak = 0;
        m.phase(0)
    };
    m.stats.preparation_peak = 0;
    m.budget.preparation_bytes = limit - prior;
    m.phase(tracks.len() * size_of::<&[[f64; 2]]>())?;
    let mut lines = Vec::new();
    lines.try_reserve_exact(tracks.len())?;
    lines.extend(tracks.iter().map(Vec::as_slice));
    m.external_bytes = lines.capacity() * size_of::<&[[f64; 2]]>();
    railway::layers(&lines, true, &mut m, |g, kind, m| {
        let layer = match kind {
            Kind::StationBed => 0,
            Kind::StationSleeper => 1,
            Kind::StationSteel => 2,
            _ => anyhow::bail!("unexpected station surface"),
        };
        emit(layer, g, m)
    })?;
    drop(lines);
    m.external_bytes = 0;
    emit(3, geometry::polygons(platforms, &mut m)?, &mut m)?;
    emit(4, paint::strips(edges, 0.115, false, &mut m)?, &mut m)?;
    m.stats.preparation_peak = peak.max(resident);
    Ok(m.stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires local Prague station preview, raw geometry only"]
    fn all_station_ground_matches_typescript() -> Result<()> {
        // Source ground.ts railwayLayers, polygons and strips at the finish()
        // boundary, in lexical tile order. Never mix preview with live terrain.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public/data/praha_now/station-tracks.json");
        #[derive(serde::Deserialize)]
        struct Preview {
            tiles: std::collections::BTreeMap<String, StationDeckTracks>,
        }
        let preview: Preview = serde_json::from_slice(&std::fs::read(path)?)?;
        assert_eq!(preview.tiles.len(), 14);
        let mut totals = [(0usize, 2166136261u32); 5];
        for tile in preview.tiles.values() {
            station_ground(tile, PREPARATION_BYTES, 0, &|| false, |layer, g, _| {
                let (n, hash) = &mut totals[layer];
                *n += g.indices.len() / 3;
                for b in g
                    .positions
                    .iter()
                    .flatten()
                    .flat_map(|x| (*x as f32).to_le_bytes())
                    .chain(g.indices.iter().flat_map(|i| (*i as u32).to_le_bytes()))
                {
                    *hash = (*hash ^ u32::from(b)).wrapping_mul(16777619);
                }
                Ok(0)
            })?;
        }
        assert_eq!(
            totals,
            [
                (2014, 169538848),
                (39232, 4231800237),
                (4028, 1341310620),
                (354, 1904790337),
                (1390, 1864729006)
            ]
        );
        Ok(())
    }
    #[test]
    fn station_layers_share_remaining_space_and_keep_source_slots() -> Result<()> {
        let mut station: StationDeckTracks = serde_json::from_str(
            r#"{"rails":[[[0,0],[0,2]]],"platforms":[[[[1,0],[2,0],[2,2],[1,2]]]],"platformEdges":[[[1,0],[1,2]]],"bridgeTracks":[]}"#,
        )?;
        let mut order = Vec::new();
        let stats = station_ground(
            &station,
            PREPARATION_BYTES,
            8192,
            &|| false,
            |layer, g, _| {
                order.push((layer, g.indices.len() / 3));
                if layer == 4 {
                    assert!((g.positions[0][0] - 1.115).abs() < 1e-10);
                }
                Ok(8192 + order.len() * 512)
            },
        )?;
        assert_eq!(order, [(0, 2), (1, 4), (2, 4), (3, 2), (4, 2)]);
        assert!(stats.work > 0 && stats.preparation_peak > 8192);
        assert!(
            station_ground(
                &station,
                PREPARATION_BYTES,
                0,
                &|| true,
                |_, _, _| unreachable!()
            )
            .is_err()
        );
        assert!(
            station_ground(&station, PREPARATION_BYTES, 0, &|| false, |_, _, _| Ok(
                PREPARATION_BYTES
            ))
            .is_err()
        );
        station.platform_edges[0].pop();
        assert!(
            station_ground(
                &station,
                PREPARATION_BYTES,
                0,
                &|| false,
                |_, _, _| unreachable!()
            )
            .is_err()
        );
        Ok(())
    }
}
