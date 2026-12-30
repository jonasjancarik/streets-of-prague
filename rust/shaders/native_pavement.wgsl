// Actual Source webgpu/mosaic.ts pavementStones/layout/pavementNormal, pattern16.
@group(1) @binding(5) var pavement_far:texture_2d<f32>;
@group(1) @binding(6) var pavement_relief:texture_2d<f32>;
@group(1) @binding(7) var pavement_far_sampler:sampler;
fn pavement_layout(p:vec2<f32>,s:vec4<f32>)->f32{let pick=road_hash(floor(p/44.+vec2(.37,.71))+vec2(9.1));return select(select(s.b,s.g,pick<.78),s.r,pick<.45);}
// Cubes split by hand, four to seven centimetres long in rows of about six: how much
// of this pixel is joint, how near the broken edge, the way out, the cube's own
// numbers, the middle of its place, which gives it one colour, and how much of the
// pixel it fills.
struct Cube{joint:f32,shoulder:f32,out:vec2<f32>,at:vec2<f32>,own:vec3<f32>,middle:vec2<f32>,whole:f32};
fn pavement_cube(q:vec2<f32>,foot:mat2x2<f32>)->Cube{
 let row=floor(q.y/.06);let x=q.x/.06;let k=floor(x);
 let cut=vec3(k,k+1.,k+2.)+(vec3(grime_grain(vec2(k,row)),grime_grain(vec2(k+1.,row)),grime_grain(vec2(k+2.,row)))-vec3(.5))*.42;
 var n=k;var a=cut.x;var b=cut.y;
 if(x<cut.x){n=k-1.;b=cut.x;a=n+(grime_grain(vec2(n,row))-.5)*.42;}else if(x>=cut.y){n=k+1.;a=cut.y;b=cut.z;}
 let own=grime_hash(vec2(n,row)+vec2(5.,17.));let turn=(own.x-.5)*.13;
 let middle=vec2((a+b)*.5,row+.5)*.06;
 var at=q-middle;at=vec2(at.x-at.y*turn,at.y+at.x*turn);
 var w=at;if(asphalt_frame.control.w>.5){w+=(vec2(road_noise(q*53.),road_noise(q*53.+vec2(19.)))-vec2(.5))*.0058;}
 let half_=vec2((b-a)*.03,.03)-vec2(.0016)-vec2(.0034)*fract(own.yz*vec2(13.7,9.1))*vec2(1.,.8);let r=.008;
 let e=abs(w)-half_+vec2(r);let m=max(e,vec2(0.));let far=length(m);let inside=r-far-min(max(e.x,e.y),0.);
 let out=select(select(vec2(0.,1.),vec2(1.,0.),e.x>e.y),m/max(far,.0001),far>0.)*sign(w);
 // Filtered by the pixel's width across this very joint, as the setts are: at walking
 // height the joints along the view stay sharp for much longer than those across it.
 let across=max(abs(dot(foot[0],out))+abs(dot(foot[1],out)),.0012);
 let blur=max(smoothstep(.02,.08,across),smoothstep(.016,.032,min(length(foot[0]),length(foot[1]))));
 let sandy=max(.0066,-2.*inside);let filled=clamp((min(inside+across*.5,0.)-max(inside-across*.5,-sandy))/across,0.,1.);
 let whole=smoothstep(-.002,max(across*.5,.002),inside)*(1.-blur*.7);
 // Now and then one is out and the bed shows.
 let gone=step(.996,own.z);
 return Cube(mix(max(gone*whole,filled),.16,blur),mix(1.-smoothstep(.0005-across*.5,.009+across*.5,inside),.3,blur),out*(1.-smoothstep(.004,.03,across)),at*(1.-blur),own,middle,whole);
}
// Reuse the car paint's finite, shadow-tested lamp heads on the tiny
// polished faces within each stone. Fade to the original broad lobe
// when a pixel covers several grains. Pools still use the level mirror.
fn mosaic_shimmer(world:vec3<f32>,n:vec3<f32>,jitter:vec2<f32>,resolved:f32,base:vec3<f32>,shine:f32)->vec3<f32>{
 if resolved<=.001 || shine<=.001 || lamp_frame.control.y<=.005 {return base;}
 let view=normalize(asphalt_frame.eye.xyz-world);
 let facet=normalize(mix(vec3(0.,1.,0.),n,.70)+vec3(jitter.x,0.,jitter.y));
 // If the pixel only resolves part of a stone, integrate a wider
 // reflection. Use a typical 10 m lamp distance for the solid angle.
 let spread=.064+.038*(1.-resolved);
 let relative=.082/(spread+.018);
 let sharp=probe_lamps(reflect(-view,facet),world,spread)*shine;
 // Concentrate the same light in a smaller angle. The projected lobe
 // widens at grazing angles, so it needs less peak intensity there.
 let gain=(3.+6.*clamp(view.y,0.,1.))*relative*relative;
 return mix(base,sharp*gain,.82*resolved*smoothstep(.35,.8,n.y));
}
fn pavement_surface(input:Output,n0:vec3<f32>,dig:bool)->vec4<f32>{
 let p=vec2(input.world.x,-input.world.z);let pixel=length(fwidth(p));let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
 let axes=vec2(cos(input.lay),-sin(input.lay));let q0=vec2(p.x*axes.x-p.y*axes.y,p.x*axes.y+p.y*axes.x);
 // Rows are laid by eye and wander a little.
 let q=q0+(vec2(road_noise(q0*1.7),road_noise(q0*1.7+vec2(23.)))-vec2(.5))*.034+(vec2(road_noise(q0*7.1),road_noise(q0*7.1+vec2(31.)))-vec2(.5))*.012;
 let foot=mat2x2<f32>(dpdx(q),dpdy(q));let cube=pavement_cube(q,foot);
 var factor=vec3(1.);
 if(asphalt_frame.control.y>.5){let whole=mix(cube.middle,q,smoothstep(.02,.05,pixel));let sample=textureSampleGrad(asphalt_scan,asphalt_sampler,whole/1.92,dpdx(q)/1.92,dpdy(q)/1.92);let warm=(cube.own.y-.5)*.5;factor=(vec3(.23,.025,-.19)*warm+vec3(1.))*(pavement_layout(q,sample)*1.6);}
 else{factor=vec3(pavement_layout(q,textureSample(pavement_far,pavement_far_sampler,q/2.))*1.25);}
 let mend=mosaic_repair(q);
 if(mend.x>.5&&asphalt_frame.control.y>.5){
  let plain=textureSampleLevel(asphalt_scan,asphalt_sampler,q/1.92,0.).r;
  factor=mix(vec3(.98,.99,1.02),vec3(1.05,1.,.93),mend.y)*(.86+.3*mend.y)*vec3(mix(.92,plain*1.6,.5*dg));
 }
 // Straight double borders on a subset of the 44 m stretches.
 if(road_hash(floor(q/44.+vec2(.37,.71))+vec2(9.1))>.80){
  let cell=fract(q/1.92);
  let edge=min(cell,vec2(1.)-cell)*1.92;
  let d=min(edge.x,edge.y);
  let aa=clamp(pixel*.45,.003,.055);
  let band=1.-smoothstep(.06-aa,.06+aa,d)+1.-smoothstep(.03-aa,.03+aa,abs(d-.15));
  let stone=dot(factor,vec3(.25,.55,.2));
  factor=vec3(.88+.27*(stone-.8))*mix(.69,1.-.56*band,dg);
 }
 // Pale marble, and blue-grey stones where the pattern is dark.
 let dark=1.-smoothstep(.62,.9,dot(factor,vec3(.25,.55,.2)));
 let stones=mix(vec3(.625,.58,.505)*factor,mix(vec3(.2,.21,.23),vec3(.625,.58,.505)*factor,.45),dark*(1.-step(.5,mend.x)));
 var c=stones*(road_fbm(q*.25)*.1+.95);
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg);}
 let street=street_at(p);
 // Every cube is cut from another piece of marble and set by hand.
 let one=length(foot[0]);let two=length(foot[1]);
 // A long footprint crosses rows even if its narrow side still fits a cube.
 // Keep the larger mosaic pattern, but average out individual face tilts.
 let fine=(1.-smoothstep(.015,.05,min(one,two)))*(1.-smoothstep(.022,.082,max(one,two)))*asphalt_frame.control.y;
 let close=(1.-smoothstep(.0015,.008,pixel))*asphalt_frame.control.y;
 let joint=cube.joint*fine;
 if(mend.x<1.5){
  let own=cube.own;let vein=road_noise(q*47.+own.xy*31.);let grain=road_noise(vec2(q.x*.8-q.y*.6,q.x*.6+q.y*.8)*211.);
  let stone=mix(vec3(.99,.995,.99),mix(vec3(1.05,1.,.93),vec3(.93,.99,1.05),own.y)*(.88+.26*own.x-.16*step(.94,own.z)),cube.whole)*mix(1.,.74,cube.shoulder)*(1.+((vein-.5)*.24+(grain-.5)*.16)*close);
  let sand=vec3(.2,.174,.135)*(1.+.6*(grain-.5)*close)*mix(1.,.7,cube.shoulder*(1.-cube.joint));
  // One in a hundred was replaced with whatever stone was at hand.
  let other=mix(c,vec3(.36,.31,.265)*(.75+.5*own.x),step(.985,own.y)*cube.whole);
  c=mix(c*.9,mix(other*stone,sand,cube.joint),fine);
 }
 if(mend.x>1.5){c=worn_asphalt(vec3(.13,.13,.132)*(.8+.4*road_noise(p*31.)),p,Street(9.,0.,9.,0.,0.,9.),pixel).colour*(1.-.45*(1.-smoothstep(.02,.05,mend.z)));}
 c=worn_pavement(c,p,street,joint,pixel);
 c*=source_ground_relief(p);
 let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c=wet_ground(c,p,street,wet,ground_soak(wet,1.-joint,fine),.58,joint*.03-.03,pixel);
 // Sloping joints scatter light, polished faces carry the reflection.
 let face=1.-max(joint,cube.shoulder*.7);
 let polish=cube.own.z;
 let gloss=mix(1.,.32+face*(.52+1.12*polish),dr*fine);
 shine=(wet_pool*.4+gloss*.1)*wet;wet_film*=gloss;}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*(.15+.85*w.z)*1.15);var snow=vec3(.78,.8,.84)*(road_noise(p*4.)*.06+.94);snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);c=mix(c,snow,cover);shine*=1.-cover;wet_covered(cover);}
 var rough=mix(.72,mix(.48+.2*cube.own.z+.25*cube.shoulder,.96,joint),fine);if(wet>.01){rough=mix(rough,.26+.3*joint,ground_soak(wet,1.-joint,fine));}
 var jitter=vec2(0.);
 var resolved=0.;
 var n=n0;if(asphalt_frame.control.y>.5&&mend.x<1.5){
  var noise=vec2(0.);
  if pixel<.023 {
   noise=vec2(road_noise(q*61.),road_noise(q*61.+vec2(9.)))-vec2(.5);
  }
  let bump=noise*close;
  if wet_mosaic && shine>.001 && lamp_frame.control.y>.005 && wet_pool<.99 {
   // A footprint can span several grains along the sightline and still
   // resolve one face across it. Filter the grain and the 6 cm stone
   // separately. Anchor both bands to the pavement as the camera moves.
   let grains=1.-smoothstep(.004,.023,pixel);
   let stones=(1.-smoothstep(.012,.036,min(one,two)))*(1.-smoothstep(.023,.078,max(one,two)));
   resolved=fine*mix(.82*stones,1.,grains);
   var grain=noise*(.66*grains);
   if grains<1. && resolved>.001 {
    let stone=vec2(road_noise(q*16.),road_noise(q*16.+vec2(33.)))-vec2(.5);
    grain+=stone*(.54*(1.-grains));
   }
   if pixel<.009 {
    let extra=vec2(road_noise(q*123.),road_noise(q*123.+vec2(27.)))-vec2(.5);
    grain+=extra*(.42*(1.-smoothstep(.002,.009,pixel)));
   }
   jitter=vec2(grain.x*axes.x+grain.y*axes.y,grain.y*axes.x-grain.x*axes.y);
  }
  let v=(((cube.own.zx-vec2(.5))*.13-cube.out*cube.shoulder*cube.shoulder*.9-cube.at*.9)*(1.-cube.joint)+bump*mix(.16,.5,cube.joint))*fine;
  n=ground_tilt(n,vec2(v.x*axes.x+v.y*axes.y,v.y*axes.x-v.x*axes.y));
 }
 c=source_dig_colour(c,input.world,dig);
 let film=shine*(1.-wet_pool);
 let wide=road_lamp_glints(input.world,n,film,.018);
 var light=wide;
 var coat=n;
 if wet_mosaic {
  if !wet_lamp_list() { light=mosaic_shimmer(input.world,n,jitter,resolved,wide,film); }
  // The thin film reflects windows and traffic off the same facets.
  // Leave the diffuse normal, exposed stone and deeper water alone.
  if resolved>.001 && wet_film>.001 {
   let scale=.58*resolved*(1.-wet_pool)*smoothstep(.35,.8,n.y);
   coat=normalize(n+vec3(jitter.x,0.,jitter.y)*scale);
  }
 }
 let lit=wet_light(ground_finish(c,n,n0,input.world,rough,shine)+light,coat,input.world);
 return source_apply_fog(vec4(max(lit,vec3(0.)),1.),input.view_depth);
}
@fragment fn fs_pavement(input:Output)->@location(0) vec4<f32>{return pavement_surface(input,normalize(input.normal),true);}
@fragment fn fs_pavement_double(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return pavement_surface(input,normalize(select(-input.normal,input.normal,front)),true);}
