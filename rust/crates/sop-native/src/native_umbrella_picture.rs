//! Actual Source Crowd serials/current pictures; no new actor/mover/RNG.
use crate::native_crowd::NativeCrowd;
use anyhow::{Context, Result, ensure};
use sop_render::{
    Renderer,
    umbrellas::{Instance, Row},
};
use sop_world::{
    MapIndex,
    models::umbrellas as source,
    streaming::{Cache, TemporaryCpu},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub struct State {
    capacity: usize,
    current: Vec<Row>,
    candidate: Vec<Row>,
    ids: Vec<u64>,
    map: Weak<MapIndex>,
    epoch: u32,
    rig_start: u32,
    pub error: Option<String>,
    held_rows: [Option<Row>; 48],
    _memory: TemporaryCpu,
}
impl State {
    pub fn new<T>(cache: &Cache<T>, capacity: usize) -> Result<Self> {
        ensure!(
            capacity > 0 && capacity <= sop_render::umbrellas::MAX_CAPACITY,
            "actual funded umbrella population"
        );
        let bytes = size_of::<Self>()
            + capacity * (2 * size_of::<Row>() + 8)
            + size_of::<MapIndex>()
            + 16
            + 1024;
        let memory = cache
            .reserve_temporary_cpu(bytes)
            .context("actual umbrella retained CPU credit")?;
        let mut current = Vec::new();
        current.try_reserve_exact(capacity)?;
        let mut candidate = Vec::new();
        candidate.try_reserve_exact(capacity)?;
        let mut ids = Vec::new();
        ids.try_reserve_exact(capacity)?;
        ensure!(
            current.capacity() == capacity
                && candidate.capacity() == capacity
                && ids.capacity() == capacity,
            "umbrella exact current/candidate capacities"
        );
        Ok(Self {
            _memory: memory,
            capacity,
            current,
            candidate,
            ids,
            map: Weak::new(),
            epoch: 0,
            rig_start: 0,
            held_rows: [None; 48],
            error: None,
        })
    }
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_with(
        &mut self,
        crowd: &NativeCrowd,
        rain: f64,
        life_size: bool,
        epoch: u32,
        map: &Arc<MapIndex>,
        renderer: &Renderer,
        sheltered: &mut impl FnMut(f64, f64, f64) -> bool,
        hand: &mut impl FnMut(sop_core::city_identity::CityActorId) -> Result<Option<[f64; 3]>>,
        #[cfg(not(target_arch="wasm32"))]
        picture: &impl Fn(usize, sop_core::city_identity::CityActorId, sop_core::crowd::PoseRevision)
            -> Option<sop_core::presentation::Transform>,
    ) -> Result<()> {
        ensure!(
            crowd.umbrella_capacity() <= self.capacity,
            "actual umbrella Crowd room exceeds prepared bank"
        );
        self.candidate.clear();
        self.ids.clear();
        self.held_rows.fill(None);
        let mut held = 0;
        for p in crowd.poses() {
            ensure!(
                self.ids.len() < self.capacity,
                "umbrella exact Source population capacity"
            );
            self.ids.push(p.id.encoded());
            let ordinary_serial = crowd
                .umbrella_serial(p.id)
                .context("umbrella actual full Crowd source lease absent")?;
            let guide_serial = crowd.tour_umbrella_serial(p.id);
            if !source::eligible_with_override(p.state, ordinary_serial, guide_serial, rain, life_size, || {
                sheltered(p.x, p.y, p.transform.origin[2] + 1.8)
            })? {
                continue;
            }
            let serial = guide_serial.unwrap_or(ordinary_serial);
            // Weather eligibility is a simulation query. Only move the
            // accepted visual, using the same actor root as its body and hand.
            #[cfg(not(target_arch="wasm32"))]
            let (at, heading) = picture(self.ids.len() - 1, p.id, p.revision)
                .map_or((p.transform.origin, p.h), |pose| {
                    (pose.origin, pose.axes[0][1].atan2(pose.axes[0][0]))
                });
            #[cfg(target_arch="wasm32")]
            let (at, heading) = (p.transform.origin, p.h);
            let actual_hand = hand(p.id)?;
            let matrix = if let Some(hand) = actual_hand {
                source::gripped(serial, hand, heading)?
            } else {
                source::standing(
                    serial,
                    [at[0], at[2], -at[1]],
                    heading,
                    p.animation.phase,
                    (p.pace / 1.2).min(1.),
                    if life_size { 1. } else { 1.35 },
                )?
            };
            let instance = Instance {
                matrix: matrix.as_mat4().to_cols_array_2d(),
                colour: source::colour(serial),
            };
            ensure!(
                instance
                    .matrix
                    .iter()
                    .flatten()
                    .chain(instance.colour.iter())
                    .all(|n| n.is_finite()),
                "umbrella actual f32 picture"
            );
            let row = Row {
                id: p.id,
                serial,
                instance,
            };
            if actual_hand.is_some() {
                ensure!(
                    held < self.held_rows.len(),
                    "actual Source48 detailed umbrella hands"
                );
                self.held_rows[held] = Some(row);
                held += 1;
            } else {
                self.candidate.push(row);
            }
        }
        self.ids.sort_unstable();
        ensure!(
            self.ids.windows(2).all(|p| p[0] != p[1]),
            "duplicate actual umbrella Source actor"
        );
        let rig_start = append_rig_rows(&mut self.candidate, &self.held_rows, held, self.capacity)?;
        self.held_rows.fill(None);
        ensure!(
            self.candidate.len() <= self.capacity,
            "whole umbrella family capacity"
        );
        renderer.stage_umbrellas(epoch, map, &self.candidate, rig_start)?;
        std::mem::swap(&mut self.current, &mut self.candidate);
        self.rig_start = rig_start;
        self.map = Arc::downgrade(map);
        self.epoch = epoch;
        self.error = None;
        Ok(())
    }
    #[cfg(target_arch = "wasm32")]
    pub fn bytes(&self) -> usize {
        self._memory.bytes()
    }
    #[cfg(target_arch = "wasm32")]
    pub fn rig(&self) -> Option<sop_core::city_identity::CityActorId> {
        self.current.get(self.rig_start as usize).map(|r| r.id)
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn retained_for(&self, epoch: u32, map: &Arc<MapIndex>) -> bool {
        same_picture(&self.map, self.epoch, epoch, map)
    }
    /// A recovered device accepts only this genuine retained picture owner.
    pub fn reupload(&self, epoch: u32, map: &Arc<MapIndex>, renderer: &Renderer) -> Result<()> {
        if self.map.strong_count() == 0 {
            return Ok(());
        }
        ensure!(
            same_picture(&self.map, self.epoch, epoch, map),
            "umbrella retained Source owner changed"
        );
        renderer.stage_umbrellas(epoch, map, &self.current, self.rig_start)
    }
    pub fn clear(&mut self) {
        self.held_rows.fill(None);
        self.current.clear();
        self.candidate.clear();
        self.ids.clear();
        self.rig_start = 0;
        self.map = Weak::new();
        self.error = None;
    }
    pub fn status(
        &self,
        epoch: u32,
        map: &Arc<MapIndex>,
        eye: Option<[f64; 3]>,
    ) -> serde_json::Value {
        let mut digest = 0xcbf29ce484222325u64;
        for r in &self.current {
            for b in
                r.id.encoded()
                    .to_le_bytes()
                    .into_iter()
                    .chain(r.serial.to_le_bytes())
                    .chain(
                        r.instance
                            .matrix
                            .into_iter()
                            .flatten()
                            .flat_map(f32::to_le_bytes),
                    )
                    .chain(r.instance.colour.into_iter().flat_map(f32::to_le_bytes))
            {
                digest = (digest ^ u64::from(b)).wrapping_mul(0x100000001b3);
            }
        }
        let closest = eye
            .and_then(|eye| {
                self.current.iter().min_by(|a, b| {
                    let distance = |r: &Row| {
                        (f64::from(r.instance.matrix[3][0]) - eye[0])
                            .hypot(f64::from(r.instance.matrix[3][2]) - eye[2])
                    };
                    distance(a).total_cmp(&distance(b))
                })
            })
            .map(|r| {
                let matrix =
                    glam::DMat4::from_cols_array_2d(&r.instance.matrix.map(|c| c.map(f64::from)));
                let canopy = matrix
                    .transform_point3(glam::DVec3::new(0.1, 2.04, 0.))
                    .to_array();
                serde_json::json!({"id":r.id,"serial":r.serial,"canopy":canopy})
            });
        serde_json::json!({"closest":closest,"guide_override_implemented":cfg!(not(target_arch="wasm32")),"guide_override_scope":if cfg!(target_arch="wasm32"){"browser_deferred"}else{"native_source_host_available"},"full_near_avatar_roster":false,"rows_hash":format!("{digest:016x}"),"capacity":self.capacity,"count":self.current.len(),"held_casters":self.current.len()-self.rig_start as usize,"held_ids":self.current[self.rig_start as usize..].iter().map(|r|r.id).collect::<Vec<_>>(),"epoch":self.epoch,"current_owner":self.epoch==epoch&&self.map.ptr_eq(&Arc::downgrade(map)),"cpu_bytes":size_of::<Self>()+self.capacity*(2*size_of::<Row>()+8)+size_of::<MapIndex>()+16+1024,"error":self.error,"sample":self.current.iter().take(8).map(|r|serde_json::json!({"id":r.id,"serial":r.serial,"matrix":r.instance.matrix,"colour":r.instance.colour})).collect::<Vec<_>>()})
    }
}

fn same_picture(owner: &Weak<MapIndex>, accepted: u32, epoch: u32, map: &Arc<MapIndex>) -> bool {
    owner.strong_count() > 0 && accepted == epoch && owner.ptr_eq(&Arc::downgrade(map))
}
/// Existing same-bank stable coarse prefix and actual-rig suffix. No sort or
/// allocation: the full Source population row bank was paid before creation.
fn append_rig_rows(
    rows: &mut Vec<Row>,
    held: &[Option<Row>; 48],
    count: usize,
    capacity: usize,
) -> Result<u32> {
    ensure!(
        count <= held.len()
            && rows
                .len()
                .checked_add(count)
                .is_some_and(|n| n <= capacity && n <= rows.capacity()),
        "whole paid umbrella suffix room"
    );
    ensure!(
        held[..count].iter().all(Option::is_some),
        "complete actual umbrella rig suffix"
    );
    let first = rows.len() as u32;
    rows.extend(held[..count].iter().flatten().copied());
    Ok(first)
}
#[cfg(test)]
mod rig_tests {
    use super::*;
    #[test]
    fn retained_rows_recovery_requires_same_actual_map_epoch_and_live_owner() {
        let bytes = include_bytes!("../../../tests/fixtures/ujezd/index.json");
        let map = Arc::new(MapIndex::decode(bytes).unwrap());
        let same = map.clone();
        let foreign = Arc::new(MapIndex::decode(bytes).unwrap());
        let owner = Arc::downgrade(&map);
        assert!(same_picture(&owner, 7, 7, &same));
        assert!(!same_picture(&owner, 7, 8, &same));
        assert!(!same_picture(&owner, 7, 7, &foreign));
        drop(map);
        drop(same);
        assert!(!same_picture(&owner, 7, 7, &foreign));
    }
    #[test]
    fn same_funded_bank_keeps_coarse_and_multiple_rig_source_order() {
        let graph = sop_core::network::GraphBudget::new(Default::default());
        let ids = sop_core::city_identity::CityIds::new(&graph, 4).unwrap();
        let leases = (0..4).map(|_| ids.allocate().unwrap()).collect::<Vec<_>>();
        let row = |i: usize, gripped: bool| Row {
            id: leases[i].id(),
            serial: i as u64,
            instance: Instance {
                matrix: if gripped {
                    source::gripped(i as u64, [i as f64, 1.8, 0.], 0.).unwrap()
                } else {
                    source::standing(i as u64, [i as f64, 0., 0.], 0., 0., 0., 1.).unwrap()
                }
                .as_mat4()
                .to_cols_array_2d(),
                colour: source::colour(i as u64),
            },
        };
        let mut rows = Vec::with_capacity(4);
        rows.push(row(0, false));
        rows.push(row(2, false));
        let mut held = [None; 48];
        held[0] = Some(row(1, true));
        held[1] = Some(row(3, true));
        assert_eq!(append_rig_rows(&mut rows, &held, 2, 4).unwrap(), 2);
        assert_eq!(
            rows.iter().map(|r| r.serial).collect::<Vec<_>>(),
            [0, 2, 1, 3]
        );
        assert_eq!(rows.capacity(), 4);
        let saved = rows.iter().map(|r| r.serial).collect::<Vec<_>>();
        assert!(append_rig_rows(&mut rows, &held, 1, 4).is_err());
        assert_eq!(rows.iter().map(|r| r.serial).collect::<Vec<_>>(), saved);
        println!(
            "umbrella actual Source48 inline rig scratch={}B",
            size_of::<[Option<Row>; 48]>()
        );
    }
}
