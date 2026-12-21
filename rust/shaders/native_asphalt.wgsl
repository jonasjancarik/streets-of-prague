// Actual Source webgpu.ts pAsphalt/GRIT/weathered; opaque Lambert, no fabricated PBR.
struct AsphaltFrame {weather:vec4<f32>,eye:vec4<f32>,control:vec4<f32>};
@group(1) @binding(0) var<uniform> asphalt_frame:AsphaltFrame;
@group(1) @binding(1) var asphalt_scan:texture_2d<f32>;
@group(1) @binding(2) var asphalt_grit:texture_2d<f32>;
@group(1) @binding(3) var asphalt_sampler:sampler;
@group(1) @binding(4) var asphalt_noise_sampler:sampler;
fn road_noise(p:vec2<f32>)->f32{let i=floor(p);let f=fract(p);return textureSampleLevel(source_noise,asphalt_noise_sampler,((i-256.*floor(i/256.))+f*f*(f*(-2.)+vec2(3.))+vec2(.5))/256.,0.).r;}
fn road_fbm2(p:vec2<f32>)->f32{return (road_noise(p)*2.+road_noise(p*2.03+vec2(11.7)))/3.;}
fn road_fbm(p:vec2<f32>)->f32{var s=0.;var a=.5;var q=p;for(var i=0;i<4;i++){s+=road_noise(q)*a;q=q*2.03+vec2(11.7);a*=.5;}return s;}
fn source_dig_colour(c:vec3<f32>,world:vec3<f32>,enabled:bool)->vec3<f32>{let d=source_dig();if(enabled&&d.z>0.&&distance(world.xz,d.xy)<d.z){return vec3(.23,.19,.15)*(.8+.4*road_fbm(vec2(world.x,-world.z)*.7));}return c;}
fn road_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn road_ripples(p0:vec2<f32>,time:f32)->f32{let p=p0*2.5;let i=floor(p);let f=fract(p);let t=fract(time*1.1+road_hash(i));let c=vec2(road_hash(i+vec2(1.7)),road_hash(i+vec2(4.3)))*.6+vec2(.2);return (1.-t)*(1.-smoothstep(0.,.07,abs(length(f-c)-t*.45)));}
// Nearby lamp heads are already selected for the street shadow maps. Use their
// reflected direction to place highlights between the viewer and each lamp.
fn road_lamp_glints(world:vec3<f32>,normal:vec3<f32>,shine:f32,rough:f32)->vec3<f32>{
 if(shine<=.001 || lamp_frame.control.y<=.005 || asphalt_frame.control.y<.5){return vec3(0.);}
 let eye=asphalt_frame.eye.xyz-world;
 let view=eye/max(length(eye),.001);
 let n=normalize(mix(vec3(0.,1.,0.),normal,.46));
 var glints=vec3(0.);
 for(var i=0u;i<3u;i++){
  let lamp=lamp_frame.close[i];
  if(lamp.dir.w<=0.){continue;}
  let ray=lamp.head.xyz-world;
  if(ray.y<=0.){continue;}
  let half_dir=normalize(view+normalize(ray));
  let slope=1.-clamp(dot(n,half_dir),0.,1.);
  let lobe=rough/(rough+slope);
  let falloff=1./(1.+dot(ray,ray)*.006);
  glints+=lamp.colour.rgb*(lamp.dir.w*falloff*lobe*lobe);
 }
 return glints*(lamp_frame.control.y*shine*9.*smoothstep(.2,.8,normal.y));
}
// Crushed stone in bitumen, angular chips of about a centimetre packed close: how
// far inside its chip a point is, the chip's own numbers and the way out.
struct Chip{inside:f32,own:vec3<f32>,out:vec2<f32>};
fn asphalt_chip(p:vec2<f32>)->Chip{
 let q=mat2x2<f32>(.83,.56,-.56,.83)*p*104.;let i=floor(q);let f=fract(q);
 var a=8.;var b=8.;var ra=vec2(0.);var rb=vec2(0.);var own=vec3(0.);
 for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
  let g=vec2(f32(x),f32(y));let h=grime_hash(i+g);let r=g+h.xy*.9+vec2(.05)-f;let d=dot(r,r);
  if(d<a){b=a;rb=ra;a=d;ra=r;own=h;}else if(d<b){b=d;rb=r;}
 }}
 // Sizes are mixed, and binder and sand fill what is left between.
 let apart=rb-ra;let far=max(length(apart),.001);let mix_=fract(own*vec3(31.7,47.1,17.3));
 return Chip((b-a)*.5/far-.26*fract(own.x*77.3)*fract(own.y*61.9),mix_,apart/far);
}
fn road_surface(input:Output,n0:vec3<f32>,sheltered:bool,dig:bool)->vec4<f32>{
 let p=vec2(input.world.x,-input.world.z);let pixel=length(fwidth(p));
 let d=1.-smoothstep(.012,.042,pixel);let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
 var c=input.color*vec3(.99,1.,.97)*(road_fbm2(p*.3)*.18+.9);
 c*=mix(1.,.9,smoothstep(.62,.66,road_fbm2(p*.07+vec2(3.))));
 let scan=textureSample(asphalt_scan,asphalt_sampler,p/4.);
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;
 // Close up the same stones again, turned and finer, so the grain stays sharp
 // and the four metres of the scan do not repeat.
 var grain=scan.rgb;let close=(1.-smoothstep(.0025,.009,pixel))*asphalt_frame.control.y;
 if(close>0.){
  let m=mat2x2<f32>(.61,.79,-.79,.61);let g=textureSampleGrad(asphalt_scan,asphalt_sampler,m*p/1.31,m*dpdx(p)/1.31,m*dpdy(p)/1.31).rgb;
  let back=transpose(m)*(g.gb-vec2(.5));grain=mix(grain,vec3(grain.r*.5+g.r*.5+(g.r-.5)*.35,(grain.gb-vec2(.5))*.7+back*1.1+vec2(.5)),close);
 }
 var stones=vec2(0.);var shown=0.;
 if(asphalt_frame.control.y>.5&&pixel<.012){
  // Traffic wears the binder off the top of the stones; a new mend still has it.
  let bare=select(select(.62,.3,road_mend.z>1.5),.78,road_mend.z<.5)*(.35+.55*road_noise(p*.7+vec2(13.))+.45*road_noise(p*5.3));
  let k=1.-smoothstep(.0008,.0115,pixel);let chip=asphalt_chip(p);let own=chip.own;
  // Some chips still lie under binder, and some have been torn out.
  let open=smoothstep(own.z-.12,own.z+.12,bare*.8);let lost=step(.965,own.y)*k;
  let top=smoothstep(.05,.14+pixel*30.,chip.inside)*open;shown=top*k*(1.-lost);
  let tone=.95+(own.x-.5)*.3+.55*smoothstep(.93,1.,own.x)-.22*(1.-smoothstep(0.,.1,own.x));
  c*=mix(vec3(1.),mix(vec3(.86),tone*mix(vec3(1.05,1.,.95),vec3(.98,1.,1.02),own.y)*1.14,top),k);
  c*=1.-lost*.5;
  stones=((own.yx-vec2(.5))*.4-chip.out*(1.-smoothstep(.04,.2,chip.inside))*.6)*k*mix(.3,1.,open)*(1.-2.*lost);
 }
 if(asphalt_frame.control.y>.5){c*=1.+(grain.r-.5)*1.48;}else{
  if(d>0.){c+=vec3((road_noise(p*16.)-.5)*.07*d);}
 }
 let street=street_at(p);
 let worn=worn_asphalt(c,p,street,pixel);c=worn.colour;
 if(asphalt_frame.control.y<.5&&asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg);}
 // Source groundColor: the tile's hill shading x broad (ground_relief), or the broad alone.
 c*=source_ground_relief(p);
 let w=select(asphalt_frame.weather,vec4(0.),sheltered);var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 var smoothed=worn.smooth_*.6;var rough=worn.rough-(.1*smoothstep(.52,.8,grain.r)*close+.2*shown)*(1.-worn.smooth_);if(wet>.01){c*=mix(1.,.6,ground_soak(wet,scan.r,dg*asphalt_frame.control.y));let puddle=street_puddle(p,street,wet);var gloss=1.;if(asphalt_frame.control.y>.5){gloss=mix(scan.r*.9+.55,1.32+(scan.r-.5)*.45,wet*dg);}shine=(puddle*.4+(gloss+worn.shine*3.)*.1)*wet;rough=mix(rough,mix(.5,.12,puddle),ground_soak(wet,scan.r,dg));smoothed=max(smoothed,puddle);c*=1.-puddle*.35;if(w.w>.01&&dr*puddle>0.){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*dr*puddle;}}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*w.z*1.15);var snow=vec3(.78,.8,.84)*(road_noise(p*4.)*.06+.94);snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);c=mix(c,snow,cover);shine*=1.-cover;}
 var n=n0;if(asphalt_frame.control.y>.5){let xy=(grain.gb-vec2(.5))*.95*(1.-asphalt_frame.weather.x*.5)*(1.-smoothed);n=ground_tilt(normalize(n+vec3(xy.x,0.,-xy.y)*abs(n.y)),worn.slope*(1.-smoothed*.6)+stones*(1.-smoothed));}
 c=source_dig_colour(c,input.world,dig);
 var lit=ground_finish(c,n,input.world,rough,shine)+road_lamp_glints(input.world,n,shine,.009);
 // Source mirrorOf: the sky, under the wet-street mirror where drawn (source_mirror).
 let slant=1.-max(normalize(asphalt_frame.eye.xyz-input.world).y,0.);let s2=slant*slant;
 lit+=source_wet_mirror(input.world,shine)*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);
 return source_apply_fog(vec4(max(lit,vec3(0.)),1.),input.view_depth);
}
@fragment fn fs_asphalt(input:Output)->@location(0) vec4<f32>{return road_surface(input,normalize(input.normal),false,true);}
@fragment fn fs_asphalt_double(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return road_surface(input,normalize(select(-input.normal,input.normal,front)),false,true);}

@fragment fn fs_asphalt_sheltered(input:Output)->@location(0) vec4<f32>{return road_surface(input,normalize(input.normal),true,false);}
@fragment fn fs_asphalt_sheltered_double(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return road_surface(input,normalize(select(-input.normal,input.normal,front)),true,false);}
