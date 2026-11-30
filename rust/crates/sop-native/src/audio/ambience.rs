//! Actual source ambience readiness/targets, with separately prepared one-time
//! context loop attachment. Native central-area input ownership lives in
//! native_ambience; unsupported world/profile data remain explicit readiness.
use rodio::Source;
use sop_world::AssetSource;
use std::{fmt, sync::Arc};
mod loops;
pub(in crate::audio) mod mp4;
pub use loops::{Attach, AttachError, Prepared, Stats, Submit, prepare};
pub(super) use loops::{Control as LoopControl, Dsp as LoopDsp};
const RATE: u32 = 44100;
const CLIP_ENCODED: usize = 4 * 1024 * 1024;
const BANK_ENCODED: usize = 16 * 1024 * 1024;
const BANK_PCM: usize = 128 * 1024 * 1024;
const CLIP_FRAMES: usize = RATE as usize * 90;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Name {
    Crowd,
    Crowd2,
    Traffic,
    Night,
    Blackbird,
    Garden,
    Morning,
}
pub const NAMES: [Name; 7] = [
    Name::Crowd,
    Name::Crowd2,
    Name::Traffic,
    Name::Night,
    Name::Blackbird,
    Name::Garden,
    Name::Morning,
];
impl Name {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Crowd => "crowd",
            Self::Crowd2 => "crowd2",
            Self::Traffic => "traffic",
            Self::Night => "night",
            Self::Blackbird => "blackbird",
            Self::Garden => "garden",
            Self::Morning => "morning",
        }
    }
    fn source_frames(self) -> usize {
        match self {
            Self::Crowd | Self::Night => 2205000,
            Self::Crowd2 => 1764000,
            Self::Traffic | Self::Morning => 1984500,
            Self::Blackbird => 2646000,
            Self::Garden => 1124550,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct BirdSeason {
    pub fresh: f64,
    pub dry: f64,
    pub cold: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub busy: f64,
    pub hour: f64,
    pub rain: f64,
    pub snow: f64,
    pub road: f64,
    pub aloft: f64,
    pub shelter: f64,
    pub season: Option<BirdSeason>,
}
#[derive(Clone, Copy, Debug)]
pub struct Targets {
    pub gains: [f64; 7],
    pub cutoffs: [f64; 7],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
}
fn span(h: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
    let wrap = |v: f64| ((v % 24.0) + 24.0) % 24.0;
    let x = wrap(h - a);
    let len = wrap(d - a);
    let b1 = wrap(b - a);
    let c1 = wrap(c - a);
    if x > len {
        return 0.0;
    }
    let up = if b1 > 0.0 {
        (x / b1).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let down = if len > c1 {
        ((len - x) / (len - c1)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let e = up.min(down);
    e * e * (3.0 - 2.0 * e)
}
pub fn targets(f: Frame) -> Result<Targets, Error> {
    if !f.hour.is_finite()
        || !f.shelter.is_finite()
        || ![f.busy, f.rain, f.snow, f.road, f.aloft]
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        || f.season.is_some_and(|s| {
            ![s.fresh, s.dry, s.cold]
                .into_iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        })
    {
        return Err(Error::Invalid);
    }
    let far = ((-1.0 - f.busy.max(1e-4).log10()) / 1.2).clamp(0.0, 1.0);
    let quiet = far * far * (3.0 - 2.0 * far) * (1.0 - f.road);
    let activity = f.season.map_or(1.0, |s| {
        let late = ((s.dry - 0.2) / 0.8).clamp(0.0, 1.0);
        let spring = s.fresh * span(f.hour, 4.0, 5.0, 8.0, 10.0);
        (1.0 + 0.4 * spring) * (1.0 - 0.65 * late) * (1.0 - 0.97 * s.cold)
    });
    let birds = quiet * (1.0 - f.rain.max(f.snow)) * activity;
    let awake = 0.15 + 0.85 * span(f.hour, 5.5, 8.0, 21.0, 24.0);
    let night = 1.0 - span(f.hour, 5.0, 6.5, 22.0, 23.5);
    let level = [
        f.busy.powf(1.3) * awake,
        f.busy.powf(1.3) * awake,
        (0.35 + 0.65 * f.busy) * (1.0 - night),
        (0.5 + 0.5 * f.busy) * night,
        birds
            * span(f.hour, 3.5, 4.5, 7.0, 9.0)
                .max(0.8 * span(f.hour, 18.0, 19.5, 21.0, 22.0))
                .max(0.25 * span(f.hour, 9.0, 10.0, 17.0, 18.0)),
        birds * span(f.hour, 6.0, 8.0, 17.0, 19.5).max(0.5 * span(f.hour, 4.5, 5.5, 6.0, 8.0)),
        birds * span(f.hour, 4.0, 5.0, 8.0, 10.0),
    ];
    let shelter = f.shelter.clamp(0.0, 1.0);
    let outside = 1.0 - shelter * (1.0 - 0.68);
    let gains = std::array::from_fn(|i| {
        level[i] * [0.25, 0.25, 0.3, 0.3, 0.07, 0.07, 0.06][i] * (1.0 - 0.93 * f.aloft) * outside
    });
    let crowd = (700.0 * (f.busy / 0.05).max(1.0).powf(1.26)).min(20000.0);
    let cutoff = 20000.0 * (2300.0f64 / 20000.0).powf(shelter);
    let cutoffs = std::array::from_fn(|i| {
        let muffle = if i < 2 { crowd } else { 20000.0 };
        muffle.min(20000.0 - 18500.0 * f.aloft).min(cutoff)
    });
    Ok(Targets { gains, cutoffs })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Read,
    EncodedBudget,
    Decode,
    UnqualifiedFormat,
    DecodedBudget,
    UnqualifiedGapless,
}
#[derive(Debug)]
pub struct ReadinessError {
    pub clip: Option<Name>,
    pub kind: Failure,
    pub detail: String,
}
impl fmt::Display for ReadinessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ambience {:?} {:?}: {}",
            self.clip, self.kind, self.detail
        )
    }
}
impl std::error::Error for ReadinessError {}
fn failed(name: Name, kind: Failure, detail: impl Into<String>) -> ReadinessError {
    ReadinessError {
        clip: Some(name),
        kind,
        detail: detail.into(),
    }
}
pub struct Recording {
    name: Name,
    frames: Arc<[[f32; 2]]>,
    encoded_bytes: usize,
    metadata: Metadata,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Metadata {
    pub movie_timescale: u32,
    pub media_timescale: u32,
    pub segment_duration: u64,
    pub media_time: u64,
    pub priming_frames: usize,
    pub decoded_frames: usize,
    pub trailing_frames: usize,
}
impl Recording {
    pub fn name(&self) -> Name {
        self.name
    }
    pub fn frames(&self) -> &[[f32; 2]] {
        &self.frames
    }
    pub fn encoded_bytes(&self) -> usize {
        self.encoded_bytes
    }
    pub fn pcm_bytes(&self) -> usize {
        self.frames.len() * 8
    }
    pub fn sample_rate(&self) -> u32 {
        RATE
    }
    pub fn metadata(&self) -> Metadata {
        self.metadata
    }
}
pub struct Bank {
    recordings: [Recording; 7],
}
impl Bank {
    pub fn recordings(&self) -> &[Recording; 7] {
        &self.recordings
    }
    pub fn pcm_bytes(&self) -> usize {
        self.recordings.iter().map(Recording::pcm_bytes).sum()
    }
}
fn decode(name: Name, bytes: Vec<u8>, remaining: usize) -> Result<Recording, ReadinessError> {
    let encoded_bytes = bytes.len();
    if encoded_bytes > CLIP_ENCODED {
        return Err(failed(
            name,
            Failure::EncodedBudget,
            "encoded clip exceeds 4 MiB",
        ));
    }
    let edit = mp4::edit(&bytes, RATE, CLIP_FRAMES).map_err(|e| {
        failed(
            name,
            Failure::UnqualifiedGapless,
            format!("unsupported/invalid edit metadata: {e:?}"),
        )
    })?;
    if edit.frames.checked_mul(8).is_none_or(|n| n > remaining) {
        return Err(failed(
            name,
            Failure::DecodedBudget,
            "PCM bank exceeds 128 MiB",
        ));
    }
    if edit.frames != name.source_frames() {
        return Err(failed(
            name,
            Failure::UnqualifiedGapless,
            "edit duration differs from qualified current recording",
        ));
    }
    let mut decoder = rodio::Decoder::builder()
        .with_byte_len(encoded_bytes as u64)
        .with_seekable(true)
        // The current MP4 demuxer ignores its parsed edit list. Decode raw AAC
        // explicitly, then apply the validated actual edit exactly once.
        .with_gapless(false)
        .with_hint("m4a")
        .with_data(std::io::Cursor::new(bytes))
        .build()
        .map_err(|e| failed(name, Failure::Decode, e.to_string()))?;
    if decoder.channels().get() != 2 || decoder.sample_rate().get() != RATE {
        return Err(failed(
            name,
            Failure::UnqualifiedFormat,
            "only actual current 44100 Hz stereo profile is qualified",
        ));
    }
    let mut frames = Vec::with_capacity(edit.frames);
    let mut decoded = 0usize;
    while let Some(left) = decoder.next() {
        let Some(right) = decoder.next() else {
            return Err(failed(name, Failure::Decode, "incomplete stereo frame"));
        };
        if !left.is_finite() || !right.is_finite() {
            return Err(failed(name, Failure::Decode, "nonfinite decoded sample"));
        }
        if decoded == CLIP_FRAMES {
            return Err(failed(
                name,
                Failure::DecodedBudget,
                "decoded clip exceeds 90 seconds",
            ));
        }
        if decoded >= edit.skip && decoded < edit.skip + edit.frames {
            frames.push([left, right]);
        }
        decoded += 1;
    }
    if frames.len() != edit.frames {
        return Err(failed(
            name,
            Failure::UnqualifiedGapless,
            "raw AAC ended before complete edit",
        ));
    }
    let metadata = Metadata {
        movie_timescale: edit.movie_timescale,
        media_timescale: edit.media_timescale,
        segment_duration: edit.segment_duration,
        media_time: edit.media_time,
        priming_frames: edit.skip,
        decoded_frames: decoded,
        trailing_frames: decoded - edit.skip - edit.frames,
    };
    drop(decoder);
    Ok(Recording {
        name,
        frames: frames.into(),
        encoded_bytes,
        metadata,
    })
}
pub async fn bank(source: &impl AssetSource) -> Result<Bank, ReadinessError> {
    let mut recordings = Vec::with_capacity(7);
    let mut encoded = 0usize;
    let mut pcm = 0usize;
    for name in NAMES {
        let file = format!("audio/amb-{}.m4a", name.tag());
        let bytes = source
            .read(&file)
            .await
            .map_err(|e| failed(name, Failure::Read, e.to_string()))?;
        encoded = encoded.saturating_add(bytes.len());
        if encoded > BANK_ENCODED {
            return Err(failed(
                name,
                Failure::EncodedBudget,
                "encoded bank exceeds 16 MiB",
            ));
        }
        let recording = decode(name, bytes, BANK_PCM - pcm)?;
        if recording.frames.len() != name.source_frames() {
            return Err(failed(
                name,
                Failure::UnqualifiedGapless,
                format!(
                    "actual source expects {} frames, native decoded {}",
                    name.source_frames(),
                    recording.frames.len()
                ),
            ));
        }
        pcm = pcm.saturating_add(recording.pcm_bytes());
        if pcm > BANK_PCM {
            return Err(failed(
                name,
                Failure::DecodedBudget,
                "PCM bank exceeds 128 MiB",
            ));
        }
        recordings.push(recording);
    }
    Ok(Bank {
        recordings: recordings
            .try_into()
            .ok()
            .expect("all seven source names were decoded"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/ambience-audio.json"
        ))
        .unwrap()
    }
    #[test]
    fn actual_source_gain_muffle_and_season_targets() {
        let f = fixture();
        for s in f["targets"].as_array().unwrap() {
            let i = &s["input"];
            let n = |k: &str| i[k].as_f64().unwrap();
            let season = i["season"].as_object().map(|_| BirdSeason {
                fresh: i["season"]["fresh"].as_f64().unwrap(),
                dry: i["season"]["dry"].as_f64().unwrap(),
                cold: i["season"]["cold"].as_f64().unwrap(),
            });
            let t = targets(Frame {
                busy: n("busy"),
                hour: n("hour"),
                rain: n("rain"),
                snow: n("snow"),
                road: n("road"),
                aloft: n("aloft"),
                shelter: n("shelter"),
                season,
            })
            .unwrap();
            for j in 0..7 {
                for (actual, key) in [(t.gains[j], "gains"), (t.cutoffs[j], "cutoffs")] {
                    let expected = s[key][j].as_f64().unwrap();
                    assert!(
                        (actual - expected).abs() < 1e-12 * expected.abs().max(1.0),
                        "{key} {j}: {actual} vs {expected}"
                    );
                }
            }
        }
        let valid = Frame {
            busy: 0.3,
            hour: 12.0,
            rain: 0.0,
            snow: 0.0,
            road: 0.0,
            aloft: 0.0,
            shelter: 0.0,
            season: None,
        };
        super::super::oneshot::audit_allocations(|| {
            for _ in 0..1024 {
                assert!(targets(valid).unwrap().gains.iter().all(|v| v.is_finite()));
            }
        });
        assert_eq!(
            targets(Frame {
                busy: f64::NAN,
                ..valid
            })
            .err(),
            Some(Error::Invalid)
        );
        assert_eq!(
            targets(Frame {
                hour: f64::INFINITY,
                ..valid
            })
            .err(),
            Some(Error::Invalid)
        );
        assert_eq!(
            targets(Frame { road: 1.1, ..valid }).err(),
            Some(Error::Invalid)
        );
        assert_eq!(
            targets(Frame {
                season: Some(BirdSeason {
                    fresh: 1.1,
                    dry: 0.0,
                    cold: 0.0
                }),
                ..valid
            })
            .err(),
            Some(Error::Invalid)
        );
    }
    #[test]
    fn actual_native_aac_layout_and_gapless_probe() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/audio");
        let path = std::env::var_os("SOP_AMBIENCE_PROBE_DIR").map(std::path::PathBuf::from);
        if let Some(p) = &path {
            std::fs::create_dir_all(p).unwrap();
        }
        let fixture = fixture();
        let mut metadata = Vec::new();
        for name in NAMES {
            let r = decode(
                name,
                std::fs::read(root.join(format!("amb-{}.m4a", name.tag()))).unwrap(),
                BANK_PCM,
            )
            .unwrap();
            println!(
                "{} native stereo frames{} expected{}",
                name.tag(),
                r.frames.len(),
                name.source_frames()
            );
            if let Some(p) = &path {
                let bytes: Vec<_> = r
                    .frames
                    .iter()
                    .flat_map(|a| a.iter())
                    .flat_map(|v| v.to_le_bytes())
                    .collect();
                std::fs::write(p.join(format!("native-{}.f32", name.tag())), bytes).unwrap();
            }
            assert_eq!(r.frames.len(), name.source_frames());
            let c = &fixture["cases"][name as usize];
            assert_eq!(c["name"], name.tag());
            assert_eq!(c["length"], r.frames.len());
            assert_eq!(c["channels"], 2);
            assert_eq!(c["rate"], RATE);
            for s in c["samples"].as_array().unwrap() {
                let i = s["frame"].as_u64().unwrap() as usize;
                for ch in 0..2 {
                    assert!(
                        (f64::from(r.frames[i][ch]) - s["output"][ch].as_f64().unwrap()).abs()
                            < 0.0002,
                        "{} frame{i} channel{ch}",
                        name.tag()
                    );
                }
            }
            metadata.push(serde_json::json!({"name":name.tag(),"length":r.frames.len(),"sample_rate":RATE,"channels":2,"encoded_bytes":r.encoded_bytes,"pcm_bytes":r.pcm_bytes(),"edit":r.metadata}));
        }
        if let Some(p) = &path {
            std::fs::write(
                p.join("native-metadata.json"),
                serde_json::to_vec_pretty(&metadata).unwrap(),
            )
            .unwrap();
        }
    }
    #[test]
    fn bounded_bank_is_all_or_none_and_decoder_caps_are_separate() {
        use std::sync::Mutex;
        struct Files {
            root: std::path::PathBuf,
            missing: Option<&'static str>,
            pad: bool,
            seen: Mutex<Vec<String>>,
        }
        impl AssetSource for Files {
            async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
                self.seen.lock().unwrap().push(path.to_owned());
                if self.missing.is_some_and(|s| path.contains(s)) {
                    anyhow::bail!("injected unavailable recording")
                }
                let mut bytes = std::fs::read(self.root.join(path))?;
                if self.pad {
                    let n = CLIP_ENCODED - bytes.len();
                    bytes.extend((n as u32).to_be_bytes());
                    bytes.extend(b"free");
                    bytes.resize(CLIP_ENCODED, 0);
                }
                Ok(bytes)
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let assets = Files {
            root: root.clone(),
            missing: None,
            pad: false,
            seen: Mutex::new(Vec::new()),
        };
        let result = runtime.block_on(bank(&assets)).unwrap();
        assert_eq!(result.pcm_bytes(), 111308400);
        assert_eq!(result.recordings().len(), 7);
        assert_eq!(
            *assets.seen.lock().unwrap(),
            NAMES.map(|n| format!("audio/amb-{}.m4a", n.tag()))
        );
        drop(result);
        let files = Files {
            root: root.clone(),
            missing: Some("crowd2"),
            pad: false,
            seen: Mutex::new(Vec::new()),
        };
        let error = runtime.block_on(bank(&files)).err().unwrap();
        assert_eq!(error.kind, Failure::Read);
        assert_eq!(error.clip, Some(Name::Crowd2));
        assert_eq!(files.seen.lock().unwrap().len(), 2);
        let files = Files {
            root: root.clone(),
            missing: None,
            pad: true,
            seen: Mutex::new(Vec::new()),
        };
        let error = runtime.block_on(bank(&files)).err().unwrap();
        assert_eq!(error.kind, Failure::EncodedBudget);
        assert_eq!(error.clip, Some(Name::Blackbird));
        assert_eq!(files.seen.lock().unwrap().len(), 5);
        assert_eq!(
            decode(Name::Crowd, vec![0; CLIP_ENCODED + 1], BANK_PCM)
                .err()
                .unwrap()
                .kind,
            Failure::EncodedBudget
        );
        let bytes = std::fs::read(root.join("audio/amb-crowd.m4a")).unwrap();
        assert_eq!(
            decode(Name::Crowd, bytes, 1).err().unwrap().kind,
            Failure::DecodedBudget
        );
        assert_eq!(
            decode(Name::Crowd, vec![0; 40], BANK_PCM)
                .err()
                .unwrap()
                .kind,
            Failure::UnqualifiedGapless
        );
    }
}
