// The modelled shopfront's glass and the room behind it, drawn over the opaque street in one
// pass: first the room, solid, then the panes, mostly clear. detail.x is 3000 plus the room's
// layer or 2030 for a pane, with the closing hour in the hundredths; color.xy holds the place in
// the shop in metres, across from the left as seen from the street and up.
const ROOM_MIDDLE:f32=2.625;const ROOM_WIDE:f32=5.95;const ROOM_FOOT:f32=.08;const ROOM_EYE:vec2<f32>=vec2<f32>(1.55,8.);
const ROOM_DEEP:f32=4.4;
fn room_place(q:vec2<f32>,t:f32)->vec2<f32>{
 let s=ROOM_EYE.y/(ROOM_EYE.y+t);
 return vec2((ROOM_MIDDLE+(q.x-ROOM_MIDDLE)*s-(ROOM_MIDDLE-ROOM_WIDE*.5))/ROOM_WIDE,1.-(ROOM_EYE.x+(q.y-ROOM_EYE.x)*s-ROOM_FOOT)/(ROOM_WIDE*.5));
}
/// How deep the room is there. Where somebody stands before a wall the four texels around are
/// not blended, which would hang a skin between the two; the edge runs between them, smooth.
fn room_depth(layer:i32,at:vec2<f32>,level:i32)->f32{
 if(level==0){
  let g=textureGather(3,shops,shop_sampler,at,layer);let w=fract(at*1024.-.5);
  let share=vec4((1.-w.x)*w.y,w.x*w.y,w.x*(1.-w.y),(1.-w.x)*(1.-w.y));
  let low=min(min(g.x,g.y),min(g.z,g.w));let high=max(max(g.x,g.y),max(g.z,g.w));
  if((high-low)*ROOM_DEEP<.10){return (1.-dot(g,share))*ROOM_DEEP;}
  let near=step(vec4((low+high)*.5),g);let much=dot(near,share);
  let side=select(vec4(1.)-near,near,much>.5)*max(share,vec4(1e-4));
  return (1.-dot(g,side)/dot(side,vec4(1.)))*ROOM_DEEP;
 }
 let size=1024>>u32(level);let q=clamp(vec2<i32>(at*f32(size)),vec2(0),vec2(size-1));
 return (1.-textureLoad(shops,q,layer,level).a)*ROOM_DEEP;
}
fn room_step(layer:i32,at:vec2<f32>,level:i32)->f32{
 let size=1024>>u32(level);let q=clamp(vec2<i32>(at*f32(size)),vec2(0),vec2(size-1));
 return (1.-textureLoad(shops,q,layer,level).a)*ROOM_DEEP;
}
fn spline(t:f32)->vec4<f32>{
 let u=1.-t;return vec4(u*u*u,((3.*t-6.)*t)*t+4.,((-3.*t+3.)*t+3.)*t+1.,t*t*t)/6.;
}
/// The same over sixteen texels, for the last steps of a search: a depth has only 256 steps of
/// 17 mm, and seen aslant each would show as a stair.
fn room_depth_fine(layer:i32,at:vec2<f32>,level:i32)->f32{
 if(level>0){return room_depth(layer,at,level);}
 let w=fract(at*1024.-.5);let x=spline(w.x);let y=spline(w.y);
 let a=textureGather(3,shops,shop_sampler,at,layer,vec2(-1,-1));let b=textureGather(3,shops,shop_sampler,at,layer,vec2(1,-1));
 let c=textureGather(3,shops,shop_sampler,at,layer,vec2(-1,1));let d=textureGather(3,shops,shop_sampler,at,layer,vec2(1,1));
 let wa=vec4(x.x*y.y,x.y*y.y,x.y*y.x,x.x*y.x);let wb=vec4(x.z*y.y,x.w*y.y,x.w*y.x,x.z*y.x);
 let wc=vec4(x.x*y.w,x.y*y.w,x.y*y.z,x.x*y.z);let wd=vec4(x.z*y.w,x.w*y.w,x.w*y.z,x.z*y.z);
 let low=min(min(min(a.x,a.y),min(a.z,a.w)),min(min(min(b.x,b.y),min(b.z,b.w)),min(min(min(c.x,c.y),min(c.z,c.w)),min(min(d.x,d.y),min(d.z,d.w)))));
 let high=max(max(max(a.x,a.y),max(a.z,a.w)),max(max(max(b.x,b.y),max(b.z,b.w)),max(max(max(c.x,c.y),max(c.z,c.w)),max(max(d.x,d.y),max(d.z,d.w)))));
 let flat=(high-low)*ROOM_DEEP<.16;let cut=vec4((low+high)*.5);
 let na=step(cut,a);let nb=step(cut,b);let nc=step(cut,c);let nd=step(cut,d);
 let near=dot(na,wa)+dot(nb,wb)+dot(nc,wc)+dot(nd,wd)>.5;let one=vec4(1.);
 let sa=wa*select(select(one-na,na,near),one,flat);let sb=wb*select(select(one-nb,nb,near),one,flat);
 let sc=wc*select(select(one-nc,nc,near),one,flat);let sd=wd*select(select(one-nd,nd,near),one,flat);
 let all=max(dot(sa,one)+dot(sb,one)+dot(sc,one)+dot(sd,one),1e-5);
 return (1.-(dot(a,sa)+dot(b,sb)+dot(c,sc)+dot(d,sd))/all)*ROOM_DEEP;
}
/// Closes in on where a ray enters what the picture shows between two strides: the distance, the
/// gap left there, and the depth of the thing. On a surface the gap closes; past the edge of
/// something in front it does not.
fn room_meet(book:i32,start:vec2<f32>,run:vec2<f32>,before:f32,after:f32,depth:f32,level:i32)->vec3<f32>{
 var a=before;var b=after;var gone=after-depth;var near=depth;
 let turns=6-min(level,2);for(var j=0;j<turns;j++){
  let m=(a+b)*.5;let e=room_depth_fine(book,room_place(start+run*m,m),level);
  if(m>=e){b=m;gone=m-e;near=e;}else{a=m;}
 }
 return vec3(b,gone,near);
}
/// Follows the line of sight through the baked picture to the first thing it meets. A ray that
/// slips behind a person or a table goes on through the picture of the room without them.
/// The bistro's rooms are 12 to 14, 15 the empty one and 16 the bare one; every other trade has
/// its own room and, in the layer after it, the same without anybody.
const BISTRO_LAST:i32=16;
fn room_seen(layer:i32,shell:i32,start:vec2<f32>,ray:vec3<f32>,lod:f32)->vec4<f32>{
 let run=ray.xy/ray.z;let level=i32(clamp(lod,0.,3.));
 let slant=length(run);// A stride moves no more than about two texels sideways, or it jumps the edge of a table
 // and the edge comes out in stairs.
 let steps=i32(clamp(12.+slant*220.,12.,170.)/exp2(f32(level)));
 let far=ROOM_DEEP/(ROOM_EYE.y+ROOM_DEEP);var last=0.;var hit=ROOM_DEEP;var chosen=shell;
 // The nearer edge a ray has slipped past, in the picture and in the bare room, and how far the
 // bare room has been looked at. One search a stride at most, whichever of the two needs it:
 // Direct3D's compiler writes the search out in full wherever it stands, and gives up on a loop
 // that writes a vector's component by index.
 var slipped=-1.;var bare=-1.;var seen_to=0.;
 for(var i=1;i<=steps&&hit==ROOM_DEEP;i++){
  // Even steps across the picture: closer together near the window, where things move most.
  let s=f32(i)/f32(steps)*far;let t=ROOM_EYE.y*s/(1.-s);let to=room_place(start+run*t,t);
  let d=room_step(layer,to,level);let first=slipped<0.;
  var book=-1;var depth=d;var before=last;
  if(first){if(t>=d){book=layer;}}
  else if(t<d){slipped=-1.;}
  else{
   let e=room_step(shell,to,level);
   if(t<e){bare=-1.;seen_to=t;}
   else if(bare>=0.){if(e>bare+.18){hit=t;}}
   else{book=shell;depth=e;before=seen_to;}
  }
  if(book>=0){
   let m=room_meet(book,start,run,before,t,depth,level);
   if(m.y<.075){hit=m.x;chosen=book;}
   else if(first){slipped=m.z;seen_to=last;}
   else{bare=m.z;}
  }
  last=t;
 }
 let at=clamp(room_place(start+run*hit,hit),vec2(.002),vec2(.998));
 return vec4(textureSampleLevel(shops,shop_sampler,at,chosen,lod).rgb*1.6,hit);
}
fn shop_inside(input:Output)->vec3<f32>{
 let shop=floor(fract(input.detail.x+.002)*100.);let open=shop_open(shop);
 let own=i32(floor(input.detail.x+.002))-3000;
 // Nobody is left in after closing.
 let bistro=own<=BISTRO_LAST;let shell=select(own+1,16,bistro);
 let layer=select(select(own+1,15,bistro),own,open>.5);
 let n=normalize(input.geometry_normal);let away=input.world-camera.eye.xyz;
 let ray=vec3(dot(away,vec3(n.z,0.,-n.x)),away.y,max(-dot(away,n),.04*length(away)));
 let across=length(vec2(length(dpdxCoarse(input.color.xy)),length(dpdyCoarse(input.color.xy))));
 let lod=clamp(log2(max(across*124.,1.)),0.,5.);
 let seen=room_seen(layer,shell,input.color.xy,ray,lod);
 let dark=light.control.z;
 // By day the lamps matter less. What comes through the window fades towards the back, and
 // what the pavement throws up reaches the ceiling and the top of the back wall.
 let high=input.color.y+ray.y/ray.z*seen.a;let up=smoothstep(1.4,2.9,high);
 let day=(light.sky.rgb*(1.-up*.4)+light.ground.rgb*(1.+up*2.5)+light.radiance.rgb*(.10+.16*up))*(.3183*.62*exp(-seen.a*.26));
 // The bake has little light up there, so the day brings the paint out of the dark.
 let paint=seen.rgb+vec3(.050,.046,.036)*up;
 return seen.rgb*(mix(.24,.92,dark)*open+vec3(.012)*dark)+paint*day;
}
struct Pane {rgb:vec3<f32>,cover:f32};
/// What lies on the glass: dust in the corners, hands by the door, rain and breath from the sill.
fn shop_pane(input:Output,f:vec4<f32>)->Pane{
 let shop=floor(fract(input.detail.x+.002)*100.);let open=shop_open(shop);
 let n=normalize(input.geometry_normal);let view=normalize(camera.eye.xyz-input.world);
 let at=input.color.xy;let dx=dpdx(at);let dy=dpdy(at);let wide=length(abs(dx)+abs(dy));
 let hands=textureSampleGrad(shops,plaster_sampler,at/vec2(.62,-.62),8,dx/.62,dy/.62);
 let rain=textureSampleGrad(shops,plaster_sampler,at/vec2(1.3,-1.3),8,dx/1.3,dy/1.3).a;
 let blot=textureSampleGrad(shops,plaster_sampler,at/vec2(1.1,-1.1)+vec2(.31),9,dx/1.1,dy/1.1).a;
 let corner=1.-smoothstep(.40,.86,input.detail.y);
 let hand=exp(-pow(length((at-vec2(.86,1.24))/vec2(.17,.26)),2.))*smoothstep(.45,.95,hands.r);
 let breath=(1.-smoothstep(.66,1.10,at.y+(blot-.4)*.6))*smoothstep(1.05,1.10,at.x)*mix(.10,.40,blot)*(1.-rain*.7);
 let low=1.-smoothstep(.1,1.4,at.y);
 let film=clamp(.012+corner*(.10+.30*blot)+hand*.34+hands.r*hands.r*.045+rain*(.05+.10*low)+breath,0.,.8);
 let mirror=pane_mirror(view,at.y,n,vec2(floor(f.w*31.),floor(input.color.z+.5)),.25,fract(f.w)*1500.-f.x,wide,fract(f.w));
 let share=clamp(mirror_fresnel(dot(view,n),.15),0.,1.);
 let grey=vec3(.42,.40,.37);
 let sun=light.radiance.rgb*(max(dot(n,normalize(transforms.sun_position.xyz-transforms.sun_target.xyz)),0.)*source_sun_visibility(input.world,n));
 // The display already emits through this pane. Reflecting its own diffuse
 // spill as a broad streetlamp glint washes out the goods behind the glass.
 let night=source_lamp_diffuse(source_lamp_field(input.world,n,true,true,false),n);
 let lit=(sun+(light.sky.rgb+light.ground.rgb)*.5*input.sky)*.3183*.75+night*.6+vec3(1.,.74,.45)*(.20*open*light.control.z);
 // A street lamp has no place of its own here, so it lends the pane a broad glint.
 let glint=night*(share*.8);
 return Pane((mirror*mix(.6,1.,input.sky)+glint)*(1.-film)+grey*lit*film,1.-(1.-share)*(1.-film)*.93);
}
@fragment fn fs_shop_glass(input:Output)->@location(0) vec4<f32>{
 cut(input.world);
 let f=facade_at(input.facade);
 var out:vec4<f32>;
 if(input.detail.x>=2999.5){out=vec4(shop_inside(input),1.);}
 else if(input.detail.x>=2039.5){ // Jars, bottles and the soft shadow under them.
  let turn=input.detail.w-20.;let shop=floor(fract(input.detail.x+.002)*100.);
  out=goods_clear(vec4(input.color.rgb,input.detail.y),GoodsAt(input.world,normalize(input.geometry_normal),vec3(sin(turn),0.,cos(turn)),f.x,shop_open(shop)));
 }else{let p=shop_pane(input,f);out=vec4(p.rgb,p.cover);}
 out=max(out,vec4(0.));
 if(atmosphere.fog_control.z<.5){return out;}
 return vec4(mix(out.rgb,atmosphere.fog_color.rgb*out.a,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),out.a);
}
fn hash_of(a:f32,b:f32)->f32{return fract(sin(a*127.1+b*311.7)*43758.5453);}
