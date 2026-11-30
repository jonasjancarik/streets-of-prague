//! Private raw MPEG1 Layer III worker. No HTTP/media-event/timeline policy.
use super::media::{
    Push,
    ports::{DecodedWriter, DecoderPorts, EncodedConsumer, InputEnd, ReadState},
};
use std::{
    io::{self, Read},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, AtomicUsize, Ordering},
    },
};
use symphonia::core::{
    audio::{AudioBufferRef, Signal},
    codecs::{CODEC_TYPE_MP3, Decoder, DecoderOptions},
    errors::Error,
    formats::{FormatOptions, FormatReader},
    io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource},
};
use symphonia::default::formats::MpaReader;
const INITIAL_READ: usize = 128 * 1024;
const PACKET_READ: usize = 64 * 1024;
pub const DECODER_CAP: usize = 256 * 1024;
pub const GLOBAL_CAP: usize = 512 * 1024;
pub const APPLICATION_CAP: usize = 6 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[repr(u8)]
pub enum Stop {
    EofBoundaryUnknown = 1,
    TransportFailure,
    Cancelled,
    LocalLimit,
    LocalUnsupported,
    DecodeFailure,
}
struct Budget {
    left: AtomicUsize,
    terminal: AtomicU8,
}
struct Input {
    consumer: Mutex<EncodedConsumer>,
    budget: Arc<Budget>,
}
impl Read for Input {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        loop {
            let left = self.budget.left.load(Ordering::Relaxed);
            if left == 0 {
                return self.fail(Stop::LocalLimit);
            }
            let n = out.len().min(left);
            let mut c = self.consumer.lock().unwrap_or_else(|e| e.into_inner());
            match c.read(&mut out[..n]) {
                ReadState::Data(n) => {
                    self.budget.left.fetch_sub(n, Ordering::Relaxed);
                    return Ok(n);
                }
                ReadState::Starved => c.wait(),
                ReadState::End(InputEnd::Eof) => return Ok(0),
                ReadState::End(end) => {
                    drop(c);
                    return self.fail(if end == InputEnd::Cancelled {
                        Stop::Cancelled
                    } else {
                        Stop::TransportFailure
                    });
                }
            }
        }
    }
}
impl Input {
    fn fail(&self, reason: Stop) -> io::Result<usize> {
        self.budget.terminal.store(reason as u8, Ordering::Relaxed);
        Err(io::Error::other("terminal bounded MP3 input"))
    }
}
/// Skip only explicitly admitted leading ID3 headers; never instantiate the
/// upstream unbounded ID3 metadata reader. Preserve non-ID3 prefix verbatim.
struct Prefix {
    input: Input,
    bytes: [u8; 10],
    at: usize,
    len: usize,
}
impl Prefix {
    fn new(mut input: Input) -> Result<Self, Stop> {
        let mut bytes = [0; 10];
        let mut tags = 0;
        let mut total = 0;
        loop {
            let mut len = 0;
            while len < 10 {
                match input.read(&mut bytes[len..]) {
                    Ok(0) => break,
                    Ok(n) => len += n,
                    Err(_) => return Err(terminal(&input.budget, Stop::DecodeFailure)),
                }
            }
            if len < 3 || &bytes[..3] != b"ID3" {
                return Ok(Self {
                    input,
                    bytes,
                    at: 0,
                    len,
                });
            }
            if len != 10 {
                return Err(Stop::DecodeFailure);
            }
            if !matches!(bytes[3], 2..=4)
                || bytes[4] != 0
                || bytes[5] != 0
                || bytes[6..].iter().any(|b| b & 128 != 0)
            {
                return Err(Stop::LocalUnsupported);
            }
            tags += 1;
            let size = bytes[6..]
                .iter()
                .fold(0usize, |n, b| n * 128 + usize::from(*b));
            total += 10 + size;
            if tags > 4 || total > 65536 {
                return Err(Stop::LocalLimit);
            }
            let mut left = size;
            let mut scratch = [0; 1024];
            while left != 0 {
                let n = left.min(scratch.len());
                match input.read(&mut scratch[..n]) {
                    Ok(0) => return Err(Stop::DecodeFailure),
                    Ok(n) => left -= n,
                    Err(_) => return Err(terminal(&input.budget, Stop::DecodeFailure)),
                }
            }
        }
    }
}
impl Read for Prefix {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.at < self.len {
            let n = out.len().min(self.len - self.at);
            out[..n].copy_from_slice(&self.bytes[self.at..self.at + n]);
            self.at += n;
            Ok(n)
        } else {
            self.input.read(out)
        }
    }
}
fn terminal(b: &Budget, fallback: Stop) -> Stop {
    match b.terminal.load(Ordering::Relaxed) {
        2 => Stop::TransportFailure,
        3 => Stop::Cancelled,
        4 => Stop::LocalLimit,
        _ => fallback,
    }
}
pub struct Worker {
    reader: MpaReader,
    codec: Box<dyn Decoder>,
    output: DecodedWriter,
    budget: Arc<Budget>,
    channels: u8,
    pending: [[f32; 2]; 1152],
    pending_len: usize,
    profile_sent: bool,
    stopped: Option<Stop>,
    pub packets: u64,
    pub frames: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Packet(usize),
    Backpressure,
    Stopped(Stop),
}
impl Worker {
    /// May block for genuine input. Call only on the decoder worker thread.
    pub fn open(ports: DecoderPorts) -> Result<Self, Stop> {
        let budget = Arc::new(Budget {
            left: AtomicUsize::new(INITIAL_READ),
            terminal: AtomicU8::new(0),
        });
        let prefix = Prefix::new(Input {
            consumer: Mutex::new(ports.input),
            budget: budget.clone(),
        })?;
        let mss = MediaSourceStream::new(
            Box::new(ReadOnlySource::new(prefix)),
            MediaSourceStreamOptions { buffer_len: 65536 },
        );
        let reader = MpaReader::try_new(
            mss,
            &FormatOptions {
                enable_gapless: false,
                ..Default::default()
            },
        )
        .map_err(|_| terminal(&budget, Stop::DecodeFailure))?;
        // Upstream strict-first-frame lookahead intentionally tolerates a failed
        // next-header read. Our terminal budget/cancel failure is not EOF.
        if budget.terminal.load(Ordering::Relaxed) != 0 {
            return Err(terminal(&budget, Stop::DecodeFailure));
        }
        let params = &reader
            .default_track()
            .ok_or(Stop::LocalUnsupported)?
            .codec_params;
        let channels = params.channels.ok_or(Stop::LocalUnsupported)?.count() as u8;
        if params.codec != CODEC_TYPE_MP3
            || params.sample_rate != Some(44100)
            || !matches!(channels, 1 | 2)
        {
            return Err(Stop::LocalUnsupported);
        }
        let codec = symphonia::default::get_codecs()
            .make(params, &DecoderOptions::default())
            .map_err(|_| Stop::LocalUnsupported)?;
        Ok(Self {
            reader,
            codec,
            output: ports.output,
            budget,
            channels,
            pending: [[0.; 2]; 1152],
            pending_len: 0,
            profile_sent: false,
            stopped: None,
            packets: 0,
            frames: 0,
        })
    }
    pub fn step(&mut self) -> Step {
        if let Some(s) = self.stopped {
            return Step::Stopped(s);
        }
        if self.output.cancelled() {
            return self.stop(Stop::Cancelled);
        }
        if !self.profile_sent {
            match self.output.profile(self.channels) {
                Push::Accepted => self.profile_sent = true,
                Push::Full => return Step::Backpressure,
                Push::Generation => return self.stop(Stop::LocalLimit),
                Push::Unsupported | Push::Invalid => return self.stop(Stop::LocalUnsupported),
                Push::Cancelled => return self.stop(Stop::Cancelled),
            }
        }
        if self.pending_len == 0 {
            self.budget.left.store(PACKET_READ, Ordering::Relaxed);
            let packet = match self.reader.next_packet() {
                Ok(p) => p, Err(e) => return self.stop(terminal(&self.budget, if matches!(e, Error::IoError(ref e) if e.kind() == io::ErrorKind::UnexpectedEof) { Stop::EofBoundaryUnknown } else { Stop::DecodeFailure })),
            };
            if self.budget.terminal.load(Ordering::Relaxed) != 0 {
                return self.stop(terminal(&self.budget, Stop::DecodeFailure));
            }
            let b = packet.data.as_ref();
            if b.len() < 4
                || b[0] != 255
                || b[1] & 0xfe != 0xfa
                || b[2] & 12 != 0
                || (if b[3] >> 6 == 3 { 1 } else { 2 }) != self.channels
            {
                return self.stop(Stop::LocalUnsupported);
            }
            let decoded = match self.codec.decode(&packet) {
                Ok(AudioBufferRef::F32(b)) => b,
                _ => return self.stop(Stop::DecodeFailure),
            };
            let n = decoded.frames();
            if n > self.pending.len() {
                return self.stop(Stop::LocalLimit);
            }
            for (i, frame) in self.pending[..n].iter_mut().enumerate() {
                frame[0] = decoded.chan(0)[i];
                frame[1] = decoded.chan(usize::from(self.channels - 1))[i];
            }
            self.pending_len = n;
            self.packets += 1;
        }
        match self.output.pcm(&self.pending[..self.pending_len]) {
            Push::Accepted => {
                let n = self.pending_len;
                self.pending_len = 0;
                self.frames += n as u64;
                Step::Packet(n)
            }
            Push::Full => Step::Backpressure,
            Push::Cancelled => self.stop(Stop::Cancelled),
            Push::Generation => self.stop(Stop::LocalLimit),
            Push::Unsupported | Push::Invalid => self.stop(Stop::LocalUnsupported),
        }
    }
    fn stop(&mut self, s: Stop) -> Step {
        self.stopped = Some(s);
        Step::Stopped(s)
    }
}
