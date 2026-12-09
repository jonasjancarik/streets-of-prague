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
    /// Source lightOpt.blocks person shape, shared by every live provider.
    /// A visible person without genuine support holds the complete picture.
    pub fn person(
        &mut self,
        view: sop_render::source_viewpoint::View,
        key: Key,
        point: [f64; 2],
        heading: f64,
        ground: Option<f64>,
        lying: bool,
    ) -> Result<()> {
        if (point[0] - view.point[0]).abs() > view.radius
            || (point[1] - view.point[1]).abs() > view.radius
        {
            return Ok(());
        }
        let Some(ground) = ground.filter(|h| h.is_finite()) else {
            self.pending += 1;
            return Ok(());
        };
        self.push(
            key,
            point,
            heading,
            if lying { [0.8, -0.25] } else { [0.15, -0.22] },
            ground,
            if lying { 0.3 } else { 1.75 },
        )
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

#[cfg(test)]
mod person_tests {
    use super::*;
    #[test]
    fn source_person_blocks_keep_current_ids_support_shapes_and_fixed_bank() {
        use sop_core::{city_identity::CityIds,network::GraphBudget};
        let budget=GraphBudget::new(Default::default());
        let ids=CityIds::new(&budget,3).unwrap();
        let first=ids.allocate().unwrap();let second=ids.allocate().unwrap();
        let a=Key::Person(first.id());let b=Key::Person(second.id());
        let view=sop_render::source_viewpoint::View{point:[0.,0.],height:20.,radius:50.,box_xy:None};
        let mut state=State::new(true).unwrap().unwrap();
        let bytes=state.bank.retained_bytes();
        state.person(view,a,[-1.,0.],0.,Some(3.),false).unwrap();
        assert_eq!(state.bank.blocks()[0].shape,[0.15,-0.22,4.75,3.]);
        assert!(state.person(view,a,[-1.,0.],0.,Some(3.),false).is_err(),"same full ID cannot acquire a second block");
        state.person(view,b,[1.,0.],0.,None,true).unwrap();
        state.person(view,b,[1.,0.],0.,Some(f64::NAN),true).unwrap();
        assert_eq!(state.pending,2);assert_eq!(state.bank.blocks().len(),1,"no fabricated floor/block while support is missing");
        state.person(view,b,[1.,0.],0.,Some(3.),true).unwrap();
        assert_eq!(state.bank.blocks()[1].shape,[0.8,-0.25,3.3,3.]);
        state.person(view,b,[51.,0.],0.,None,true).unwrap();
        assert_eq!(state.pending,2,"unchanged Source visibility runs before support");
        let third=ids.allocate().unwrap();
        assert!(state.person(view,Key::Person(third.id()),[f64::NAN,0.],0.,Some(3.),false).is_err());
        state.finish_blocks();
        assert_eq!(state.owner(a),Some(0));assert_eq!(state.owner(b),Some(1));
        assert_eq!(&state.bank.pick([0.,0.],5.,None,3).unwrap().ids[..3],&[0,1,-1],"ties retain original provider insertion order");
        assert_eq!(state.bank.retained_bytes(),bytes);
        assert_eq!(state.keys.capacity(),lamp_shadows::BLOCKS);
        println!("lamp_state_bytes={} cpu_quote={} block_bytes={} bank_heap_bytes={} blocks_cap={} pools_cap={}",size_of::<State>(),CPU_BYTES,size_of::<Block>(),lamp_shadows::BANK_HEAP_BYTES,lamp_shadows::BLOCKS,lamp_shadows::POOLS);
    }
    #[test]
    fn source_refuse_walking_selector_keeps_every_outdoor_job() {
        use sop_core::{city_identity::CityIds,network::GraphBudget,refuse::{Cart,Dustman,Job}};
        let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,1).unwrap();let lease=ids.allocate().unwrap();
        let cart=Cart{id:lease.id(),point:[0.,0.],heading:0.,velocity:[0.,0.],length:7.,width:2.4,burnt:false};
        let mut person=Dustman::new(1,cart,0,0.5).unwrap();
        for (job,walking) in [(Job::Ride,false),(Job::In,false),(Job::Out,false),(Job::Fetch,true),(Job::Wheel,true),(Job::Tip,true),(Job::Return,true),(Job::Back,true),(Job::Leave,true)] {
            person.job=job;assert_eq!(person.walking(),walking,"Source walking predicate for {job:?}");
        }
    }
}
