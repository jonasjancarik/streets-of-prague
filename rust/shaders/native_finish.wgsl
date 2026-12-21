// Actual Source7/10/14/16 opaque Lambert; same native Window glow/reflection.
// The window behind an authored block's glass. Detail x is 300 + the place across
// the opening, w is twice the household's number + the height in the opening.
struct Pane {color:vec3<f32>,cloth:f32,open_air:f32};
fn pane_hash(n:f32,salt:f32)->f32{return fract(sin(n*12.9898+salt*78.233)*43758.5453);}
// The room itself: walls, floor, ceiling, some furniture and a lamp, lit by its
// window. Sizes in metres from the lower left corner of the opening.
fn room_behind(pos:vec2<f32>,way:vec3<f32>,size:vec2<f32>,household:f32)->vec3<f32>{
 let low=vec2(-mix(.35,1.6,pane_hash(household,11.)),-.85);let high=vec2(size.x+mix(.35,1.6,pane_hash(household,12.)),size.y+.40);let depth=mix(3.4,5.2,pane_hash(household,13.));
 let tx=select(pos.x-low.x,high.x-pos.x,way.x>0.)/max(abs(way.x),1e-4);let ty=select(pos.y-low.y,high.y-pos.y,way.y>0.)/max(abs(way.y),1e-4);let tz=depth/way.z;
 let far=min(min(tx,ty),tz);let hit=vec3(pos,0.)+way*far;
 let paper=mix(vec3(.62,.57,.47),mix(vec3(.50,.55,.50),vec3(.66,.64,.60),pane_hash(household,14.)),step(.4,pane_hash(household,15.)));
 var c=paper;
 if(tz<=far+1e-4){
  // A wardrobe or shelves, a door or a picture on the far wall.
  let x=hit.x-size.x*.5;let y=hit.y+.85;let at=mix(-1.1,1.1,pane_hash(household,16.));
  let chest=step(abs(x-at),.48)*step(y,mix(.9,2.05,step(.5,pane_hash(household,17.))));
  c=mix(c,vec3(.17,.10,.06)*(1.-.3*step(.92,fract((x-at)*2.1))),chest);
  let art=max(abs(x+at*.9)-.30,abs(y-1.62)-.22);c=mix(c,mix(vec3(.33,.30,.24),vec3(.12,.09,.06),step(-.035,art)),step(art,0.)*(1.-chest));
 }else if(ty<=far+1e-4){c=select(vec3(.23,.14,.08)*(.85+.3*fract(floor(hit.x*8.)*.618)),vec3(.78,.77,.73),way.y>0.);}
 let from_window=length(hit-vec3(size.x*.5,size.y*.55,0.));
 c=c*(.030+.20/(1.+from_window*from_window*.55));
 // A paper or glass shade on its flex.
 let lamp=vec3(size.x*.5+mix(-.5,.5,pane_hash(household,18.)),high.y-.62,depth*.45);let s=dot(lamp-vec3(pos,0.),way)/dot(way,way);let miss=(vec3(pos,0.)+way*s-lamp).xy;
 let globe=1.-smoothstep(.13,.15,length(miss*vec2(1.,1.25)));let flex=(1.-smoothstep(.003,.012,abs(miss.x)))*step(0.,miss.y);
 return mix(c,vec3(.13,.125,.11)*(1.+miss.y*2.),max(globe,flex*.5));
}
// Gathered cloth: x the light it gives back, y how closely it is woven here.
// Pleats run down from the rail, wander a little, and open towards the hem.
fn pleats(at:vec2<f32>,per_metre:f32,drop:f32,salt:f32,soft:f32,light_side:f32)->vec2<f32>{
 let wander=(vnoise(vec2(at.x*2.6+salt,at.y*.8))-.5)*1.5*(1.2-drop)+(vnoise(vec2(at.x*7.+salt,2.))-.5)*1.4;
 let phase=at.x*per_metre*6.2832+wander*2.;let deep=sin(phase);let fine=sin(phase*2.3+wander*3.+salt);
 let height=deep*.72+fine*.28;let slope=cos(phase)*.72+cos(phase*2.3+wander*3.+salt)*.5;
 let shade=mix(.40,1.,smoothstep(-1.,.75,height))*(1.+slope*.16*light_side);
 return vec2(mix(.80,shade,soft),mix(.5,smoothstep(.9,-.6,abs(slope)*-.6+height*.35+.2),soft));
}
fn behind_glass(input:Output,width:f32)->Pane{
 let household=floor(input.detail.w*.5+.001);let u=clamp(relief_modulo(input.detail.x,2.),0.,1.);let v=clamp((input.detail.w-household*2.)/.98,0.,1.);
 let n=normalize(input.geometry_normal);let eye=normalize(camera.eye.xyz-input.world);
 let along=vec3(n.z,0.,-n.x);let size=vec2(1.15,2.05);let pos=vec2(u,v)*size;
 let way=vec3(-dot(eye,along),-eye.y,max(dot(eye,n),.16));let shift=way.xy/way.z;
 var c=room_behind(pos,way,size,household);
 if(household<.5){return Pane(c*.8,0.,1.);}
 if(household>498.5){return Pane(c*.55,0.,0.);}
 let kind=pane_hash(household,1.);let tone=pane_hash(household,2.);var cloth=0.;
 let soft=fade(width,.006,.03);let sun_side=select(-1.,1.,dot(sun_way(),along)>0.);
 // The inner casement of a box window stands a hand and a half behind the glass;
 // cloth hangs behind it, blinds and pots stand between the two.
 let hang=pos+shift*.21;let at=hang/size;
 let linen=mix(vec3(.50,.48,.42),vec3(.60,.60,.57),tone);
 if(kind<.36){
  // Net, the common case; a fifth hang only over the lower part, from a rod.
  let half_height=pane_hash(household,3.)<.22;let top=select(1.05,.62,half_height);
  let p=pleats(hang,mix(7.,11.,tone),at.y,household,soft,sun_side);
  let hem=.035+.008*sin(hang.x*70.);let lace=step(.5,vnoise(hang*vec2(95.,95.)+vec2(household)))*step(at.y,.14)*soft;
  let there=step(at.y,top)*step(hem*.6,at.y+.01);
  cloth=there*clamp(mix(.44,.80,p.y)+.10*(1.-smoothstep(hem,hem+.012,at.y))-lace*.22,0.,.92);
  c=mix(c,linen*p.x,cloth);
  if(half_height){let rod=1.-smoothstep(.006,.010,abs(at.y-top));c=mix(c,vec3(.30,.22,.10),rod);cloth=max(cloth,rod);}
 }else if(kind<.62){
  // Curtains at the sides, straight or tied back, mostly over a thin net.
  if(tone<.7){let p=pleats(hang+vec2(3.1),9.,at.y,household+5.,soft,sun_side);let net=mix(.22,.48,p.y);c=mix(c,linen*p.x*.95,net);cloth=net;}
  let tied=pane_hash(household,19.)<.4;let edge=min(at.x,1.-at.x);let left=select(4.,5.,at.x>.5);
  var gap=mix(.13,.27,pane_hash(household,4.))*mix(.85,1.15,pane_hash(household,left));
  if(tied){let waist=abs(at.y-.36);gap=gap*mix(.42,1.45,smoothstep(0.,.62,waist))+.02;}
  let side=1.-smoothstep(gap,gap+.012+width*.5,edge+(vnoise(vec2(at.y*3.,household+left))-.5)*.03);
  var dye=vec3(.55,.50,.40);if(tone>.18){dye=vec3(.30,.33,.27);}if(tone>.36){dye=vec3(.26,.30,.35);}if(tone>.52){dye=vec3(.40,.33,.23);}if(tone>.68){dye=vec3(.50,.48,.45);}if(tone>.86){dye=vec3(.34,.16,.13);}
  let p=pleats(vec2(edge/max(gap,.03)*.20,hang.y),mix(17.,24.,tone),at.y,household+left,soft,select(-sun_side,sun_side,at.x<.5));
  let weave=1.+(vnoise(hang*vec2(210.,60.))-.5)*.18*fade(width,.002,.007);let print=select(1.,mix(.90,1.07,smoothstep(.52,.60,vnoise(hang*31.+vec2(household)))),pane_hash(household,20.)<.3);
  c=mix(c,dye*p.x*weave*print,side*.97);cloth=max(cloth,side);
  if(tied){let band=side*(1.-smoothstep(.014,.020,abs(at.y-.36-edge*.12)));c=mix(c,dye*.55,band);}
 }else if(kind<.74){
  // A roller blind part of the way down, its hem bar and its cord.
  let low=mix(.30,.88,pane_hash(household,5.));cloth=smoothstep(low,low+.004+width*.4,at.y);
  let bar=1.-smoothstep(.007,.011,abs(at.y-low-.010));let wave=1.+(vnoise(vec2(hang.x*3.+household,hang.y*.6))-.5)*.16;
  c=mix(c,mix(vec3(.56,.53,.45),vec3(.47,.41,.31),tone)*wave*mix(.80,1.,smoothstep(low,low+.05,at.y)),cloth*.96);c=mix(c,vec3(.40,.38,.34),bar*step(low,at.y+.02));
  let cord=(1.-smoothstep(.0015,.003+width*.5,abs(hang.x-size.x*.5)))*step(low-.12,at.y)*step(at.y,low);c=mix(c,vec3(.45,.43,.38),cord*soft);
 }else if(kind<.84){
  // Slatted blinds between the panes, some half raised, one side hung lower.
  let between=pos+shift*.07;let q=between/size;let tilt=(pane_hash(household,21.)-.5)*.05*step(.6,tone);
  let low=select(0.,mix(.2,.7,tone),pane_hash(household,6.)<.6)+q.x*tilt;let row=fract((between.y+q.x*tilt)*40.);let slat=smoothstep(0.,.25,row)*(1.-smoothstep(.72,.95,row));
  let shut=mix(.45,1.,pane_hash(household,22.));cloth=smoothstep(low,low+.004,q.y)*mix(.72,clamp(slat+shut-.45,0.,1.),soft);
  c=mix(c,vec3(.55,.55,.52)*mix(.82,mix(.55,1.05,row),soft),cloth);
  let tape=(1.-smoothstep(.004,.007,abs(abs(q.x-.5)-.26)))*smoothstep(low,low+.004,q.y);c=mix(c,vec3(.42,.42,.40),tape*soft);
 }
 // Pots on the inner sill, before the cloth.
 let ledge=(pos+shift*.10)/size;
 if(pane_hash(household,8.)<.24&&ledge.y<.36){
  let slot=floor(ledge.x*4.+tone);let id=household+slot;let x=(fract(ledge.x*4.+tone)-.5)*size.x*.25;let y=ledge.y*size.y;
  if(pane_hash(id,23.)<.62){
   let pot=step(y,.13)*step(abs(x),.050+y*.16);let tall=mix(.22,.62,pane_hash(id,9.));var leaf=0.;var shade=.5;
   for(var k=0;k<7;k++){let r=pane_hash(id*7.+f32(k),24.);let lean=(r-.5)*2.;let stem=clamp((y-.11)/tall,0.,1.);let bend=lean*stem*stem*.15+lean*.015;let blade=.020*sin(3.1416*clamp(stem*1.02,0.,1.))+.003;
    let hit=(1.-smoothstep(blade*.8,blade+width*.5,abs(x-bend)))*step(.11,y)*step(y,.11+tall*(.55+.45*pane_hash(id*7.+f32(k),25.)));if(hit>leaf){leaf=hit;shade=pane_hash(id*7.+f32(k),26.);}}
   c=mix(c,mix(vec3(.045,.085,.028),vec3(.13,.19,.065),shade)*(.7+y),leaf);c=mix(c,mix(vec3(.36,.17,.09),vec3(.52,.51,.47),step(.55,pane_hash(id,27.)))*(1.-abs(x)*6.),pot);cloth=max(cloth,max(leaf,pot));
  }
 }
 if(pane_hash(household,10.)<.86){
  let q=(pos+shift*.14)/size;let e=max(width*.6,.004);
  let bars=max(max(1.-smoothstep(.030,.030+e,abs(q.x-.5)),smoothstep(.945-e,.945,max(q.x,1.-q.x))),max(1.-smoothstep(.022,.022+e,abs(q.y-.70)),smoothstep(.955-e,.955,max(q.y,1.-q.y))));
  let lit=mix(.10,.30,1.-smoothstep(.2,1.05,q.y))*(1.-.5*(1.-smoothstep(0.,.010,abs(abs(q.x-.5)-.026))));
  c=mix(c,vec3(1.,.97,.90)*lit,bars);
 }
 // Dust greys the foot and corners of the pane.
 let film=(1.-smoothstep(0.,.16,v))*.5+(1.-smoothstep(0.,.07,min(u,1.-u)))*.35;c=mix(c,vec3(.17,.165,.15),film*(.35+.65*vnoise(vec2(u*31.,v*19.)+vec2(household)))*.5);
 return Pane(c,cloth,0.);
}
@fragment fn fs_finish(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let kind=floor(input.detail.z+.5);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let dwx=dpdxCoarse(input.world);let dwy=-dpdyCoarse(input.world);
 var diffuse=vec3(.022,.032,.040);var pane=Pane(vec3(0.),0.,0.);
 if(kind==10.){
  diffuse=input.color.rgb*.79;
  if((u32(frame.parameters.z)&2u)==0u){diffuse=mix(diffuse,grime(diffuse,f,length(abs(dx.xy)+abs(dy.xy))),mix(.90,.40,smoothstep(.2,1.6,f.y)));
   diffuse=wall_tags(diffuse,f,input.world,dx.xy,dy.xy,0.);
  }
 }else if(kind==14.){diffuse=mix(vec3(luma(input.color.rgb)),vec3(.66,.65,.60),.55);}
 else if(input.detail.x>=299.5){pane=behind_glass(input,length(abs(dx.xy)+abs(dy.xy)));diffuse=pane.color;}
 else if(kind==16.){diffuse=select(vec3(.046,.070,.083),vec3(.16,.21,.24),floor(input.detail.x+.5)==125.);}
 diffuse=diffuse*(input.detail.y*mix(1.,.84,frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(scan(f,input.detail).gb-vec2(.5))*(frame.parameters.y*.16);let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 var glow=vec3(0.);if(kind==7.||kind==16.){
  let view=normalize(camera.eye.xyz-input.world);let ray=reflect(-view,n);let style=floor(f.w);let zone=select(select(select(1.,3.,style==4.),2.,style==3.),0.,style==1.);
  let height=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);var street=vec4(0.);if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel(strips,strip_sampler,vec2(atan2(ray.z,ray.x)/6.283185307179586+.5,1.-(zone+clamp(height,.01,.99))/7.),1.5);}
  let fresnel=pow(1.-abs(dot(view,n)),4.)*.48+.10;let reflection=street.rgb*street.a*fresnel*(1.-smoothstep(.42,.77,ray.y))*(1.-light.control.w*.8);
  glow=window_glow(input,f,b,select(diffuse,vec3(.022,.032,.040),input.detail.x>=299.5),nw,dwx,dwy,dx.x,dy.x)*.72+reflection;
  if(input.detail.x>=299.5){
   // Curtains take the lamplight behind them; an open window has no reflection.
   let day=1.-smoothstep(.01,.12,light.control.w);
   glow=glow*mix(vec3(1.),vec3(.92,.80,.62),pane.cloth*(1.-day))*(1.-pane.open_air*day*.94);
  }
 }
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=(vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud))))*(diffuse*vec3(.3183098861837907));
 let indirect=(hemi*(diffuse*vec3(.3183098861837907)))*(input.sky*.7+.3);var relief=vec2(1.);if(input.detail.x>=301.5){let cell=relief_cell(f);let n0=normalize(input.geometry_normal);relief=relief_light(u32(floor((input.detail.x-300.)*.5)),vec3(cell.xy,-100.),cell.z,sun_way(),atan2(n0.x,n0.z),length(abs(dx.xy)+abs(dy.xy)));}
 let rgba=max(vec4(direct*relief.x+indirect*relief.y+glow+diffuse*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
