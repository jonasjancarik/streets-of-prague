//! Source opaque grilleGlass7, infill10, precast14 and balconyGlass16.
use crate::facade_materials::{self, FINISH};
use anyhow::{Result, ensure};

pub fn shader() -> String {
    facade_materials::shader(&[FINISH])
}
pub(crate) type ReadyNativeFinish = facade_materials::Ready<FINISH>;
impl crate::Renderer {
    pub async fn prepare_native_finish(&mut self) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            self.source_scene.is_none() && self.native_finish.is_none(),
            "finish prepare requires cold SourceScene"
        );
        let [pipeline] = self.facade_pipelines([FINISH]).await?;
        let ready = ReadyNativeFinish::new(self, pipeline)?;
        self.native_finish = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_finish_ready(&self) -> bool {
        self.native_finish.is_some()
    }
    /// Pipeline/driver overhead is not a buffer/texture payload; shared owners counted once.
    pub fn retained_native_finish_cpu_bytes(&self) -> usize {
        self.native_finish
            .as_ref()
            .map_or(0, |_| std::mem::size_of::<ReadyNativeFinish>())
    }
}
