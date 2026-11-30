//! Actual asset attachment through Sound/Voice; no device or new PCM oracle.
use super::*;
fn assets() -> crate::assets::Assets {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .unwrap();
    crate::assets::Assets::new(root.join("public").to_str().unwrap()).unwrap()
}
fn bank(source: &impl AssetSource) -> Vec<Clip> {
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(clips(source))
        .unwrap()
}
fn context(clips: Vec<Clip>) -> (Sound, Voice) {
    let (s, v, r) = Sound::prepare_context(
        clips,
        MixVolumes::default(),
        false,
        true,
        17,
        None::<fn(RadioConstruction<'_>) -> Result<RadioAttachment>>,
    )
    .unwrap();
    assert!(r.is_none());
    s.sync_source_state(
        Gate {
            running: true,
            on: true,
            playing: false,
        },
        false,
    );
    (s, *v)
}
fn impact() -> CrashInput {
    CrashInput {
        a: 1,
        b: Some(2),
        kind: CrashKind::Car,
        speed: 5.313,
        x: 0.,
        y: 0.,
        mass: 1400.,
    }
}
fn listener() -> CrashListener {
    CrashListener {
        x: 0.,
        y: 0.,
        occupied: Some(1),
        right: None,
    }
}
fn render(voice: &mut Voice, frames: usize) -> (f64, f32) {
    let (mut sum, mut peak) = (0., 0f32);
    for _ in 0..frames * 2 {
        let x = voice.next().unwrap();
        assert!(x.is_finite());
        sum += f64::from(x).powi(2);
        peak = peak.max(x.abs());
    }
    ((sum / (frames * 2) as f64).sqrt(), peak)
}
#[test]
fn actual_common_car_bank_reuses_qualified_car2_allocation_and_unique_pcm_accounting() {
    let source = assets();
    let clips = bank(&source);
    assert_eq!(clips.len(), 7);
    let common = clips[5].crash_common.as_ref().unwrap();
    assert_eq!(common.records.len(), 7);
    let car2 = common
        .records
        .iter()
        .find(|r| r.name() == CrashClip::Car2)
        .unwrap();
    assert_eq!(
        (clips[5].rate, clips[5].channels, clips[5].samples.len()),
        (44100, 1, 128772)
    );
    assert!(Arc::ptr_eq(&clips[5].samples, &car2.shared_samples()));
    let mut budget = crash::recordings::CommonBuilder::new();
    assert_eq!(
        budget.push(car2.clone(), true, 0).unwrap(),
        0,
        "shared mono is not charged twice"
    );
    let car1 = common
        .records
        .iter()
        .find(|r| r.name() == CrashClip::Car1)
        .unwrap();
    assert_eq!(
        budget.push(car1.clone(), false, 0).unwrap_err().failure,
        crash::recordings::Failure::BankFull
    );
    assert_eq!(
        budget.finish().records.len(),
        1,
        "budget refusal retains the earlier shared owner"
    );
    assert_eq!(clips[5].stereo.len(), car2.samples().len());
    assert!(
        clips[5]
            .stereo
            .iter()
            .zip(car2.samples())
            .all(|(s, &m)| *s == [m; 2])
    );
    let generic_bytes = clips
        .iter()
        .map(|c| c.samples.len() * 4 + c.stereo.len() * 8)
        .sum::<usize>();
    let (sound, _voice) = context(clips.clone());
    let (empty, _empty_voice) = context(Vec::new());
    assert_eq!(
        sound.random, empty.random,
        "attachment consumes no constructor randomness"
    );
    let r = sound.crash_recording_readiness();
    assert!(r.common_car_complete);
    assert_eq!(r.ready_count, 7);
    assert_eq!(r.ready_mask, r.requested_mask);
    assert!(r.failures.iter().all(Option::is_none));
    assert_eq!(r.logical_pcm_bytes, 1_883_956);
    assert_eq!(r.shared_generic_pcm_bytes, 515_088);
    assert_eq!(r.additional_unique_pcm_bytes, 1_368_868);
    assert!(generic_bytes + r.additional_unique_pcm_bytes <= 64 * 1024 * 1024);
    assert!(r.encoded_accepted_bytes <= 2 * 1024 * 1024);
    eprintln!(
        "common car recordings7: accepted encoded={} logical mono={} shared Car2={} incremental unique={} generic+crash unique={}",
        r.encoded_accepted_bytes,
        r.logical_pcm_bytes,
        r.shared_generic_pcm_bytes,
        r.additional_unique_pcm_bytes,
        generic_bytes + r.additional_unique_pcm_bytes
    );
}
#[test]
fn actual_recorded_car2_layer_is_audible_and_context_lifecycle_has_no_callback_pcm_ownership_work()
{
    let clips = bank(&assets());
    let weak = Arc::downgrade(&clips[5].samples);
    let (mut sound, mut voice) = context(clips.clone());
    sound.random = 1;
    let readiness = sound.crash_recording_readiness();
    let mut first = (0., 0.);
    oneshot::audit_allocations(|| {
        assert!(matches!(
            sound.crash(impact(), listener()),
            CrashSubmission::Queued {
                selected: CrashClip::Car2,
                recorded: true,
                ..
            }
        ));
        first = render(&mut voice, 4410);
        assert!(first.0 > 1e-4 && first.1 < 1.);
        let clock = sound.clock_frames();
        sound.sync_source_state(
            Gate {
                running: false,
                on: true,
                playing: false,
            },
            false,
        );
        assert_eq!(render(&mut voice, 2048), (0., 0.));
        assert_eq!(sound.clock_frames(), clock);
        sound.begin_epoch(2);
        sound.sync_source_state(
            Gate {
                running: true,
                on: true,
                playing: false,
            },
            false,
        );
        assert!(render(&mut voice, 4410).0 > 1e-5);
        assert_eq!(sound.set_source_on(false), MixSubmit::Queued);
        sound.sync_source_state(
            Gate {
                running: true,
                on: false,
                playing: false,
            },
            false,
        );
        render(&mut voice, 44100 * 4);
        assert!(sound.clock_frames() > clock);
    });
    assert_eq!(
        sound.crash_recording_readiness().ready_mask,
        readiness.ready_mask
    );
    assert!(sound.crash_stats().retired >= 1);
    eprintln!(
        "actual recorded5.313m/s Car2 first100ms RMS={:.2}dBFS peak={:.2}dBFS, unchanged source gains",
        20. * first.0.log10(),
        20. * f64::from(first.1).log10()
    );
    drop(clips);
    assert!(weak.upgrade().is_some());
    drop(sound);
    assert!(weak.upgrade().is_some());
    drop(voice);
    assert!(weak.upgrade().is_none());
}
#[test]
fn missing_selected_car2_is_reported_and_falls_back_without_substituting_other_ready_recordings() {
    struct MissingCar2(crate::assets::Assets);
    impl AssetSource for MissingCar2 {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            if path == "audio/crash-car-2.m4a" {
                anyhow::bail!("owned missing-asset case");
            }
            self.0.read(path).await
        }
    }
    let clips = bank(&MissingCar2(assets()));
    assert!(!clips[5].ready());
    let (mut sound, _voice) = context(clips);
    let r = sound.crash_recording_readiness();
    assert_eq!(r.ready_count, 6);
    assert!(!r.common_car_complete);
    assert_eq!(
        r.failures[CrashClip::Car2 as usize],
        Some(crash::recordings::Failure::Read)
    );
    assert_eq!(r.shared_generic_pcm_bytes, 0);
    sound.random = 1;
    assert!(matches!(
        sound.crash(impact(), listener()),
        CrashSubmission::Queued {
            selected: CrashClip::Car2,
            recorded: false,
            ..
        }
    ));
}
