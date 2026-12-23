// Chimneys, roof windows, small dormers, dishes, sweeps' walkways and snow guards: shared
// shapes from assets/roof-fittings/build.py, fitted to each place by one instance each.
// Joined after native_roof_clutter.wgsl. Instance: position the origin, normal the x axis,
// uv the half sizes, detail (seed, parts shown, kind, warmth); facade is the roof round a
// chimney (ridge above the origin, ridge along z, fall towards -z and +z), or a window's normal.
const RF_BRICK=0.;const RF_SLAB=1.;const RF_CLAY=2.;const RF_STEEL=3.;const RF_SOOT=4.;const RF_FLASHING=5.;const RF_TIMBER=6.;
const RF_IRON=7.;const RF_GLASS=8.;const RF_FRAME=9.;const RF_PAINT=10.;const RF_RUBBER=11.;const RF_SHEET=12.;const RF_WALL=13.;
// From assets/roof-fittings/flat.py: opal sheet, solar cells, a fan's wire guard, louvres, a cooler's fins, pale plastic, warning yellow.
const RF_OPAL=14.;const RF_CELL=15.;const RF_FAN=16.;const RF_LOUVRE=17.;const RF_COIL=18.;const RF_PLASTIC=19.;const RF_YELLOW=20.;
@vertex fn vs_fitting(@location(0) origin:vec3<f32>,@location(4) axis:vec3<f32>,@location(3) tint:vec3<f32>,@location(6) size:vec2<f32>,
 @location(1) roof:vec4<f32>,@location(2) spec:vec4<f32>,@location(5) sky:f32,
 @location(7) anchor:vec4<f32>,@location(8) offset:vec4<f32>,@location(9) shape:vec4<f32>,@location(10) kind:vec4<u32>)->Output{
 var out:Output;let window=abs(spec.z-1.)<.5;
 let up=select(vec3(0.,1.,0.),roof.xyz,window);let front=cross(axis,up);
 let part=u32(anchor.w+.5);let shown=part==0u||((u32(spec.y+.5)>>part)&1u)==1u;
 var z=offset.z+anchor.z*size.y;if(anchor.z>1.5){z=offset.z+clamp(roof.y,-size.y,size.y);}
 var y=offset.y;var n=shape.xyz;
 if(anchor.y>1.5){z=offset.z-offset.y/max(roof.w,.05);}
 else if(anchor.y>.5){
  let away=z-roof.y;let fall=select(roof.z,roof.w,away>0.);y+=roof.x-fall*abs(away);
  if(n.y>.9){n=vec3(n.x,1.,fall*sign(away));}
 }
 let at=vec3(anchor.x*size.x+offset.x,y,z);n=normalize(n);
 let world=origin+axis*at.x+up*at.y+front*at.z;let turned=normalize(axis*n.x+up*n.y+front*n.z);
 out.world=(transforms.model*vec4(world,1.)).xyz;
 // The guard's rings are counted from the middle of its own fan.
 out.facade=vec4(select(at,offset.xyz,kind.x==16u),f32(kind.x));out.color=vec4(tint,spec.x);
 // Glass wants to know where it is seen from; everything else which way it faces.
 let eye=camera.eye.xyz-out.world;let glass=f32(kind.x)==RF_GLASS;
 out.detail=select(vec4(offset.w,n.x,n.z,spec.w),vec4(dot(eye,axis),dot(eye,up),dot(eye,front),size.x+floor(size.y*64.)*4.),glass);
 let first=normalize((transforms.view*vec4(transforms.geometry_normal*turned,0.)).xyz);
 out.geometry_normal=normalize((vec4(first,0.)*transforms.view).xyz);out.sky=sky;
 out.view_position=(transforms.view*transforms.model*vec4(world,1.)).xyz;
 out.clip=transforms.projection*vec4(out.view_position,1.);
 if(!shown){out.clip=vec4(2.,2.,2.,1.);}
 return out;
}
struct Finish {base:vec3<f32>,tilt:vec2<f32>,rough:f32,metal:f32,ao:f32};
fn rf_hash(p:vec2<f32>,seed:f32)->f32{return lm_hash12(p+vec2(floor(seed*97.)*1.7,floor(seed*61.)*2.3));}
// Bricks 29 by 14 by 6.5 cm in lime mortar, a course of stretchers and a course of headers.
fn rf_brick(p:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,pixel:f32,tint:vec3<f32>,seed:f32)->Finish{
 let near=1.-smoothstep(.02,.07,pixel);let fine=1.-smoothstep(.004,.014,pixel);
 let row=floor(p.y/.075);let header=row-2.*floor(row*.5);let long_=mix(.30,.15,header);
 let q=vec2(p.x/long_+header*.25+.5*step(2.,row-4.*floor(row*.25)),p.y/.075);let one=vec2(floor(q.x),row);let f=fract(q);
 let h=vec3(rf_hash(one,seed),rf_hash(one+vec2(13.1),seed),rf_hash(one+vec2(41.7),seed));
 let g=wall_scan(SANDSTONE,p*1.7+h.xy*3.,dx*1.7,dy*1.7);let mortar_scan=wall_scan(LIME,p*1.3,dx*1.3,dy*1.3);
 // Hand-made edges wander a little, and a few joints have lost their mortar.
 let wander=(vec2(vnoise(p*31.+h.xy*9.),vnoise(p*27.+h.yz*5.))-.5)*.0055;
 let e=vec2((min(f.x,1.-f.x))*long_,(min(f.y,1.-f.y))*.075)+wander;let edge=min(e.x,e.y)-.0052;
 let joint=1.-smoothstep(-.0012-pixel*.5,.0022+pixel*.5,edge);
 let burnt=smoothstep(.80,.97,h.x);let pale=smoothstep(.82,.95,h.y);
 let clay=mix(vec3(dot(tint,vec3(.33))),tint,.84)*.92;var c=clay*mix(.72,1.28,h.z)*mix(vec3(1.),vec3(1.10,.95,.86),h.y-.5);
 c=mix(c,c*vec3(.50,.47,.52),burnt*.85);c=mix(c,vec3(.36,.24,.16),pale*.4);c*=mix(1.,g.tone,.75);
 // Salts bloom white across some faces.
 c=mix(c,vec3(.42,.39,.35),smoothstep(.60,.86,vnoise(p*vec2(5.,8.)+vec2(seed*31.)))*.30);
 let deep=smoothstep(.70,.95,rf_hash(one+vec2(77.),seed));let lime=vec3(.40,.37,.32)*mortar_scan.tone*mix(1.,.42,deep);
 let mean=mix(clay*.95,vec3(.34,.31,.27),.22);
 var o=Finish(mix(mean,mix(c,lime,joint),near),g.slope*.8*(1.-joint)*fine,.86,0.,1.-.35*joint*deep*near);
 let toward=vec2(select(1.,-1.,f.x<.5)*step(e.x,e.y),select(1.,-1.,f.y<.5)*step(e.y,e.x));
 o.tilt+=toward*(1.-smoothstep(.0,.007,abs(edge)))*mix(.35,.7,deep)*fine+(h.xy-.5)*.05*near;
 return o;
}
// Lime render: patched, cracked, and fallen from the bricks where frost got behind it.
fn rf_render(p:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,pixel:f32,tint:vec3<f32>,seed:f32,wear:f32)->Finish{
 let g=wall_scan_broad(RENDER,p,dx,dy,seed*40.);let fine=1.-smoothstep(.006,.02,pixel);let near=1.-smoothstep(.03,.09,pixel);
 let cloud=vnoise(p*1.9+vec2(seed*57.));let small=vnoise(p*7.3+vec2(seed*23.));
 var c=tint*mix(1.,g.tone,.9)*(.80+.36*cloud);
 // A mason's later patch, smoother and greyer.
 let mend=smoothstep(.60,.63,vnoise(p*1.25+vec2(seed*91.,3.))+(small-.5)*.10)*step(.35,fract(seed*13.7));
 c=mix(c,vec3(dot(c,vec3(.33)))*vec3(1.04,1.,.94)*.86,mend*.8);
 var o=Finish(c,g.slope*mix(1.1,.5,mend)*fine,.88,0.,1.);
 let loss=vnoise(p*2.3+vec2(seed*71.,9.))*.62+vnoise(p*8.7+vec2(4.,seed*33.))*.27+vnoise(p*29.)*.11;
 let limit=mix(.80,.57,wear);let bare=smoothstep(limit,limit+.012+pixel,loss);
 if(bare>0.){
  let b=rf_brick(p,dx,dy,pixel,vec3(.235,.085,.050),seed+.37);let lip=smoothstep(limit,limit+.012,loss)*(1.-smoothstep(limit+.012,limit+.05,loss));
  o.base=mix(o.base,b.base*mix(1.,.55,lip*near),bare);o.tilt=mix(o.tilt,b.tilt,bare);o.rough=.9;
 }
 let crack=abs(vnoise(p*vec2(1.7,1.1)+vec2(seed*19.))-.5+(small-.5)*.09);
 o.base*=1.-.42*(1.-smoothstep(.002,.006+pixel*.35,crack))*(1.-bare)*step(.45,fract(seed*7.9))*near;
 return o;
}
fn rf_metal(p:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,pixel:f32,base:vec3<f32>,seed:f32,rust:f32,metal:f32)->Finish{
 let g=wall_scan(METAL,p+vec2(seed*5.),dx,dy);let near=1.-smoothstep(.03,.12,pixel);
 let run=vnoise(vec2(p.x*19.+seed*37.,p.y*1.7))*.6+vnoise(p*vec2(5.3,2.1)+vec2(seed*11.))*.4;
 let eaten=smoothstep(.78-.5*rust,.92-.35*rust,run*.7+g.last*.5)*rust;
 var c=base*mix(1.,g.tone,.6)*(.86+.28*run);c=mix(c,mix(vec3(.115,.042,.018),vec3(.21,.088,.034),g.tone*.5),eaten);
 c=mix(c,vec3(.36,.36,.34),smoothstep(.62,.88,run)*(1.-eaten)*.22*step(.3,metal));
 return Finish(c,(g.slope*.5+(vec2(vnoise(p*6.+seed*9.),vnoise(p*6.+vec2(5.,seed*3.)))-.5)*.10)*near,mix(.44+.2*run,.9,eaten),metal*(1.-eaten),1.);
}
// What stands on flat roofs; `p` in metres on the piece, `s` on the surface.
fn rf_flat(kind:f32,p:vec3<f32>,s:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,pixel:f32,tint:vec3<f32>,seed:f32)->Finish{
 let grime=vnoise(s*2.3+vec2(seed*41.))*.65+vnoise(s*9.1+vec2(seed*17.))*.35;let fine=1.-smoothstep(.004,.02,pixel);
 if(kind<14.5){
  // Twin-wall sheet: faint ribs along the vault, yellowed by the sun, dirt washed to the foot.
  let rib=.5+.5*cos(p.x*6.2832/.032);let aged=mix(vec3(.60,.62,.60),vec3(.56,.52,.39),smoothstep(.35,.95,fract(seed*7.3)));
  let foot=smoothstep(.62,.36,p.y+(grime-.5)*.14);
  return Finish(aged*mix(1.,.94+.10*rib,fine)*(.80+.30*grime)*mix(1.,.55,foot),vec2((rib-.5)*.05*fine,0.),.34,0.,1.);
 }
 if(kind<15.5){
  // Six cells across, each cut twice by its pale busbars; the backing shows between them.
  let cell=abs(fract(vec2(s.x,s.y)/.158+vec2(.5))-.5)*.158;let bar=abs(fract(s.x/.0527+.5)-.5)*.0527;
  let near=1.-smoothstep(.01,.05,pixel);let gap=1.-smoothstep(.0012,.0022+pixel,min(cell.x,cell.y));let wire=(1.-smoothstep(.0005,.0012+pixel,bar))*fine;
  let one=floor(s/.158+vec2(.5));let own=.86+.28*rf_hash(one,seed);
  var c=mix(vec3(.006,.010,.026),tint*.35,.35)*own;c=mix(c,vec3(.16,.17,.19),gap*.55*near+.035*(1.-near));c=mix(c,vec3(.22,.23,.25),wire*.5);
  // Dust that the rain leaves along the lower frame, and what the pigeons add.
  let spot=floor(s/.46);let place=(spot+vec2(.25)+.5*vec2(rf_hash(spot,seed+.3),rf_hash(spot,seed+.7)))*.46;
  let ragged=length(s-place)*(1.25-.5*vnoise(s*83.));let size=.006+.012*rf_hash(spot,seed+.1);
  let drop=(1.-smoothstep(size*.7,size,ragged))*step(rf_hash(spot,seed),.22);
  c=mix(c,vec3(.19,.17,.14),.03+.10*grime*smoothstep(.10,.75,p.z));c=mix(c,vec3(.42,.41,.37),drop*.7*near);
  return Finish(c,vec2(0.),mix(.10,.55,drop*near),0.,1.);
 }
 if(kind<16.5){
  // Concentric wires on six spokes. Far off they and the blades below merge into one grey.
  let r=length(p.xz);let ring=abs(fract(r/.034)-.5)*.034;let a=atan2(p.z,p.x);let spoke=abs(fract(a/1.0472)-.5)*1.0472*r;
  let wire=min(ring,spoke);let far=smoothstep(.012,.030,pixel);
  if(far<.99&&wire>.0021+pixel*.5&&r>.05){if(far<fract(seed*7.+rf_hash(floor(p.xz*900.),seed))){discard;}}
  let blade=smoothstep(.15,.75,.5+.5*sin(a*5.+r*5.+seed*6.));let hub=1.-smoothstep(.08,.095,r);
  return Finish(mix(vec3(.30,.31,.31),mix(mix(vec3(.020),vec3(.075,.077,.08),blade),vec3(.34),hub),far),vec2(0.),.5,.2*(1.-far),1.);
 }
 if(kind<17.5){
  // Slats 55 mm apart: lit on the lip, dark in the throat.
  let f=fract(p.y/.055);let near=1.-smoothstep(.015,.05,pixel);let lip=smoothstep(.52,.62,f)*(1.-smoothstep(.93,1.,f));
  let c=mix(tint*.42,mix(vec3(.016),tint*(.62+.45*f),lip),near)*(.78+.35*grime);
  return Finish(c,vec2(0.,-.55*lip*near),.55,.1,mix(1.,mix(.35,1.,lip),near));
 }
 if(kind<18.5){
  // Aluminium fins two millimetres apart behind a grid of wire, combed flat here and there.
  let grid=min(abs(fract(s.x/.05)-.5),abs(fract(s.y/.05)-.5))*.05;let near=1.-smoothstep(.006,.02,pixel);
  let dent=smoothstep(.62,.72,vnoise(s*vec2(9.,13.)+vec2(seed*29.)));let lint=smoothstep(.35,.9,grime);
  var c=mix(vec3(.055,.058,.060),vec3(.13,.135,.14),dent*.7);c=mix(c,vec3(.105,.095,.080),lint*.45);
  c=mix(c,vec3(.27,.27,.26),(1.-smoothstep(.0012,.0022+pixel*.6,grid))*near);
  return Finish(c,vec2((vnoise(vec2(s.x*420.,s.y*3.))-.5)*.5*near,0.),.55,.35,1.);
 }
 if(kind<19.5){
  let g=wall_scan(METAL,s+vec2(seed*3.),dx,dy);let streak=smoothstep(.45,.85,vnoise(vec2(s.x*23.+seed*31.,s.y*1.3)));
  return Finish(mix(vec3(.52,.52,.49),vec3(.47,.43,.33),fract(seed*5.7)*.7)*(.80+.26*grime)*mix(1.,g.tone,.35)*(1.-.28*streak),g.slope*.25*fine,.5,0.,1.);
 }
 return Finish(vec3(.55,.36,.02)*(.7+.4*grime),vec2(0.),.5,0.,1.);
}
// The room under a roof window: a lined shaft, then a dim room, or a blind.
fn rf_glass(p:vec3<f32>,eye:vec3<f32>,half_:vec2<f32>,upright:bool,seed:f32,night:f32)->vec4<f32>{
 let into=-normalize(eye);var q=p.xz;var d=vec3(into.x,-into.y,into.z);var h=half_-vec2(.07);
 if(upright){q=vec2(p.x,p.y-.61);d=vec3(into.x,-into.z,into.y);h=vec2(.37,.41);}
 let k=max(d.y,.08);let deep=.30;let wall=(h-q*sign(d.xz))/max(abs(d.xz),vec2(1e-4));let hit=min(wall.x,wall.y);let floor_=deep/k;
 let lamp=step(1.-night*.55,fract(seed*17.3))*step(.01,night);
 let shaft=vec3(.34,.32,.29)*(1.-.75*clamp(hit*k/deep,0.,1.));
 let far=q+d.xz*(floor_*3.2);let boards=vec3(.075,.050,.032)*(.55+.9*lm_noise(vec2(far.x*7.,far.y*.9)+vec2(seed*40.)));
 var c=select(boards*.45,shaft*.55,hit<floor_);var glow=vec3(0.);
 let blind=step(.60,fract(seed*5.1));let drop=mix(.25,1.05,fract(seed*29.));let down=(q.y/h.y*select(1.,-1.,upright)+1.)*.5;
 if(blind>.5&&down<drop){let weave=.92+.16*lm_noise(q*vec2(180.,14.));c=mix(vec3(.30,.27,.22),vec3(.10,.12,.15),step(.6,fract(seed*3.3)))*weave*mix(.75,1.,step(.02,drop-down));}
 if(lamp>.5){glow=mix(vec3(1.,.62,.30),vec3(1.,.80,.55),fract(seed*11.))*select(.30,.55,hit<floor_)*mix(1.,.6,blind);}
 return vec4(c+glow*2.2,1.);
}
@fragment fn fs_roof_fitting(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let kind=input.facade.w;let p=input.facade.xyz;let seed=input.color.a;let tint=input.color.rgb;
 let ng=normalize(input.geometry_normal);let glass=abs(kind-RF_GLASS)<.5;
 let nl=vec3(input.detail.y,0.,input.detail.z);let level=ng.y>.75;
 // Metres on the surface, x to the right and y up; on a level face, x and z. Never the
 // world position, whose metres this far from the origin are too coarse for relief.
 let side=normalize(vec2(nl.z,-nl.x)+vec2(1e-5,0.));let s=select(vec2(dot(p.xz,side),p.y),vec2(p.x,-p.z),level||glass);
 let dx=dpdxCoarse(s);let dy=dpdyCoarse(s);let pixel=max(length(abs(dx)+abs(dy))*.7,1e-4);
 let snow=roof_weather.value.x;let night=light.control.w;
 var o=Finish(tint,vec2(0.),.8,0.,1.);var ao=select(input.detail.x,1.,glass);var glow=vec3(0.);
 let soot=1.-smoothstep(.0,.62+.25*fract(seed*3.7),.24-p.y+(vnoise(s*vec2(6.,2.3)+vec2(seed*17.))-.5)*.34);
 let streak=smoothstep(.42,.80,vnoise(vec2(s.x*9.+seed*61.,p.y*.8))*.7+vnoise(vec2(s.x*31.,p.y*1.9))*.3);
 if(glass){
  let size=vec2(input.detail.w-4.*floor(input.detail.w*.25),floor(input.detail.w*.25)/64.);
  let room=rf_glass(p,input.detail.xyz,size,ng.y<.35,seed,night);
  o=Finish(room.rgb,vec2(0.),.05,0.,1.);
  // Panes are never quite flat, and dust gathers along the lower edge.
  o.tilt=(vec2(vnoise(s*1.7+vec2(seed*9.)),vnoise(s*1.7+vec2(7.,seed*5.)))-.5)*.022;
 }else if(kind<.5||abs(kind-RF_WALL)<.5){
  let red=tint.r>tint.g*1.8;let wear=input.detail.w;
  if(red&&kind<.5){o=rf_brick(s,dx,dy,pixel,tint,seed);}else{o=rf_render(s,dx,dy,pixel,tint,seed,select(wear,.12,kind>.5));}
  if(kind<.5){
   // Black from the flues, and run down by the rain below the head.
   o.base*=mix(vec3(1.),vec3(.23,.21,.20),clamp(soot*.80+streak*soot*.30+streak*.16,0.,.92));
   o.base*=1.-.34*streak*(1.-smoothstep(-.225,-1.0,p.y))*step(p.y,-.2);
   // The shaded side grows green and yellow.
   let shade=smoothstep(.1,.8,dot(ng,vec3(0.,0.,-1.)))*(1.-soot);let grown=smoothstep(.55,.78,vnoise(s*3.7+vec2(seed*7.))*.7+vnoise(s*17.)*.3);
   o.base=mix(o.base,o.base*vec3(.66,.74,.46)+vec3(.006,.010,.001),grown*shade*.8);
  }
 }else if(kind<1.5){
  let g=wall_scan(GRANITE,s,dx,dy);let lich=smoothstep(.66,.74,vnoise(s*11.+vec2(seed*8.))*.65+vnoise(s*37.)*.35);
  o=Finish(vec3(.235,.228,.212)*mix(1.,g.tone,.8)*(.8+.35*vnoise(s*3.+seed*5.)),g.slope,.9,0.,1.);
  o.base=mix(o.base,vec3(.33,.27,.10),lich*.45*(1.-smoothstep(.006,.02,pixel)));o.base*=mix(1.,.36,clamp(soot*.75+.25*streak,0.,1.)*select(.85,.55,level));
 }else if(kind<2.5){
  let g=wall_scan(LIME,s*1.4,dx*1.4,dy*1.4);let ring=.5+.5*sin(p.y*230.)*(1.-smoothstep(.004,.012,pixel));
  o=Finish(mix(vec3(.30,.115,.060),vec3(.215,.092,.058),fract(seed*9.3+floor(p.x*4.)*.37))*mix(1.,g.tone,.8)*(.93+.10*ring),g.slope*.5+vec2(0.,(ring-.5)*.10),.72,0.,1.);
  o.base=mix(o.base,vec3(.030,.026,.024),smoothstep(.40,.62,p.y+(vnoise(s*13.)-.5)*.16)*.82);
  o.base=mix(o.base,vec3(.36,.34,.30),smoothstep(.62,.85,vnoise(s*vec2(17.,5.)))*.22);
 }else if(kind<3.5){o=rf_metal(s,dx,dy,pixel,vec3(.46,.46,.45),seed,.10,1.);o.rough*=.72;o.base*=mix(1.,.50,smoothstep(.42,.62,p.y)*.6);}
 else if(kind<4.5){o=Finish(vec3(.012,.011,.010),vec2(0.),.96,0.,1.);}
 else if(kind<5.5){
  // Zinc or lead, dressed by hand: dents, a pale bloom, a lap every metre.
  o=rf_metal(s,dx,dy,pixel,mix(vec3(.165,.178,.19),vec3(.125,.074,.056),step(.72,fract(seed*4.3))),seed,.30,.16);o.rough=max(o.rough,.62);let lap=abs(fract(s.x+.5*seed)-.5);
  o.base*=1.-.35*(1.-smoothstep(.003,.008+pixel,lap));
 }else if(kind<6.5){
  let along=vec2(p.x,p.z+p.y);let g=wall_scan(OAK,along.yx,dx.yx,dy.yx);
  o=Finish(mix(vec3(.185,.165,.145),vec3(.105,.085,.066),vnoise(along*vec2(1.1,21.)+vec2(seed*8.)))*g.tone,g.slope.yx,.86,0.,1.);
  o.base=mix(o.base,vec3(.09,.10,.05),smoothstep(.6,.8,vnoise(along*5.))*.4);
 }else if(kind<7.5){o=rf_metal(s,dx,dy,pixel,vec3(.050,.052,.055),seed,.62,.12);}
 else if(kind<9.5){o=rf_metal(s,dx,dy,pixel,tint,seed,.0,.22);o.rough=.46;}
 else if(kind<10.5){
  let g=wall_scan(PAINTED_WOOD,s.yx,dx.yx,dy.yx);let white=mix(vec3(.52,.50,.45),vec3(.135,.072,.040),step(.62,fract(seed*6.7)));
  o=Finish(mix(vec3(.16,.13,.10),white*mix(1.,g.tone,.5),smoothstep(.12,.32,g.last)),g.slope.yx*.7,.5,0.,1.);
 }else if(kind<11.5){o=Finish(vec3(.018,.019,.020),vec2(0.),.75,0.,1.);}
 else if(kind>13.5){
  o=rf_flat(kind,p,s,dx,dy,pixel,tint,seed);
  // Some landings are lit below their roof light.
  if(kind<14.5){glow=vec3(1.,.80,.52)*step(1.-night*.35,fract(seed*17.3))*step(.01,night)*.55*(.8+.4*vnoise(s*.7));}
 }
 else{
  // Painted or bare sheet: brick red, dark brown, or left to go grey.
  let pick=fract(seed*8.9);let paint=select(select(vec3(.18,.192,.205),vec3(.155,.050,.033),pick>.45),vec3(.085,.055,.042),pick>.80);
  o=rf_metal(s,dx,dy,pixel,paint,seed,.45,select(.08,.22,pick<=.45));
 }
 o.ao*=ao;
 var n=ng;if(!glass||true){let across=normalize(cross(select(vec3(0.,1.,0.),vec3(0.,0.,-1.),level),ng)+vec3(1e-6,0.,0.));n=normalize(ng-across*o.tilt.x-cross(ng,across)*o.tilt.y);}
 var white=0.;if(snow>.01&&!glass&&abs(kind-RF_SOOT)>.5){white=smoothstep(0.,.25,snow*smoothstep(.25,.7,ng.y)*1.2-.45*vnoise(s*4.+vec2(seed*9.)))*step(.3,ao);
  if(kind<3.5){white*=1.-.6*smoothstep(.2,.3,p.y);}o.base=mix(o.base,vec3(.8,.82,.86),white);o.rough=mix(o.rough,.9,white);o.metal*=1.-white;}
 let nv=normalize((transforms.view*vec4(transforms.relief_normal*n,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let sun_seen=source_sun_visibility(input.world,nw)*(1.-light.cloud.z*smoothstep(.56,.66,cloud))*smoothstep(.02,.45,o.ao);
 let open=o.ao*(input.sky*.7+.3);var c=vec3(0.);
 if(glass){
  let to_eye=normalize(camera.eye.xyz-input.world);let r=reflect(-to_eye,n);let nv2=clamp(dot(n,to_eye),.02,1.);
  // Two panes: twice the mirror of one.
  let share=.085+.86*pow(1.-nv2,5.);
  let puff=smoothstep(.35,.85,fbm2(r.xz/max(r.y,.35)*.30+vec2(seed*3.)))*(1.-light.cloud.z*.4)*smoothstep(.0,.3,r.y);
  let above=light.sky.rgb*.31831*mix(1.55,.85,clamp(r.y,0.,1.))+light.radiance.rgb*.055*puff;
  let seen=mix(mirror_wall(r)*.45,above,smoothstep(-.05,.20,r.y));
  let sun=light.sun.xyz;let flash=pow(max(dot(r,sun),0.),900.)*16.*sun_seen;
  let inside=o.base*(hemi*.31831*.75+light.radiance.rgb*max(dot(ng,sun),0.)*.10*sun_seen*(1.-share));
  let dust=smoothstep(.35,.9,vnoise(s*vec2(9.,3.)+vec2(seed*4.)))*.05+.02;
  c=mix(inside,seen,share)+light.radiance.rgb*flash+dust*(hemi+light.radiance.rgb*max(dot(ng,sun),0.)*sun_seen)*.31831;
 }else{
  let k=Skin(vec3(1.),vec2(0.),clamp(o.rough,.2,1.),clamp(o.metal,0.,1.),vec4(0.));let shine=rk_shine(input.world,n,k,sun_seen);
  let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*vec3(sun_seen))*(o.base*.31831);
  c=(direct+hemi*o.base*.31831*open)*shine.w+shine.xyz*open;
  c+=o.base*source_lamp_light(input.world,nw,ng.y>.15);
 }
 let rgba=max(vec4(c+glow,1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
