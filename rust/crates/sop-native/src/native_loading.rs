//! Source start progress. The preparation task lends its configured surface
//! and retained HUD to the event thread while preparing the next stage.
//! No simulation, readiness publication or diagnostics frame is involved.
use super::{App, Event, EventLoopProxy};
use anyhow::{Context, Result};
use sop_app::{
    load_progress::{self, Estimate, Progress, Stage},
    persistence::preferences::Lang,
};
use sop_render::{Renderer, loading_hud::LoadingHud};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;
use tokio::sync::oneshot;
use wgpu::CurrentSurfaceTexture as Texture;

type Kit = (wgpu::Surface<'static>, LoadingHud);
// The worker owns the only lasting strong reference. A cancelled worker
// retires its page even if no more window events arrive.
type Slot<T> = Mutex<Option<Result<T>>>;
pub(super) enum Surface {
    Ready(wgpu::Surface<'static>),
    Lent(Arc<Slot<Kit>>),
}
impl Surface {
    pub(super) async fn reclaim(self, renderer: &mut Renderer) -> Result<wgpu::Surface<'static>> {
        match self {
            Self::Ready(surface) => Ok(surface),
            Self::Lent(slot) => {
                let (surface, hud) = slot
                    .lock()
                    .await
                    .take()
                    .context("loading page already retired")??;
                renderer.return_loading_hud(hud);
                Ok(surface)
            }
        }
    }
}

fn repaint<T>(page: &Weak<Slot<T>>, draw: impl FnOnce(&mut T) -> Result<()>) {
    // A worker already reclaiming this page wins. Never block the event loop
    // on a handoff, or turn a failed presentation into successful adoption.
    if let Some(slot) = page.upgrade()
        && let Ok(mut guard) = slot.try_lock()
        && let Some(Ok(kit)) = guard.as_mut()
        && let Err(error) = draw(kit)
    {
        *guard = Some(Err(error));
    }
}
pub(super) struct Page {
    stage: Stage,
    kit: Kit,
    reply: oneshot::Sender<Result<Surface>>,
}

pub(super) async fn show(
    proxy: &EventLoopProxy<Event>,
    stage: Stage,
    renderer: &mut Renderer,
    surface: Surface,
    cold: &mut Option<crate::native_start_poster::Cold>,
) -> Result<Surface> {
    let surface = surface.reclaim(renderer).await?;
    if let Err(error) = crate::native_start_poster::install_if_ready(cold, renderer).await {
        renderer.release_start_poster();
        tracing::warn!(%error,"cold illustration unavailable");
    }
    renderer.upload_loading_poster().await?;
    let hud = renderer
        .take_loading_hud()
        .context("missing prepared foreground HUD")?;
    let (reply, rx) = oneshot::channel();
    proxy
        .send_event(Event::ColdPage(Box::new(Page {
            stage,
            kit: (surface, hud),
            reply,
        })))
        .map_err(|_| anyhow::anyhow!("window closed during loading"))?;
    rx.await.context("window retired loading page")?
}

fn label(stage: Stage, lang: Lang) -> &'static str {
    match (stage, lang == Lang::Cs) {
        (Stage::Map, false) => "Loading the map...",
        (Stage::Map, true) => "Načítání mapy...",
        (Stage::Graphics, false) => "Preparing graphics...",
        (Stage::Graphics, true) => "Příprava grafiky...",
        (Stage::Models, false) => "Loading people and vehicles...",
        (Stage::Models, true) => "Načítání lidí a vozidel...",
        (Stage::Streets | Stage::Move, false) => "Building the streets...",
        (Stage::Streets | Stage::Move, true) => "Stavba ulic...",
        (Stage::People, false) => "Bringing in the people...",
        (Stage::People, true) => "Přicházejí lidé...",
        (Stage::Setup | Stage::View, false) => "Preparing the view...",
        (Stage::Setup | Stage::View, true) => "Příprava obrazu...",
    }
}
pub(super) struct Loading {
    live: Weak<Slot<Kit>>,
    repaints: u32,
    progress: Progress,
    stage: Stage,
    pub(super) next: Instant,
    last: String,
    start: Instant,
}
impl Loading {
    pub fn new(start: Instant, prior: Option<&str>) -> Self {
        let mut progress = Progress::new(&load_progress::START, prior);
        progress.begin(Stage::Map, 0.);
        Self {
            live: Weak::new(),
            repaints: 0,
            progress,
            stage: Stage::Map,
            next: start,
            last: String::new(),
            start,
        }
    }
    fn ms(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1000.
    }
    fn update(&mut self, phase: Option<Stage>) -> Estimate {
        self.next = Instant::now() + Duration::from_millis(200);
        if let Some(stage) = phase {
            self.stage = stage;
            self.progress.begin(stage, self.ms())
        } else {
            self.progress.tick(self.ms())
        }
    }
}
fn percent(share: f64) -> u32 {
    (share.clamp(0., 1.) * 100.).floor() as u32
}
fn stage_rows(stage: Stage, lang: Lang, share: f64) -> [String; 5] {
    let n = load_progress::START
        .iter()
        .position(|&s| s == stage)
        .expect("cold stage")
        + 1;
    let total = load_progress::START.len();
    let loading = if lang == Lang::Cs {
        "NAČÍTÁNÍ"
    } else {
        "LOADING"
    };
    [
        "STREETS OF PRAGUE".into(),
        String::new(),
        label(stage, lang).to_uppercase(),
        String::new(),
        format!("{loading} {} %   {n}/{total}", percent(share)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stage_repaints_stop_on_handback_failure_or_cancellation() {
        let owner = Arc::new(Mutex::new(Some(Ok(1))));
        let page = Arc::downgrade(&owner);
        repaint(&page, |n| {
            *n += 1;
            Ok(())
        });
        let mut handback = owner.try_lock().unwrap();
        repaint(&page, |_| panic!("already reclaiming"));
        assert_eq!(handback.take().unwrap().unwrap(), 2);
        drop(handback);
        repaint(&page, |_| panic!("already returned"));
        *owner.try_lock().unwrap() = Some(Ok(3));
        repaint(&page, |_| anyhow::bail!("lost"));
        repaint(&page, |_| panic!("lost surface"));
        assert!(owner.try_lock().unwrap().take().unwrap().is_err());
        drop(owner);
        repaint(&page, |_| panic!("cancelled"));
        assert!(page.upgrade().is_none());
    }
    #[test]
    fn stage_card_tracks_work_without_claiming_the_game_is_ready() {
        for lang in [Lang::Cs, Lang::En] {
            for (i, &phase) in load_progress::START.iter().enumerate() {
                let rows = stage_rows(phase, lang, 0.359);
                assert!(rows.iter().all(|s| s.chars().count() <= 32));
                assert!(rows[4].contains("35 %"));
                assert!(rows[4].starts_with(if lang == Lang::Cs {
                    "NAČÍTÁNÍ"
                } else {
                    "LOADING"
                }));
                assert!(rows[4].ends_with(&format!("{}/6", i + 1)));
                assert!(!rows[2].is_empty());
            }
        }
    }
}

impl App {
    pub(super) fn loading_rows(&mut self, stage: Option<Stage>) -> Option<([String; 5], f32)> {
        let load = self.loading_page.as_mut()?;
        let w = self.window.as_ref()?;
        if self.suspended || self.exit_requested || self.generation != 0 {
            return None;
        }
        if stage.is_none() && Instant::now() < load.next {
            return None;
        }
        let estimate = load.update(stage);
        let lang = self.pause_menu.status().language;
        let name = label(load.stage, lang);
        let pct = percent(estimate.share);
        let time = load_progress::left_label(estimate.seconds, lang);
        let title = format!("Streets of Prague | {name} {pct} %  {time}");
        if load.last != title {
            w.set_title(&title);
            load.last = title;
        }
        (stage.is_some() || load.live.strong_count() > 0).then(|| {
            (
                stage_rows(load.stage, lang, estimate.share),
                estimate.share as f32,
            )
        })
    }
    fn present_loading(
        &mut self,
        (surface, hud): &mut Kit,
        stage: Option<Stage>,
        (rows, share): ([String; 5], f32),
    ) -> Result<()> {
        if !self.suspended
            && !self.occluded
            && self
                .window
                .as_ref()
                .is_some_and(|w| w.is_minimized() != Some(true))
        {
            match surface.get_current_texture() {
                Texture::Success(frame) | Texture::Suboptimal(frame) => {
                    let picture =
                        self.poster_picture([frame.texture.width(), frame.texture.height()])?;
                    let illustrated = hud.present(
                        frame,
                        &rows,
                        picture,
                        self.pause_menu.status().language == Lang::Cs,
                        share,
                    );
                    if let Some(stage) = stage {
                        tracing::info!(?stage, share, illustrated, "cold loading page presented");
                    } else if let Some(load) = self.loading_page.as_mut() {
                        load.repaints += 1;
                    }
                }
                Texture::Timeout | Texture::Occluded | Texture::Outdated => {}
                Texture::Lost | Texture::Validation => {
                    anyhow::bail!("loading surface failed during {stage:?}")
                }
            }
        }
        Ok(())
    }
    pub(super) fn tick_loading(&mut self) {
        if let Some(rows) = self.loading_rows(None)
            && let Some(load) = &self.loading_page
        {
            let page = load.live.clone();
            repaint(&page, |kit| self.present_loading(kit, None, rows));
        }
    }
    pub(super) fn cold_page(&mut self, page: Page) {
        let Page {
            stage,
            mut kit,
            reply,
        } = page;
        let result = (|| -> Result<Surface> {
            if let Some(rows) = self.loading_rows(Some(stage)) {
                self.present_loading(&mut kit, Some(stage), rows)?;
            }
            let slot = Arc::new(Mutex::new(Some(Ok(kit))));
            if let Some(load) = self.loading_page.as_mut() {
                load.live = Arc::downgrade(&slot);
            }
            Ok(Surface::Lent(slot))
        })();
        let _ = reply.send(result);
    }
    pub(super) fn finish_loading_page(&mut self) {
        if let Some(mut load) = self.loading_page.take()
            && self.generation == 0
        {
            load.progress.finish(load.ms());
            tracing::info!(repaints = load.repaints, "cold loading progress complete");
            self.audio_preferences.save_load_times(&load.progress);
        }
    }
}
