//! Current Source light blockers and real source identities, never actor owners.
use anyhow::{Result, ensure};
use sop_core::{city_identity::CityActorId, trams::TramId};
use sop_render::{
    lamp_shadows::{self, Bank, Block, Pick},
    street_lamps::Pool,
};
use sop_world::{MapIndex, streaming::TileId};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum LampOrigin {
    Survey(u32),
    Generated([u64; 2], u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Key {
    Vehicle(crate::native_vehicle_lights::Key),
    Person(CityActorId),
    Walker,
    Rider(crate::native_vehicle_lights::Key),
    Tram(TramId, u8),
    Lamp {
        row: u32,
        origin: LampOrigin,
    },
    Wire {
        tile: TileId,
        ordinal: u32,
        source: [u8; 32],
        json: [u8; 32],
    },
}
pub const CPU_BYTES: usize = size_of::<State>()
    + lamp_shadows::BANK_HEAP_BYTES
    + lamp_shadows::BLOCKS * (size_of::<Key>() + 2 + 8)
    + lamp_shadows::POOLS * size_of::<Pick>();
pub struct State {
    pub close: sop_render::lamp_shadows::close::Close,
    map: Weak<MapIndex>,
    epoch: Option<u32>,
    pub bank: Bank,
    pub picks: Vec<Pick>,
    keys: Vec<Key>,
    order: Vec<u16>,
    lamps: Vec<(u32, u32)>,
    pub level: u8,
    pub prepared: bool,
    pub pending: usize,
}
fn reserve<T>(n: usize) -> Result<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(n)?;
    ensure!(out.capacity() == n, "Source lamp shadow exact buffer");
    Ok(out)
}
impl State {
    pub fn new(requested: bool) -> Result<Option<Self>> {
        if !requested {
            return Ok(None);
        }
        Ok(Some(Self {
            close: Default::default(),
            map: Weak::new(),
            epoch: None,
            bank: Bank::new()?,
            picks: reserve(lamp_shadows::POOLS)?,
            keys: reserve(lamp_shadows::BLOCKS)?,
            order: reserve(lamp_shadows::BLOCKS)?,
            lamps: reserve(lamp_shadows::BLOCKS)?,
            level: 0,
            prepared: false,
            pending: 0,
        }))
    }
    pub fn begin(&mut self, epoch: u32, map: &Arc<MapIndex>, level: u8) -> Result<()> {
        ensure!(level <= 3, "Source lamplight tier");
        if self.epoch!=Some(epoch)||!Weak::ptr_eq(&self.map,&Arc::downgrade(map)){self.close.reset();}
        self.map = Arc::downgrade(map);
        self.epoch = Some(epoch);
        self.bank.clear();
        self.picks.clear();
        self.keys.clear();
        self.order.clear();
        self.lamps.clear();
        self.level = level;
        self.prepared = false;
        self.pending = 0;
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Source put parameters plus full source identity"
    )]
    pub fn push(
        &mut self,
        key: Key,
        point: [f64; 2],
        heading: f64,
        halves: [f64; 2],
        ground: f64,
        tall: f64,
    ) -> Result<()> {
        ensure!(
            !self.keys.contains(&key),
            "duplicate Source lamplight block owner"
        );
        if let Some(i) = self.bank.push(
            point,
            Block::from_source(point, heading, halves, ground, tall)?,
        ) {
            self.keys.push(key);
            if let Key::Lamp { row, .. } = key {
                self.lamps.push((row, i));
            }
        }
        Ok(())
    }
    pub fn finish_blocks(&mut self) {
        self.bank.finish();
        self.order.extend((0..self.keys.len()).map(|i| i as u16));
        let keys = &self.keys;
        self.order
            .sort_unstable_by_key(|i| keys[usize::from(*i)].order());
        self.lamps.sort_unstable_by_key(|p| p.0);
    }
    pub(crate) fn vehicle_at(&self,ordinal:usize)->Option<crate::native_vehicle_lights::Key>{match self.keys.get(ordinal){Some(Key::Vehicle(key))=>Some(*key),_=>None}}
    pub fn owner(&self, key: Key) -> Option<u32> {
        self.order
            .binary_search_by(|i| self.keys[usize::from(*i)].order().cmp(&key.order()))
            .ok()
            .map(|i| u32::from(self.order[i]))
    }
    pub fn lamp(&self, row: u32) -> Option<u32> {
        self.lamps
            .binary_search_by_key(&row, |p| p.0)
            .ok()
            .map(|i| self.lamps[i].1)
    }
    pub fn pool(&mut self, pool: &Pool, skip: Option<u32>) -> Result<()> {
        ensure!(
            self.picks.len() < lamp_shadows::POOLS,
            "Source lamplight pool count"
        );
        let kind = pool.at[3] as u32 % 8;
        let point = [f64::from(pool.at[0]), -f64::from(pool.at[1])];
        let (point, reach) = if kind % 2 == 1 {
            (
                [
                    point[0] + f64::from(pool.shape[0] * pool.shape[2]) * 0.5,
                    point[1] - f64::from(pool.shape[1] * pool.shape[2]) * 0.5,
                ],
                f64::from(pool.shape[2]) * 0.5 + f64::from(pool.shape[3]),
            )
        } else {
            (point, f64::from(pool.shape[2].max(pool.shape[3])))
        };
        self.picks.push(
            if !self.bank.blocks().is_empty() && self.level > 0 && pool.colour[3] > 0. {
                self.bank.pick(point, reach, skip, self.level)?
            } else {
                Pick::default()
            },
        );
        Ok(())
    }
    pub fn current(&self, epoch: u32, map: &Arc<MapIndex>) -> bool {
        self.prepared && self.epoch == Some(epoch) && self.map.ptr_eq(&Arc::downgrade(map))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"prepared":self.prepared,"level":self.level,"epoch":self.epoch,"pending":self.pending,"blocks":self.bank.blocks().len(),"source_truncated":self.bank.truncated,"pools":self.picks.len(),"cpu_allowance_bytes":CPU_BYTES,"samples":self.keys.iter().zip(self.bank.blocks()).take(8).map(|(key,b)|serde_json::json!({"key":key,"at":b.at,"shape":b.shape})).collect::<Vec<_>>(),"ultra_slots":self.close.slots()})
    }
}

impl Key {
    fn order(self) -> [u64; 12] {
        let mut out = [0; 12];
        let vehicle = |key| match key {
            crate::native_vehicle_lights::Key::Original => [0, 0],
            crate::native_vehicle_lights::Key::City(id) => [1, id.encoded()],
        };
        match self {
            Self::Vehicle(k) => {
                out[0] = 0;
                out[1..3].copy_from_slice(&vehicle(k));
            }
            Self::Person(id) => {
                out[0] = 1;
                out[1] = id.encoded();
            }
            Self::Walker => out[0] = 2,
            Self::Rider(k) => {
                out[0] = 3;
                out[1..3].copy_from_slice(&vehicle(k));
            }
            Self::Tram(id, part) => {
                out[0] = 4;
                out[1] = id.0;
                out[2] = u64::from(part);
            }
            Self::Lamp { row, origin } => {
                out[0] = 5;
                out[1] = u64::from(row);
                match origin {
                    LampOrigin::Survey(id) => {
                        out[2] = 0;
                        out[3] = u64::from(id);
                    }
                    LampOrigin::Generated(p, k) => {
                        out[2] = 1;
                        out[3] = p[0];
                        out[4] = p[1];
                        out[5] = u64::from(k);
                    }
                }
            }
            Self::Wire {
                tile,
                ordinal,
                source,
                json,
            } => {
                out[0] = 6;
                out[1] = u64::from(tile.0 as u32);
                out[2] = u64::from(tile.1 as u32);
                out[3] = u64::from(ordinal);
                for (i, c) in source
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .chain(json.as_chunks::<8>().0)
                    .enumerate()
                {
                    out[4 + i] = u64::from_le_bytes(*c);
                }
            }
        }
        out
    }
}
