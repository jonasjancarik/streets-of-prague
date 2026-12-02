//! Optional actual facade metalwork; no new assets, simulation or file IO.
use crate::App;
impl App {
    pub(super) fn metals_status(&self) -> serde_json::Value {
        serde_json::json!({"requested":(self.options.facade_cache.is_some()||self.options.stream)&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_metals_ready()),"error":self.gpu.as_ref().and_then(|g|g.metals_error.as_deref()),"cpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_metals_cpu_bytes()),"gpu_buffer_bytes":0,"gpu_texture_bytes":0,"shared_window_material":true,"chunks":self.gpu.as_ref().map_or(0,|g|g.renderer.world_metal_chunks())})
    }
}
