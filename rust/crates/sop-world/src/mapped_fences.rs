//! Source map/fences.ts height authority for the five static presentation kinds.
//! This does not create loose/breakable ownership or a different contact solver.

/// Source guard rails and chain bollards have fixed authored model heights;
/// ordinary panels/hedges/railings retain their actual optional tag override.
/// Unknown Source fence strings follow the Source ordinary-panel branch.
pub fn source_height(kind: &str, authored: Option<f64>) -> f64 {
    match kind {
        "guard_rail" => 0.75,
        "chain" => 0.76,
        "railing" => authored.unwrap_or(1.),
        "hedge" => authored.unwrap_or(1.5),
        _ => authored.unwrap_or(1.2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_defaults_and_fixed_model_heights() {
        assert_eq!(source_height("fence", None), 1.2);
        assert_eq!(source_height("slatted_gate", None), 1.2);
        assert_eq!(source_height("hedge", None), 1.5);
        assert_eq!(source_height("railing", None), 1.);
        for kind in ["fence", "hedge", "railing"] {
            assert_eq!(source_height(kind, Some(1.4)), 1.4);
        }
        // Both actual constructors ignore tag heights for their fixed models.
        assert_eq!(source_height("guard_rail", Some(1.5)), 0.75);
        assert_eq!(source_height("chain", Some(1.5)), 0.76);
    }
    #[test]
    #[ignore = "requires actual local Ujezd data; CPU source IR only"]
    fn actual_ujezd_guard_rail_source_height_matches_barrier_ir() {
        use crate::{
            AssetSource, MapIndex, physics_source::Kind, streaming::TileId, tile_job::TileBytes,
        };
        use std::{
            future::Future,
            path::PathBuf,
            sync::Arc,
            task::{Context, Poll, Waker},
        };
        struct Files(PathBuf);
        impl AssetSource for Files {
            async fn read(&self, name: &str) -> anyhow::Result<Vec<u8>> {
                Ok(std::fs::read(self.0.join(name))?)
            }
            async fn read_optional(&self, name: &str) -> anyhow::Result<Option<Vec<u8>>> {
                match std::fs::read(self.0.join(name)) {
                    Ok(v) => Ok(Some(v)),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(e.into()),
                }
            }
        }
        fn ready<F: Future>(f: F) -> F::Output {
            let mut f = std::pin::pin!(f);
            match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(v) => v,
                _ => panic!("immediate actual source"),
            }
        }
        let files =
            Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
        let tile = ready(TileBytes::fetch(&files, &index, TileId(2, 0)))
            .unwrap()
            .build_r1(index.clone(), Some(sources), None, || false)
            .unwrap();
        let row = &tile.world.tiles[0].metadata.fences[0];
        assert_eq!(row.kind, "guard_rail");
        assert_eq!(row.h, None);
        assert_eq!(row.pts[0], [101.87, -369.05]);
        let physics = tile.physics.as_ref().unwrap().as_ref().unwrap();
        physics
            .check_world(&index, &tile.world, TileId(2, 0), tile.source_digest)
            .unwrap();
        for p in &row.pts {
            let heights: Vec<_> = physics
                .layers()
                .iter()
                .filter(|l| l.kind() == Kind::Barrier)
                .flat_map(|l| {
                    l.positions().iter().map(move |v| {
                        let o = l.origin();
                        [v[0] + o[0], v[1] + o[1], v[2] + o[2]]
                    })
                })
                .filter(|v| (v[0] - p[0]).abs() < 1e-8 && (v[1] - p[1]).abs() < 1e-8)
                .map(|p| p[2])
                .collect();
            assert!(!heights.is_empty());
            let lo = heights.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            assert!(
                (hi - lo - 0.75).abs() < 1e-8,
                "actual guard rail IR height {lo}..{hi}"
            );
        }
    }
}
