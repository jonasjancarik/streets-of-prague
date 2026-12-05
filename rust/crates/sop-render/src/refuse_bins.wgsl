// Actual Source refuse.ts240L moving bins: one32-row stream, local worn plastic.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct BinPose{model:mat4x4<f32>,colour:vec4<f32>};
@group(1) @binding(0) var<storage,read> poses:array<BinPose>;
@group(1) @binding(1) var<uniform> options:vec4<f32>;
struct SharedLight{sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,control:vec4<f32>};
@group(3) @binding(0) var<uniform> light:SharedLight;
@group(3) @binding(1) var dfg:texture_2d<f32>;
@group(3) @binding(2) var dfg_sampler:sampler;
@group(3) @binding(3) var clouds:texture_2d<f32>;
@group(3) @binding(4) var cloud_sampler:sampler;
struct Out{@builtin(position)clip:vec4<f32>,@location(0)world:vec3<f32>,@location(1)normal:vec3<f32>,@location(2)colour:vec3<f32>,@location(3)local:vec3<f32>,@location(4)local_n:vec3<f32>,@location(5)depth:f32};
@vertex fn vs_refuse_bin(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@builtin(instance_index)i:u32)->Out{
 let row=poses[i];let world=row.model*vec4(p,1.);var o:Out;o.clip=camera.view_projection*world;o.world=world.xyz;o.normal=(row.model*vec4(n,0.)).xyz;o.colour=c*row.colour.rgb;o.local=p;o.local_n=n;o.depth=o.clip.w;return o;
}
fn wear_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}

fn wear_noise(p:vec2<f32>)->f32{let i=floor(p);let t=fract(p);let u=t*t*(3.-2.*t);return mix(mix(wear_hash(i),wear_hash(i+vec2(1.,0.)),u.x),mix(wear_hash(i+vec2(0.,1.)),wear_hash(i+1.),u.x),u.y);}

fn worn(c0:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32)->vec3<f32>{

 let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);let m=wear_noise(q*1.6+3.1)*.65+mix(.5,wear_noise(q*4.3+7.7),fine)*.35;var c=c0*(1.+.1*(m-.5)*2.);

 let s=wear_noise(vec2(along*9.,p.y*.7+along*.3));c=mix(c,vec3(.1,.095,.085),.2*.6*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(.5+m));

 let edge=(wear_noise(vec2(along*3.5,1.7))-.5)*.35*.6;let g=(1.-smoothstep(0.,.35,p.y-edge))*(1.-.7*smoothstep(.6,.95,n.y));c=mix(c,vec3(.15,.125,.09),g*.5*.85*(.7+.6*m));

 let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,wear_noise(p.xz*1.9+5.3),fine));return mix(c0,(mix(c,vec3(.27,.24,.195),d*.3*.5)),select(1.,0.,light.sun.w>.5));

}

fn ggx(rough:f32,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>)->vec3<f32>{let h=normalize(l+v);let nl=clamp(dot(n,l),0.,1.);let nv=clamp(dot(n,v),0.,1.);let nh=clamp(dot(n,h),0.,1.);let vh=clamp(dot(v,h),0.,1.);let a=rough*rough;let a2=a*a;let d=a2/(3.141592654*pow(1.-nh*nh*(1.-a2),2.));let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);return source_fresnel(vec3(.04),1.,vh)*(.5/max(gv+gl,1e-6))*d;}

fn view_normal(n:vec3<f32>)->vec3<f32>{let x=normalize(vec3(camera.view_projection[0][0],camera.view_projection[1][0],camera.view_projection[2][0]));let y=normalize(vec3(camera.view_projection[0][1],camera.view_projection[1][1],camera.view_projection[2][1]));return vec3(dot(x,n),dot(y,n),dot(normalize(cross(x,y)),n));}

@fragment fn fs_refuse_bin(i:Out)->@location(0) vec4<f32>{

 let n=normalize(i.normal);let v=normalize(camera.eye.xyz-i.world);let gn=normalize(view_normal(n));let derivatives=max(abs(dpdx(gn)),abs(dpdy(gn)));let gr=max(max(derivatives.x,derivatives.y),derivatives.z);

 let fine=1.-smoothstep(.04,.25,length(fwidth(i.local)));let wn=normalize(i.local_n);
 var c=i.colour;if(options.y>.5){c=mix(c,worn(c,i.local,wn,fine),options.x);}
 let rough=min(max(.85,.045)+gr,1.);let nv=clamp(dot(n,v),0.,1.);let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,nv),0.).rg;

 let cloud=base_cloud_lit(textureSampleLevel(clouds,cloud_sampler,base_cloud_uv(i.world.xz,light.cloud.xy,light.cloud.w),0.).r,light.cloud.z);let radiance=light.radiance.xyz*cloud*source_sun_visibility(i.world,n);

 let f0=vec3(.04);let color=source_direct_diffuse(n,v,light.sun.xyz,radiance,c,f0,1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx(rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),c,source_single_scatter(fab,f0,1.),source_multi_scatter(fab,f0,1.));

 return bins_fog(vec4(color,1.),i.depth);

}
