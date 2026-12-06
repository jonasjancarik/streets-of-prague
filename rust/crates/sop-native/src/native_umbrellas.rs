//! Native adapters of the shared Source umbrella picture.
use crate::{native_crowd::NativeCrowd,native_crowd_view::CivilianView,native_weather};
use anyhow::{Context,Result};
use std::sync::Arc;
use sop_world::{MapIndex,models::umbrellas as source};
use sop_render::Renderer;
pub use crate::native_umbrella_picture::State;
impl State{
    #[allow(clippy::too_many_arguments,reason="Existing Native Source weather/rig picture adapter")]
    pub fn prepare(&mut self,crowd:&NativeCrowd,rig:Option<&CivilianView>,weather:&native_weather::State,rain:f64,life_size:bool,epoch:u32,map:&Arc<MapIndex>,renderer:&Renderer)->Result<()>{
        self.prepare_with(crowd,rain,life_size,epoch,map,renderer,&mut|x,y,h|weather.umbrella_sheltered(x,y,h),&mut|id|rig.map(|r|r.umbrella_hand(id)).transpose().map(Option::flatten))
    }
}
pub fn eligible(
    p: &crate::native_crowd::Pose,
    serial: u64,
    rain: f64,
    weather: &native_weather::State,
    street: bool,
) -> Result<bool> {
    source::eligible(p.state,serial,rain,street,||weather.umbrella_sheltered(p.x,p.y,p.transform.origin[2]+1.8))
}
pub fn rig_target(
    crowd: &NativeCrowd,
    view: &CivilianView,
    rain: f64,
    weather: &native_weather::State,
    street: bool,
) -> Result<Option<sop_core::city_identity::CityActorId>> {
    let p = crowd.poses().iter().find(|p| {
        p.appearance.group == 1 && p.appearance.person == 0 && view.ready_person_for_umbrella(p)
    });
    let Some(p) = p else {
        return Ok(None);
    };
    let serial = crowd
        .umbrella_serial(p.id)
        .context("actual rig umbrella serial absent")?;
    Ok(eligible(p, serial, rain, weather, street)?.then_some(p.id))
}
impl crate::App {
    pub(super) fn refresh_umbrella_picture(&mut self) -> Result<()> {
        if !self.options.source_atmosphere || !self.options.crowd || self.city_crowd.is_none() {
            if let Some(g) = &self.gpu {
                g.renderer.clear_umbrellas();
            }
            if let Some(s) = &mut self.streaming
                && let Some(u) = &mut s.umbrellas
            {
                u.clear();
            }
            return Ok(());
        }
        let held=self.population_picture_held()?;
        let life_size = self.render_life_size();
        let capacity = self.source_crowd_settings().capacity();
        let (Some(stream), Some(crowd), Some(gpu)) =
            (&mut self.streaming, &self.city_crowd, &self.gpu)
        else {
            return Ok(());
        };
        if held{if let Some(state)=&stream.umbrellas&&state.retained_for(self.scene_epoch,stream.index())&&gpu.renderer.umbrella_status().is_some(){state.reupload(self.scene_epoch,stream.index(),&gpu.renderer)?;}return Ok(());}
        if stream.umbrellas.is_none() {
            stream.umbrellas = Some(State::new(&stream.cache, capacity)?);
        }
        let map = Arc::clone(stream.index());
        let state = stream.umbrellas.as_mut().unwrap();
        let weather=self.weather.borrow();
        let result=state.prepare_with(crowd,self.progress.weather.conditions().rain,life_size,self.scene_epoch,&map,&gpu.renderer,
            &mut|x,y,h|weather.umbrella_sheltered(x,y,h),
            &mut|id|{
                if let Some(view)=&self.cycle_visuals&&let Some(revision)=crowd.contact_revision(id)&&let Some(hand)=view.natural_umbrella_hand(id,revision)?{return Ok(Some(hand));}
                self.crowd_visuals.as_ref().map(|r|r.umbrella_hand(id)).transpose().map(Option::flatten)
            });
        state.error = result.as_ref().err().map(|e| format!("{e:#}"));
        result
    }
}
