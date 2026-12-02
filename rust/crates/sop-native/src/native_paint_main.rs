//! Actual shared Source season/snow paint input; no new clock or weather owner.
use crate::App;
impl App {
    pub(super) fn paint_status(&self) -> serde_json::Value {
        let input = crate::lighting::paint_input(&self.progress);
        serde_json::json!({"requested":(self.options.facade_cache.is_some()||self.options.stream)&&self.options.source_atmosphere,"ready":self.gpu.as_ref().is_some_and(|g|g.renderer.native_paint_ready()),"error":self.gpu.as_ref().and_then(|g|g.paint_error.as_deref()),"input_ready":input.is_ok(),"input_error":input.as_ref().err().map(|e|e.to_string()),"season_day":self.progress.season_day,"leaf":input.as_ref().ok().map(|i|i.leaf()),"cover":input.as_ref().ok().map(|i|i.cover()),"bare":input.as_ref().ok().map(|i|i.bare()),"cpu_bytes":self.gpu.as_ref().map_or(0,|g|g.renderer.retained_native_paint_cpu_bytes()),"gpu_buffer_bytes":0,"gpu_texture_bytes":0,"shared_window_material":true,"chunks":self.gpu.as_ref().map_or(0,|g|g.renderer.world_paint_chunks())})
    }
}
