// Source vegetation.ts / webgpu/{trees,streetTrees}. Actual model/instance data.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct TreeFrame{season:vec4<f32>,weather:vec4<f32>,sway:vec4<f32>,cut:vec4<f32>,car_eye:vec4<f32>,plane:vec4<f32>,car_x:vec4<f32>,car_z:vec4<f32>};
struct Tree{matrix:mat4x4<f32>,color_year:vec4<f32>,outline_a:vec4<f32>,outline_b:vec4<f32>,kind:vec4<u32>};
@group(1) @binding(0) var<uniform> frame:TreeFrame;
@group(1) @binding(1) var<storage,read> trees:array<Tree>;
@group(1) @binding(2) var sprays:texture_2d<f32>;
@group(1) @binding(3) var bark:texture_2d<f32>;
@group(1) @binding(4) var leaf_sampler:sampler;
@group(1) @binding(5) var bark_sampler:sampler;
const TAU:f32=6.2832;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) tuft:vec3<f32>,@location(4) uv:vec2<f32>,@location(5) part:vec4<f32>,@location(6) crown:vec4<f32>,@location(7) state:vec4<f32>,@location(8) depth:f32,@location(9) @interpolate(flat) kind:u32};
fn outline(p:vec3<f32>,a:vec4<f32>,b:vec4<f32>)->f32{let t=atan2(-p.z,p.x)/(3.141592654/4.);var s=0.;for(var k=0;k<8;k++){let d=t-f32(k)+4.;let w=max(0.,1.-abs(d-floor(d/8.)*8.-4.));s+=w*select(a[u32(k)%4u],b[u32(k)%4u],k>=4);}return s;}
// How far (m) a trunk goes into the ground. In street views the ground hides only what is
// over 0.3 m under it (vs_street_depth), so a deeper foot shows in front of the paving.
const BURIED:f32=.04;
fn crown_base(stem:f32,unit:f32)->f32{return max((stem+.52)*.17,2.2/max(unit,.1))-stem;}
fn fit(y:f32,stem:f32,unit:f32)->f32{return .2-(.2-y)*(.2-crown_base(stem,unit))/(.2+1.3);}
/// A tree's own number from 0 to 1. Not from its place, which moves while it falls.
fn own_number(index:u32)->f32{let t=trees[index];return hash12(t.outline_a.xy*91.+t.color_year.xy*57.);}
@vertex fn vs_tree(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec3<f32>,@location(3) tuft:vec3<f32>,@location(4) across:vec3<f32>,@location(5) along:vec3<f32>,@location(6) uv:vec2<f32>,@location(7) part:vec4<f32>,@location(8) anchor:vec3<f32>,@builtin(instance_index) index:u32)->Out{
 let tree=trees[index];let year=tree.color_year.w%4.;let own=fract(year);let changes=1.-step(.995,year)*step(year,1.5);let bare=clamp(frame.weather.x*1.6-own*.6,0.,1.)*changes;let stem=floor(tree.color_year.w/4.)/128.;let unit=length(tree.matrix[1].xyz);var p=position;let kind=tree.kind.x;var leafy=1.;
 if(part.y< -5.5){
   // Conifers and bushes near by. A conifer is fitted between its foot and its top; each tree
   // has lost branches of its own, and its lowest ones up to a height of its own.
   let mine=own_number(index);let bush=tree.kind.y>8u;let k=select((1.4+stem)/3.4,1.,bush);let wood=part.x>.45;
   leafy=step(bare,part.z*.96+.02);
   var size=0.;if(!wood){
     size=select(clamp(pow(length(tree.matrix[0].xyz)/select(2.8,1.2,bush),-.6),.80,1.35),1.,kind==3u||kind==11u);
     size*=step(.07,fract(tuft.x*9.1+mine*5.3))*select(step(mine*mine*2.3,(anchor.y+2.)*k*unit),1.,bush);
   }
   let held=select(anchor,p,wood);let root=vec3(held.x,select(1.4-(1.4-held.y)*k,held.y,bush),held.z);
   let at=tree.matrix[3].xz;let gust=frame.sway.x*.9-dot(at,frame.sway.zw)*.11;let reach=length(root.xz);
   let lean=(sin(gust+tuft.x*6.)+sin(gust*2.3)*.5+.4)*min(reach,2.)*frame.sway.y*select(.014,.035,bush);
   let flutter=sin(frame.sway.x*3.1+part.z*53.)*frame.sway.y*.016*uv.y*step(.01,size);
   let wide=mix(1.,outline(root,tree.outline_a,tree.outline_b),smoothstep(.15,.5,reach));
   p=vec3(root.x*wide+frame.sway.z*lean,root.y+flutter,root.z*wide+frame.sway.w*lean)+select((p-anchor)*size,vec3(0.),wood);
 } else if(part.y< -4.5){
   // Stakes stand on the ground beside a young tree, at their true size, and leave with it.
   let young=unit<1.75&&tree.matrix[1].y>unit*.97&&year<2.&&own<.8;let wide=vec3(length(tree.matrix[0].xyz),unit,length(tree.matrix[2].xyz));
   p=select(vec3(0.,-stem,0.),vec3(position.x,max(position.y,-BURIED),position.z)/wide-vec3(0.,stem,0.),young);
 } else if(part.y< -3.5){
   // A bough crown: every card hangs on its bough, which each tree places for itself.
   let b=own_bough(tree.matrix[3].xz,tuft.x,anchor,tree.kind.y);let local=p-anchor;let turned=vec3(local.x*b.turn.x-local.z*b.turn.y,local.y,local.x*b.turn.y+local.z*b.turn.x);
   leafy=step(bare,part.z*.96+.02);let wood=part.x>.45;
   let root=select(b.at,mix(vec3(0.,p.y,0.),b.at,part.z),wood);
   var size=select(b.size,step(.01,b.size),wood);if(kind>=4u){size*=leafy;}
   let offset=select(turned,p-mix(vec3(0.,p.y,0.),anchor,part.z),wood)*size;
   let wide=mix(1.,outline(root,tree.outline_a,tree.outline_b),smoothstep(.15,.5,length(root.xz)));
   var y=root.y;if(stem>.3&&y<.2){y=.2-(.2-y)*max((.2-crown_base(stem,unit))/(.2+.56),1.);}
   let at=tree.matrix[3].xz;let gust=frame.sway.x*.9-dot(at,frame.sway.zw)*.11;let lean=(sin(gust+tuft.x)+sin(gust*2.3+tuft.x*2.)*.5+.4)*length(root.xz)*frame.sway.y*.02;
   var out=root.xz+offset.xz;let far=length(out);out*=min(1.,(1.+.11*(1.-exp(-max(far-1.,0.)/.11)))/max(far,.001));
   out+=root.xz*(wide-1.);p=vec3(out.x+frame.sway.z*lean,y+offset.y,out.y+frame.sway.w*lean);
   if(size==0.||b.size==0.){p=vec3(0.,-.2,0.);}
 } else if(kind<4u){let litter=tuft.z< -3.5;let fallen=clamp(frame.season.x*2.-.8,0.,1.)*changes;var shrink=1.;if(tuft.z<0.&&tuft.z> -1.5){shrink=1.-bare*.85;}p*=shrink;let scale=outline(position,tree.outline_a,tree.outline_b)*select(1.,step(.01,fallen),litter);p.x*=scale;p.z*=scale;if(litter){p.y=.02-stem;}else if(tuft.z< -2.5){p.y= -stem-.01;}else if(stem>.3&&p.y<.2){p.y=.2-(.2-p.y)*max((.2-crown_base(stem,unit))/(.2+.56),1.);}}
 else {leafy=step(bare,part.z*.96+.02);
   // A spray is a metre long on a tree of any size, or nearly so: leaves don't grow with the crown.
   if(part.y==-1.&&part.x<.45&&tuft.y<.5){p=anchor+(p-anchor)*spray_size(unit/select(3.6,6.,kind==5u),tree.kind.y,part.z);}
   if(part.x==2.){p*=step(2.,year)*step(part.z,frame.season.y);}else if(part.y> -2.5&&part.y< -1.5){p*=leafy;}let is_tree=part.y> -1.5;let is_spray=is_tree&&part.x<.45;var root=select(p,anchor,is_spray);if(is_tree&&tree.kind.y==5u){let thin=spire((root.y+.75)/1.6);p=vec3(p.x+root.x*(thin-1.),p.y,p.z+root.z*(thin-1.));root=vec3(root.x*thin,root.y,root.z*thin);}let wide=mix(1.,outline(root,tree.outline_a,tree.outline_b),smoothstep(.15,.5,length(root.xz)));let rise=select(1.,(.2-crown_base(stem,unit))/(.2+1.3),root.y<.2);let cy=select(root.y,fit(root.y,stem,unit),root.y<.2)+(p.y-root.y)*clamp(rise,.6,1.1);var y=select(p.y,cy,is_tree);if(part.y>=0.){y=mix(-stem-min(select(.01,.09,part.y==0.),BURIED/unit),fit(-1.3,stem,unit),part.y);}let at=tree.matrix[3].xz;let gust=frame.sway.x*.9-dot(at,frame.sway.zw)*.11;let swing=sin(gust)+sin(gust*2.3)*.5+.4;let reach=min(length(root.xz),6.)*select(.5,1.,is_tree);let lean=swing*reach*frame.sway.y*.035;let free=uv.y-select(0.,.08,is_spray);let flutter=sin(frame.sway.x*3.7+part.z*53.)*frame.sway.y*.025*(1.-part.x)*step(.3,reach)*free;let droop=select(0.,reach*reach*.23+select(0.,free*.24,is_spray),year==1.75&&is_tree);p=vec3(p.x*wide+frame.sway.z*lean,y+flutter-droop,p.z*wide+frame.sway.w*lean);}
 var o:Out;var w=tree.matrix*vec4(p,1.);
 // On a slope the foot follows the ground: lower on one side, higher on the other.
 if(kind>3u&&part.x>.45&&part.y>=0.&&part.y<.17){w.y+=dot(unpack2x16snorm(tree.kind.z),w.xz-tree.matrix[3].xz)*(1.-smoothstep(.03,.17,part.y));}
 o.world=w.xyz;o.clip=camera.view_projection*w;o.depth=o.clip.w;o.normal=normalize(tree.matrix[0].xyz*normal.x/max(dot(tree.matrix[0].xyz,tree.matrix[0].xyz),.000001)+tree.matrix[1].xyz*normal.y/max(dot(tree.matrix[1].xyz,tree.matrix[1].xyz),.000001)+tree.matrix[2].xyz*normal.z/max(dot(tree.matrix[2].xyz,tree.matrix[2].xyz),.000001));o.color=color*tree.color_year.rgb;if(tree.kind.y==11u&&(kind==2u||kind==8u)){o.color=dot(o.color,vec3(.3,.59,.11))*vec3(.84,1.12,.62);}if(is_card(part,kind)){if(tree.kind.y>6u){o.color=own_green(o.color,tree.kind.y);}else{o.color=leaf_tint(o.color,tree.kind.y);}}o.tuft=select(tuft,vec3(f32(tree.kind.y),tuft.y,tuft.z),kind==4u||kind==5u||part.y< -3.5);if(part.y< -5.5){o.tuft=vec3(f32(tree.kind.y),own_number(index),-2.);}else if(kind>3u&&part.x>.45){o.tuft.z=select(1.,part.y,part.y>=0.);}o.uv=uv;o.part=part;o.kind=kind;o.crown=vec4(position.xz,length(tree.matrix[0].xyz),clamp(frame.season.x*1.7-clamp(own+(tuft.z-.5)*.3,0.,1.)*.7,0.,1.)*changes);o.state=vec4(bare,own,year,leafy);return o;
}
fn hash12(p:vec2<f32>)->f32{let q=fract(vec3(p.x,p.y,p.x)*.1031);let k=q+dot(q,q.yzx+vec3(33.33));return fract((k.x+k.y)*k.z);}
fn small_leaves(p:vec2<f32>)->vec4<f32>{let i=floor(p-.5);let f=p-i;var d1=8.;var d2=8.;var o=vec2(0.);var cell=vec2(0.);for(var y=0;y<2;y++){for(var x=0;x<2;x++){let g=vec2(f32(x),f32(y));let r=g+vec2(hash12(i+g),hash12(i+g+vec2(17.3)))*.75+.125-f;let d=dot(r,r);if(d<d1){d2=d1;d1=d;o=r;cell=i+g;}else if(d<d2){d2=d;}}}return vec4(sqrt(d2)-sqrt(d1),hash12(cell+vec2(5.1)),-o);}
fn bare_twig(t:vec3<f32>,bare:f32,p:vec2<f32>,above:f32,size:f32)->f32{if(t.z< -3.5){let leaf=small_leaves(p*size*3.);return select(-1.,fract(leaf.y*7.)*.35,leaf.x>.12&&leaf.y<bare*(1.05-dot(p,p)/1.32));}if(t.z< -1.5){return 1.;}if(bare<=0.){return 0.;}if(t.z<0.){return bare;}let rr=length(p);let th=atan2(p.y,p.x)+sin(rr*5.+t.z*TAU)*.06;let u=fract(th*(6./TAU))-.5;let d=abs(abs(abs(u)-smoothstep(.22,.5,rr)*.25)-smoothstep(.5,.85,rr)*.125);var twig=step(d*rr*(TAU/6.),.028-min(rr,1.)*.016)*step(rr,mix(.42,.9,above));let r=length(t.xy);let fine=abs(fract(atan2(t.y,t.x)*(11./TAU)+t.z*3.)-.5)*r*(TAU/11.);twig=max(twig,step(fine,.009)*step(.3,r)*step(r,.7));let c=small_leaves(t.xy*5.+vec2(t.z*31.));return select(twig*bare,-1.,twig<.5&&c.y<bare);}
fn year_color(c:vec3<f32>,own:f32,changes:f32,turn:f32,year:f32,tuft:f32)->vec3<f32>{let pick=fract(own*7.31+.13);let shade=min(dot(c,vec3(.3,.59,.11))/.15,1.6);let autumn=mix(mix(vec3(.58,.39,.03),vec3(.32,.1,.02),smoothstep(.25,.85,pick)),vec3(.27,.03,.014),step(.9,pick));let fresh=c*mix(vec3(1.),vec3(1.3,1.25,.7),frame.season.z*changes);let flower=mix(vec3(.8,.78,.72),vec3(.8,.6,.62),step(.6,pick));return mix(mix(fresh,autumn*shade*.7,turn),flower*shade*.7,frame.season.y*step(2.,year)*step(0.,tuft)*.85);}
// The crown itself supplies the Source stencil coverage. Test the roof's
// greater depth at the same sample, after all leaf alpha/discard rules.
fn car_polygon(x:f32,y:f32)->bool{
 return abs(x)<=.5 && y<=.5 && .14*(y-.5)+.23*(x-.36)<=0. && .07*(y-.5)-.10*(x+.43)<=0.;
}
fn over_car(world:vec3<f32>)->bool{
 if frame.car_eye.w==0. || any(camera.eye.xyz!=frame.car_eye.xyz) {return false;}
 let ray=world-camera.eye.xyz;
 let q=dot(ray,frame.plane.xyz);
 if q<=0. || q>=1. {return false;}
 let x=dot(ray,frame.car_x.xyz)/q+frame.car_x.w;
 let z=abs(dot(ray,frame.car_z.xyz)/q+frame.car_z.w);
 return car_polygon(x,z) && !car_polygon(x/.91,z/.81);
}
@fragment fn fs_tree(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if(frame.cut.w>0.&&i.world.y>frame.cut.y&&distance(i.world.xz,frame.cut.xz)<frame.cut.w){discard;}var n=normalize(i.normal);var c=i.color;var twig=0.;var glow=0.;let changes=1.-step(.995,i.state.z)*step(i.state.z,1.5);
 let card=leaf_card(i);
 if(card){
   let species=u32(i.tuft.x+.5);let leafy=i.state.w>.5&&i.part.x<.1;let needles=has_needles(species);
   // Every card of a distant crown is a whole branch.
   let branch=species<7u&&(i.tuft.y>.5||i.part.y< -3.5);let leaf=leaf_picture(select(6u,species_cell(species,branch),leafy),i.uv);
   if(select(leaf.a,leaf_cover(leaf.a,i.uv*select(select(1.,.5,needles),.25,branch)),leafy)*card_facing(i)<.40||(!leafy&&fract(i.part.z*7.13)<.62)){discard;}
   if(leafy){
     let turn=clamp(frame.season.x*1.7-clamp(i.state.y+(i.part.z-.5)*.3,0.,1.)*.7,0.,1.)*changes;
     c=year_color(leaf_green(c,i.part.z,i.part.w),i.state.y,changes,turn,i.state.z,1.)*leaf.r*1.6;
     // A conifer keeps its needles only where light reaches them: near the trunk they are brown.
     if(needles){c=mix(vec3(.082,.058,.036)*leaf.r*1.6,c,smoothstep(.20,.38,i.part.w+(fract(i.part.z*3.7)-.5)*.20));}
     // The twigs drawn among the leaves are the darkest part of the picture, and brown.
     c=mix(vec3(.10,.085,.06),c,smoothstep(.11,.20,leaf.r))*mix(.22,1.15,smoothstep(.12,1.,i.part.w));
     let tilt=leaf.gb*2.-1.;let across=normalize(i.leaf_across);let along=normalize(i.leaf_along);let lean=(across*tilt.x+along*tilt.y)*.85;n=normalize(n+lean);
     // Whoever stands on the far side of a leaf from the sun sees the light that comes through
     // it, yellower than what it throws back. It is lit from behind, so shadows still fall on it.
     let blade=cross(across,along)+lean;let sunny=dot(blade,light.sun.xyz);
     glow=smoothstep(.0,.35,-sunny*sign(dot(blade,camera.eye.xyz-i.world)))*smoothstep(.11,.20,leaf.r)*select(1.,.30,needles);
     n=normalize(mix(n,light.sun.xyz+n*.35,glow*.85));c*=mix(vec3(1.),vec3(.88,.86,.80),glow);
   }else{c=vec3(.20,.17,.14)*leaf.r*1.5*mix(.6,1.1,i.part.w);}
 }else if(i.part.y< -5.5){
   let seen=textureSample(bark,bark_sampler,vec2(i.uv.x,i.world.y*1.1));c=own_bark(u32(i.tuft.x+.5),seen,i.part.z,i.tuft.y)*i.part.w;
   n=bark_normal(n,i.world,vec2(i.uv.x,i.world.y*1.1),(seen.gb*2.-1.)*.9);
 }else if(i.kind<2u&&i.tuft.z> -3.4&&i.tuft.z< -1.5&&i.part.y> -3.5){c=vec3(.215,.188,.158);}else if(i.part.y< -4.5){
   let grain=textureSample(bark,bark_sampler,i.uv);
   c=select(mix(vec3(.20,.165,.13),vec3(.40,.32,.225),smoothstep(.2,.6,grain.a))*mix(.62,1.,smoothstep(.02,.5,i.uv.y)),vec3(.030,.032,.030),i.part.z>.5);
   if(i.part.z<.5){n=bark_normal(n,i.world,i.uv,(grain.gb*2.-1.)*.35);}
 }
 else if(i.part.y< -3.5){c=vec3(.17,.147,.122)*mix(1.,.7,i.part.z);}
 else if(i.kind<4u){if(i.tuft.z< -3.5){let fallen=clamp(frame.season.x*2.-.8,0.,1.)*changes;twig=bare_twig(i.tuft,fallen,i.crown.xy,1.,i.crown.z);}else{twig=bare_twig(i.tuft,i.state.x,i.crown.xy,step(.5,normalize(camera.eye.xyz-i.world).y),i.crown.z);}if(twig<0.){discard;}c=year_color(c,i.state.y,changes,i.crown.w,i.state.z,i.tuft.z);if(i.tuft.z>=0.&&frame.weather.w<.5){c*=mix(1.,.58,1.-smoothstep(0.,.6,i.state.x));}c=mix(c,vec3(.23,.2,.18),twig);if(i.tuft.z>=0.){let rim=smoothstep(.72,.94,length(i.tuft.xy));c*=mix(1.,.5,rim);}n=select(-n,n,front);
 }
 else {if(i.part.x==2.){c=mix(vec3(.94,.88,.70),vec3(.91,.72,.78),i.state.y)*i.part.w;}
 else if(i.part.x>.45){
   let birch=i.state.z==1.75;
   let kind=select(u32(i.tuft.x+.5),select(0u,7u,birch),birch||i.kind>5u);
   let trunk=i.uv.y<0.;let high=select(i.uv.y,i.world.y*1.1,trunk);let up=i.tuft.z;
   let bark_uv=bark_place(kind,i.uv.x,high,i.crown.z,trunk);
   let seen=bark_seen(bark_uv,i.uv.x*3.1416,i.state.y,select(1.,2.,trunk),birch);
   let grain=bark_colour(kind,seen,vec2(i.uv.x,high),up,n,i.crown.z);
   if(!birch&&i.kind<6u){n=bark_normal(n,i.world,bark_uv,(seen.gb*2.-1.)*BARK_RELIEF[min(kind,6u)]*smoothstep(.2,.8,i.part.w));}
   let wood=vec3(.12,.092,.075);
   c=mix(wood,grain,smoothstep(.15,1.,i.part.w));
   if(birch){
     c=mix(c,grain,smoothstep(.21,.85,i.part.w));
   }
 }else{let thin=1.-i.state.w;let seen=leaf_picture(select(3u,6u,thin>.5),vec2(i.uv.x*.96+.02,i.uv.y));let p=vec4(select(vec3(seen.r*.77),vec3(.20,.17,.14)*seen.r*2.,thin>.5),leaf_cover(seen.a,i.uv));if(p.a<mix(.35,.55,thin)||(thin>.5&&(fract(i.part.z*7.13)<.5||i.part.y< -1.5))){discard;}let own=i.state.y;let pick=fract(own*7.31+.13);let shade=min(dot(c,vec3(.3,.59,.11))/.15,1.6);let autumn=mix(mix(vec3(.58,.39,.03),vec3(.32,.1,.02),smoothstep(.25,.85,pick)),vec3(.27,.03,.014),step(.9,pick));let turn=clamp(frame.season.x*1.7-clamp(own+(i.part.z-.5)*.3,0.,1.)*.7,0.,1.)*changes;let vary=fract(i.part.z*13.7+own*3.1);let tone=mix(vec3(.78,.84,.86),vec3(1.08,1.06,.94),vary);let leaf=mix(c*mix(vec3(1.),vec3(1.3,1.25,.7),frame.season.z*changes)*mix(vec3(1.),tone,1.3),autumn*shade*.7,turn)*p.rgb*1.5*mix(.5,1.12,smoothstep(.35,1.,i.part.w));let bare_twig=mix(p.rgb,vec3(dot(p.rgb,vec3(.3,.59,.11)))*vec3(1.04,.98,.9),.5)*mix(.8,1.3,smoothstep(.35,1.,i.part.w));c=mix(bare_twig,leaf,i.state.w);}}
 c*=1.-frame.weather.y*.18;if(frame.weather.z>.01){var up=smoothstep(select(.3,.35,i.kind<4u),.8,n.y);
   // Snow lies along the top of a conifer's boughs. From below one sees the needles.
   if(card&&has_needles(u32(i.tuft.x+.5))){up*=mix(.10,.80,smoothstep(-.30,.45,normalize(camera.eye.xyz-i.world).y))*smoothstep(.30,.75,i.part.w+(fract(i.part.z*5.3)-.5)*.5);}
   c=mix(c,vec3(.78,.8,.84),up*smoothstep(.2,.8,frame.weather.z)*select(mix(.7,.35,i.part.x),.75-twig*.45,i.kind<4u&&!card));}var lit=source_lambert(c,n,i.world);if(card){let toward=max(dot(normalize(i.world-camera.eye.xyz),light.sun.xyz),0.);let away=max(-dot(n,light.sun.xyz),0.);lit+=c*vec3(.95,1.05,.60)*light.radiance.rgb*(.045+(pow(toward,5.)*.28+away*.06)*smoothstep(.45,1.,i.part.w))*select(1.,.45,has_needles(u32(i.tuft.x+.5)))*i.state.w*(1.-frame.weather.y*.5);}else if(i.kind<4u&&i.part.y> -3.5){let lum=dot(lit,vec3(.3,.59,.11));lit*=mix(vec3(.84,.96,1.04),vec3(.94,.9,.7),smoothstep(.04,.34,lum));}else if(i.part.x<.45){let toward=max(dot(normalize(i.world-camera.eye.xyz),light.sun.xyz),0.);let away=max(-dot(n,light.sun.xyz),0.);let outer=smoothstep(.45,1.,i.part.w)*i.state.w;lit+=c*vec3(1.,1.04,.82)*light.radiance.rgb*(pow(toward,6.)*.3+away*.08)*outer*(1.-frame.weather.y*.5);}if(i.state.w>.05){lit=mix(sky_on_leaves(lit),lit,glow*.6);}let shaded=source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.depth);
 if over_car(i.world){return vec4(mix(shaded.rgb,vec3(1.,.7454042,.2541521),.85),shaded.a);}
 return shaded;
}

struct RootOut{
 @builtin(position) clip:vec4<f32>,
 @location(0) world:vec3<f32>,
 @location(1) normal:vec3<f32>,
 @location(2) uv:vec2<f32>,
 @location(3) colour:vec4<f32>,
};
@vertex fn vs_root(@location(0) pos:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) c:vec4<f32>)->RootOut{
 return RootOut(camera.view_projection*vec4(pos,1.),pos,n,uv,c);
}
@fragment fn fs_root(i:RootOut)->@location(0) vec4<f32>{
 let seen=textureSample(bark,bark_sampler,i.uv);let soil=i.colour.a<.99;
 let bark_rgb=select(bark_colour(0u,seen,i.uv,.05,vec3(0.),1.),vec3(.13,.128,.122)*(.55+.9*seen.a),soil);
 let colour=source_lambert(i.colour.rgb*bark_rgb,bark_normal(normalize(i.normal),i.world,i.uv,(seen.gb*2.-1.)*select(1.2,.25,soil)),i.world);
 return source_apply_fog(vec4(colour,i.colour.a),1./i.clip.w);
}
