//! Map-owned cosmetic Source glass receiver. No body, source-page residency,
//! independent clock or RNG. One bounded current-pose upload on normal refresh.
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    stop_shelters::chips::Chips,
    streaming::{Cache, TemporaryCpu},
};
use std::{
    collections::VecDeque,
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(serde::Serialize)]
struct Receipt {
    source: crate::audio::crash::ShelterKey,
    sequence: u64,
    speed: f64,
    point: [f64; 3],
    crumbs: u16,
    emitted: bool,
    delivery: Option<String>,
}
pub struct State {
    map: Weak<MapIndex>,
    epoch: Option<u32>,
    chips: Chips,
    shared_emitted: u64,
    recent: VecDeque<Receipt>,
    total: u64,
    pub error: Option<String>,
    _charge: TemporaryCpu,
}
impl State {
    pub fn new<T>(cache: &Cache<T>, map: &Arc<MapIndex>) -> Result<Self> {
        // Includes the actual CPU geometry buffer and all bounded event text.
        let bytes = Self::allocation_bytes();
        let charge = cache
            .reserve_temporary_cpu(bytes)
            .context("Source shelter cosmetic map budget")?;
        let chips = Chips::new()?;
        let recent = VecDeque::with_capacity(16);
        ensure!(
            chips.retained_bytes() <= Chips::allocation_bytes() && recent.capacity() == 16,
            "Source cosmetic bounded allocation"
        );
        Ok(Self {
            map: Arc::downgrade(map),
            epoch: None,
            chips,
            shared_emitted: 0,
            recent,
            total: 0,
            error: None,
            _charge: charge,
        })
    }
    fn allocation_bytes() -> usize {
        size_of::<Self>() + Chips::allocation_bytes() - size_of::<Chips>()
            + 16 * (size_of::<Receipt>() + 256)
    }
    fn epoch(&mut self, epoch: u32) {
        if self.epoch != Some(epoch) {
            self.chips.clear();
            self.shared_emitted = 0;
            self.recent.clear();
            self.total = 0;
            self.epoch = Some(epoch);
            self.error = None;
        }
    }
    #[cfg(feature = "rapier-physics")]
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual sealed Scene event, map ground, camera and the existing RNG/audio owners"
    )]
    pub fn shatter(
        &mut self,
        epoch: u32,
        sequence: u64,
        hit: &crate::native_physics::shelters::Shatter,
        centre: [f64;2],
        particles: Option<&mut crate::native_fire_particles::Particles>,
        paint:Option<&str>,
        (impact, ground): (f64, f64),
        events: &mut crate::native_audio::Events,
        listener: crate::audio::PassingListener,
        sound: Option<&mut crate::audio::Sound>,
        random: &mut sop_core::random::SessionRandom,
    ) -> Result<()> {
        self.epoch(epoch);
        let world = hit.world().context("actual shelter event World lifetime")?;
        ensure!(
            self.map.ptr_eq(&Arc::downgrade(&world.index)),
            "actual shelter map owner"
        );
        let source = world
            .shelters
            .as_ref()
            .context("actual shelter prepared owner")?;
        ensure!(
            source.owns(&world) && source.tile() == hit.ticket.tile,
            "actual shelter full Source owner"
        );
        let pane = source
            .panes()
            .get(hit.pane as usize)
            .context("actual shelter pane identity")?;
        // The sealed Scene receipt already retains its actual Source ground;
        // an unrelated visual-cache retirement cannot erase that evidence.
        ensure!(
            pane.broken() && impact.is_finite() && ground.is_finite(),
            "actual shatter and Source ground"
        );
        let key = crate::audio::crash::ShelterKey {
            epoch,
            tile: [hit.ticket.tile.0, hit.ticket.tile.1],
            row: pane.row,
            digest: source.digest(),
        };
        let delivery = events
            .shelter_shatter(key, hit.speed, hit.point, listener, sound)
            .map_err(anyhow::Error::msg)?;
        let near = (hit.point[0] - centre[0]).hypot(-hit.point[2] - centre[1]) < 160.;
        if near {
            let point = [hit.point[0], -hit.point[2], ground];
            if let Some(particles) = particles {
                // Source orders the impact before the glass spill. Both compete
                // with loose furniture and car debris in the same 900-chip FIFO.
                particles.panel(hit, impact, paint, &mut || random.draw());
                particles.spill_pane(point, hit.velocity, hit.crumbs, random)?;
                self.shared_emitted = self.shared_emitted.checked_add(u64::from(hit.crumbs))
                    .context("shelter chip count")?;
            } else {
                // Standalone shelter scenes have no fire/debris owner.
                self.chips.spill(point, hit.velocity, hit.crumbs, || random.draw())?;
            }
        }
        if self.recent.len() == 16 {
            self.recent.pop_front();
        }
        let delivery = delivery.map(|s| format!("{s:?}"));
        ensure!(
            delivery.as_ref().is_none_or(|s| s.capacity() <= 256),
            "shelter audio receipt text"
        );
        self.recent.push_back(Receipt {
            source: key,
            sequence,
            speed: hit.speed,
            point: hit.point,
            crumbs: hit.crumbs,
            emitted: near,
            delivery,
        });
        self.total = self.total.checked_add(1).context("shelter event count")?;
        Ok(())
    }
    pub fn advance(
        &mut self,
        epoch: u32,
        dt: f64,
        ground: impl FnMut(f64, f64) -> f64,
    ) -> Result<()> {
        self.epoch(epoch);
        ensure!(
            self.map.strong_count() > 0,
            "actual shelter cosmetic map lifetime"
        );
        self.chips.update(dt, ground)
    }
    pub fn refresh(
        &mut self,
        epoch: u32,
        camera: sop_core::Camera,
        aspect: f32,
        renderer: &mut sop_render::Renderer,
    ) -> Result<()> {
        self.epoch(epoch);
        ensure!(
            self.map.strong_count() > 0,
            "actual shelter cosmetic map lifetime"
        );
        renderer.update_shelter_chips(self.chips.vertices(camera), camera, aspect)
    }
    pub fn status(&self, particles: Option<&crate::native_fire_particles::Particles>) -> serde_json::Value {
        let panes = particles.map_or(0, |p| p.pane_count());
        serde_json::json!({"error":self.error,"epoch":self.epoch,"capacity":900,"active":self.chips.count()+panes,"shared_active":panes,"emitted":self.chips.emitted()+self.shared_emitted,"observed":self.total,"cpu_reserved_bytes":Self::allocation_bytes(),"cpu_pool_bytes":self.chips.retained_bytes(),"gpu_vertices_bytes":900*18*40,"recent":self.recent})
    }
}
