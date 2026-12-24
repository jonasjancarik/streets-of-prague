// Source furniture.ts/Models/Overview + webgpu/wear.ts. NativeSunHemi:
// actual shared sun/hemi/cloud/fog; no invented environment/probe/shadow light.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<storage,read> models:array<mat4x4<f32>>;
@group(1) @binding(1) var<uniform> options:vec4<f32>;
@group(2) @binding(0) var atlas:texture_2d<f32>;
@group(2) @binding(1) var atlas_sampler:sampler;
@group(2) @binding(2) var relief:texture_2d<f32>;
@group(2) @binding(3) var powder_coat:texture_2d<f32>;
@group(2) @binding(4) var scuffs:texture_2d<f32>;
@group(2) @binding(5) var finish_sampler:sampler;

fn furniture_detail(tex:texture_2d<f32>,p:vec3<f32>,dx:vec3<f32>,dy:vec3<f32>)->vec3<f32>{
 let a=abs(normalize(cross(dx,dy)));
 let b=a*a*a*a;
 let weights=b/(b.x+b.y+b.z);
 return 2.*(textureSampleGrad(tex,finish_sampler,p.zy,dx.zy,dy.zy).rgb*weights.x
     +textureSampleGrad(tex,finish_sampler,p.xz,dx.xz,dy.xz).rgb*weights.y
     +textureSampleGrad(tex,finish_sampler,p.xy,dx.xy,dy.xy).rgb*weights.z);
}
struct SharedLight{sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,control:vec4<f32>};
@group(3) @binding(0) var<uniform> light:SharedLight;
@group(3) @binding(1) var dfg:texture_2d<f32>;
@group(3) @binding(2) var dfg_sampler:sampler;
@group(3) @binding(3) var clouds:texture_2d<f32>;
@group(3) @binding(4) var cloud_sampler:sampler;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) uv:vec2<f32>,@location(4) local:vec3<f32>,@location(5) depth:f32,@location(6) @interpolate(flat) kind:f32};
fn vertex(p:vec3<f32>,n:vec3<f32>,c:vec3<f32>,uv:vec2<f32>,index:u32)->Out{var o:Out;let m=models[index];let w=vec4((m*vec4(p,1.)).xyz,1.);o.kind=m[0].w;o.world=w.xyz;o.clip=eye_clip(camera.view_projection,eye_offset(m,p,camera.eye.xyz),camera.eye.xyz);o.normal=(m*vec4(n,0.)).xyz;o.color=c;if(o.kind==39.){let paints=array<vec3<f32>,4>(vec3(0.66538730,0.23074005,0.16826940),vec3(0.74540421,0.46207700,0.15292615),vec3(0.24620133,0.42326767,0.37123768),vec3(0.28314874,0.46207700,0.55834039));o.color*=paints[u32(m[1].w)];}o.uv=uv;
 if((o.kind==17.||o.kind==43.)&&uv.y>.75){
    let face=select(0u,3u,uv.x>.4);
    let edition=(u32(m[1].w)+face)%6u;
    o.uv.x+=(f32(edition)-f32(face))*(168./1024.);
 }
 o.local=p;o.depth=o.clip.w;return o;}
@vertex fn vs_street(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) uv:vec2<f32>,@builtin(instance_index) index:u32)->Out{return vertex(p,n,c,uv,index);}
@vertex fn vs_overview(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@builtin(instance_index) index:u32)->Out{return vertex(p,n,c,vec2(0.),index);}
// Whole numbers only: cells far from the map's middle have to agree on the corners they share,
// and fractions of large numbers come out differently on either side of an edge.
fn wear_hash(p:vec2<f32>)->f32{let i=vec2<u32>(vec2<i32>(p));var h=(i.x*1597334677u)^(i.y*3812015801u);h=(h^(h>>15u))*2246822519u;h=(h^(h>>13u))*3266489917u;return f32((h^(h>>16u))>>8u)/16777216.;}
fn wear_noise(p:vec2<f32>)->f32{let i=floor(p);let t=fract(p);let u=t*t*(3.-2.*t);return mix(mix(wear_hash(i),wear_hash(i+vec2(1.,0.)),u.x),mix(wear_hash(i+vec2(0.,1.)),wear_hash(i+1.),u.x),u.y);}
fn worn(c0:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32,plastic:bool)->vec3<f32>{
 let foot=select(.45,.55,plastic);
 let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);let m=wear_noise(q*1.6+3.1)*.65+mix(.5,wear_noise(q*4.3+7.7),fine)*.35;var c=c0*(1.+select(.12,.1,plastic)*(m-.5)*2.);
 let s=wear_noise(vec2(along*9.,p.y*.7+along*.3));c=mix(c,vec3(.1,.095,.085),select(.35,.55,plastic)*.6*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(.5+m));
 let edge=(wear_noise(vec2(along*3.5,1.7))-.5)*foot*.6;let g=(1.-smoothstep(0.,foot,p.y-edge))*(1.-.7*smoothstep(.6,.95,n.y));c=mix(c,vec3(.15,.125,.09),g*select(.7,.8,plastic)*.85*(.7+.6*m));
 let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,wear_noise(p.xz*1.9+5.3),fine));return mix(c0,(mix(c,vec3(.27,.24,.195),d*select(.3,.35,plastic)*.5)),select(1.,0.,light.sun.w>.5));
}
fn ggx(rough:f32,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>)->vec3<f32>{let h=normalize(l+v);let nl=clamp(dot(n,l),0.,1.);let nv=clamp(dot(n,v),0.,1.);let nh=clamp(dot(n,h),0.,1.);let vh=clamp(dot(v,h),0.,1.);let a=rough*rough;let a2=a*a;let d=a2/(3.141592654*pow(1.-nh*nh*(1.-a2),2.));let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);return source_fresnel(vec3(.04),1.,vh)*(.5/max(gv+gl,1e-6))*d;}
fn view_normal(n:vec3<f32>)->vec3<f32>{let x=normalize(vec3(camera.view_projection[0][0],camera.view_projection[1][0],camera.view_projection[2][0]));let y=normalize(vec3(camera.view_projection[0][1],camera.view_projection[1][1],camera.view_projection[2][1]));return vec3(dot(x,n),dot(y,n),dot(normalize(cross(x,y)),n));}
@fragment fn fs_bin(i:Out)->@location(0) vec4<f32>{
 var n=normalize(i.normal);let v=normalize(camera.eye.xyz-i.world);let gn=normalize(view_normal(n));let derivatives=max(abs(dpdx(gn)),abs(dpdy(gn)));let gr=max(max(derivatives.x,derivatives.y),derivatives.z);
 let fine=1.-smoothstep(.04,.25,length(fwidth(i.local)));let across=cross(dpdx(i.world),dpdy(i.world));let size=length(across);let face_normal=select(normalize(camera.eye.xyz-i.world),across/size,size>1e-18);let wn=face_normal*select(1.,-1.,dot(face_normal,camera.eye.xyz-i.world)<0.);
 let k=i.kind;
 let board=k==43.||k==20.||k==21.||k==24.||k==25.;
 let ink=(k==16.||k==17.||k==43.||(k>=20.&&k<=30.))&&(options.y>.5||board);
 let glowing=ink&&(k==17.||k==43.||(k>=24.&&k<=28.)||k==30.);
 let uv=select(i.uv,i.uv*vec2(1.,.5),ink);
 let paint=textureSample(atlas,atlas_sampler,uv).rgb;
 let glow=textureSample(atlas,atlas_sampler,uv+vec2(0.,.5)).rgb*select(0.,.85*options.z,glowing);
 let plastic=(k>=7.&&k<=12.)||k==44.;
 let solid=options.y>.5 && !ink && (k<20.||k>=35.) && k!=2. && k<=44.;
 let dx=dpdx(i.local);let dy=dpdy(i.local);
 let wx=dpdx(i.world);let wy=dpdy(i.world);
 let ux=dpdx(uv);let uy=dpdy(uv);
 var c=i.color;
 if(solid){
    if(all(abs(uv-vec2(.9189,.1299))<=vec2(.004))){
       if(plastic){
          c*=furniture_detail(scuffs,i.local/.9,dx/.9,dy/.9);
       }else{
          c*=mix(vec3(1.),furniture_detail(powder_coat,i.local/.8,dx/.8,dy/.8),.85);
       }
    }
    if(!plastic){
       let map_n=textureSampleGrad(relief,atlas_sampler,uv,ux,uy).xyz*2.-1.;
       let a=cross(wy,n);let b=cross(n,wx);
       let t=a*ux.x+b*uy.x;let bit=a*ux.y+b*uy.y;
       let d=max(dot(t,t),dot(bit,bit));
       if(d>0.){n=normalize((t*map_n.x+bit*map_n.y)*inverseSqrt(d)+n*map_n.z);}
    }
 }
 if(options.y>.5||board){
    c*=paint;
    // Rubbish is below the knee. The full-height furniture grime would
    // turn the whole bag brown and obscure the printing on paper.
    if(k>=44.){
       if(k<=45.){c*=mix(.38,1.,smoothstep(0.,.10,i.local.y));}
    }else if(solid){c=mix(c,worn(c,i.local,wn,fine,plastic),options.x);}
 }
 let base_rough=select(select(select(.92,select(select(.86,.58,plastic),.96,k==2.),options.y>.5),.8,ink||(k==31.&&options.y>.5)),.48,glowing);
 // Enamel plates, the snuffer and the drinking bowl share a satin finish.
 let rough=min(max(select(base_rough,.39,k==49.||k==50.||k==51.||k==55.),.045)+gr,1.);let nv=clamp(dot(n,v),0.,1.);let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,nv),0.).rg;
 let cloud=base_cloud_lit(textureSampleLevel(clouds,cloud_sampler,base_cloud_uv(i.world.xz,light.cloud.xy,light.cloud.w),0.).r,light.cloud.z);let radiance=light.radiance.xyz*cloud*source_sun_visibility(i.world,n);
 let f0=vec3(.04);let color=source_direct_diffuse(n,v,light.sun.xyz,radiance,c,f0,1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx(rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),c,source_single_scatter(fab,f0,1.),source_multi_scatter(fab,f0,1.));
 let lamplit=c*source_lamp_light(i.world,n,false);
 return bins_fog(vec4(color+lamplit+glow,1.),i.depth);
}
