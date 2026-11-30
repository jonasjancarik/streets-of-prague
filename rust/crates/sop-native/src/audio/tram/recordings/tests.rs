use super::*;
use serde_json::Value;
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/tram-bank-audio.json"
    ))
    .unwrap()
}
fn bytes(name: Name) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../public")
            .join(name.file()),
    )
    .unwrap()
}
#[test]
fn actual_source_all_nine_decodes_match_chrome158_pcm_and_metadata() {
    let fixture = fixture();
    let output = std::env::var_os("SOP_TRAM_BANK_PROBE_DIR").map(std::path::PathBuf::from);
    if let Some(dir) = &output {
        std::fs::create_dir_all(dir).unwrap();
    }
    let mut encoded = 0;
    let mut retained = 0;
    let mut worst = 0f64;
    for (name, asset) in NAMES.into_iter().zip(fixture["assets"].as_array().unwrap()) {
        assert_eq!(asset["name"], name.tag());
        let raw = bytes(name);
        assert_eq!(raw.len(), asset["encoded_bytes"].as_u64().unwrap() as usize);
        if name.looping() {
            let original = wav_pcm(name, &raw).unwrap();
            assert_eq!(original.len(), name.original_frames());
            for sample in asset["original"]["samples"].as_array().unwrap() {
                assert_eq!(
                    f64::from(original[sample["frame"].as_u64().unwrap() as usize]),
                    sample["output"].as_f64().unwrap()
                );
            }
        }
        let recording = decode(name, raw).unwrap();
        assert_eq!(recording.name(), name);
        assert_eq!(recording.samples().len(), name.source_frames());
        assert_eq!(
            recording.metadata().source_frames,
            asset["length"].as_u64().unwrap() as usize
        );
        assert_eq!(recording.metadata().original_rate, name.original_rate());
        if name.looping() {
            assert!(recording.metadata().edit.is_none());
        } else {
            let m = recording.metadata();
            assert_eq!(m.priming_frames, 1024);
            let e = m.edit.unwrap();
            assert_eq!(e.movie_timescale, 44100);
            assert_eq!(e.media_timescale, 44100);
            assert_eq!(e.segment_duration as usize, name.source_frames());
            assert_eq!(e.media_time, 1024);
        }
        for sample in asset["samples"].as_array().unwrap() {
            let frame = sample["frame"].as_u64().unwrap() as usize;
            let difference =
                (f64::from(recording.samples()[frame]) - sample["output"].as_f64().unwrap()).abs();
            worst = worst.max(difference);
            // WAV sinc is compared tightly; AAC uses the existing qualified
            // Symphonia-vs-Chrome recording sparse tolerance (crash bank).
            assert!(
                difference < if name.looping() { 3e-6 } else { 0.0002 },
                "{} frame{} native{} source{} error{}",
                name.tag(),
                frame,
                recording.samples()[frame],
                sample["output"],
                difference
            );
        }
        encoded += recording.encoded_bytes();
        retained += recording.pcm_bytes();
        if let Some(dir) = &output {
            let pcm: Vec<u8> = recording
                .samples()
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            std::fs::write(dir.join(format!("native-{}.f32", name.tag())), pcm).unwrap();
        }
    }
    assert_eq!(encoded, 1_026_266);
    assert_eq!(retained, 8_008_564);
    eprintln!("source tram bank sparse maxabs={worst}");
}
#[test]
fn malformed_wav_profiles_and_resource_limits_reject_before_pcm_allocation() {
    assert_eq!(
        decode(Name::Roll, vec![0; ENCODED_CLIP + 1])
            .err()
            .unwrap()
            .kind,
        Failure::EncodedBudget
    );
    let raw = bytes(Name::Roll);
    assert_eq!(
        decode_with_budget(Name::Roll, raw.clone(), Name::Roll.source_frames() * 4 - 1)
            .err()
            .unwrap()
            .kind,
        Failure::DecodedBudget
    );
    for len in [0, 1, 4, 7, 11, 12, 20, 40, raw.len() - 1] {
        assert!(decode(Name::Roll, raw[..len].to_vec()).is_err());
    }
    assert!(decode(Name::Motor, raw.clone()).is_err());
    let mut unknown_format = raw.clone();
    let fmt = raw.windows(4).position(|w| w == b"fmt ").unwrap() + 8;
    unknown_format[fmt] = 3;
    assert!(decode(Name::Roll, unknown_format).is_err());
    let mut stereo = raw.clone();
    stereo[fmt + 2] = 2;
    assert!(decode(Name::Roll, stereo).is_err());
    let mut huge_chunk = raw.clone();
    huge_chunk[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode(Name::Roll, huge_chunk).is_err());
    let mut ambiguous = raw.clone();
    let repeated = &raw[fmt - 8..fmt + 16];
    ambiguous.extend_from_slice(repeated);
    let size = (ambiguous.len() - 8) as u32;
    ambiguous[4..8].copy_from_slice(&size.to_le_bytes());
    assert!(decode(Name::Roll, ambiguous).is_err());
    let mut trailing = raw.clone();
    trailing.push(0);
    assert!(decode(Name::Roll, trailing).is_err());
    let mut unknown_rate = raw.clone();
    unknown_rate[fmt + 4..fmt + 8].copy_from_slice(&48000u32.to_le_bytes());
    assert!(decode(Name::Roll, unknown_rate).is_err());
}
#[test]
fn actual_aac_edit_and_recording_identity_are_required() {
    let raw = bytes(Name::Bell1);
    for len in [0, 8, 16, raw.len() / 2] {
        assert!(decode(Name::Bell1, raw[..len].to_vec()).is_err());
    }
    assert_eq!(
        decode(Name::Bell2, raw.clone()).err().unwrap().kind,
        Failure::Frames
    );
    let at = raw.windows(4).position(|w| w == b"elst").unwrap() + 4;
    let mut speed = raw.clone();
    speed[at + 16..at + 20].copy_from_slice(&131072u32.to_be_bytes());
    assert_eq!(
        decode(Name::Bell1, speed).err().unwrap().kind,
        Failure::Edit
    );
    let mut priming = raw.clone();
    priming[at + 12..at + 16].copy_from_slice(&2048u32.to_be_bytes());
    assert_eq!(
        decode(Name::Bell1, priming).err().unwrap().kind,
        Failure::Frames
    );
}
#[tokio::test]
async fn source_order_all_nine_bank_and_terminal_failure_are_all_or_none() {
    use std::cell::RefCell;
    struct Files {
        fail: Option<Name>,
        calls: RefCell<Vec<String>>,
    }
    impl AssetSource for Files {
        async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
            self.calls.borrow_mut().push(path.into());
            let name = NAMES.into_iter().find(|n| n.file() == path).unwrap();
            anyhow::ensure!(self.fail != Some(name), "actual terminal asset failure");
            Ok(bytes(name))
        }
    }
    let source = Files {
        fail: None,
        calls: Default::default(),
    };
    let b = bank(&source).await.unwrap();
    assert_eq!(b.recordings().len(), 9);
    assert_eq!(b.pcm_bytes(), 8_008_564);
    assert_eq!(b.get(Name::Squeal).name(), Name::Squeal);
    assert_eq!(&*source.calls.borrow(), &NAMES.map(Name::file));
    let source = Files {
        fail: Some(Name::Bell2),
        calls: Default::default(),
    };
    let failed = bank(&source).await.err().unwrap();
    assert_eq!(failed.clip, Name::Bell2);
    assert_eq!(failed.kind, Failure::Read);
    assert_eq!(source.calls.borrow().len(), 5);
}
#[tokio::test]
async fn bank_encoded_budget_stops_before_a_later_clip_is_decoded_or_read() {
    use std::cell::RefCell;
    struct Padded {
        calls: RefCell<Vec<Name>>,
    }
    impl AssetSource for Padded {
        async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
            let name = NAMES.into_iter().find(|n| n.file() == path).unwrap();
            self.calls.borrow_mut().push(name);
            let mut data = bytes(name);
            if !name.looping() {
                // Valid ignorable top-level MP4 free box preserves the exact
                // recording/edit while exercising aggregate encoded admission.
                let padding = ENCODED_CLIP - data.len();
                data.extend_from_slice(&(padding as u32).to_be_bytes());
                data.extend_from_slice(b"free");
                data.resize(ENCODED_CLIP, 0);
            }
            Ok(data)
        }
    }
    let source = Padded {
        calls: Default::default(),
    };
    let error = bank(&source).await.err().unwrap();
    assert_eq!(error.kind, Failure::EncodedBudget);
    assert_eq!(error.clip, Name::Bell3);
    assert_eq!(&*source.calls.borrow(), &NAMES[..6]);
}
#[test]
fn narrow_sinc_rejects_unqualified_rates_nonfinite_and_unbounded_work() {
    let source = [0.; 64];
    for rate in [0, 1, 44100, 48000] {
        assert!(super::super::sinc::convert(Name::Motor, &source, rate, 88).is_err());
    }
    assert!(super::super::sinc::convert(Name::Roll, &[], 22050, 0).is_err());
    assert!(super::super::sinc::convert(Name::Roll, &[f32::NAN], 22050, 2).is_err());
    assert!(super::super::sinc::convert(Name::Roll, &source, 22050, 127).is_err());
    assert!(super::super::sinc::convert(Name::Roll, &source, 22050, usize::MAX).is_err());
    assert!(
        super::super::sinc::convert(Name::Roll, &vec![0.; 22050 * 16 + 1], 22050, 44100 * 16)
            .is_err()
    );
    let silence = super::super::sinc::convert(Name::Roll, &source, 22050, 128).unwrap();
    assert!(silence.into_iter().all(|v| v == 0.));
}
