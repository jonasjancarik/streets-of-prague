//! Actual Source CarSpec headlamp mounts. No actor, support or renderer owner.
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Mount {
    pub forward: f64,
    pub across: f64,
    pub height: f64,
    pub glow: f64,
    pub street_reach: Option<f64>,
}
impl Mount {
    pub fn fitted(p: [f64; 3]) -> Result<Self> {
        let m = Self {
            forward: p[0],
            across: p[1],
            height: p[2],
            glow: 0.42,
            street_reach: Some(24.),
        };
        m.validate()?;
        Ok(m)
    }
    pub fn validate(self) -> Result<()> {
        ensure!(
            [self.forward, self.across, self.height, self.glow]
                .into_iter()
                .all(|v| v.is_finite() && v > 0. && v <= 12.)
                && self
                    .street_reach
                    .is_none_or(|v| v.is_finite() && v > 0. && v <= 120.),
            "actual headlamp fitting bounds"
        );
        Ok(())
    }
}
/// Exact Source HEAD #fff4df and TAIL #ff2a1a, converted once at cold preparation.
pub fn colours() -> [[f32; 3]; 2] {
    [
        [crate::linear(255), crate::linear(244), crate::linear(223)],
        [crate::linear(255), crate::linear(42), crate::linear(26)],
    ]
}
/// Original Source tram CABIN #fff0d8, converted only at cold preparation.
pub fn cabin_colour() -> [f32; 3] { [crate::linear(255), crate::linear(240), crate::linear(216)] }
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
    use std::{
        future::Future,
        path::PathBuf,
        sync::Arc,
        task::{Context, Poll, Waker},
    };
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self, p: &str) -> Result<Vec<u8>> {
            Ok(std::fs::read(self.0.join(p))?)
        }
        async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
            match std::fs::read(self.0.join(p)) {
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
            Poll::Pending => panic!("fixture file source must be immediate"),
        }
    }
    #[test]
    #[ignore = "actual installed cars/Charles level-zero footway CPU audit; no game/GPU"]
    fn actual_mounts_and_charles_walkway() -> Result<()> {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let raw = std::fs::read(root.join("cars.glb"))?;
        let models = super::super::traffic::PreparedTrafficBodies::decode(&raw)?;
        let mut count = 0;
        for class in super::super::traffic::CLASSES
            .into_iter()
            .chain(std::iter::once(sop_core::vehicle::FourWheelClass::Police))
        {
            if let Some(m) = models.headlamp(class) {
                m.validate()?;
                count += 1;
                eprintln!("actual Source mount class={class:?} {m:?}");
            }
        }
        assert_eq!(count, 9);
        let coupe = models
            .headlamp(sop_core::vehicle::FourWheelClass::Coupe)
            .unwrap();
        assert_eq!(coupe.street_reach, None);
        assert_eq!(
            [coupe.forward, coupe.across, coupe.height, coupe.glow],
            [1.937, 0.557, 0.583, 0.30]
        );
        assert!(Mount::fitted([f64::NAN, 1., 1.]).is_err());
        let files = Files(root.join("data/praha_now"));
        let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
        let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
        let tile = ready(TileBytes::fetch(&files, &index, TileId(53, 64)))?
            .with_standing_request(crate::standing_trees::Request::Requested)
            .build_with_sources(index, Some(sources))?;
        assert!(
            tile.world.standing_error.is_none(),
            "actual standing admission {:?}",
            tile.world.standing_error
        );
        let a = [-4051.0, 3034.3];
        let b = [-4038.0, 3030.5];
        for i in 0..=32 {
            let t = f64::from(i) / 32.;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let h = tile
                .world
                .lamp_terrain(p[0], p[1])
                .expect("actual owned terrain");
            let blocked = tile.world.blocked(p[0], p[1]);
            let cell = tile.world.cell_at(p[0], p[1], 0, h);
            eprintln!("Charles foot p={p:?} h={h} blocked={blocked} cell={cell}");
            assert!(h.is_finite() && !blocked && cell & 1 == 0);
        }
        eprintln!(
            "Charles actual complete packet={} query={:?}",
            tile.cpu_budget_bytes,
            tile.lamp_rails
                .as_ref()
                .map(|r| r.as_ref().map(|r| r.retained_bytes()))
        );
        Ok(())
    }
}
