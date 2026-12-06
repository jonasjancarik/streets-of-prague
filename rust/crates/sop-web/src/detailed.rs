//! Actual shared Source controller/car picture; no gameplay or second mover.
use anyhow::{Context, Result};
use sop_app::mvp::Mvp;
use sop_core::{
    Camera,
    play::{Game, Ground, View},
};
use sop_render::{
    Renderer,
    hatch::{HatchAppearance, HatchMotion, HatchPose},
};
use sop_world::models::avatar::{AvatarController, AvatarSeat, AvatarVisualInput, PreparedAvatar};
pub struct State {
    character: u8,
    controller: AvatarController,
    motion: HatchMotion,
    pose: Option<HatchPose>,
    external:Option<sop_render::hatch::ExternalWheels>,
    original_present:bool,
    idle: sop_core::random::SessionRandom,
}
pub(crate) fn candidate_bytes(mvp:&Mvp)->usize{
    if mvp.detailed_avatar.is_some(){std::mem::size_of::<State>()+PreparedAvatar::CONTROLLER_BYTES}else{0}
}
pub fn cpu_bytes(mvp: &Mvp) -> usize {
    mvp.detailed_avatar.as_ref().map_or(0, |p| {
        p.retained_bytes() + PreparedAvatar::CONTROLLER_BYTES + std::mem::size_of::<State>()
            - std::mem::size_of::<AvatarController>()
    }) + mvp.formed_hatch.as_ref().map_or(0, |p| p.retained_bytes())
        + mvp.driver_seats.as_ref().map_or(0, |p| p.retained_bytes())
        + if mvp.detailed_avatar.is_some() {
            sop_world::models::meshopt_browser::CODEC_RETAINED_BYTES
        } else {
            0
        }
}
pub fn gpu_bytes(mvp: &Mvp) -> Result<usize> {
    let Some(avatar) = mvp.detailed_avatar.as_ref() else {
        return Ok(0);
    };
    let mut limits = wgpu::Limits::downlevel_webgl2_defaults();
    limits.max_texture_dimension_2d = 4096;
    let avatar = sop_render::avatar::validate_source(avatar, &limits)?.total();
    let hatch = sop_render::hatch::source_gpu_bytes(
        mvp.formed_hatch.as_ref().context("detailed Hatch absent")?,
    )?;
    Ok(usize::try_from(avatar + hatch)?)
}
impl State {
    pub fn new(mvp: &Mvp, game: &Game) -> Result<Option<Self>> {
        let Some(source) = mvp.detailed_avatar.as_ref() else {
            return Ok(None);
        };
        Ok(Some(Self {
            character: source.source.choice.index() as u8,
            controller: source.controller(0, 0)?,
            motion: HatchMotion::new(
                &mvp.formed_hatch
                    .as_ref()
                    .context("detailed Hatch source")?
                    .fittings,
                [game.car.x, game.car.y],
            )?,
            pose: None,external:None,original_present:true,
            idle: Default::default(),
        }))
    }
    /// Actual cold stock publication resets only its visual wheel origin.
    /// Recovery retains this owner; ordinary frames never restart it.
    pub fn reset_original(&mut self,mvp:&Mvp,car:&sop_core::driving::Car)->Result<()>{
        self.motion=HatchMotion::new(&mvp.formed_hatch.as_ref().context("same Original Hatch bank")?.fittings,[car.x,car.y])?;
        self.pose=None;self.external=None;Ok(())
    }
    pub fn update(
        &mut self,
        mvp: &Mvp,
        game: &Game,
        ground: &impl Ground,
        camera: Camera,
        dt: f64,
        night: bool,
    ) -> Result<()> {
        self.update_with_owner(mvp,game,ground,camera,dt,night,None)
    }
    #[allow(clippy::too_many_arguments,reason="Actual same-frame source foreground and owned seat inputs")]
    pub fn update_with_owner(&mut self,mvp:&Mvp,game:&Game,ground:&impl Ground,camera:Camera,dt:f64,night:bool,owned:Option<(&crate::van::Owner,&crate::van::Assets)>)->Result<()> {
        self.update_with_areas(mvp,game,ground,camera,dt,night,owned,&mut|_,_,lamps|Ok(lamps))
    }
    #[allow(clippy::too_many_arguments,reason="Same Source pose/controller and accepted per-body area classifier")]
    pub fn update_with_areas(&mut self,mvp:&Mvp,game:&Game,ground:&impl Ground,camera:Camera,dt:f64,night:bool,owned:Option<(&crate::van::Owner,&crate::van::Assets)>,area:&mut impl FnMut(u64,[f64;2],u32)->Result<u32>)->Result<()> {
        let bodies=owned.map(|(owner,_)|owner.body_frame(game,ground,night)).transpose()?;
        let frame=bodies.as_ref().map_or_else(||sop_core::presentation::try_extract(game,ground).map_err(|e|anyhow::anyhow!("detailed foreground support: {e:?}")),|b|Ok(b.frame))?;
        let mounted=bodies.as_ref().and_then(|b|b.cycle);
        let car = owned.map_or(&game.car,|(owner,_)|owner.player.original_storage(game).0);
        let formed = mvp.formed_hatch.as_ref().context("formed source")?;
        let on = car.burnt != Some(true) && night && (game.driving && owned.is_none_or(|(o,_)|o.player.city_id().is_none()) || car.speed() >= 0.5);
        let lamps = if car.burnt == Some(true) { 128 } else { 0 }
            + u32::from(car.damage_state().map_or(0, |d| d.broken()))
            + if on { 16 } else { 0 }
            + if car.braking && game.driving && owned.is_none_or(|(o,_)|o.player.city_id().is_none()) {
                64
            } else if on {
                32
            } else {
                0
            };
        self.original_present=owned.is_none_or(|(o,_)|o.player.original_present());
        if self.original_present {
        let wheels=if let Some(e)=car.external_motion{
            self.motion.external([car.x,car.y],car.steer,e.wheel_rotation[0])?
        }else{self.motion.update([car.x,car.y],car.h,car.steer,car.travel)?};
        self.external=car.external_motion.map(|e|sop_render::hatch::ExternalWheels::from_readback(
            e.wheel_rotation.map(|r|r-self.motion.external_offset().unwrap_or(0.)),car.travel,e.wheel_steering)).transpose()?;
        let lamps=area(crate::native_car_environment::ORIGINAL_HATCH,[car.x,car.y],lamps)?;
        self.pose = Some(HatchPose::new(
            frame.actors[1].transform.render_matrix(),
            HatchAppearance::from_hex(owned.and_then(|(o,_)|o.player.original_paint()).unwrap_or(&mvp.car_paint), lamps)?,
            frame.actors[1].animation.door_angles,
            wheels,
        )?);
        }
        let prepared = mvp
            .detailed_avatar
            .as_ref()
            .context("detailed avatar source")?;
        if game.view == View::Overhead {
            self.controller.release(&prepared.source)?;
            return Ok(());
        }
        let seat = if mounted.is_some(){None}else if game.driving && let Some((owner,assets))=owned && owner.player.city_id().is_some() {
            owner.avatar_seat(assets,mvp.driver_seats.as_ref().context("owned SELF donor seats")?)?
        } else if game.driving {
            let l = &formed.fittings.cabin_layout;
            Some(AvatarSeat {
                seat: mvp
                    .driver_seats
                    .as_ref()
                    .context("source driver seats")?
                    .seat(
                        &formed.fittings,
                        self.motion.registration(),
                        false,
                        frame.actors[1].transform.render_matrix_f64(),
                        Some(
                            sop_render::near_city_cars::dents::Dents::from_car(car).seat(
                                l[9] - 0.14,
                                l[3] + 0.205,
                                -l[10],
                                l[5],
                            )?,
                        ),
                    )?,
                door: [0.; 2],
                elapsed: 0.,
                duration: 0.62,
            })
        } else {
            None
        };
        let forward = (glam::DVec3::from_array(camera.target)
            - glam::DVec3::from_array(camera.eye))
        .normalize();
        let view = if mounted.is_some(){game.car_support.view(ground)}else{game.walker_support.view(ground)};
        let mut floor = |x: f64, z: f64| {
            if ground.ready(x, -z) {
                view.height(x, -z)
            } else {
                f64::NAN
            }
        };
        self.controller.update_with_idle_choice(
            &prepared.source,
            &prepared.clips,
            AvatarVisualInput {
                target: frame.actors[0].transform.render_matrix_f64(),
                action: mounted.map_or_else(||sop_app::player_visual::action(game),|c|c.action()),
                seat,
                dt,
                camera_forward: forward.to_array(),
                idle_choice: 0.,
            },
            Some(&mut floor),
            &mut || {
                sop_world::models::avatar::AvatarIdleDraw::new(self.idle.draw())
                    .expect("independent visual RNG")
            },
        )?;
        Ok(())
    }
    pub async fn prepare_gpu(&self, mvp: &Mvp, renderer: &mut Renderer) -> Result<()> {
        let source = mvp.detailed_avatar.as_ref().context("detailed source")?;
        let ready = renderer.prepare_avatar(source).await?;
        renderer.install_avatar(ready, &source.source, &source.pose(&self.controller)?)?;
        let formed = mvp.formed_hatch.as_ref().context("formed source")?;
        let ready = renderer.prepare_hatch(formed).await?;
        if self.original_present {
            renderer.install_hatch(ready,&formed.model,self.pose.as_ref().context("actual initial Hatch pose")?)?;
        }else{
            // City Hatch consumers still use this genuine immutable bank. No
            // nonexistent Original pose or draw is fabricated for recovery.
            renderer.install_hatch_unposed(ready,&formed.model)?;
        }
        renderer.wait_source_preparation().await?;
        anyhow::ensure!(
            renderer.retained_hatch_bytes() + renderer.retained_detailed_avatar_bytes()
                <= gpu_bytes(mvp)? as u64,
            "detailed GPU recipe invoice"
        );
        Ok(())
    }
    pub fn publish(&self, mvp: &Mvp, game: &Game, renderer: &mut Renderer) -> Result<()> {
        self.publish_with_original(mvp,&game.car,game,renderer)
    }
    pub fn publish_with_original(&self,mvp:&Mvp,original:&sop_core::driving::Car,game:&Game,renderer:&mut Renderer)->Result<()> {
        let formed = mvp.formed_hatch.as_ref().context("formed source")?;
        if self.original_present{renderer.hatch_pose_with_damage(
            &formed.model,
            self.pose.as_ref().context("actual Hatch pose")?,
            self.external,
            sop_render::near_city_cars::dents::Dents::from_car(original),
        )?;}
        let source = mvp.detailed_avatar.as_ref().context("detailed source")?;
        if game.view == View::Overhead {
            renderer.detailed_avatar_visible(false)?;
        } else {
            renderer.avatar_pose(&source.source, &source.pose(&self.controller)?)?;
            renderer.detailed_avatar_visible(true)?;
        }
        Ok(())
    }
    /// Readonly receipt: the formed Original Hatch pose this owner hands to
    /// the renderer in `publish*` this frame (None while it draws no Original).
    pub fn hatch_pose_model(&self) -> Option<[[f32; 4]; 4]> {
        self.original_present.then_some(())?;
        self.pose.map(|p| p.model)
    }
    pub fn ready(&self,renderer:&Renderer)->bool{renderer.hatch_active()&&(!self.original_present||renderer.hatch_pose_ready())&&renderer.detailed_avatar_active()}
    pub fn status(&self) -> serde_json::Value {
        let s = self.controller.state();
        serde_json::json!({"original_present":self.original_present,"character":self.character,"registration":self.motion.registration(),"phase":s.phase,"phone":s.phone_visible,"pose_ready":self.pose.is_some(),"source_area":self.pose.map(|p|sop_render::car_environment::frame::unpack_area(p.paint[3]as u32)),"idle_draws":self.idle.draws()})
    }
}
