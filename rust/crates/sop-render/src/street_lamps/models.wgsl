struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>};
struct CableOut{@builtin(position)clip:vec4<f32>,@location(0)depth:f32};
@group(0) @binding(0) var<uniform> camera:Camera;
@vertex fn vs_cable(@location(0)p:vec3<f32>)->CableOut{var o:CableOut;o.clip=camera.view_projection*vec4(p,1.);o.depth=o.clip.w;return o;}
@fragment fn fs_cable(i:CableOut)->@location(0)vec4<f32>{return source_apply_fog(vec4(eotf(vec3(29./255.,31./255.,32./255.)),.85),i.depth);}
struct Model {matrix:mat4x4<f32>};struct Glow{at:vec4<f32>,colour:vec4<f32>};
@group(1) @binding(0) var<storage,read> models:array<Model>;
@group(1) @binding(1) var<storage,read> glows:array<Glow>;
struct Out {@builtin(position) clip:vec4<f32>,@location(0) normal:vec3<f32>,@location(1) world:vec3<f32>,@location(2) colour:vec3<f32>,@location(3) local_y:f32,@location(4) depth:f32,@location(5) uv:vec2<f32>,@location(6) optics:vec3<f32>,@location(7) model_n:vec3<f32>};
fn vertex(p:vec3<f32>,n:vec3<f32>,c:vec3<f32>,uv:vec2<f32>,i:u32)->Out{let m=models[i].matrix;let w=vec4((m*vec4(p,1.)).xyz,1.);var o:Out;o.clip=camera.view_projection*w;o.depth=o.clip.w;o.world=w.xyz;o.normal=mat3x3(m[0].xyz,m[1].xyz,m[2].xyz)*n;o.colour=c;o.local_y=p.y;o.uv=uv;o.model_n=n;o.optics=vec3(m[0].w,m[1].w,m[2].w);return o;}
@vertex fn vs_model(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@builtin(instance_index) i:u32)->Out{return vertex(p,n,c,vec2(0.),i);}
@vertex fn vs_close(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) uv:vec2<f32>,@builtin(instance_index) i:u32)->Out{return vertex(p,n,c,uv,i);}
@group(1) @binding(2) var zinc_map:texture_2d<f32>;
@group(1) @binding(3) var zinc_sampler:sampler;
fn zinc(p:vec3<f32>)->vec3<f32>{
 // Edge on, the derivatives can be parallel and give no direction at all.
 let facing=cross(dpdx(p),dpdy(p));let size=length(facing);
 let n=select(vec3(0.,1.,0.),abs(facing)/size,size>1e-18);
 let a=n*n*n*n;
 let w=a/(a.x+a.y+a.z);
 let q=p/.7;
 return 2.*(textureSample(zinc_map,zinc_sampler,q.zy).rgb*w.x+
            textureSample(zinc_map,zinc_sampler,q.xz).rgb*w.y+
            textureSample(zinc_map,zinc_sampler,q.xy).rgb*w.z);
}
fn wear_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn wear_noise(p:vec2<f32>)->f32{let i=floor(p);let t=p-i;let u=t*t*(t*(-2.)+vec2(3.));return mix(mix(wear_hash(i),wear_hash(i+vec2(1.,0.)),u.x),mix(wear_hash(i+vec2(0.,1.)),wear_hash(i+vec2(1.)),u.x),u.y);}
fn worn(base:vec3<f32>,p:vec3<f32>,h:f32,n:vec3<f32>)->vec3<f32>{let c0=base*zinc(p);let fine=1.-smoothstep(.04,.25,length(fwidth(p)));let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);let m=wear_noise(q*1.6+vec2(3.1))*.65+mix(.5,wear_noise(q*4.3+vec2(7.7)),fine)*.35;var c=c0*((m-.5)*.2+1.);let s=wear_noise(vec2(along*9.,p.y*.7+along*.3));c=mix(c,vec3(.1,.095,.085),.5*.6*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(m+.5));let edge=(wear_noise(vec2(along*3.5,1.7))-.5)*.7*.6;let g=(1.-smoothstep(0.,.7,h-edge))*(1.-smoothstep(.6,.95,n.y)*.7);c=mix(c,vec3(.15,.125,.09),g*(.8*.85)*(m*.6+.7));let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,wear_noise(p.xz*1.9+vec2(5.3)),fine));return mix(c0,(mix(c,vec3(.27,.24,.195),d*(.15*.5))),select(1.,0.,light.sun.w>.5));}
@fragment fn fs_model(i:Out)->@location(0) vec4<f32>{
 let lit=source_lambert(worn(i.colour,i.world,i.local_y,normalize(i.model_n)),normalize(i.normal),i.world);
 // On the coarse Arm and Hung meshes only the pale lens exceeds .6 red.
 // Other distant fittings carry zero optics, as does the overhead view.
 let lens=select(0.,2.2,i.colour.r>.6);
 return source_apply_fog(vec4(lit+i.optics*(lens*lamp_frame.control.y),1.),i.depth);
}
@fragment fn fs_close(i:Out)->@location(0) vec4<f32>{let n=normalize(i.normal);let v=normalize(camera.eye.xyz-i.world);let vn=world_to_view_normal(n,camera.view_projection);let rough=material_roughness(.52,dpdx(vn),dpdy(vn));let metallic=.18;let paint=worn(i.colour,i.world,i.local_y,normalize(i.model_n));let f0=mix(vec3(.04),paint,metallic);let diffuse=paint*(1.-metallic);let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,clamp(dot(n,v),0.,1.)),0.).rg;let ss=source_single_scatter(fab,vec3(.04),1.);let ms=source_multi_scatter(fab,vec3(.04),1.);let radiance=light.radiance.xyz*source_cloud(i.world);let lit=source_direct_diffuse(n,v,light.sun.xyz,radiance,diffuse,vec3(.04),1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx_brdf(f0,rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms);
 // On the arm fitting, let the actual LED cells and bowl define the source.
 // Their spill catches the underside of the reflector and the lower lip.
 let tint=select(vec3(1.,.67954247,.3277781),i.optics,any(i.optics>vec3(0.)));
 let on=tint*lamp_frame.control.y;
 var emission=on*select(0.,2.8,i.uv.x>=.5);
 if(i.local_y>6.15 && i.local_y<6.32 && i.uv.x>=.5){
  // The pendant refractor sits below a rolled metal lip at 6.23 m.
  let bowl=1.-smoothstep(6.19,6.246,i.local_y);
  emission=on*(.16+1.9*bowl)*(.6+.4*clamp(dot(n,v),0.,1.));
 }
 if(i.local_y>7.5 && any(i.optics>vec3(0.))){
  let under=clamp(-i.model_n.y,0.,1.);
  let rim=1.-smoothstep(7.655,7.77,i.local_y);
  let bounce=(.018+.25*i.colour.r)*(.24+.76*under)*rim;
  emission=on*select(bounce,1.4+1.05*under,i.uv.x>=.5);
  if(i.uv.x>=.5 && i.optics.g<.45){
   // The deep sodium bowl drops from 7.658 m at the gasket to 7.584 m.
   // The burner lights the centre through the glass and the lip shades
   // the outer prisms. Fade the moulded rings before they alias.
   let depth=clamp((7.658-i.local_y)/.074,0.,1.);
   let centre=smoothstep(.35,1.,depth);
   let face=clamp(dot(n,v),0.,1.);
   let prism=1.+.14*cos(31.416*depth)*(1.-smoothstep(12.,28.,i.depth));
   emission=on*(.055+.42*depth+1.65*centre*centre)*(.48+.52*face)*prism;
  }
 }
 return source_apply_fog(vec4(lit+emission,1.),i.depth);
}
@fragment fn fs_panes(i:Out)->@location(0) vec4<f32>{let n=normalize(i.normal);let v=normalize(camera.eye.xyz-i.world);let lit=base_lambert(i.colour,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),source_cloud(i.world),1.)+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(0.4178850708,0.4851499400,0.4677837961),72.,source_cloud(i.world));return source_apply_fog(vec4(lit,.18),i.depth);}
struct GlowOut {
 @builtin(position) clip:vec4<f32>,
 @location(0) uv:vec2<f32>,
 @location(1) colour:vec3<f32>,
 @location(2) optics:f32
};
@vertex fn vs_glow(@builtin(vertex_index) v:u32,@builtin(instance_index) index:u32)->GlowOut{
 let q=array<vec2<f32>,6>(vec2(-.5,-.5),vec2(.5,.5),vec2(.5,-.5),vec2(-.5,-.5),vec2(-.5,.5),vec2(.5,.5));
 let g=glows[index];
 let m=camera.view_projection;
 var offset=vec3(q[v].x,0.,q[v].y)*g.at.w;
 if g.colour.w>.5 {
  // Use the axes of this view, including the reflection and camera roll.
  // Leave the glass itself and its directed light aligned to the fitting.
  let right=normalize(vec3(m[0].x,m[1].x,m[2].x));
  let up=normalize(vec3(m[0].y,m[1].y,m[2].y));
  let eye=camera.eye.xyz-g.at.xyz;
  offset=(right*q[v].x+up*q[v].y)*g.at.w+eye*(.08/max(.1,length(eye)));
 }
 var o:GlowOut;
 o.clip=m*vec4(g.at.xyz+offset,1.);
 o.uv=q[v]*2.;
 o.colour=g.colour.rgb;
 o.optics=g.colour.w;
 return o;
}
fn eotf(c:vec3<f32>)->vec3<f32>{return select(c/12.92,pow((c+vec3(.055))/1.055,vec3(2.4)),c>vec3(.04045));}
@fragment fn fs_glow(i:GlowOut)->@location(0) vec4<f32>{
 let d=length(i.uv);
 if i.optics>.5 {
  // Never draw a second light source in front of the lens.
  let haze=.024*exp2(-6.*d*d)*(1.-smoothstep(.65,1.,d));
  return vec4(i.colour*(lamp_frame.control.y*haze),1.);
 }
 let a=1.-smoothstep(0.,1.,d);
 let fall=a*a*.5+1.-smoothstep(.08,.16,d);
 return vec4(eotf(clamp(i.colour*fall*lamp_frame.control.y,vec3(0.),vec3(1.)))*5.,1.);
}
