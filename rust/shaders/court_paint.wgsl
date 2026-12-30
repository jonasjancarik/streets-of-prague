// Source ground.ts strips hold and shading.ts pPaint. Existing 44B UV stores
// centre-line x/z offset; genuine width is fixed0.12m. eye.w is actual viewport.
// The crossing and road are draped on different triangles. Give markings
// clearance in depth only, without moving the stripe edges or the ground.
fn crossing_depth(clip:vec4<f32>)->f32{
 let raised=clip+camera.view_projection[1]*.045;
 if(raised.w<=0.||clip.w<=0.){return clip.z;}
 return min(clip.z,raised.z*(clip.w/raised.w));
}
fn paint_vertex(position:vec3<f32>,normal:vec3<f32>,colour:vec3<f32>,offset:vec2<f32>,width:f32)->Output{
 var o:Output;let clip=camera.view_projection*vec4(position,1.);
 // The view rotation is orthonormal: the xyz norm of VP's y row is P[1][1].
 let sy=length(vec3(camera.view_projection[0].y,camera.view_projection[1].y,camera.view_projection[2].y));
 let pixel=abs(clip.w)*2./max(sy*asphalt_frame.eye.w,1e-6);
 let p=position+vec3(offset.x,0.,offset.y)*(max(1.,1.6*pixel/width)-1.);
 o.paint_hold=vec4(offset,select(width,0.,width==1.),0.);o.world=p;o.normal=normal;o.color=colour;o.clip=camera.view_projection*vec4(p,1.);
 if(width==.5){o.clip.z=crossing_depth(o.clip);}
 o.view_depth=o.clip.w;return o;
}
// Direct indexed draws retain their order and original 44-byte vertices.
@vertex fn vs_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>,@builtin(instance_index) kind:u32)->Output{
 let family=kind%8u;
 let width=array<f32,8>(.12,.5,.13,.12,1.,.32,.30,.078)[family];
 var o=paint_vertex(p,n,c,select(offset,vec2(0.),family==4u),width);
 // Surveyed paint carries 10 + angle along its up axis.
 if(n.y>2.){
   o.normal=vec3(0.,1.,0.);
   if(kind<8u){
     o.paint_hold.w=n.y;
     // A stripe spanning an asphalt cut carries the direction of the
     // border course and the signed distance to it in its spare up normal.
     if(n.z>=1.){
       let heading=radians(n.z-1.);
       o.normal=vec3(cos(heading),sin(heading),n.x);
       o.paint_hold.w+=10.;
     }
   }
 }
 return o;
}
@vertex fn vs_court(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.12);}
@vertex fn vs_zebra(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.5);}
@vertex fn vs_lane_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.13);}
@vertex fn vs_parking_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.12);}
@vertex fn vs_arrow(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,vec2(0.),1.);}
@vertex fn vs_hatch(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.32);}
@vertex fn vs_taper(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.30);}
@vertex fn vs_cycle(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.078);}
var<private> paint_slope:vec2<f32>=vec2(0.);
// Source pPaint uses the original metre offsets, even on strips widened for distance.
// The alpha is how much of the pixel is paint; it is blended, so edges are a pixel soft.
fn paint_colour(i:Output)->vec4<f32>{
 let section=road_noise(vec2(i.world.x,-i.world.z)/140.);
 var age=.08+.22*smoothstep(.34,.40,section)+.33*smoothstep(.6,.66,section)+.37*smoothstep(.765,.825,section);
 var coverage=1.;
 let p=vec2(i.world.x,-i.world.z);
 // Tyres scrub the paint off in their paths; dirt dulls it along the kerb.
 let street=street_at(p);
 let wheel=(1.-smoothstep(.2,.62,abs(street.lane-.85)))*street.road;
 age=clamp(age+wheel*.24,0.,1.);
let foot=mat2x2<f32>(dpdx(p),dpdy(p));let pixel=length(fwidth(p));let near=1.-smoothstep(.008,.028,pixel);let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
 var c=i.color*vec3(.93,.92,.88)*(.88+.14*road_fbm(p*.35));
 let sheet0=c;
 let wear=smoothstep(.5,.8,road_fbm(p*1.1+vec2(13.))*.7+road_noise(p*4.3)*.3);
 let flaky=smoothstep(.45,.7,road_fbm(p*2.3+vec2(5.)));
 let chips=smoothstep(.55,.7,road_noise(p*34.))*flaky*near;
 let specks=smoothstep(.86,.95,road_noise(p*61.+vec2(7.)))*near;
 c=mix(c,vec3(.3,.3,.29),clamp(wear*.72+chips*.7,0.,.85));c*=1.-specks*.35;
 c=mix(i.color,c,age);
 let sheet=mix(i.color,sheet0,age);
 let bare=vec3(.216,.198,.181);
 let gone=age*.7+.1;
 let cut=i.paint_hold.w>=19.;
 let laid=select(step(9.,i.paint_hold.w),step(0.,i.normal.z),cut);
 let turn=i.paint_hold.w-select(10.,20.,cut);
 let axes=vec2(cos(turn),-sin(turn));
 let stones_uv=vec2(p.x*axes.x-p.y*axes.y,p.x*axes.y+p.y*axes.x);
 let joints=vec3(.11,.105,.1);
 if(asphalt_frame.control.y>.5){
  if(laid>.5){
   // The paint lies on the setts drawn under it: it holds longest on some of them,
   // flakes off in pieces, and is gone from the joints. Where it is gone the paving
   // itself shows, so nothing is painted there. Far off only the mean is left.
   let one=length(foot[0]);let two=length(foot[1]);
   let seen=(1.-smoothstep(.012,.03,min(one,two)))*(1.-smoothstep(.06,.25,max(one,two)));
   c=mix(bare*.76,sheet,clamp(1.11-gone,0.,1.)*.88);
   if(seen>0.){
    let edge=select(vec4(0.,0.,0.,64.),vec4(i.normal.xy,dot(p,i.normal.xy),i.normal.z),cut);
    let bed=setts_at_cut(stones_uv,turn,edge,vec2(0.),mat2x2<f32>(axes,vec2(-axes.y,axes.x)));
    let stone=bed.stone;
    let keep=smoothstep(gone-.45,gone+.45,fract(stone.own.x*17.3+stone.own.z));
    let flakes=road_noise(stones_uv*17.)*.6+road_noise(stones_uv*48.+vec2(3.))*.3+road_noise(stones_uv*130.+vec2(9.))*.1;
    let shoulder=1.-smoothstep(.002,.021,stone.inside);
    let fine=clamp(pixel*18.,.03,.3);let whole=clamp(stone.inside/max(pixel*.7,.0005)+.5,0.,1.);
    coverage=mix(1.,smoothstep(-fine,fine,keep*1.25+shoulder*.2+.05-flakes)*whole,smoothstep(.3,.7,seen));
    if(cut){coverage*=mix(1.,smoothstep(.012,.023,edge.w),seen);}
    c=mix(c,sheet*(.9+.16*stone.own.x)*mix(1.,.8,shoulder),smoothstep(0.,.5,seen));
    let level=1.-smoothstep(.03,.12,max(one,two));
    var slope=((vec2(stone.own.y,stone.own.z)-vec2(.5))*.13-stone.at*1.1)*level-stone.out*(shoulder*shoulder*.9+.05);
    slope=vec2(slope.x*bed.turn.x-slope.y*bed.turn.y,slope.x*bed.turn.y+slope.y*bed.turn.x)*seen;
    paint_slope=vec2(slope.x*axes.x+slope.y*axes.y,slope.y*axes.x-slope.x*axes.y);
   }
  }
 }else{
   let row=floor(stones_uv.y/.14);
   let f=fract(stones_uv/vec2(.17,.14)+vec2(fract(row*.5),0.));
   let e=min(f,vec2(1.)-f)*vec2(.17,.14);
   let d=1.-smoothstep(.034,.119,pixel);
   let own=road_hash(floor(stones_uv/vec2(.17,.14)+vec2(fract(row*.5),0.)));
   let left=mix(1.-gone*.8,smoothstep(gone-.3,gone+.3,own),d);
   c=mix(c,mix(bare*.9,sheet,left),laid);
   c=mix(c,joints,(1.-smoothstep(.004,.02,min(e.x,e.y)))*.9*d*laid);
 }
 if(asphalt_frame.control.y*asphalt_frame.control.w>.5){
   let mid=1.-smoothstep(.04,.14,pixel);
   let stone=textureSample(asphalt_scan,asphalt_sampler,p*1.4/4.).r;
   c=mix(c,c*vec3(.5,.5,.49),(1.-smoothstep(.4,.48,stone))*(near*.6+.4));
   let film=road_noise(p*.6+vec2(31.));
   c=mix(c,vec3(.36,.35,.33),(.35*smoothstep(.3,.8,film)+.12)*age);
   let q=vec2(dot(p,vec2(.8,.6)),dot(p,vec2(-.6,.8)));
   let smear=smoothstep(.62,.82,road_noise(q*vec2(.35,6.)+vec2(7.)))*smoothstep(.45,.75,film);
   c=mix(c,vec3(.06,.06,.065),smear*.55*mid*age);
   let off=length(i.paint_hold.xy);
   // Evaluate derivatives before the per-fragment paint test.
   let across=max(length(vec2(dpdx(off),dpdy(off))),.0004);
   if(i.paint_hold.z>0.){
     let edge=max(0.,i.paint_hold.z*.5-off);
     let local_wear=smoothstep(.2,.7,road_noise(p*.13+vec2(57.)));
     // Two turned noises, so the chips show no square cells.
     let chip=smoothstep(.55,.68,road_noise(q*19.+vec2(11.))*.45+road_noise(p*37.)*.33+road_noise(q*83.+vec2(5.))*.22);
     let fleck=smoothstep(.5,.75,road_noise(q*71.+vec2(3.)));
     let eaten=min((local_wear*.008+chip*(local_wear*.045+.01)+fleck*.007)*mid*age,i.paint_hold.z*.2);
     coverage*=clamp((edge-eaten)/across+mix(1.,.5,clamp(eaten/across*2.,0.,1.)),0.,1.);
     // Laid two or three millimetres thick: the rim is rounded and holds the dirt.
     let rim=edge-eaten;let shown=1.-smoothstep(.0012,.005,across);
     paint_slope-=vec2(i.paint_hold.x,-i.paint_hold.y)/max(off,.001)*(1.-smoothstep(0.,.007,rim))*.45*shown;
     c=mix(c,c*vec3(.7,.68,.65),(1.-smoothstep(.0,.012,rim))*shown*.7);
     let thin=(1.-smoothstep(eaten,eaten+.04,edge))*mid;
     c=mix(c,vec3(.33,.33,.32),thin*.6*age);
   }
 }
 // Cars pull in and out over the edge of a parking lane and grind the line away there.
 let parked=smoothstep(.15,.6,street.busy)*street.road*(1.-laid);
 if(parked>0.&&asphalt_frame.control.w>.5){
   let tyre=smoothstep(.56,.74,road_noise(p*1.55+vec2(83.))*.8+road_noise(p*5.1+vec2(3.))*.2)*parked;
   let r=vec2(dot(p,vec2(.8,.6)),dot(p,vec2(-.6,.8)));let crumbs=road_noise(r*29.+vec2(11.))*.38+road_noise(p*67.)*.32+road_noise(r*151.+vec2(3.))*.3;let soft=clamp(pixel*20.,.09,.5);
   let left=mix(1.-smoothstep(.5-soft,.5+soft,tyre*.75+.72-crumbs-.4),1.-tyre*.55,smoothstep(.01,.03,pixel));
   coverage*=left;c=mix(c,c*vec3(.8,.79,.78),parked*(.35+.4*tyre));
 }
 var scrubbed=0.;
 if(wheel>.02&&asphalt_frame.control.y*asphalt_frame.control.w>.5){
   // What is left between the bare stones of the surface.
   let bare=road_noise(p*21.+vec2(47.))*.55+road_noise(p*5.3+vec2(29.))*.45;
   let seen=1.-smoothstep(.01,.035,pixel);
   scrubbed=smoothstep(.55-.4*wheel*age,1.-.3*wheel*age,bare)*.95;
   let gaps=mix(.5,road_noise(p*61.+vec2(23.)),1.-smoothstep(.006,.016,pixel));
   let gone=mix(scrubbed,smoothstep(.62-scrubbed*.5,.72-scrubbed*.5,gaps)*step(.02,scrubbed),1.-smoothstep(.006,.016,pixel));
   c=mix(c,vec3(.15,.15,.153),mix(wheel*age*.4,gone*.92*smoothstep(.0028,.005,pixel),seen));
 }
 if(asphalt_frame.control.y*asphalt_frame.control.w>.5&&pixel<.006&&laid<.5){
   // Paint goes from the top of the stones first and stays in the hollows.
   let stone=asphalt_chip(p);let k=1.-smoothstep(.002,.006,pixel);
   let worn=max(age*(.08+.4*wear),scrubbed);
   coverage*=1.-smoothstep(-.04,.04,worn-stone.own.z)*smoothstep(-.04-pixel*20.,.04+pixel*20.,stone.inside+.3*step(.6,scrubbed)-.12)*smoothstep(.2,.6,k);
   c*=1.-(1.-smoothstep(0.,.3,stone.inside))*.1*k;
   c*=1.+(stone.own.x-.5)*.14*k;
 }
 c*=1.-.22*street.road*(1.-smoothstep(.05,.7,street.kerb));
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;
 let grit2=textureSample(asphalt_grit,asphalt_noise_sampler,(p+vec2(41.))/512.).rg;
 let before_grit=c;
 if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg)*(1.-grit2.x*.22)*(1.-grit2.y*.12*dg);}
 return vec4(mix(before_grit,c,age),coverage);
}
fn decorated_ground(i:Output,c0:vec3<f32>,front:bool)->vec4<f32>{
 var c=c0;let p=vec2(i.world.x,-i.world.z);let pixel=length(fwidth(p));let dr=1.-smoothstep(.024,.084,pixel);
 c*=source_ground_relief(p);let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c=wet_ground(c,p,street_at(p),wet,wet,.74,0.,pixel);shine=(.1+.4*wet_pool)*wet;}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*(.15+.85*w.z)*1.15);let snow=vec3(.78,.8,.84)*(.94+.06*road_noise(p*4.));c=mix(c,mix(snow*vec3(.72,.7,.68),snow,w.z*w.z),cover);shine*=1.-cover;wet_covered(cover);}
 let grain=(vec2(road_noise(p*83.),road_noise(p*83.+vec2(7.)))-vec2(.5))*.22*(1.-smoothstep(.003,.012,pixel))*asphalt_frame.control.y*(1.-.6*wet);
 let face=normalize(select(-i.normal,i.normal,front));var normal=face;
 // Paint on setts keeps the tilt of the stones under it.
 normal=ground_tilt(normal,paint_slope);
 normal=ground_tilt(normal,grain);c=source_dig_colour(c,i.world,true);var lit=ground_finish(c,normal,face,i.world,mix(.6,.26,wet),shine);lit=wet_light(lit,normal,i.world);return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
@fragment fn fs_court(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let coat=paint_colour(i);
 var ground=i;
 if(i.paint_hold.w>=19.){ground.normal=vec3(0.,1.,0.);}
 let lit=decorated_ground(ground,coat.rgb,front);
 if(coat.a<.004){discard;}
 return vec4(lit.rgb,coat.a);
}
// Source laying angle is a genuine per-piece attribute. It has a dedicated
// varying, never a fake normal or another vertex/storage/bind layout.
struct TactileOutput{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) colour:vec3<f32>,@location(2) lay:f32,@location(3) view_depth:f32};
@vertex fn vs_tactile(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) uv:vec2<f32>)->TactileOutput{var o:TactileOutput;o.world=p;o.colour=c;o.lay=uv.x;o.clip=camera.view_projection*vec4(p,1.);o.clip.z=crossing_depth(o.clip);o.view_depth=o.clip.w;return o;}
// Blocks of 20 cm, each from its own batch, with trodden dust between and on the studs.
fn tactile_colour(i:TactileOutput,studs:bool)->vec3<f32>{let p=vec2(i.world.x,-i.world.z);let q=vec2(cos(i.lay)*p.x+sin(i.lay)*p.y,-sin(i.lay)*p.x+cos(i.lay)*p.y);let row=floor(q.y/.2);let f=vec2(q.x/.2+.5*(row-2.*floor(row*.5)),q.y/.2);let b=fract(f);let edge=min(b,vec2(1.)-b)*.2;let tile=min(edge.x,edge.y);let wide=length(fwidth(q));let d=1.-smoothstep(.012,.042,wide);let one=1.-smoothstep(.08,.3,wide);
 let batch=road_noise(floor(f)*3.7+vec2(.37,.61));let patches=road_fbm(q*1.1+vec2(5.));var c=i.colour*mix(1.,.72+.56*batch,one)*(.86+.28*patches);
 var relief=0.;var top=0.;if(studs){let xy=fract(q/.05)-vec2(.5);let r=length(xy);top=smoothstep(.29,.21,r);relief=top*(.1+.1*(xy.y-xy.x)/.3)-.2*smoothstep(.38,.28,r)*(1.-top);}else{let r=abs(fract(q.y/.05)-.5)*2.;top=smoothstep(.55,.3,r);relief=.12*top-.16*smoothstep(.7,.95,r);}
 let dust=clamp(.16+.5*(patches-.35)+.22*top*d,0.,.55);c=mix(c,vec3(.235,.205,.18),dust);
 let joint=1.-smoothstep(.0025,.0025+max(wide,.004),tile);c*=1.-.42*joint*one;return c*(1.+relief*d);}
fn tactile_ground(i:TactileOutput,front:bool,studs:bool)->vec4<f32>{var o:Output;o.clip=i.clip;o.world=i.world;o.normal=vec3(0.,1.,0.);o.color=i.colour;o.view_depth=i.view_depth;return decorated_ground(o,tactile_colour(i,studs),front);}
@fragment fn fs_tactile_studs(i:TactileOutput,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tactile_ground(i,front,true);}
@fragment fn fs_tactile_ribs(i:TactileOutput,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tactile_ground(i,front,false);}
