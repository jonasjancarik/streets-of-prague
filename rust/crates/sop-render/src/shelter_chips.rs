//! One Source cosmetic chip batch; existing camera/light/fog, genuine alpha.
use crate::{CameraUniform, Renderer};
use anyhow::{Result, ensure};
use sop_world::stop_shelters::chips::{MAX_VERTICES, Vertex};
pub const BUFFER_BYTES: u64 = (MAX_VERTICES * std::mem::size_of::<Vertex>()) as u64;
pub(crate) struct Ready {
    pub count: u32,
    camera: CameraUniform,
}
pub(crate) fn shader(atmosphere: bool) -> Result<String> {
    use crate::source_shaders::{self, Family};
    let mut s = if atmosphere {
        source_shaders::atmosphere_shader(Family::World)?
    } else {
        source_shaders::shader(Family::World)?
    };
    for (old, new) in [
        ("struct Output {", "struct Output { @location(6) alpha:f32,"),
        (
            "@location(2) color: vec3<f32>)",
            "@location(2) color: vec3<f32>, @location(3) alpha:f32)",
        ),
        ("out.color = color;", "out.color = color;out.alpha=alpha;"),
    ] {
        ensure!(
            s.matches(old).count() == 1,
            "chip existing Source shader seam"
        );
        s = s.replacen(old, new, 1);
    }
    // Only the two actual chip pipelines gain alpha. World also owns the
    // separate far-traffic entry now; it must retain its genuine opaque output.
    for name in ["fs_main","fs_double_sided"] {
        let marker=format!("@fragment fn {name}(");
        let start=s.find(&marker).ok_or_else(||anyhow::anyhow!("chip actual {name} entry"))?;
        let end=s[start+marker.len()..].find("@fragment").map_or(s.len(),|i|start+marker.len()+i);
        let body=&s[start..end];
        ensure!(body.matches("in.world),1.)").count()==1,"chip actual {name} lit alpha seam");
        let body=body.replacen("in.world),1.)","in.world),in.alpha)",1);
        s.replace_range(start..end,&body);
    }
    Ok(s)
}
impl Renderer {
    pub fn update_shelter_chips(
        &mut self,
        vertices: &[Vertex],
        camera: sop_core::Camera,
        aspect: f32,
    ) -> Result<()> {
        ensure!(
            vertices.len() <= MAX_VERTICES && vertices.len().is_multiple_of(18),
            "Source chip batch bound"
        );
        ensure!(
            vertices.iter().all(|v| v
                .position
                .into_iter()
                .chain(v.normal)
                .chain(v.color)
                .all(f32::is_finite)),
            "Source chip finite batch"
        );
        if vertices.is_empty() && self.shelter_chips.is_none() {
            return Ok(());
        }
        crate::source_shaders::require_world_extension(&self.device)?;
        let camera = CameraUniform::new(camera, aspect);
        let source = self
            .source_scene
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Source chip prepared scene unavailable"))?;
        let ready = self.shelter_chips.get_or_insert(Ready { count: 0, camera });
        if !vertices.is_empty() {
            self.queue
                .write_buffer(&source.chip_vertices, 0, bytemuck::cast_slice(vertices));
        }
        ready.count = vertices.len() as u32;
        ready.camera = camera;
        Ok(())
    }
    pub(crate) fn check_shelter_chips(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(c) = &self.shelter_chips {
            ensure!(
                c.count == 0
                    || (c.camera.view_projection == camera.view_projection
                        && c.camera.eye == camera.eye),
                "Source chip final camera mismatch"
            );
        }
        Ok(())
    }
}
