//! Fallible equivalent of wgpu's mapped-at-creation BufferInit copy. A device
//! can disappear between creation and mapping; util::DeviceExt panics there.
//! Bytes, usage and COPY_BUFFER_ALIGNMENT padding remain unchanged.
use std::fmt;
#[derive(Debug)]
pub enum Error {
    Size { label: &'static str },
    Mapping { label: &'static str, reason: String },
    Contents { label: &'static str, reason: String },
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { label } => write!(f, "{label}: upload buffer size exceeds device limit"),
            Self::Mapping { label, reason } => {
                write!(f, "{label}: mapped upload unavailable: {reason}")
            }
            Self::Contents { label, reason } => write!(f, "{label}: upload contents refused: {reason}"),
        }
    }
}
impl std::error::Error for Error {}
fn padded_size(len: usize, limit: u64, label: &'static str) -> Result<u64, Error> {
    if len == 0 {
        return Ok(0);
    }
    let mask = wgpu::COPY_BUFFER_ALIGNMENT - 1;
    let bytes = u64::try_from(len)
        .ok()
        .and_then(|n| n.checked_add(mask))
        .map(|n| (n & !mask).max(wgpu::COPY_BUFFER_ALIGNMENT));
    bytes.filter(|&n| n <= limit).ok_or(Error::Size { label })
}
pub(crate) fn create(
    device: &wgpu::Device,
    label: &'static str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> Result<wgpu::Buffer, Error> {
    let size = padded_size(contents.len(), device.limits().max_buffer_size, label)?;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: size != 0,
    });
    if size != 0 {
        let mut mapped = buffer
            .get_mapped_range_mut(..)
            .map_err(|error| Error::Mapping {
                label,
                reason: error.to_string(),
            })?;
        mapped.slice(..contents.len()).copy_from_slice(contents);
        drop(mapped);
        buffer.unmap();
    }
    Ok(buffer)
}
/// Fill the already-paid final mapped allocation without a second full CPU
/// decoding buffer. A failed writer is unmapped and destroyed before return.
pub(crate) fn create_filled(
    device: &wgpu::Device,
    label: &'static str,
    len: usize,
    usage: wgpu::BufferUsages,
    fill: impl FnOnce(&mut wgpu::WriteOnly<'_, [u8]>) -> Result<(), String>,
) -> Result<wgpu::Buffer, Error> {
    let size = padded_size(len, device.limits().max_buffer_size, label)?;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label), size, usage, mapped_at_creation: size != 0,
    });
    if size != 0 {
        let mut mapped = buffer.get_mapped_range_mut(..).map_err(|error| Error::Mapping {
            label, reason: error.to_string(),
        })?;
        let result = fill(&mut mapped.slice(..len));
        drop(mapped);
        buffer.unmap();
        result.map_err(|reason| Error::Contents { label, reason })?;
    }
    Ok(buffer)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn init_size_matches_wgpu_padding_and_refuses_before_allocation() {
        for n in [0, 1, 2, 3, 4, 5, 44, 80, 8192 * 44] {
            let expected = if n == 0 {
                0
            } else {
                ((n as u64 + 3) & !3).max(4)
            };
            assert_eq!(padded_size(n, u64::MAX, "fixture").unwrap(), expected);
            if expected > 0 {
                assert!(matches!(
                    padded_size(n, expected - 1, "fixture"),
                    Err(Error::Size { .. })
                ));
            }
        }
        if usize::BITS == 64 {
            assert!(padded_size(usize::MAX, u64::MAX, "fixture").is_err());
        } else {
            assert_eq!(padded_size(usize::MAX,u64::MAX,"fixture").unwrap(),1u64<<32);
        }
    }
}

/// The final resident buffer is prepaid in full; Queue prefixes have a separate
/// same-owner window. This allocates no initial full-buffer staging copy.
pub(crate) fn empty(device:&wgpu::Device,label:&'static str,bytes:usize,usage:wgpu::BufferUsages)->Result<wgpu::Buffer,Error>{
    let size=padded_size(bytes,device.limits().max_buffer_size,label)?;
    Ok(device.create_buffer(&wgpu::BufferDescriptor{label:Some(label),size,usage:usage|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}))
}
