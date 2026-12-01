//! Admission proof over the actual installed bag consumers. It never mutates
//! gameplay, replays a carry receipt, or substitutes readiness for an owner.
use crate::{
    native_mission_runtime::{CarryReady, CourierMode},
    native_motion_bridge::cycles::NativeCycleContacts,
};
use sop_core::{
    driving::cycle::bags::BagColour,
    play::{Game, View},
    taxi_mission::Error,
};
use sop_render::Renderer;

pub struct Ready<'a> {
    renderer: Option<&'a Renderer>,
    interactions: bool,
}
impl<'a> Ready<'a> {
    pub fn from_owners(
        renderer: Option<&'a Renderer>,
        contacts: Option<&NativeCycleContacts>,
        interaction_installed: bool,
    ) -> Self {
        Self {
            renderer,
            interactions: interaction_installed
                && contacts.is_some_and(|c| c.bag_interaction_ready()),
        }
    }
}
impl CarryReady for Ready<'_> {
    fn preflight(&mut self, _colour: BagColour) -> Result<(), Error> {
        if !self.interactions {
            return Err(Error::Unready("actual carried bag interaction owner"));
        }
        if !self.renderer.is_some_and(Renderer::ground_bags_ready) {
            return Err(Error::Unready(
                "actual four-colour Ground and Foot bag bank",
            ));
        }
        Ok(())
    }
}
pub fn mode(game: &Game) -> CourierMode {
    if !game.driving && game.view == View::Eye {
        CourierMode::SourceFootEye
    } else {
        CourierMode::Classic
    }
}
