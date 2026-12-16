//! Source start progress. The preparation task lends its configured surface
//! and retained HUD to the event thread only at complete stage boundaries.
//! No simulation, readiness publication or diagnostics frame is involved.
use super::{App, Event, EventLoopProxy};
use anyhow::{Context, Result};
use sop_app::{
    load_progress::{self, Estimate, Progress, Stage},
    persistence::preferences::Lang,
};
use sop_render::{Renderer, loading_hud::LoadingHud};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;
use wgpu::CurrentSurfaceTexture as Texture;

type Kit = (wgpu::Surface<'static>, LoadingHud);
pub(super) struct Page {
    stage: Stage,
    kit: Kit,
    reply: oneshot::Sender<Result<Kit>>,
}

pub(super) async fn show(
    proxy: &EventLoopProxy<Event>,
    stage: Stage,
    renderer: &mut Renderer,
    surface: wgpu::Surface<'static>,
    cold: &mut Option<crate::native_start_poster::Cold>,
) -> Result<wgpu::Surface<'static>> {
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
    let (surface, hud) = rx.await.context("window retired loading page")??;
    renderer.return_loading_hud(hud);
    Ok(surface)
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
    let loading = if lang == Lang::Cs { "NAČÍTÁNÍ" } else { "LOADING" };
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
    fn stage_card_tracks_work_without_claiming_the_game_is_ready() {
        for lang in [Lang::Cs, Lang::En] {
            for (i, &phase) in load_progress::START.iter().enumerate() {
                let rows = stage_rows(phase, lang, 0.359);
                assert!(rows.iter().all(|s| s.chars().count() <= 32));
                assert!(rows[4].contains("35 %"));
                assert!(rows[4].starts_with(if lang == Lang::Cs { "NAČÍTÁNÍ" } else { "LOADING" }));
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
        // The title ticks every 200ms. A page is presented only on entering
        // a stage, so it shows the stage sequence, never a stale ETA.
        stage.map(|_| (stage_rows(load.stage, lang, estimate.share), estimate.share as f32))
    }
    pub(super) fn cold_page(&mut self, page: Page) {
        let Page {
            stage,
            kit: (surface, mut hud),
            reply,
        } = page;
        let result = (|| -> Result<Kit> {
            if let Some((rows, share)) = self.loading_rows(Some(stage))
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
                        tracing::info!(?stage, share, illustrated, "cold loading page presented");
                    }
                    Texture::Timeout | Texture::Occluded | Texture::Outdated => {}
                    Texture::Lost | Texture::Validation => {
                        anyhow::bail!("loading surface failed during {stage:?}")
                    }
                }
            }
            Ok((surface, hud))
        })();
        let _ = reply.send(result);
    }
    pub(super) fn finish_loading_page(&mut self) {
        if let Some(mut load) = self.loading_page.take()
            && self.generation == 0
        {
            load.progress.finish(load.ms());
            self.audio_preferences.save_load_times(&load.progress);
        }
    }
}
