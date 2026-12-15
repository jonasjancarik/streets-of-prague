// signals.ts overview-only cues; same accepted poses/palette as the solid heads.
// Source PlaneGeometry quads are expanded from vertex_index, with no second bank.
struct SignalCue { @builtin(position) clip:vec4<f32>, @location(0) uv:vec2<f32>, @location(1) @interpolate(flat) color:vec3<f32> };
fn signal_uv(v:u32)->vec2<f32>{return array<vec2<f32>,6>(vec2(0.,1.),vec2(0.,0.),vec2(1.,1.),vec2(0.,0.),vec2(1.,0.),vec2(1.,1.))[v];}
@vertex fn vs_signal_glow(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->SignalCue{
 let head=view.controls.x+i;let pose=poses[head];let go=pose.flags.x==0u;let uv=signal_uv(v);
 if(pose.flags.z!=0u){return SignalCue(vec4(2.,2.,2.,1.),uv,vec3(0.));}
 let up=select(2.44,2.16,go)+.2;
 // signals.ts reads the lamp instance translation. The lens geometry's
 // 0.21 m forward offset belongs only to the solid box.
 let centre=pose.relative*vec4(0.,up,0.,1.);
 // The round cue lies in WORLD xz, not in the head's rotated local plane.
 let local=centre+vec4((uv.x-.5)*.8,0.,(.5-uv.y)*.8,0.);
 var o:SignalCue;o.clip=view.projection*local;o.uv=uv;o.color=materials.on[select(2u,0u,go)].rgb;return o;
}
@vertex fn vs_signal_flare(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->SignalCue{
 let pose=poses[i];let phase=pose.flags.x;let lamp=select(select(0u,1u,phase==1u||phase==3u),2u,phase==0u);
 let up=2.85-.3*f32(lamp);let uv=signal_uv(v);let along=1.-uv.y;
 if(pose.flags.z!=0u){return SignalCue(vec4(2.,2.,2.,1.),uv,vec3(0.));}
 let p=vec3((uv.x-.5)*1.2,up-along*(up-.05),.5+along*2.2);
 var o:SignalCue;o.clip=view.projection*pose.relative*vec4(p,1.);o.uv=uv;o.color=materials.on[2u-lamp].rgb;return o;
}
// webgpu/glows.ts additive unmap(...,true): EOTF of the CLAMPED cue, gain5.
fn signal_cue_colour(c:vec3<f32>)->vec4<f32>{let v=clamp(c,vec3(0.),vec3(1.));let linear=select(v/12.92,pow((v+vec3(.055))/1.055,vec3(2.4)),v>vec3(.04045));return vec4(linear*5.,1.);}
@fragment fn fs_signal_glow(i:SignalCue)->@location(0) vec4<f32>{let d=length(i.uv*2.-vec2(1.));let f=1.-smoothstep(0.,1.,d);let g=f*f*(.9+.5*SIGNAL_LAMP_ON)+(1.-smoothstep(.2,.3,d))*.9;return signal_cue_colour(i.color*g);}
@fragment fn fs_signal_flare(i:SignalCue)->@location(0) vec4<f32>{let along=1.-i.uv.y;let x=(i.uv.x-.5)*2.;let fan=pow(1.-along,1.5)*(1.-smoothstep(.55,1.,abs(x)/(.3+.7*along)));let core=1.-smoothstep(.3,1.,length(vec2(x/.4,(along-.06)/.13)));return signal_cue_colour(i.color*(fan*(.9+.4*SIGNAL_LAMP_ON)+core));}
