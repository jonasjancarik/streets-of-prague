//! Source shopPaint11/canvas12 with actual seasonal BARE, no new resource owner.
use crate::facade_materials::{self, PAINT};
use anyhow::{Result, ensure};
/// Actual Source weather.share values, sampled by the host from one Progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativePaintInput {
    leaf: f64,
    cover: f64,
    bare: f32,
}
impl NativePaintInput {
    pub fn from_source(leaf: f64, cover: f64) -> Result<Self> {
        ensure!(
            leaf.is_finite()
                && cover.is_finite()
                && (0. ..=1.).contains(&leaf)
                && (0. ..=1.).contains(&cover),
            "paint leaf/snow cover unavailable or invalid"
        );
        Ok(Self {
            leaf,
            cover,
            bare: (1. - leaf).max(cover) as f32,
        })
    }
    pub fn leaf(self) -> f64 {
        self.leaf
    }
    pub fn cover(self) -> f64 {
        self.cover
    }
    pub fn bare(self) -> f32 {
        self.bare
    }
}

pub fn shader() -> String {
    facade_materials::shader(&[PAINT])
}
pub(crate) type ReadyNativePaint = facade_materials::Ready<PAINT>;
impl crate::Renderer {
    pub async fn prepare_native_paint(&mut self) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.source_scene.is_none() && self.native_paint.is_none(),
            "paint prepare requires cold SourceScene"
        );
        let [pipeline] = self.facade_pipelines([PAINT]).await?;
        let ready = ReadyNativePaint::new(self, pipeline)?;
        self.native_paint = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_paint_ready(&self) -> bool {
        self.native_paint.is_some()
    }
    /// Pipeline/driver overhead is not a buffer/texture payload; shared owners counted once.
    pub fn retained_native_paint_cpu_bytes(&self) -> usize {
        self.native_paint
            .as_ref()
            .map_or(0, |_| std::mem::size_of::<ReadyNativePaint>())
    }
}
