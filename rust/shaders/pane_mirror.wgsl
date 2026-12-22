// A picture of a street of houses is 150 m long; count the houses in it, each up to its
// own downpipe, so that a change of height never cuts through a window.
fn pane_house(place:f32)->f32{
 let across=place/150.;let x=vec4(fract(across)*1024.);
 return floor(across)*8.+dot(step(vec4(50.,188.,316.,440.),x)+step(vec4(583.,707.,836.,973.),x),vec4(1.));
}
// The ground in the glass: pavement, kerb and road across a street 14 m wide, in the sun
// except where the houses on either side shade it.
fn pane_street(wall:vec3<f32>,run:f32,r:vec3<f32>,high:f32,pixel:f32)->vec3<f32>{
 let reach=max(high,0.)/max(-r.y,.02);let q=clamp(dot(r,wall)*reach,0.,14.);let place=run+dot(r,vec3(wall.z,0.,-wall.x))*reach;
 let lean=17.*dot(light.sun.xyz,wall)/max(light.sun.y,.08);
 let sunny=smoothstep(-.3,.3,14.-lean-q)*smoothstep(-.3,.3,q+lean);
 let edge=.05+pixel*4.;let off=abs(q-7.)-4.;let worn=vnoise(vec2(place,q*1.7)*.9)-.5;
 let road=vec3(.095,.093,.09)*(1.+worn*.5);let paving=vec3(.33,.31,.27)*(1.+worn*.25);
 var c=mix(road,paving,smoothstep(-edge,edge,off));c=mix(c,vec3(.36,.35,.33),1.-smoothstep(.12,.12+edge,abs(off)));
 return c*(light.sky.rgb*.7+light.radiance.rgb*(max(light.sun.y,0.)*sunny))*.31831;
}
// The one reflection for house glass, near and far. Joined to native_windows.wgsl,
// whose bindings, hash_of and frame.parameters it uses, after street_mirror.wgsl.
// Returns light to add; the caller scales it by how much of the pixel is glass.
// What a house window mirrors: the houses over the way, sky above their roofs and
// the street below. `high` metres up the wall, `pane` tells windows apart, `part`
// is the place across the bay, `run` metres along the wall in the direction
// (wall.z,0,-wall.x), `pixel` metres to a pixel. Never take `run` from the world
// position: kilometres from the map's origin, the least turn of the wall's normal
// would throw the picture metres sideways. `view` points from the glass to the eye.
fn pane_mirror(view:vec3<f32>,high:f32,wall:vec3<f32>,pane:vec2<f32>,part:f32,run:f32,pixel:f32)->vec3<f32>{
 let along=vec3(wall.z,0.,-wall.x);
 // No two casements hang quite true, so each shows its own piece of the street.
 let leaf=pane+vec2(step(.5,part)*.37,0.);let near=1.-smoothstep(.10,.45,pixel);
 let n=normalize(wall+(along*(hash_of(leaf.x,leaf.y)-.5)*.050+vec3(0.,(hash_of(leaf.y+7.3,leaf.x)-.5)*.034,0.))*near);
 let share=mirror_fresnel(dot(view,n),.15);let r=reflect(-view,n);
 let out=max(dot(r,wall),.02);let far=14./out;
 // Follow the mirrored line of sight across a street of ordinary width.
 let hit=high+r.y*far;let place=run+dot(r,along)*far;
 let house=pane_house(place);let roof=17.+4.*(hash_of(house,3.1)-.5);
 let open=smoothstep(-.3-pixel*8.,.3+pixel*8.,hit-roof);
 let sky=mirror_sky(vec3(r.x,max(r.y,.02),r.z));
 var front=vec3(.42);
 if((u32(frame.parameters.z)&2u)==0u){
  let lod=clamp(log2(max(pixel*(1.+far*.06)*7.,1.)),.5,5.);
  front=textureSampleLevel(strips,strip_sampler,vec2(place/150.,1.-(1.+mix(.96,.37,clamp(hit/roof,0.,1.)))/7.),lod).rgb;
 }
 // Between two house fronts the shaded one is lit by the sunny one.
 let wall_light=mirror_wall(r)+light.radiance.rgb*(.12*.31831);
 let lit=mix(pane_street(wall,run,r,high,pixel),front*wall_light*1.25,smoothstep(-.4,.4,hit));
 let sun=light.radiance.rgb*(24.*pow(max(dot(r,light.sun.xyz),0.),1800.)*open*near);
 return (mix(lit,sky,open)+sun)*share;
}
