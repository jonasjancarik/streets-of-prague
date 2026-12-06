//! Pure retained CPU catalogue owner; no App, Scene or preparation scheduling.
use sop_world::{models::avatar::PreparedAvatar, streaming::TemporaryCpu};
use std::{mem::size_of, sync::Arc};
/// The already-live M013 template has two historical raw borrowers. Both
/// retain this same paid owner before warming can be cancelled or completed.
pub struct Original {
    pub prepared: Arc<PreparedAvatar>,
    memory: std::sync::Mutex<TemporaryCpu>,
}
impl Original {
    pub fn new<T>(
        cache: &sop_world::streaming::Cache<T>,
        prepared: Arc<PreparedAvatar>,
    ) -> anyhow::Result<Arc<Self>> {
        use anyhow::Context;
        let bytes = prepared.retained_bytes() + size_of::<Self>() + 6 * size_of::<usize>();
        let memory = cache
            .reserve_temporary_cpu(bytes)
            .context("actual retained M013 template and original-owner headers")?;
        Ok(Arc::new(Self {
            prepared,
            memory: std::sync::Mutex::new(memory),
        }))
    }
    pub fn prepare_handoff<T>(
        self: &Arc<Self>,
        cache: &sop_world::streaming::Cache<T>,
    ) -> anyhow::Result<OriginalTransfer> {
        use anyhow::Context;
        let old = self.memory.lock().expect("actual original template credit");
        let memory = if cache.owns_temporary_cpu(&old) {
            None
        } else {
            Some(
                cache
                    .reserve_temporary_cpu(old.bytes())
                    .context("incoming Cache actual original template")?,
            )
        };
        Ok(OriginalTransfer {
            owner: Arc::clone(self),
            memory,
        })
    }
}
pub struct OriginalTransfer {
    owner: Arc<Original>,
    memory: Option<TemporaryCpu>,
}
impl OriginalTransfer {
    pub fn publish(self) {
        if let Some(memory) = self.memory {
            *self
                .owner
                .memory
                .lock()
                .expect("actual original template credit") = memory;
        }
    }
}
pub struct Prepared {
    pub sources: [Arc<PreparedAvatar>; 14],
    pub(super) memory: std::sync::Mutex<Memory>,
    pub original: Arc<Original>,
}
impl Prepared {
    pub fn source(&self, choice: usize) -> Option<&PreparedAvatar> {
        self.sources.get(choice).map(Arc::as_ref)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + size_of::<Original>()
            + 2 * size_of::<usize>()
            + 2 * size_of::<usize>()
            + self
                .sources
                .iter()
                .map(|p| p.retained_bytes() + 2 * size_of::<usize>())
                .sum::<usize>()
    }
}

pub(super) struct Memory {
    pub rows: [Option<TemporaryCpu>; 14],
    pub header: TemporaryCpu,
}
pub(super) struct CacheHandoff {
    owner: Arc<Prepared>,
    rows: [Option<TemporaryCpu>; 14],
    header: Option<TemporaryCpu>,
}
impl Prepared {
    pub(super) fn prepare_cache_handoff<T>(
        self: &Arc<Self>,
        cache: &sop_world::streaming::Cache<T>,
    ) -> anyhow::Result<CacheHandoff> {
        use anyhow::Context;
        let old = self.memory.lock().expect("actual donor CPU credit lock");
        let mut rows = std::array::from_fn(|_| None);
        for (next, old) in rows.iter_mut().zip(&old.rows) {
            if let Some(old) = old
                && !cache.owns_temporary_cpu(old)
            {
                *next = Some(
                    cache
                        .reserve_temporary_cpu(old.bytes())
                        .context("incoming Cache actual retained donor CPU")?,
                );
            }
        }
        let header = if cache.owns_temporary_cpu(&old.header) {
            None
        } else {
            Some(
                cache
                    .reserve_temporary_cpu(old.header.bytes())
                    .context("incoming Cache donor source headers")?,
            )
        };
        Ok(CacheHandoff {
            owner: Arc::clone(self),
            rows,
            header,
        })
    }
}
impl CacheHandoff {
    pub(super) fn publish(self) {
        let mut old = self
            .owner
            .memory
            .lock()
            .expect("actual donor CPU credit lock");
        for (old, next) in old.rows.iter_mut().zip(self.rows) {
            if let Some(next) = next {
                *old = Some(next);
            }
        }
        if let Some(header) = self.header {
            old.header = header;
        }
    }
}
