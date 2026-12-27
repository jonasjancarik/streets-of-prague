// Materials of the modelled shopfront (assets/facades/shop_kit.py). detail.x is 2000 plus the
// number of the material, with its shop's closing hour in the hundredths; detail.y is shade in
// the corners; detail.w the way the wall faces, plus 10, or plus 20 behind the glass, where the
// shop's own lamps light things. `shops` holds the layers of assets/facades/shop-layers.py: scans of oil
// paint on wood, brushed steel, acrylic cloth, coated metal, finger marks and glaze.
struct Kit {colour:vec3<f32>,rough:f32,metal:f32,tilt:vec2<f32>,through:f32};
fn s8(r:f32,g:f32,b:f32)->vec3<f32>{return pow(vec3(r,g,b)/255.,vec3(2.2));}
fn kit_noise(p:vec2<f32>,scale:f32,wide:f32)->f32{return mix(.5,fbm2(p*scale+vec2(scale*.37)),1.-smoothstep(.25,.7,wide*scale));}
struct Kin {at:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>};
/// One scan at its real size: `every` metres to a tile, across the grain when turned.
fn kit_scan(layer:i32,k:Kin,every:f32,turned:bool)->vec4<f32>{
 let a=select(k.at,k.at.yx,turned)/every;
 return textureSampleGrad(shops,plaster_sampler,vec2(a.x,-a.y),layer,select(k.dx,k.dx.yx,turned)/every,select(k.dy,k.dy.yx,turned)/every);
}
fn kit_slope(t:vec4<f32>,turned:bool)->vec2<f32>{let s=vec2(t.a,pow(t.g,1./2.2))*2.-vec2(1.);return select(s,s.yx,turned);}
// Splashes and dust, thick by the pavement and gone at `top`, and dirt gathered in the corners.
fn kit_grime(c:vec3<f32>,dirt:vec3<f32>,k:Kin,y:f32,top:f32,much:f32,ao:f32,wide:f32)->vec4<f32>{
 let blot=kit_scan(9,k,.9,false).a;
 let low=much*clamp(1.-y/top,0.,1.)*smoothstep(.18,.62,blot);
 let corner=(1.-smoothstep(.42,.80,ao))*.65*smoothstep(.10,.50,blot);
 let all=1.-(1.-low)*(1.-corner);return vec4(mix(c,dirt,all),all);
}
fn kit_material(id:i32,paint:vec3<f32>,p:Kin,y:f32,ao:f32,wide:f32)->Kit{
 var k=Kit(paint,.6,0.,vec2(0.),0.);
 switch id{
  case 1,20:{ // Timber painted by brush, several coats deep; an earlier colour shows where it is knocked.
   let turned=id==20;let base=kit_scan(0,p,.85,turned);let more=kit_scan(1,p,.85,turned);
   var low=mix(.98,.74,smoothstep(0.,.46,y));low=mix(low,.90,smoothstep(.56,.62,y));low=mix(low,.60,smoothstep(.64,.85,y));low=mix(low,.44,smoothstep(1.,2.,y));
   var c=paint*(base.rgb*2.);
   c=mix(c,c*1.7+vec3(.012),smoothstep(.35,.7,kit_noise(p.at,4.,wide))*.5);
   c=mix(c,mix(paint,vec3(dot(paint,vec3(.33))),.4)*2.4+vec3(.03),smoothstep(.4,.7,kit_noise(p.at,9.,wide))*mix(.08,.34,smoothstep(1.4,2.7,y)));
   let knock=(kit_noise(p.at,23.,wide)*.72+kit_noise(p.at+vec2(9.),95.,wide)*.28)*low+(more.r-.5)*.09;
   let chip=smoothstep(.560,.572,knock);let bare=smoothstep(.585,.600,knock);
   c=mix(mix(c,s8(168.,154.,118.)*base.rgb*2.,chip*.85),s8(109.,93.,74.)*base.rgb*2.,bare);
   let g=kit_grime(c,s8(58.,53.,44.),p,y,1.,.55,ao,wide);k.colour=g.rgb;
   k.rough=clamp(mix(base.a*.62+.06,.80,max(bare,g.a*.8)),.16,.9);k.tilt=kit_slope(more,turned)*mix(.75,1.3,bare);
  }
  case 2:{ // Bottle glaze: crazed, pooled darker towards the edges, dull where hands and water were.
   let craze=kit_scan(9,p,.21,false);let hands=kit_scan(8,p,.55,false);let pool=kit_noise(p.at,30.,wide);
   let c=mix(paint,paint*.45,smoothstep(.4,.75,pool)*.65)*mix(1.,.55,craze.r*.7);
   let g=kit_grime(c,s8(75.,69.,56.),p,y,.42,.75,ao,wide);k.colour=g.rgb;
   k.rough=clamp(.05+hands.r*.30+craze.r*.16+g.a*.6,.05,.85);
   k.tilt=(vec2(kit_noise(p.at,55.,wide),kit_noise(p.at+vec2(7.),55.,wide))-vec2(.5))*.10;
  }
  case 3:{let s=kit_scan(9,p,.35,false);let g=kit_grime(paint*mix(.7,1.2,s.a),s8(31.,26.,20.),p,y,.75,1.,min(ao,.5),wide);k.colour=g.rgb;k.rough=.95;k.tilt=(vec2(kit_noise(p.at,300.,wide),kit_noise(p.at+vec2(3.),300.,wide))-vec2(.5))*.8;}
  case 4,5,6:{ // Brushed steel and aluminium, scraped by shoes at the foot and greasy at the hand.
   let brush=kit_scan(2,p,.30,false);let more=kit_scan(3,p,.55,false);let hands=kit_scan(8,p,.40,false);
   let scrape=more.r*(1.-smoothstep(.36,.60,y));
   let c=paint*(brush.rgb*2.);
   let g=kit_grime(mix(c,s8(77.,72.,66.),clamp(scrape,0.,1.)*.7),s8(74.,67.,56.),p,y,.40,.45,ao,wide);k.colour=g.rgb;
   k.metal=1.-g.a*.8;k.rough=clamp(select(.24,.36,id==5)+(brush.a-.45)*.5+hands.r*.20+scrape*.25+g.a*.4,.14,.9);k.tilt=kit_slope(more,false)*.55;
  }
  case 7:{ // Zinc sheet, white with its own oxide.
   let s=kit_scan(6,p,.7,false);k.metal=.85;k.rough=clamp(.42+s.a*.3,.3,.8);k.colour=mix(s8(93.,98.,100.),s8(166.,170.,170.),smoothstep(.3,.7,kit_noise(p.at,12.,wide)))*mix(.8,1.1,s.g*1.6);k.tilt=kit_slope(kit_scan(7,p,.7,false),false)*.4;
  }
  case 8:{ // Coated metal: chalky on top, chipped to the primer at its edges.
   let s=kit_scan(6,p,.55,false);let more=kit_scan(7,p,.55,false);let chip=more.r*smoothstep(.50,.62,kit_noise(p.at,7.,wide));
   var c=paint*mix(vec3(1.),s.rgb*1.6,.6);c=mix(c,c*2.2+vec3(.02),smoothstep(.45,.8,kit_noise(p.at,8.,wide))*.4);
   let g=kit_grime(mix(c,s8(112.,70.,44.),chip*.8),s8(50.,44.,36.),p,9.,1.,0.,ao,wide);k.colour=g.rgb;k.metal=.05;k.rough=clamp(.30+s.a*.35+chip*.4,.25,.9);k.tilt=kit_slope(more,false)*.6;
  }
  case 10,11:{ // Woven acrylic: bleached, with brown tide marks and algae at the hem.
   let under=id==11;let weave=kit_scan(4,p,.16,false);let more=kit_scan(5,p,.16,false);
   var c=mix(paint,s8(154.,154.,132.),mix(select(.20,.08,under),select(.48,.28,under),smoothstep(.35,.8,kit_noise(p.at*vec2(1.,.35),4.,wide))));
   let wet=kit_noise(p.at,1.7,wide);let tide=smoothstep(.555,.60,wet)*(1.-.6*smoothstep(.60,.615,wet));
   c=mix(c,s8(77.,64.,39.),tide*.45*mix(.4,1.,kit_scan(9,p,.6,false).a));
   c=mix(c,s8(39.,48.,28.),(1.-smoothstep(2.28,2.58,y))*.75*smoothstep(.2,.6,kit_scan(9,p,.45,false).a));
   k.colour=c*(weave.rgb*2.)*mix(1.,weave.a,.6);k.rough=.92;k.tilt=kit_slope(more,false)*1.2;k.through=.25;
  }
  case 17:{let s=kit_scan(9,p,1.3,false);k.colour=mix(paint,paint*vec3(.62,.55,.42),s.a*.7);k.rough=mix(.55,.85,s.a);}
  case 18:{let s=kit_scan(0,p,.8,false);let more=kit_scan(1,p,.8,false);k.colour=paint*(s.rgb*2.)*mix(.6,1.1,kit_noise(p.at*vec2(1.,6.),9.,wide));k.rough=.2+s.a*.45;k.tilt=kit_slope(more,false)*.7;}
  default:{let s=kit_scan(8,p,.5,false);k.colour=paint*mix(.8,1.15,s.g);k.rough=mix(.45,.8,s.r);}
 }
 return k;
}
fn shop_kit(input:Output,f:vec4<f32>)->vec4<f32>{
 let id=i32(floor(input.detail.x+.002))-2000;let shop=floor(fract(input.detail.x+.002)*100.);
 let goods=id==19||id==21||id==22;let n0=normalize(input.geometry_normal);let wide=width_at(f);
 let inside=input.detail.w>15.;let turn=input.detail.w-select(10.,20.,inside);let out=vec3(sin(turn),0.,cos(turn));let open=shop_open(shop);
 let dx=dpdx(input.world);let dy=dpdy(input.world);
 // Metres across the face: along the wall and up it, or into it where the face turns away.
 let away=dot(input.world,vec3(.7071,0.,.7071));let level=abs(n0.y)>.75;
 var p=Kin(f.xy,dpdx(f.xy),dpdy(f.xy));let deep=fract(away/64.)*64.;let deeper=vec2(dot(dx,vec3(.7071,0.,.7071)),dot(dy,vec3(.7071,0.,.7071)));
 if(level){p=Kin(vec2(f.x,deep),vec2(p.dx.x,deeper.x),vec2(p.dy.x,deeper.y));}
 else if(abs(dot(n0,out))<.7){p=Kin(vec2(deep,f.y),vec2(deeper.x,p.dx.y),vec2(deeper.y,p.dy.y));}
 let ao=input.detail.y;let y=f.y;
 var k=kit_material(id,input.color.rgb,p,y,ao,wide);
 var glow=vec3(0.);
 let ux=dpdx(input.color.xy);let uy=dpdy(input.color.xy);
 if(id==12){ // Lettered acrylic over rows of light modules, one of them failing.
  var picture=textureSampleGrad(shop_art,shop_sampler,input.color.xy,ux,uy);let code=floor(input.color.z+.5);
  if(code>=0.){ // Loose letters stand on a board of their shop's colour: five bits a channel.
   let board=pow(vec3(floor(code/1024.),floor(modulo(code,1024.)/32.),modulo(code,32.))/31.,vec3(2.2));
   picture=vec4(mix(board,picture.rgb,smoothstep(.19,.31,picture.a)),1.);
  }
  k.colour=picture.rgb*mix(1.,.8,kit_scan(8,p,.8,false).a*.6);k.rough=.18+kit_scan(9,p,1.1,false).a*.35;k.metal=0.;k.tilt=vec2(0.);
  let cell=vec2(f.x/.24,(y-.02)/.2);let near=length(fract(cell)-.5);let unit=pick(floor(f.w*97.),floor(cell.x),floor(cell.y));
  let lamp=mix(.62,1.12,1.-smoothstep(.0,.62,near))*mix(1.,select(1.,.35,unit>.95)*mix(.9,1.,unit),1.-smoothstep(.2,.7,near));
  glow=picture.rgb*(lamp*.95*open*light.control.z);
 }else if(id==13){
  let picture=textureSampleGrad(shop_art,shop_sampler,input.color.xy,ux,uy);if(picture.a<.25){discard;}
  k.colour=picture.rgb;k.rough=.5;k.metal=0.;k.tilt=vec2(0.);glow=picture.rgb*shop_tint()*(.20*open*light.control.z);
 }else if(id==14){glow=input.color.rgb*(mix(1.6,9.,light.control.z)*open);
 }else if(id==15){glow=input.color.rgb*(mix(1.3,1.9,light.control.z)*open);k.colour=vec3(.45,.40,.40);
 }else if(id==16){glow=input.color.rgb*(mix(1.2,3.2,light.control.z)*open);k.colour=vec3(.35,.30,.2);
 }else if(goods){ // Each trade has a pair of layers: the bistro, books, the pharmacy.
  let own=select(select(17,21,id==22),10,id==19);
  let model=textureSampleGrad(shops,shop_sampler,input.color.xy,own,ux,uy);let more=textureSampleGrad(shops,shop_sampler,input.color.xy,own+1,ux,uy);
  k.colour=model.rgb*input.color.z;k.rough=max(model.a,.08);k.metal=more.r;k.tilt=kit_slope(more,false)*vec2(1.,-1.);
  p=Kin(input.color.xy,ux,uy);
 }
 // The scan's slopes, along the face's own directions.
 var n=n0;let fine=1.-smoothstep(.0016,.010,wide);
 let r1=cross(dy,n0);let r2=cross(n0,dx);let area=dot(dx,r1);
 if(dot(k.tilt,k.tilt)>0.&&abs(area)>1e-12){
  let across=(r1*p.dx.x+r2*p.dy.x)/area;let up=(r1*p.dx.y+r2*p.dy.y)/area;
  n=normalize(n0+(across/max(length(across),1e-4)*k.tilt.x+up/max(length(up),1e-4)*k.tilt.y)*mix(.25,1.,fine));
 }
 let albedo=k.colour*mix(1.,.84,frame.parameters.x*select(1.,0.,inside));
 let direction=normalize(transforms.sun_position.xyz-transforms.sun_target.xyz);
 let cloud=textureSampleLevel(clouds,cloud_sampler,input.world.xz/2400.+light.cloud.xy,0.).r;
 let sun=light.radiance.rgb*(source_sun_visibility(input.world,n0)*(1.-light.cloud.z*smoothstep(.56,.66,cloud)));
 let hemi=mix(light.ground.rgb,light.sky.rgb,n.y*.5+.5);
 var lit:vec3<f32>;var shine=vec3(0.);var keep=1.;
 if(inside&&(id>=17||id==9)){
  // Behind the glass: what sky and street send in, and the shop's own lamps.
  let day=((light.sky.rgb+light.ground.rgb)*(.12+.30*max(dot(n,out),0.))+hemi*.10+light.radiance.rgb*.035)*(.3183*1.4);
  let lamps=shop_lamps(n,out,f.x,open);lit=(day+lamps[0]*.42)*ao;
  let view=normalize(camera.eye.xyz-input.world);let half=normalize(view+normalize(lamps[1]+vec3(0.,.001,0.)));
  let a=max(k.rough*k.rough,.02);let nh=max(dot(n,half),0.);let d=a*a/(3.14159*pow(nh*nh*(a*a-1.)+1.,2.));
  shine=lamps[0]*(min(d,12.)*.045*ao)*mix(vec3(1.),albedo*4.,k.metal);keep=1.-k.metal*.7;
 }else{
  let night=source_lamp_light(input.world,n,true);
  let direct=max(dot(n,direction),0.)*clamp(dot(n0,direction)*8.,0.,1.)*sun*.3183;
  // Cloth passes on some of the light that falls on its other side.
  let through=k.through*max(-dot(n0,direction),0.)*light.radiance.rgb*.3183*select(0.,1.,id==11);
  lit=(direct+through)+(hemi*.3183*(input.sky*.7+.3)+night)*ao;
  // Lamplight from its own window on the awning's underside, the sill and the reveal.
  if(id<=11||id==20){
   let near=smoothstep(3.3,2.2,y)*smoothstep(-.1,.5,y);let faces=select(.10,.62,id==11||n0.y<-.5);
   lit+=shop_tint()*(faces*near*open*light.control.z*.42*ao);
  }
  let g=facade_gloss(input,f,albedo,n,k.metal,k.rough,sun,night,ao*(input.sky*.7+.3));
  keep=g.diffuse;
  // Worn metal mirrors a blur of the whole street, houses and all, not the bare blue sky.
  let grey=dot(g.light,vec3(.3,.59,.11));shine=mix(g.light,vec3(1.03,1.,.95)*grey,k.metal*.7);
 }
 var rgb=albedo*lit*keep+shine+glow;
 if(goods){rgb=goods_lit(k.colour,k.rough,k.metal,ao,n,GoodsAt(input.world,n0,out,f.x,open));}
 // The display contents bypass the street diffuse pass. Sample at the
 // opening and keep the shop's existing direct lamps and reflections.
 if(lamp_frame.selected.w>=12 && open>0. && (goods || (inside && (id>=17 || id==9)))){
  let spill=voxel_spill(input.world+out*.4,n)*lamp_frame.control.y;
  // The metre grid cannot see the gaps between goods. Use the model's
  // occlusion and geometric normal to limit fill from the opening.
  let exposed=ao*smoothstep(.35,.95,ao)*smoothstep(-.45,.65,dot(n0,out)+.35*n0.y);
  rgb+=select(albedo,k.colour,goods)*spill*(.12*open*exposed*(1.-k.metal));
 }
 let rgba=max(vec4(rgb,1.),vec4(0.));
 if(atmosphere.fog_control.z<.5){return rgba;}
 return vec4(mix(rgba.rgb,atmosphere.fog_color.rgb,smoothstep(atmosphere.fog_control.x,atmosphere.fog_control.y,-input.view_position.z)),1.);
}
