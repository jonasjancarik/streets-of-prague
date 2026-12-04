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
fn rc_age(c0:vec3<f32>,wp:vec2<f32>,seed:f32)->vec3<f32>{var c=c0*(.95+.1*fbm2(wp*.045+vec2(seed*31.)));let dq=wp/14.+vec2(seed*5.3);let id=floor(dq);let off=(fract(dq)-vec2(.3)-.4*vec2(lm_hash12(id+vec2(3.1)),lm_hash12(id+vec2(8.7))))*14.;let has=step(.3,lm_hash12(id+vec2(1.3)));let r=2.+2.2*lm_hash12(id+vec2(5.9));let d=length(off)/r+(fbm2(wp*.22+vec2(seed*7.))-.5)*1.3+(vnoise(wp*.9)-.5)*.3;let grime=(1.-smoothstep(.15,1.,d))*has;let tide=smoothstep(.8,.97,d)*(1.-smoothstep(.97,1.12,d))*has;c=mix(c,c*vec3(.74,.72,.69),grime*.7);c*=1.-.12*tide*rc_detail(wp,.3);return mix(c,vec3(.07),(1.-smoothstep(.12,.16,length(off)))*has*.85*rc_detail(wp,.2));}
fn rc_weather(c0:vec3<f32>,base:vec3<f32>,wp:vec2<f32>,n:vec3<f32>,more:f32)->vec3<f32>{let seed=rc_seed(base);let age=.25+.75*smoothstep(.2,.9,fract(seed*7.3+vnoise(wp*.02)*.35));let flat=smoothstep(.85,.97,n.y);let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0000001));let s=vec2(dot(wp,vec2(-down.y,down.x)),dot(wp,down));let north=.5+.5*down.y;let d=rc_detail(wp,.3);let clump=fbm2(wp*.35+vec2(seed*40.));let moss=smoothstep(.5-.13*more,.72,clump+(north-.5)*(.18+.12*more))*mix(age,1.,.4*more)*mix(.9,.2,flat)*d;var c=mix(c0,c0*vec3(.62,.82,.42)+vec3(.01,.03,0.),moss*(.75+.13*more));let streak=smoothstep(.5,.85,vnoise(vec2(s.x*2.2+seed*50.,s.y*.1)));c*=1.-streak*.22*age*(1.-flat)*d;return c*(1.-.1*flat*age*smoothstep(.5,.8,fbm2(wp*.12+vec2(seed*9.))));}
fn roof_clutter_colour(base:vec3<f32>,world:vec3<f32>,n:vec3<f32>,f:vec4<f32>)->vec3<f32>{
 let wp=vec2(world.x,-world.z);var c=base;
 if n.y>.15 {
  if f.w>2.5&&f.w<4.5{c=rc_sheet(c,wp,n,step(3.5,f.w));}
  else if n.y<=.97 {if f.w>1.5&&f.w<2.5{c=lm_slate(c,wp,n);}else if (f.w>.5&&f.w<1.5)||max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b))>.08{c=lm_beaver(c,wp,n);}else{c=lm_slate(c,wp,n);}}
  else{c*=.86+.22*lm_fbm(wp*.5);c*=1.+(vnoise(wp*7.)-.5)*.22*rc_detail(wp,.15)+(vnoise(wp*23.+vec2(5.))-.5)*.2*rc_detail(wp,.05);c*=1.+(vnoise(wp*2.2+vec2(9.1))-.5)*.12*rc_detail(wp,.45);c=rc_age(c,wp,rc_seed(base));}
  c=rc_weather(c,base,wp,n,select(0.,1.,f.w>.5&&f.w<1.5));
  c*=mix(1.,.72,frame.parameters.x);
  let snow=roof_weather.value.x;if snow>.01{let cover=smoothstep(0.,.25,snow*smoothstep(.25,.7,n.y)*1.2-.45*fbm2(wp*.4));c=mix(c,vec3(.8,.82,.86)*(.93+.07*vnoise(wp*3.)),cover);}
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
 let modules=b>.5&&!(input.detail.w<0.&&f.y<storey(f).x);
 var diffuse=input.color.rgb;
 if(modules){diffuse=module_at(input,f,b,dx,dy);}
 diffuse=roof_clutter_colour(diffuse,input.world,normalize(input.geometry_normal),input.facade);
 let n=normalize(input.geometry_normal);let nv=normalize((transforms.view*vec4(transforms.relief_normal*n,0.)).xyz);
 let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(modules){glow=window_glow(input,f,b,diffuse,nw,dwx,dwy,dx.x,dy.x);}
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);
 let rgba=max(vec4(direct+indirect+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
