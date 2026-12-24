// Source streetWallColor kind0 specialization. Existing native_windows helpers
// supply literal facadeModules/tables/vertex, not a second geometry producer.
@group(1) @binding(11) var masonry_mask:texture_2d<f32>;
@group(1) @binding(12) var masonry_mask_sampler:sampler;
fn facade_mask(layer:f32,u:f32,v:f32)->vec4<f32>{return textureSample(masonry_mask,masonry_mask_sampler,vec2(modulo(layer,6.)+clamp(u,.016,.984),floor(layer/6.)+clamp(v,.009,.991))/vec2(6.,24.));}
fn masonry_hash12(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q=q+vec3(dot(q,q.yzx+vec3(33.33)));return fract((q.x+q.y)*q.z);}
fn masonry_blocks(p:vec2<f32>,size:vec2<f32>)->vec2<f32>{let qy=p.y/size.y;let qx=p.x/size.x+step(1.,modulo(floor(qy),2.))*.5;let q=vec2(qx,qy);let f=fract(q);let e=min(f,vec2(1.)-f)*size;return vec2(min(e.x,e.y),masonry_hash12(floor(q)));}
fn sill_runs(c:vec3<f32>,f:vec4<f32>,world:vec3<f32>,marks:f32,bay:f32,width:f32)->vec3<f32>{
 let seed=modulo(floor(fract(f.w)*32768.),997.);
 let column=masonry_hash12(vec2(floor(f.x/bay)+seed,seed*.37+5.));
 let amount=smoothstep(.15,.6,column+(vnoise(world.xz*.0045+vec2(17.3))-.5)*.6)
  *(vnoise(f.xy*vec2(.9,.45)+vec2(seed))*.6+.6);
 let run=smoothstep(.12,.6,marks*(vnoise(f.xy*vec2(26.,1.6)+vec2(seed))*.8+.6));
 return mix(c,c*vec3(.46,.43,.40),run*amount*.8*fade(width,.06,.21));
}
// Plaster of the authored façade blocks: detail x is 200 + twice the finish +
// how much rain runs down here. Render ages by house: old coats are blotched,
// patched and streaked, a new one is nearly clean. slope tilts the surface at
// joints and patch edges; grit is how much of the coat's own grain is left.
struct Coat {color:vec3<f32>,slope:vec2<f32>,grit:f32};
fn crack_drift(s:f32,id:f32)->f32{return (vnoise(vec2(s*4.3,id))-.5)*.17*smoothstep(0.,.35,s)+(vnoise(vec2(s*19.,id+7.))-.5)*.035*smoothstep(0.,.1,s)+(vnoise(vec2(s*71.,id+3.))-.5)*.007;}
// A crack along way from the origin of rel: it wanders, thins and dies out.
fn crack_line(rel:vec2<f32>,way:vec2<f32>,long:f32,id:f32,width:f32)->f32{
 let s=dot(rel,way);if(s<=0.||s>=long){return 0.;}
 let left=1.-s/long;let off=abs(dot(rel,vec2(-way.y,way.x))-crack_drift(s,id));let gap=.0013*left*(.5+vnoise(vec2(s*27.,id)));
 return (1.-smoothstep(gap,gap+.0009+width*.7,off))*smoothstep(0.,.55,left);
}
// Where a ruled course line runs: x height within the joint from its lower edge in
// metres, y number of the course, z how far the edge is broken away.
fn ruled_joint(p:vec2<f32>,seed:f32)->vec3<f32>{
 let course=floor(p.y/.37+.5);let sag=(vnoise(vec2(p.x*.7+seed,course))-.5)*.007+(vnoise(vec2(p.x*6.,course+seed))-.5)*.0025;
 let nick=smoothstep(.66,.92,vnoise(vec2(p.x*4.3+seed,course*3.1))*.62+vnoise(vec2(p.x*23.,course*5.7+seed))*.38);
 return vec3(p.y-course*.37+sag,course,nick);
}
// Where the coat has come off: 0 to 1, in lobes with a ragged edge. The broadest
// part alone tells where nothing is missing.
fn plaster_lobe(p:vec2<f32>,seed:f32)->f32{return vnoise(p*vec2(.9,1.25)+vec2(seed,seed*.31))*.68;}
fn plaster_edge(p:vec2<f32>,seed:f32)->f32{return vnoise(p*vec2(4.7,5.3)+vec2(seed*.7,3.))*.24;}
// The foot of a neglected house: water drawn up from the ground darkens the coat to a wavy
// line with salts along it, and by corners, doors and the pavement the coat has fallen off
// down to its first layer or the bricks. arris is 1 at the edge of an opening.
fn worn_foot(coat:Coat,f:vec4<f32>,seed:f32,worn:f32,arris:f32,width:f32)->Coat{
 var c=coat.color;var slope=coat.slope;let luck=masonry_hash12(vec2(seed*.83+19.,seed*.47+2.));
 let damp=step(.38,fract(luck*7.3))*smoothstep(.45,.75,worn);let reach=mix(.30,1.15,luck);
 if(damp>0.&&f.y<reach*1.3+.35){
  let tide=reach*(.7+.6*vnoise(vec2(f.x*.55+seed,9.)))+(vnoise(vec2(f.x*3.7,seed+4.))-.5)*.18;let d=f.y-tide;
  c=mix(c,c*vec3(.70,.675,.63),(1.-smoothstep(-.30,.03,d))*damp*.75*fade(width,.10,.30));
  if(abs(d+.02)<.18&&width<.09){
   let salts=exp(-pow((d+.02)/.075,2.))*smoothstep(.42,.72,vnoise(f.xy*vec2(7.,11.)+vec2(seed))*.55+vnoise(f.xy*vec2(43.,37.))*.45);
   c=mix(c,vec3(luma(c)*.5+.30),salts*damp*.55*fade(width,.02,.09));
  }
 }
 var bared=0.;let bare=step(luck,.32)*smoothstep(.60,.85,worn)*fade(width,.035,.09);
 if(bare>0.){
  let corner=max(arris,1.-smoothstep(.0,.16,min(f.x,f.z-f.x)));
  let at=mix(.68,.86,smoothstep(.15,1.9,f.y))-corner*.17*(1.-smoothstep(1.2,2.1,f.y));let soft=.004+width*.9;
  let lobe=plaster_lobe(f.xy,seed);
  if(lobe+.34>at-soft){
   let ragged=vnoise(f.xy*vec2(17.,14.))*.08;let up=f.xy+vec2(0.,.010+width*.5);
   let loss=lobe+plaster_edge(f.xy,seed)+ragged;
   if(loss>at-soft-.02){
    // The coat is a finger thick: its upper edge throws a shadow, its lower one catches light and dust.
    let above=plaster_lobe(up,seed)+plaster_edge(up,seed)+ragged;
    let shown=smoothstep(at-soft,at+soft,loss);let lip=shown-smoothstep(at-soft,at+soft,above);
    var under=vec3(.31,.285,.245)*(.78+.44*vnoise(f.xy*vec2(53.,47.)));
    let deep=smoothstep(at+.055,at+.063+width,loss+(vnoise(f.xy*9.)-.5)*.09);
    if(deep>0.){
     let brick=vec2(.29,.077);var q=f.xy/brick;q.x+=step(1.,modulo(floor(q.y),2.))*.5;let e=min(fract(q),vec2(1.)-fract(q))*brick;let speck=vnoise(f.xy*71.);
     let joint=1.-smoothstep(.004,.009+width*.6,min(e.x,e.y)+(speck-.5)*.006);let own=masonry_hash12(floor(q)+vec2(seed));
     let clay=mix(vec3(.185,.105,.075),vec3(.30,.185,.125),own)*(.70+.60*speck);under=mix(under,mix(clay,vec3(.33,.31,.27)*(.8+.4*speck),joint),deep);
    }
    let soot=mix(.55,1.,smoothstep(0.,1.1,f.y))*(.80+.4*vnoise(f.xy*vec2(3.1,2.3)+vec2(seed)));
    c=mix(c,under*soot*(1.-.45*clamp(-lip,0.,1.)),shown*bare);bared=shown*bare;
    let edge=smoothstep(at-.012-soft,at,loss)*(1.-shown);c=mix(c,vec3(luma(c))*vec3(1.12,1.08,1.)+vec3(.03),edge*.35*bare);
    slope.y=slope.y+lip*.30*bare*fade(width,.006,.02);
   }
  }
 }
 return Coat(c,slope,mix(coat.grit,0.,bared));
}
fn block_plaster(input:Output,f:vec4<f32>,width:f32)->Coat{
 let code=input.detail.x-200.;let finish=floor(code*.5+.001);let rain=clamp(code-finish*2.,0.,1.);let plain=(u32(frame.parameters.z)&2u)!=0u;
 let house=u32(fract(f.w)*32768.);let seed=f32(house%997u);// A coat over insulation comes ready coloured and even, and is seldom older than twenty years.
 let modern=finish==6.;let age=masonry_hash12(vec2(seed*1.37+3.,seed*.61+11.));
 // One house in five was painted in the last few years.
 let worn=select(mix(.28,1.,(age-.2)*1.25),.07,age<.2)*select(1.,.45,modern);var arris=0.;let uneven=select(1.,.16,modern);
 var c=input.color.rgb*.79;var slope=vec2(0.);var grit=1.;
 // Each lift of scaffolding dried on another day; under that, clouds a few metres
 // across and smaller ones where the coat is thinner.
 let lift=vnoise(vec2(seed*.73,f.y*.31+(vnoise(vec2(f.x*.23,seed))-.5)*.35))-.5;let broad=fbm2(f.xy*vec2(.15,.19)+vec2(seed*.37,seed*.11))-.5;let cloud=fbm2(f.xy*vec2(.62,.47)+vec2(seed*.11,seed*.29))-.5;
 c=c*(1.+(lift*mix(.16,.36,worn)+broad*mix(.26,.62,worn)+cloud*mix(.09,.26,worn))*uneven);
 c=mix(c,c*vec3(1.05,1.0,.93),clamp(broad*1.6+.25,0.,1.)*.6*uneven);
 // The sun has bleached the coat on the south and west sides.
 let facing=normalize(input.geometry_normal);let sunny=smoothstep(.1,.95,facing.z*.85-facing.x*.5);
 c=mix(c,(c*.55+vec3(luma(c))*.45)*1.14,sunny*mix(.25,.75,worn));
 // About one repair to a house, above the banded ground floor: a roughly square mend, flush
 // with the wall, ruled like it, a shade off and smoother, in a faint stain of the old leak.
 let plot=vec2(9.5,7.5);let spot=f.xy/plot+vec2(seed*.31,seed*.17);let home=floor(spot);let luck=masonry_hash12(home+vec2(seed,seed*.7));var patched=0.;
 if(luck<.12+worn*.28&&finish<=1.&&f.y>storey(f).x){
  let a=masonry_hash12(home.yx+vec2(seed));let b=masonry_hash12(home+vec2(3.,seed));let reach=vec2(mix(.30,.95,a*a+.1),mix(.22,.70,b));
  let turn=(masonry_hash12(home+vec2(11.,seed))-.5)*.10;var at=(fract(spot)-vec2(.5)-(vec2(a,b)-vec2(.5))*.55)*plot;at=vec2(at.x+at.y*turn,at.y-at.x*turn);
  // Edges run in strokes of the trowel: nearly straight, then a step.
  let side=vec2(select(-1.,1.,at.x>0.),select(-1.,1.,at.y>0.));let stroke=vec2(vnoise(vec2(at.y*2.1+7.,side.x+seed)),vnoise(vec2(at.x*2.1+3.,side.y+seed)))-vec2(.5);
  let box=abs(at)-reach+stroke*.17+vec2((vnoise(f.xy*9.)-.5)*.018);let e=length(max(box,vec2(0.)))+min(max(box.x,box.y),0.);
  let soft=.006+width*.8;patched=1.-smoothstep(-soft,soft,e);let raw=b<.35;
  let sweep=vnoise(vec2(at.x*3.+at.y*1.7,at.y*9.-at.x*5.)+vec2(seed))-.5;
  let near_shade=c*mix(.95,1.05,a);let filler=mix(c,vec3(luma(c))*vec3(1.07,1.04,.98),.26)*1.015;
  c=c*(1.-.10*exp(-max(e,0.)/.30)*(1.-patched)*(.4+.9*vnoise(f.xy*3.)));
  c=mix(c,select(near_shade,filler,raw)*(1.+sweep*.06),patched);grit=1.-.5*patched;
 }
 // Courses ruled into the render, 370 mm apart: a groove, not a stroke.
 var joint=vec3(1.,0.,0.);
 if(finish==1.){
  joint=ruled_joint(f.xy,seed);let deep=.011;let nick=joint.z*smoothstep(deep+.020*joint.z+.004,deep*.6,joint.x)*step(0.,joint.x);let seen=fade(width,.012,.06);let edge=.0018+width*.6;
  let inside=smoothstep(-edge,edge,joint.x)*(1.-smoothstep(deep-edge,deep+edge,joint.x));
  let upper=smoothstep(deep*.45-edge,deep*.8,joint.x)*inside;let lower=(1.-smoothstep(deep*.12,deep*.42+edge,joint.x))*inside;
  c=c*(1.-inside*seen*mix(.20,.46,upper));c=mix(c,mix(c,vec3(luma(c))*vec3(1.12,1.07,.98),.5)*(.90+.2*vnoise(f.xy*140.)),nick*(1.-inside)*seen);slope.y=slope.y+(upper*1.3-lower*1.7+nick*(1.-inside)*.75)*fade(width,.0035,.011);
  // Edges worn bright just below, and dust held just above.
  let brow=smoothstep(-.012-edge,-.002,joint.x)*(1.-smoothstep(-.002,.001,joint.x));c=c*(1.+brow*seen*.09);
  let held=(1.-smoothstep(deep,deep+.05,joint.x))*step(deep,joint.x)*vnoise(vec2(f.x*5.+seed,joint.y));c=c*(1.-held*seen*.16*worn);
 }
 if(modern&&masonry_hash12(vec2(seed,41.))<.6){
  // The strip between the windows of a floor is a pale grey on many blocks.
  let st=storey(f);let up=(f.y-st.x)/st.y;let v=fract(up);let edge=.001+width/st.y*.7;
  c=mix(c,mix(vec3(luma(c)),vec3(.40,.40,.385),.75),step(0.,up)*smoothstep(.303-edge,.303+edge,v)*(1.-smoothstep(.826-edge,.826+edge,v)));
 }
 let code_=relief_code(max(input.detail.w,0.));let list=u32(code_.x+.5);
 if(list>0u&&!plain){
  let cell=relief_cell(f);let open=relief_opening(list,cell.z);
  if(open.z>open.x){
   let off=max(max(open.x-cell.x,cell.x-open.z),max(open.y-cell.y,cell.y-open.w));arris=1.-smoothstep(.02,.13,off);
   let bay=f.z/bays(input.facade,f);let which=vec2(floor(f.x/bay)+seed,floor(f.y-cell.y+.5)+seed*.3);
   // Water leaves some sills at an end. It starts as a thread, wanders, spreads,
   // is caught and shifted by every joint, and dries out.
   let d=open.y-cell.y;
   if(d>.01){
    for(var k=0;k<2;k++){
     let who=which+vec2(f32(k)*5.,1.7);let much=masonry_hash12(who);if(much>.62){continue;}
     let long=mix(.30,1.75,masonry_hash12(who+vec2(.7,3.)));let caught=select(0.,(masonry_hash12(vec2(joint.y,which.x+f32(k)))-.5)*.045,finish==1.);
     let end=select(open.x-.10,open.z+.10,k==1);let wander=((vnoise(vec2(f.y*2.1,which.x+f32(k)*9.))-.5)*.20+(vnoise(vec2(f.y*8.,which.x+f32(k)))-.5)*.05)*min(d*1.6,1.);
     let x=cell.x-end+wander+caught;let broad_=.007+d*mix(.03,.10,much*1.5);let thread=vnoise(vec2((f.x+wander)*85.,f.y*1.1+who.x));
     let run=exp(-x*x/(broad_*broad_))*(1.-smoothstep(long*.15,long,d))*smoothstep(0.,.28,cell.y)*mix(.35,1.,thread)*select(1.,.6+.5*masonry_hash12(vec2(joint.y+3.,which.x)),finish==1.);
     c=mix(c,c*vec3(.50,.46,.41),run*mix(.62,1.,worn)*fade(width,.05,.16));
    }
    // Dust washed off the whole ledge hangs under it in tongues of all lengths.
    let under=smoothstep(open.x-.12,open.x-.02,cell.x)*(1.-smoothstep(open.z+.02,open.z+.12,cell.x));
    let tongue=.05+.55*pow(vnoise(vec2(f.x*9.+which.x*3.,which.y))*.6+vnoise(vec2(f.x*31.,which.y+4.))*.4,2.2);
    c=mix(c,c*vec3(.54,.50,.44),under*(1.-smoothstep(tongue*.2,tongue,d))*mix(.35,.85,worn)*fade(width,.05,.16));
   }
   // Settlement cracks leave the corners of openings at a slant and may fork.
   let fine=fade(width,.0045,.014);let r=masonry_hash12(which+vec2(9.1,4.));
   if(fine>0.&&r<.05+worn*.26){
    let right=masonry_hash12(which+vec2(2.,6.))<.5;let up=masonry_hash12(which+vec2(8.,2.))<.45;let corner=vec2(select(open.x,open.z,right),select(open.y,open.w,up));
    let lean=mix(.35,.95,masonry_hash12(which+vec2(5.,5.)));let way=normalize(vec2(select(-lean,lean,right),select(-1.,1.,up)));let id=which.x*3.1+which.y;
    let room=select(open.y,cell.z-open.w,up)*.97/abs(way.y);let long=min(mix(.7,2.4,masonry_hash12(which+vec2(7.))),room);let rel=cell.xy-corner;
    let at=long*mix(.25,.5,r*3.);let fork=way*at+vec2(-way.y,way.x)*crack_drift(at,id);let away=normalize(way+vec2(-way.y,way.x)*select(-.8,.8,masonry_hash12(which+vec2(6.))<.5));
    let crack=max(crack_line(rel,way,long,id,width),crack_line(rel-fork,away,(long-at)*.8,id+5.,width)*.8);c=c*(1.-crack*.66*fine);
   }
  }
 }
 let close=fade(width,.0035,.012);
 if(close>0.){
  // Sand in the float coat.
  let grain=vnoise(f.xy*260.)*.5+vnoise(f.xy*118.+vec2(seed))*.5-.5;c=c*(1.+grain*.10*close*grit);
 }
 if(!plain){
  // Broad veils of soot that no edge starts or ends.
  let wx=f.x+(vnoise(vec2(f.y*.55,seed))-.5)*.13;let veil=smoothstep(.42,.95,vnoise(vec2(wx*2.1+seed,f.y*.16))*.62+vnoise(vec2(wx*6.3,f.y*.45+seed))*.38)*smoothstep(.25,.80,vnoise(vec2(f.x*.42+seed,f.y*.27+5.)));
  c=mix(c,c*vec3(.70,.67,.62),veil*mix(.42,.90,worn)*fade(width,.10,.30));
  // Rain throws grit and road dirt up the foot of the wall.
  let high=.34+vnoise(vec2(f.x*1.7,seed))*.62;
  if(f.y<high){
   let wet=1.-smoothstep(high*.2,high,f.y);let foot=clamp(1.-f.y/high,0.,1.);
   let drops=smoothstep(.74-foot*.30,.86-foot*.22,vnoise(f.xy*vec2(131.,118.))*.55+vnoise(f.xy*vec2(290.,260.)+vec2(seed))*.25+vnoise(f.xy*vec2(9.,14.))*.20)*fade(width,.004,.016);
   c=mix(c,vec3(luma(c))*vec3(.50,.45,.39)+vec3(.012,.010,.008),wet*(.34+.34*vnoise(f.xy*vec2(7.,11.)+vec2(seed))+.34*drops));
  }
  c=c*mix(.64,1.,smoothstep(0.,1.5,f.y));
  if(f.y<2.3&&finish!=3.&&worn>.45&&!modern){let foot=worn_foot(Coat(c,slope,grit),f,seed,worn,arris,width);c=foot.color;slope=foot.slope;grit=foot.grit;}
 }
 if(finish==2.){
  // Ceramic tiles, 240 by 65 mm, in straight joints, each fired a little differently.
  let size=vec2(.244,.069);let at=f.xy/size;let cell=floor(at);let e=(vec2(.5)-abs(fract(at)-.5))*size;
  let joint=1.-smoothstep(.0025,.0035+width*.7,min(e.x,e.y));let tile=masonry_hash12(cell+vec2(seed))-.5;
  c=c*(1.+fade(width,.03,.12)*tile*.26)*(1.-fade(width,.02,.07)*joint*.34);
 }
 if(finish==4.){
  // Chippings a thumb wide, dark in the gaps.
  let q=f.xy*34.;let cell=floor(q+vec2(vnoise(q*.6)*.9,vnoise(q*.6+vec2(7.))*.9));let e=fract(q+vec2(vnoise(q*.6)*.9,vnoise(q*.6+vec2(7.))*.9))-.5;
  let stone=1.-smoothstep(.12,.30,dot(e,e)*1.25);let near=fade(width,.006,.03);
  c=c*mix(.70,mix(.38,.72+.5*masonry_hash12(cell),stone),near);
 }
 if(finish==5.){
  // Washed gravel in concrete: pebbles up to a centimetre, each its own grey or brown,
  // and every panel poured from another batch.
  let batch=masonry_hash12(floor(vec2(f.x/(f.z/bays(input.facade,f)),(f.y-storey(f).x)/storey(f).y))+vec2(seed))-.5;
  c=c*(1.+batch*.16);let near=fade(width,.003,.012);
  if(near>0.){
   let q=f.xy*vec2(118.,131.);let home=floor(q);var best=9.;var stone_=home;var off_=vec2(0.);
   for(var i=0;i<9;i++){let cell=home+vec2(f32(i%3)-1.,f32(i/3)-1.);let r=masonry_hash12(cell);let at=cell+vec2(.2+.6*r,.2+.6*fract(r*57.3))-q;let d=dot(at,at)*mix(.8,1.5,fract(r*13.7));if(d<best){best=d;stone_=cell;off_=at;}}
   let own=masonry_hash12(stone_+vec2(3.7));let warm=masonry_hash12(stone_+vec2(8.1));let paste=smoothstep(.17,.34,best);
   let pebble=mix(vec3(.62,.61,.60),vec3(1.38,1.35,1.29),own)*mix(vec3(1.),vec3(1.12,.98,.82),warm*warm);
   c=c*mix(vec3(1.),mix(pebble,vec3(.74),paste),near);slope=slope+off_*(paste-1.)*1.1*near;
  }
 }
 if(floor(f.w)==3.&&!plain){
  // Algae on walls that never see the sun, thickest where insulation keeps them cold.
  let shaded=smoothstep(.25,.9,-facing.z);let bloom=vnoise(vec2(f.x*.55+seed,f.y*.20))*.55+vnoise(vec2(f.x*4.3,f.y*.7+seed))*.45;
  c=mix(c,c*vec3(.66,.74,.58),shaded*smoothstep(.45,.85,bloom)*worn*.8*fade(width,.10,.35));
 }
 if(finish==3.){
  // Thrown render: grit that shows close to, soot in it further off.
  let grit=vnoise(f.xy*230.)*.55+vnoise(f.xy*104.+vec2(seed))*.45-.5;
  c=c*(1.+fade(width,.004,.02)*grit*.34)*(.94+.12*vnoise(f.xy*vec2(1.7,1.1)+vec2(seed)));
 }
 if((u32(frame.parameters.z)&2u)==0u&&rain>.001){
  // Rain washes a ledge clean in stripes and leaves soot between them.
  let stripe=vnoise(vec2(f.x*13.+seed,f.y*.55))*.65+vnoise(vec2(f.x*37.+seed,f.y*.9))*.35;
  let run=smoothstep(.92-rain*mix(.75,1.05,worn),1.38-rain*.5,stripe+.12)*fade(width,.08,.3);
  c=mix(c,c*vec3(.55,.52,.48),run*mix(.35,.85,worn));
 }
 return Coat(c,slope,grit);
}
@fragment fn fs_masonry(input:Output)->@location(0) vec4<f32>{
 cut(input.world);let f=facade_at(input.facade);let b=bays(input.facade,f);let info=input.detail;let layer=floor(info.x+.5);
 let dx=dpdxCoarse(f);let dy=-dpdyCoarse(f);let width=length(abs(dx.xy)+abs(dy.xy));
 var wall=module_at(input,f,b,dx,dy,true);let stone=input.color.rgb*.79;let bay=f.z/b;
 var coat=Coat(vec3(0.),vec2(0.),1.);if(info.x>=199.5){coat=block_plaster(input,f,width);wall=coat.color;
 }else if(layer>=0.&&floor(f.w)!=3.){
  let mw=min(f_street_width(u32(layer)),bay);let raw_u=(fract(f.x/bay)-.5)*bay/mw+.5;
  let st=storey(f);let ground=f.y<st.x;let v=1.-fract(select((f.y-st.x)/st.y,clamp(f.y/st.x,0.,.999),ground));
  let mask=facade_mask(layer,raw_u,v);let local=mask.r*(1.-smoothstep(.47,.506,abs(raw_u-.5)));
  let seed=modulo(floor(fract(f.w)*32768.),997.);let look=look_of(f);let comp=composition(f);
  let residential=f.w<3.&&comp>=5.;let datum=select(f_wall(u32(look*4.+floor(pick(seed,0.,3.)*4.))),f_elevation(u32(look*10.+8.)),residential);
  let row=facade_mask(select(layer,datum,ground),.5,v).g*1.25+.25;var pier=stone*row;
  if(look==8.&&comp<6.){
   let size=select(vec2(.92,.44),vec2(.25,.075),modulo(comp,2.)==0.);let block=masonry_blocks(f.xy,size);
   let joint=1.-smoothstep(.001,width*.55+.006,block.x);let finish=(block.y-.5)*.15-joint*.25;
   let visible=1.-smoothstep(size.y*.2,size.y*.7,width);pier=pier*(1.+finish*visible);
  }
  wall=mix(pier,wall,local);
  if((u32(frame.parameters.z)&2u)==0u && !ground){
   wall=sill_runs(wall,f,input.world,mask.b,bay,width);
  }
 }else if(layer<0. && (u32(frame.parameters.z)&2u)==0u && f.y>=storey(f).x){
  let st=storey(f);let q=vec2(f.x/f.z*b,(f.y-st.x)/st.y);
  let data=module_layout(f,b,floor(q),layer,(u32(frame.parameters.z)&4u)==0u,true);
  let marks=facade_mask(data.x,(fract(q.x)-.5)*bay/data.y+.5,1.-fract(q.y)).b;
  wall=sill_runs(wall,f,input.world,marks,bay,width);
 }
 if(info.x<199.5){if((u32(frame.parameters.z)&2u)==0u){wall=mix(wall,grime(wall,f,width),mix(.90,.40,smoothstep(.2,1.6,f.y)));}}
 if((u32(frame.parameters.z)&2u)==0u){
  wall=wall_tags(wall,f,input.world,dx.xy,dy.xy,0.);
 }
 // The sides of a plinth or a band run out of the wall, where the place along it stands still.
 let packed_=relief_code(max(info.w,0.)).x;let out_=select(0.,(packed_-floor(packed_+.002))*.125,info.x>=199.5);
 let skin=vec2(f.x+out_,f.y);let skin_x=vec2(dx.x+dpdxCoarse(out_),dx.y);let skin_y=vec2(dy.x-dpdyCoarse(out_),dy.y);
 var at_wall=info;var relief=vec2(1.);if(info.x>=199.5){at_wall.w=0.;let code=relief_code(max(info.w,0.));let cell=relief_cell(f);let n0=normalize(input.geometry_normal);relief=relief_light(u32(code.x+.5),vec3(cell.xy,(code.x-floor(code.x+.002))*.125),cell.z,sun_way(),atan2(n0.x,n0.z),width);}
 // The coat itself, read once for every kind of wall, so that the compiler unfolds it once.
 // Modelled fronts: lime upstairs, coarser render on the ground floor and where it was thrown,
 // and a smooth skim over the repairs. Houses without a set of their own: insulation render on
 // panel blocks, coarse render on family houses and ground floors, lime above, all a little flatter.
 let modelled=info.x>=199.5;var sample=vec4(.5);if(!modelled){sample=scan(f,at_wall);}
 var rough=.95;let k=fade(width,.022,.07);let finish=floor((info.x-200.)*.5+.001);
 if(k>0.&&(!modelled||(finish!=2.&&finish!=4.))){
  let house=f32(u32(fract(f.w)*32768.)%997u);let style=floor(f.w);
  let coarse=f.y<storey(f).x||select(style>=3.,finish>=3.,modelled);
  let skim=select(1.,smoothstep(.45,.75,coat.grit),modelled);
  let fine=select(1.,select(select(mix(1.8,2.7,fract(house*.137)),1.9,finish==3.),3.1,finish>=5.),modelled&&coarse);
  var s=Scan(1.,vec2(0.),.9);
  if(skim>0.){s=wall_scan_broad(select(LIME,RENDER,coarse),skin*fine,skin_x*fine,skin_y*fine,house);}
  if(modelled){
   // Most town fronts were floated smooth; the trowel shows on old and neglected ones,
   // and everywhere in the Lesser Town.
   let worn=max(mix(.30,.85,pow(masonry_hash12(vec2(house*1.37+3.,house*.61+11.)),1.6)),select(0.,.8,style==1.));
   if(!coarse){s.slope=s.slope*worn;}
   else if(finish==3.){s.slope=s.slope*.72;}
   else if(finish>=5.){s.slope=s.slope*.42;s.tone=mix(1.,s.tone,.6);}
   else{s.slope=s.slope*.62*worn;s.tone=mix(1.,s.tone,mix(.35,.8,worn));}
   if(skim<1.){let q=wall_scan(STUCCO,skin+vec2(house),skin_x,skin_y);s=Scan(mix(q.tone,s.tone,skim),mix(q.slope,s.slope,skim),mix(q.last,s.last,skim));}
  }else{s.slope=s.slope*select(select(.7,.5,coarse),.32,style==3.);}
  coat.slope=coat.slope+s.slope*k;wall=wall*mix(1.,s.tone,k*select(.75,1.,modelled));rough=mix(rough,s.last,k);
 }
 // Rain wets the whole wall, and what splashes up from the pavement soaks its foot.
 wall=wall*((sample.r-.5)*.52+1.);wall=wall*(info.y*mix(1.,.84-.26*(1.-smoothstep(.08+.05*sin(f.x*2.3),.4+.07*sin(f.x*3.7)+.04*sin(f.x*9.1),f.y)),frame.parameters.x));
 let n=normalize(input.geometry_normal);let slope=(sample.gb-vec2(.5))*.41+coat.slope;let tangent=vec3(n.z,0.,-n.x);
 let perturbed=normalize((n+tangent*slope.x)+cross(tangent,n)*slope.y);let nv=normalize((transforms.view*vec4(transforms.relief_normal*perturbed,0.)).xyz);let nw=normalize((vec4(nv,0.)*transforms.view).xyz);
 let hemi=mix(light.ground.rgb,light.sky.rgb,nw.y*.5+.5);let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let direction=normalize((transforms.view*vec4(transforms.sun_position.xyz-transforms.sun_target.xyz,0.)).xyz);
 let direct=vec3(clamp(dot(nv,direction),0.,1.))*(light.radiance.rgb*source_sun_visibility(input.world,nw)*vec3(1.-light.cloud.z*smoothstep(.56,.66,cloud)))*(wall*vec3(.3183098861837907));
 var fill=hemi;if(info.x>=199.5){fill=hemi*shade_grain(nw,n)+street_bounce(nw,-input.view_position.z);}
 let indirect=(fill*(wall*vec3(.3183098861837907)))*(input.sky*.7+.3);var shine=vec3(1.);if(width<.05){shine=shine+dull_shine(nw,input.world,rough,wall)*fade(width,.02,.05);}
 let rgba=max(vec4(direct*shine*relief.x+indirect*relief.y+wall*source_lamp_light(input.world,nw,true),1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
