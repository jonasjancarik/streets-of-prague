"""Draws the enamel plates with the game's own shader, without the game.

    SOP_PLATES_OUT=/tmp/plates.bin cargo test --release -p sop-world --lib plates_for_the_preview -- --ignored
    uv run --with wgpu --with numpy --with pillow python assets/plates/preview.py /tmp/plates.bin out.png

Light, sky and noise are stand-ins for the game's; the enamel and its gloss are the real code.
"""
import sys, re
import numpy as np, wgpu
from PIL import Image

root = __file__.rsplit("/assets/", 1)[0]
shader = lambda n: open(f"{root}/rust/shaders/{n}.wgsl").read()
data = np.fromfile(sys.argv[1], np.float32).reshape(-1, 13)
W, H = 1600, 1800; S = 2
SHIM = """
struct Camera{eye:vec4<f32>} struct Light{sky:vec4<f32>,ground:vec4<f32>,radiance:vec4<f32>,cloud:vec4<f32>}
struct Frame{parameters:vec4<f32>} struct Uniform{vp:mat4x4<f32>,camera:Camera,light:Light,frame:Frame,sun:vec4<f32>}
@group(0) @binding(0) var<uniform> all:Uniform;
@group(0) @binding(1) var noise:texture_2d<f32>; @group(0) @binding(2) var smp:sampler;
var<private> camera:Camera; var<private> light:Light; var<private> frame:Frame;
fn fade(w:f32,a:f32,b:f32)->f32{return 1.-smoothstep(a,b,w);}
fn vnoise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(noise,smp,((i-256.*floor(i/256.))+f*f*(f*(-2.)+vec2(3.))+vec2(.5))/256.,0.).r;}
fn hash_of(a:f32,b:f32)->f32{return fract(sin(a*127.1+b*311.7)*43758.5453);}
fn sun_way()->vec3<f32>{return normalize(all.sun.xyz);}
fn street_bounce(n:vec3<f32>,away:f32)->vec3<f32>{return light.radiance.rgb*vec3(.120,.104,.084)*(max(sun_way().y,0.)*(.5-.32*n.y));}
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) plate:vec4<f32>}
@vertex fn vs(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) plate:vec4<f32>)->Out{
 var o:Out;o.clip=all.vp*vec4(p,1.);o.world=p;o.n=n;o.c=c;o.plate=plate;return o;}
@fragment fn fs(i:Out)->@location(0) vec4<f32>{
 camera=all.camera;light=all.light;frame=all.frame;let n=normalize(i.n);var wall=i.c;var nb=n;var gloss=vec3(1.);var sheen=vec3(0.);
 if(i.plate.z>299.){let e=enamel_at(wall,i.plate.z,i.plate.w,i.plate.xy);wall=e.color;nb=block_normal(n,e.slope,0.);gloss=vec3(1.)+dull_shine(nb,i.world,e.rough,wall);sheen=enamel_mirror(nb,i.world,e.rough,street_bounce(-nb,0.));}
 else{wall=wall*(.85+.3*vnoise(i.world.xy*40.));}
 let direct=max(dot(nb,sun_way()),0.)*light.radiance.rgb*wall*.3183;let hemi=mix(light.ground.rgb,light.sky.rgb,nb.y*.5+.5)+street_bounce(nb,0.);
 let c=direct*gloss+hemi*wall*.3183+sheen;let t=c*1.15;let m=clamp((t*(2.51*t+.03))/(t*(2.43*t+.59)+.14),vec3(0.),vec3(1.));return vec4(pow(m,vec3(1./2.2)),1.);}
"""
dev = wgpu.gpu.request_adapter_sync(power_preference="low-power").request_device_sync()
src = SHIM + shader("block_surface") + shader("native_enamel")
mod = dev.create_shader_module(code=src)

def look(eye, at, fov):
    eye, at = map(np.array, (eye, at)); f = at - eye; f = f / np.linalg.norm(f); r = np.cross(f, [0, 1, 0]); r /= np.linalg.norm(r); u = np.cross(r, f)
    v = np.eye(4); v[0, :3], v[1, :3], v[2, :3] = r, u, -f; v[:3, 3] = -v[:3, :3] @ eye
    k = 1 / np.tan(np.radians(fov) / 2); n, fa = .05, 60.
    p = np.array([[k * H / W, 0, 0, 0], [0, k, 0, 0], [0, 0, fa / (n - fa), n * fa / (n - fa)], [0, 0, -1, 0]])
    return p @ v

def quad(x0, y0, x1, y1, c):
    p = [(x0, y0), (x1, y0), (x1, y1), (x0, y0), (x1, y1), (x0, y1)]
    return np.array([[x, y, 0, 0, 0, 1, *c, 0, 0, 0, 0] for x, y in p], np.float32)
wall = quad(-6, -6, 6, 6, (.50, .44, .33)); verts = np.concatenate([wall, data]).astype(np.float32)

def draw(eye, at, fov, sun, bright, name):
    u = np.concatenate([look(eye, at, fov).T.ravel(), [*eye, 1], [.95, 1.12, 1.4, 1], [.55, .5, .42, 1], [*(np.array([3.6, 3.3, 2.8]) * bright), 1], [0, 0, 0, 0], [0, 0, 0, 0], [*sun, 0]]).astype(np.float32)
    ub = dev.create_buffer_with_data(data=u, usage="UNIFORM"); vb = dev.create_buffer_with_data(data=verts, usage="VERTEX")
    nt = dev.create_texture(size=(256, 256, 1), format="r8unorm", usage="TEXTURE_BINDING|COPY_DST")
    dev.queue.write_texture({"texture": nt}, np.random.default_rng(4).integers(0, 256, (256, 256), np.uint8), {"bytes_per_row": 256}, (256, 256, 1))
    sm = dev.create_sampler(address_mode_u="repeat", address_mode_v="repeat", mag_filter="linear", min_filter="linear")
    tex = lambda f, use, s=1: dev.create_texture(size=(W * S, H * S, 1), format=f, usage=use, sample_count=s)
    ms, out, depth = tex("rgba8unorm", "RENDER_ATTACHMENT", 4), tex("rgba8unorm", "RENDER_ATTACHMENT|COPY_SRC"), tex("depth32float", "RENDER_ATTACHMENT", 4)
    pipe = dev.create_render_pipeline(layout="auto", vertex={"module": mod, "entry_point": "vs", "buffers": [{"array_stride": 52, "attributes": [
        {"format": f"float32x{k}", "offset": o, "shader_location": i} for i, (k, o) in enumerate([(3, 0), (3, 12), (3, 24), (4, 36)])]}]},
        fragment={"module": mod, "entry_point": "fs", "targets": [{"format": "rgba8unorm"}]}, primitive={"topology": "triangle-list", "cull_mode": "back"},
        depth_stencil={"format": "depth32float", "depth_write_enabled": True, "depth_compare": "less"}, multisample={"count": 4})
    bg = dev.create_bind_group(layout=pipe.get_bind_group_layout(0), entries=[{"binding": 0, "resource": {"buffer": ub}}, {"binding": 1, "resource": nt.create_view()}, {"binding": 2, "resource": sm}])
    enc = dev.create_command_encoder()
    p = enc.begin_render_pass(color_attachments=[{"view": ms.create_view(), "resolve_target": out.create_view(), "load_op": "clear", "store_op": "store", "clear_value": (.6, .7, .9, 1)}],
        depth_stencil_attachment={"view": depth.create_view(), "depth_clear_value": 1., "depth_load_op": "clear", "depth_store_op": "store"})
    p.set_pipeline(pipe); p.set_bind_group(0, bg); p.set_vertex_buffer(0, vb); p.draw(len(verts)); p.end(); dev.queue.submit([enc.finish()])
    px = dev.queue.read_texture({"texture": out}, {"bytes_per_row": W * S * 4}, (W * S, H * S, 1))
    im = Image.fromarray(np.frombuffer(px, np.uint8).reshape(H * S, W * S, 4)[..., :3]).resize((W, H), Image.LANCZOS); im.save(name)

out = sys.argv[2]
draw((.44, -1.0, 3.1), (.44, -.86, 0), 39, (-.45, .75, .55), 1., out)
draw((.0, -.9, .85), (.1, -.42, 0), 42, (-.45, .75, .55), 1., out.replace(".png", "-near.png"))
draw((1.2, -1.75, .75), (.55, -1.55, 0), 45, (.5, .6, .3), .0, out.replace(".png", "-shade.png"))
