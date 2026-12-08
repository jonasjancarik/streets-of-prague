//! Browser GPU lifetime, rebuilt without replacing simulation or Source saves.
use anyhow::{Context, Result, bail, ensure};
use sop_app::mvp::Mvp;
use sop_render::{Renderer, capabilities::Profile};
pub(super) struct Cold {
    streamed:bool,quality:sop_render::texture_resolution::ImageQuality,shadow:sop_render::shadow_quality::Resources,recipe_cpu:Option<sop_world::streaming::TemporaryCpu>,rows:Option<sop_render::texture_resolution::Rows>,
}
impl Cold{
    pub fn new(streamed:bool,quality:sop_render::texture_resolution::ImageQuality,cache:Option<&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>>,shadow:sop_render::shadow_quality::Resources,gl:bool)->Result<Self>{
        ensure!(streamed==cache.is_some(),"actual Source image/Cache cold owner");
        ensure!(cache.is_some()||!quality.half(),"Half images require the existing Source Cache");
        shadow.quality.validate()?;
        let recipe_cpu=cache.map(|cache|cache.reserve_temporary_cpu(sop_render::antialiasing::COLD_RECIPE_CPU_BYTES
            +if gl{sop_render::shadow_quality::PORTABLE_BINDING_CPU_BYTES}else{0}).context("Source retained pipeline recipe/alias metadata CPU credit")).transpose()?;
        let rows=if quality.half(){Some(sop_render::texture_resolution::Rows::reserve(cache.context("same Source image row Cache")?)?)}else{None};
        Ok(Self{streamed,quality,rows,shadow,recipe_cpu})
    }
}
pub(super) struct Materials<'a>{
    pub pixels:&'a sop_render::source_material_assets::Prepared,pub mvp:&'a Mvp,
    pub input:sop_render::source_host::Input,pub camera:sop_core::Camera,pub ambient:bool,pub volume:bool,
    pub resolution:sop_render::render_resolution::Resolution,
}
pub(super) struct BrowserGpu {
    pub surface: wgpu::Surface<'static>,
    pub renderer: Renderer,
    pub config: wgpu::SurfaceConfiguration,
    pub depth: Option<wgpu::TextureView>,
    pub target:Option<sop_render::source_scene::ReadySourceTarget>,
    pub target_credit:Option<sop_render::render_resolution::TargetCredit>,
    pub target_failed_credit:Option<sop_render::render_resolution::TargetCredit>,
    pub device_ratio:f64,
    pub shadow_failed:Option<crate::shadows::Credit>,
    // Renderer and all recipe/module/layout references drop BEFORE this loan.
    _recipe_cpu:Option<sop_world::streaming::TemporaryCpu>,
}
impl BrowserGpu {
    pub(super) fn shadow_recipe_cpu_bytes(&self)->usize{self._recipe_cpu.as_ref().map_or(0,|p|p.bytes())}
    pub async fn prepare_world(canvas:web_sys::HtmlCanvasElement,mvp:&Mvp,backend:&str,cold:Cold,materials:bool,detailed:Option<&crate::detailed::State>,owned:Option<&crate::van::Assets>)->Result<Box<Self>> {
        let Cold{streamed,quality,rows,shadow,recipe_cpu}=cold;
        let backends = match backend {
            "webgpu" => wgpu::Backends::BROWSER_WEBGPU,
            "webgl2" => wgpu::Backends::GL,
            _ => bail!("browser backend must be webgpu or webgl2"),
        };
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = backends;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))?;
        let mut renderer=if materials{
            Renderer::new_with_shadow_quality(&instance,Some(&surface),&sop_world::Mesh::default(),if owned.is_some(){Profile::PortableSourceRoad}else{Profile::PortableSource},shadow.quality).await?
        }else{
            Renderer::new(&instance,Some(&surface),&sop_world::Mesh::default(),Profile::Portable).await?
        };
        // Same Native cold point: before the first eligible image upload.
        renderer.configure_image_quality(quality,rows)?;
        if materials{renderer.configure_shadow_quality(shadow.quality)?;renderer.configure_shadow_inputs(shadow.inputs)?;}
        // The plain streamed host starts with an empty renderer mesh. Its
        // double-sided and authentic tunnel pipelines precede page readiness;
        // the HDR material path prepares its own complete source pipeline set.
        if streamed && !materials {
            renderer.prepare_streaming().await?;
            let tunnels=mvp.tunnel_finishes.as_ref().context("Source tunnel inputs absent")?;
            sop_render::source_material_assets::Prepared::validate_tunnels(tunnels)?;
            renderer.prepare_tunnel_finishes(&tunnels[0],&tunnels[1]).await?;
            renderer.wait_source_preparation().await?;
        }
        // The Stage2 host retains one complete bounded scene, not a streaming
        // tile cache. Its page lease lasts exactly as long as this WebGame.
        let first = &mvp.world.index.tiles[0];
        let ticket = sop_world::streaming::Ticket {
            tile: sop_world::streaming::TileId(i32::try_from(first[0])?, i32::try_from(first[1])?),
            generation: 1,
        };
        if !streamed { renderer
            .prepare_resident_world(&mvp.world.mesh, ticket, 256 * 1024 * 1024)
            .await?; }
        renderer.prepare_foreground(&mvp.avatar, &mvp.car).await?;
        if let Some(state)=detailed{state.prepare_gpu(mvp,&mut renderer).await?;}
        if let Some(source)=owned{source.prepare_far(&mut renderer).await?;}
        // Includes portable VAT, detailed textures and the last far-bank write.
        renderer.wait_source_preparation().await?;
        let width = canvas.width().clamp(1, 4096);
        let height = canvas.height().clamp(1, 4096);
        let mut config = surface
            .get_default_config(&renderer.adapter, width, height)
            .context("browser canvas has no compatible surface configuration")?;
        // A WebGPU canvas exposes a linear base format. Keep the shared
        // lighting pipeline's sRGB target through an allowed texture view.
        let caps = surface.get_capabilities(&renderer.adapter);
        if caps.formats.contains(&renderer.format) {
            config.format = renderer.format;
        } else {
            let base = renderer.format.remove_srgb_suffix();
            ensure!(
                caps.formats.contains(&base),
                "canvas has no compatible sRGB render view"
            );
            config.format = base;
            config.view_formats = vec![renderer.format];
        }
        if materials {
            let base=config.format.remove_srgb_suffix();
            ensure!(matches!(base,wgpu::TextureFormat::Bgra8Unorm|wgpu::TextureFormat::Rgba8Unorm),"Source browser output format");
            if caps.formats.contains(&base){config.format=base;}
            if config.format!=base&&!config.view_formats.contains(&base){config.view_formats.push(base);}
        }
        surface.configure(&renderer.device, &config);
        let depth = (!materials).then(||renderer.texture(width,height,true).create_view(&Default::default()));

        // The host already retains this owner in a Box. Return that same
        // allocation rather than carrying another complete Renderer through
        // every enclosing async result on the bounded Wasm stack.
        Ok(Box::new(Self {
            surface,
            renderer,
            config,
            depth,
            target:None,target_credit:None,target_failed_credit:None,device_ratio:1.,shadow_failed:None,_recipe_cpu:recipe_cpu,
        }))
    }
    pub async fn prepare_materials(&mut self,request:Materials<'_>)->Result<()> {
        let Materials{pixels,mvp,input,camera,ambient,volume,resolution}=request;
        use sop_render::source_scene::{SourceActors,SourceProfile};
        sop_render::native_windows::validate_limits(&self.renderer.device.limits())?;
        let sky=input.sky(camera)?;
        let (extent,device_ratio)=crate::resolution::extent(resolution,self.config.width,self.config.height)?;
        let packet=sop_render::source_host::facade_frame(&sky,camera,extent,input.weather.wet as f32)?;
        let lighting=sop_render::shared_lighting::LightingUniform::from_snapshot(&sky.lighting)?;
        let ready=self.renderer.prepare_lighting(&lighting).await?;self.renderer.install_lighting(ready)?;
        let ready=self.renderer.prepare_atmosphere(&pixels.sky,&packet).await?;self.renderer.install_atmosphere(ready)?;
        self.renderer.prepare_native_stone(&pixels.plaster,packet.native_stone_frame().context("Source stone frame")?).await?;
        // Source loadStrips(): the cars' street strips, before the displays adopt them.
        self.renderer.prepare_car_environment(Some(&pixels.displays)).await?;
        self.renderer.prepare_native_displays(&pixels.displays,packet.native_display_frame().context("Source display frame")?).await?;
        self.renderer.prepare_native_windows(&pixels.atlas,packet.native_window_frame().context("Source window frame")?).await?;
        // Source ground relief/sky view: group 2 of every ground material below.
        let grid=&mvp.world.index;
        self.renderer.prepare_ground_relief(crate::source::RELIEF_CAPACITY,[-grid.origin[0],-grid.origin[1],grid.tile]).await?;
        self.renderer.prepare_native_asphalt(&pixels.asphalt,1).await?;
        self.renderer.prepare_native_pavement(&pixels.pavement,1).await?;
        self.renderer.prepare_native_setts(&pixels.setts,1).await?;
        self.renderer.prepare_native_passages(&pixels.passages,1).await?;
        let [wall,soffit]=mvp.tunnel_finishes.as_ref().context("Source tunnel inputs absent")?;
        self.renderer.prepare_tunnel_finishes(wall,soffit).await?;
        self.renderer.prepare_canopy().await?;
        if volume{self.renderer.prepare_precipitation(1).await?;ensure!(self.renderer.local_mist_ready(),"Source mist volumes unavailable: actual sampled-depth/noise capability");}
        else{self.renderer.prepare_rain_snow(1).await?;}
        let scene=self.renderer.prepare_source_scene_with_actors(SourceProfile::BaseLightingAtmosphereNoPost,&packet,1,if mvp.detailed_avatar.is_some(){SourceActors::NativeDetailed}else{SourceActors::PortableCanonical}).await?;
        // Same Source glow/motion owner/math; pinned GLSL raw-depth lowering
        // preserves the actual depth resource. AO is prepared only when requested.
        const _:()=assert!(sop_render::source_post::AMBIENT_CPU_COLD_BYTES<=sop_render::source_material_assets::GPU_PREPARATION_CPU_BYTES);
        let post=if ambient{self.renderer.prepare_source_post(1,true).await?}else{self.renderer.prepare_source_motion(1).await?};
        self.renderer.install_source_post(post)?;
        // Actor pipelines require this exact scene; its target has not been
        // allocated yet. Complete and ACK their real upload peaks first.
        self.renderer.install_source_scene(scene)?;
        self.renderer.wait_source_preparation().await?;
        self.device_ratio=device_ratio;
        Ok(())
    }
    pub async fn prepare_material_target(&mut self,resolution:sop_render::render_resolution::Resolution,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>)->Result<()>{
        ensure!(self.target.is_none(),"cold Source target allocated once");
        let (extent,ratio)=crate::resolution::extent(resolution,self.config.width,self.config.height)?;
        self.reserve_target(cache,self.renderer.source_target_quote(extent)?)?;
        let scene=self.renderer.source_scene().context("same prepared Source scene")?;
        let target=self.renderer.prepare_source_target(scene,extent).await?;
        self.ack_target(&target).await?;self.publish_target(target);self.device_ratio=ratio;Ok(())
    }
    pub fn reserve_target(&mut self,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,quote:sop_render::source_scene::TargetQuote)->Result<()> {
        ensure!(self.target_failed_credit.is_none(),"previous Source target acknowledgement awaits device recovery");
        self.target_failed_credit=Some(sop_render::render_resolution::TargetCredit::reserve(cache,quote)?);Ok(())
    }
    pub async fn ack_target(&mut self,target:&sop_render::source_scene::ReadySourceTarget)->Result<()> {
        self.renderer.wait_source_preparation().await?;
        ensure!(!self.renderer.device_loss().is_lost(),"Source target device lost before acknowledgement");
        self.target_failed_credit.as_mut().context("same candidate Source target credit")?.prepared(target)
    }
    pub fn publish_target(&mut self,target:sop_render::source_scene::ReadySourceTarget){
        let old=self.target.replace(target);drop(old); // resources before old credit
        self.target_credit=self.target_failed_credit.take();
    }
    pub fn target_admission_owner(&self)->serde_json::Value{
        serde_json::json!({"physical":[self.config.width,self.config.height],"world":self.target.as_ref().map(|t|[t.extent().width(),t.extent().height()]),"resource_bytes":self.target.as_ref().map(|t|t.resource_bytes()),"current_credit":self.target_credit.as_ref().map(|c|c.bytes()),"candidate_credit":self.target_failed_credit.as_ref().map(|c|c.bytes())})
    }
    pub async fn resize_materials(&mut self,display:[u32;2],canvas:&web_sys::HtmlCanvasElement,resolution:sop_render::render_resolution::Resolution,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,cancel:Option<&js_sys::Object>)->Result<()> {
        let [width,height]=display;
        ensure!(self.target_failed_credit.is_none(),"previous Source target acknowledgement awaits device recovery");
        ensure!(!crate::post::cancelled(cancel)?,"Source target request cancelled");
        ensure!((1..=4096).contains(&width)&&(1..=4096).contains(&height),"Source physical canvas extent");
        let (extent,device_ratio)=crate::resolution::extent(resolution,width,height)?;
        if self.target.as_ref().is_some_and(|t|t.extent()==extent){self.device_ratio=device_ratio;return Ok(());}
        let quote=self.renderer.source_target_quote(extent)?;self.reserve_target(cache,quote)?;
        let scene=self.renderer.source_scene().context("Source HDR scene absent")?;
        let target=self.renderer.prepare_source_target(scene,extent).await?;
        self.ack_target(&target).await?;
        if crate::post::cancelled(cancel)?{
            drop(target);self.target_failed_credit=None; // acknowledged; current stays
            anyhow::bail!("Source Sharpness request cancelled");
        }
        // Actual target is complete and acknowledged before changing surface,
        // physical canvas or accepted policy. No fallible work inside commit.
        canvas.set_width(width);canvas.set_height(height);
        self.config.width=width;self.config.height=height;
        self.surface.configure(&self.renderer.device,&self.config);
        self.publish_target(target);self.device_ratio=device_ratio;Ok(())
    }
    #[allow(clippy::too_many_arguments,reason="One actual accepted camera/weather/body packet, shared across Source post and scene")]
    pub fn material_frame(&self,view:&wgpu::TextureView,camera:sop_core::Camera,input:sop_render::source_host::Input,weather:&crate::weather::State,ground:Option<f64>,radius:f64,post:sop_render::source_post::PostSettings,mist:Option<([f64;3],f64)>,volume:(u64,Option<(u64,u32)>),post_scene:&sop_render::source_post::PostScene,sky:&sop_render::atmosphere::SourceSkyFrame,fade:f32,metro:bool)->Result<sop_render::diagnostics::DrawStats>{
        let target=self.target.as_ref().context("Source HDR target absent")?;
        let precipitation=ground.map(|ground|sop_render::precipitation::Input::from_source(sop_render::precipitation::View{camera,extent:[target.extent().width(),target.extent().height()],aspect:target.extent().aspect(),street:input.street,ground,radius,time:weather.time,cover:weather.cover},input.weather,sky)?.with_mist_origin(mist)?.with_local_mist(&sop_render::precipitation::View{camera,extent:[target.extent().width(),target.extent().height()],aspect:target.extent().aspect(),street:input.street,ground,radius,time:weather.time,cover:weather.cover},input.weather.mist,sky,if volume.1.is_some(){u32::try_from(volume.0)?}else{0},volume.1)).transpose()?;
        self.renderer.precipitation_cover(&weather.pixels,weather.published)?;
        let mut packet=sop_render::source_host::facade_frame(sky,camera,target.extent(),input.weather.wet as f32)?
            .with_native_roof_snow(input.weather.snow)?
            .with_native_asphalt(sop_render::native_asphalt::Input::from_source(input.weather.wet,input.weather.cover,input.weather.cleared,input.weather.rain,input.clock,input.street)?.with_visual_time(input.phase)?)?
            .with_native_pavement()?.with_native_setts()?.with_native_passages()?;
        if let Some(precipitation)=precipitation{packet=packet.with_precipitation(precipitation)?;}
        packet=packet.with_metro_ride(metro).with_screen_fade(fade)?.with_post(post,post_scene,camera,target.extent())?;
        let format=match self.config.format.remove_srgb_suffix(){wgpu::TextureFormat::Rgba8Unorm=>sop_render::source_scene::OutputFormat::Rgba8Unorm,wgpu::TextureFormat::Bgra8Unorm=>sop_render::source_scene::OutputFormat::Bgra8Unorm,_=>bail!("Source output format")};
        self.renderer.draw_source_frame(target,sop_render::source_scene::OutputAttachment{view,extent:target.extent().viewport(),format},camera,&packet)
    }
    pub fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        ensure!(self.target.is_none(),"Source materials resize requires candidate target preparation");
        ensure!(
            (1..=4096).contains(&width) && (1..=4096).contains(&height),
            "canvas extent outside bounded host"
        );
        if (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.renderer.device, &self.config);
            self.depth = Some(self.renderer.texture(width,height,true).create_view(&Default::default()));
        }
        Ok(())
    }
}

impl Drop for BrowserGpu {fn drop(&mut self){if self.target_credit.is_some()||self.target_failed_credit.is_some(){self.renderer.device.destroy();}}}
