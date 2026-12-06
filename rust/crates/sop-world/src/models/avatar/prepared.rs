//! Complete bounded CPU admission inputs. ReadyAvatar remains GPU-owned.
use super::{
    AvatarChoice, AvatarClips, AvatarController, AvatarDye, AvatarEvaluator, AvatarLook,
    AvatarPalette, AvatarPhone, AvatarSource, AvatarWardrobe,
    placement::matrix_valid,
    texture::{Mip, Texture},
};
use crate::models::ModelIdentity;
use anyhow::{Result, ensure};
use glam::{DMat3, DMat4};
pub const MAX_FOREGROUND_AVATAR_CPU_BYTES: usize = 64 * 1024 * 1024;
const CONTROLLER_RESERVE: usize = 256 * 1024;
#[derive(Clone, Copy)]
pub struct AvatarAppearance {
    pub look: Option<AvatarLook>,
    /// Source-resolved outfit; -1 means original. Dynamic hash qualification
    /// is separate from immutable palette/material readiness.
    pub outfit: i8,
}
/// Exact same-rig owned controller payload and its bounded construction peak.
#[derive(Clone,Copy,Debug,serde::Serialize)]
pub struct ControllerQuote{pub retained_bytes:usize,pub construction_bytes:usize}
pub struct PreparedAvatar {
    pub source: AvatarSource,
    pub clips: AvatarClips,
    pub textures: Vec<Texture>,
    pub wardrobe: AvatarWardrobe,
    pub phone: AvatarPhone,
    pub appearance: AvatarAppearance,
    pub dye: AvatarDye,
}
impl PreparedAvatar {
    /// Existing authenticated controller ceiling, exposed so a host can
    /// acquire its actual memory credit before creating an evaluator.
    pub const CONTROLLER_BYTES:usize=CONTROLLER_RESERVE;
    /// Before constructing either guaranteed uniform role, pay the actual rig's
    /// vectors rather than the unrelated256KiB maximum. The original maximum
    /// and source/model/clip validation remain in controller constructors.
    pub fn controller_quote(&self)->Result<ControllerQuote>{
        let retained_bytes=std::mem::size_of::<AvatarController>()
            .checked_add(AvatarEvaluator::heap_bytes_for_nodes(self.source.rig.nodes.len())?)
            .ok_or_else(||anyhow::anyhow!("actual avatar controller retained invoice"))?;
        let construction_bytes=retained_bytes.checked_add(super::AvatarCorrections::PREPARATION_HEAP_BYTES)
            .ok_or_else(||anyhow::anyhow!("actual avatar controller construction invoice"))?;
        ensure!(construction_bytes<=CONTROLLER_RESERVE,"actual avatar controller qualified ceiling");
        Ok(ControllerQuote{retained_bytes,construction_bytes})
    }

    pub fn prepare(
        choice: AvatarChoice,
        glb: &[u8],
        motion: &[u8],
        actions: &[u8],
        appearance: AvatarAppearance,
    ) -> Result<Self> {
        Self::prepare_inner(choice, glb, motion, actions, appearance, None)
    }
    /// Existing male10 donor preparation, retained for the original fixture.
    pub fn prepare_police(
        glb: &[u8],
        uniform: &[u8],
        motion: &[u8],
        actions: &[u8],
    ) -> Result<Self> {
        Self::prepare_police_member(0, glb, uniform, motion, actions)
    }
    /// Source police.render supplies avatarId; uniformKind chooses male10 for
    /// even ordinals and female05 for odd ordinals, independently of City IDs.
    pub fn prepare_police_member(
        member: u8,
        glb: &[u8],
        uniform: &[u8],
        motion: &[u8],
        actions: &[u8],
    ) -> Result<Self> {
        ensure!(member < 2, "actual Source police member");
        Self::prepare_inner(
            AvatarChoice::new(if member == 0 { 10 } else { 2 })?,
            glb,
            motion,
            actions,
            AvatarAppearance {
                look: None,
                outfit: -1,
            },
            Some(uniform),
        )
    }
    /// Actual Source member0 male10, retained for the existing donor fixture.
    pub fn prepare_medic(glb:&[u8],uniform:&[u8],motion:&[u8],actions:&[u8])->Result<Self> {
        Self::prepare_medic_member(0,glb,uniform,motion,actions)
    }
    /// ambulance.render passes f.member to Figures.set. uniformKind selects
    /// male-adult-10 for member0 and female-adult-05 for member1, never City parity.
    pub fn prepare_medic_member(member:u8,glb:&[u8],uniform:&[u8],motion:&[u8],actions:&[u8])->Result<Self> {
        ensure!(member<2,"actual Source medic member");
        Self::prepare_inner(AvatarChoice::new(if member==0{10}else{2})?,glb,motion,actions,
            AvatarAppearance{look:None,outfit:-1},Some(uniform))
    }
    /// Refuse.render uses the stable Dustman id modulo CREW, independent of
    /// draw-slot reuse and global City identity. Actual Source pair male10/17.
    pub fn prepare_dustman_member(member:u8,glb:&[u8],uniform:&[u8],motion:&[u8],actions:&[u8])->Result<Self>{
        ensure!(member<2,"actual Source dustman member");
        Self::prepare_inner(AvatarChoice::new(if member==0{10}else{12})?,glb,motion,actions,
            AvatarAppearance{look:None,outfit:-1},Some(uniform))
    }
    /// Source brigade.render supplies f.member; fire uniforms alternate male10,
    /// male17, male10 for the three real engine members. No City-ID parity.
    pub fn prepare_fire_member(member:u8,glb:&[u8],uniform:&[u8],motion:&[u8],actions:&[u8])->Result<Self> {
        ensure!(member<3,"actual Source fire member");
        Self::prepare_inner(AvatarChoice::new(if member.is_multiple_of(2){10}else{12})?,glb,motion,actions,
            AvatarAppearance{look:None,outfit:-1},Some(uniform))
    }
    fn prepare_inner(
        choice: AvatarChoice,
        glb: &[u8],
        motion: &[u8],
        actions: &[u8],
        appearance: AvatarAppearance,
        police: Option<&[u8]>,
    ) -> Result<Self> {
        if let Some(look) = appearance.look {
            look.validate()?;
        }
        let wardrobe = AvatarWardrobe::prepare(choice)?;
        let dye = wardrobe.wear(appearance.outfit)?;
        let mut source = AvatarSource::decode(choice, glb)?;
        if let Some(uniform) = police {
            source.install_service_uniform(uniform)?;
        }
        let mut clips = AvatarClips::prepare(&source, motion, actions)?;
        if police.is_some() {
            clips.standing.truncate(2);
        }
        let phone = AvatarPhone::prepare(&source)?;
        let mut result = Self {
            source,
            clips,
            textures: Vec::new(),
            wardrobe,
            phone,
            appearance,
            dye,
        };
        let pixels: usize = result
            .source
            .images
            .iter()
            .map(|im| im.info.rgba_bytes)
            .sum();
        let headers = result.source.images.len() * std::mem::size_of::<Texture>()
            + result
                .source
                .images
                .iter()
                .map(|im| im.info.levels as usize * std::mem::size_of::<Mip>())
                .sum::<usize>();
        ensure!(
            result.retained_bytes() + pixels + headers + CONTROLLER_RESERVE
                <= MAX_FOREGROUND_AVATAR_CPU_BYTES,
            "foreground avatar CPU preparation budget"
        );
        result.textures = result.source.decode_textures()?;
        ensure!(
            result.retained_bytes() + CONTROLLER_RESERVE <= MAX_FOREGROUND_AVATAR_CPU_BYTES,
            "prepared foreground avatar CPU budget"
        );
        Ok(result)
    }
    /// Construct per-person evaluation/contact storage before renderer readiness.
    pub fn controller(&self, group: u32, person: u32) -> Result<AvatarController> {
        let controller = AvatarController::new(&self.source, &self.clips, group, person)?;
        ensure!(
            controller.retained_bytes() <= CONTROLLER_RESERVE
                && self.retained_bytes() + controller.retained_bytes()
                    <= MAX_FOREGROUND_AVATAR_CPU_BYTES,
            "foreground avatar controller budget"
        );
        Ok(controller)
    }
    pub fn civilian_controller(&self, group: u32, person: u32) -> Result<AvatarController> {
        let controller = AvatarController::new_civilian(&self.source, &self.clips, group, person)?;
        ensure!(
            controller.retained_bytes() <= CONTROLLER_RESERVE
                && self.retained_bytes() + controller.retained_bytes()
                    <= MAX_FOREGROUND_AVATAR_CPU_BYTES,
            "civilian avatar controller budget"
        );
        Ok(controller)
    }
    pub fn pose(&self, controller: &AvatarController) -> Result<AvatarDrawPacket> {
        self.pose_with_figure_size(controller, 1.)
    }
    /// Source overview Figures enlargement, applied only to the actual mesh.
    pub fn pose_with_figure_size(&self, controller:&AvatarController, size:f64)->Result<AvatarDrawPacket> {
        ensure!(size==1. || size==1.35,"source avatar figure size");
        let state = controller.state();
        AvatarDrawPacket::new(
            &self.source,
            controller.evaluator(),
            state.root * glam::DMat4::from_scale(glam::DVec3::splat(size)),
            self.dye,
            &self.phone,
            state.phone_visible,
        )
    }
    /// Reconstruct actual upload chains from the retained authenticated encoded
    /// images. Caller prepays the existing qualified64MiB preparation bound;
    /// the original source/clip identities remain unchanged for held packets.
    pub fn rebuild_upload(&self)->Result<Self>{
        let mut result=Self{source:self.source.clone(),clips:self.clips.clone(),textures:Vec::new(),wardrobe:self.wardrobe.clone(),phone:self.phone.clone(),appearance:self.appearance,dye:self.dye};
        let pixels=result.source.images.iter().try_fold(0usize,|sum,image|sum.checked_add(image.info.rgba_bytes).ok_or_else(||anyhow::anyhow!("avatar actual upload bytes overflow")))?;
        let headers=result.source.images.len()*std::mem::size_of::<Texture>()+result.source.images.iter().map(|image|image.info.levels as usize*std::mem::size_of::<Mip>()).sum::<usize>();
        ensure!(result.retained_bytes()+pixels+headers+CONTROLLER_RESERVE<=MAX_FOREGROUND_AVATAR_CPU_BYTES,"actual retained avatar upload reconstruction budget");
        result.textures=result.source.decode_textures()?;
        ensure!(result.retained_bytes()+CONTROLLER_RESERVE<=MAX_FOREGROUND_AVATAR_CPU_BYTES,"actual reconstructed upload retained budget");
        Ok(result)
    }
    pub fn texture_bytes(&self) -> usize {
        self.textures.iter().map(Texture::bytes).sum()
    }
    /// Call only after complete GPU preparation succeeds. View changes retain
    /// GPU bindings; they do not need duplicate CPU pixel chains.
    pub fn release_upload_pixels(&mut self) -> usize {
        let bytes = self.texture_bytes();
        self.textures = Vec::new();
        bytes
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.source.retained_bytes()
            - std::mem::size_of::<AvatarSource>()
            + self.clips.retained_bytes()
            - std::mem::size_of::<AvatarClips>()
            + self.wardrobe.retained_bytes()
            - std::mem::size_of::<AvatarWardrobe>()
            + self.phone.retained_bytes()
            - std::mem::size_of::<AvatarPhone>()
            + self.textures.capacity() * std::mem::size_of::<Texture>()
            + self
                .textures
                .iter()
                .map(|t| {
                    t.levels.capacity() * std::mem::size_of::<Mip>()
                        + t.levels.iter().map(|l| l.rgba.capacity()).sum::<usize>()
                })
                .sum::<usize>()
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct AvatarBodyUniform {
    pub model: [[f32; 4]; 4],
    /// xyz: attached-skin normal factor. Column .w: current asset-space mesh
    /// translation, needed when quantized weights do not sum to one.
    pub normal: [[f32; 4]; 3],
    pub dye: AvatarDye,
    pub bones: AvatarPalette,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct AvatarUniform {
    pub body: AvatarBodyUniform,
    pub phone_model: [[f32; 4]; 4],
    pub phone_normal: [[f32; 4]; 3],
}
pub struct AvatarDrawPacket {
    uniform: AvatarUniform,
    phone_visible: bool,
    owner: ModelIdentity,
}
fn normal_columns(normal: DMat3, translation: [f64; 3]) -> [[f32; 4]; 3] {
    let c = normal.to_cols_array_2d();
    std::array::from_fn(|i| {
        [
            c[i][0] as f32,
            c[i][1] as f32,
            c[i][2] as f32,
            translation[i] as f32,
        ]
    })
}
impl AvatarDrawPacket {
    pub fn new(
        source: &AvatarSource,
        evaluator: &AvatarEvaluator,
        root: DMat4,
        dye: AvatarDye,
        phone: &AvatarPhone,
        visible: bool,
    ) -> Result<Self> {
        ensure!(
            evaluator.owns(source) && matrix_valid(root),
            "avatar packet owner/root mismatch"
        );
        ensure!(
            dye.top
                .iter()
                .chain(&dye.bottom)
                .all(|v| v.is_finite() && (0. ..=1.).contains(v))
                && (dye.top[3] == 0. || dye.top[3] == 1.)
                && (dye.bottom[3] == 0. || dye.bottom[3] == 1.),
            "invalid source avatar dye packet"
        );
        let mesh = evaluator.globals()[source.rig.mesh];
        let linear = DMat3::from_mat4(mesh);
        let inverse = linear.inverse();
        let normal = DMat3::from_mat4(root).inverse().transpose() * inverse.transpose() * inverse;
        let mut uniform = AvatarUniform {
            body: AvatarBodyUniform {
                model: root.as_mat4().to_cols_array_2d(),
                normal: normal_columns(normal, mesh.w_axis.truncate().to_array()),
                dye,
                bones: *evaluator.palette(),
            },
            phone_model: glam::Mat4::IDENTITY.to_cols_array_2d(),
            phone_normal: [[0.; 4]; 3],
        };
        if let Some(pose) = phone.pose(source, evaluator, root, visible)? {
            uniform.phone_model = pose.model.as_mat4().to_cols_array_2d();
            uniform.phone_normal = normal_columns(pose.normal, [0.; 3]);
        }
        ensure!(
            bytemuck::cast_slice::<AvatarUniform, f32>(std::slice::from_ref(&uniform))
                .iter()
                .all(|v| v.is_finite()),
            "nonfinite prepared avatar uniform"
        );
        Ok(Self {
            uniform,
            phone_visible: visible,
            owner: source.identity(),
        })
    }
    pub fn owns(&self, source: &AvatarSource) -> bool {
        source.owns(&self.owner)
    }
    pub fn uniform(&self) -> &AvatarUniform {
        &self.uniform
    }
    pub fn phone_visible(&self) -> bool {
        self.phone_visible
    }
    pub fn bytes(&self) -> &[u8] {
        &bytemuck::bytes_of(&self.uniform)[..self.upload_bytes()]
    }
    pub fn upload_bytes(&self) -> usize {
        if self.phone_visible {
            std::mem::size_of::<AvatarUniform>()
        } else {
            std::mem::size_of::<AvatarBodyUniform>()
        }
    }
}
