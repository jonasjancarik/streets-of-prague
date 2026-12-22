// Source StreetIronwork's Standard metal: photographed cast lids and grates.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{eye_wet:vec4<f32>,surface:vec4<f32>,pad:vec4<f32>};
@group(1) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(1) var base_picture:texture_2d<f32>;
@group(1) @binding(2) var normal_picture:texture_2d<f32>;
@group(1) @binding(3) var picture_sampler:sampler;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) depth:f32,@location(4) @interpolate(flat) age:vec2<f32>,@location(5) height:f32};
fn iron_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn iron_noise(p:vec2<f32>)->f32{let i=floor(p);let t=p-i;let u=t*t*(vec2(3.)-2.*t);return mix(mix(iron_hash(i),iron_hash(i+vec2(1.,0.)),u.x),mix(iron_hash(i+vec2(0.,1.)),iron_hash(i+vec2(1.)),u.x),u.y);}
@vertex fn vs_main(@location(0) p:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) a:vec4<f32>,@location(4) b:vec4<f32>,@location(5) c:vec4<f32>,@location(6) d:vec4<f32>)->Out{let model=mat4x4(a,b,c,d);var o:Out;o.world=(model*vec4(p,1.)).xyz;o.normal=normalize((model*vec4(normal,0.)).xyz);o.uv=uv;o.clip=camera.view_projection*vec4(o.world,1.);o.depth=o.clip.w;let place=round(d.xz*4.);o.age=vec2(iron_hash(place),iron_hash(place+vec2(37.,11.)));o.height=p.y;return o;}
@fragment fn fs_main(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let du=dpdx(i.uv);let dv=dpdy(i.uv);let plain=textureSampleGrad(base_picture,picture_sampler,i.uv,du,dv).rgb;let map=textureSampleGrad(normal_picture,picture_sampler,i.uv,du,dv).xyz*2.-vec3(1.);let n=tangent_normal(i.normal,dpdx(i.world),dpdy(i.world),du,dv,map,front);
 // Tyres and shoes polish what stands proud; rust, soil and grit keep to the hollows.
 let grate=i.uv.x<.5&&i.uv.y<.5;let proud=select(smoothstep(.065,.14,dot(plain,vec3(.3,.59,.11))),smoothstep(.012,.021,i.height),grate);let cell=fract(i.uv*2.)*2.-vec2(1.);let at=cell*8.+i.age*61.;
 let patchy=iron_noise(at*.55);let worn=proud*mix(.35,1.,i.age.x)*mix(.55,1.,patchy);
 let soil=(1.-proud)*smoothstep(.35,.8,iron_noise(at)*.6+patchy*.25+i.age.y*.35);let speck=iron_noise(at*9.);
 var colour=mix(plain,plain*vec3(1.3,.86,.6),smoothstep(.45,.85,iron_noise(at*.8+vec2(19.)))*(1.-worn)*i.age.y);
 colour=mix(colour,vec3(.062,.057,.05)*(.55+.9*speck),soil*.7);colour=mix(colour,vec3(.27,.268,.262),worn*.6);
 // The gap round the lid and the frame's foot lie in shade.
 let rim=select(length(cell),max(abs(cell.x),abs(cell.y)),grate);colour*=1.-.45*smoothstep(.94,1.,rim);
 // Same view-space geometric normal used by Three Standard roughness.
 let m=camera.view_projection;let right=normalize(vec3(m[0][0],m[1][0],m[2][0]));let up=normalize(vec3(m[0][1],m[1][1],m[2][1]));let geometry=normalize(i.normal);let vn=vec3(dot(right,geometry),dot(up,geometry),dot(normalize(cross(right,up)),geometry));let rough=material_roughness(mix(.86,.4,worn)-frame.eye_wet.w*mix(.42,.15,worn),dpdx(vn),dpdy(vn));
 let v=normalize(camera.eye.xyz-i.world);
 // Under the bars: the shaft, seen through to what has washed in and lies wet below.
 if(grate&&i.height<.0015){let down=i.world.xz-v.xz/max(v.y,.2)*.3;let sludge=iron_noise(down*34.)*.6+iron_noise(down*90.)*.4;let leaf=smoothstep(.72,.8,iron_noise(down*21.+i.age*40.));
  colour=mix(vec3(.0035,.0033,.003)*(.4+1.2*sludge),vec3(.022,.014,.006),leaf*.7)*(.35+.65*v.y);
  return source_apply_fog(vec4(colour*light.sky.xyz*.35,1.),i.depth);}
 let metallic=mix(.12,.8,worn);let dielectric=vec3(.04);let f0=mix(dielectric,colour,metallic);let diffuse=colour*(1.-metallic);let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,clamp(dot(n,v),0.,1.)),0.).rg;let ss=source_single_scatter(fab,dielectric,1.);let ms=source_multi_scatter(fab,dielectric,1.);let radiance=light.radiance.xyz*source_cloud(i.world)*source_sun_visibility(i.world,n);
 let result=source_direct_diffuse(n,v,light.sun.xyz,radiance,diffuse,dielectric,1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx_brdf(f0,rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms)+colour*source_lamp_light(i.world,n,false);
 return source_apply_fog(vec4(max(result,vec3(0.)),1.),i.depth);
}
