//! Unique encoded-producer / decoder-consumer / PCM-writer ports.
use super::*;
use std::time::Duration;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum InputEnd {
    Eof = 1,
    TransportFailure = 2,
    Cancelled = 3,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadState {
    Data(usize),
    Starved,
    End(InputEnd),
}
pub struct EncodedProducer(Worker);
pub struct EncodedConsumer(Worker);
pub struct DecodedWriter(pub(super) Worker);
pub struct DecoderPorts {
    pub input: EncodedConsumer,
    pub output: DecodedWriter,
}
impl Worker {
    pub fn split(mut self) -> (EncodedProducer, DecoderPorts) {
        // Arc::clone and these field moves have no user callbacks/fallible steps.
        // Until ownership is fully established the unsplit worker owns all bits.
        let part = |bit| Worker {
            shared: self.shared.clone(),
            slot: self.slot,
            key: self.key,
            retired: self.retired,
            done_bit: bit,
            _worker: PhantomData,
        };
        let producer = EncodedProducer(part(1));
        let input = EncodedConsumer(part(2));
        self.done_bit = 4;
        (
            producer,
            DecoderPorts {
                input,
                output: DecodedWriter(self),
            },
        )
    }
}
impl EncodedProducer {
    pub fn cancelled(&self) -> bool {
        !self.0.active()
            || self.0.shared.slots[self.0.slot]
                .retired_parts
                .load(Ordering::Acquire)
                & 2
                != 0
    }
    pub fn push(&mut self, bytes: &[u8]) -> Push {
        let s = &self.0.shared.slots[self.0.slot];
        if s.input_end.load(Ordering::Acquire) != 0
            || s.retired_parts.load(Ordering::Acquire) & 2 != 0
        {
            return Push::Cancelled;
        }
        let result = self.0.encoded(bytes);
        if result == Push::Accepted {
            self.0.shared.slots[self.0.slot].wake.notify_one();
        }
        result
    }
    pub fn finish(&mut self, end: InputEnd) -> Push {
        if !self.0.active() {
            return Push::Cancelled;
        }
        let s = &self.0.shared.slots[self.0.slot];
        if s.input_end
            .compare_exchange(0, end as u8, Ordering::Release, Ordering::Relaxed)
            .is_err()
        {
            return Push::Invalid;
        }
        s.wake.notify_all();
        Push::Accepted
    }
}
impl Drop for EncodedProducer {
    fn drop(&mut self) {
        let s = &self.0.shared.slots[self.0.slot];
        if s.matches(self.0.key) {
            let _ = s.input_end.compare_exchange(
                0,
                InputEnd::Cancelled as u8,
                Ordering::Release,
                Ordering::Relaxed,
            );
            s.wake.notify_all();
        }
    }
}
impl EncodedConsumer {
    pub fn read(&mut self, out: &mut [u8]) -> ReadState {
        if out.is_empty() {
            return ReadState::Data(0);
        }
        if !self.0.active() {
            return ReadState::End(InputEnd::Cancelled);
        }
        let s = &self.0.shared.slots[self.0.slot];
        let end = s.input_end.load(Ordering::Acquire);
        // Failure/cancellation invalidate outstanding input; only EOF drains it.
        if end > 1 {
            return ReadState::End(if end == 2 {
                InputEnd::TransportFailure
            } else {
                InputEnd::Cancelled
            });
        }
        let len = out.len().min(MAX_CHUNK);
        let n = s.encoded.pop_into(&mut out[..len]);
        if n != 0 {
            ReadState::Data(n)
        } else if end == 1 {
            ReadState::End(InputEnd::Eof)
        } else {
            ReadState::Starved
        }
    }
    pub fn wait(&self) {
        let s = &self.0.shared.slots[self.0.slot];
        // Worker-only lock. Producers notify without taking it; timed recheck
        // also bounds a lost wake between the lock-free predicate and wait.
        let guard = s.wait.lock().unwrap_or_else(|e| e.into_inner());
        let _ = s.wake.wait_timeout(guard, Duration::from_millis(5));
    }
}
impl DecodedWriter {
    pub fn cancelled(&self) -> bool {
        self.0.cancelled()
    }
    pub fn profile(&mut self, channels: u8) -> Push {
        self.0.profile(44100, channels)
    }
    pub fn pcm(&mut self, frames: &[[f32; 2]]) -> Push {
        self.0.pcm(frames)
    }
}
