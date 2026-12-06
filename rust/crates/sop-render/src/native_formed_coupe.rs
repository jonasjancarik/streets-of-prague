//! Installed ownership and parent draw routing. No I/O, poses or clocks here.
#[cfg(not(target_arch="wasm32"))]
crate::antialiasing::visit::fields!(Installed; ready);
use crate::{CameraUniform, Renderer, diagnostics::DrawStats, formed_coupe::ReadyFormedCoupe};
use anyhow::{Result, ensure};
use sop_world::models::formed_coupe::PreparedFormedCoupe;
use std::{mem::size_of, sync::Arc};
pub(super) struct Installed {
    pub ready: ReadyFormedCoupe,
    pub source: Arc<PreparedFormedCoupe>,
}
impl Installed {
    pub fn check(&self, r: &Renderer) -> Result<()> {
        self.ready.check(r, &self.source)
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub active: bool,
    pub instances: u32,
    pub samples: u32,
    pub profile: crate::formed_sedan::Profile,
    pub source_profile: crate::source_scene::SourceProfile,
    pub shared_registration_bytes: u64,
}
impl Renderer {
    pub fn install_formed_coupe(
        &mut self,
        source: Arc<PreparedFormedCoupe>,
        ready: ReadyFormedCoupe,
    ) -> Result<()> {
        ensure!(
            self.formed_coupe.is_none(),
            "clear formed Coupe before explicit replacement"
        );
        ready.check(self, &source)?;
        self.near_city_cars.as_mut().unwrap().clear_formed_coupe();
        self.formed_coupe = Some(Installed { ready, source });
        Ok(())
    }
    pub fn clear_formed_coupe(&mut self) {
        self.formed_coupe = None;
        if let Some(n) = &mut self.near_city_cars {
            n.clear_formed_coupe();
        }
    }
    pub fn formed_coupe_ready(&self) -> bool {
        self.formed_coupe
            .as_ref()
            .is_some_and(|p| p.check(self).is_ok())
    }
    pub fn formed_coupe_owns(&self, s: &PreparedFormedCoupe) -> bool {
        self.formed_coupe
            .as_ref()
            .is_some_and(|p| p.ready.owns(s) && p.check(self).is_ok())
    }
    pub fn formed_coupe_instance_count(&self) -> u32 {
        match (&self.formed_coupe, &self.near_city_cars) {
            (Some(p), Some(n)) if n.formed_coupe_active() => p.ready.instance_count(n).unwrap_or(0),
            _ => 0,
        }
    }
    pub fn formed_coupe_status(&self) -> Option<Status> {
        self.formed_coupe.as_ref().map(|p| Status {
            active: self
                .near_city_cars
                .as_ref()
                .is_some_and(|n| n.formed_coupe_active()),
            instances: self.formed_coupe_instance_count(),
            samples: p.ready.sample_count(),
            profile: p.ready.profile(),
            source_profile: p.ready.source_profile(),
            shared_registration_bytes: p.ready.shared_registration_bytes(),
        })
    }
    pub fn retained_formed_coupe_bytes(&self) -> u64 {
        self.retained_formed_coupe_buffer_bytes() + self.retained_formed_coupe_texture_bytes()
    }
    pub fn retained_formed_coupe_buffer_bytes(&self) -> u64 {
        self.formed_coupe
            .as_ref()
            .map_or(0, |p| p.ready.buffer_bytes())
    }
    pub fn retained_formed_coupe_texture_bytes(&self) -> u64 {
        0
    }
    pub fn retained_formed_coupe_cpu_bytes(&self) -> usize {
        self.formed_coupe.as_ref().map_or(0, |p| {
            size_of::<Installed>() - size_of::<ReadyFormedCoupe>() + p.ready.retained_cpu_bytes()
        })
    }
    /// The immutable source is shared with App; charge its payload once.
    pub fn formed_coupe_source_cpu_bytes(&self) -> usize {
        self.formed_coupe
            .as_ref()
            .map_or(0, |p| p.source.retained_bytes())
    }
    pub(crate) fn clear_formed_coupe_draws(&mut self) {
        if let Some(p) = &mut self.formed_coupe {
            p.ready.clear();
        }
        if let Some(n) = &mut self.near_city_cars {
            n.clear_formed_coupe();
        }
    }
    pub(crate) fn check_formed_coupe_source(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(p) = &self.formed_coupe {
            p.check(self)?;
            if self
                .near_city_cars
                .as_ref()
                .is_some_and(|n| n.formed_coupe_active())
            {
                p.ready.check_camera(self, camera)?;
            }
        }
        Ok(())
    }
    pub(crate) fn draw_formed_coupe<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        glass: bool,
    ) -> bool {
        let (Some(p), Some(n)) = (&self.formed_coupe, &self.near_city_cars) else {
            return false;
        };
        if !n.formed_coupe_active() {
            return false;
        }
        let drawn = p.ready.draw(pass, n, glass);
        stats.actor_draws += drawn.draws;
        stats.near_city_car_draws += drawn.draws;
        stats.formed_coupe_draws += drawn.draws;
        if !glass {
            stats.formed_coupe_instances += drawn.instances;
        }
        stats.triangles += drawn.triangles;
        drawn.draws > 0
    }
}
