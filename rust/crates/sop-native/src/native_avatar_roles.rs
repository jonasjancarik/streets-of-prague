//! Visual-only Source role figures. Same full ID, current revision, root and
//! action as the detailed packet; no policy/action clock or random draw here.
use anyhow::{Result, ensure};
use sop_core::network::{GraphBudget, GraphMemory};
use sop_core::{
    player::AnimationState,
    presentation::{Transform, avatar_claims::Key},
};
use sop_world::models::{ActionSample, Model, avatar::AvatarLook};
use sop_world::{
    MapIndex,
    models::{
        ModelIdentity,
        avatar::{AvatarDrawPacket, AvatarSource},
    },
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
struct Full {
    key: Key,
    member: usize,
    packet: AvatarDrawPacket,
}
struct Simple {
    key: Key,
    member: usize,
    picture: sop_render::simple_people::Instance,
}
struct Rows {
    full: Vec<Full>,
    simple: Vec<Simple>,
}
impl Rows {
    fn new(capacity: usize) -> Result<Self> {
        let mut full = Vec::new();
        let mut simple = Vec::new();
        full.try_reserve_exact(capacity.min(48))?;
        simple.try_reserve_exact(capacity)?;
        ensure!(
            full.capacity() == capacity.min(48) && simple.capacity() == capacity,
            "actual paid role picture capacities"
        );
        Ok(Self { full, simple })
    }
    fn clear(&mut self) {
        self.full.clear();
        self.simple.clear();
    }
    fn len(&self) -> usize {
        self.full.len() + self.simple.len()
    }
}
/// The owned header and both actual payload banks belong to the enclosing
/// View's real Graph loan. Fixed Scene wrappers carry only the Box pointer.
pub(crate) struct Pictures {
    capacity: usize,
    current: Rows,
    candidate: Rows,
    scope: Option<(Weak<MapIndex>, u32, ModelIdentity)>,
}
impl Pictures {
    pub const fn owned_bytes(capacity: usize) -> usize {
        size_of::<Self>() + Self::heap_bytes(capacity)
    }
    pub const fn heap_bytes(capacity: usize) -> usize {
        2 * ((if capacity < 48 { capacity } else { 48 }) * size_of::<Full>()
            + capacity * size_of::<Simple>())
    }
    fn new(capacity: usize, credit: &GraphMemory) -> Result<Self> {
        ensure!(
            capacity > 0 && capacity <= 1024 && credit.bytes() >= Self::owned_bytes(capacity),
            "actual role current/candidate picture funding"
        );
        Ok(Self {
            capacity,
            current: Rows::new(capacity)?,
            candidate: Rows::new(capacity)?,
            scope: None,
        })
    }
    pub fn new_owned(
        capacity: usize,
        budget: &GraphBudget,
        credit: &GraphMemory,
    ) -> Result<Box<Self>> {
        ensure!(
            capacity > 0 && capacity <= 1024 && credit.bytes() >= Self::owned_bytes(capacity),
            "actual owned role header/current/candidate funding"
        );
        // Retained header + Vec payload are already in `credit`. The temporary
        // move into the Box is a separate, simultaneously owned construction
        // reservation, acquired before any allocation or accepted-row mutation.
        let staging = budget.reserve_memory(size_of::<Self>())?;
        let owned = Box::new(Self::new(capacity, credit)?);
        drop(staging);
        Ok(owned)
    }
    pub fn capacity(&self) -> usize {
        self.capacity
    }
    pub fn begin(&mut self) {
        self.candidate.clear();
    }
    pub fn full(&mut self, key: Key, member: usize, packet: AvatarDrawPacket) -> Result<()> {
        ensure!(
            member < 2
                && usize::from(key.donor) == member
                && self.candidate.len() < self.capacity
                && self.candidate.full.len() < self.capacity.min(48),
            "actual selected full role picture bound"
        );
        self.candidate.full.push(Full {
            key,
            member,
            packet,
        });
        Ok(())
    }
    pub fn simple(
        &mut self,
        key: Key,
        member: usize,
        picture: sop_render::simple_people::Instance,
    ) -> Result<()> {
        ensure!(
            member < 2
                && usize::from(key.donor) == member
                && self.candidate.len() < self.capacity
                && picture.id == key.id,
            "complete same-ID coarse role picture bound"
        );
        self.candidate.simple.push(Simple {
            key,
            member,
            picture,
        });
        Ok(())
    }
    fn upload(
        rows: &Rows,
        r: &mut sop_render::Renderer,
        family: sop_render::city_avatars::RoleFamily,
        sources: [&AvatarSource; 2],
    ) -> Result<()> {
        r.preflight_role_union(
            family,
            rows.full
                .iter()
                .map(|p| p.key.id)
                .chain(rows.simple.iter().map(|p| p.key.id)),
        )?;
        for (member, source) in sources.into_iter().enumerate() {
            r.preflight_role_picture(
                family,
                member,
                source,
                rows.full.iter().filter(|p| p.member == member).map(|p| {
                    sop_render::city_avatars::Instance {
                        id: p.key.id,
                        packet: &p.packet,
                    }
                }),
                rows.simple
                    .iter()
                    .filter(|p| p.member == member)
                    .map(|p| p.picture),
            )?;
        }
        for (member, source) in sources.into_iter().enumerate() {
            r.update_role_picture(
                family,
                member,
                source,
                rows.full.iter().filter(|p| p.member == member).map(|p| {
                    sop_render::city_avatars::Instance {
                        id: p.key.id,
                        packet: &p.packet,
                    }
                }),
                rows.simple
                    .iter()
                    .filter(|p| p.member == member)
                    .map(|p| p.picture),
            )?;
        }
        Ok(())
    }
    pub fn commit(
        &mut self,
        r: &mut sop_render::Renderer,
        family: sop_render::city_avatars::RoleFamily,
        sources: [&AvatarSource; 2],
        model: &Model,
        map: &Arc<MapIndex>,
        epoch: u32,
    ) -> Result<()> {
        ensure!(epoch != 0, "actual role picture semantic epoch");
        Self::upload(&self.candidate, r, family, sources)?;
        self.publish_rows(model, map, epoch);
        Ok(())
    }
    fn publish_rows(&mut self, model: &Model, map: &Arc<MapIndex>, epoch: u32) {
        std::mem::swap(&mut self.current, &mut self.candidate);
        self.candidate.clear();
        self.scope = Some((Arc::downgrade(map), epoch, model.identity()));
    }
    fn owns_picture(&self, model: &Model, map: &Arc<MapIndex>, epoch: u32) -> bool {
        self.scope
            .as_ref()
            .is_some_and(|(owner, accepted, identity)| {
                *accepted == epoch
                    && owner.upgrade().is_some_and(|p| Arc::ptr_eq(&p, map))
                    && model.owns(identity)
            })
    }
    pub fn replay(
        &self,
        r: &mut sop_render::Renderer,
        family: sop_render::city_avatars::RoleFamily,
        sources: [&AvatarSource; 2],
        model: &Model,
        map: &Arc<MapIndex>,
        epoch: u32,
    ) -> Result<bool> {
        if !self.owns_picture(model, map, epoch) {
            return Ok(false);
        }
        Self::upload(&self.current, r, family, sources)?;
        Ok(true)
    }
    #[cfg(test)]
    pub fn move_accepted_from(&mut self, old: &mut Self) {
        self.current.full.append(&mut old.current.full);
        self.current.simple.append(&mut old.current.simple);
        self.scope = old.scope.take();
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"capacity":self.capacity,"full":self.current.full.len(),"coarse":self.current.simple.len(),"epoch":self.scope.as_ref().map(|(_,e,_)|e),"payload_bytes":Self::heap_bytes(self.capacity),"header_bytes":size_of::<Self>(),"owned_bytes":Self::owned_bytes(self.capacity),"construction_bytes":size_of::<Self>(),"full_keys":self.current.full.iter().map(|p|p.key).collect::<Vec<_>>(),"coarse_keys":self.current.simple.iter().map(|p|p.key).collect::<Vec<_>>()})
    }
    pub(crate) fn scripted_roles(&self)->(usize,impl Iterator<Item=Key>+Clone+'_,impl Iterator<Item=Key>+Clone+'_){
        (self.capacity,self.current.full.iter().map(|p|p.key),self.current.simple.iter().map(|p|p.key))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
        presentation::avatar_claims::Revision,
    };
    #[test]
    fn actual_role_figures_keep_palette_action_root_and_paid_recovery_rows() {
        let public = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
        let bytes = std::fs::read(public.join("figures.glb")).unwrap();
        let mut model = Model::decode(&bytes, true).unwrap();
        model.prepare_actions().unwrap();
        let foreign_model = Model::decode(&bytes, true).unwrap();
        let map_bytes = include_bytes!("../../../tests/fixtures/ujezd/index.json");
        let map = Arc::new(MapIndex::decode(map_bytes).unwrap());
        let foreign_map = Arc::new(MapIndex::decode(map_bytes).unwrap());
        let graph = GraphBudget::new(GraphLimits {
            bytes: 2 * 1024 * 1024,
            ..Default::default()
        });
        let ids = CityIds::new(&graph, 8).unwrap();
        let leases = (0..8).map(|_| ids.allocate().unwrap()).collect::<Vec<_>>();
        let before = graph.usage().bytes;
        let insufficient = graph.reserve_memory(Pictures::owned_bytes(8) - 1).unwrap();
        assert!(Pictures::new_owned(8, &graph, &insufficient).is_err());
        drop(insufficient);
        assert_eq!(graph.usage().bytes, before);
        let credit = graph.reserve_memory(Pictures::owned_bytes(8)).unwrap();
        let mut p = Pictures::new_owned(8, &graph, &credit).unwrap();
        assert!(!p.owns_picture(&model, &map, 7), "empty unbound bank cannot claim a current picture");
        assert_eq!(
            graph.usage().bytes - before,
            Pictures::owned_bytes(8),
            "temporary move reservation is returned only after owned construction"
        );
        let target = root([7., 13.], 0.7, Some(3.)).unwrap().render_matrix_f64();
        let animation = AnimationState::default();
        for (i, revision) in [
            Revision::Police(19),
            Revision::Fire(1),
            Revision::Medical(2),
            Revision::Refuse(3),
        ]
        .into_iter()
        .enumerate()
        {
            for member in 0..2 {
                let key = Key::role(leases[2 * i + member].id(), revision, member);
                let row = coarse(&model, key, animation, target, true).unwrap();
                assert_eq!(row.id, key.id);
                assert_eq!(row.frame, target.as_mat4().to_cols_array_2d());
                assert_eq!(row.figure_size, 1.);
                assert_eq!(
                    row.sample.rows,
                    model
                        .action_sample(ActionSample {
                            clip: animation.name.as_str(),
                            time: animation.t,
                            from: None,
                            from_time: animation.ft,
                            weight: animation.w
                        })
                        .unwrap()
                        .rows
                );
                assert!(row.look.sleeves);
                p.simple(key, member, row).unwrap();
            }
        }
        p.publish_rows(&model, &map, 7);
        assert!(p.owns_picture(&model, &map, 7));
        assert!(!p.owns_picture(&model, &map, 8));
        assert!(!p.owns_picture(&model, &foreign_map, 7));
        assert!(!p.owns_picture(&foreign_model, &map, 7));
        assert_eq!(p.current.simple.len(), 8);
        let(capacity,full,coarse)=p.scripted_roles();assert_eq!(capacity,8);assert_eq!(full.count(),0);assert_eq!(coarse.collect::<Vec<_>>(),p.current.simple.iter().map(|p|p.key).collect::<Vec<_>>());
        let accepted = p.current.simple[0].picture.frame;
        p.begin();
        let key = p.current.simple[0].key;
        p.simple(key, 0, p.current.simple[0].picture).unwrap();
        p.begin();
        assert_eq!(
            p.current.simple[0].picture.frame, accepted,
            "cancelled candidate cannot replace accepted rows"
        );
        let next_credit = graph.reserve_memory(Pictures::owned_bytes(8)).unwrap();
        let spare = graph.limits().bytes - graph.usage().bytes;
        let held = graph
            .reserve_memory(spare - size_of::<Pictures>() + 1)
            .unwrap();
        let paid = graph.usage().bytes;
        assert!(
            Pictures::new_owned(8, &graph, &next_credit).is_err(),
            "retained rows cannot borrow constructor credit from the old picture"
        );
        assert_eq!(graph.usage().bytes, paid);
        assert!(p.owns_picture(&model, &map, 7));
        assert_eq!(p.current.simple[0].picture.frame, accepted);
        drop(held);
        let mut next = Pictures::new_owned(8, &graph, &next_credit).unwrap();
        assert_eq!(graph.usage().bytes - before, 2 * Pictures::owned_bytes(8));
        next.move_accepted_from(&mut p);
        assert!(next.owns_picture(&model, &map, 7));
        assert!(!p.owns_picture(&model, &map, 7), "released bank cannot replay the moved picture");
        assert_eq!(next.current.simple[0].picture.frame, accepted);
        assert_eq!(next.current.simple.len(), 8);
        drop(p);
        drop(credit);
        assert_eq!(
            graph.usage().bytes - before,
            Pictures::owned_bytes(8),
            "old payload and Box drop before their old loan is refunded"
        );
        assert_eq!(next_credit.bytes(), Pictures::owned_bytes(8));
        println!(
            "role pictures header={} full_row={} coarse_row={} complete8={} complete1024={}",
            size_of::<Pictures>(),
            size_of::<Full>(),
            size_of::<Simple>(),
            Pictures::heap_bytes(8),
            Pictures::heap_bytes(1024)
        );
        drop(next);
        drop(next_credit);
        assert_eq!(graph.usage().bytes, before);
    }
}
pub(crate) fn root(point: [f64; 2], heading: f64, height: Option<f64>) -> Result<Transform> {
    let height = height
        .filter(|h| h.is_finite())
        .ok_or_else(|| anyhow::anyhow!("same actual role support preparing"))?;
    let (s, c) = heading.sin_cos();
    Ok(Transform {
        origin: [point[0], point[1], height],
        axes: [[c, s, 0.], [-s, c, 0.], [0., 0., 1.]],
    })
}
pub(crate) fn coarse(
    model: &Model,
    key: Key,
    animation: AnimationState,
    root: glam::DMat4,
    life_size: bool,
) -> Result<sop_render::simple_people::Instance> {
    let (hex, sleeves) = match (key.kind, key.donor) {
        (3, 0..=1) => ([0x1f3a68, 0x1a2438, 0xe3b99a, 0x15233f], true),
        (4, 0..=1) => ([0x232c4a, 0x151a28, 0xe3b99a, 0xd7cd86], true),
        (5, 0..=1) => ([0xd7e01f, 0xb52e27, 0xe3b99a, 0x2b2118], true),
        (6, 0) => ([0xf67420, 0x3e614d, 0xd2a486, 0x483b35], true),
        (6, 1) => ([0xed641d, 0xdc681f, 0xdaa988, 0x665751], true),
        _ => anyhow::bail!("actual Source uniform FigureKit member"),
    };
    ensure!(root.is_finite(), "actual role root finite");
    Ok(sop_render::simple_people::Instance {
        id: key.id,
        frame: root.as_mat4().to_cols_array_2d(),
        sample: model.action_sample(ActionSample {
            clip: animation.name.as_str(),
            time: animation.t,
            from: animation.from.map(|c| c.as_str()),
            from_time: animation.ft,
            weight: animation.w,
        })?,
        look: AvatarLook::from_hex(hex, sleeves)?,
        figure_size: if life_size { 1. } else { 1.35 },
    })
}
