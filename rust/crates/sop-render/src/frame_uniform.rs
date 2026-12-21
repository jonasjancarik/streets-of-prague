//! Small, repeatedly submitted native uniforms. The comparison lives with
//! its destination, so rebuilding a material or device starts with no hit.
use crate::diagnostics::DrawStats;
use std::sync::Mutex;

pub(crate) struct FrameUniform<const N: usize> {
    buffer: wgpu::Buffer,
    previous: Mutex<Option<[u8; N]>>,
}

impl<const N: usize> From<wgpu::Buffer> for FrameUniform<N> {
    fn from(buffer: wgpu::Buffer) -> Self {
        Self { buffer, previous: Mutex::new(None) }
    }
}

impl<const N: usize> std::ops::Deref for FrameUniform<N> {
    type Target = wgpu::Buffer;
    fn deref(&self) -> &Self::Target { &self.buffer }
}

fn update<const N: usize>(previous: &mut Option<[u8; N]>, bytes: &[u8], write: impl FnOnce()) -> bool {
    if previous.as_ref().is_some_and(|old| old.as_slice() == bytes) {
        return false;
    }
    write();
    // A changed layout always uploads, even in a build with stale bounds.
    *previous = bytes.try_into().ok();
    true
}

impl<const N: usize> FrameUniform<N> {
    /// Each selected buffer has one writer. Compare the entire hot range,
    /// including the bytes for camera, cutaways and weather. Keep the queue
    /// write ordered with the retained value across concurrent submissions.
    pub(crate) fn upload(&self, queue: &wgpu::Queue, bytes: &[u8], stats: &mut DrawStats) {
        if update(&mut self.previous.lock().unwrap(), bytes, || queue.write_buffer(&self.buffer, 0, bytes)) {
            stats.upload_bytes += bytes.len() as u64;
            stats.upload_calls += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_complete_repeated_write_to_this_destination_is_redundant() {
        let mut last = None::<[u8; 8]>;
        let mut writes = 0;
        let mut send = |bytes: &[u8]| super::update(&mut last, bytes, || writes += 1);
        assert!(send(&[0; 8]));
        assert!(!send(&[0; 8]));
        // A bit change in a cut plane or signed zero remains observable.
        assert!(send(&[0, 0, 0, 0, 0, 0, 0, 128]));
        assert!(send(&[0; 8]));
        assert!(send(&[0; 4]));
        assert!(send(&[0; 8]));
        assert_eq!(writes, 5);
    }
}
