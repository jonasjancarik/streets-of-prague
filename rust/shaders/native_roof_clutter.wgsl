fn lm_hash12(p:vec2<f32>)->f32{var p3=fract(vec3(p.x,p.y,p.x)*.1031);p3+=vec3(dot(p3,p3.yzx+vec3(33.33)));return fract((p3.x+p3.y)*p3.z);}
fn lm_noise(p:vec2<f32>)->f32{let i=floor(p);let f=p-i;return textureSampleLevel(source_noise,noise_sampler,((i-256.*floor(i/256.))+f*f*(vec2(3.)-2.*f)+vec2(.5))/256.,0.).r;}
fn lm_fbm(p0:vec2<f32>)->f32{var p=p0;var a=.5;var s=0.;for(var i=0;i<4;i++){s+=a*lm_noise(p);p=p*2.03+vec2(11.7);a*=.5;}return s;}
fn lm_blocks(p:vec2<f32>,size:vec2<f32>)->vec2<f32>{var q=p/size;let row=floor(q.y);q.x+=step(1.,row-2.*floor(row/2.))*.5;let c=floor(q);let f=fract(q);let e=min(f,vec2(1.)-f)*size;return vec2(min(e.x,e.y),lm_hash12(c));}
fn lm_width(p:vec2<f32>)->f32{return length(abs(dpdxCoarse(p))+abs(dpdyCoarse(p)));}
fn lm_mottle(q:vec2<f32>,w:f32,row_map:f32)->f32{let fine=(lm_noise(vec2(q.x/1.4,q.y/.6)+vec2(3.7))-.5)*.2;let broad=(lm_noise(vec2(q.x/4.5,q.y/1.8)+vec2(11.3))-.5)*.16;return 1.+fine*(1.-smoothstep(row_map*1.2,row_map*2.6,w))+broad;}
fn lm_slate(c0:vec3<f32>,wp:vec2<f32>,n:vec3<f32>)->vec3<f32>{
 let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0001));let across=vec2(-down.y,down.x);let size=vec2(.3,.22);let q=vec2(dot(wp,across),dot(wp,down)/max(n.y,.3));let b=lm_blocks(q,size);let row=fract(q.y/size.y);let row_tone=.96+.08*lm_hash12(vec2(floor(q.y/size.y),4.7));var t=c0*(.9+.2*b.y);t*=mix(vec3(1.07,.95,.86),vec3(.95,1.,1.05),fract(b.y*7.3));t*=(.8+.25*smoothstep(0.,.4,row))*row_tone;t=mix(t*.72,t,smoothstep(0.,.012,b.x));let mean=c0*vec3(.98,.945,.925);let rows=mean*(.8+.25*smoothstep(0.,.4,row))*row_tone;let row_map=max(n.y,.3)*size.y;let w=lm_width(wp);let tiles_seen=1.-smoothstep(size.x*.25,size.x*.7,w);let rows_seen=1.-smoothstep(row_map*.3,row_map*.7,w);var c=mix(mean*.99,mix(rows,t,tiles_seen),rows_seen)*lm_mottle(q,w,row_map);c*=.88+.24*lm_fbm(wp*.22);return mix(c,c*vec3(.86,.9,.8),smoothstep(.62,.75,lm_fbm(wp*.09+vec2(4.)))*.7);
}
fn lm_beaver_end(x:f32)->f32{let u=fract(x)*2.-1.;return 1.-.32*(1.-sqrt(max(0.,1.-u*u)));}
fn lm_beaver(c0:vec3<f32>,wp:vec2<f32>,n:vec3<f32>)->vec3<f32>{
 let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0001));let q=vec2(dot(wp,vec2(-down.y,down.x)),dot(wp,down)/max(n.y,.3))/vec2(.18,.3);let row=floor(q.y);let fy=fract(q.y);let top=step(fy,lm_beaver_end(q.x));let under=(1.-top)*step(fy,lm_beaver_end(q.x+.5));let x=q.x+.5*(1.-top);let col=floor(x);let fx=fract(x);let h=lm_hash12(vec2(col,row*2.+1.-top));let weather_patch=lm_noise(vec2(col,row)*.23);let row_tone=.96+.08*lm_hash12(vec2(row,4.7));var t=c0*(.8+.28*h)*(1.08-.28*smoothstep(.55,.85,weather_patch));t*=mix(vec3(1.06,.97,.9),vec3(.9,.94,1.),fract(h*7.3));t*=(.9+.14*smoothstep(0.,.6,fy))*row_tone;t*=mix(1.,mix(.45,.72,under),1.-top);t*=mix(.62,1.,smoothstep(0.,.05,min(fx,1.-fx)));let mean=c0*vec3(.93,.905,.9);let a=1.-clamp((1.-fy)/.32,0.,1.);let gap=1.-sqrt(max(0.,1.-a*a));let rows=mean*(.9+.14*smoothstep(0.,.6,fy))*(1.-.42*gap)*row_tone;let row_map=max(n.y,.3)*.3;let w=lm_width(wp);let tiles_seen=1.-smoothstep(.045,.126,w);let rows_seen=1.-smoothstep(row_map*.3,row_map*.7,w);var c=mix(mean*.99*.971,mix(rows,t,tiles_seen),rows_seen)*lm_mottle(q*vec2(.18,.3),w,row_map);c*=.9+.2*lm_fbm(wp*.22);return mix(c,c*vec3(.86,.9,.8),smoothstep(.62,.75,lm_fbm(wp*.09+vec2(4.)))*.7);
}

struct RoofWeather{value:vec4<f32>};
@group(1)@binding(11)var<uniform>roof_weather:RoofWeather;
fn rc_detail(p:vec2<f32>,size:f32)->f32{return 1.-smoothstep(size*.2,size*.7,lm_width(p));}
fn rc_thin(dist:f32,width:f32,w:f32,period:f32)->f32{let ww=max(w*.75,width);return(1.-smoothstep(ww*.35,ww,dist))*width/ww*(1.-smoothstep(period*.3,period*.6,w));}
fn rc_sheet(c:vec3<f32>,wp:vec2<f32>,n:vec3<f32>,copper:f32)->vec3<f32>{
 let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0001));let a=dot(wp,vec2(-down.y,down.x))/.6;let b=dot(wp,down)/2.4;let seam=fract(a);let pan=fract(sin(floor(a)*12.9898)*43758.5453);let sheet=fract(sin(floor(a)*78.233+floor(b)*37.719)*43758.5453);var tone=c*(.92+.09*pan);tone=mix(tone,tone*1.12,step(.93,sheet)*step(sheet,.97)*(1.-copper));tone=mix(tone,tone*vec3(1.02,.8,.62),step(.97,sheet)*(1.-copper));var t=tone*(1.+.07*(1.-smoothstep(0.,.035,seam))-.06*smoothstep(.94,1.,seam));t=mix(t,t*vec3(.82,1.1,1.02)+vec3(.02,.06,.05),copper*smoothstep(.45,.8,lm_fbm(wp*.25))*.7);let w=lm_width(wp);let lines=mix(c,tone,rc_detail(wp,.6))*(1.-.25*rc_thin(min(seam,1.-seam)*.6,.03,w,.6));return mix(lines,t,rc_detail(wp,.3))*(.95+.1*lm_fbm(wp*.04));
}
fn rc_seed(c:vec3<f32>)->f32{let k=floor(c*255.+vec3(.5));return lm_hash12(k.xy+k.z*vec2(.37,1.71));}
fn rc_weather(c0:vec3<f32>,base:vec3<f32>,wp:vec2<f32>,n:vec3<f32>,more:f32)->vec3<f32>{let seed=rc_seed(base);let age=.25+.75*smoothstep(.2,.9,fract(seed*7.3+vnoise(wp*.02)*.35));let flat=smoothstep(.85,.97,n.y);let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0000001));let s=vec2(dot(wp,vec2(-down.y,down.x)),dot(wp,down));let north=.5+.5*down.y;let d=rc_detail(wp,.3);let clump=fbm2(wp*.35+vec2(seed*40.));let moss=smoothstep(.5-.13*more,.72,clump+(north-.5)*(.18+.12*more))*mix(age,1.,.4*more)*mix(.9,.2,flat)*d;var c=mix(c0,c0*vec3(.62,.82,.42)+vec3(.01,.03,0.),moss*(.75+.13*more));let streak=smoothstep(.5,.85,vnoise(vec2(s.x*2.2+seed*50.,s.y*.1)));c*=1.-streak*.22*age*(1.-flat)*d;return c*(1.-.1*flat*age*smoothstep(.5,.8,fbm2(wp*.12+vec2(seed*9.))));}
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
fn rc_fan(c:vec3<f32>,f:vec4<f32>,wp:vec2<f32>)->vec3<f32>{let p=vec2(fract(f.x/f.z)-.5,f.y/f.z-.5)*f.z;let r=length(p);let radius=f.z*.4;let d=rc_detail(wp,.15);let grille=vec3(.05,.055,.06)*(1.+.8*(.5+.5*sin(r*70.))*d);var t=mix(c,c*1.08,1.-smoothstep(radius,radius+.06,r));t=mix(t,grille,1.-smoothstep(radius-.02,radius,r));return mix(t,vec3(.2,.21,.22),1.-smoothstep(.08,.1,r));}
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
 let wp=vec2(world.x,-world.z);var c=base;var weather=true;
 if n.y>.15 {
  if abs(f.w-10.)<.5{c=rc_roof_window(f);weather=false;}
  else if roof_weather.value.y<.5{if n.y>.97&&(f.w<.5||f.w>4.5){
   var m=floor(f.w+.001);let seed=rc_seed(base);let q=rc_axes(wp,f.w);var rb=base;
   if m>4.5&&m<5.5{let hi=max(rb.r,max(rb.g,rb.b));let sat=(hi-min(rb.r,min(rb.g,rb.b)))/max(hi,.001);if sat>=.4{m=select(8.,10.,rb.b>rb.r*1.3&&rb.b>=rb.g);}}
   if m>5.5&&m<7.5{rb*=min(1.,.17/max(rc_luma(rb),.01));}if m<7.5{rb=mix(vec3(rc_luma(rb)),rb,.75);}
   if m>11.5&&m<12.5{c=rc_fan(rb,f,wp);}else if m>9.5{c=rc_glass(rb,wp,q);}else if m>8.5{c=rc_paving(rb,wp);}else if m>7.5{c=rc_planted(rb,wp);}else if m>5.5&&m<6.5{c=rc_membrane(rb,wp,q,seed);}else if m>4.5&&m<5.5{c=rc_bitumen(rb,wp,q,seed);}else{c=rc_flat(rb,wp,q,seed);}c=rc_weather(c,rb,wp,n,0.);weather=false;
  }else if f.w>12.5&&f.w<13.5{c=rc_solar(f,wp);weather=false;}
  else if f.w>2.5&&f.w<4.5{c=rc_sheet(c,wp,n,step(3.5,f.w));}
  else if f.w>1.5&&f.w<2.5{c=lm_slate(c,wp,n);}else if (f.w>.5&&f.w<1.5)||max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b))>.08{c=lm_beaver(c,wp,n);}else{c=lm_slate(c,wp,n);}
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
 var diffuse=input.color.rgb;
 if(modules){diffuse=module_at(input,f,b,dx,dy);}
 diffuse=roof_clutter_colour(diffuse,input.world,normalize(input.geometry_normal),input.facade);
 let n=normalize(input.geometry_normal);let nv=normalize((transforms.view*vec4(transforms.relief_normal*n,0.)).xyz);
 let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(modules){glow=window_glow(input,f,b,diffuse,nw,dwx,dwy,dx.x,dy.x);}
 if light.control.w>.005&&n.y>.15&&abs(input.facade.w-10.)<.5{let lit=step(hash_of(floor(input.world.x*.7),floor(input.world.z*.7)),light.control.w*.6);let glass=step(.1,min(min(input.facade.x,1.-input.facade.x),min(input.facade.y,1.-input.facade.y)));glow=mix(vec3(1.,.62,.3),vec3(1.,.8,.55),hash_of(floor(input.world.z),3.))*lit*glass*.45;}
 if light.control.w>.005&&n.y>.15&&n.y<.5&&input.facade.z>.1{let f0=input.facade;let cell=floor(f0.x/f0.z*max(1.,floor(f0.z/3.2+.5)));let lit=step(hash_of(cell+floor(f0.z*8.+.5)*.04625,7.),light.control.w);glow=mix(vec3(1.,.62,.3),vec3(1.,.8,.55),hash_of(7.,cell))*lit*rc_mansard(f0,0.)*.55;}
 // Source roof-window / sheet-metal glints are independent of ROOF_DETAIL.
 if n.y>.15{let m=input.facade.w;let glass=abs(m-10.)<.5;let metal=m>2.5&&m<4.5;if glass||metal{let to_eye=normalize(camera.eye.xyz-input.world);let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0001));let wp=vec2(input.world.x,-input.world.z);let strip=floor(dot(wp,vec2(-down.y,down.x))/.6);let sheet=floor(dot(wp,down)/2.4);let pan=hash_of(strip,sheet*.37+strip*1.7)-.5;let turn=hash_of(sheet,strip+5.3)-.5;let lean=normalize(n+vec3(pan,0.,turn)*select(.09,.02,glass));let sun=normalize(transforms.sun_position.xyz-transforms.sun_target.xyz);let flash=pow(max(dot(reflect(-sun,lean),to_eye),0.),select(70.,220.,glass));let f0=input.facade;let cover=step(.1,min(min(f0.x,1.-f0.x),min(f0.y,1.-f0.y)));glow+=light.radiance.rgb*flash*select(.22,cover*1.6,glass);}}
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);
 let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,n.y>.15),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
