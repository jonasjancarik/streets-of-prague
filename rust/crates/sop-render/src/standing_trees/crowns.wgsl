// Broadleaf crowns and bark. Leaf cards come from assets/trees/crowns.py and their
// pictures from assets/trees/leaves.py: red light, green and blue tilt, alpha the leaf.
// Out.tuft carries (species, picture) on them. Species: 0 lime, 1 maple, 2 plane,
// 3 horse chestnut, 4 small oval leaves, 5 ginkgo, 6 false acacia; from evergreens.py
// 7 spruce, 8 pine, 9 arching bush, 10 dense bush, 11 creeping juniper.
struct Bough{at:vec3<f32>,size:f32,turn:vec2<f32>};
/// A ginkgo's crown is a loose spire: how wide it is at a height from 0, its lowest boughs, to 1.
fn spire(up:f32)->f32{return mix(1.14,.24,pow(clamp(up,0.,1.),1.25));}
fn upswept(a:vec3<f32>)->vec3<f32>{let up=(a.y+.42)/.70;let wide=spire(up);return vec3(a.x*wide,a.y+(up-.45)*.22,a.z*wide);}
/// Each tree grows its own crown from the shared one: every bough reaches further or less
/// far, higher or lower, and a few are missing. One side is always fuller than the other.
fn own_bough(place:vec2<f32>,b:f32,mean:vec3<f32>,species:u32)->Bough{
 let anchor=select(mean,upswept(mean),species==5u);
 let seed=floor(place*8.);
 let h=vec4(hash12(seed+vec2(b*7.3,b*1.7)),hash12(seed.yx+vec2(b*3.1,11.)),hash12(seed+vec2(29.,b*5.9)),hash12(seed+vec2(b*2.3,61.)));
 let full=hash12(seed+vec2(3.,5.))*TAU;let side=cos(atan2(anchor.z,anchor.x)-full);
 let a=(h.x-.5)*.62;let c=cos(a);let s=sin(a);
 // The radius is surveyed, with walls and lamps just outside it: far boughs are held back.
 let away=max(length(anchor.xz),.001);let wanted=away*(mix(.80,1.16,h.y)+side*.12);
 let reach=min(wanted,.52+.24*(1.-exp(-max(wanted-.52,0.)/.24)))/away;
 let gone=step(1.5,b)*step(h.w,.06+.07*step(side,-.3));
 return Bough(vec3((anchor.x*c-anchor.z*s)*reach,anchor.y+(h.z-.5)*select(.24,.10,species==5u),(anchor.x*s+anchor.z*c)*reach),mix(.80,1.18,h.z)*(1.-gone)*select(1.,mix(1.,.66,clamp(anchor.y*1.6+.5,0.,1.)),species==5u),vec2(c,s));
}
fn is_card(part:vec4<f32>,kind:u32)->bool{return part.x<.45&&(part.y< -5.5||(part.y> -4.5&&(part.y< -3.5||(kind>=4u&&part.y< -.5&&part.y> -1.5))));}
fn leaf_card(i:Out)->bool{return is_card(i.part,i.kind);}
fn has_needles(species:u32)->bool{return species==7u||species==8u||species==11u;}
/// Cells 8 to 11 are the quarters of cell 4: whole branches, half the size of the others.
/// Cell 12, spruce, lies on its side in the upper half of cell 7; 13 pine and 14 juniper are
/// the quarters below it.
fn leaf_picture(cell:u32,uv:vec2<f32>)->vec4<f32>{
 let q=clamp(uv,vec2(.004),vec2(.996));let whole=vec2(f32(cell%4u),f32(cell/4u))+q;
 let quarter=vec2(0.,1.)+(vec2(f32(cell%2u),f32((cell-8u)/2u))+q)*.5;
 let green=select(vec2(3.+.5*f32(cell-13u),1.)+q*.5,vec2(3.+q.y,1.5+(1.-q.x)*.5),cell==12u);
 return textureSample(sprays,leaf_sampler,select(select(whole,quarter,cell>7u),green,cell>11u)*vec2(.25,.5));
}
/// How large a near spray is beside its model, by the size of the crown. Planes and chestnuts
/// have the longest shoots; a false acacia or a birch lets the sky through.
fn spray_size(crown:f32,species:u32,own:f32)->f32{
 let kept=step(fract(own*5.7),array<f32,7>(1.,1.,.94,1.,.86,1.,.80)[min(species,6u)]);
 return kept*clamp(pow(crown,-.6),.80,1.35)*array<f32,7>(1.,1.,1.10,1.12,.95,.90,1.05)[min(species,6u)];
}
/// Leaves stay as dense in the distance as they are close by: the average of a small
/// picture falls under the cut-off, so the cut-off's side gets help level by level.
fn leaf_cover(a:f32,uv:vec2<f32>)->f32{let lod=max(log2(max(length(dpdx(uv)),length(dpdy(uv)))*512.),0.);return a*(1.+lod*.20);}
/// A card seen edge on is a line no tree has. It loses its leaves one by one before that,
/// all over at once: its two triangles aren't quite in one plane, so ask the card, not them.
fn card_facing(i:Out)->f32{
 if(i.part.y< -5.5){
   // A folded spray's halves face different ways: ask the triangle, near the tree's middle.
   let own=normalize(cross(dpdx(i.leaf_crown.xyz),dpdy(i.leaf_crown.xyz)));
   return step(small_leaves(i.uv*vec2(9.,18.)).y,smoothstep(.10,.30,abs(dot(own,normalize(camera.eye.xyz-i.world))))+.001);
 }
 let face=normalize(cross(i.leaf_across,i.leaf_along));
 let seen=smoothstep(.26,.52,abs(dot(face,normalize(camera.eye.xyz-i.world))));
 return step(small_leaves(i.uv*15.).y,seen+.001);
}
fn species_cell(species:u32,branch:bool)->u32{
 if(species>6u){return array<u32,5>(12u,13u,3u,3u,14u)[min(species-7u,4u)];}
 // Four bits a species, the first one last.
 return (select(0x5332110u,0xbbba998u,branch)>>(4u*min(species,6u)))&15u;
}
fn species_green(species:u32)->vec3<f32>{
 return array<vec3<f32>,7>(vec3(1.,1.,1.35),vec3(.82,.92,1.35),vec3(1.10,1.04,1.50),vec3(.80,.88,1.15),vec3(.93,.98,1.55),vec3(1.02,1.10,1.30),vec3(1.,1.02,1.50))[min(species,6u)];
}
/// A tree's own green, from its colour in the aerial photograph. That overstates dry crowns
/// and the roofs behind them, and a summer leaf's red stays under three quarters of its green:
/// the median tree has .59. Purple trees have more blue too: theirs is a dark wine red.
fn leaf_tint(tree:vec3<f32>,species:u32)->vec3<f32>{
 let grey=dot(tree,vec3(.3,.59,.11));var c=mix(vec3(grey),tree,.80);
 let g=max(c.g,.0001);let over=max(c.r/g-.62,0.);
 let purple=smoothstep(.98,1.04,c.r/g)*smoothstep(.44,.48,c.b/g);
 let green=vec3(min(c.r,g*(.62+.12*over/(over+.12))),c.gb)*species_green(species);
 return mix(green,c*vec3(.52,.36,.84),purple)*.66;
}
/// Conifers and bushes: how light one is comes from the photograph, its hue mostly from its
/// kind. Spruce is dark olive, pine greyer, and neither is ever teal.
fn own_green(tree:vec3<f32>,species:u32)->vec3<f32>{
 let k=min(species-7u,4u);let grey=clamp(dot(tree,vec3(.3,.59,.11)),.05,.16);
 let hue=array<vec3<f32>,5>(vec3(.86,1.14,.60),vec3(.90,1.10,.80),vec3(.78,1.24,.38),vec3(.72,1.24,.44),vec3(.88,1.12,.68))[k];
 let own=clamp(tree/max(dot(tree,vec3(.3,.59,.11)),.001),hue*.8,hue*1.2);
 return grey*mix(hue,own,.35)*array<f32,5>(.90,.86,.80,.64,.62)[k];
}
/// Wood of the same: up is the height on the tree from 0 to 1, or 2 for a cone.
fn own_bark(species:u32,seen:vec4<f32>,up:f32,own:f32)->vec3<f32>{
 let plate=smoothstep(.10,.66,mix(.42,seen.r,.55));
 if(up>1.5){return vec3(.26,.155,.08)*(.35+1.1*seen.r);}
 if(species==7u){return mix(vec3(.050,.040,.034),vec3(.25,.205,.17),plate);}
 if(species==8u){
   // A Scots pine's upper trunk and limbs are bare orange; a black pine stays grey.
   let low=mix(vec3(.040,.032,.027),vec3(.28,.225,.18),plate);
   return mix(low,vec3(.44,.215,.10)*(.45+1.2*seen.a),smoothstep(.40,.62,up)*step(own,.62));
 }
 return vec3(.19,.15,.115)*(.45+1.1*seen.r);
}
fn leaf_green(c:vec3<f32>,own:f32,shade:f32)->vec3<f32>{
 // Young shoots at the surface are yellower, old leaves inside bluer and duller.
 let hue=clamp(own*.8+(shade-.6)*.5,0.,1.);
 return c*mix(vec3(.85,.91,.98),vec3(1.10,1.05,.88),hue);
}
/// A leaf in full sun mirrors the sky: it gets paler as it gets brighter, not greener.
/// Bark and autumn colours are left as they are.
fn sky_on_leaves(lit:vec3<f32>)->vec3<f32>{
 let lum=dot(lit,vec3(.3,.59,.11));
 return mix(lit,lum*vec3(1.03,1.,.91),.36*smoothstep(.05,.34,lum)*smoothstep(1.,1.15,lit.g/max(lit.r,.0001)));
}
/// The wood's own frame, from how the picture runs over it.
fn bark_normal(n:vec3<f32>,world:vec3<f32>,uv:vec2<f32>,tilt:vec2<f32>)->vec3<f32>{
 let a=dpdx(world);let b=dpdy(world);let u=dpdx(uv);let v=dpdy(uv);
 let across=cross(b,n)*u.x+cross(n,a)*v.x;let along=cross(b,n)*u.y+cross(n,a)*v.y;
 let k=max(max(dot(across,across),dot(along,along)),1e-12);
 return normalize(n+(across*tilt.x+along*tilt.y)/sqrt(k));
}
/// How deep a species' bark is: lime, maple, plane, chestnut, small leaves, ginkgo, false acacia.
const BARK_RELIEF=array<f32,7>(1.25,.85,.22,.95,.70,1.1,1.7);
const BARK_SIZE=array<f32,8>(1.,1.25,1.,.85,1.35,1.,.72,1.);
/// Where the sheet lies. It goes a whole number of times round a trunk, so that it shows no
/// seam, and stays about 60 cm wide on trees of any size. A birch's lies on its side.
fn bark_place(kind:u32,around:f32,high:f32,crown:f32,trunk:bool)->vec2<f32>{
 let size=BARK_SIZE[min(kind,7u)];
 let turns=select(1.,max(round(crown*.68*size),1.)*.5,trunk);
 return select(vec2(around*turns,high*select(.8,1.1,trunk)*size),vec2(high*1.6,around*.5),kind==7u);
}
/// Two places of the sheet, one or the other from hand to hand: no knot comes back above itself.
fn bark_seen(at:vec2<f32>,angle:f32,own:f32,mixed:f32,flat_:bool)->vec4<f32>{
 let one=textureSample(bark,bark_sampler,at+vec2(own*7.3,own*3.9));
 let two=textureSample(bark,bark_sampler,at*vec2(1.,.83)+vec2(own*5.1+.37,.53));
 let way=sin(angle+at.y*1.7+own*40.)+sin(angle*2.+1.3-at.y*2.9)*.8+(two.r-one.r)*1.5;
 return mix(one,two,smoothstep(-.18,.18,way)*step(1.5,mixed)*select(1.,0.,flat_));
}
/// The nearest plate of a plane's bark: how far its rim is, and its own number. wide go round.
fn bark_plate(p:vec2<f32>,wide:f32)->vec2<f32>{
 let i=floor(p-.5);let f=p-i;var d1=8.;var d2=8.;var own=0.;
 for(var y=0;y<2;y++){for(var x=0;x<2;x++){
  let g=vec2(f32(x),f32(y));var k=i+g;k.x-=wide*floor(k.x/wide);
  let r=g+vec2(hash12(k),hash12(k+vec2(17.3)))*.75+.125-f;let d=dot(r,r);
  if(d<d1){d2=d1;d1=d;own=hash12(k+vec2(5.1));}else if(d<d2){d2=d;}
 }}
 return vec2(sqrt(d2)-sqrt(d1),own);
}
/// kind is the species, or 7 for a birch. up goes from 0 at a trunk's foot to 1 where it forks,
/// n is the wood's own side before the bark's relief.
fn bark_colour(kind:u32,seen:vec4<f32>,at:vec2<f32>,up:f32,n:vec3<f32>,crown:f32)->vec3<f32>{
 // Ridges are weathered grey, furrows brown and dark.
 let ridge=array<vec3<f32>,8>(vec3(.270,.258,.222),vec3(.262,.252,.218),vec3(.25),vec3(.255,.235,.195),vec3(.222,.212,.186),vec3(.30,.29,.25),vec3(.272,.245,.190),vec3(.30,.275,.23))[min(kind,7u)];
 let deep=array<f32,8>(.90,.62,.5,.70,.45,.85,1.1,.9)[min(kind,7u)];
 let open_=clamp(mix(.62,smoothstep(.07,.60,seen.r),deep),0.,1.2);
 var c=mix(vec3(.044,.033,.023),ridge,open_)*(.88+.62*seen.a);
 if(kind==2u){
   // A plane sheds its bark in plates: olive grey, then ochre, then cream where it is fresh.
   let wide=max(round(crown*2.4),4.);let cell=bark_plate(vec2(at.x*.5*wide,at.y*4.4)+vec2(seen.a-.4)*.55,wide);
   let plate=mix(mix(vec3(.205,.20,.15),vec3(.335,.305,.215),step(.42,cell.y)),vec3(.53,.51,.40),step(.76,cell.y));
   c=plate*(.50+1.1*seen.a)*mix(.60,1.,smoothstep(.0,.10,cell.x));
   c=mix(c,vec3(.19,.18,.14)*(.35+1.2*seen.r),(1.-smoothstep(.0,.22,up))*.8);
 }
 // A birch is white with dark lines across, and black and cracked at its foot.
 if(kind==7u){c=mix(c,mix(vec3(.12,.10,.085),vec3(.80,.785,.73),smoothstep(.05,.18,seen.r+max(seen.a-.30,0.)*.7)),smoothstep(.02,.22,up+(seen.a-.4)*.12));}
 // Grey lichen in spots.
 c=mix(c,vec3(.36,.375,.30)*(.5+.6*seen.r),smoothstep(.62,.85,seen.a)*.45*step(up,.999)*select(1.,0.,kind==2u||kind==7u));
 // Green algae low on the side that the sun never dries: north is towards -z.
 let damp=(.22+.78*smoothstep(-.35,.65,-n.z))*(1.-smoothstep(.02,.62,up+(seen.r-.45)*.25))*select(.62,.30,kind==2u||kind==7u);
 c=mix(c,vec3(.125,.150,.055)*(.35+1.5*seen.r),damp);
 // Splashed earth at the foot, in the dark of the grass around it.
 return mix(vec3(.052,.042,.029)*(.6+.9*seen.r),c,smoothstep(-.006,.055,up+(seen.r-.45)*.03));
}
