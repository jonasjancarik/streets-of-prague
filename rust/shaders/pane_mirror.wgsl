// A picture of a street of houses is 150 m long; count the houses in it, each up to its
// own downpipe, so that a change of height never cuts through a window.
fn pane_house(place:f32)->f32{
 let across=place/150.;let x=vec4(fract(across)*1024.);
 return floor(across)*8.+dot(step(vec4(50.,188.,316.,440.),x)+step(vec4(583.,707.,836.,973.),x),vec4(1.));
}
// The street before a house, as its glass has it: how wide it is, how high the houses
// over the way stand, and whether they are houses or the trees of a square. From above
// it is the ordinary street, 14 m wide, as in the overhead view.
struct PaneStreet {wide:f32,roof:f32,trees:f32,above:f32};
fn pane_street_of(home:f32,view:vec3<f32>)->PaneStreet{
 let house=floor(fract(home)*32768.);let above=smoothstep(.45,.75,view.y);let a=hash_of(house,1.7);let b=hash_of(house,5.9);
 let trees=step(.86,hash_of(house,8.3));let wide=mix(10.,18.,a)+8.*step(.84,b)+8.*trees;
 return PaneStreet(mix(wide,14.,above),mix(mix(mix(12.,19.5,b),10.,trees),17.,above),trees*step(above,.5),above);
}
// The ground in the glass: pavement, kerb and road across the street, in the sun
// except where the houses on either side shade it.
fn pane_street(wall:vec3<f32>,run:f32,r:vec3<f32>,high:f32,pixel:f32,wide:f32)->vec3<f32>{
 let reach=max(high,0.)/max(-r.y,.02);let q=clamp(dot(r,wall)*reach,0.,wide);let place=run+dot(r,vec3(wall.z,0.,-wall.x))*reach;
 let lean=17.*dot(light.sun.xyz,wall)/max(light.sun.y,.08);
 let sunny=smoothstep(-.3,.3,wide-lean-q)*smoothstep(-.3,.3,q+lean);
 let edge=.05+pixel*4.;let off=abs(q-wide*.5)-(wide*.5-3.);let worn=vnoise(vec2(place,q*1.7)*.9)-.5;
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
// (wall.z,0,-wall.x), `pixel` metres to a pixel, `home` the fraction of facade.w that
// names the house. Never take `run` from the world position: kilometres from the map's
// origin, the least turn of the wall's normal would throw the picture metres sideways.
// `view` points from the glass to the eye.
fn pane_mirror(view:vec3<f32>,high:f32,wall:vec3<f32>,pane:vec2<f32>,part:f32,run:f32,pixel:f32,home:f32)->vec3<f32>{
 let along=vec3(wall.z,0.,-wall.x);let street=pane_street_of(home,view);
 // No two casements hang quite true, so each shows its own piece of the street, and one in
 // fourteen isn't quite shut. Old drawn glass bends the picture as well; float glass hardly.
 let leaf=pane+vec2(step(.5,part)*.37,0.);let near=1.-smoothstep(.10,.45,pixel);
 let hang=hash_of(leaf.x,leaf.y);let ajar=select(0.,select(-.11,.11,hang>.965),abs(hang-.5)>.465)*(1.-street.above);
 let drawn=mix(.004,.026,step(.42,hash_of(pane.x+2.9,pane.y)))*fade(pixel,.006,.03)*(1.-street.above);
 let ripple=(vec2(vnoise(vec2(run*3.1,high*1.3)+vec2(hang*61.)),vnoise(vec2(run*1.7,high*4.3)+vec2(hang*37.)))-vec2(.5))*drawn;
 let n=normalize(wall+(along*((hang-.5)*.050+ajar+ripple.x)+vec3(0.,(hash_of(leaf.y+7.3,leaf.x)-.5)*.034+ripple.y,0.))*near);
 let share=mirror_fresnel(dot(view,n),.15);let r=reflect(-view,n);
 let out=max(dot(r,wall),.02);let far=street.wide/out;
 // Follow the mirrored line of sight to the other side.
 let hit=high+r.y*far;let place=run+dot(r,along)*far;
 let house=pane_house(place);let own=vec2(hash_of(house,3.1),hash_of(house,6.7));
 // Dormers and chimneys, or the crowns of the trees, break the line of the roofs.
 let ragged=vnoise(vec2(place*.42,house*3.7));
 let roof=street.roof+(4.+2.*(1.-street.above))*(own.x-.5)+(smoothstep(.56,.66,ragged)*1.4+(ragged-.5)*5.*street.trees)*(1.-street.above);
 let open=smoothstep(-.3-pixel*8.,.3+pixel*8.,hit-roof);
 var sky=mirror_sky(vec3(r.x,max(r.y,.02),r.z));
 // The haze of a city, and glass that is never quite clean, take the deep blue out of it.
 sky=mix(sky,vec3(dot(sky,vec3(.25,.55,.20)))*vec3(.98,1.04,1.16),.42*(1.-street.above));
 var front=vec3(.42);
 if((u32(frame.parameters.z)&2u)==0u){
  let lod=clamp(log2(max(pixel*(1.+far*.06)*7.,1.)),.5,5.);
  front=textureSampleLevel(strips,strip_sampler,vec2(place/150.,1.-(1.+4.*street.trees+mix(.96,.37,clamp(hit/roof,0.,1.)))/7.),lod).rgb;
 }
 // The strip's houses are painted for a postcard. Real rows are cream, grey, ochre and dull
 // green, some black with soot, and shop windows and shade darken their foot.
 let tint=mix(mix(vec3(1.02,.93,.78),vec3(.90,.92,.93),smoothstep(.3,.7,own.y)),vec3(.80,.88,.74),step(.86,own.y));
 let real=mix(vec3(dot(front,vec3(.299,.587,.114))),front,mix(.30,.75,street.trees))*mix(tint*mix(.60,1.20,own.x),vec3(.62),street.trees)*mix(.62,1.,smoothstep(.5,5.,hit));
 front=mix(real,front*1.25,street.above);
 // Between two house fronts the shaded one is lit by the sunny one.
 let wall_light=mirror_wall(r)+light.radiance.rgb*(.12*.31831);
 let lit=mix(pane_street(wall,run,r,high,pixel,street.wide),front*wall_light,smoothstep(-.4,.4,hit));
 let sun=light.radiance.rgb*(24.*pow(max(dot(r,light.sun.xyz),0.),1800.)*open*near);
 return (mix(lit,sky,open)+sun)*share;
}
