// Source ground.ts strips hold and shading.ts pPaint. Existing 44B UV stores
// centre-line x/z offset; genuine width is fixed0.12m. eye.w is actual viewport.
fn paint_vertex(position:vec3<f32>,normal:vec3<f32>,colour:vec3<f32>,offset:vec2<f32>,width:f32)->Output{
 var o:Output;let clip=camera.view_projection*vec4(position,1.);
 // The view rotation is orthonormal: the xyz norm of VP's y row is P[1][1].
 let sy=length(vec3(camera.view_projection[0].y,camera.view_projection[1].y,camera.view_projection[2].y));
 let pixel=abs(clip.w)*2./max(sy*asphalt_frame.eye.w,1e-6);
 let p=position+vec3(offset.x,0.,offset.y)*(max(1.,1.6*pixel/width)-1.);
 o.paint_hold=vec4(offset,select(width,0.,width==1.),0.);o.world=p;o.normal=normal;o.color=colour;o.clip=camera.view_projection*vec4(p,1.);o.view_depth=o.clip.w;return o;
}
// Direct indexed draws retain their order and original 44-byte vertices.
@vertex fn vs_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>,@builtin(instance_index) kind:u32)->Output{
 let family=kind%8u;
 let width=array<f32,8>(.12,.5,.13,.15,1.,.32,.30,.078)[family];
 var o=paint_vertex(p,n,c,select(offset,vec2(0.),family==4u),width);
 // Surveyed paint carries 10 + angle along its up axis.
 if(n.y>2.){
   o.normal=vec3(0.,1.,0.);
   if(kind<8u){o.paint_hold.w=n.y;}
 }
 return o;
}
@vertex fn vs_court(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.12);}
@vertex fn vs_zebra(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.5);}
@vertex fn vs_lane_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.13);}
@vertex fn vs_parking_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.15);}
@vertex fn vs_arrow(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,vec2(0.),1.);}
@vertex fn vs_hatch(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.32);}
@vertex fn vs_taper(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.30);}
@vertex fn vs_cycle(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.078);}
@group(1) @binding(5) var paint_stone:texture_2d<f32>;
// Source pPaint uses the original metre offsets, even on strips widened for distance.
// Defer edge discard until after all derivative-dependent lighting and texture reads.
fn paint_colour(i:Output)->vec4<f32>{
 let section=road_noise(vec2(i.world.x,-i.world.z)/140.);
 let age=.04+.19*smoothstep(.34,.40,section)+.35*smoothstep(.6,.66,section)+.42*smoothstep(.765,.825,section);
 var coverage=1.;
 let p=vec2(i.world.x,-i.world.z);let pixel=length(fwidth(p));let near=1.-smoothstep(.008,.028,pixel);let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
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
 let laid=step(9.,i.paint_hold.w);
 let turn=i.paint_hold.w-10.;
 let axes=vec2(cos(turn),-sin(turn));
 let stones_uv=vec2(p.x*axes.x-p.y*axes.y,p.x*axes.y+p.y*axes.x);
 let joints=vec3(.11,.105,.1);
 if(asphalt_frame.control.y>.5){
   let scan=textureSample(paint_stone,asphalt_sampler,stones_uv/2.5);
   let jw=road_noise(stones_uv*9.+vec2(31.))*.22+.12;
   let joint=1.-smoothstep(jw-.04,jw+.04,scan.a);
   let keep=smoothstep(gone-.45,gone+.45,(scan.a-.5)*2.);
   let flakes=road_noise(stones_uv*17.)*.6+road_noise(stones_uv*48.+vec2(3.))*.3+road_noise(stones_uv*130.+vec2(9.))*.1;
   let edge=smoothstep(.05,.18,length(scan.gb-vec2(.5)));
   let flaked=smoothstep(-.04,.04,keep*1.25-flakes+edge*.35+.05);
   let left=mix(keep,flaked,1.-smoothstep(.03,.105,pixel));
   let coat=sheet*(1.+(scan.r-.5)*.2);
   c=mix(c,mix(bare*((scan.r-.5)*1.72+.9),coat,left),laid);
   c=mix(c,joints,max(1.-smoothstep(.33,.43,scan.r),joint)*.9*laid);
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
   if(i.paint_hold.z>0.){
     let edge=max(0.,i.paint_hold.z*.5-length(i.paint_hold.xy));
     let local_wear=smoothstep(.2,.7,road_noise(p*.13+vec2(57.)));
     let chip=smoothstep(.58,.66,road_noise(p*16.+vec2(11.)));
     let fleck=smoothstep(.55,.62,road_noise(p*47.+vec2(3.)));
     let eaten=(local_wear*.008+chip*(local_wear*.045+.01)+fleck*.01)*mid*age;
     coverage=step(eaten,edge);
     let thin=(1.-smoothstep(eaten,eaten+.04,edge))*mid;
     c=mix(c,vec3(.33,.33,.32),thin*.6*age);
   }
 }
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;
 let grit2=textureSample(asphalt_grit,asphalt_noise_sampler,(p+vec2(41.))/512.).rg;
 let before_grit=c;
 if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg)*(1.-grit2.x*.22)*(1.-grit2.y*.12*dg);}
 return vec4(mix(before_grit,c,age),coverage);
}
fn decorated_ground(i:Output,c0:vec3<f32>,front:bool)->vec4<f32>{
 var c=c0;let p=vec2(i.world.x,-i.world.z);let pixel=length(fwidth(p));let dr=1.-smoothstep(.024,.084,pixel);
 c*=source_ground_relief(p);let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c*=mix(1.,.6,wet);let puddle=smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35)*smoothstep(.35,.9,wet);shine=(.1+.4*puddle)*wet;c*=1.-.35*puddle;if(w.w>.01){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*dr*puddle;}}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*(.15+.85*w.z)*1.15);let snow=vec3(.78,.8,.84)*(.94+.06*road_noise(p*4.));c=mix(c,mix(snow*vec3(.72,.7,.68),snow,w.z*w.z),cover);shine*=1.-cover;}
 var normal=normalize(select(-i.normal,i.normal,front));
 if(asphalt_frame.control.y>.5){
   let axes=vec2(cos(i.paint_hold.w-10.),-sin(i.paint_hold.w-10.));
   let uv=vec2(p.x*axes.x-p.y*axes.y,p.x*axes.y+p.y*axes.x);
   let xy=(textureSample(paint_stone,asphalt_sampler,uv/2.5).gb-vec2(.5))*1.5;
   let world=vec2(dot(xy,axes),xy.y*axes.x-xy.x*axes.y);
   normal=normalize(normal+vec3(world.x,0.,-world.y)*abs(normal.y)*step(9.,i.paint_hold.w));
 }
 c=source_dig_colour(c,i.world,true);var lit=source_ground_lit(c,normal,i.world,shine);let slant=1.-max(normalize(asphalt_frame.eye.xyz-i.world).y,0.);let s2=slant*slant;lit+=source_wet_mirror(i.world,shine)*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
@fragment fn fs_court(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{let coat=paint_colour(i);let lit=decorated_ground(i,coat.rgb,front);if(coat.a<.5){discard;}return lit;}
// Source laying angle is a genuine per-piece attribute. It has a dedicated
// varying, never a fake normal or another vertex/storage/bind layout.
struct TactileOutput{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) colour:vec3<f32>,@location(2) lay:f32,@location(3) view_depth:f32};
@vertex fn vs_tactile(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) uv:vec2<f32>)->TactileOutput{var o:TactileOutput;o.world=p;o.colour=c;o.lay=uv.x;o.clip=camera.view_projection*vec4(p,1.);o.view_depth=o.clip.w;return o;}
fn tactile_colour(i:TactileOutput,studs:bool)->vec3<f32>{let p=vec2(i.world.x,-i.world.z);let q=vec2(cos(i.lay)*p.x+sin(i.lay)*p.y,-sin(i.lay)*p.x+cos(i.lay)*p.y);let f=q/.4;let shift=step(1.,f.y-floor(f.y/2.)*2.)*.5;let b=fract(f+vec2(shift,0.));let edge=min(b,vec2(1.)-b)*.4;let tile=min(edge.x,edge.y);let d=1.-smoothstep(.012,.042,length(fwidth(q)));var c=i.colour*(.92+.1*road_fbm(q*3.));c*=mix(.86,1.,smoothstep(.004,.012,tile));var relief=0.;if(studs){let xy=fract(q/.06)-vec2(.5);let r=length(xy);let top=smoothstep(.27,.2,r);relief=top*(.12+.1*(xy.y-xy.x)/.3)-.14*smoothstep(.36,.27,r)*(1.-top);}else{let r=abs(fract(q.y/.075)-.5)*2.;relief=.14*smoothstep(.55,.25,r)-.1*smoothstep(.75,.95,r);}return c*(1.+relief*d);}
fn tactile_ground(i:TactileOutput,front:bool,studs:bool)->vec4<f32>{var o:Output;o.clip=i.clip;o.world=i.world;o.normal=vec3(0.,1.,0.);o.color=i.colour;o.view_depth=i.view_depth;return decorated_ground(o,tactile_colour(i,studs),front);}
@fragment fn fs_tactile_studs(i:TactileOutput,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tactile_ground(i,front,true);}
@fragment fn fs_tactile_ribs(i:TactileOutput,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tactile_ground(i,front,false);}
