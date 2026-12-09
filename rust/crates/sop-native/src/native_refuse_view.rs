//! Source first16 figures/first32 bins over actual shared packets and one bin kit.
use crate::{
    native_motion::{HostBodies, NativeMotion},
    native_refuse::State,
    native_service_packets::Packets,
    native_traffic::NativeTraffic,
};
use anyhow::{Result, ensure};
use sop_core::{
    network::{GraphBudget, GraphMemory},
    play::Ground,
    refuse,
};
use sop_render::{Renderer, refuse_bins::Instance};
pub(crate) struct View {
    #[cfg(not(target_arch="wasm32"))]
    roles:Box<crate::native_avatar_roles::Pictures>,
    bins: Vec<Instance>,
    pub needed: Option<[[f64; 2]; 2]>,
    _memory: GraphMemory,
}
impl View {
    #[cfg(not(target_arch="wasm32"))]
    pub fn new_owned(budget:&GraphBudget)->Result<Box<Self>>{let staging=budget.reserve_memory(std::mem::size_of::<Self>())?;let owned=Box::new(Self::new(budget)?);drop(staging);Ok(owned)}

    #[cfg(not(target_arch="wasm32"))]
    pub fn replay(&self,assets:&crate::native_refuse_assets::Assets,model:&sop_world::models::Model,map:&std::sync::Arc<sop_world::MapIndex>,epoch:u32,r:&mut Renderer,street:bool)->Result<bool>{
        if !self.roles.replay(r,sop_render::city_avatars::RoleFamily::Refuse,[&assets.workers[0].source,&assets.workers[1].source],model,map,epoch)?{return Ok(false);}
        r.update_refuse_bins(&assets.bins,&self.bins,street,1.)?;Ok(true)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn role_status(&self)->serde_json::Value{self.roles.status()}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn scripted_roles(&self)->(usize,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_,impl Iterator<Item=sop_core::presentation::avatar_claims::Key>+Clone+'_){self.roles.scripted_roles()}
    const fn role_bytes(capacity:usize)->usize{#[cfg(not(target_arch="wasm32"))]{crate::native_avatar_roles::Pictures::owned_bytes(capacity)}#[cfg(target_arch="wasm32")]{let _=capacity;0}}
    pub const fn capacity_bytes() -> usize {
        std::mem::size_of::<Self>() + refuse::BIN_DRAWS * std::mem::size_of::<Instance>()+Self::role_bytes(refuse::FIGURES)
    }
    pub fn new(budget: &GraphBudget) -> Result<Self> {
        let memory = budget.reserve_memory(Self::capacity_bytes())?;
        Ok(Self {
            #[cfg(not(target_arch="wasm32"))]
            roles:crate::native_avatar_roles::Pictures::new_owned(refuse::FIGURES,budget,&memory)?,
            bins: Vec::with_capacity(refuse::BIN_DRAWS),
            needed: None,
            _memory: memory,
        })
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Refuse pictures borrow existing car owners, World, shared packet scratch and renderer without another mover or frame clock"
    )]
    pub fn update(
        &mut self,
        state: &mut State,
        packets: &mut Packets,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        host: &impl HostBodies,
        world: &impl Ground,
        renderer: &mut Renderer,
        street: bool,
        wear: f32,
        #[cfg(not(target_arch="wasm32"))]model:&sop_world::models::Model,
        #[cfg(not(target_arch="wasm32"))]claims:Option<&sop_core::presentation::avatar_claims::Selection>,
        #[cfg(not(target_arch="wasm32"))]map:&std::sync::Arc<sop_world::MapIndex>,
        #[cfg(not(target_arch="wasm32"))]epoch:u32,
    ) -> Result<bool> {
        self.needed = None;
        ensure!(
            renderer.refuse_bins_ready(&state.assets.bins),
            "actual Refuse bin GPU owner"
        );
        for (member, worker) in state.assets.workers.iter().enumerate() {
            ensure!(
                renderer.refuse_people_ready(member, &worker.source, refuse::FIGURES),
                "actual dustman GPU role owner"
            );
        }
        self.bins.clear();
        for bin in state.bins().iter().take(refuse::BIN_DRAWS) {
            if !world.ready(bin.point[0], bin.point[1]) {
                self.needed = Some([
                    [bin.point[0] - 8., bin.point[1] - 8.],
                    [bin.point[0] + 8., bin.point[1] + 8.],
                ]);
                return Ok(false);
            }
            let height = world.height(bin.point[0], bin.point[1]);
            ensure!(height.is_finite(), "actual Refuse bin ground height");
            self.bins.push(bin_picture(*bin, height)?);
        }
        let figures = state.figures(traffic, motion, host, world)?;
        let assets = state.assets.clone();
        #[cfg(not(target_arch="wasm32"))]
        self.roles.begin();
        for (member, worker) in assets.workers.iter().enumerate() {
            #[cfg(not(target_arch="wasm32"))]
            let _=worker;
            packets.clear();
            for figure in figures
                .iter()
                .flatten()
                .filter(|figure| figure.policy.logical_id as usize % 2 == member)
            {
                #[cfg(not(target_arch="wasm32"))]
                {let key=sop_core::presentation::avatar_claims::Key::role(figure.id,sop_core::presentation::avatar_claims::Revision::Refuse(figure.revision),member);
                if claims.is_some_and(|c|!c.contains(key)){self.roles.simple(key,member,crate::native_avatar_roles::coarse(model,key,figure.policy.animation,figure.root.matrix(&figure.policy)?,street)?)?;continue;}}
                let packet = state
                    .scratch
                    .packet(&assets, &figure.policy, figure.root, street)?;
                #[cfg(target_arch="wasm32")]
                packets.push(figure.id, packet)?;
                #[cfg(not(target_arch="wasm32"))]
                self.roles.full(sop_core::presentation::avatar_claims::Key::role(figure.id,sop_core::presentation::avatar_claims::Revision::Refuse(figure.revision),member),member,packet)?;
            }
            #[cfg(target_arch="wasm32")]
            renderer.update_refuse_packets(member, &worker.source, &packets.entries)?;

        }
        #[cfg(not(target_arch="wasm32"))]
        self.roles.commit(renderer,sop_render::city_avatars::RoleFamily::Refuse,[&assets.workers[0].source,&assets.workers[1].source],model,map,epoch)?;
        renderer.update_refuse_bins(&assets.bins, &self.bins, street, wear)?;
        Ok(true)
    }
}
/// Exact Source yaw followed by lift/axle pivot; no gameplay support or actor.
pub(crate) fn bin_picture(bin: refuse::Bin, height: f64) -> Result<Instance> {
    ensure!(
        bin.point
            .into_iter()
            .chain([bin.heading, bin.tilt, bin.lift, height])
            .all(f64::is_finite)
            && (0. ..=1.).contains(&bin.lift),
        "actual Source bin pose"
    );
    let mut model = glam::DMat4::from_translation(glam::dvec3(
        bin.point[0],
        height + bin.lift * 1.3,
        -bin.point[1],
    )) * glam::DMat4::from_rotation_y(bin.heading);
    if bin.lift > 0. {
        let pivot = glam::dvec3(0.36, 0.5, 0.);
        model = model
            * glam::DMat4::from_translation(pivot)
            * glam::DMat4::from_rotation_z(-2.3 * bin.lift)
            * glam::DMat4::from_translation(-pivot);
    } else if bin.tilt > 0. {
        let pivot = glam::dvec3(-0.3, 0.1, 0.);
        model = model
            * glam::DMat4::from_translation(pivot)
            * glam::DMat4::from_rotation_z(bin.tilt)
            * glam::DMat4::from_translation(-pivot);
    }
    let linear = |byte: u32| {
        let v = (byte & 255) as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let colour = [
        linear(bin.colour >> 16),
        linear(bin.colour >> 8),
        linear(bin.colour),
        1.,
    ];
    Ok(Instance {
        id: bin.id,
        model: model.to_cols_array_2d(),
        colour,
    })
}
