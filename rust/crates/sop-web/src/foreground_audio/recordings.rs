//! Browser Source crash recording bank. Names, calibrated levels and the
//! qualified edited frame counts are the native file (`names.rs`, unchanged).
//! The browser's own decoder (WebAudio decodeAudioData at the required
//! 44.1 kHz) supplies the mono PCM; a clip is admitted only with exactly the
//! qualified Source frame count, finite samples and one channel, so a
//! different edit/priming/resampling is refused rather than played. Every
//! slot's storage is reserved once at construction for that exact count, so
//! attaching never allocates. Empty/partial readiness is Source behavior: the
//! recipe still draws from the Source list and falls back procedurally.
use anyhow::{Result, ensure};
#[path = "../../../sop-native/src/audio/crash/names.rs"]
mod names;
pub use names::{NAMES, Name};

pub struct Recording {
    samples: Vec<f32>,
}
impl Recording {
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }
    pub fn duration(&self) -> f64 {
        self.samples.len() as f64 / 44_100.0
    }
}
pub struct View {
    clips: [Recording; 13],
    ready: u16,
    refused: u16,
}
impl View {
    /// Exact retained PCM for every qualified Source recording.
    pub fn retained_bytes_bound() -> usize {
        NAMES.iter().map(|n| n.source_frames() * 4).sum()
    }
    pub fn new() -> Result<Self> {
        let mut clips: [Recording; 13] = std::array::from_fn(|_| Recording { samples: Vec::new() });
        for (clip, name) in clips.iter_mut().zip(NAMES) {
            clip.samples.try_reserve_exact(name.source_frames())?;
        }
        Ok(Self { clips, ready: 0, refused: 0 })
    }
    pub fn attach(&mut self, name: Name, pcm: &[f32]) -> Result<()> {
        let bit = 1u16 << name as usize;
        let checked = (|| {
            ensure!(self.ready & bit == 0, "crash recording {} already attached", name.tag());
            ensure!(
                pcm.len() == name.source_frames(),
                "crash recording {} has {} frames; qualified Source edit is {}",
                name.tag(),
                pcm.len(),
                name.source_frames()
            );
            ensure!(pcm.iter().all(|v| v.is_finite()), "crash recording {} nonfinite", name.tag());
            Ok(())
        })();
        if let Err(e) = checked {
            self.refused |= bit;
            return Err(e);
        }
        let clip = &mut self.clips[name as usize];
        // Capacity was reserved for exactly this count: no reallocation.
        debug_assert!(clip.samples.capacity() >= pcm.len());
        clip.samples.extend_from_slice(pcm);
        self.ready |= bit;
        self.refused &= !bit;
        Ok(())
    }
    pub fn get(&self, name: Name) -> Option<&Recording> {
        (self.ready & (1 << name as usize) != 0).then(|| &self.clips[name as usize])
    }
    pub fn durations(&self) -> [Option<f64>; 13] {
        std::array::from_fn(|i| self.get(NAMES[i]).map(Recording::duration))
    }
    pub fn retained_bytes(&self) -> usize {
        self.clips.iter().map(|c| c.samples.capacity() * 4).sum()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"ready":NAMES.iter().filter(|n|self.get(**n).is_some()).map(|n|n.tag()).collect::<Vec<_>>(),
            "refused":NAMES.iter().filter(|n|self.refused&(1<<**n as usize)!=0).map(|n|n.tag()).collect::<Vec<_>>(),
            "pcm_bytes":self.clips.iter().map(|c|c.samples.len()*4).sum::<usize>(),"reserved_bytes":self.retained_bytes()})
    }
}
