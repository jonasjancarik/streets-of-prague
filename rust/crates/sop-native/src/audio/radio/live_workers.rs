//! Four preflighted generations, two persistent HTTP workers and two persistent
//! decoders. No worker/thread creation follows source RNG or external effects.
use super::{
    http,
    media::{self, ports::DecoderPorts},
    mp3, source,
};
use sop_app::persistence::radio_preferences::ResourceError;
use std::{
    io,
    marker::PhantomData,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
const SLOTS: usize = 4;
const STACK: usize = 1024 * 1024;
pub const OWNED_METADATA_ALLOWANCE: usize = 128 * 1024;
const ORIGIN: &str = "https://play.streetsofprague.com";
type HttpWork = (http::Job, Arc<Life>);
type DecodeWork = (DecoderPorts, Arc<Life>);
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct DecodeReceipt {
    pub stop: mp3::Stop,
    pub packets: u64,
    pub frames: u64,
}
struct Life {
    stream: source::StreamToken,
    cancel: media::Cancellation,
    done: AtomicU8,
    http: Mutex<Option<http::Receipt>>,
    decode: Mutex<Option<DecodeReceipt>>,
}
struct Shared {
    mask: AtomicU8,
    stopped: AtomicBool,
    alive: AtomicU8,
    slots: [Mutex<Option<Arc<Life>>>; SLOTS],
}
pub struct Pool {
    shared: Arc<Shared>,
    http: http::Pool,
    http_tx: Option<SyncSender<HttpWork>>,
    decode_tx: Option<SyncSender<DecodeWork>>,
    workers: Vec<JoinHandle<()>>,
    _producer: PhantomData<Rc<()>>,
    #[cfg(test)]
    targets: [Option<String>; 10],
}
pub struct Reservation {
    shared: Arc<Shared>,
    index: usize,
    used: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Completed {
    index: usize,
    pub stream: source::StreamToken,
    pub http: http::Receipt,
    pub decode: DecodeReceipt,
}
pub struct Shutdown {
    workers: Vec<JoinHandle<()>>,
}
impl Shutdown {
    pub fn run(mut self) {
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
impl Drop for Shutdown {
    fn drop(&mut self) {
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
struct Alive(Arc<Shared>);
impl Drop for Alive {
    fn drop(&mut self) {
        self.0.alive.fetch_sub(1, Ordering::AcqRel);
    }
}
impl Pool {
    pub fn new(http: http::Pool) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            mask: AtomicU8::new(0),
            stopped: AtomicBool::new(false),
            alive: AtomicU8::new(4),
            slots: std::array::from_fn(|_| Mutex::new(None)),
        });
        let (http_tx, http_rx) = mpsc::sync_channel::<HttpWork>(SLOTS);
        let (decode_tx, decode_rx) = mpsc::sync_channel::<DecodeWork>(SLOTS);
        let http_rx = Arc::new(Mutex::new(http_rx));
        let decode_rx = Arc::new(Mutex::new(decode_rx));
        let mut pool = Self {
            shared,
            http,
            http_tx: Some(http_tx),
            decode_tx: Some(decode_tx),
            workers: Vec::with_capacity(4),
            _producer: PhantomData,
            #[cfg(test)]
            targets: std::array::from_fn(|_| None),
        };
        for i in 0..2 {
            let rx = http_rx.clone();
            let state = pool.shared.clone();
            let worker = thread::Builder::new()
                .name(format!("radio-http-{i}"))
                .stack_size(STACK)
                .spawn(move || {
                    let _alive = Alive(state);
                    while let Some((job, life)) = receive(&rx) {
                        let result =
                            catch_unwind(AssertUnwindSafe(|| job.run())).unwrap_or(http::Receipt {
                                outcome: http::Outcome::Limit(http::Reason::Runtime),
                                bytes: 0,
                                max_chunk: 0,
                                redirects: 0,
                            });
                        *life.http.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
                        life.done.fetch_or(1, Ordering::AcqRel);
                    }
                })?;
            pool.workers.push(worker);
            let rx = decode_rx.clone();
            let state = pool.shared.clone();
            let worker = thread::Builder::new()
                .name(format!("radio-mp3-{i}"))
                .stack_size(STACK)
                .spawn(move || {
                    let _alive = Alive(state);
                    while let Some((ports, life)) = receive(&rx) {
                        let result = catch_unwind(AssertUnwindSafe(|| decode(ports))).unwrap_or(
                            DecodeReceipt {
                                stop: mp3::Stop::DecodeFailure,
                                packets: 0,
                                frames: 0,
                            },
                        );
                        *life.decode.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
                        life.done.fetch_or(2, Ordering::AcqRel);
                    }
                })?;
            pool.workers.push(worker);
        }
        Ok(pool)
    }
    pub fn reserve(&self) -> Result<Reservation, ResourceError> {
        if self.shared.stopped.load(Ordering::Acquire)
            || self.shared.alive.load(Ordering::Acquire) != 4
        {
            return Err(ResourceError::Full);
        }
        let old = self
            .shared
            .mask
            .try_update(Ordering::AcqRel, Ordering::Acquire, |mask| {
                (0..SLOTS)
                    .find(|i| mask & (1 << i) == 0)
                    .map(|i| mask | (1 << i))
            })
            .map_err(|_| ResourceError::Full)?;
        let index = (0..SLOTS).find(|i| old & (1 << i) == 0).unwrap();
        Ok(Reservation {
            shared: self.shared.clone(),
            index,
            used: false,
        })
    }
    /// Full worker capacity was reserved before source effects. This handoff is
    /// infallible under the retained pool/provider contract; thread death is an
    /// asynchronous backend fault, never a post-effect ResourceError/rollback.
    pub fn submit(
        &mut self,
        mut reservation: Reservation,
        stream: source::StreamToken,
        worker: media::Worker,
    ) {
        assert!(Arc::ptr_eq(&self.shared, &reservation.shared));
        let cancel = worker.cancellation();
        let (producer, ports) = worker.split();
        let url = source::STATIONS[stream.index()].url;
        #[cfg(test)]
        let url = self.targets[stream.index()].as_deref().unwrap_or(url);
        let job = self
            .http
            .prepare(url, ORIGIN, producer)
            .expect("preflighted pool and actual constant source station URL/origin");
        let life = Arc::new(Life {
            stream,
            cancel,
            done: AtomicU8::new(0),
            http: Mutex::new(None),
            decode: Mutex::new(None),
        });
        *self.shared.slots[reservation.index]
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(life.clone());
        reservation.used = true;
        // Four reserved generation slots imply room in both four-item queues.
        // Each queue has only this unique main-thread producer.
        if let Err(error) = self.http_tx.as_ref().unwrap().try_send((job, life.clone())) {
            drop(error);
            life.cancel.cancel();
            *life.http.lock().unwrap_or_else(|e| e.into_inner()) = Some(http::Receipt {
                outcome: http::Outcome::Limit(http::Reason::Jobs),
                bytes: 0,
                max_chunk: 0,
                redirects: 0,
            });
            life.done.fetch_or(1, Ordering::AcqRel);
        }
        if let Err(error) = self
            .decode_tx
            .as_ref()
            .unwrap()
            .try_send((ports, life.clone()))
        {
            drop(error);
            life.cancel.cancel();
            *life.decode.lock().unwrap_or_else(|e| e.into_inner()) = Some(DecodeReceipt {
                stop: mp3::Stop::Cancelled,
                packets: 0,
                frames: 0,
            });
            life.done.fetch_or(2, Ordering::AcqRel);
        }
    }
    pub fn completed(&self) -> Option<Completed> {
        for (index, slot) in self.shared.slots.iter().enumerate() {
            let guard = slot.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(life) = &*guard
                && life.done.load(Ordering::Acquire) == 3
            {
                return Some(Completed {
                    index,
                    stream: life.stream,
                    http: life.http.lock().unwrap_or_else(|e| e.into_inner()).unwrap(),
                    decode: life
                        .decode
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .unwrap(),
                });
            }
        }
        None
    }
    pub fn acknowledge(&mut self, completed: Completed) {
        let old = self.shared.slots[completed.index]
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .unwrap();
        assert_eq!(old.stream, completed.stream);
        assert_eq!(old.done.load(Ordering::Acquire), 3);
        self.shared
            .mask
            .fetch_and(!(1 << completed.index), Ordering::AcqRel);
    }
    pub fn pending(&self) -> u32 {
        self.shared.mask.load(Ordering::Acquire).count_ones()
    }
    #[cfg(test)]
    pub fn test_target(&mut self, index: usize, url: String) {
        self.targets[index] = Some(url);
    }
    #[cfg(windows)]
    pub fn dns_stats(&self) -> Option<super::windows_dns::Stats> {
        self.http.dns_stats()
    }
    pub fn shutdown(mut self) -> Shutdown {
        self.stop();
        Shutdown {
            workers: std::mem::take(&mut self.workers),
        }
    }
    fn stop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
        for slot in &self.shared.slots {
            if let Some(life) = &*slot.lock().unwrap_or_else(|e| e.into_inner()) {
                life.cancel.cancel();
            }
        }
        self.http_tx.take();
        self.decode_tx.take();
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.stop();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
impl Drop for Reservation {
    fn drop(&mut self) {
        if !self.used {
            self.shared
                .mask
                .fetch_and(!(1 << self.index), Ordering::AcqRel);
        }
    }
}
fn receive<T>(rx: &Mutex<Receiver<T>>) -> Option<T> {
    rx.lock().unwrap_or_else(|e| e.into_inner()).recv().ok()
}
fn decode(ports: DecoderPorts) -> DecodeReceipt {
    let mut decoder = match mp3::Worker::open(ports) {
        Ok(d) => d,
        Err(stop) => {
            return DecodeReceipt {
                stop,
                packets: 0,
                frames: 0,
            };
        }
    };
    loop {
        match decoder.step() {
            mp3::Step::Packet(_) => {}
            mp3::Step::Backpressure => thread::sleep(Duration::from_millis(5)),
            mp3::Step::Stopped(stop) => {
                return DecodeReceipt {
                    stop,
                    packets: decoder.packets,
                    frames: decoder.frames,
                };
            }
        }
    }
}
