//! The graph belongs to the city. Only the OS output stream changes on a
//! device loss. A pending open owns no voices and cannot publish to a new city.
use super::{Voice, device_voice};
use rodio::{
    CpalErrorKind, DeviceSinkBuilder, DeviceTrait, MixerDeviceSink, cpal::traits::HostTrait,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

fn invalidated(kind: CpalErrorKind) -> bool {
    !matches!(
        kind,
        CpalErrorKind::DeviceChanged | CpalErrorKind::RealtimeDenied | CpalErrorKind::Xrun
    )
}

pub(super) struct Device {
    sink: MixerDeviceSink,
    lost: Arc<AtomicBool>,
}

impl Device {
    pub(super) fn open() -> Result<Self, rodio::DeviceSinkError> {
        // Preserve Rodio's default-first, non-null fallback order. Each
        // attempt has a private flag so retired streams cannot signal a new one.
        let open = |builder: DeviceSinkBuilder, fallback: bool| {
            let lost = Arc::new(AtomicBool::new(false));
            let signal = lost.clone();
            let builder = builder.with_error_callback(move |error| {
                if invalidated(error.kind()) {
                    signal.store(true, Ordering::Release);
                }
            });
            let sink = if fallback {
                builder.open_sink_or_fallback()
            } else {
                builder.open_stream()
            }?;
            Ok(Self { sink, lost })
        };
        DeviceSinkBuilder::from_default_device()
            .and_then(|b| open(b, false))
            .or_else(|first| {
                let Ok(devices) = rodio::cpal::default_host().output_devices() else {
                    return Err(first);
                };
                devices
                    .filter(|d| {
                        d.description()
                            .ok()
                            .is_some_and(|desc| desc.driver().is_some_and(|name| name != "null"))
                    })
                    .find_map(|device| {
                        DeviceSinkBuilder::from_device(device)
                            .and_then(|b| open(b, true))
                            .ok()
                    })
                    .ok_or(first)
            })
    }
}

// Drop the old sink before taking its one returned graph. Neither a worker
// nor a second OS callback may borrow or advance it in the meantime.
pub(super) struct Output {
    device: Option<Device>,
    returned: Arc<Mutex<Option<Box<Voice>>>>,
    pending: Option<mpsc::Receiver<Result<Device, rodio::DeviceSinkError>>>,
    next: Instant,
}
impl Output {
    pub(super) fn new(device: Result<Device, rodio::DeviceSinkError>, voice: Box<Voice>) -> Box<Self> {
        let device = match device {
            Ok(device) => device,
            Err(error) => {
                tracing::warn!(%error, "no initial audio output, waiting for a device");
                return Self::waiting(voice);
            }
        };
        let returned = device_voice::publish(device.sink.mixer(), voice);
        Box::new(Self {
            device: Some(device),
            returned,
            pending: None,
            next: Instant::now(),
        })
    }

    // A successful graph can predate the first available output. Keep the
    // real voice in the same exclusive slot that a retired callback returns.
    fn waiting(voice: Box<Voice>) -> Box<Self> {
        Box::new(Self {
            device: None,
            returned: Arc::new(Mutex::new(Some(voice))),
            pending: None,
            next: Instant::now() + Duration::from_secs(3),
        })
    }

    pub(super) fn online(&self) -> bool {
        self.device.is_some()
    }

    pub(super) fn poll(&mut self, runtime: &tokio::runtime::Runtime, visible: bool) {
        if let Some(device) = &self.device {
            if !device.lost.load(Ordering::Acquire) {
                return;
            }
            self.device = None;
            tracing::warn!("audio output disconnected");
        }
        if !visible {
            return;
        }
        let now = Instant::now();
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                other => other,
            };
            self.pending = None;
            self.next = now + Duration::from_secs(3);
            match result {
                Ok(Ok(device)) if !device.lost.load(Ordering::Acquire) => {
                    let voice = Arc::get_mut(&mut self.returned)
                        .and_then(|slot| slot.get_mut().unwrap().take())
                        .expect("only this output owns the retired voice");
                    self.returned = device_voice::publish(device.sink.mixer(), voice);
                    self.device = Some(device);
                    tracing::info!("audio output reconnected");
                }
                Ok(Err(error)) => tracing::warn!(%error, "audio output still unavailable"),
                _ => tracing::warn!("audio output attempt retired"),
            }
            return;
        }
        if now < self.next
            || !Arc::get_mut(&mut self.returned)
                .is_some_and(|slot| slot.get_mut().unwrap().is_some())
        {
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        self.pending = Some(rx);
        runtime.spawn_blocking(move || {
            let _ = tx.send(Device::open());
        });
    }
}

#[test]
fn automatic_route_changes_and_xruns_do_not_rebuild_a_live_device() {
    use CpalErrorKind::*;
    for kind in [DeviceChanged, RealtimeDenied, Xrun] {
        assert!(!invalidated(kind));
    }
    for kind in [StreamInvalidated, DeviceNotAvailable, HostUnavailable] {
        assert!(invalidated(kind));
    }
}

#[test]
fn unavailable_initial_device_retains_one_unadvanced_voice() {
    let (sound, voice) = super::traffic_test_support::context();
    let mut output = Output::waiting(Box::new(voice));
    assert!(!output.online());
    assert!(output.pending.is_none());
    assert_eq!(sound.clock_frames(), 0);
    let slot = Arc::get_mut(&mut output.returned).unwrap().get_mut().unwrap();
    let _voice = slot.take().expect("voice available for the first device");
    assert!(slot.is_none());
    assert_eq!(sound.clock_frames(), 0);
}
