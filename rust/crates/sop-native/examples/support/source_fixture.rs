//! Shared actual-resource kit for isolated renderer correctness examples.
use anyhow::Result;
use glam::{DMat4, Mat4, Vec3};
use serde_json::{Value, json};
use sop_core::{
    Camera,
    play::{Game, Ground},
};
use sop_render::{
    CameraUniform, Renderer,
    atmosphere::{SourceAtmosphereInput, SourceSkyFrame, source_sky},
    hatch::{HatchAppearance, HatchMotion, HatchPose},
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
    shared_atmosphere::AtmosphereView,
    shared_lighting::LightingUniform,
    sky_admission::CanonicalSkyTextures,
    source_scene::{OutputFormat, SourceExtent, SourceFramePacket, SourceProfile},
};
use sop_world::models::{
    Model, PreparedHatch,
    avatar::{AvatarAppearance, AvatarChoice, PreparedAvatar},
};
pub(crate) const PROFILE: SourceProfile = SourceProfile::BaseLightingAtmosphereNoPost;
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
pub(crate) fn camera() -> Camera {
    let mut c = Game::default().camera(&Flat, 0.);
    c.eye = [0.; 3];
    c.target = [0., 0., -1.];
    c.up = [0., 1., 0.];
    c.fov = 55.;
    c
}
pub(crate) fn matrices(c: Camera, e: SourceExtent) -> (CameraUniform, [[f64; 4]; 4]) {
    let u = CameraUniform::new(c, e.width() as f32 / e.height() as f32);
    // Explicit identity-view fixture: invert the exact uploaded GPU projection.
    // No duplication of gameplay FOV/near/far/view policy.
    let projection = Mat4::from_cols_array_2d(&u.view_projection).as_dmat4();
    (u, projection.inverse().to_cols_array_2d())
}
pub(crate) fn packet(f: &SourceSkyFrame, c: Camera, e: SourceExtent) -> Result<SourceFramePacket> {
    let (u, inv) = matrices(c, e);
    SourceFramePacket::from_sky_frame(
        f,
        true,
        AtmosphereView::new(u, inv, DMat4::IDENTITY.to_cols_array_2d(), e)?,
    )
}
pub(crate) fn sky(seconds: f64, dome: bool, cloud: f64) -> Result<SourceSkyFrame> {
    source_sky(
        SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: seconds,
                day_of_year: 172.,
                weather: LightingWeather {
                    cloud,
                    mist: 0.,
                    cover: 0.,
                    flash: 0.,
                },
                street: true,
                real_seconds: 1234.,
                curve: true,
            },
            rain: 0.,
            storm: 0.,
            snow: 0.,
            sky_height: 300.,
            eye_reach: 350.,
            mist_haze: 0.5,
            show_dome: dome,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
}
pub(crate) fn oracle(f: &SourceSkyFrame) -> Value {
    let d = f.atmosphere.dome;
    let l = f.lighting;
    json!({"cloud":l.cloud,"output":{"dome":{"zenith":d.zenith,"horizon":d.horizon,
        "cloudLit":d.cloud_lit,"cloudBase":d.cloud_base,"disc":d.disc,"glow":d.glow,"dusk":d.dusk,
        "sun":d.sun,"shade":d.shade,"air":d.air}},
        "grade":{"exposure":l.exposure,"look":{"shadow":l.look.shadow,"light":l.look.light,
        "sat":l.look.sat,"contrast":l.look.contrast},"look_enabled":true}})
}
pub(crate) fn asset(path: &str) -> Result<Vec<u8>> {
    Ok(std::fs::read(format!("public/{path}"))?)
}
pub(crate) struct Assets {
    simple: Model,
    pub(crate) hatch: PreparedHatch,
    avatar: PreparedAvatar,
    wall: Vec<u8>,
    soffit: Vec<u8>,
    pub(crate) sky: CanonicalSkyTextures,
}
impl Assets {
    pub(crate) fn new() -> Result<Self> {
        let mut simple = Model::decode(&asset("figures.glb")?, true)?;
        simple.prepare_actions()?;
        let hatch = Model::prepare_formed_hatch(&asset("cars.glb")?, &asset("hatch-street.glb")?)?;
        let choice = AvatarChoice::new(0)?;
        let avatar = PreparedAvatar::prepare(
            choice,
            &asset(&format!("rocketbox/{}.glb", choice.id()))?,
            &asset("rocketbox/clips.bin")?,
            &asset("rocketbox/actions.bin")?,
            AvatarAppearance {
                look: None,
                outfit: 0,
            },
        )?;
        Ok(Self {
            simple,
            hatch,
            avatar,
            wall: asset("tunnel-wall.webp")?,
            soffit: asset("tunnel-soffit.webp")?,
            sky: CanonicalSkyTextures::decode(&asset("cloud-bank.webp")?, 8192)?,
        })
    }
    pub(crate) async fn families(&self, r: &mut Renderer) -> Result<()> {
        r.prepare_streaming().await?;
        r.prepare_foreground(&self.simple, &self.hatch.model)
            .await?;
        r.avatar_visible(false);
        r.prepare_canopy().await?;
        r.prepare_tunnel_finishes(&self.wall, &self.soffit).await?;
        let controller = self.avatar.controller(0, 0)?;
        let pose = self.avatar.pose(&controller)?;
        let ready = r.prepare_avatar(&self.avatar).await?;
        r.install_avatar(ready, &self.avatar.source, &pose)?;
        r.detailed_avatar_visible(false)?;
        let mut motion = HatchMotion::new(&self.hatch.fittings, [0.; 2])?;
        let pose = HatchPose::new(
            Mat4::from_translation(Vec3::new(0., -1000., 0.)).to_cols_array_2d(),
            HatchAppearance::from_hex("#385878", 0)?,
            [0.; 4],
            motion.update([0.; 2], 0., 0., [0.; 4])?,
        )?;
        let ready = r.prepare_hatch(&self.hatch).await?;
        r.install_hatch(ready, &self.hatch.model, &pose)?;
        Ok(())
    }
}
pub(crate) async fn lighting(r: &mut Renderer, f: &SourceSkyFrame) -> Result<()> {
    let ready = r
        .prepare_lighting(&LightingUniform::from_snapshot(&f.lighting)?)
        .await?;
    r.install_lighting(ready)
}
pub(crate) fn output(r: &Renderer, e: SourceExtent, f: OutputFormat) -> wgpu::Texture {
    r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("atmosphere correctness output"),
        size: wgpu::Extent3d {
            width: e.width(),
            height: e.height(),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: f.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
pub(crate) fn read_buffer(r: &Renderer, b: &wgpu::Buffer) -> Result<Vec<u8>> {
    let (send, recv) = std::sync::mpsc::channel();
    b.slice(..).map_async(wgpu::MapMode::Read, move |v| {
        let _ = send.send(v);
    });
    r.device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(std::time::Duration::from_secs(20)),
    })?;
    recv.recv()??;
    let mapped = b.slice(..).get_mapped_range()?;
    let bytes = mapped.to_vec();
    drop(mapped);
    b.unmap();
    Ok(bytes)
}
pub(crate) fn read(
    r: &Renderer,
    t: &wgpu::Texture,
    e: SourceExtent,
    f: OutputFormat,
) -> Result<Vec<[u8; 4]>> {
    let row = (e.width() * 4).div_ceil(256) * 256;
    let b = r.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("atmosphere readback"),
        size: u64::from(row * e.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: t,
            mip_level: 0,
            origin: Default::default(),
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &b,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(e.height()),
            },
        },
        wgpu::Extent3d {
            width: e.width(),
            height: e.height(),
            depth_or_array_layers: 1,
        },
    );
    r.queue.submit([encoder.finish()]);
    let bytes = read_buffer(r, &b)?;
    let mut pixels = Vec::new();
    for y in 0..e.height() {
        for x in 0..e.width() {
            let i = (y * row + x * 4) as usize;
            let mut p: [u8; 4] = bytes[i..i + 4].try_into()?;
            if f == OutputFormat::Bgra8Unorm {
                p.swap(0, 2);
            }
            pixels.push(p);
        }
    }
    Ok(pixels)
}
