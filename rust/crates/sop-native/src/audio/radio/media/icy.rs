//! Explicit ICY body deframing only: no HTTP/header/event interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Interval,
    Chunk,
    Output,
    TruncatedMetadata,
}
#[derive(Clone, Copy)]
pub struct Icy {
    interval: Option<usize>,
    audio: usize,
    metadata: usize,
    length: bool,
}
impl Icy {
    pub fn new(interval: Option<usize>) -> Result<Self, Error> {
        if interval.is_some_and(|n| n == 0 || n > 1_048_576) {
            return Err(Error::Interval);
        }
        Ok(Self {
            interval,
            audio: interval.unwrap_or(0),
            metadata: 0,
            length: false,
        })
    }
    /// Capacity is checked before state/output changes; metadata is skipped, never
    /// decoded/copied or interpreted as source station metadata.
    pub fn push(&mut self, input: &[u8], out: &mut [u8]) -> Result<usize, Error> {
        if input.len() > 16_384 {
            return Err(Error::Chunk);
        }
        if out.len() < input.len() {
            return Err(Error::Output);
        }
        let Some(interval) = self.interval else {
            out[..input.len()].copy_from_slice(input);
            return Ok(input.len());
        };
        let mut n = 0;
        for &v in input {
            if self.metadata > 0 {
                self.metadata -= 1;
                if self.metadata == 0 {
                    self.audio = interval;
                }
                continue;
            }
            if self.length {
                self.length = false;
                self.metadata = usize::from(v) * 16;
                if self.metadata == 0 {
                    self.audio = interval;
                }
                continue;
            }
            out[n] = v;
            n += 1;
            self.audio -= 1;
            if self.audio == 0 {
                self.length = true;
            }
        }
        Ok(n)
    }
    pub fn finish(&self) -> Result<(), Error> {
        if self.length || self.metadata > 0 {
            Err(Error::TruncatedMetadata)
        } else {
            Ok(())
        }
    }
}
