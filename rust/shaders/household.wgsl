// What stands behind a window: room, cloth, blinds and pots. One choice for each
// window of the city, drawn in full near by and in flat averages far off, so the
// coarse wall and the close facade show the same flat. Needs vnoise and fade.
// Numbers 1 to 497 are households; 0 is an open window, 499 a hall behind a door,
// 498 the same behind etched glass.
struct Pane {color:vec3<f32>,cloth:f32,open_air:f32};
fn pane_hash(n:f32,salt:f32)->f32{return fract(sin(n*12.9898+salt*78.233)*43758.5453);}
// The household of a window as Window::pick in joinery.rs counts it. house is
// floor(fract(facade.w)*32768), bay counts from the left, row 0 is the ground floor.
// Whole numbers, so the processor and the graphics card agree exactly.
fn household_of(house:u32,bay:u32,row:u32)->f32{
 let n=(house%997u*97u+(bay+row*41u)*53u+64u*181u)%997u;return f32(1u+((n*(n+71u)+241u)%997u)*497u/997u);
}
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
 return mix(c,vec3(.13,.125,.11)*(1.+miss.y*2.),max(globe,flex*.5)*step(household,497.5));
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
// Four kinds of house plant in their pots: colour, and how much they cover.
fn household_plant(p:vec2<f32>,id:f32,width:f32)->vec4<f32>{
 let kind=pane_hash(id,28.);let grow=pane_hash(id,9.);var leaf=0.;var shade=.5;var tint=vec3(0.);var bloom=0.;
 let top=.115;let y=p.y-top;let edge=.002+width*.5;
 if(kind<.24){
  // Blades from the soil.
  let tall=mix(.20,.46,grow);
  for(var k=0;k<6;k++){let r=pane_hash(id*7.+f32(k),24.);let lean=(r-.5)*2.;let stem=clamp(y/tall,0.,1.);let blade=.017*sin(3.1416*clamp(stem*1.02,0.,1.))+.002;
   let hit=(1.-smoothstep(blade,blade+edge,abs(p.x-lean*(stem*stem*.13+.012))))*step(0.,y)*step(y,tall*(.55+.45*pane_hash(id*7.+f32(k),25.)));if(hit>leaf){leaf=hit;shade=r;}}
 }else if(kind<.62){
  // A round pelargonium, some in flower.
  let r=mix(.09,.14,grow);let q=vec2(p.x,(y-r*.75)*1.15);let rough=vnoise(p*52.+vec2(id))*.55+vnoise(p*120.)*.2;
  leaf=1.-smoothstep(r*.62,r*.62+edge*2.,length(q)-rough*r*.55);shade=rough*1.2;
  bloom=step(.70,vnoise(p*44.+vec2(id*3.,9.)))*step(r*.35,y)*step(.4,pane_hash(id,29.))*leaf;tint=mix(vec3(.50,.05,.05),vec3(.58,.30,.36),step(.6,pane_hash(id,30.)));
 }else if(kind<.84){
  // A rubber plant: a cane with oval leaves to either side.
  let tall=mix(.26,.55,grow);leaf=(1.-smoothstep(.004,.004+edge,abs(p.x)))*step(0.,y)*step(y,tall);shade=.1;
  for(var k=0;k<7;k++){let part=(f32(k)+.8)/7.;let side=select(-1.,1.,(k&1)==1);let q=p-vec2(side*.052,top+tall*part+.02);let a=side*.5;let t=vec2(q.x*cos(a)+q.y*sin(a),q.y*cos(a)-q.x*sin(a));
   let hit=1.-smoothstep(1.,1.+edge*22.,length(t/vec2(.054,.024)));if(hit>leaf){leaf=hit;shade=.15+.35*pane_hash(id+f32(k),31.)+.25*step(0.,t.y);}}
 }else{
  // A cactus.
  let tall=mix(.09,.20,grow);let r=mix(.026,.040,pane_hash(id,32.));let d=length(vec2(p.x,max(abs(y-tall*.5)-tall*.5+r,0.)));
  leaf=(1.-smoothstep(r,r+edge,d))*step(0.,y);shade=.25+.35*abs(fract(p.x/r*2.4)-.5)*2.;
 }
 var c=mix(mix(vec3(.035,.065,.026),vec3(.12,.17,.065),clamp(shade,0.,1.)),tint,bloom);
 let girth=.040+p.y*.16;let pot=step(p.y,top+.012)*step(abs(p.x),girth+select(0.,.005,p.y>top-.014));
 let clay=mix(mix(vec3(.33,.16,.09),vec3(.50,.49,.45),step(.45,pane_hash(id,27.))),vec3(.12,.15,.19),step(.82,pane_hash(id,27.)));
 c=mix(c,clay*(1.-.55*min(p.x*p.x/(girth*girth),1.))*select(1.,.72,abs(p.y-top+.016)<.003),pot);return vec4(c,max(leaf,pot));
}
// A household's net: how white it still is, how close its weave and how far it is
// drawn. Near and far ask the same functions, so walking up changes nothing.
fn household_linen(household:f32)->vec3<f32>{
 let age=pane_hash(household,33.);
 if(age<.34){return mix(vec3(.70,.71,.70),vec3(.62,.62,.59),age/.34);}
 if(age<.62){return mix(vec3(.57,.54,.46),vec3(.50,.44,.33),(age-.34)/.28);}
 if(age<.82){return mix(vec3(.46,.46,.44),vec3(.35,.35,.34),(age-.62)/.20);}
 return mix(vec3(.60,.56,.52),vec3(.52,.56,.58),(age-.82)/.18);
}
fn household_weave(household:f32)->f32{return mix(.48,1.18,pane_hash(household,34.));}
// How much of the net hangs at x: drawn across, parted in the middle, or pushed to
// one side. y gives the parted halves a slight sweep.
fn household_drawn(household:f32,at:vec2<f32>,soft:f32)->f32{
 let way=pane_hash(household,35.);let much=pane_hash(household,36.);if(way<.46){return 1.;}
 let sweep=(1.-at.y)*.025;
 if(way<.72){let half_gap=mix(.05,.30,much)-sweep;return smoothstep(-soft,soft,abs(at.x-mix(.42,.58,pane_hash(household,37.)))-half_gap);}
 let x=select(at.x,1.-at.x,pane_hash(household,38.)<.5);return 1.-smoothstep(-soft,soft,x-mix(.30,.82,much)-sweep);
}
fn household_dye(tone:f32)->vec3<f32>{
 if(tone>.86){return vec3(.34,.16,.13);}if(tone>.68){return vec3(.50,.48,.45);}if(tone>.52){return vec3(.40,.33,.23);}if(tone>.36){return vec3(.26,.30,.35);}if(tone>.18){return vec3(.30,.33,.27);}return vec3(.55,.50,.40);
}
// Acid-etched glass of a street door: a clear bevelled border and corner cuts, then a
// milky field with a lozenge left clear, wavering with the pull of the sheet.
fn household_etched(c:vec3<f32>,at:vec2<f32>,size:vec2<f32>,pixel:f32)->Pane{
 let p=at*size;let e=min(p,size-p);let edge=min(e.x,e.y);let soft=.0008+pixel*.6;let corner=length(e);
 let q=(p-size*.5)/vec2(min(size.x*.30,.14),min(size.y*.22,.24));let d=abs(q.x)+abs(q.y);
 let field=smoothstep(.028,.028+soft,edge)*smoothstep(.062,.062+soft,corner);let lozenge=1.-smoothstep(1.,1.+soft*9.,d);let line=1.-smoothstep(.05,.05+soft*9.,abs(d-1.22));
 let milk=clamp(field-lozenge*.85-line*.8,0.,1.)*(.90+.14*(vnoise(p*21.)-.5));
 return Pane(mix(c,vec3(.27,.285,.27)*(.72+.35*at.y),milk*.86),milk,0.);
}
// at: the place in the opening, 0 to 1 across and up; size: the opening in metres;
// way: unit line of sight into the room (along the wall, up, inward); sun_side: 1 when
// the sun stands on the +along side, else -1; pixel: metres of wall in a pixel.
// From above a pane is dark glass, so the overhead view stays as it was.
fn household_pane(household:f32,at:vec2<f32>,size:vec2<f32>,way:vec3<f32>,sun_side:f32,pixel:f32)->Pane{
 // One call of each: the compiler unfolds every call in full.
 let away=smoothstep(.030,.042,pixel);var b=Pane(vec3(0.),0.,0.);if(away>0.){b=household_far(household,at,size,way,pixel);}
 if(away>=1.){return b;}let a=household_near(household,at,size,way,sun_side,pixel);if(away<=0.){return a;}
 return Pane(mix(a.color,b.color,away),mix(a.cloth,b.cloth,away),a.open_air);
}
// Last step of near and far. Daylight crosses the glass on its way in and out and the
// reveal shades it, so cloth gives back about half of what it would outside. The
// room's own colours are already those seen through glass.
fn household_above(p:Pane,way:vec3<f32>)->Pane{
 let glass=select(mix(.85,.55,clamp(p.cloth,0.,1.)),1.,p.open_air>.5);
 let dark=smoothstep(.45,.75,-way.y);return Pane(mix(p.color*glass,vec3(.022,.032,.040),dark),p.cloth*(1.-dark),p.open_air);
}
// How dusty the outer pane is: some are washed every spring, some never.
fn household_dust(household:f32)->f32{let q=pane_hash(household,39.);return mix(.02,.26,q*q);}
// The average of each kind: no pleats, lace, furniture or pots.
fn household_far(household:f32,at:vec2<f32>,size:vec2<f32>,way:vec3<f32>,pixel:f32)->Pane{
 var c=vec3(.040,.035,.029)*(.8+.5*at.y);
 if(household<.5){return household_above(Pane(c*.8,0.,1.),way);}if(household>498.5){return household_above(Pane(c*.55,0.,0.),way);}if(household>497.5){return household_above(household_etched(c*.55,at,size,pixel),way);}
 let kind=pane_hash(household,1.);let tone=pane_hash(household,2.);let linen=household_linen(household)*.80;let weave=household_weave(household);
 let hang=at+way.xy/max(way.z,.16)*.21/size;let soft=max(pixel/size.y,.006);var cloth=0.;
 if(kind<.36){cloth=(1.-smoothstep(-soft,soft,hang.y-select(1.05,.62,pane_hash(household,3.)<.22)))*min(.62*weave,.86)*household_drawn(household,hang,soft);c=mix(c,linen,cloth);}
 else if(kind<.62){
  if(tone<.7){cloth=.35*weave;c=mix(c,linen,cloth);}
  let gap=mix(.13,.27,pane_hash(household,4.))*mix(.85,1.15,pane_hash(household,select(4.,5.,hang.x>.5)));
  let side=1.-smoothstep(-soft,soft,min(hang.x,1.-hang.x)-gap);c=mix(c,household_dye(tone)*.80,side*.97);cloth=max(cloth,side);
 }else if(kind<.74){cloth=smoothstep(-soft,soft,hang.y-mix(.30,.88,pane_hash(household,5.)));c=mix(c,mix(vec3(.56,.53,.45),vec3(.47,.41,.31),tone),cloth*.96);}
 else if(kind<.84){cloth=smoothstep(-soft,soft,at.y-select(0.,mix(.2,.7,tone),pane_hash(household,6.)<.6))*.72;c=mix(c,vec3(.45,.45,.43),cloth);}
 return household_above(Pane(mix(c,vec3(.27,.26,.235),household_dust(household)*.8),cloth,0.),way);
}
fn household_near(household:f32,at_:vec2<f32>,size:vec2<f32>,sight:vec3<f32>,sun_side:f32,width:f32)->Pane{
 let u=at_.x;let v=at_.y;let pos=at_*size;let way=vec3(sight.xy,max(sight.z,.16));let shift=way.xy/way.z;
 var c=room_behind(pos,way,size,household);
 if(household<.5){return household_above(Pane(c*.8,0.,1.),sight);}
 if(household>498.5){return household_above(Pane(c*.55,0.,0.),sight);}
 if(household>497.5){return household_above(household_etched(c*.55,at_,size,width),sight);}
 let kind=pane_hash(household,1.);let tone=pane_hash(household,2.);var cloth=0.;
 let soft=fade(width,.006,.03);
 // The inner casement of a box window stands a hand and a half behind the glass;
 // cloth hangs behind it, blinds and pots stand between the two.
 let hang=pos+shift*.21;let at=hang/size;
 let linen=household_linen(household);let weave_=household_weave(household);
 if(kind<.36){
  // Net, the common case; a fifth hang only over the lower part, from a rod.
  let half_height=pane_hash(household,3.)<.22;let top=select(1.05,.62,half_height);
  let p=pleats(hang,mix(7.,11.,tone),at.y,household,soft,sun_side);
  let hem=.035+.008*sin(hang.x*70.);let lace=step(.5,vnoise(hang*vec2(95.,95.)+vec2(household)))*step(at.y,.14)*soft;
  let there=step(at.y,top)*step(hem*.6,at.y+.01);
  cloth=there*household_drawn(household,at,.004+width*.5)*clamp(mix(.44,.80,p.y)*weave_+.10*(1.-smoothstep(hem,hem+.012,at.y))-lace*.22,0.,.92);
  c=mix(c,linen*p.x,cloth);
  if(half_height){let rod=1.-smoothstep(.006,.010,abs(at.y-top));c=mix(c,vec3(.30,.22,.10),rod);cloth=max(cloth,rod);}
 }else if(kind<.62){
  // Curtains at the sides, straight or tied back, mostly over a thin net.
  if(tone<.7){let p=pleats(hang+vec2(3.1),9.,at.y,household+5.,soft,sun_side);let net=mix(.22,.48,p.y)*weave_;c=mix(c,linen*p.x*.95,net);cloth=net;}
  let tied=pane_hash(household,19.)<.4;let edge=min(at.x,1.-at.x);let left=select(4.,5.,at.x>.5);
  var gap=mix(.13,.27,pane_hash(household,4.))*mix(.85,1.15,pane_hash(household,left));
  if(tied){let waist=abs(at.y-.36);gap=gap*mix(.42,1.45,smoothstep(0.,.62,waist))+.02;}
  let side=1.-smoothstep(gap,gap+.012+width*.5,edge+(vnoise(vec2(at.y*3.,household+left))-.5)*.03);
  let dye=household_dye(tone);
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
 // Pots on the inner sill, before the cloth, in about one window in eight.
 let ledge=(pos+shift*.10)/size;
 if(pane_hash(household,8.)<.125&&ledge.y<.36){
  let slots=select(3.,4.,tone>.5);let slot=floor(ledge.x*slots+tone);let id=household*3.+slot;let x=(fract(ledge.x*slots+tone)-.5)*size.x/slots;let y=ledge.y*size.y;
  if(pane_hash(id,23.)<.55){let q=household_plant(vec2(x,y),id,width);c=mix(c,q.rgb,q.a);cloth=max(cloth,q.a);}
 }
 if(pane_hash(household,10.)<.86){
  let q=(pos+shift*.14)/size;let e=max(width*.6,.004);
  let bars=max(max(1.-smoothstep(.030,.030+e,abs(q.x-.5)),smoothstep(.945-e,.945,max(q.x,1.-q.x))),max(1.-smoothstep(.022,.022+e,abs(q.y-.70)),smoothstep(.955-e,.955,max(q.y,1.-q.y))));
  let lit=mix(.10,.30,1.-smoothstep(.2,1.05,q.y))*(1.-.5*(1.-smoothstep(0.,.010,abs(abs(q.x-.5)-.026))));
  c=mix(c,vec3(1.,.97,.90)*lit,bars);
 }
 // Dust, washed down in runs by the rain, and thick at the foot and corners of the pane.
 let runs=mix(.8,.45+.7*vnoise(vec2(pos.x*46.+household,pos.y*1.9))+.3*(vnoise(pos*vec2(13.,9.)+vec2(household))-.5),soft);
 c=mix(c,vec3(.27,.26,.235),household_dust(household)*runs);
 let film=(1.-smoothstep(0.,.16,v))*.5+(1.-smoothstep(0.,.07,min(u,1.-u)))*.35;c=mix(c,vec3(.17,.165,.15),film*(.35+.65*vnoise(vec2(u*31.,v*19.)+vec2(household)))*.5);
 return household_above(Pane(c,cloth,0.),sight);
}
