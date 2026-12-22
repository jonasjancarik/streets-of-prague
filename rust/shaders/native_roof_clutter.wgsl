fn lm_noise(p:vec2<f32>)->f32{let i=floor(p);let f=p-i;return textureSampleLevel(source_noise,noise_sampler,((i-256.*floor(i/256.))+f*f*(vec2(3.)-2.*f)+vec2(.5))/256.,0.).r;}
struct RoofWeather{value:vec4<f32>};
@group(1)@binding(11)var<uniform>roof_weather:RoofWeather;
fn rc_detail(p:vec2<f32>,size:f32)->f32{return 1.-smoothstep(size*.2,size*.7,lm_width(p));}
fn rc_thin(dist:f32,width:f32,w:f32,period:f32)->f32{let ww=max(w*.75,width);return(1.-smoothstep(ww*.35,ww,dist))*width/ww*(1.-smoothstep(period*.3,period*.6,w));}
// Copper keeps brown where rain runs hard, and pales where it spreads. a counts the pans.
fn rc_copper(c:vec3<f32>,a:f32,fall:f32,copper:f32)->vec3<f32>{
 if(copper<.5){return c;}
 let run=lm_noise(vec2(a*1.9,fall*.16))*.6+lm_noise(vec2(a*5.3+7.,fall*.30))*.4;
 let pale=mix(c,c*vec3(1.20,1.22,1.20)+vec3(.008,.012,.010),smoothstep(.52,.78,1.-run));
 return mix(pale,vec3(.082,.062,.044),smoothstep(.56,.80,run)*.62);
}
fn rc_sheet(c:vec3<f32>,wp:vec2<f32>,n:vec3<f32>,copper:f32,w:f32)->vec3<f32>{
 let down=lm_down(n);
 let across=vec2(-down.y,down.x);
 let a=dot(wp,across)/.6;
 let b=dot(wp,down)/2.4+.5*(floor(a)-2.*floor(floor(a)*.5));
 let seam=fract(a);
 let pan=fract(sin(floor(a)*12.9898)*43758.5453);
 let sheet=fract(sin(floor(a)*78.233+floor(b)*37.719)*43758.5453);
 var tone=c*(.92+.09*pan);
 tone=mix(tone,tone*1.12,step(.93,sheet)*step(sheet,.97)*(1.-copper));
 tone=mix(tone,tone*vec3(1.02,.8,.62),step(.97,sheet)*(1.-copper));
 let rib=dot(light.sun.xyz,vec3(across.x,0.,-across.y));
 var t=tone*(1.+.07*(1.-smoothstep(0.,.035,seam))-.06*smoothstep(.94,1.,seam));
 t*=lm_seam(seam,rib);
 t=rc_copper(t,a,dot(wp,down),copper);
 let lines=mix(rc_copper(c,a,dot(wp,down),copper),tone,1.-smoothstep(.12,.42,w))*(1.-.25*rc_thin(min(seam,1.-seam)*.6,.03,w,.6));
 return mix(lines,t,1.-smoothstep(.06,.21,w))*(.95+.1*lm_fbm(wp*.04));
}
fn rc_seed(c:vec3<f32>)->f32{let k=floor(c*255.+vec3(.5));return lm_hash12(k.xy+k.z*vec2(.37,1.71));}
fn rc_weather(c0:vec3<f32>,base:vec3<f32>,wp:vec2<f32>,n:vec3<f32>,more:f32)->vec3<f32>{let seed=rc_seed(base);let age=.25+.75*smoothstep(.2,.9,fract(seed*7.3+vnoise(wp*.02)*.35));let flat=smoothstep(.85,.97,n.y);let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0000001));let s=vec2(dot(wp,vec2(-down.y,down.x)),dot(wp,down));let north=.5+.5*down.y;let d=rc_detail(wp,.3);
 // Moss: dark cushions, ragged and longer down the slope, hardly any where the sun gets to them.
 let crumb=mix(.5,vnoise(wp*13.+vec2(seed*23.)),rc_detail(wp,.12));let tuft=mix(.5,vnoise(s*vec2(5.3,3.1)+vec2(seed*31.)),d);
 let clump=fbm2(s*vec2(.55,.30)+vec2(seed*40.))*.50+vnoise(s*vec2(1.7,.9)+vec2(seed*17.))*.20+tuft*.17+crumb*.13;
 let limit=mix(.71,.56,smoothstep(.15,.85,north))-.05*more+.05*(1.-age)+.10*step(base.r,base.g);let moss=smoothstep(limit,limit+.075,clump)*mix(1.,.25,flat);
 let cushion=mix(vec3(.022,.030,.018),vec3(.056,.070,.043),crumb*.7+tuft*.3);var c=mix(c0*mix(vec3(1.),vec3(.80,.84,.80),smoothstep(limit-.10,limit+.02,clump)*(1.-flat)),cushion,moss*.80);
 let streak=smoothstep(.5,.85,vnoise(vec2(s.x*2.2+seed*50.,s.y*.1)));c*=1.-streak*.22*age*(1.-flat)*d;return c*(1.-.1*flat*age*smoothstep(.5,.8,fbm2(wp*.12+vec2(seed*9.))));}
// Source shading.ts roof finishes. Same facade.w material/grain encoding as
// tileWorker.roofs/roofDetails, shared by IPR and genuine OSM bodies.
fn rc_axes(wp:vec2<f32>,w:f32)->vec2<f32>{let a=fract(w)*3.4906585;let g=vec2(cos(a),sin(a));return vec2(dot(wp,g),dot(wp,vec2(-g.y,g.x)));}
fn rc_luma(c:vec3<f32>)->f32{return dot(c,vec3(.299,.587,.114));}
fn rc_flat_age(c0:vec3<f32>,wp:vec2<f32>,q:vec2<f32>,seed:f32)->vec3<f32>{
 var c=c0*(.95+.1*fbm2(wp*.045+vec2(seed*31.)));let dq=q/14.+vec2(seed*5.3);let id=floor(dq);let off=(fract(dq)-vec2(.3)-.4*vec2(lm_hash12(id+vec2(3.1)),lm_hash12(id+vec2(8.7))))*14.;let has=step(.3,lm_hash12(id+vec2(1.3)));let r=2.+2.2*lm_hash12(id+vec2(5.9));let d=length(off)/r+(fbm2(wp*.22+vec2(seed*7.))-.5)*1.3+(vnoise(wp*.9)-.5)*.3;let grime=(1.-smoothstep(.15,1.,d))*has;let tide=smoothstep(.8,.97,d)*(1.-smoothstep(.97,1.12,d))*has;c=mix(c,c*vec3(.74,.72,.69),grime*.7);c*=1.-.12*tide*rc_detail(wp,.3);return mix(c,vec3(.07),(1.-smoothstep(.12,.16,length(off)))*has*.85*rc_detail(wp,.2));
}
fn rc_flat(c0:vec3<f32>,wp:vec2<f32>,q:vec2<f32>,seed:f32)->vec3<f32>{var c=c0*(.86+.22*lm_fbm(wp*.5));c*=1.+(vnoise(wp*7.)-.5)*.22*rc_detail(wp,.15)+(vnoise(wp*23.+vec2(5.))-.5)*.2*rc_detail(wp,.05);c*=1.+(vnoise(wp*2.2+vec2(9.1))-.5)*.12*rc_detail(wp,.45);return rc_flat_age(c,wp,q,seed);}
fn rc_bitumen(c:vec3<f32>,wp:vec2<f32>,q:vec2<f32>,seed:f32)->vec3<f32>{
 let row=floor(q.y);let along=q.x/8.+lm_hash12(vec2(row,seed*91.));let tone=.91+.18*lm_hash12(vec2(row,floor(along))+vec2(seed*13.));var t=c*tone;let s=fract(q.y);let e=fract(along)*8.;t*=1.-.3*(1.-smoothstep(.02,.08,s))+.06*smoothstep(.08,.14,s)*(1.-smoothstep(.14,.3,s));t*=1.-.12*(1.-smoothstep(0.,.05,min(e,8.-e)));let rolls=mix(c,c*tone,rc_detail(wp,1.))*(1.-.3*rc_thin(min(s,1.-s),.05,lm_width(wp),1.));t=mix(rolls,t,rc_detail(wp,.4));let cq=q/vec2(5.,4.)+vec2(seed*3.7);let id=floor(cq);let f=fract(cq);let h=vec3(lm_hash12(id),lm_hash12(id+vec2(7.3)),lm_hash12(id+vec2(19.1)));let lo=vec2(.1)+.3*h.xy;let hi=lo+vec2(.25)+.3*h.yz;let ins=step(lo,f)*step(f,min(hi,vec2(.95)));let rim2=step(lo-vec2(.015),f)*step(f,min(hi,vec2(.95))+vec2(.015));let repair=ins.x*ins.y*step(.78,h.z);let rim=rim2.x*rim2.y*step(.78,h.z)-repair;t=mix(t,mix(vec3(rc_luma(c)),c,.6)*(.84+.08*vnoise(wp*3.)),repair*rc_detail(wp,1.));t=mix(t,c*1.18,rim*.7*rc_detail(wp,.3));t*=1.+(vnoise(wp*25.)-.5)*.1*rc_detail(wp,.05);return rc_flat_age(t,wp,q,seed);
}
fn rc_membrane(c:vec3<f32>,wp:vec2<f32>,q:vec2<f32>,seed:f32)->vec3<f32>{
 let row=floor(q.y/2.);let s=fract(q.y/2.)*2.;let along=q.x/18.+lm_hash12(vec2(row,seed*37.));let e=fract(along)*18.;let tone=.96+.08*lm_hash12(vec2(row,floor(along))+vec2(seed*11.));var t=c*tone;let weld=1.-smoothstep(.015,.045,s);let edge=1.-smoothstep(0.,.015,s);t*=1.+.12*weld-.22*edge;t=mix(mix(c,c*tone,rc_detail(wp,2.)),t,rc_detail(wp,.25));t*=1.-(.12+.06*vnoise(wp*2.))*(1.-smoothstep(.04,.16,s))*rc_detail(wp,.6);t*=1.-.14*(1.-smoothstep(0.,.06,min(e,18.-e)))*rc_detail(wp,.4);t*=.97+.06*vnoise(wp*1.3)+(vnoise(wp*6.+vec2(2.))-.5)*.05*rc_detail(wp,.1);return rc_flat_age(t,wp,q,seed);
}
fn rc_planted(c:vec3<f32>,wp:vec2<f32>)->vec3<f32>{
 let d1=rc_detail(wp,.3);let d2=rc_detail(wp,.1);let grow=smoothstep(.35,.7,fbm2(wp*.12+vec2(3.)));var t=mix(c*vec3(1.1,.88,.7),c*vec3(.95,1.25,.72),grow);t*=.82+.3*fbm2(wp*.7+vec2(9.));t*=.85+.3*mix(.5,vnoise(wp*2.6),d1);t*=1.+(vnoise(wp*9.+vec2(3.1))-.5)*.25*d2;let cq=wp*4.;let id=floor(cq);let h=lm_hash12(id+vec2(17.));let rr=(.045+.03*fract(h*13.))*4.;let o=fract(cq)-vec2(.5)-(vec2(fract(h*7.),fract(h*31.))-vec2(.5))*.4;let plant=(1.-smoothstep(rr*.7,rr,length(o)))*step(.45,h)*rc_detail(wp,.12);var tint=c*vec3(1.7,1.6,1.3)+vec3(.02);if h<.65{tint=c*vec3(1.25,1.45,.75);}else if h<.85{tint=c*vec3(1.4,.95,.72);}t=mix(t,tint,plant*.5);return mix(t,c*vec3(1.15,1.3,.8),smoothstep(.72,.85,fbm2(wp*1.1+vec2(19.)))*.35*d1);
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
// Source webgpu/buildings.ts roofLines, using actual source edge attributes.
fn rc_lines(c0:vec3<f32>,f:vec4<f32>,n:vec3<f32>,w:f32)->vec3<f32>{
 let kind=floor((f.xyz+vec3(.01))/100.);let d=max(f.xyz-kind*100.,vec3(0.));let aa=max(w,.02);
 let ridge=rc_near(kind,d,1.);let valley=rc_near(kind,d,2.);let eave=rc_near(kind,d,3.);let verge=rc_near(kind,d,4.);let wall=rc_near(kind,d,5.);var c=c0;
 if n.y>.97{let kerb=min(eave,verge);c*=mix(.8,1.,smoothstep(.3,.9,kerb));c=mix(c,mix(c,vec3(.2,.2,.19),.75),rc_cover(kerb,.3,aa));c=mix(c,vec3(.33,.33,.32),rc_cover(kerb,.09,aa)*.6);c*=mix(.66,1.,smoothstep(0.,.9,wall));}
 else{c*=1.+(1.-smoothstep(.15,1.1,ridge))*.07;c=mix(c,c*1.28+vec3(.02),rc_cover(ridge,.15,aa));c*=mix(.72,1.,smoothstep(0.,.85,valley));c=mix(c,vec3(.1,.105,.11),rc_cover(valley,.09,aa)*.7);c*=mix(.84,1.,smoothstep(.1,.65,eave));c=mix(c,vec3(.085,.085,.09),rc_cover(eave,.13,aa)*.85);c=mix(c,c*.5+vec3(.11,.11,.115),rc_cover(verge,.12,aa)*.75);c*=mix(.68,1.,smoothstep(0.,.7,wall));c=mix(c,vec3(.16,.165,.17),rc_cover(wall,.1,aa)*.6);}
 return c;
}
fn roof_clutter_colour(base:vec3<f32>,world:vec3<f32>,n:vec3<f32>,f:vec4<f32>)->vec3<f32>{
 let wp=vec2(world.x,-world.z);let w=lm_width(wp);var c=base;var weather=true;
 if n.y>.15 {
  if abs(f.w-10.)<.5{c=rc_roof_window(f);weather=false;}
  else if roof_weather.value.y<.5{if n.y>.97&&(f.w<.5||f.w>4.5){
   var m=floor(f.w+.001);let seed=rc_seed(base);let q=rc_axes(wp,f.w);var rb=base;
   if m>4.5&&m<5.5{let hi=max(rb.r,max(rb.g,rb.b));let sat=(hi-min(rb.r,min(rb.g,rb.b)))/max(hi,.001);if sat>=.4{m=select(8.,10.,rb.b>rb.r*1.3&&rb.b>=rb.g);}}
   if m>5.5&&m<7.5{rb*=min(1.,.17/max(rc_luma(rb),.01));}if m<7.5{rb=mix(vec3(rc_luma(rb)),rb,.75);}
   if m>11.5&&m<12.5{c=rc_fan(rb,f,wp);}else if m>9.5{c=rc_glass(rb,wp,q);}else if m>8.5{c=rc_paving(rb,wp);}else if m>7.5{c=rc_planted(rb,wp);}else if m>5.5&&m<6.5{c=rc_membrane(rb,wp,q,seed);}else if m>4.5&&m<5.5{c=rc_bitumen(rb,wp,q,seed);}else{c=rc_flat(rb,wp,q,seed);}c=rc_weather(c,rb,wp,n,0.);weather=false;
  }else if f.w>12.5&&f.w<13.5{c=rc_solar(f,wp);weather=false;}
  else if f.w>2.5&&f.w<4.5{c=rc_sheet(c,wp,n,step(3.5,f.w),w);}
  else if f.w>1.5&&f.w<2.5{c=lm_tiles(c,wp,n,w,true);}else if (f.w>.5&&f.w<1.5)||max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b))>=.08{c=lm_beaver(c,wp,n,w);}else{c=lm_tiles(c,wp,n,w,true);}
  if weather{c=rc_weather(c,base,wp,n,select(0.,1.,f.w>.5&&f.w<1.5&&roof_weather.value.z<.5));}
  if n.y>=.5&&abs(f.w-10.)>=.5{c=rc_lines(c,f,n,lm_width(wp));}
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
 diffuse=roof_clutter_colour(diffuse,input.world,normalize(input.geometry_normal),input.facade);
 var n=normalize(input.geometry_normal);let bare=select(0.,1.-smoothstep(.01,.25,roof_weather.value.x),covered);var skin=Skin(vec3(1.),vec2(0.),.8,0.,vec4(0.));
 if(bare>0.){
  skin=rk_skin(kind,input.color.rgb,vec2(input.world.x,-input.world.z),n,input.facade.xyz);diffuse=mix(diffuse,mix(diffuse*skin.tint,skin.bare.rgb,skin.bare.a),bare);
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
