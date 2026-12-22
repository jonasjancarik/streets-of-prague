// How the goods in a shop window answer the light: bread, china, tins, glass. Joined after
// shop_light.wgsl by the shopfront kit and by its glass, and seen without the game with
// assets/shop-goods/game_preview.py. Binds nothing; uses `camera`, `light`, `dfg` and
// `dfg_sampler` of native_display.wgsl. Fog is the caller's.
struct GoodsAt {
 world:vec3<f32>,
 normal:vec3<f32>, // of the modelled surface, without its relief
 wall:vec3<f32>,   // towards the street
 along:f32,        // metres along the shopfront
 open:f32,         // 1 while the shop's lamps are on
};
// Sky and street through the pane, on a surface turned to n.
fn goods_day(n:vec3<f32>,wall:vec3<f32>)->vec3<f32>{
 let sky=light.sky.rgb;let ground=light.ground.rgb;
 return ((sky+ground)*(.12+.30*max(dot(n,wall),0.))+mix(ground,sky,n.y*.5+.5)*.10+light.radiance.rgb*.035)*(.3183*1.4);
}
// What goods mirror: the street in front and the room behind, but below them the lit sill they
// stand on. Without it the foot of every tin and bowl is black.
fn goods_around(r:vec3<f32>,rough:f32,at:GoodsAt)->vec3<f32>{
 let up=vec3(0.,1.,0.);
 let sill=vec3(.40,.38,.34)*(goods_day(up,at.wall)+shop_lamps(up,at.wall,at.along,at.open)[0]*.42);
 return mix(shop_around(r,at.wall,rough,at.open),sill,smoothstep(.05+rough*.3,-.30-rough*.3,r.y)*.85);
}
/// base, rough, metal: the picture's own. ao: how much of its surroundings it sees. n: with the
/// relief, of length 1. Returns light, in the game's units before exposure.
fn goods_lit(base:vec3<f32>,rough:f32,metal:f32,ao:f32,n:vec3<f32>,at:GoodsAt)->vec3<f32>{
 let v=normalize(camera.eye.xyz-at.world);let nv=clamp(dot(n,v),0.,1.);
 // Relief finer than a pixel becomes roughness, or small things sparkle as one walks by.
 let dx=dpdx(n);let dy=dpdy(n);let fine=min((dot(dx,dx)+dot(dy,dy))*.25,.18);
 let r=clamp(pow(pow(rough,4.)+fine,.25),.06,1.);
 let f0=mix(vec3(.04),base,metal);let diffuse=base*(1.-metal);
 // Light that bounces between pale things keeps their gaps from going black (Jimenez 2016).
 let kept=max(vec3(ao),((ao*(2.0404*base-.3324)+(-4.7951*base+.6417))*ao+(2.7552*base+.6903))*ao);
 let lamps=shop_lamps(n,at.wall,at.along,at.open);
 var c=diffuse*(goods_day(n,at.wall)+lamps[0]*.42)*kept;
 // The lamp itself, a small globe rather than a point.
 let level=length(lamps[1]);
 if(level>1e-4){
  let l=lamps[1]/level;let h=normalize(v+l);let nl=clamp(dot(n,l),0.,1.);let nh=clamp(dot(n,h),0.,1.);
  let a=max(r*r,.03);let a2=a*a;let d=a2/(3.14159*pow(nh*nh*(a2-1.)+1.,2.));
  let g=.5/max(mix(2.*nl*nv,nl+nv,a),.02);
  let f=f0+(vec3(1.)-f0)*pow(1.-clamp(dot(v,h),0.,1.),5.);
  c+=shop_tint()*f*(min(d*g,60.)*nl*level*2.5*ao);
 }
 // The mirrored street and room, less where the thing stands close to another.
 let fab=textureSampleLevel(dfg,dfg_sampler,vec2(r,nv),0.).rg;
 let shut=clamp(pow(nv+ao,exp2(-16.*r-1.))-1.+ao,0.,1.);
 return c+(f0*fab.x+vec3(fab.y))*goods_around(reflect(-v,n),r,at)*shut;
}
/// Bottles, jars and tumblers, premultiplied. tint.a: how much they cover seen straight on.
/// Black is the soft shadow under the goods and mirrors nothing.
fn goods_clear(tint:vec4<f32>,at:GoodsAt)->vec4<f32>{
 if(max(tint.r,max(tint.g,tint.b))<.004){return vec4(0.,0.,0.,tint.a);}
 let v=normalize(camera.eye.xyz-at.world);let n=at.normal;let nv=clamp(dot(n,v),0.,1.);
 let lamps=shop_lamps(n,at.wall,at.along,at.open);
 let lit=goods_day(n,at.wall)+lamps[0]*.42;
 // The wall is thicker seen edge on, and it mirrors more there.
 let edge=.04+.96*pow(1.-nv,5.);let cover=clamp(tint.a+(1.-tint.a)*pow(1.-nv,3.)*.45,0.,1.);
 let to=normalize(lamps[1]+vec3(0.,.001,0.));
 let spark=shop_tint()*(pow(max(dot(n,normalize(v+to)),0.),420.)*2.2*length(lamps[1]));
 return vec4(tint.rgb*lit*cover+goods_around(reflect(-v,n),.05,at)*(edge*1.6+.02)+spark,clamp(cover+edge*.5,0.,1.));
}
