//! Immutable Charles Bridge pipeline recipes. No geometry, textures, queue,
//! world or simulation state is needed to compile these on a loading worker.
use crate::{Renderer, charles_statues, charles_stone};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

pub struct Compiler {
    pub(crate) device: wgpu::Device,
    pub(crate) camera_layout: wgpu::BindGroupLayout,
    pub(crate) atmosphere: wgpu::BindGroupLayout,
    pub(crate) deck: Option<[wgpu::BindGroupLayout; 3]>,
    pub(crate) quality: crate::shadow_quality::Quality,
    pub(crate) samples: u32,
    owner: Arc<()>,
    shared: Arc<()>,
}

pub struct Programs {
    key: Compiler,
    pub(crate) statues: charles_statues::Programs,
    pub(crate) stone: charles_stone::Programs,
}

impl Renderer {
    pub fn charles_compiler(&self) -> Result<Compiler> {
        let scene = self.source_scene.as_ref().context("Charles scene")?;
        self.check_source_owner(scene)?;
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("Charles atmosphere")?;
        let deck = match (&self.native_setts, &self.static_tram) {
            (Some(setts), Some(tram)) => Some([
                self.ground_mirror_layout()?.clone(),
                setts.layout.clone(),
                tram.layout.clone(),
            ]),
            _ => None,
        };
        Ok(Compiler {
            device: self.device.clone(),
            camera_layout: self.camera_layout.clone(),
            atmosphere: shared.layout.clone(),
            deck,
            quality: self.shadow_quality(),
            samples: scene.sample_count(),
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
        })
    }
}

impl Programs {
    pub fn current(&self, r: &Renderer) -> bool {
        let key = &self.key;
        Arc::ptr_eq(&key.owner, &r.lighting_owner)
            && r.shared_atmosphere
                .as_ref()
                .is_some_and(|s| Arc::ptr_eq(&key.shared, &s.token))
            && r.source_scene
                .as_ref()
                .is_some_and(|s| s.sample_count() == key.samples)
            && key.quality == r.shadow_quality()
            && key.deck.as_ref().is_some_and(|[ground, setts, tram]| {
                r.ground_mirror_layout()
                    .is_ok_and(|layout| layout == ground)
                    && r.native_setts.as_ref().is_some_and(|s| &s.layout == setts)
                    && r.static_tram.as_ref().is_some_and(|t| &t.layout == tram)
            })
    }

    pub(crate) fn check(&self, r: &Renderer) -> Result<()> {
        ensure!(self.current(r), "stale Charles pipeline owner");
        Ok(())
    }
}

impl Compiler {
    pub fn ready(&self) -> bool {
        self.deck.is_some()
    }

    pub async fn compile(self) -> Result<Programs> {
        let stone = charles_stone::shader()?;
        let setts = crate::static_tram::charles_setts_shader()?;
        let statues = charles_statues::shader()?;
        ensure!(
            statues.len() <= 1024 * 1024
                && (stone.len() + setts.len()) * 2
                    + 5 * 1024 * 512 * 4
                    + charles_stone::CPU_ALLOWANCE_BYTES
                    < charles_stone::PREPARATION_BYTES,
            "Charles shader budget"
        );
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let result = self
            .statues(statues)
            .and_then(|a| self.stone(stone, setts).map(|b| (a, b)));
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Charles pipeline preparation {validation:?} {oom:?}"
        );
        let (statues, stone) = result?;
        Ok(Programs {
            key: self,
            statues,
            stone,
        })
    }
}
