//! The second authentic furniture kind reuses the already installed material,
//! pipelines, options and SAME1024-matrix stream. No GPU material duplication.
crate::antialiasing::visit::fields!(BenchMaterials; pipelines);
use super::*;
#[derive(Clone)]
pub(crate) struct BenchMaterials {
    atlas: Arc<()>,
    scene: Arc<()>,
    renderer: Arc<()>,
    generation: u64,
    pipelines: [crate::sun_shadows::Pipeline; 2],
    pose_bind: wgpu::BindGroup,
    material_bind: wgpu::BindGroup,
    print_bind: wgpu::BindGroup,
    poses: wgpu::Buffer,
}
impl BenchMaterials {
    pub fn check(&self, r: &Renderer) -> Result<()> {
        let b = r
            .furniture_bins
            .as_ref()
            .context("bench base furniture kit absent")?;
        b.check(r)?;
        ensure!(
            Arc::ptr_eq(&self.atlas, &b.atlas)
                && Arc::ptr_eq(&self.scene, &b.scene)
                && Arc::ptr_eq(&self.renderer, &b.renderer)
                && self.generation == b.generation,
            "bench shared furniture owner replaced"
        );
        Ok(())
    }
    pub fn frame(
        &self,
        r: &Renderer,
        camera: &CameraUniform,
        street: bool,
        wear: f32,
    ) -> Result<usize> {
        self.check(r)?;
        let b = r.furniture_bins.as_ref().unwrap();
        ensure!(
            b.frame
                .camera
                .as_ref()
                .is_some_and(|c| bytemuck::bytes_of(c) == bytemuck::bytes_of(camera))
                && b.frame.options.is_some_and(|[w,view,dark,reserved]|w==wear && view==f32::from(street) && dark.is_finite() && reserved==0.),
            "bench/bin camera/view/wear frame mismatch"
        );
        Ok(b.frame.status.visible)
    }
    pub fn upload_prechecked(&self, queue: &wgpu::Queue, start: usize, models: &[[[f32; 4]; 4]]) {
        assert!(
            start + models.len() <= MAX_INSTANCES,
            "exclusive preflighted furniture matrix extent"
        );
        if !models.is_empty() {
            queue.write_buffer(
                &self.poses,
                (start * 64) as u64,
                bytemuck::cast_slice(models),
            );
        }
    }
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        street: bool,
        vertices: &'a wgpu::Buffer,
        start: u32,
        count: u32,
        poster:bool,
    ) {
        pass.set_pipeline(&self.pipelines[usize::from(!street)]);
        pass.set_bind_group(1, &self.pose_bind, &[]);
        pass.set_bind_group(2, if poster && street{&self.print_bind}else{&self.material_bind}, &[]);
        pass.set_vertex_buffer(0, vertices.slice(..));
        let count_vertices = vertices.size() / if street { 44 } else { 36 };
        pass.draw(0..count_vertices as u32, start..start + count);
    }
    pub fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        street: bool,
        vertices: &'a wgpu::Buffer,
        start: u32,
        count: u32,
    ) {
        pass.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(&self.pipelines[usize::from(!street)]));
        pass.set_bind_group(1, &self.pose_bind, &[]);
        pass.set_bind_group(2, &self.material_bind, &[]);
        pass.set_vertex_buffer(0, vertices.slice(..));
        let count_vertices = vertices.size() / if street { 44 } else { 36 };
        pass.draw(0..count_vertices as u32, start..start + count);
    }
}
impl Renderer {
    pub(crate) fn bench_materials(&self) -> Result<BenchMaterials> {
        let b = self
            .furniture_bins
            .as_ref()
            .context("bench requires installed canonical furniture atlas/materials")?;
        b.check(self)?;
        Ok(BenchMaterials {
            atlas: b.atlas.clone(),
            scene: b.scene.clone(),
            renderer: b.renderer.clone(),
            generation: b.generation,
            pipelines: [b.pipelines[0].clone(), b.pipelines[1].clone()],
            pose_bind: b.pose_bind.clone(),
            material_bind: b.material_bind.clone(),
            print_bind:b.street_bank.prints().clone(),
            poses: b.poses.clone(),
        })
    }
}
