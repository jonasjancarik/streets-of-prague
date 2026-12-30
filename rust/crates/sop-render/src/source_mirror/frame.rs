//! CPU half of Source's wet-street "Full mirror" (src/mirror.ts renderMirror and
//! drawPlane, read by the ground in src/webgpu.ts mirrorOf). Pure
//! glam/bytemuck/anyhow: the setting and its gate, the camera reflected in the
//! ground under the view with Lengyel's oblique near plane, the world to
//! texture matrix, the half-size extent, resource accounting and the ground
//! shader hook. No wgpu, so native, the browser adapter and CPU checks share it.
use anyhow::{Result, ensure};
use glam::{DMat4, DVec3, DVec4};

/// mirror.ts MIRROR_K: how much of what's mirrored a puddle shows (as of the sky).
pub const MIRROR_K: f32 = 0.06;
/// mirror.ts MIRROR_BRIGHT: above [0] what's mirrored shows [1] more at night.
pub const MIRROR_BRIGHT: [f32; 2] = [0.3, 0.5];
/// renderMirror: drawn only while `wet > 0.02`.
pub const WET: f64 = 0.02;
/// drawPlane: `Math.min(.5, longest / max(w, h))` with `longest = Infinity`.
pub const SCALE: f64 = 0.5;
/// sop_core::Camera::matrices far plane (the same projection is copied).
pub const FAR: f64 = sop_core::Camera::FAR;
/// Ground hook uniform: matrix, control (on, K, bright.x, bright.y), night.
pub const GROUND_UNIFORM_BYTES: u64 = 96;
/// The mirror camera uniform (CameraUniform: view_projection + eye).
pub const CAMERA_BYTES: u64 = 80;
/// The facade kits' StoneTransforms (projection, view, sun, identity model and
/// normal matrices) as the reflected camera's copy: written whole per drawn frame.
pub const FACADE_TRANSFORM_BYTES: u64 = 320;
/// The signal heads' View (camera-relative projection + controls), reflected.
pub const SIGNAL_VIEW_BYTES: u64 = 80;
/// The mirror target is a quarter of the scene target's area, so a quarter of
/// the scene's own 128 MiB colour+depth budget.
pub const MAX_TARGET_BYTES: u64 = 32 * 1024 * 1024;
/// Linear HDR colour (Source HalfFloatType) and the depth the scene pipelines use.
pub const COLOR_BYTES: u64 = 8;
pub const DEPTH_BYTES: u64 = 4;

/// Source graphics.ts `Reflections`: what the wet streets reflect. `Lights` is
/// streaks.ts (the default), `Mirror` this full mirror; never on Lowest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum Reflections {
    None,
    #[default]
    Lights,
    Mirror,
}
impl Reflections {
    /// Source `?reflections=` / localStorage values.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "none" => Some(Self::None),
            "lights" => Some(Self::Lights),
            "mirror" => Some(Self::Mirror),
            _ => None,
        }
    }
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Lights => "lights",
            Self::Mirror => "mirror",
        }
    }
    /// graphics.ts apply(): `MIRROR_ON = look && reflections === 'mirror'`.
    pub const fn mirror_on(self, look: bool) -> bool {
        look && matches!(self, Self::Mirror)
    }
    /// graphics.ts apply(): `STREAKS_ON = look && reflections === 'lights'`.
    pub const fn lights_on(self, look: bool) -> bool {
        look && matches!(self, Self::Lights)
    }
}
/// renderMirror: `MIRROR = MIRROR_ON && wet > 0.02`.
pub fn drawn(mirror_on: bool, wet: f64) -> bool {
    mirror_on && wet > WET
}

/// JS Math.round (ties towards +infinity).
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}
/// drawPlane's target size for a drawing buffer of `extent`.
pub fn mirror_extent(extent: [u32; 2]) -> [u32; 2] {
    extent.map(|v| (js_round(f64::from(v) * SCALE) as u32).max(1))
}
/// Retained bytes of one mirror target: resolved colour, plus the
/// multisampled colour and depth the scene's pipelines draw into.
pub fn target_bytes(extent: [u32; 2], samples: u32) -> Result<u64> {
    ensure!(matches!(samples, 1 | 4), "mirror target samples");
    let [w, h] = mirror_extent(extent);
    let texels = u64::from(w) * u64::from(h);
    let per = if samples == 1 {
        COLOR_BYTES + DEPTH_BYTES
    } else {
        COLOR_BYTES + u64::from(samples) * (COLOR_BYTES + DEPTH_BYTES)
    };
    let bytes = texels.checked_mul(per).ok_or_else(|| anyhow::anyhow!("mirror target size overflow"))?;
    ensure!(bytes <= MAX_TARGET_BYTES, "mirror target exceeds its 32 MiB budget ({bytes} B)");
    Ok(bytes)
}

/// The scene camera as the renderer draws it (sop_core::Camera fields).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewInput {
    pub eye: [f64; 3],
    pub target: [f64; 3],
    pub up: [f64; 3],
    pub fov: f64,
    pub near: f64,
}

/// One frame's mirror: the reflected camera the mirrored objects are drawn
/// with, and the ground's world to texture matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MirrorFrame {
    /// Oblique-clipped projection x reflected view (column-major, f32).
    pub view_projection: [[f32; 4]; 4],
    /// The reflected eye (w = 1).
    pub eye: [f32; 4],
    /// MIRROR_MATRIX: bias x projection x reflected view.
    pub texture: [[f32; 4]; 4],
    /// The plane's height (camGround).
    pub plane: f64,
    /// Mirror target size for this frame's drawing buffer.
    pub extent: [u32; 2],
    /// The oblique projection and the reflected view, apart (the facade kits'
    /// StoneTransforms carry them separately).
    pub projection: [[f32; 4]; 4],
    pub view: [[f32; 4]; 4],
    /// Oblique projection x reflected view x translation(scene eye), in f64
    /// before rounding: the reflected camera in the frame of the scene eye, for
    /// banks whose poses are staged relative to it (signal heads).
    pub relative: [[f32; 4]; 4],
    /// The scene camera's eye those relative poses were staged against.
    pub origin: [f64; 3],
}

/// Three Plane.setFromNormalAndCoplanarPoint((0,1,0), (0,g,0)).applyMatrix4(m).
fn plane_in(m: DMat4, ground: f64) -> DVec4 {
    let normal = DVec3::Y;
    let point = DVec3::new(0., ground, 0.);
    let normal_matrix = glam::DMat3::from_mat4(m).inverse().transpose();
    let n = (normal_matrix * normal).normalize();
    let p = m.transform_point3(point);
    DVec4::new(n.x, n.y, n.z, -p.dot(n))
}
/// JS Math.sign (0 stays 0).
fn sign(v: f64) -> f64 {
    if v > 0. {
        1.
    } else if v < 0. {
        -1.
    } else {
        0.
    }
}
/// Lengyel's oblique near plane as mirror.ts writes it for WebGPU (depth 0..1).
pub fn oblique(projection: DMat4, clip: DVec4) -> Result<DMat4> {
    let p = projection.to_cols_array();
    let q = DVec4::new(
        (sign(clip.x) + p[8]) / p[0],
        (sign(clip.y) + p[9]) / p[5],
        -1.,
        (1. + p[10]) / p[14],
    );
    let d = clip.dot(q);
    ensure!(d.is_finite() && d != 0., "mirror oblique plane degenerate");
    let c = clip / d;
    let mut out = p;
    out[2] = c.x;
    out[6] = c.y;
    out[10] = c.z;
    out[14] = c.w;
    let m = DMat4::from_cols_array(&out);
    ensure!(m.is_finite() && m.determinant().is_finite() && m.determinant() != 0., "mirror oblique projection");
    Ok(m)
}
/// The texture bias (WebGPU textures start at the top: v flipped).
pub fn bias() -> DMat4 {
    DMat4::from_cols(
        DVec4::new(0.5, 0., 0., 0.),
        DVec4::new(0., -0.5, 0., 0.),
        DVec4::new(0., 0., 0.5, 0.),
        DVec4::new(0.5, 0.5, 0.5, 1.),
    )
}
/// The reflected view (drawPlane): the eye and what it looks at mirrored in the
/// plane, the camera's own up reflected, the scene's projection copied.
pub fn reflected_view(view: ViewInput, ground: f64) -> Result<(DVec3, DMat4)> {
    let eye = DVec3::from(view.eye);
    let target = DVec3::from(view.target);
    let up = DVec3::from(view.up);
    ensure!(
        eye.is_finite() && target.is_finite() && up.is_finite() && ground.is_finite(),
        "mirror camera input"
    );
    // glam look_at_rh's own camera axes (the rotation of camera.matrixWorld).
    let f = (target - eye).normalize();
    let s = f.cross(up).normalize();
    ensure!(f.is_finite() && s.is_finite(), "mirror camera axes");
    let u = s.cross(f);
    let flip = |v: DVec3| DVec3::new(v.x, -v.y, v.z);
    let mirrored_eye = DVec3::new(eye.x, 2. * ground - eye.y, eye.z);
    let look = eye + f;
    let look = DVec3::new(look.x, 2. * ground - look.y, look.z);
    let view = DMat4::look_at_rh(mirrored_eye, look, flip(u));
    ensure!(view.is_finite(), "mirror view");
    Ok((mirrored_eye, view))
}
impl MirrorFrame {
    /// `extent`: this frame's drawing buffer (the scene target); `aspect` is
    /// rounded through f32 exactly as CameraUniform rounds it.
    pub fn new(view: ViewInput, extent: [u32; 2], ground: f64) -> Result<Self> {
        Self::new_for_aspect(view,extent,ground,extent[0]as f32/extent[1]as f32)
    }
    pub fn new_for_aspect(view:ViewInput,extent:[u32;2],ground:f64,aspect:f32)->Result<Self>{
        ensure!(aspect.is_finite()&&aspect>0.,"mirror actual viewport aspect");
        ensure!(extent[0] > 0 && extent[1] > 0, "mirror extent");
        ensure!(
            view.fov.is_finite() && view.fov > 0. && view.fov < 180. && view.near.is_finite() && view.near > 0. && view.near < FAR,
            "mirror projection"
        );

        let projection = DMat4::perspective_rh(view.fov.to_radians(), f64::from(aspect), view.near, FAR);
        let (eye, reflected) = reflected_view(view, ground)?;
        let texture = bias() * projection * reflected;
        let clip = plane_in(reflected, ground);
        let projection = oblique(projection, clip)?;
        let vp = projection * reflected;
        let relative = vp * DMat4::from_translation(DVec3::from(view.eye));
        ensure!(vp.is_finite() && texture.is_finite() && relative.is_finite(), "mirror matrices");
        Ok(Self {
            view_projection: vp.as_mat4().to_cols_array_2d(),
            eye: [eye.x as f32, eye.y as f32, eye.z as f32, 1.],
            texture: texture.as_mat4().to_cols_array_2d(),
            plane: ground,
            extent: mirror_extent(extent),
            projection: projection.as_mat4().to_cols_array_2d(),
            view: reflected.as_mat4().to_cols_array_2d(),
            relative: relative.as_mat4().to_cols_array_2d(),
            origin: view.eye,
        })
    }
    /// The facade kits' 320 B StoneTransforms for the reflected camera: this
    /// frame's scene transforms (`scene`, the kit's own validated bytes) with
    /// its projection (0..64) and view (64..128) replaced; the sun and the
    /// identity model/normal tail are the scene's.
    pub fn facade_transforms(&self, scene: &[u8]) -> Result<[u8; FACADE_TRANSFORM_BYTES as usize]> {
        ensure!(scene.len() == FACADE_TRANSFORM_BYTES as usize, "facade transform layout");
        let mut out = [0u8; FACADE_TRANSFORM_BYTES as usize];
        out.copy_from_slice(scene);
        out[..64].copy_from_slice(bytemuck::bytes_of(&self.projection));
        out[64..128].copy_from_slice(bytemuck::bytes_of(&self.view));
        Ok(out)
    }
    /// The signal heads' 80 B View for the reflected camera: their poses are
    /// relative to the scene eye they were staged with (which must be this
    /// frame's), the controls (counts, street, wear) are the staged ones.
    pub fn signal_view(&self, staged_eye: [f32; 4], controls: [u32; 4]) -> Result<[u8; SIGNAL_VIEW_BYTES as usize]> {
        ensure!(
            (0..3).all(|i| staged_eye[i] == self.origin[i] as f32),
            "signal poses staged against another eye than the mirror's scene camera"
        );
        let mut out = [0u8; SIGNAL_VIEW_BYTES as usize];
        out[..64].copy_from_slice(bytemuck::bytes_of(&self.relative));
        out[64..].copy_from_slice(bytemuck::bytes_of(&controls));
        Ok(out)
    }
}

/// The ground hook's uniform (WGSL `GroundMirror`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GroundMirrorUniform {
    pub matrix: [[f32; 4]; 4],
    /// x on (1 when drawn this frame), y MIRROR_K, zw MIRROR_BRIGHT.
    pub control: [f32; 4],
    /// x LAMP_ON (the lamps' actual `on` this frame).
    pub night: [f32; 4],
}
impl GroundMirrorUniform {
    /// What the ground reads when no mirror was drawn (Source MIRROR = 0).
    pub const OFF: Self = Self { matrix: [[0.; 4]; 4], control: [0., MIRROR_K, MIRROR_BRIGHT[0], MIRROR_BRIGHT[1]], night: [0.; 4] };
    pub fn drawn(frame: &MirrorFrame, lamp_on: f32) -> Result<Self> {
        ensure!(lamp_on.is_finite() && (0. ..=1.).contains(&lamp_on), "mirror lamp state");
        Ok(Self {
            matrix: frame.texture,
            control: [1., MIRROR_K, MIRROR_BRIGHT[0], MIRROR_BRIGHT[1]],
            night: [lamp_on, 0., 0., 0.],
        })
    }
}

/// The ground hook every Source ground shader carries (webgpu.ts keeps
/// mirrorOf in every ground graph too). Default: the sky only.
pub(crate) const PLAIN_HIGHLIGHTS: &str = "fn wet_lamp_list()->bool{return false;}\nfn wet_highlights(w:vec3f,n:vec3f,view:vec3f)->vec3f{return vec3f(0.);}\n";
pub const GROUND_PLAIN: &str = "fn source_wet_image(w:vec3<f32>,lean:vec2<f32>,film:f32,n:vec3<f32>)->vec4<f32>{return vec4(0.,0.,0.,-1.);}\n";
/// mirrorOf: the sky under what the mirror drew, wavering with the ripples.
/// Needs road_noise and asphalt_frame (time .control.x, rain .weather.w).
pub const GROUND_MIRROR: &str = r#"struct GroundMirror{matrix:mat4x4<f32>,control:vec4<f32>,night:vec4<f32>};
@group(2) @binding(0) var<uniform> ground_mirror:GroundMirror;
@group(2) @binding(1) var ground_mirror_map:texture_2d<f32>;
@group(2) @binding(2) var ground_mirror_sampler:sampler;
fn source_wet_image(w:vec3<f32>,lean:vec2<f32>,film:f32,n:vec3<f32>)->vec4<f32>{
 if(ground_mirror.control.x<.5){return vec4(0.,0.,0.,-1.);}
 let p=vec2(w.x,-w.z);let time=asphalt_frame.control.x;
 let o=(vec2(road_noise(p*3.+vec2(time*.7)),road_noise(p*3.+vec2(17.)-vec2(time*.6)))-vec2(.5))*(asphalt_frame.weather.w*.1+.02)+lean*.35;
 // Over the bare film every grain mirrors a little nearer or further along the view.
 let to=w.xz-asphalt_frame.eye.xz;let along=to/max(length(to),.01)*((road_noise(p*41.)+road_noise(p*97.)-1.)*1.7*film);
 let q=ground_mirror.matrix*vec4(w.x+o.x+along.x,w.y,w.z-o.y+along.y,1.);
 return clamp(textureSampleLevel(ground_mirror_map,ground_mirror_sampler,q.xy/q.w,0.),vec4(0.),vec4(24.,24.,24.,1.));
}
"#;
/// shading.ts LAMP_MIRROR: where the lamps' light on wet ground is this
/// bright (its luma), the ground mirrors the lamps themselves.
pub const LAMP_MIRROR: [f32; 2] = [0.8, 1.5];
const LAMBERT_HEAD: &str = "fn source_lambert(color:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{return ";
const LAMBERT_LAMP: &str = "+color*source_lamp_light(world,n,false)";
/// The ground's lighting (webgpu.ts groundGraph emissive): its colour lit as
/// every other Source surface (`source_lambert`, the lamps' light `l` taken
/// once), plus `l * smoothstep(LAMP_MIRROR, luma(l)) * .85` on its wet shine.
/// Derived from the assembled atmosphere `source_lambert`, so the two never
/// part: the same sun, sky, cloud, sun shadow and lamp light, `l` computed once.
pub fn ground_light(assembled: &str) -> Result<String> {
    ensure!(assembled.matches(LAMBERT_HEAD).count() == 1, "ground light: source_lambert moved");
    let start = assembled.find(LAMBERT_HEAD).unwrap() + LAMBERT_HEAD.len();
    let end = start + assembled[start..].find(";}").ok_or_else(|| anyhow::anyhow!("ground light: source_lambert end"))?;
    let body = &assembled[start..end];
    ensure!(
        body.matches(LAMBERT_LAMP).count() == 1 && body.ends_with(LAMBERT_LAMP),
        "ground light: source_lambert lamp term moved"
    );
    let unlit = &body[..body.len() - LAMBERT_LAMP.len()];
    // groundGraph aoNode = skyAmbient(sky view): base_lambert's ambient
    // factor only (ground_relief::WGSL), never the sun or the lamps.
    ensure!(unlit.ends_with(",1.)"), "ground light: source_lambert ambient factor moved");
    let unlit = format!("{},source_ground_sky(world))", &unlit[..unlit.len() - 4]);
    // source_ground_unlit: the same lighting without the lamps, for grounds
    // that read the lamps elsewhere (open water reads them at its wave offset).
    Ok(format!(
        "fn source_ground_unlit(color:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{{return {unlit};}}\nfn source_ground_lit(color:vec3<f32>,n:vec3<f32>,world:vec3<f32>,shine:f32)->vec3<f32>{{let l=source_lamp_light(world,n,false);return source_ground_unlit(color,n,world)+color*l+l*smoothstep({:?},{:?},dot(l,vec3(.3,.59,.11)))*.85*shine;}}\n",
        LAMP_MIRROR[0], LAMP_MIRROR[1]
    ))
}

/// Use the same launch choice for the ground shader and the light streak pass.
pub fn wet_gloss() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| crate::graphics_mode::feature("SOP_WET_GLOSS"))
}

/// Swap the plain hook for the mirror reading in an assembled ground shader
/// whose group 2 is the ground mirror layout.
pub fn ground_shader(code: &str) -> Result<String> {
    ground_shader_variant(code, wet_gloss())
}

/// Tram decks use their own level mask in place of the planar mirror.
/// The material highlights still use the same lights on both sides of it.
pub(crate) fn with_highlights(code: &str) -> Result<String> {
    if cfg!(target_arch = "wasm32") {
        return Ok(code.to_owned());
    }
    ensure!(code.matches(PLAIN_HIGHLIGHTS).count() == 1, "street highlight hook moved");
    Ok(code.replacen(PLAIN_HIGHLIGHTS, crate::source_streaks::street::WGSL, 1))
}

pub(crate) fn ground_shader_variant(code: &str, gloss: bool) -> Result<String> {
    ensure!(code.matches(GROUND_PLAIN).count() == 1, "ground mirror hook moved");
    ensure!(!code.contains("@group(2) @binding(0)"), "ground shader group 2 already used");
    let code = with_highlights(code)?;
    if !gloss {
        return Ok(code.replacen(GROUND_PLAIN, GROUND_MIRROR, 1));
    }
    let (bindings, _) = GROUND_MIRROR.split_once("fn source_wet_image")
        .ok_or_else(|| anyhow::anyhow!("wet reflection lookup moved"))?;
    let mirror = format!("{bindings}{}", include_str!("wet_gloss.wgsl"));
    Ok(code.replacen(GROUND_PLAIN, &mirror, 1))
}

#[test]
fn wet_gloss_validates_both_asphalt_variants() {
    let base = crate::native_asphalt::shader().unwrap();
    for gloss in [false, true] {
        let code = ground_shader_variant(&base, gloss).unwrap();
        assert_eq!(code.contains("fn wet_reflection("), gloss);
        let module = wgpu::naga::front::wgsl::parse_str(&code)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&code)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        ).validate(&module).unwrap();
    }
}

#[cfg(test)]
#[test]
fn source_projection_and_oblique_depth_match_three_for_rotated_map_cockpit_and_street() {
    // Three r187 WebGPU, main.ts PerspectiveCamera and mirror.ts drawPlane
    // at 960 x 640. Depth is checked both before and after the plane clip.
    for (fov,near,eye,target,up,depth,clip,texture_z) in [
        (38.,1.,[1.,103.,7.001],[1.,3.,7.],[0.8,0.,-0.6],
            -1.0001666944490748,[-0.00000813554194265,-0.00000610165645688,-1.016942742807893,-101.69427428587403],96.50807189941406),
        (55.,0.055,[5.,6.,7.],[15.,5.,4.],[0.,1.,0.],
            -1.0000091667506952,[0.,-1.6237789021250268,-0.15552981138428937,-4.893631270022321],-2.7925543785095215),
        (72.,0.2,[-202.,23.,17.],[-198.,22.,10.],[0.,1.,0.],
            -1.0000333344444814,[0.,-1.1803332132569966,-0.14640231683316043,-23.787560889605334],116.10030364990234),
    ] {
        let c=sop_core::Camera{eye,target,up,fov,near};
        let (p,_)=c.matrices(1.5);
        assert!((p.z_axis.z-depth).abs()<1e-14);
        for (z,want) in [(near,0.),(6000.,1.)] {
            let v=p*DVec4::new(0.,0.,-z,1.);
            assert!((v.z/v.w-want).abs()<1e-13);
        }
        let m=MirrorFrame::new(ViewInput{eye,target,up,fov,near},[960,640],3.).unwrap();
        for (column,want) in m.projection.iter().zip(clip) {
            assert!((f64::from(column[2])-want).abs()<1e-7*(1.+f64::abs(want)));
        }
        assert_eq!(m.texture[3][2],texture_z as f32);
    }
}
