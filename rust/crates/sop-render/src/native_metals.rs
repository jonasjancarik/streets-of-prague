//! Source opaque brass6, iron8, metalFrame15 on authentic retained geometry.
use crate::facade_materials::{self, METALS};
use anyhow::{Result, ensure};

pub fn shader() -> String {
    facade_materials::shader(&[METALS])
}
pub(crate) type ReadyNativeMetals = facade_materials::Ready<METALS>;
impl crate::Renderer {
    pub async fn prepare_native_metals(&mut self) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.source_scene.is_none() && self.native_metals.is_none(),
            "metals prepare requires cold SourceScene"
        );
        let [pipeline] = self.facade_pipelines([METALS]).await?;
        let ready = ReadyNativeMetals::new(self, pipeline)?;
        self.native_metals = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_metals_ready(&self) -> bool {
        self.native_metals.is_some()
    }
    /// Pipeline/driver overhead is not a buffer/texture payload; shared owners counted once.
    pub fn retained_native_metals_cpu_bytes(&self) -> usize {
        self.native_metals
            .as_ref()
            .map_or(0, |_| std::mem::size_of::<ReadyNativeMetals>())
    }
}
