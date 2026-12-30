// Rain on the ground. Wet stone is dark and a little richer in colour; over it lies a thin
// film that shines at a low angle, and in the low places standing water that mirrors the
// sky and the houses. `wet_ground` colours a surface and leaves the water here for
// `wet_light`, which lays the mirror over the finished light. Dry ground passes through.
var<private> wet_pool:f32;
var<private> wet_film:f32;
var<private> wet_lean:vec2<f32>;
var<private> wet_splash:f32;
// How far the single stones can be told apart: there each has a shine of its own.
var<private> wet_near:f32;
var<private> wet_pixel:f32;
// How low the ground lies, on a scale of its own: at nought the water of a long rain stands.
fn wet_depth(p:vec2<f32>,s:Street,low:f32,pixel:f32)->f32{
 let gutter=s.road*(1.-smoothstep(.05,.7,s.kerb))*.14;
 let rut=(1.-smoothstep(.08,.42,abs(s.lane-.85)))*.05;
 let fine=(road_noise(p*3.7+vec2(3.))-.5)*.05*(1.-smoothstep(.1,.4,pixel));
 return road_fbm2(p*.3+vec2(31.))*.72+road_fbm2(p*.04+vec2(7.))*.32+(road_noise(p*1.13+vec2(19.))-.5)*.13+fine+gutter+rut+low-.675;
}
// Drops on standing water: rings a hand wide at most, gone within half a second.
// The slope they give the water, and the splash in the middle.
fn wet_rings(p:vec2<f32>,cell:f32,time:f32,share:f32)->vec3<f32>{
 let q=p/cell;let i=floor(q);let beat=time*1.9+road_hash(i-4096.*floor(i/4096.));
 let h=grime_hash(i+floor(beat)*vec2(7.,13.));if(h.z>share){return vec3(0.);}
 let age=fract(beat);let off=(q-i-vec2(.5)-(h.xy-vec2(.5))*(1.-.13/cell))*cell;let d=length(off);
 let x=(d-.006-.052*age)/(.0028+.0035*age);let wave=x*exp(-x*x)*(1.-age)*(1.-age);
 return vec3(off/max(d,.0005)*wave,(1.-smoothstep(.002,.006,d))*(1.-smoothstep(.0,.16,age)));
}
// `keep` is how bright the soaked stone stays, `soak` how wet this grain of it is, `low`
// lifts the water where the surface has a hollow of its own.
fn wet_ground(c:vec3<f32>,p:vec2<f32>,s:Street,wet:f32,soak:f32,keep:f32,low:f32,pixel:f32)->vec3<f32>{
 wet_pixel=pixel;
 // Drying, the high ground and the tops of the stones go pale first, hollows and joints last.
 let lie=wet_depth(p,s,low,pixel);let depth=lie-.375*(1.-smoothstep(.2,.95,wet));
 let damp=smoothstep(-.16,0.,depth);let wide=.022+min(pixel,.2)*.4;
 let soaked=smoothstep(0.,.35,wet*1.25-.15+lie*(2.-1.2*wet)+(soak-wet)*.8);
 wet_pool=smoothstep(0.,wide,depth);wet_film=soaked*soaked*(1.-wet_pool);wet_lean=vec2(0.);wet_splash=0.;wet_near=1.-smoothstep(.0025,.012,pixel);
 let rain=asphalt_frame.weather.w;let seen=1.-smoothstep(.003,.011,pixel);
 if(rain*seen*asphalt_frame.control.w>.01){
  let time=asphalt_frame.control.x;
  let a=wet_rings(p,.17,time,rain*.85);let b=wet_rings(vec2(p.x*.8-p.y*.6,p.x*.6+p.y*.8)+vec2(.31,.77),.23,time+.37,rain*.85);
  wet_lean=(a.xy+vec2(b.x*.8+b.y*.6,b.y*.8-b.x*.6))*.9*seen*wet_pool;wet_splash=(a.z+b.z)*seen*(.35+.65*wet_pool);
 }
 let dark=c*mix(1.,keep,soaked);let grey=dot(dark,vec3(.3,.59,.11));
 return max(mix(vec3(grey),dark,1.+.22*soaked),vec3(0.))*(1.-.16*damp)*(1.-.24*wet_pool);
}
// Snow lies over the water.
fn wet_covered(cover:f32){wet_pool*=1.-cover;wet_film*=1.-cover;wet_splash*=1.-cover;}
// The houses in the way of a ray that leaves the ground towards `h`, climbing `up` a metre.
fn wet_house(p:vec2<f32>,h:vec2<f32>,up:f32,far:f32,soft:f32)->f32{return (1.-smoothstep(.02,soft,ground_cue(p+h*far).g))*(1.-smoothstep(9.,21.,up*far));}
fn wet_light(lit:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 let water=wet_pool+wet_film;if(water<=.002){return lit;}
 let to=asphalt_frame.eye.xyz-world;let v=to/max(length(to),.01);
 // Water lies level; the film follows the stones a little.
 let up=normalize(mix(mix(vec3(0.,1.,0.),n,mix(.3,.7,wet_near)*smoothstep(.18,.4,n.y)),vec3(-wet_lean.x,1.,wet_lean.y),wet_pool));
 let e=1.-clamp(dot(up,v),0.,1.);let e2=e*e;let share=(.02+.98*e2*e2*e)*(wet_pool+wet_film*mix(.32,.85,wet_near));
 let highlights=wet_highlights(world,n,v);
 if(share<.004){return lit+highlights+source_atmosphere.horizon.rgb*wet_splash*.32;}
 var r=reflect(-v,up);r.y=abs(r.y)+.1*(1.-wet_pool);r=normalize(r);
 var seen=mix(source_atmosphere.horizon.rgb,source_atmosphere.zenith.rgb,smoothstep(0.,.58,r.y)*.57);
 let image=source_wet_image(world,wet_lean,1.-wet_pool,n);
 if(image.a>=0.){seen=seen*(1.-image.a)+image.rgb;}else{
  // No picture of the street is drawn: the houses stand where the ground maps have them.
  let p=vec2(world.x,-world.z);let flat_=max(length(r.xz),.001);let h=vec2(r.x,-r.z)/flat_;let climb=r.y/flat_;let soft=mix(.95,.35,wet_pool);
  var wall=max(wet_house(p,h,climb,5.,soft),wet_house(p,h,climb,11.,soft));if(wall<.99){wall=max(wall,wet_house(p,h,climb,20.,soft));}
  // Further off, or on ground without maps, by how much of the sky is built up.
  wall=max(wall,(1.-source_ground_sky(world))*.8*(1.-smoothstep(.2,1.,climb)));
  let sunny=max(-dot(h,vec2(light.sun.x,-light.sun.z)),0.);
  let front=((light.sky.rgb+light.ground.rgb)*.5+light.radiance.rgb*(sunny*.75))*.12+vec3(.09,.06,.032)*light.control.z*light.control.w;
  seen=mix(seen,front,wall*.92);
 }
 return mix(lit,seen,min(share,1.))+highlights+source_atmosphere.horizon.rgb*wet_splash*.32;
}
