//! Admission borrows the same real FigureKit, Model and installed GPU bank used
//! to draw the actual Crowd. A cycle gameplay flag is never a rendering proof.
use crate::native_mission_passenger::RenderReady;
use sop_core::{crowd::Person, taxi_mission::Error};
use sop_render::Renderer;
use sop_world::models::{
    Model, ModelIdentity, avatar::AvatarLook, figure_parts::PreparedFigureParts,
};

pub struct Pictures<'a> {
    pub renderer: Option<&'a Renderer>,
    pub model: &'a Model,
    pub figures: &'a PreparedFigureParts,
}
impl RenderReady for Pictures<'_> {
    fn admission_owner(&self) -> Option<ModelIdentity> {
        self.figures.owns(self.model).then(|| self.model.identity())
    }
    fn retained_person(&mut self, owner: &ModelIdentity, person: &Person) -> bool {
        if self.renderer.is_some_and(Renderer::simple_people_ready) {
            return false;
        }
        let look = person.appearance.look;
        self.model.owns(owner)
            && self.figures.owns(self.model)
            && look.hex.iter().all(|&v| v <= 0xffffff)
            && AvatarLook::from_hex(look.hex, look.sleeves).is_ok_and(|v| v.validate().is_ok())
    }
    fn preflight(&mut self) -> Result<(), Error> {
        if self.renderer.is_none_or(|r| !r.simple_people_ready()) || !self.figures.owns(self.model)
        {
            return Err(Error::Unready("actual all-Look Crowd renderer"));
        }
        Ok(())
    }
    fn person(&mut self, person: &Person) -> bool {
        let look = person.appearance.look;
        self.preflight().is_ok()
            && look.hex.iter().all(|&v| v <= 0xffffff)
            && AvatarLook::from_hex(look.hex, look.sleeves)
                .is_ok_and(|converted| converted.validate().is_ok())
    }
    fn preflight_people(&mut self, required: usize) -> Result<(), Error> {
        self.preflight()?;
        let actual = self
            .renderer
            .and_then(Renderer::simple_people_status)
            .ok_or(Error::Unready("aggregate people renderer capacity"))?;
        if required > actual.capacity {
            return Err(Error::Unready("aggregate people renderer capacity"));
        }
        Ok(())
    }
}
