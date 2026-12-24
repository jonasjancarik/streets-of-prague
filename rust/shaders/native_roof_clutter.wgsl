fn lm_noise(p:vec2<f32>)->f32{let i=floor(p);let f=p-i;return textureSampleLevel(source_noise,noise_sampler,((i-256.*floor(i/256.))+f*f*(vec2(3.)-2.*f)+vec2(.5))/256.,0.).r;}
struct RoofWeather{value:vec4<f32>};
@group(1)@binding(11)var<uniform>roof_weather:RoofWeather;
fn rc_detail(p:vec2<f32>,size:f32)->f32{return 1.-smoothstep(size*.2,size*.7,lm_width(p));}
// Copper keeps brown where rain runs hard, and pales where it spreads. a counts the pans.
fn rc_copper(c:vec3<f32>,a:f32,fall:f32,copper:f32)->vec3<f32>{
 if(copper<.5){return c;}
 let run=lm_noise(vec2(a*1.9,fall*.16))*.6+lm_noise(vec2(a*5.3+7.,fall*.30))*.4;
 let pale=mix(c,c*vec3(1.20,1.22,1.20)+vec3(.008,.012,.010),smoothstep(.52,.78,1.-run));
 return mix(pale,vec3(.082,.066,.050),smoothstep(.58,.86,run)*.40);
}
// Sheets 60 cm wide run down the slope between standing seams, folded into each other every
// two metres. Thin metal never lies flat, and rain leaves its dirt in long streaks.
fn rc_sheet(c0:vec3<f32>,s:vec2<f32>,wp:vec2<f32>,n:vec3<f32>,copper:f32,w:f32)->vec3<f32>{
 let down=lm_down(n);let px=w*.7;let a=s.x/.6;let pan=floor(a);let seam=fract(a);let own=lm_hash12(vec2(pan,3.7));
 // Weathered zinc and white paint are paler in the photographs than they are by day.
 let l=rc_luma(c0);let grey=1.-smoothstep(.10,.30,max(c0.r,max(c0.g,c0.b))-min(c0.r,min(c0.g,c0.b)));let c=mix(c0,vec3(l)*vec3(.95,1.,1.05),grey*.7*(1.-copper))/(1.+max(l-.30,0.)*1.5);
 let rib=dot(light.sun.xyz,vec3(-down.y,0.,-down.x));let lit=clamp(rib*3.,-1.,1.);let off=(fract(a+.5)-.5)*.6;let seen=1.-smoothstep(.16,.36,px);
 let buckle=(vnoise(vec2(a*.8,s.y*.45))-.5)*.65+(vnoise(vec2(a*2.6+7.,s.y*1.7))-.5)*.35;
 var t=c*(1.+(own-.5)*.06*seen)*(1.+buckle*mix(.20,.12,copper));
 // The seam stands three centimetres up: one side in the sun, a narrow shadow on the other.
 t*=1.-(.34+.10*abs(lit))*lm_line(off+lit*.020,.018,px)*seen;t*=1.+(.06+.16*abs(lit))*lm_line(off-.035*(1.-2.*step(0.,-lit)),.014,px)*seen;
 t*=mix(1.,lm_seam(seam,rib*.4),1.-smoothstep(.02,.05,px));
 let len=s.y*.5+.5*(pan-2.*floor(pan*.5))+own*.3;t*=1.-.20*lm_line((fract(len+.5)-.5)*2.,.010,px)*(1.-smoothstep(.10,.25,px));
 let run=vnoise(vec2(s.x*1.9,s.y*.13))*.6+vnoise(vec2(s.x*6.3+3.,s.y*.31))*.4;t*=1.-.16*(1.-copper)*smoothstep(.48,.80,run);
 return rc_copper(t,a,s.y,copper)*(.94+.12*vnoise(wp*.09));
}
fn rc_seed(c:vec3<f32>)->f32{let k=floor(c*255.+vec3(.5));return lm_hash12(k.xy+k.z*vec2(.37,1.71));}
// Lichen and moss on tiles and slates: a soft bloom that gathers into small dark cushions,
// thickest on slopes that face north and low down, where they dry last. Most roofs have little.
fn rc_weather(c0:vec3<f32>,base:vec3<f32>,s:vec2<f32>,n:vec3<f32>,low:f32,more:f32)->vec3<f32>{
 let seed=rc_seed(base);let age=fract(seed*7.3);let d=rc_detail(s,.3);let near=rc_detail(s,.10);
 let grown=clamp((.12+.88*age*age)*(mix(.18,.85,smoothstep(.1,.9,.5+.5*lm_down(n).y))+.30*low+.15*more),0.,1.);
 let crumb=vnoise(s*vec2(12.7,9.1)+vec2(seed*23.))*.62+mix(.5,vnoise(s*vec2(37.,29.)),rc_detail(s,.035))*.38;let tuft=mix(.5,vnoise(s*vec2(3.3,2.3)+vec2(seed*17.)),d);
 let field=fbm2(s*vec2(.42,.21)+vec2(seed*40.))*.66+tuft*.34;let limit=.80-.40*grown;let bloom=smoothstep(limit-.14,limit+.24,field);
 var c=c0*mix(vec3(1.),vec3(.70,.73,.67),bloom*.75);
 let tufts=mix(bloom*bloom*.8,smoothstep(crumb-.10,crumb+.22,bloom*.86-.06),near);
 c=mix(c,mix(vec3(.022,.025,.015),vec3(.100,.108,.062),smoothstep(.25,.75,mix(.42,crumb,near))),tufts*.72);
 // Soot and dust wash down in streaks.
 let run=smoothstep(.50,.86,vnoise(vec2(s.x*1.8+seed*50.,s.y*.11))*.65+vnoise(vec2(s.x*7.+seed*9.,s.y*.4))*.35);
 return c*(1.-.20*run*(.3+.7*age));
}
// Source shading.ts roof finishes. Same facade.w material/grain encoding as
// tileWorker.roofs/roofDetails, shared by IPR and genuine OSM bodies.
fn rc_axes(wp:vec2<f32>,w:f32)->vec2<f32>{let a=fract(w)*3.4906585;let g=vec2(cos(a),sin(a));return vec2(dot(wp,g),dot(wp,vec2(-g.y,g.x)));}
fn rc_luma(c:vec3<f32>)->f32{return dot(c,vec3(.299,.587,.114));}
// Flat roofs. s: metres from a corner, along the walls. Water stands in hollows, dries from the
// rim and leaves a ring of dust; a drain every dozen metres keeps its surroundings dark.
fn rc_flat_age(c0:vec3<f32>,s:vec2<f32>,seed:f32,w:f32,dust:f32)->vec3<f32>{
 let broad=vnoise(s*.19+vec2(seed*31.));let wet=broad*.68+vnoise(s*.71+vec2(seed*11.))*.24+vnoise(s*2.9)*.08;
 let pond=smoothstep(.57,.70,wet);let rim=smoothstep(.55,.61,wet)*(1.-smoothstep(.61,.70,wet));
 var c=c0*(.94+.12*vnoise(s*.06+vec2(seed*7.)))*(1.+dust*pond)*(1.-.55*dust*rim);
 let dq=s/13.+vec2(seed*5.3);let id=floor(dq);let off=(fract(dq)-vec2(.25)-.5*vec2(lm_hash12(id+vec2(3.1)),lm_hash12(id+vec2(8.7))))*13.;
 let r=length(off);let px=w*.7;c*=1.-.20*(1.-smoothstep(.2,1.5,r+(broad-.5)*1.4));
 return mix(c,vec3(.055),lm_line(r,.10,px)*.85);
}
// Bare gravel or concrete.
fn rc_flat(c0:vec3<f32>,s:vec2<f32>,seed:f32,w:f32)->vec3<f32>{
 var c=c0*(1.+(vnoise(s*7.)-.5)*.16*rc_detail(s,.15)+(vnoise(s*23.+vec2(5.))-.5)*.34*rc_detail(s,.05));
 c*=1.+(vnoise(s*vec2(.83,1.9)+vec2(9.1))-.5)*.07;return rc_flat_age(c,s,seed,w,.07);
}
// Felt: strips a metre wide with slate grit on them, lapped, their ends welded every seven
// metres. The oldest have lost grit and faded; whole bays have been covered again, and leaks patched.
fn rc_bitumen(c:vec3<f32>,s:vec2<f32>,seed:f32,w:f32)->vec3<f32>{
 let px=w*.7;let row=floor(s.y);let along=s.x/7.3+lm_hash12(vec2(row,seed*91.));let roll=lm_hash12(vec2(row,floor(along))+vec2(seed*13.));
 let seen=1.-smoothstep(.30,.65,px);let bay=lm_hash12(vec2(floor(s.x/11.+seed*3.),seed*57.));
 var t=c*(1.+(roll-.5)*.13*seen)*mix(1.,.74,step(.80,bay));
 let gap=(vnoise(vec2(s.x*2.1,row))+.35)*seen;let lap=(fract(s.y+.5)-.5);
 t*=1.-.40*gap*lm_line(lap,.012,px);t*=1.-.10*lm_line(lap-.055,.045,px)*seen;t*=1.-.28*lm_line((fract(along+.5)-.5)*7.3,.014,px)*seen;
 t*=1.+(vnoise(s*vec2(5.3,6.1)+vec2(seed*9.))-.5)*.14*rc_detail(s,.2)+(vnoise(s*31.)-.5)*.20*rc_detail(s,.035);
 let cq=s/vec2(6.7,5.)+vec2(seed*3.7);let id=floor(cq);let h=vec3(lm_hash12(id),lm_hash12(id+vec2(7.3)),lm_hash12(id+vec2(19.1)));
 let edge=(vec2(.10)+.16*h.yx)-abs(fract(cq)-vec2(.5)-.3*(h.xy-vec2(.5)));let inside=min(edge.x*6.7,edge.y*5.);
 let patch_=step(.84,h.z)*clamp(inside/px+.5,0.,1.);t=mix(t,vec3(rc_luma(c))*mix(.50,.80,fract(h.z*37.)),patch_*.85);t*=1.+.18*step(.84,h.z)*lm_line(inside,.035,px)*seen;
 return rc_flat_age(t,s,seed,w,.09);
}
// Plastic membrane: sheets two metres wide, their welded edges holding a line of dirt.
fn rc_membrane(c:vec3<f32>,s:vec2<f32>,seed:f32,w:f32)->vec3<f32>{
 let px=w*.7;let row=floor(s.y*.5);let along=s.x/17.+lm_hash12(vec2(row,seed*37.));let roll=lm_hash12(vec2(row,floor(along))+vec2(seed*11.));let seen=1.-smoothstep(.5,1.2,px);
 let lap=(fract(s.y*.5+.5)-.5)*2.;var t=c*(1.+(roll-.5)*.06*seen);t*=1.-(.20*lm_line(lap,.014,px)+.05*lm_line(lap-.09,.07,px))*seen;t*=1.-.16*lm_line((fract(along+.5)-.5)*17.,.014,px)*seen;
 let soil=vnoise(s*vec2(.31,.9)+vec2(seed*5.))*.55+vnoise(s*vec2(2.7,3.3)+vec2(2.))*.30+vnoise(s*11.)*.15;t*=mix(vec3(1.),vec3(.88,.875,.86),smoothstep(.36,.84,soil));
 return rc_flat_age(t,s,seed,w,-.07);
}
// Stonecrops: olive and brown cushions in thin soil, some turned red by the sun, moss between
// them and straw where it has dried out. Never a lawn.
fn rc_planted(c:vec3<f32>,s:vec2<f32>)->vec3<f32>{
 let l=clamp(rc_luma(c)/.11,.6,1.5);let d1=rc_detail(s,.3);let d2=rc_detail(s,.09);
 let kind=fbm2(s*.33+vec2(3.))+(vnoise(s*2.1)-.5)*.22;let dry=vnoise(s*.17+vec2(9.));let tuft=mix(.5,vnoise(s*4.7+vec2(2.)),d1)*.6+mix(.5,vnoise(s*13.),d2)*.4;
 var t=mix(vec3(.088,.074,.040),vec3(.076,.090,.032),smoothstep(.38,.60,kind));t=mix(t,vec3(.150,.058,.036),smoothstep(.60,.74,kind+.18*(dry-.5))*.8);t=mix(t,vec3(.175,.145,.080),smoothstep(.58,.80,dry)*.6);
 return mix(t,c,.22)*l*(.52+.96*tuft);
}
fn rc_glass(c:vec3<f32>,wp:vec2<f32>,q:vec2<f32>)->vec3<f32>{let cs=vec2(1.5,3.);let cq=q/cs;let f=fract(cq);let e=min(f,vec2(1.)-f)*cs;let pane=c*(.85+.3*lm_hash12(floor(cq)))+vec3(.02,.03,.04)*f.y;let bar=1.-smoothstep(.015,.035,min(e.x,e.y));return mix(c,mix(pane,mix(c,vec3(.3,.32,.34),.7),bar*.7),rc_detail(wp,.5));}
// Ventilation units seen from above: fans under a wire guard, no two at the same angle,
// some units blind and louvred, streaked where the rain runs off.
fn rc_fan(c:vec3<f32>,f:vec4<f32>,wp:vec2<f32>)->vec3<f32>{
 let unit=floor(f.x/f.z);let h=vec3(lm_hash12(floor(c.xy*255.)+vec2(unit*3.7,1.)),lm_hash12(floor(c.yz*255.)+vec2(unit*5.3,9.)),lm_hash12(floor(c.zx*255.)+vec2(unit*7.1,4.)));
 let p=vec2(fract(f.x/f.z)-.5,f.y/f.z-.5)*f.z;let r=length(p);let radius=f.z*(.36+.05*h.y);let d=rc_detail(wp,.15);let fine=rc_detail(wp,.03);
 let dirt=vnoise(p*3.1+h.xy*31.)*.6+vnoise(p*11.+h.yz*17.)*.4;var body=c*(.80+.28*h.z)*(.84+.28*dirt);
 let e=f.z*.5-max(abs(p.x),abs(p.y));body*=mix(1.,.72+.28*smoothstep(.012,.03,e),d);body=mix(body,vec3(.20,.10,.055),smoothstep(.70,.86,dirt)*(1.-smoothstep(.02,.16,e))*.7);
 if(h.x<.2){let slat=fract(p.y/.09);let open=step(abs(p.x),f.z*.40)*step(abs(p.y),f.z*.40);return mix(body,body*mix(.62,mix(.28,1.12,smoothstep(.15,.75,slat)),d),open);}
 let angle=atan2(p.y,p.x)+h.y*6.28+r*1.6;let blade=smoothstep(-.15,.25,sin(angle*(4.+floor(h.z*2.))));
 // The rim throws its shadow into the well.
 let lit=light.sun.xz*vec2(1.,-1.);let shade=smoothstep(-.1,.12,radius-length(p+lit*.16));
 var well=mix(vec3(.018,.019,.021),vec3(.11,.115,.12)*(.7+.5*h.x),blade*mix(.5,1.,shade));well=mix(mix(vec3(.05,.053,.056),vec3(.065,.068,.07),h.x),well,d);
 let wire=max(1.-smoothstep(.0025,.006,abs(fract(r/.045)-.5)*.045),1.-smoothstep(.003,.007,abs(fract(atan2(p.y,p.x)*1.2732+.5)-.5)*r*.785));well=mix(well,vec3(.30,.31,.32),wire*.75*fine);
 well=mix(well,vec3(.16,.165,.17),1.-smoothstep(.075,.09,r));
 let rim=(1.-smoothstep(.0,.035,abs(r-radius-.02)));body=mix(body,c*1.18,rim*d*.8);return mix(well,body,smoothstep(radius-.012,radius,r));
}
fn rc_solar(f:vec4<f32>,wp:vec2<f32>)->vec3<f32>{let m=vec2(f.x,f.y/1.68);let id=floor(m);let g=fract(m);var c=vec3(.022,.03,.052)*(.9+.2*lm_hash12(id+vec2(3.)))+vec3(.012,.016,.024)*g.y;let cell=fract(g*vec2(6.,10.));let ce=min(cell,vec2(1.)-cell)/vec2(6.,10.);c=mix(c,vec3(.06,.075,.1),(1.-smoothstep(.004,.01,min(ce.x,ce.y*1.68)))*rc_detail(wp,.08)*.7);let edge=min(min(g.x,1.-g.x),min(g.y,1.-g.y)*1.68);return mix(c,vec3(.33,.34,.35),(1.-smoothstep(.02,.035,edge))*rc_detail(wp,.2));}
fn rc_paving(c:vec3<f32>,wp:vec2<f32>)->vec3<f32>{let b=lm_blocks(wp,vec2(.5));var t=c*(.93+.12*b.y);t=mix(t*.72,t,smoothstep(0.,.02,b.x));return mix(c,t,rc_detail(wp,.5))*(.93+.12*lm_fbm(wp*.2));}
fn rc_roof_window(f:vec4<f32>)->vec3<f32>{let glass=step(.1,min(min(f.x,1.-f.x),min(f.y,1.-f.y)));return mix(vec3(.42,.4,.38),mix(vec3(.12,.15,.19),vec3(.3,.36,.43),f.y),glass);}
fn rc_mansard(f:vec4<f32>,grow:f32)->f32{let bays=max(1.,floor(f.z/3.2+.5));let bay=fract(f.x/f.z*bays)*f.z/bays;let half_=f.z/bays*.5;return step(abs(bay-half_),.45+grow)*step(.6-grow,f.y)*step(f.y,1.9+grow);}
fn rc_near(kind:vec3<f32>,d:vec3<f32>,k:f32)->f32{let q=select(vec3(50.),d,abs(kind-vec3(k))<vec3(.5));return min(q.x,min(q.y,q.z));}
fn rc_cover(x:f32,width:f32,aa:f32)->f32{return clamp((min(x+aa*.5,width)-max(x-aa*.5,0.))/aa,0.,1.);}
// Source webgpu/buildings.ts roofLines, using actual source edge attributes. A flat roof's
// edge has a capping of sheet metal, and dirt in the corner behind it.
fn rc_lines(c0:vec3<f32>,f:vec4<f32>,n:vec3<f32>,w:f32,seed:f32)->vec3<f32>{
 let kind=floor((f.xyz+vec3(.01))/100.);let d=max(f.xyz-kind*100.,vec3(0.));let aa=max(w*.8,.02);
 let ridge=rc_near(kind,d,1.);let valley=rc_near(kind,d,2.);let eave=rc_near(kind,d,3.);let verge=rc_near(kind,d,4.);let wall=rc_near(kind,d,5.);var c=c0;
 if n.y>.97{let kerb=min(eave,verge);c*=mix(.86,1.,smoothstep(.3,1.0,kerb));c=mix(c,c*.45,rc_cover(kerb,.40,aa));let pick=fract(seed*19.7);let cap=select(select(vec3(.30,.31,.32),vec3(.155,.165,.175),pick>.62),vec3(.150,.070,.050),pick>.88);c=mix(c,cap,rc_cover(kerb,.31,aa));c*=mix(.74,1.,smoothstep(0.,.8,wall));c=mix(c,vec3(.20,.205,.21),rc_cover(wall,.12,aa)*.7);}
 else{c*=1.+(1.-smoothstep(.15,1.1,ridge))*.07;c=mix(c,c*1.28+vec3(.02),rc_cover(ridge,.15,aa));c*=mix(.72,1.,smoothstep(0.,.85,valley));c=mix(c,vec3(.1,.105,.11),rc_cover(valley,.09,aa)*.7);c*=mix(.84,1.,smoothstep(.1,.65,eave));c=mix(c,vec3(.085,.085,.09),rc_cover(eave,.13,aa)*.85);c=mix(c,c*.5+vec3(.11,.11,.115),rc_cover(verge,.12,aa)*.75);c*=mix(.68,1.,smoothstep(0.,.7,wall));c=mix(c,vec3(.16,.165,.17),rc_cover(wall,.1,aa)*.6);}
 return c;
}
// Places on the roof in metres: its own from the corner by the eave where the builder has
// worked them out (own.z above 1), else the map's.
fn rc_place(wp:vec2<f32>,n:vec3<f32>,f:vec4<f32>,own:vec4<f32>)->vec2<f32>{
 if(own.z>1.5){return own.xy;}
 if(n.y>.97&&(f.w<.5||f.w>4.5)){return rc_axes(wp,f.w);}return lm_slope(wp,n);
}
fn roof_clutter_colour(base:vec3<f32>,world:vec3<f32>,n:vec3<f32>,f:vec4<f32>,s:vec2<f32>,own:bool)->vec3<f32>{
 let wp=vec2(world.x,-world.z);let w=lm_width(wp);var c=base;
 if n.y>.15 {
  if abs(f.w-10.)<.5{c=rc_roof_window(f);}
  else if roof_weather.value.y<.5{let seed=rc_seed(base);if n.y>.97&&(f.w<.5||f.w>4.5){
   var m=floor(f.w+.001);var rb=base;
   if m>4.5&&m<5.5{let hi=max(rb.r,max(rb.g,rb.b));let sat=(hi-min(rb.r,min(rb.g,rb.b)))/max(hi,.001);if sat>=.4{m=select(8.,10.,rb.b>rb.r*1.3&&rb.b>=rb.g);}}
   // The photographs' low sun warms greys that are plain; bright plastic greys in a year or two.
   let l=rc_luma(rb);if m<7.5{rb=mix(vec3(l)*vec3(.94,1.,1.075),rb,.28);rb*=1./(1.+max(l-.17,0.)*1.5);}
   if m>11.5&&m<12.5{c=rc_fan(rb,f,wp);}else if m>9.5{c=rc_glass(rb,wp,s);}else if m>8.5{c=rc_paving(rb,s);}else if m>7.5{c=rc_planted(rb,s);}else if m>5.5&&m<6.5{c=rc_membrane(rb,s,seed,w);}else if m>4.5&&m<5.5{c=rc_bitumen(rb,s,seed,w);}else{c=rc_flat(rb,s,seed,w);}
  }else if f.w>12.5&&f.w<13.5{c=rc_solar(f,wp);}
  else if f.w>2.5&&f.w<4.5{c=rc_sheet(c,s,wp,n,step(3.5,f.w),w);}
  else{
   let clay=(f.w>.5&&f.w<1.5)||(f.w<1.5||f.w>2.5)&&max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b))>=.08;
   if clay{c=lm_beaver(c,s,wp,n,w);}else{c=lm_tiles(c,s,wp,n,w,true);}
   c=rc_weather(c,base,s,n,select(0.,smoothstep(-2.6,-.2,s.y),own),select(0.,1.,f.w>.5&&f.w<1.5&&roof_weather.value.z<.5));
  }
  if n.y>=.5&&abs(f.w-10.)>=.5{c=rc_lines(c,f,n,w,seed);}
  if n.y<.5&&f.z>.1{c=mix(c,vec3(.74,.72,.68),rc_mansard(f,.08));c=mix(c,vec3(.16,.19,.23),rc_mansard(f,0.));}
  }
  c*=mix(1.,.72,frame.parameters.x);let snow=roof_weather.value.x;if snow>.01{let cover=smoothstep(0.,.25,snow*smoothstep(.25,.7,n.y)*1.2-.45*fbm2(wp*.4));c=mix(c,vec3(.8,.82,.86)*(.93+.07*vnoise(wp*3.)),cover);}
 }else{c=grime(c,f,length(abs(dpdxCoarse(f.xy))+abs(dpdyCoarse(f.xy))))*mix(1.,.84,frame.parameters.x);}
 return c;
}
// Native no-cache Source wall shell. Existing NativeWindow atlas/tables and
// clock snapshot; no local time, texture owner or frame packet.
@fragment fn fs_roof_clutter(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let dwx=dpdxCoarse(input.world);let dwy=-dpdyCoarse(input.world);
 let width=length(abs(dx.xy)+abs(dy.xy));
 // Never enter module_at with zero bays. Row masks and mapped frontages are
 // real producer exclusions, including bare plaster above a gable's last row.
 let modules=input.geometry_normal.y<=.15&&b>.5&&!(input.detail.w<0.&&f.y<storey(f).x);
 // Close to, a covering has the relief and roughness of what it is made of.
 let kind=input.facade.w;let covered=input.geometry_normal.y>.15&&kind>.5&&kind<4.5&&roof_weather.value.y<.5;
 var diffuse=input.color.rgb;if(covered){diffuse=rk_base(diffuse,kind);}
 if(modules){diffuse=module_at(input,f,b,dx,dy,false);}
 var n=normalize(input.geometry_normal);let place=rc_place(vec2(input.world.x,-input.world.z),n,input.facade,input.detail);
 diffuse=roof_clutter_colour(diffuse,input.world,n,input.facade,place,input.detail.z>1.5);
 let bare=select(0.,1.-smoothstep(.01,.25,roof_weather.value.x),covered);var skin=Skin(vec3(1.),vec2(0.),.8,0.,vec4(0.));
 if(bare>0.){
  skin=rk_skin(kind,input.color.rgb,place,n,input.facade.xyz);diffuse=mix(diffuse,mix(diffuse*skin.tint,skin.bare.rgb,skin.bare.a),bare);
  let across=rk_across(n);n=normalize(n+(across*skin.tilt.x+cross(across,n)*skin.tilt.y)*bare);
 }
 let nv=normalize((transforms.view*vec4(transforms.relief_normal*n,0.)).xyz);
 let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(modules){glow=window_glow(input,f,b,diffuse,nw,dwx,dwy,dx.x,dy.x);}
 if light.control.w>.005&&n.y>.15&&abs(input.facade.w-10.)<.5{let lit=step(hash_of(floor(input.world.x*.7),floor(input.world.z*.7)),light.control.w*.6);let glass=step(.1,min(min(input.facade.x,1.-input.facade.x),min(input.facade.y,1.-input.facade.y)));glow=mix(vec3(1.,.62,.3),vec3(1.,.8,.55),hash_of(floor(input.world.z),3.))*lit*glass*.45;}
 if light.control.w>.005&&n.y>.15&&n.y<.5&&input.facade.z>.1{let f0=input.facade;let cell=floor(f0.x/f0.z*max(1.,floor(f0.z/3.2+.5)));let lit=step(hash_of(cell+floor(f0.z*8.+.5)*.04625,7.),light.control.w);glow=mix(vec3(1.,.62,.3),vec3(1.,.8,.55),hash_of(7.,cell))*lit*rc_mansard(f0,0.)*.55;}
 // Source roof-window / sheet-metal glints are independent of ROOF_DETAIL.
 if n.y>.15{let m=input.facade.w;let glass=abs(m-10.)<.5;let metal=m>2.5&&m<4.5;if glass||metal{let to_eye=normalize(camera.eye.xyz-input.world);let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0001));let wp=vec2(input.world.x,-input.world.z);let strip=floor(dot(wp,vec2(-down.y,down.x))/.6);let sheet=floor(dot(wp,down)/2.4);let pan=hash_of(strip,sheet*.37+strip*1.7)-.5;let turn=hash_of(sheet,strip+5.3)-.5;let lean=normalize(n+vec3(pan,0.,turn)*select(.09,.02,glass));let sun=normalize(transforms.sun_position.xyz-transforms.sun_target.xyz);let flash=pow(max(dot(reflect(-sun,lean),to_eye),0.),select(70.,220.,glass));let f0=input.facade;let cover=step(.1,min(min(f0.x,1.-f0.x),min(f0.y,1.-f0.y)));glow+=light.radiance.rgb*flash*select(.22*(1.-bare),cover*1.6,glass);}}
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let sun_seen=source_sun_visibility(input.world,nw)*(1.-light.cloud.z*smoothstep(.56,.66,cloud));
 if(bare>0.){let shine=rk_shine(input.world,n,skin,sun_seen);diffuse*=mix(1.,shine.w,bare);glow+=shine.xyz*bare*(input.sky*.7+.3);}
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*vec3(sun_seen))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);
 let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,n.y>.15),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
