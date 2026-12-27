// A station underground: baked light, lamps mirrored in stone and metal.
struct Scene {
 vp:mat4x4f,
 eye:vec4f,          // xyz, seconds
 player:vec4f,       // xyz, 1 = seen from above
 sky:vec4f,          // daylight at the openings, places listened to
 misc:vec4f,         // cut height above the player, lamps in use, 1 = the city shows through, 1 = taking such a picture
 lamps:array<vec4f,32>,   // at + half length, then colour and heading across
 flights:array<vec4f,192>, // foot + run, head + speed, spare
 day:array<vec4f,5>,  // zenith + haze, horizon + dark, light on the ground, way to the sun + halls with glass, its beam
 glass:array<vec4f,10>, // two halls: place + way, half length + half width + floor + height, ridge + spring + windows, sides, columns
}
struct Thing {
 model:mat4x4f,
 info:vec4f,          // doors left, doors right, half length, emergency tint
 light:array<vec4f,12>,
}
@group(0) @binding(0) var<uniform> scene:Scene;
@group(0) @binding(1) var letters:texture_2d<f32>;
@group(0) @binding(2) var smooth_:sampler;
struct Place {at:vec4f,axis:vec4f,wall:vec4f}
@group(0) @binding(3) var echoes:texture_2d_array<f32>;
@group(0) @binding(4) var<uniform> places:array<Place,40>;
@group(1) @binding(0) var<uniform> thing:Thing;
struct V {
 @builtin(position) clip:vec4f,
 @location(0) pos:vec3f,
 @location(1) n:vec3f,
 @location(2) uv:vec2f,
 @location(3) @interpolate(flat) skin:vec4u,
 @location(4) light:vec4f,
 @location(5) lead:vec4f,
}
fn put(p:vec3f,n:vec3f,uv:vec2f,skin:vec4u,light:vec4f,lead:vec4f)->V{
 return V(scene.vp*vec4f(p,1.),p,n,uv,skin,light,lead);
}
@vertex fn vs(@location(0) p:vec3f,@location(1) n:vec4f,@location(2) uv:vec2f,@location(3) skin:vec4u,@location(4) light:vec4f,@location(5) lead:vec4f)->V{
 if(skin.w!=20u && skin.w!=28u){return put(p,n.xyz,uv,skin,light,lead);}
 let code=i32(round(n.w*127.));
 let k=u32(abs(code)-1)*3u;
 let foot=scene.flights[k];let head=scene.flights[k+1u];
 let run=foot.w;
 if(skin.w==28u){return put(p,n.xyz,vec2f(uv.x-f32(sign(code))*head.w*scene.eye.w,uv.y),skin,light,lead);}
 // A step: carried along the flight, level at both ends.
 let total=run+1.6;
 let s=fract((uv.x+f32(sign(code))*head.w*scene.eye.w)/total)*total;
 let mid=s+0.2-0.8;
 let ease=0.9;
 let x=clamp(mid,0.,run);
 let a=min(ease,run*0.5);
 // Parabolic bends at both ends, a straight slope between.
 let q=select(select(x-a*0.5,run-a-(run-x)*(run-x)*0.5/a,x>run-a),x*x*0.5/a,x<a);
 let z=foot.z+(head.z-foot.z)*q/(run-a);
 let d=normalize(head.xy-foot.xy);
 let xy=foot.xy+d*(s-0.8+p.x)+vec2f(-d.y,d.x)*p.y;
 return put(vec3f(xy,z+p.z+0.004),lead.xyz,vec2f(uv.y,p.y),skin,light,vec4f(0.,0.,1.,.5));
}
@vertex fn vs_thing(@location(0) p:vec3f,@location(1) n:vec4f,@location(2) uv:vec2f,@location(3) skin:vec4u,@location(4) light:vec4f,@location(5) lead:vec4f)->V{
 let code=i32(round(n.w*127.));
 var q=p;
 // Door leaves slide apart, first out of their frame.
 if(code!=0){
  let open=select(thing.info.x,thing.info.y,abs(code)>2);
  q.x+=select(-1.,1.,(abs(code)&1)==1)*0.63*smoothstep(0.08,1.,open);
  q.y+=sign(p.y)*0.045*smoothstep(0.,0.1,open);
 }
 let w=(thing.model*vec4f(q,1.)).xyz;
 let m=mat3x3f(thing.model[0].xyz,thing.model[1].xyz,thing.model[2].xyz);
 let t=clamp((q.x/thing.info.z*0.5+0.5)*11.,0.,10.999);
 let i=u32(t);
 let around=mix(thing.light[i],thing.light[i+1u],fract(t));
 let face=normalize(m*n.xyz);
 // light.a marks what the station lights; the rest has the car's own lamps.
 let lit=vec4f(light.rgb+around.rgb*light.a*(0.62+0.38*face.z),around.a*light.a);
 return put(w,face,uv,skin,lit,vec4f(normalize(m*lead.xyz),lead.w));
}
fn rnd(p:vec2f)->f32{let q=fract(p*vec2f(0.1031,0.1030));let r=q+dot(q,q.yx+33.33);return fract((r.x+r.y)*r.x*7.13);}
fn noise(p:vec2f)->f32{
 let i=floor(p);let f=fract(p);let u=f*f*(3.-2.*f);
 return mix(mix(rnd(i),rnd(i+vec2f(1.,0.)),u.x),mix(rnd(i+vec2f(0.,1.)),rnd(i+vec2f(1.,1.)),u.x),u.y);
}
// 1 on a joint between plates of a size, fading out with distance.
fn joint(uv:vec2f,size:vec2f,wide:f32,px:vec2f)->f32{
 let d=(0.5-abs(fract(uv/size)-0.5))*size;
 let w=max(px,vec2f(wide));
 let c=(1.-smoothstep(vec2f(0.),w,d))*wide/w;
 return clamp(max(c.x,c.y),0.,1.);
}
fn lamp(i:u32,p:vec3f,n:vec3f,v:vec3f,rough:f32)->vec3f{
 let a=scene.lamps[i*2u];let c=scene.lamps[i*2u+1u];
 let across=vec3f(cos(c.w),sin(c.w),0.)*a.w;
 // The point of the tube nearest to the mirrored ray.
 let r=reflect(-v,n);
 let l0=a.xyz-across-p;let ld=across*2.;
 let k=dot(r,ld);
 let t=clamp((dot(r,l0)*k-dot(l0,ld))/max(dot(ld,ld)-k*k,1e-3),0.,1.);
 let l=l0+ld*t;
 let d2=dot(l,l);let dir=l*inverseSqrt(d2);
 let h=normalize(dir+v);
 let nh=max(dot(n,h),0.);
 // A tube has a size: the mirrored spot never gets smaller than it looks.
 let m=clamp(rough*rough+0.05*inverseSqrt(d2),0.002,1.);
 let m2=m*m;let e=nh*nh*(m2-1.)+1.;
 let spread=rough*rough*rough*rough/(m2)*0.6+0.4;
 let lift=clamp(dir.z*0.8+0.3,0.,1.);
 return c.rgb*(m2/(e*e*3.1416)*spread*max(dot(n,dir),0.)*lift/(d2+0.4))*step(0.,dot(n,dir));
}
// A bar of the glazing, softened by the width of the sun.
fn bar(x:f32,step_:f32,wide:f32,soft:f32)->f32{
 let d=(0.5-abs(fract(x/step_)-0.5))*step_;
 return 1.-(1.-smoothstep(wide*0.5-soft*0.5,wide*0.5+soft*0.5,d))*min(1.,wide/max(soft,1e-3));
}
// Sun through windows, ridges and vaults: the ray is followed to the glass.
fn beam(p:vec3f,n:vec3f)->vec3f{
 let d=scene.day[3].xyz;let c=dot(n,d);
 if(c<=0.||d.z<0.03||scene.day[4].y<=0.){return vec3f(0.);}
 for(var i=0u;i<u32(scene.day[3].w);i++){
  let a=scene.glass[i*5u];let b=scene.glass[i*5u+1u];let g=scene.glass[i*5u+2u];let k=scene.glass[i*5u+4u];
  let o=p.xy-a.xy;let q=vec3f(dot(o,a.zw),dot(o,vec2f(-a.w,a.z)),p.z-b.z);
  let r=vec3f(dot(d.xy,a.zw),dot(d.xy,vec2f(-a.w,a.z)),d.z);
  if(abs(q.x)>b.x+0.1||abs(q.y)>b.y+0.05||q.z< -1.6||q.z>b.w+0.1){continue;}
  let side=select(-1.,1.,r.y>0.);
  let tw=(side*b.y-q.y)/select(r.y,1e-4*side,abs(r.y)<1e-4);
  let tc=max(b.w-q.z,0.)/r.z;
  var lit=0.;var t=min(tw,tc);var hit=q+r*t;
  let soft=0.012*t+0.004;
  if(g.y>0.){
   lit=smoothstep(-soft,soft,q.z+r.z*tw-g.y);
   lit*=bar(hit.x,1.5,0.08,soft)*bar(hit.x,6.,0.25,soft);
  }else if(tc<tw){
   let up=q+r*(tc+0.7/r.z);
   lit=smoothstep(-soft,soft,g.x-abs(hit.y))*smoothstep(-soft,soft,g.x-abs(up.y))*step(abs(hit.x),b.x-4.);
   lit*=bar(up.x,1.5,0.06,soft);
  }else if(select(scene.glass[i*5u+3u].x,scene.glass[i*5u+3u].y,side>0.)>0.5){
   lit=smoothstep(-soft,soft,hit.z-g.z)*smoothstep(-soft,soft,g.w-hit.z)*bar(hit.x,1.5,0.06,soft)*bar(hit.x,6.,0.18,soft);
  }
  if(abs(hit.x)>b.x){lit=0.;}
  if(lit<=0.){return vec3f(0.);}
  // Columns stand in the way.
  if(k.y>0.){for(var s=-1.;s<2.;s+=2.){
   let w=(s*k.z-q.y)/select(r.y,1e-4,abs(r.y)<1e-4);
   if(w>0.02&&w<t){
    let u=(q.x+r.x*w-k.x)/k.y;let off=abs(u-round(u))*k.y*abs(r.y)/max(length(r.xy),1e-3);
    lit*=smoothstep(k.w-0.006*w-0.01,k.w+0.006*w+0.01,off);
   }
  }}
  return scene.day[4].rgb*lit*c;
 }
 return vec3f(0.);
}
fn fold(d:vec3f)->vec2f{
 let q=d.xy/(abs(d.x)+abs(d.y)+abs(d.z));
 return select((1.-abs(q.yx))*select(vec2f(-1.),vec2f(1.),q>=vec2f(0.)),q,d.z>=0.)*0.5+0.5;
}
fn hear(k:i32,p:vec3f,r:vec3f,level:f32)->vec3f{
 let q=places[k];let x=q.axis.xyz;let y=normalize(vec3f(-x.y,x.x,0.));let z=cross(x,y);
 let o=p-q.at.xyz;
 let a=vec3f(dot(o,x),dot(o,y),dot(o,z));let d=vec3f(dot(r,x),dot(r,y),dot(r,z));
 // Where the ray meets the walls of the room around that place.
 let hi=vec3f(40.,q.wall.x,q.wall.z);let lo=vec3f(-40.,q.axis.w,q.wall.y);
 let far=(select(lo,hi,d>vec3f(0.))-a)/select(d,vec3f(1e-4),abs(d)<vec3f(1e-4));
 let t=clamp(min(far.x,min(far.y,far.z)),0.,60.);
 let g=normalize(o+r*t);let uv=fold(g);
 let l=floor(level);let s0=256./exp2(l);let s1=s0*0.5;
 let c0=textureSampleLevel(echoes,smooth_,(uv*(s0-1.)+0.5)/s0,k,l).rgb;
 let c1=textureSampleLevel(echoes,smooth_,(uv*(s1-1.)+0.5)/s1,k,min(l+1.,5.)).rgb;
 return mix(c0,c1,select(level-l,0.,l>=5.));
}
fn around_(p:vec3f,r:vec3f,rough:f32)->vec3f{
 var best=vec2f(1e9);var who=vec2i(0);
 let count=i32(scene.sky.w);
 for(var i=0;i<count;i++){
  let q=places[i];let o=p-q.at.xyz;let x=q.axis.xyz;
  let v=dot(o.xy,normalize(vec2f(-x.y,x.x)));
  // Beside it along the way counts little, behind a wall much.
  let m=abs(dot(o,x))/q.at.w+max(0.,max(v-q.wall.x,q.axis.w-v)-0.1)*8.+max(0.,abs(o.z-dot(o.xy,x.xy)*x.z)-4.)*2.;
  if(m<best.x){best=vec2f(m,best.x);who=vec2i(i,who.x);}else if(m<best.y){best.y=m;who.y=i;}
 }
 let level=clamp(rough*rough*8.,0.,5.);
 let a=hear(who.x,p,r,level);
 let w=clamp(0.5-(best.y-best.x)*0.5,0.,0.5);
 if(w<=0.001||count<2){return a;}
 return mix(a,hear(who.y,p,r,level),w);
}
@fragment fn fs(in:V)->@location(0) vec4f{
 let kind=in.skin.w;
 let p=in.pos;
 let top=scene.player.w>0.5;
 var n=normalize(in.n);
 let to=scene.eye.xyz-p;
 let far=length(to);
 let v=to/max(far,1e-3);
 var base=pow(vec3f(in.skin.xyz)/255.,vec3f(2.2));
 let uv=in.uv;
 let px=max(fwidth(uv),vec2f(1e-4));
 let fine=max(px.x,px.y);
 let dpx=dpdx(p);let dpy=dpdy(p);let dux=dpdx(uv);let duy=dpdy(uv);
 if(top){
  // Seen from above: no ceilings, no floors over the head.
  if(p.z>scene.player.z+scene.misc.x){discard;}
  if(n.z< -0.35 && kind!=16u && kind!=25u){discard;}
 }
 else if(scene.misc.w<0.5){
  // Over the shoulder: a pole between the camera and the head gives way.
  let line=scene.player.xyz+vec3f(0.,0.,1.55)-scene.eye.xyz;
  let long=length(line);
  if(long>0.7&&abs(n.z)<0.7){
   let along=dot(p-scene.eye.xyz,line)/long;
   let aside=length(p-scene.eye.xyz-line/long*along);
   let gone=(1.-smoothstep(0.22,0.42,aside))*step(along,long-0.45);
   if(gone>fract(52.9829189*fract(dot(floor(in.clip.xy),vec2f(0.06711056,0.00583715))))){discard;}
  }
 }
 // Texture directions in the world, for relief.
 let c1=cross(dpy,n);let c2=cross(n,dpx);
 var tu=c1*dux.x+c2*duy.x;var tv=c1*dux.y+c2*duy.y;
 // The screen's y runs down, so the plain cross products point the other way.
 let big=select(-1.,1.,dot(dpx,c1)>0.)*inverseSqrt(max(max(dot(tu,tu),dot(tv,tv)),1e-12));
 tu*=big;tv*=big;
 var rough=0.6;var shine=0.04;var metal=0.;var shut=1.;
 var glow=vec3f(0.);var alpha=1.;
 let e=in.light.rgb+scene.sky.rgb*in.light.a;
 // Colours were read off photographs, where light of the same colour already tints them.
 if(kind==2u||kind==4u||kind==31u||kind==40u||kind==41u||kind==22u){base=mix(vec3f(dot(base,vec3f(0.21,0.72,0.07))),base,0.82);}
 switch(kind){
 case 1u:{ // granite floor
  let size=vec2f(0.4,0.8);let row=floor(uv.x/size.x);
  let q=vec2f(uv.x,uv.y+row*0.31);let tile=floor(q/size);
  let near=1.-smoothstep(0.003,0.014,fine);
  let speck=noise(uv*230.);let grain=noise(uv*95.+7.);
  let cloud=noise(uv*1.7)*0.6+noise(uv*5.3)*0.4;
  base*=(0.77+0.15*rnd(tile))*(0.93+0.14*cloud);
  base*=1.+near*(0.5*smoothstep(0.62,0.9,speck)-0.5*smoothstep(0.6,0.85,grain)+0.02);
  let j=joint(q,size,0.003,px);
  // Worn smooth where people walk, duller by the walls.
  base*=1.-0.5*j;rough=0.2+0.16*cloud+0.4*j;shine=0.05;
 }
 case 2u:{ // glazed tile
  let size=vec2f(0.2,0.1);let tile=floor(uv/size);
  let j=joint(uv,size,0.004,px);
  base*=(0.86+0.24*rnd(tile))*(1.-0.4*j);
  let tilt=(vec2f(rnd(tile),rnd(tile+7.3))-0.5)*0.045*(1.-smoothstep(0.02,0.1,fine));
  n=normalize(n+tu*tilt.x+tv*tilt.y);rough=0.17+0.4*j;
 }
 case 41u:{ // glazed ceramic with upright flutes, every piece fired a little differently
  let size=vec2f(0.3,0.6);let row=floor(uv.y/size.y);let at=floor(uv/size);
  let j=joint(uv,size,0.006,px);
  let x=fract(uv.x/0.05)-0.5;let near=1.-smoothstep(0.006,0.03,px.x);
  n=normalize(n+tu*(x*1.5*near+(rnd(at)-0.5)*0.05));
  base*=(0.88+0.22*rnd(at))*(1.-0.65*j)*(1.-0.45*near*smoothstep(0.34,0.5,abs(x)));
  rough=0.24+0.4*j;shine=0.05;
 }
 case 43u:{ // ceramic slats laid aslant, leaning the other way in every second field
  let field=uv.x/4.2;let lean=select(-1.,1.,fract(field*0.5)<0.5);
  let q=vec2f(uv.x-lean*uv.y,uv.x+lean*uv.y)*0.7071;let w=0.15;
  let x=fract(q.x/w)-0.5;let near=1.-smoothstep(0.02,0.07,fine);
  let gap=smoothstep(0.33,0.37+fine/w,abs(x));let at=vec2f(floor(q.x/w),floor(q.y/0.6+rnd(vec2f(floor(q.x/w),1.))));
  base*=0.82+0.34*rnd(at);
  n=normalize(n+(tu-tv*lean)*x*0.5*near*(1.-gap));
  shut=1.-mix(0.28,0.9*gap,near);
  shut*=1.-0.8*(1.-smoothstep(0.03,0.04+px.x,abs(fract(field)-0.5)*-4.2+2.1));
  rough=0.36;
 }
 case 42u:{ // concrete cast in upright ribs
  let x=fract(uv.x/0.11)-0.5;let near=1.-smoothstep(0.012,0.06,px.x);
  let gap=smoothstep(0.24,0.32+px.x/0.11,abs(x));
  n=normalize(n+tu*sign(x)*smoothstep(0.12,0.26,abs(x))*(1.-gap)*0.9*near);
  base*=(0.84+0.3*(noise(uv*vec2f(5.,1.3))*0.6+noise(uv*21.)*0.4));
  shut=1.-mix(0.25,0.55*gap,near);rough=0.86;
 }
 case 3u,31u,32u:{ // anodised plates in rows: bulging, smooth or dented
  let row=0.42;
  let patch_=fract(uv.x/8.82)<0.524;
  let round_=kind!=31u&&patch_;
  let wide=select(0.21,0.42,round_);
  let at=floor(uv.x/wide)+floor(p.z*2.4)*37.;
  let c=vec2f(fract(uv.x/0.42)-0.5,uv.y/row-0.5)*2.;
  let near=1.-smoothstep(0.02,0.12,fine);
  // Bare anodised metal differs from plate to plate; light enamel hardly does and shines less.
  let enamel=smoothstep(0.38,0.6,dot(base,vec3f(0.21,0.72,0.07)));
  metal=mix(0.82,0.2,enamel);rough=mix(0.33,0.46,enamel);
  base*=1.+mix(0.3,0.07,enamel)*(rnd(vec2f(at,3.))-0.5);
  base=mix(base,base*vec3f(0.8,1.,1.18),rnd(vec2f(at,9.))*mix(0.5,0.08,enamel));
  if(round_){
   let r=length(c)/0.71;
   let dome=1.-smoothstep(0.96,1.0,r);
   let way=select(1.,-1.,kind==32u);
   // A spherical cap; dents and bulges differ only in the sense of the slope.
   let slope=c*0.86*way*dome*near;
   n=normalize(n+tu*slope.x+tv*slope.y);
   let lip=1.-smoothstep(0.,0.06+fine*3.,abs(r-1.));
   shut=1.-0.5*lip*near;
   if(kind==32u){shut*=mix(1.,0.62+0.38*smoothstep(-0.8,0.5,dot(-tv,vec3f(0.,0.,1.))*c.y),dome);}
   rough=mix(0.27,0.4,enamel);
  }else{
   // Fine perforation, visible from close by only.
   let hole=length(fract(uv/0.021)-0.5);
   base*=1.-0.4*(1.-smoothstep(0.16,0.24,hole))*(1.-smoothstep(0.0015,0.004,fine));
   base*=1.-0.07*(1.-near);
  }
  let seam=1.-smoothstep(0.,0.004+px.x,(0.5-abs(fract(uv.x/wide)-0.5))*wide);
  base*=1.-0.5*seam*0.006/(0.006+px.x);
  let groove=1.-smoothstep(0.016,0.022+px.y,uv.y);
  shut*=1.-0.93*groove;
 }
 case 33u:{ // studs along the edge: light plates and dark ones by turns
  let k=step(0.5,fract(uv.x/0.7));
  let stud=1.-smoothstep(0.2,0.42,length(fract(uv/0.035)-0.5));
  base=mix(vec3f(0.09,0.085,0.08),base,k)*(0.86+0.2*stud*(1.-smoothstep(0.004,0.015,fine)));rough=0.5;
 }
 case 34u:{ // white enamelled lining with ribs across the tunnel
  let q=uv.x/1.25;let d=abs(fract(q)-0.5)*1.25;
  let rib=1.-smoothstep(0.02,0.026+px.x,d);
  let j=joint(vec2f(uv.x+0.62,uv.y),vec2f(1.25,1.45),0.006,px);
  let dirt=noise(uv*vec2f(1.3,0.7))*0.6+noise(uv*6.)*0.4;
  base*=(0.95+0.06*rnd(floor(vec2f(q,uv.y/1.45))))*(0.9+0.13*dirt)*(1.-0.45*j);
  n=normalize(n+tu*clamp((fract(q)-0.5)*1.25/0.026,-1.,1.)*rib*0.7);
  base*=1.-0.35*rib;
  rough=0.3;shine=0.05;
 }
 case 35u:{ // stainless profiles standing side by side
  let w=0.19;let x=fract(uv.x/w)-0.5;
  let near=1.-smoothstep(0.03,0.1,px.x);
  let gap=smoothstep(0.42,0.455+px.x/w,abs(x));
  n=normalize(n+tu*x*0.95*near*(1.-gap));
  shut=1.-0.9*gap;metal=0.95;rough=0.25;
  base*=0.9+0.16*mix(noise(uv*vec2f(120.,2.)),0.5,smoothstep(0.0015,0.0045,fine));
 }
 case 36u:{ // a printed poster: a picture, a title, a block of small print
  let id=vec2f(in.skin.xy);let q=vec2f(uv.x/0.66,uv.y/0.98);
  let hue=fract(rnd(id)*7.);
  let a=0.5+0.5*cos(6.283*(vec3f(0.,0.33,0.67)+hue));
  let b2=0.5+0.5*cos(6.283*(vec3f(0.1,0.4,0.6)+fract(hue+0.35+0.3*rnd(id+5.))));
  let sun=smoothstep(0.02,0.,length((q-vec2f(0.3+0.4*rnd(id+2.),0.62))*vec2f(0.66,0.98))-0.1-0.14*rnd(id+3.));
  let hill=smoothstep(0.01,-0.01,q.y-0.36-0.12*noise(vec2f(q.x*3.+id.x,id.y)));
  var c=mix(a*0.75+0.15,a*0.25+b2*0.3,q.y);
  c=mix(c,b2*0.8+0.2,sun);c=mix(c,b2*0.22,hill);
  let line_=step(0.08,q.x)*step(q.x,0.2+0.7*rnd(vec2f(floor(q.y*40.),id.x)))*step(0.45,fract(q.y*40.))*step(q.y,0.2)*step(0.05,q.y);
  c=mix(c,vec3f(0.95),line_*0.7);
  base=c*c*0.8;rough=0.22;shine=0.05;
 }
 case 38u:{ // a framed plan of the lines
  let q=uv/vec2f(1.5,1.02);
  base=vec3f(0.78);
  if(q.y>0.88){base=vec3f(0.03,0.07,0.32);if(q.x>0.05&&q.x<0.45&&q.y>0.91&&q.y<0.96){base=vec3f(0.8);}}
  else if(q.y>0.06&&q.x>0.04&&q.x<0.96){
   let g=noise(q*vec2f(9.,7.));base=mix(vec3f(0.72,0.74,0.66),vec3f(0.55,0.68,0.5),smoothstep(0.55,0.62,g));
   let river=abs(q.x-0.45-0.08*sin(q.y*9.))-0.018;base=mix(vec3f(0.35,0.55,0.75),base,smoothstep(0.,0.006,river));
   let a=abs(q.y-0.5-0.12*sin(q.x*5.+0.6));let b2=abs(q.y-0.45+0.3*(q.x-0.5));let c2=abs(q.x-0.56-0.1*sin(q.y*6.));
   base=mix(vec3f(0.02,0.35,0.1),base,smoothstep(0.006,0.009,a));
   base=mix(vec3f(0.85,0.62,0.02),base,smoothstep(0.006,0.009,b2));
   base=mix(vec3f(0.7,0.03,0.03),base,smoothstep(0.004,0.006,c2));
  }
  glow=base*0.35;rough=0.15;shine=0.05;
 }
 case 39u:{ // bars lying one over another in front of a dark wall
  let q=uv.y/0.075;let x=fract(q)-0.5;let near=1.-smoothstep(0.02,0.05,px.y);
  let gap=smoothstep(0.34,0.40+px.y/0.075,abs(x));
  let end_=1.-smoothstep(0.,0.008+px.x,(0.5-abs(fract(uv.x/2.4+floor(q)*0.5)-0.5))*2.4);
  n=normalize(n+tv*x*1.9*near*(1.-gap));
  base*=(0.86+0.24*rnd(vec2f(floor(q),floor(uv.x/2.4+floor(q)*0.5))))*(1.-0.6*end_);
  shut=1.-0.88*gap;rough=0.26;shine=0.06;
 }
 case 40u:{ // glass panels over colour
  let size=vec2f(1.2,0.8);let j=joint(uv,size,0.006,px);
  base*=(0.94+0.1*rnd(floor(uv/size)))*(1.-0.75*j);
  rough=0.07+0.4*j;shine=0.055;
 }
 case 37u:{ // raised letters
  alpha=smoothstep(0.40,0.60,textureSampleLevel(letters,smooth_,uv,clamp(log2(max(fine*1024.,1.))-0.5,0.,5.)).r);
  metal=0.6;rough=0.35;
 }
 case 4u:{ // sheet metal in tall plates
  let size=vec2f(0.9,2.4);let j=joint(uv+vec2f(0.,0.3),size,0.006,px);
  base*=(0.96+0.06*rnd(floor(uv/size)))*(1.-0.6*j);metal=0.45;rough=0.36;
 }
 case 5u,11u:{ // concrete; in tunnels cast rings
  let c=noise(uv*3.)*0.6+noise(uv*17.)*0.4;
  base*=0.78+0.4*c;rough=0.85;
  if(kind==11u){
   let j=joint(uv,vec2f(1.,40.),0.03,px);base*=1.-0.55*j;
   base*=0.75+0.35*noise(vec2f(uv.x*0.7,uv.y*4.));
  }
 }
 case 6u:{base*=0.95+0.1*noise(uv*6.);rough=0.8;}
 case 7u:{ // glass
  let f=pow(1.-abs(dot(n,v)),4.);
  alpha=0.16+0.6*f;rough=0.06;shine=0.08;base*=0.4;
 }
 case 8u:{ // the tube behind its cover
  glow=base*select(4.4,1.3,scene.misc.w>0.5);
 }
 case 9u:{ // the street
  if(scene.misc.z>0.5){return vec4f(0.);}
  return vec4f(mix(scene.day[1].rgb,scene.day[0].rgb,0.35)*1.7,1.);
 }
 case 10u:{ // glass doors to the street
  let w=fract(uv.x/1.05);let frame=max(step(w,0.05),step(uv.y,0.12))+step(2.15,uv.y)*step(uv.y,2.3);
  let steel=clamp(frame,0.,1.);
  glow=scene.sky.rgb*0.5*(1.-steel)*step(uv.y,2.95)*(0.7+0.3*noise(vec2f(uv.x*0.7,uv.y*1.3)));
  base=mix(vec3f(0.03),vec3f(0.35),steel);rough=0.15;metal=0.3*steel;
 }
 case 12u:{base*=0.6+0.7*noise(uv*9.)*mix(noise(uv*41.),0.5,smoothstep(0.01,0.05,fine));rough=0.9;}
 case 13u:{ // ceiling of narrow slats
  let w=0.1;let x=fract(uv.x/w);let k=1.-smoothstep(0.012,0.04,fine);
  let gap=mix(0.22,smoothstep(0.76,0.82,x),k);
  base*=1.-0.82*gap;
  n=normalize(n+tu*(x-0.38)*0.35*k*step(x,0.78));metal=0.25;rough=0.45;
 }
 case 14u:{rough=0.35;}
 case 15u:{metal=0.75;rough=0.3;base*=0.93+0.12*mix(noise(uv*vec2f(3.,90.)),0.5,smoothstep(0.002,0.006,fine));}
 case 16u:{glow=base*0.62;rough=0.4;}
 case 17u:{rough=0.55;}
 case 18u:{ // wood
  base*=0.72+0.45*noise(vec2f(uv.x*2.2,uv.y*70.)+noise(uv*3.)*2.);rough=0.42;
 }
 case 20u:{ // step of an escalator
  let k=1.-smoothstep(0.003,0.009,px.y);
  let groove=mix(0.5,step(0.5,fract(uv.y/0.0135)),k);
  base*=0.45+0.55*groove;
  metal=0.7;rough=0.4;base*=0.75;
 }
 case 21u:{base*=0.92+0.12*noise(uv*8.);rough=0.5;}
 case 22u:{ // polished stone slabs
  let size=vec2f(0.9,0.62);let row=floor(uv.y/size.y);
  let q=vec2f(uv.x+row*0.45,uv.y);let at=floor(q/size);
  let j=joint(q,size,0.004,px);
  let vein=noise(uv*2.7+rnd(at)*19.)*0.6+noise(uv*11.+rnd(at)*7.)*0.4;
  base*=(0.8+0.36*vein)*(0.93+0.13*rnd(at))*(1.-0.4*j);rough=0.2+0.4*j;
 }
 case 23u:{base*=0.85+0.3*mix(noise(uv*60.),0.5,smoothstep(0.004,0.02,fine));rough=0.8;}
 case 24u:{ // car window
  let f=pow(1.-abs(dot(n,v)),4.);alpha=0.3+0.55*f;base=vec3f(0.01);rough=0.05;shine=0.06;
 }
 case 25u:{alpha=smoothstep(0.32,0.68,textureSampleLevel(letters,smooth_,uv,clamp(log2(max(fine*1024.,1.))-0.5,0.,5.)).r);glow=base*0.9;base*=0.2;}
 case 26u:{let r=max(abs(uv.x),abs(uv.y));if(r>0.96){discard;}glow=base*0.8;}
 case 27u:{let d=max(vec2f(0.),abs(uv)-0.35)/0.65;alpha=0.5*pow(clamp(1.-length(d),0.,1.),1.6);return vec4f(0.,0.,0.,alpha*select(1.,0.7,top));}
 case 28u:{let k=1.-smoothstep(0.01,0.05,px.x);base*=1.+2.2*k*step(fract(uv.x/1.2),0.03);rough=0.38;}
 case 29u:{rough=0.28;shine=0.05;}
 case 30u:{glow=base*1.7;}
 case 46u:{ // polished steel, bent round a column of 0.38 m in 24 facets
  n=normalize(n+tu*(uv.x-0.0496)/0.377);
  metal=0.97;rough=0.13;base*=0.96+0.07*mix(noise(uv*vec2f(160.,1.5)),0.5,smoothstep(0.0015,0.0045,fine));
 }
 case 45u:{ // windows and glass roofs: bars, and the day outside
  let bar=vec2f(1.5,1.2);let d=(0.5-abs(fract(uv/bar)-0.5))*bar;
  let main=(0.5-abs(fract(uv.x/6.)-0.5))*6.;
  let w=max(px,vec2f(0.012));
  let frame=max(max(1.-smoothstep(0.03,0.03+w.x,d.x),1.-smoothstep(0.022,0.022+w.y,d.y)),1.-smoothstep(0.09,0.09+w.x,main));
  // Blurred by the glass: sky, houses and trees along the horizon, ground.
  let g=-v;let round=atan2(g.y,g.x);
  let line=0.02+0.05*noise(vec2f(round*7.,3.))+0.025*noise(vec2f(round*31.,5.))+0.01*noise(vec2f(round*90.,2.));
  let sky=mix(scene.day[1].rgb,scene.day[0].rgb,pow(clamp(g.z,0.,1.),0.55))*(0.92+0.16*noise(vec2f(round*3.,g.z*6.)));
  let leaf=mix(vec3f(0.035,0.055,0.022),vec3f(0.13,0.145,0.08),noise(vec2f(round*40.,g.z*60.))*0.6+noise(vec2f(round*140.,g.z*160.))*0.4)*scene.day[2].rgb;
  let wood=1.-smoothstep(line-0.008,line+0.008,g.z);
  var day=mix(sky,mix(leaf,scene.day[1].rgb,0.12+0.8*scene.day[0].w),wood);
  // Windows of the houses over there after dark.
  let cell=floor(vec2f(round*230.,g.z*190.));let dot_=(fract(vec2f(round*230.,g.z*190.))-0.5)*vec2f(2.2,1.6);
  day+=vec3f(1.,0.62,0.28)*0.5*scene.day[1].w*step(0.93,rnd(cell+7.))*step(max(abs(dot_.x),abs(dot_.y)),0.6)*wood*smoothstep(-0.05,0.,g.z)*(1.-0.8*scene.day[0].w);
  let f=pow(1.-abs(dot(n,v)),4.);
  glow=day*(1.-frame)*(1.-0.6*f);
  base=mix(vec3f(0.012),base,frame);rough=mix(0.08,0.5,frame);shine=0.04;
 }
 default:{}
 }
 // Relief turns the baked light towards or away from the lamps.
 let lead=normalize(in.lead.xyz);
 let turn=mix(1.,(max(dot(n,lead),0.)+0.12)/(max(dot(normalize(in.n),lead),0.)+0.12),in.lead.w*0.85);
 var c=base*(1.-metal*0.8)*(e*turn+beam(p,n))*shut;
 if(!top){
  let f0=mix(vec3f(shine),base*1.35,metal);
  let f=f0+(1.-f0)*pow(clamp(1.-dot(n,v),0.,1.),5.)*(1.-rough)*0.8;
  var s=vec3f(0.);
  let count=select(u32(scene.misc.y),0u,rough>0.7);
  for(var i=0u;i<count;i++){s+=lamp(i,p,n,v,rough);}
  // Rays that leave towards the room see about what lights this spot.
  let r=reflect(-v,n);
  var room=e*(0.35+0.65*smoothstep(-0.6,0.8,r.z))*mix(0.35,1.,metal);
  if(scene.sky.w>0.5&&rough<0.7){
   // Corners the light hardly reaches mirror less, too.
   room=around_(p,r,rough)*clamp(0.35+dot(e,vec3f(0.33))*1.2,0.,1.);
  }
  c+=f*(s*clamp(dot(e,vec3f(0.33))*3.,0.,1.)+room)*shut;
 }else{
  c+=base*metal*e*0.6;
  // Polished steel mirrors the dim room from up there and stands out from the floor.
  if(kind==46u){c*=0.45;}
  // What lies below the player's floor steps back.
  let deep=scene.player.z-p.z;
  c*=1.-0.62*smoothstep(1.2,5.,deep);
 }
 c+=glow;
 if(kind==7u||kind==24u){alpha=clamp(alpha,0.,0.95);}
 return vec4f(c,alpha);
}
struct P {
 @builtin(position) clip:vec4f,
 @location(0) pos:vec3f,
 @location(1) n:vec3f,
 @location(2) uv:vec2f,
 @location(3) light:vec4f,
 @location(4) tint:vec4f,
}
@group(1) @binding(0) var poses:texture_2d<f32>;
@group(1) @binding(1) var cloth:texture_2d<f32>;
@group(1) @binding(2) var cloth_sampler:sampler;
fn unfold(w:f32)->vec3f{
 var p=vec2f(w%32.,floor(w/32.))*(2./31.)-1.;
 let z=1.-abs(p.x)-abs(p.y);
 if(z<0.){p=(1.-abs(p.yx))*sign(p);}
 return vec3f(p,z);
}
@vertex fn vs_person(@builtin(vertex_index) i:u32,@location(0) uv:vec2f,@location(1) at:vec4f,@location(2) pose:vec4f,@location(3) light:vec4f,@location(4) tint:vec4f)->P{
 let a=textureLoad(poses,vec2i(i32(i),i32(pose.x)),0);
 let b=textureLoad(poses,vec2i(i32(i),i32(pose.y)),0);
 let q=mix(a.xyz,b.xyz,pose.z)*pose.w;
 let m=mix(unfold(a.w),unfold(b.w),pose.z);
 // The figures stand along +y and look along +x; turn them to the heading.
 let s=sin(at.w);let c=cos(at.w);
 let r=mat3x3f(vec3f(c,s,0.),vec3f(0.,0.,1.),vec3f(s,-c,0.));
 let w=at.xyz+r*q;
 return P(scene.vp*vec4f(w,1.),w,normalize(r*m),uv,light,tint);
}
@fragment fn fs_person(in:P)->@location(0) vec4f{
 let t=textureSample(cloth,cloth_sampler,in.uv);
 if(t.a<0.35){discard;}
 if(scene.player.w>0.5 && in.pos.z>scene.player.z+scene.misc.x+0.4){discard;}
 let n=normalize(in.n);
 let e=in.light.rgb+scene.sky.rgb*in.light.a+beam(in.pos,n);
 let shade=0.5+0.42*n.z+0.12*n.x;
 // Cloth takes the tint, skin and hair hardly.
 let grey=dot(t.rgb,vec3f(0.3,0.6,0.1));
 let c=mix(t.rgb,grey*in.tint.rgb*2.,in.tint.a);
 let v=normalize(scene.eye.xyz-in.pos);
 let rim=pow(1.-max(dot(n,v),0.),4.)*0.05;
 return vec4f((c*shade+rim)*e*1.15,1.);
}
