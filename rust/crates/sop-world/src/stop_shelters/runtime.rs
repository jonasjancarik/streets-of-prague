//! One map-owned identity/bitset for aliases of actual Source OSM shelters.
//! Registration is cold; ordinary grid queries read one atomic word only.
use super::{MAX_PANES, MapIndex};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    namespace: u8,
    id: u64,
}
impl Identity {
    fn parse(value: &str) -> Result<Self> {
        let (kind, id) = value
            .split_once('/')
            .context("shelter actual OSM namespace")?;
        let namespace = match kind {
            "node" => 0,
            "way" => 1,
            "relation" => 2,
            _ => anyhow::bail!("unsupported shelter OSM namespace"),
        };
        let number = id.parse::<u64>()?;
        ensure!(
            number > 0 && number.to_string() == id,
            "shelter canonical OSM identity"
        );
        Ok(Self {
            namespace,
            id: number,
        })
    }
}
struct Key {
    identity: Identity,
    rings: [u8; 32],
}
struct Keys {
    map: Weak<MapIndex>,
    bound: bool,
    rows: Vec<Key>,
}
pub struct Runtime {
    keys: Mutex<Keys>,
    broken: [AtomicU64; MAX_PANES.div_ceil(64)],
    epoch: AtomicU64,
    revision: AtomicU64,
}
impl Default for Runtime {
    fn default() -> Self {
        Self {
            keys: Mutex::new(Keys {
                map: Weak::new(),
                bound: false,
                rows: Vec::with_capacity(MAX_PANES),
            }),
            broken: std::array::from_fn(|_| AtomicU64::new(0)),
            epoch: AtomicU64::new(0),
            revision: AtomicU64::new(0),
        }
    }
}
impl Runtime {
    pub fn reservation_bytes() -> usize {
        size_of::<Self>() + MAX_PANES * size_of::<Key>() + 2 * size_of::<usize>()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self
                .keys
                .lock()
                .expect("Source shelter keys")
                .rows
                .capacity()
                * size_of::<Key>()
            + 2 * size_of::<usize>()
    }
    pub(super) fn register(
        &self,
        map: &Arc<MapIndex>,
        id: &str,
        rings: &crate::bounded::Polygon,
    ) -> Result<u16> {
        let identity = Identity::parse(id)?;
        let digest = crate::asset_hash::sha256(&serde_json::to_vec(rings)?);
        let mut keys = self
            .keys
            .lock()
            .map_err(|_| anyhow::anyhow!("Source shelter keys poisoned"))?;
        if keys.bound {
            ensure!(
                keys.map.ptr_eq(&Arc::downgrade(map)) && keys.map.strong_count() > 0,
                "shelter actual map owner"
            );
        } else {
            keys.map = Arc::downgrade(map);
            keys.bound = true;
        }
        if let Some((i, old)) = keys
            .rows
            .iter()
            .enumerate()
            .find(|(_, k)| k.identity == identity)
        {
            ensure!(
                old.rings == digest,
                "same OSM shelter changed outline within actual map scope"
            );
            return Ok(i as u16);
        }
        ensure!(
            keys.rows.len() < MAX_PANES && keys.rows.capacity() == MAX_PANES,
            "whole Source shelter map identity capacity"
        );
        let slot = keys.rows.len();
        keys.rows.push(Key {
            identity,
            rings: digest,
        });
        Ok(slot as u16)
    }
    pub fn bind_scene(&self, map: &Arc<MapIndex>, epoch: u64) -> Result<()> {
        ensure!(epoch > 0, "Source shelter scene epoch");
        let keys = self
            .keys
            .lock()
            .map_err(|_| anyhow::anyhow!("Source shelter keys poisoned"))?;
        ensure!(
            keys.bound && keys.map.ptr_eq(&Arc::downgrade(map)) && keys.map.strong_count() > 0,
            "Source shelter Scene/map owner"
        );
        let prior = self.epoch.load(Ordering::Acquire);
        ensure!(epoch >= prior, "stale Source shelter scene publication");
        if prior != epoch {
            for word in &self.broken {
                word.store(0, Ordering::Release);
            }
            self.epoch.store(epoch, Ordering::Release);
            self.revision.fetch_add(1, Ordering::AcqRel);
        }
        Ok(())
    }
    pub(super) fn broken(&self, slot: u16) -> bool {
        let slot = usize::from(slot);
        self.broken[slot / 64].load(Ordering::Acquire) & (1u64 << (slot % 64)) != 0
    }
    pub(super) fn shatter(&self, slot: u16, epoch: u64) -> bool {
        let Ok(_keys) = self.keys.lock() else {
            return false;
        };
        if self.epoch.load(Ordering::Acquire) != epoch {
            return false;
        }
        let slot = usize::from(slot);
        if self.broken[slot / 64].fetch_or(1u64 << (slot % 64), Ordering::AcqRel)
            & (1u64 << (slot % 64))
            != 0
        {
            return false;
        }
        self.revision.fetch_add(1, Ordering::AcqRel);
        true
    }
    pub fn epoch(&self) -> u64 {
        self.epoch.load(Ordering::Acquire)
    }
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
    pub fn status(&self) -> serde_json::Value {
        let keys = self.keys.lock().expect("Source shelter keys");
        serde_json::json!({"epoch":self.epoch.load(Ordering::Acquire),"registered":keys.rows.len(),"capacity":MAX_PANES,"broken":keys.rows.iter().enumerate().filter(|(i,_)|self.broken(*i as u16)).map(|(_,k)|serde_json::json!({"namespace":k.identity.namespace,"id":k.identity.id})).collect::<Vec<_>>(),"reserved_bytes":Self::reservation_bytes(),"revision":self.revision()})
    }
}
