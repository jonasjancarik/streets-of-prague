//! Browser XR owns tracking and compositor targets. This owner only prepares a
//! second wgpu GL device and draws the SAME retained CPU world/actors per eye.
//! No second Game, data download, pose evaluator, save or simulation clock.
use super::*;
use glam::{DMat4,DQuat,DVec3};
pub(super) struct Graphics {
    pub(super) gpu:Box<crate::gpu::BrowserGpu>,
    pub(super) eye_frames:u64,
    view:View,
    origin:DVec3,
    pub(super) foot_heading:f64,
    pub(super) anchor_heading:f64,
    pub(super) driving:bool,
    pub(super) head_heading:f64,
    pub(super) seat_turn:f64,
}
fn matrix(raw:&js_sys::Float32Array)->Result<DMat4>{
    ensure!(raw.length()==16,"XR matrix length");
    let mut values=[0.;16];raw.copy_to(&mut values);
    ensure!(values.iter().all(|v|v.is_finite()&&v.abs()<1e6),"invalid XR matrix");
    Ok(DMat4::from_cols_array(&values.map(f64::from)))
}
fn transform(raw:&js_sys::Float32Array)->Result<DMat4>{
    let m=matrix(raw)?;
    ensure!((m.determinant()-1.).abs()<1e-3&&m.x_axis.w.abs()<1e-5&&m.y_axis.w.abs()<1e-5&&m.z_axis.w.abs()<1e-5&&(m.w_axis.w-1.).abs()<1e-5,"invalid XR rigid transform");
    Ok(m)
}
#[wasm_bindgen]
impl WebGame {
    pub async fn xr_begin(&mut self,canvas:web_sys::HtmlCanvasElement,head:js_sys::Float32Array,width:u32,height:u32)->Result<(),JsValue>{
        self.begin_xr(canvas,head,width,height).await.map_err(js_error)
    }
    /// Tracking only changes the same ordinary eye aim, never player position.
    pub fn xr_head(&mut self,head:js_sys::Float32Array)->Result<(),JsValue>{
        let head=transform(&head).map_err(js_error)?;
        let x=self.xr_graphics.as_mut().ok_or_else(||js_error("XR renderer absent"))?;
        if x.driving!=self.game.driving{if x.driving{x.foot_heading=x.anchor_heading;}x.seat_turn=0.;}
        x.driving=self.game.driving;
        x.anchor_heading=if x.driving{self.game.car.h-x.head_heading+x.seat_turn}else{x.foot_heading};
        // The compositor still tracks the head while paused. Do not copy that
        // camera-only motion into the shared paused Game/next body aim.
        if self.game.paused{return Ok(());}
        let forward=DQuat::from_rotation_y(x.anchor_heading-std::f64::consts::FRAC_PI_2)*head.transform_vector3(-DVec3::Z);
        let heading=(-forward.z).atan2(forward.x);
        let body=if self.game.driving{self.game.car.h}else{self.game.walker.h};
        self.game.orbit((heading-body).sin().atan2((heading-body).cos()),forward.y.atan2(forward.x.hypot(forward.z)));
        Ok(())
    }
    pub fn xr_eye(&mut self,projection:js_sys::Float32Array,eye:js_sys::Float32Array,width:u32,height:u32)->Result<(),JsValue>{
        self.draw_xr_eye(projection,eye,width,height).map_err(js_error)
    }
    pub fn xr_lost(&self)->bool{self.xr_graphics.as_ref().is_some_and(|x|x.gpu.renderer.device_loss().is_lost())}
    pub fn xr_turn(&mut self,angle:f64)->Result<(),JsValue>{
        if !angle.is_finite()||angle.abs()>std::f64::consts::FRAC_PI_2{return Err(js_error("invalid bounded XR turn"));}
        if self.game.paused{return Ok(());}
        let x=self.xr_graphics.as_mut().ok_or_else(||js_error("XR renderer absent"))?;
        if self.game.driving{x.seat_turn+=angle;}else{x.foot_heading+=angle;}
        x.anchor_heading+=angle;Ok(())
    }
    pub fn xr_recenter(&mut self,head:js_sys::Float32Array)->Result<(),JsValue>{
        let head=transform(&head).map_err(js_error)?;
        let forward=head.transform_vector3(-DVec3::Z);
        let heading=if self.game.driving{self.game.car.h}else{self.game.walker.h+self.game.orbit_yaw};
        let x=self.xr_graphics.as_mut().ok_or_else(||js_error("XR renderer absent"))?;
        x.origin=head.w_axis.truncate();
        x.head_heading=(-forward.z).atan2(forward.x)-std::f64::consts::FRAC_PI_2;
        x.anchor_heading=heading-x.head_heading;x.foot_heading=x.anchor_heading;x.seat_turn=0.;
        Ok(())
    }
    pub fn xr_end(&mut self)->Result<(),JsValue>{
        if let Some(x)=self.xr_graphics.take(){self.game.view=x.view;}
        self.gamepad_suspend();self.interrupt_control_frame().map_err(js_error)?;Ok(())
    }
}
impl WebGame {
    async fn begin_xr(&mut self,canvas:web_sys::HtmlCanvasElement,head:js_sys::Float32Array,width:u32,height:u32)->Result<()>{
        ensure!(!self.materials,"Source material XR requires the remaining off-axis atmosphere consumer; B1/plain Source XR is available");
        ensure!(self.xr_graphics.is_none()&&!self.game.paused&&!self.graphics_lost(),"XR entry awaits running graphics");
        ensure!((1..=4096).contains(&width)&&(1..=4096).contains(&height),"XR eye extent exceeds renderer bound");
        let head=transform(&head)?;
        canvas.set_width(width);canvas.set_height(height);
        self.gamepad_suspend();self.interrupt_control_frame()?;
        // Source pages own one GPU allowance. Retire the ordinary device before
        // preparing the XR owner; returning from XR uses normal recovery.
        if let Some(source)=self.source.as_mut(){
            if let Some(old)=self.gpu.take(){old.renderer.device.destroy();}
            source.reset_render();
            source.begin_actor_recovery()?;
        }
        let cold=crate::gpu::Cold::new(self.source.is_some(),self.image_quality,self.source.as_ref().map(|s|&s.cache),self.source.as_ref().map_or(sop_render::shadow_quality::Resources{quality:self.shadow_quality,inputs:sop_render::shadow_quality::Inputs::Absent},|s|s.shadow_resources(self.shadow_quality)),true)?;
        let mut gpu=crate::gpu::BrowserGpu::prepare_world(canvas,&self.mvp,"webgl2",cold,false,None,None).await?;
        if self.source.is_some(){crate::minimap::check_renderer(&gpu.renderer)?;}
        if let Some(source)=self.source.as_mut(){source.actors_ready(&gpu.renderer)?;source.restore_pages(&mut gpu.renderer).await?;}
        let heading=if self.game.driving{self.game.car.h}else{self.game.walker.h+self.game.orbit_yaw};
        let forward=head.transform_vector3(-DVec3::Z);
        let head_heading=(-forward.z).atan2(forward.x)-std::f64::consts::FRAC_PI_2;
        let anchor_heading=heading-head_heading;
        self.xr_graphics=Some(Box::new(Graphics{gpu,eye_frames:0,view:self.game.view,origin:head.w_axis.truncate(),foot_heading:anchor_heading,anchor_heading,head_heading,seat_turn:0.,driving:self.game.driving}));
        self.game.view=View::Eye;
        Ok(())
    }
    fn draw_xr_eye(&mut self,projection:js_sys::Float32Array,eye:js_sys::Float32Array,width:u32,height:u32)->Result<()>{
        let projection=matrix(&projection)?;
        ensure!(projection.determinant().abs()>1e-10,"singular XR projection");
        let eye=transform(&eye)?;
        let base=self.game.camera(&crate::source::View::new(self.source.as_ref(),&self.mvp),0.);
        let x=self.xr_graphics.as_mut().context("XR renderer absent")?;
        ensure!(width>0&&height>0&&width<=x.gpu.config.width&&height<=x.gpu.config.height,"invalid XR viewport");
        x.gpu.renderer.poll_device_loss()?;
        let anchor=DMat4::from_translation(base.eye.into())*DMat4::from_quat(DQuat::from_rotation_y(x.anchor_heading-std::f64::consts::FRAC_PI_2))*DMat4::from_translation(-x.origin);
        let world_eye=anchor*eye;
        // XR projection uses OpenGL clip depth. wgpu then performs its own
        // backend conversion; do this once, preserving the actual XR frustum.
        let depth=DMat4::from_cols_array(&[1.,0.,0.,0.,0.,1.,0.,0.,0.,0.,0.5,0.,0.,0.,0.5,1.]);
        let matrix=(depth*projection*world_eye.inverse()).as_mat4().to_cols_array_2d();
        let p=world_eye.w_axis;
        let uniform=sop_render::CameraUniform{view_projection:matrix,eye:[p.x as f32,p.y as f32,p.z as f32,1.]};
        match x.gpu.surface.get_current_texture(){
            wgpu::CurrentSurfaceTexture::Success(output)|wgpu::CurrentSurfaceTexture::Suboptimal(output)=>{
                let view=output.texture.create_view(&wgpu::TextureViewDescriptor{format:Some(x.gpu.renderer.format),..Default::default()});
                x.gpu.renderer.draw_projected_frame(&view,x.gpu.depth.as_ref().context("XR depth")?,uniform,width,height,None);
                x.gpu.renderer.queue.present(output);x.eye_frames+=1;
            }
            _=>bail!("XR canvas is unavailable"),
        }
        Ok(())
    }
}
