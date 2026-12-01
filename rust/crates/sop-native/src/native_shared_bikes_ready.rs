//! No caller-provided ready bit. Borrow the actual currently installed cycle,
//! crank and SELF consumers and authenticate their retained FigureKit owner.
use crate::{
    native_cycle_view::{CycleAssets, Ready},
    native_shared_bikes::{Error, StockReady},
};
use sop_render::Renderer;
use sop_world::models::Model;
pub struct Pictures<'a> {
    pub renderer: Option<&'a Renderer>,
    pub assets: &'a CycleAssets,
    pub model: &'a Model,
}
impl Pictures<'_> {
    pub fn ready(&self) -> Result<(), Error> {
        if !self.assets.owns(self.model) {
            return Err(Error::Identity);
        }
        let renderer = self.renderer.ok_or(Error::Unready)?;
        let ready = Ready::from_renderer(renderer);
        if !ready.basic() || !renderer.hatch_active() || !renderer.detailed_avatar_active() {
            return Err(Error::Unready);
        }
        Ok(())
    }
}
impl StockReady for Pictures<'_> {
    fn bike(&mut self, paint: &str) -> Result<(), Error> {
        if !self.assets.owns(self.model) {
            return Err(Error::Identity);
        }
        if paint.len() != 7
            || !paint.starts_with('#')
            || !paint.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            return Err(Error::Invalid);
        }
        self.ready()
    }
}
