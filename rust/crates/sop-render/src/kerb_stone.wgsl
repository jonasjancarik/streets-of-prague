// Granite kerbs, stone by stone (first Source webgpu.ts graniteKerb/kerbHeight).
// `lay` runs along the kerb, `k` from the street arris: over the top to .3 at the
// pavement, below nought down the face. Existing scan, grit and controls only.
struct KerbStone{at:vec2<f32>,edge:f32,id:f32,own:vec3<f32>,poured:f32};
fn surface_kerb_joint(n:f32,i:f32)->f32{return n*3.12+i*1.04+(road_hash(vec2(n,i*7.+3.))-.5)*.42;}
fn surface_kerb_stone(p:vec2<f32>,lay:f32,k:f32)->KerbStone{
 let v=lay+(road_noise(p*23.)-.5)*.006;let n=floor(v/3.12);
 let j0=surface_kerb_joint(n,0.);let j1=surface_kerb_joint(n,1.);let j2=surface_kerb_joint(n,2.);let j3=surface_kerb_joint(n+1.,0.);
 var a=j2;var b=j3;var id=n*3.+2.;
 if(v<j0){a=surface_kerb_joint(n-1.,2.);b=j0;id=n*3.-1.;}else if(v<j1){a=j0;b=j1;id=n*3.;}else if(v<j2){a=j1;b=j2;id=n*3.+1.;}
 else if(v>=j3){a=j3;b=surface_kerb_joint(n+1.,1.);id=n*3.+3.;}
 // Each stone keeps its own small numbers, so the grain stays fine far out in the city.
 let own=grime_hash(vec2(id,id*.37+5.));
 // Old Prague, round Staroměstské náměstí, is edged in granite. Further out more and more stretches are cast concrete.
 let poured=step(road_hash(vec2(floor(id/41.),17.)),.75*smoothstep(3000.,6500.,distance(p,vec2(-3259.,3069.))));
 return KerbStone(vec2(v-a+own.x*40.,k+own.y*40.),min(v-a,b-v),id,own,poured);
}
// How far wheels and ploughs have broken the street arris back, in metres.
fn surface_kerb_spall(s:KerbStone)->f32{
 let u=s.at.x;let big=smoothstep(.56,.74,road_noise(vec2(u*6.3,s.own.z*91.)));
 let corner=(1.-smoothstep(.0,.045,s.edge))*step(.55,s.own.z)*.6;
 return max(big,corner)*(.009+.026*road_noise(vec2(u*31.,s.own.x*77.)))+.0035*road_noise(vec2(u*83.,3.));
}
// The scan's own grain, laid afresh on every stone. The slope of its place is known,
// so the jump from stone to stone draws no seam.
fn surface_kerb_scan(s:KerbStone,lay:f32,k:f32)->f32{let m=vec2(lay,k)*.775;return textureSampleGrad(asphalt_scan,asphalt_sampler,s.at*.775,dpdx(m),dpdy(m)).r;}
fn surface_kerb_joint_wide(s:KerbStone)->f32{return .002+.0045*road_noise(vec2(s.id,61.))*(.6+.8*road_noise(vec2(s.id*7.,s.at.y*31.)));}
fn surface_kerb_far(lay:f32,k:f32)->f32{return max(.0012,max(fwidth(lay),fwidth(k))*.62);}
fn surface_kerb_colour(base:vec3<f32>,p:vec2<f32>,lay:f32,k:f32)->vec3<f32>{
 let aa=surface_kerb_far(lay,k);
 if(asphalt_frame.control.y<=.5){
  // Source's low-detail material is concrete with the independent Look grit.
  var block=p/vec2(3.,2.4);block.x+=step(1.,block.y-2.*floor(block.y/2.))*.5;let e=min(fract(block),vec2(1.)-fract(block))*vec2(3.,2.4);let dl=1.-smoothstep(.2,.7,length(fwidth(p)));var plain=base*(road_fbm(p*.4)*.12+.9)*mix(.8,1.,smoothstep(.01,.04,min(e.x,e.y))*dl+1.-dl);let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){plain*=(1.-grit.x*.22)*(1.-grit.y*.12*(1.-smoothstep(.12,.42,length(fwidth(p)))));}
  return plain;
 }
 let s=surface_kerb_stone(p,lay,k);let seen=1.-smoothstep(.025,.15,aa);let near=1.-smoothstep(.003,.02,aa);
 let more=fract(s.own*vec3(37.1,53.7,71.3));
 // Grey-blue and warm granite from different quarries, some darker, some new.
 var stone=base*mix(vec3(.94,.985,1.04),vec3(1.05,.995,.93),smoothstep(.35,.8,more.x))*mix(.56,.86,s.own.x)*mix(1.,1.25,step(.92,more.y));
 stone*=.88+.24*road_noise(s.at*3.7);
 let scan=surface_kerb_scan(s,lay,k)-.5;stone*=vec3(1.)+scan*vec3(1.3,1.22,1.12)*mix(1.,.55,s.poured);
 // Concrete: one grey, blown pores, and gravel bared where the skin has gone.
 if(s.poured>.5){let bare=smoothstep(.5,.75,road_noise(s.at*5.1)*.55+road_noise(s.at*23.)*.45);
  let pebble=road_noise(s.at*74.);stone=base*vec3(.8,.81,.79)*(.92+.14*s.own.x)*(1.+scan*.5)*mix(1.,.62+.62*pebble,bare*near)*(1.-.32*smoothstep(.85,.95,road_noise(s.at*131.))*near);}
 if(near>0.&&s.poured<.5){
  let sharp=1.-smoothstep(.0009,.0042,aa);
  stone*=1.+(road_noise(s.at*89.)-.5)*.24*near;
  if(sharp>0.){
   let g=s.at*400.+(vec2(road_noise(s.at*260.),road_noise(s.at*260.+vec2(31.,7.)))-vec2(.5))*1.6;let big=grime_grain(g*.43+vec2(71.,13.));let small=grime_grain(g+vec2(big*9.));
   stone*=mix(1.,select(select(mix(1.02,1.22,big),.84,small<.46),.42,small<.13)*1.03,sharp*.85);
  }
 }
 let wide=surface_kerb_joint_wide(s);
 let along=max(.0012,fwidth(lay)*.62);
 let joint=(1.-smoothstep(wide-along,wide+along,s.edge))*min(1.,2.*wide/along)*(1.-smoothstep(.06,.25,along));
 let soil=vec3(.105,.09,.07)*(.65+.7*road_noise(p*47.));
 if(asphalt_frame.control.w<=.5){return mix(stone,soil,joint*.7);}
 let reach=surface_kerb_spall(s);let inside=abs(k)-reach;let ka=max(aa,.0012);
 let broken=(1.-smoothstep(-ka,ka,inside))*smoothstep(.007,.013,reach)*seen;
 // Tops are polished by soles in the middle and hold dirt in every hollow.
 let dirt=smoothstep(.35,.75,road_noise(s.at*vec2(2.3,9.))*.6+road_noise(p*17.)*.4);
 if(k<0.){
  // Splash and soot thicken down the face; tyres rub black bands along it.
  let down=smoothstep(.0,.115,-k);
  stone*=mix(vec3(.9,.885,.86),vec3(.4,.37,.32),clamp(down*.85+dirt*.3-.08,0.,1.));
  let scraped=smoothstep(.45,.68,road_noise(vec2(lay*.27,s.id*.13+5.)));
  let streak=smoothstep(.42,.66,road_noise(vec2(lay*1.7,k*70.+lay*.9))*.7+road_noise(vec2(lay*23.,k*190.))*.3);
  stone=mix(stone,vec3(.026,.026,.028),scraped*streak*smoothstep(.008,.025,-k)*(1.-smoothstep(.07,.115,-k))*.82*seen);
 }else{
  stone*=mix(vec3(1.03),vec3(.71,.68,.62),dirt*.75*seen);
  // The back edge vanishes under what the broom leaves behind.
  let swept=smoothstep(.255,.3,k+(road_noise(p*29.)-.5)*.035);
  stone=mix(stone,soil*1.35,swept*.7*seen);
 }
 // An old break has greyed, a fresh one shows clean stone.
 stone=mix(stone,mix(stone*.86,base*vec3(1.13,1.12,1.1)*(.8+.4*road_noise(s.at*61.)),step(.7,more.z)),broken);
 let rubbed=(1.-smoothstep(.0,.02,max(inside,0.)))*(1.-broken)*step(0.,k+.02)*seen;stone*=1.+rubbed*.16;
 stone=mix(stone,soil*select(1.,.6,k<0.),joint);
 let damp=smoothstep(.4,.7,road_noise(p*.35+vec2(19.)));
 let green=smoothstep(.35,.65,road_noise(p*11.));grime_close=1.-smoothstep(.0012,.0045,aa);
 return grime_moss(stone,max(joint,smoothstep(.27,.3,k)*.6)*seen*damp*green*.9,p);
}
// `away` is the distance from the arris on the side being drawn. It may run past nought
// at the very edge, and the curve goes on there, so the edge draws no line.
fn surface_kerb_height(p:vec2<f32>,lay:f32,k:f32,away:f32)->f32{
 let aa=surface_kerb_far(lay,k);let s=surface_kerb_stone(p,lay,k);
 let fade=1.-smoothstep(.008,.05,aa);let near=1.-smoothstep(.0022,.0075,aa);
 let wide=surface_kerb_joint_wide(s);
 // Ends are rounded over, and no two stones stand quite level.
 let end=1.-smoothstep(wide*.5,wide+max(.012,aa*4.),s.edge);
 let lean=(s.own.z-.5)*.014*(s.at.x-s.own.x*40.-.5)+(s.own.y-.5)*.07*k;
 // Tops are bush-hammered, faces only split: coarser and deeper.
 let face=step(k,-1e-6);
 let hewn=(road_noise(s.at*mix(26.,13.,face))-.5)*mix(mix(.0011,.0045,face),.0004,s.poured)+(road_noise(s.at*110.)-.5)*.0007*near;
 let reach=surface_kerb_spall(s);
 // The slope is read across neighbouring pixels: nothing may jump at a joint or the arris.
 // Lean runs on over the arris by itself; only the hewn skin has to end there.
 let whole=smoothstep(wide*.4,wide+max(.01,aa*3.),s.edge);let skin=smoothstep(0.,max(.008,aa*3.),away);
 // The arris is worn round, then broken back where something heavy climbed it.
 let round_=max(0.,1.-away/.024);
 let bite=(1.-smoothstep(.0014,.0042,aa))*max(0.,reach-away)*smoothstep(.007,.013,reach)*smoothstep(wide*.4,wide+aa*2.,s.edge);
 return (-end*end*.0055*(1.-smoothstep(.0012,.0042,aa))+(lean+(hewn+(surface_kerb_scan(s,lay,k)-.5)*.0011)*skin)*whole-round_*round_*.0055-bite*.42)*fade*asphalt_frame.control.y*asphalt_frame.control.w;
}
fn surface_kerb_rough(p:vec2<f32>,lay:f32,k:f32)->f32{
 let aa=surface_kerb_far(lay,k);let s=surface_kerb_stone(p,lay,k);
 let sole=(1.-smoothstep(.03,.16,abs(k-.12)))*step(0.,k);
 // Mica and quartz glint in the granite; concrete has nothing that shines.
 let polish=max(sole*.7,(1.-smoothstep(0.,.03,abs(k)))*step(0.,k+.012))*mix(1.,.35,s.poured);
 let wide=surface_kerb_joint_wide(s);let near=1.-smoothstep(.003,.02,aa);
 let glint=smoothstep(.62,.9,road_noise(s.at*170.))*(1.-smoothstep(.0012,.005,aa))*(1.-s.poured);
 let stone=mix(mix(.84,.92,s.poured),.52,polish)+(surface_kerb_scan(s,lay,k)-.5)*.3*near-glint*.22;
 return mix(stone,.98,1.-smoothstep(wide-aa,wide+aa,s.edge));
}
