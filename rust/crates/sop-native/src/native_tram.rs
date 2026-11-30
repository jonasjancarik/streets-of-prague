//! One optional canonical tram bank, independent of Sound creation and scene
//! epochs. Genuine transit snapshots/environment order are a separate producer.
use crate::audio;
use std::sync::Arc;
pub async fn prepare(source: &impl sop_world::AssetSource) -> Result<Arc<audio::TramBank>, String> {
    audio::prepare_tram_bank(source)
        .await
        .map_err(|e| format!("tram bank: {e:?}"))
}
pub struct State {
    enabled: bool,
    received: bool,
    bank: Option<Arc<audio::TramBank>>,
    load_error: Option<String>,
    attach_error: Option<String>,
    attachments: u64,
}
impl State {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            received: false,
            bank: None,
            load_error: None,
            attach_error: None,
            attachments: 0,
        }
    }
    pub fn loaded(&mut self, result: Result<Arc<audio::TramBank>, String>) {
        // The startup job has exactly one terminal receipt. A repeated/stale receipt
        // cannot replace a bank already retained by a live audio context.
        if !self.enabled || self.received {
            return;
        }
        self.received = true;
        match result {
            Ok(bank) => self.bank = Some(bank),
            Err(e) => self.load_error = Some(e),
        }
    }
    pub fn attach(&mut self, sound: Option<&mut audio::Sound>) {
        if !self.enabled {
            return;
        }
        if let (Some(bank), Some(sound)) = (&self.bank, sound) {
            if sound.tram_ready() {
                return;
            }
            match sound.attach_tram_bank(bank.clone()) {
                Ok(()) => {
                    self.attachments = self.attachments.saturating_add(1);
                    self.attach_error = None;
                }
                Err(e) => self.attach_error = Some(format!("{e:?}")),
            }
        }
    }
    pub fn status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        let bank = self.bank.as_ref().map_or(0, |b| b.pcm_bytes());
        let ready = sound.is_some_and(audio::Sound::tram_ready);
        let context = sound.map_or(0, audio::Sound::tram_retained_pcm_bytes);
        let stats = sound.map(audio::Sound::tram_stats);
        // Attached context PCM includes the exact same canonical Arc bank. Only its
        // source-generated clack is additional; report the overlap explicitly.
        serde_json::json!({"enabled":self.enabled,"pending":self.enabled&&!self.received,"bank_ready":self.bank.is_some(),"attached":ready,
   "load_error":self.load_error,"attach_error":self.attach_error,"attachments":self.attachments,
   "canonical_bank_pcm_bytes":bank,"context_pcm_bytes":context,"canonical_and_clack_pcm_bytes":bank+context.saturating_sub(if ready{bank}else{0}),
   "live_producer":false,"queue_full":stats.map(|s|s.queue_full),"voice_full":stats.map(|s|s.voice_full),"invalid":stats.map(|s|s.invalid),
   "attach_rejected":stats.map(|s|s.attach_rejected),"outstanding":stats.map(|s|s.outstanding),"retired":stats.map(|s|s.retired)})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bank_receipts_and_missing_context_preserve_one_canonical_owner() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let assets = crate::assets::Assets::new(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../public")
                .to_str()
                .unwrap(),
        )
        .unwrap();
        let bank = runtime.block_on(prepare(&assets)).unwrap();
        assert_eq!(bank.pcm_bytes(), 8_008_564);
        let mut state = State::new(true);
        assert_eq!(state.status(None)["pending"], true);
        state.loaded(Ok(bank.clone()));
        state.attach(None);
        let status = state.status(None);
        assert_eq!(status["pending"], false);
        assert_eq!(status["bank_ready"], true);
        assert_eq!(status["attached"], false);
        assert_eq!(status["attachments"], 0);
        assert_eq!(status["canonical_and_clack_pcm_bytes"], 8_008_564);
        state.loaded(Err("late duplicate".into()));
        assert_eq!(state.status(None), status);
        assert!(Arc::ptr_eq(state.bank.as_ref().unwrap(), &bank));
        let mut disabled = State::new(false);
        disabled.loaded(Ok(bank));
        assert_eq!(disabled.status(None)["bank_ready"], false);
        assert_eq!(disabled.status(None)["pending"], false);
    }
    #[test]
    fn optional_asset_failure_is_terminal_and_does_not_invent_attachment() {
        let mut state = State::new(true);
        state.loaded(Err("required tram recording missing".into()));
        state.attach(None);
        let status = state.status(None);
        assert_eq!(status["load_error"], "required tram recording missing");
        assert_eq!(status["pending"], false);
        assert_eq!(status["attached"], false);
        assert_eq!(status["live_producer"], false);
    }
}
