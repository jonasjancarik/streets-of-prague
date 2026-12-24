// Street props (furniture_bins/props.rs), 20 bytes a vertex: its place as a share of the
// piece's reach (w, in 32nds of a metre), normal, square root of colour, and in alpha a print's
// slot or 128 and a material. They unpack to uv: at 0 or more, x is twice the slot plus the
// place across it and y is from the top; below 0, x is minus the material and y its number.
// Here powder_coat and scuffs hold the scans of assets/street-props/materials.py.
struct PropOut{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) color:vec4<f32>,@location(3) uv:vec2<f32>,@location(4) local:vec3<f32>,@location(5) depth:f32,@location(6) @interpolate(flat) edition:vec2<f32>,@location(7) near:vec3<f32>};
@vertex fn vs_prop(@location(0) at:vec4<f32>,@location(1) up:vec4<f32>,@location(2) paint:vec4<f32>,@location(3) t:vec2<f32>,@builtin(instance_index) index:u32)->PropOut{
 let p=at.xyz*at.w*32.;let n=up.xyz;let c=paint.xyz*paint.xyz;let id=round(paint.w*255.);
 let uv=vec2(select(2.*id+t.x,128.-id,id>127.5),t.y);
 var o:PropOut;let m=models[index];var w=vec4((m*vec4(p,1.)).xyz,1.);let still=w.xyz;
 o.edition=vec2(m[0].w+.05+.9*fract(dot(floor(m[3].xz*4.),vec2(.0713,.1137))),m[1].w);
 if(id>103.5&&id<120.){
    // Plants stir more the higher they reach. The clock starts again after 117 s, on a full swing.
    let t=m[1].w*.0537025;let gust=m[3].x*.7+m[3].z*.5+p.x*1.3;let h=clamp(p.y,0.,1.6);
    w=vec4(w.xyz+vec3(sin(t*29.+gust)+.5*sin(t*61.+gust*2.3+p.z*3.),0.,.7*sin(t*37.+gust*1.4+p.x*2.))*.009*h*h,1.);
 }
 var near=eye_offset(m,p,camera.eye.xyz)+(w.xyz-still);
 o.world=w.xyz;
 // Slots 9 and 70 lie on walls and shelters drawn elsewhere, whose own depth is off by about
 // a thousandth of the distance. Pulling them along the view line moves nothing on screen.
 if((uv.x>17.5&&uv.x<19.5)||(uv.x>139.5&&uv.x<143.5)){near*=.996;}
 o.near=near;o.clip=eye_clip(camera.view_projection,near,camera.eye.xyz);o.normal=(m*vec4(n,0.)).xyz;o.uv=uv;o.local=p;o.depth=o.clip.w;
 // How high this is over the ground (street_props.rs, sunk).
 var over=1.;if(m[2].w>0.){over=p.y-(floor(m[2].w)/250.-2.+(fract(m[2].w)-.5)*p.x+m[3].w*p.z);}
 o.color=vec4(c,over);return o;
}
/// Pixel rectangle of a print: sheet A holds portraits and notices, B landscapes and stickers,
/// and under them the cells of street-ads/details.py, plants.py and graves.py.
fn print_cell(slot:i32,design:i32)->vec4<f32>{
 // 124 and 125 with 128 added are the rule boards, two rows further down.
 if(slot>=252){return vec4(f32(512*(slot-252))+2.,7170.,508.,508.);}
 if(slot>=120){let i=slot-120;return vec4(f32(512*(i%4))+2.,f32(6144+512*(i/4))+2.,508.,508.);}
 if(slot>=104){let i=slot-104;return vec4(f32(512*(i%4))+2.,f32(4096+512*(i/4))+2.,508.,508.);}
 if(slot>=72){let i=(slot-72)%16;return vec4(f32(512*(i%4))+2.,f32(2048+512*(i/4))+2.,508.,508.);}
 if(slot<10||slot>=50){
    // Thirteen posters, then two old wall paintings.
    let i=select((design+5*(slot%10))%13,13+design%2,slot==70);
    return vec4(f32(409*(i%5))+2.,f32(604*(i/5))+2.,405.,600.);
 }
 if(slot<20){
    let i=(design+slot)%8;
    return vec4(f32(1024*(i%2))+2.,f32(483*(i/2))+2.,1020.,479.);
 }
 let i=(design+slot)%12;
 if(slot<40){return vec4(f32(4+170*i),1815.,160.,226.);}
 return vec4(f32(4+170*i),1938.,160.,104.);
}
fn print_sample(slot:i32,cell:vec4<f32>,uv:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>)->vec3<f32>{
 // Hold the filter footprint inside the print, or a distant poster takes in its neighbour.
 let foot=min(max(abs(dx),abs(dy))*.75+.5/cell.zw,vec2(.5));
 let b=(slot>=10&&slot<20)||(slot>=40&&slot<50);let sheet=vec2(2048.,select(2048.,8192.,b));
 let at=(cell.xy+clamp(uv,foot,1.-foot)*cell.zw)/sheet;
 let gx=dx*cell.zw/sheet;let gy=dy*cell.zw/sheet;
 if(b){return textureSampleGrad(relief,atlas_sampler,at,gx,gy).rgb;}
 return textureSampleGrad(atlas,atlas_sampler,at,gx,gy).rgb;
}
/// The small print of the street, with what it covers in alpha.
fn detail_sample(slot:i32,uv:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>)->vec4<f32>{
 let cell=print_cell(slot,0);let foot=min(max(abs(dx),abs(dy))*.75+.5/cell.zw,vec2(.5));
 let sheet=vec2(2048.,8192.);return textureSampleGrad(relief,atlas_sampler,(cell.xy+clamp(uv,foot,1.-foot)*cell.zw)/sheet,dx*cell.zw/sheet,dy*cell.zw/sheet);
}
/// What a pane shows of the other side of the street: sky over a stepped roof line, house
/// fronts with their windows, and the ground.
fn street_mirror(r:vec3<f32>,at:vec3<f32>,dark:f32)->vec3<f32>{
 let turn=atan2(r.z,r.x+.00001)*3.1+(at.x+at.z)*.021;let rise=r.y/max(length(r.xz),.001);
 let house=floor(turn);let tone=wear_noise(vec2(house*5.13,2.7));
 let roof=.62+.6*wear_noise(vec2(house*3.71,house*1.37+8.1));
 let sky=light.sky.xyz*mix(2.6,1.1,smoothstep(.1,.9,r.y));
 let bay=turn*6.;let floor_=rise*5.5+tone;
 let sharp=1.-smoothstep(.12,.6,fwidth(bay)+fwidth(floor_));
 let b=abs(fract(bay)-.5);let f=abs(fract(floor_)-.5);
 let window=(1.-smoothstep(.20,.25,b))*(1.-smoothstep(.27,.32,f))*sharp;
 let lamp=step(.70,wear_noise(vec2(floor(bay)*3.3,floor(floor_)*7.9)))*window*dark;
 // Fronts that face the sun are the brightest thing in the pane.
 let sunny=clamp(-dot(r.xz,light.sun.xz)*1.6,0.,1.)*smoothstep(.02,.12,rise-.10*tone);
 let front=(light.ground.xyz*.9+light.radiance.xyz*.30*sunny)*(.5+.6*tone)*(1.-.75*window)+vec3(.55,.36,.17)*lamp;
 let street=light.ground.xyz*.32;
 return mix(mix(street,front,smoothstep(-.10,-.05,rise)),sky,smoothstep(roof-.03,roof+.03,rise));
}
/// Rubble at a place on a wall (m): how far the next joint is, the direction towards it, and
/// which stone this is. Cells of 27 by 10 cm, shifted about and split along their bisectors.
fn stone(q:vec2<f32>,seed:vec2<f32>)->vec4<f32>{
   let size=vec2(.27,.105);let g=q/size;let home=floor(g);
   var best=9.;var mine=vec2(0.);var cell=vec2(0.);
   for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
      let id=home+vec2(f32(x),f32(y));let at=(id+stone_centre(id,seed)-g)*vec2(.62,1.);
      let d=dot(at,at);if(d<best){best=d;mine=at;cell=id;}
   }}
   var e=1.;var way=vec2(1.,0.);
   for(var y=-1;y<=1;y++){for(var x=-2;x<=2;x++){
      let id=cell+vec2(f32(x),f32(y));if(all(id==cell)){continue;}
      let at=(id+stone_centre(id,seed)-g)*vec2(.62,1.);
      let v=normalize(at-mine);let d=dot((at+mine)*.5,v)/length(v/vec2(.435,.105));
      if(d<e){e=d;way=normalize(v/vec2(.435,.105));}
   }}
   return vec4(e,atan2(way.y,way.x),cell);
}
fn stone_centre(id:vec2<f32>,seed:vec2<f32>)->vec2<f32>{
   var h=fract(vec3(id.xyx+seed.xyx)*vec3(.1031,.1030,.0973));h+=dot(h,h.yzx+33.33);let r=fract((h.xx+h.yz)*h.zy);
   return vec2(.5*abs(id.y-2.*floor(id.y*.5))+.12+.76*r.x-.25,.20+.60*r.y);
}
/// Four octaves, each turned, so that no lattice shows.
fn prop_fbm(p:vec2<f32>)->f32{
 var q=p;var sum=0.;var k=.5;
 for(var o=0;o<4;o++){sum+=k*wear_noise(q);q=vec2(.80*q.x-.60*q.y,.60*q.x+.80*q.y)*2.13+17.3;k*=.5;}
 return sum/.9375;
}
/// Material 12 writes roughness .5 for sound paint and up to 1 where it rusts first.
/// A negative number takes the hirer's colour instead of the vertex's.
fn uv_rust(v:f32)->f32{return clamp(abs(v)*2.-1.,0.,1.);}
/// Grime for props. The shared wear climbs half a metre, which buries small things.
fn prop_worn(c:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32,plastic:bool)->vec3<f32>{return worn(c,vec3(p.x,p.y*2.1,p.z),n,fine,plastic);}
/// One scanned substance: colour against its mean, roughness, and slope of the relief in the
/// piece's own axes.
struct Scan{tone:vec3<f32>,rough:f32,slope:vec3<f32>};
struct ScanSide{a:vec4<f32>,b:vec4<f32>};
fn scan_side(tile:i32,q:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>)->ScanSide{
 let sheet=vec2(2048.);let at=(vec2(f32(tile%4),f32(tile/4))*512.+32.+fract(q)*448.)/sheet;
 // No wider than the border round each tile.
 let k=448./sheet*min(1.,.055/max(1e-6,max(length(dx),length(dy))));
 var o:ScanSide;o.a=textureSampleGrad(powder_coat,finish_sampler,at,dx*k,dy*k);o.b=textureSampleGrad(scuffs,finish_sampler,at,dx*k,dy*k);return o;
}
/// From three sides, `size` metres to the tile, upright on walls.
fn scan(tile:i32,p0:vec3<f32>,lx0:vec3<f32>,ly0:vec3<f32>,size:f32)->Scan{
 let p=p0/size;let lx=lx0/size;let ly=ly0/size;
 let a=abs(normalize(cross(lx,ly)));var w=a*a*a*a;w=max(w-.02,vec3(0.));w=w/max(1e-6,w.x+w.y+w.z);
 var tone=vec4(0.);var slope=vec3(0.);let up=vec2(1.,-1.);
 if(w.x>0.){let s=scan_side(tile,p.zy*up,lx.zy*up,ly.zy*up);let g=1.-2.*s.b.xy;tone+=w.x*s.a;slope+=w.x*vec3(0.,g.y,g.x);}
 if(w.y>0.){let s=scan_side(tile,p.xz*up,lx.xz*up,ly.xz*up);let g=1.-2.*s.b.xy;tone+=w.y*s.a;slope+=w.y*vec3(g.x,0.,g.y);}
 if(w.z>0.){let s=scan_side(tile,p.xy*up,lx.xy*up,ly.xy*up);let g=1.-2.*s.b.xy;tone+=w.z*s.a;slope+=w.z*vec3(g.x,g.y,0.);}
 return Scan(tone.rgb*2.,tone.a,slope);
}
/// The normal over relief whose slope is given in the piece's own axes.
fn scan_normal(n:vec3<f32>,slope:vec3<f32>,lx:vec3<f32>,ly:vec3<f32>,wx:vec3<f32>,wy:vec3<f32>)->vec3<f32>{
 let r1=cross(wy,n);let r2=cross(n,wx);let det=dot(wx,r1);
 return normalize(abs(det)*n-sign(det)*(dot(slope,lx)*r1+dot(slope,ly)*r2)+n*1e-12);
}
/// The place on whichever face of a gravestone this is, different for each stone.
fn grave_face(p:vec3<f32>,n:vec3<f32>,at:vec2<f32>)->vec2<f32>{let a=abs(n);return select(select(p.xy,p.zy,a.x>a.z),p.xz,a.y>.7)+at*.31;}
/// Granite of gravestones: crystals of a few millimetres in the stone's own colour, black ones
/// quieter than grey. They melt into the mean before they are smaller than a pixel. Rain leaves
/// dust on level faces, and the foot is splashed. Old stones (0 polished to 1 weathered) grow dull.
fn gravestone(base:vec3<f32>,p:vec3<f32>,n:vec3<f32>,wide:f32,old:f32,at:vec2<f32>,f:array<f32,7>)->vec4<f32>{
 let q=grave_face(p,n,at);
 let near_=1.-smoothstep(.0012,.0050,wide);let mid=1.-smoothstep(.004,.016,wide);let dim=dot(base,vec3(.3,.55,.15));
 let grain=wear_noise(q*340.);let spar=wear_noise(q*vec2(170.,205.)+31.);let mica=smoothstep(.70,.76,wear_noise(q*290.+77.));
 let strong=mix(.35,1.,smoothstep(.02,.13,dim))*(1.-.45*smoothstep(.7,.95,old));
 var c=base*(1.+strong*(.70*(grain-.5)*near_+.85*(spar-.5)*mid));c=mix(c,base*.22+.004,mica*near_*strong*.85);
 c+=vec3(.030,.034,.040)*smoothstep(.80,.88,wear_noise(q*260.+9.))*near_*(1.-strong);
 c*=.90+.20*f[0];
 let level=smoothstep(.6,.95,n.y);let damp=f[1];
 let dust=options.x*(level*(.10+.35*old)+(1.-smoothstep(.0,.16,p.y))*.45+old*.35*smoothstep(.45,.75,damp));
 c=mix(c,vec3(.155,.145,.120),clamp(dust*(.6+.8*f[2]),0.,.85));
 // Lichen on the old ones only: pale crusts of a few centimetres, here and there an ochre one.
 let crust=f[3]+.35*(f[4]-.5);let spot=smoothstep(.60,.74,crust)*(.55+.45*grain)*old*old*options.x;
 c=mix(c,mix(vec3(.235,.24,.195),vec3(.26,.17,.055),smoothstep(.60,.70,wear_noise(q*2.3+5.))),.5*spot);
 // Soot and algae run down from the top and stay in the pores.
 c*=1.-.42*old*options.x*smoothstep(.42,.75,f[5]);
 return vec4(c,clamp(mix(.13,.80,old)+.9*dust+.3*spot,.1,.95));
}
/// A place on old outdoor paint: across level faces, down upright ones.
fn outdoor(p:vec3<f32>,n:vec3<f32>,at:vec3<f32>)->vec2<f32>{return select(vec2(p.x+p.z*1.3+at.x*.17,p.y),p.xz+at.xz*.17,abs(n.y)>.7);}
fn cloth(p:vec3<f32>,n:vec3<f32>)->vec2<f32>{let a=abs(n);return select(select(p.xy,p.zy,a.x>a.z),p.xz,a.y>.6);}
fn rubble_face(p:vec3<f32>,n:vec3<f32>)->vec2<f32>{let a=abs(n);let flat=a.y>.7;return vec2(select(select(p.x,p.z+.37,a.x>a.z),p.x,flat),select(p.y,p.z,flat));}
/// Cement, sand, granite, brick, corrugated card and chipboard: the scan, how many metres of
/// it, the strength of its relief and of its colour.
fn mineral(material:i32)->vec4<f32>{
    let kinds=array<vec4<f32>,19>(vec4(0.),vec4(0.),vec4(0.),vec4(0.),vec4(8.,.80,1.5,.95),vec4(0.),vec4(0.),vec4(0.),vec4(0.),vec4(0.),vec4(0.),vec4(0.),vec4(0.),vec4(0.),
       vec4(6.,.50,.9,1.15),vec4(7.,.20,2.6,.80),vec4(8.,.23,3.0,1.1),vec4(10.,.30,1.4,1.),vec4(11.,.34,2.,1.));
    return kinds[material];
}
/// Courses of 75 mm, stretcher and header by turns: where on the face, which brick, how far
/// along it and how long it is.
struct Bricks{u:f32,h:f32,brick:vec2<f32>,along:f32,wide:f32};
fn bricks(p:vec3<f32>,n:vec3<f32>,number:f32)->Bricks{
 let post=fract(number/.4+.01)<.25;let a=abs(n);let flat=a.y>.7;
 let u=select(select(p.x,p.z,a.x>a.z),p.x,flat)+select(0.,.18,post);let h=select(p.y,p.z,flat);
 let course=floor(h/.075);let shift=select(0.,select(.18,.12,post),fract(course*.5)>.25);
 let t=fract((u-shift)/.36)*.36;let header=t>.24;
 return Bricks(u,h,vec2(floor((u-shift)/.36)*2.+select(0.,1.,header),course),select(t,t-.24,header),select(.24,.12,header));
}
/// How much cover makes a leaf: less where the picture is small, or far plants would thin out.
fn leaf_edge(ux:vec2<f32>,uy:vec2<f32>)->f32{return mix(.46,.20,smoothstep(1.,7.,max(length(ux),length(uy))*508.));}
fn radiance_through(at:vec3<f32>,cloud:f32)->vec3<f32>{return light.radiance.xyz*cloud*source_sun_visibility(at,light.sun.xyz);}
/// Only what is cut out needs to look at its picture to cast a shadow.
// A petrol station's paint (material 28): four invented brands, each a main colour, a pale one,
// an accent and the white of its ceiling. y says which; below 0 it is lit from behind.
fn livery(which:f32,edition:f32)->vec3<f32>{
 let k=u32(edition)%4u;let part=u32(abs(which)*4.);
 let main_=array<vec3<f32>,4>(vec3(.50,.012,.016),vec3(.010,.066,.300),vec3(.012,.165,.060),vec3(.020,.021,.024));
 let bright=array<vec3<f32>,4>(vec3(.98,.60,.02),vec3(.055,.46,.80),vec3(.52,.66,.06),vec3(.92,.27,.012));
 if(part==0u){return main_[k];}if(part==2u){return bright[k];}
 return select(vec3(.80,.80,.77),vec3(.76,.77,.76),part==3u);
}
/// Whether a bar of a seven-segment figure is on (material 29). The bars are numbered from the
/// top clockwise and end with the middle one. Places 0 to 15 are the four prices on the totem,
/// 16 to 21 what the last customer paid, 22 to 25 the litres, 26 to 29 the price of a litre.
fn segment(code:i32,edition:f32)->bool{
 let place=code/7;let level=(i32(edition)/4)%7*20;
 let prices=array<i32,4>(3490+level,3410+level,3870+level,1690+level/2);
 let tens=array<i32,6>(1,10,100,1000,10000,100000);
 let lit=array<i32,10>(63,6,91,79,102,109,125,7,127,111);
 let litres=850+i32(fract(edition)*4870.);
 var v=prices[clamp(place/4,0,3)];var at=3-place%4;
 if(place>=26){v=prices[0];at=29-place;}else if(place>=22){v=litres;at=25-place;}
 else if(place>=16){v=(litres*(prices[0]/10)+5)/10;at=21-place;}
 // 30 to 33 number a pump's two sides: the design counts pumps in steps of 28.
 if(place>=30){v=i32(edition)/28*2+(place-30)/2+1;at=1-(place-30)%2;if(at==1&&v<10){return false;}}
 if(at>2&&v<tens[at]){return false;}
 return ((lit[(v/tens[at])%10]>>u32(code%7))&1)==1;
}
@fragment fn fs_prop_shadow(i:PropOut){
 // Nets are too fine to throw a shadow worth keeping.
 if(i.uv.x<-25.5){discard;}
 let ux=dpdx(i.uv);let uy=dpdy(i.uv);if(i.uv.x<143.5){return;}
 let slot=i32(floor((i.uv.x+.5)*.5));if((slot<104&&slot!=87&&slot!=80&&slot!=82)||(slot>=120&&slot<124)||(slot>=124&&i.uv.y<0.)){return;}
 if(detail_sample(slot,vec2(i.uv.x-2.*f32(slot),i.uv.y),ux,uy).a<select(.45,leaf_edge(ux,uy),slot>=104)){discard;}
}
/// The samples of the pixel a net covers: all of them but where it is thin or far away.
var<private> covered:u32=15u;
/// Covers a share of the samples, a different set in each pixel, so that nets fade evenly.
fn cover_samples(share:f32,at:vec2<f32>){
 let turn=fract(52.9829189*fract(dot(floor(at),vec2(.06711056,.00583715))));
 covered=dot(vec4<u32>(vec4(share)>fract(vec4(turn)+vec4(0.,.5,.25,.75))),vec4(1u,2u,4u,8u));
}
/// How much of a pixel `across` lies on strands `thick`, one every `apart`, seen `off` from the nearest.
fn strand(off:f32,thick:f32,apart:f32,across:f32)->f32{
 let near=clamp((min(off+across*.5,thick*.5)-max(off-across*.5,-thick*.5))/across,0.,1.);
 return mix(near,thick/apart,smoothstep(.45,.95,across/apart));
}
struct PropPixel{@location(0) colour:vec4<f32>,@builtin(sample_mask) samples:u32};
@fragment fn fs_prop(i:PropOut)->PropPixel{let colour=prop_colour(i);return PropPixel(colour,covered);}
fn prop_colour(i:PropOut)->vec4<f32>{
 var n=normalize(i.normal);let v=normalize(-i.near);let wx=dpdx(i.near);let wy=dpdy(i.near);var slope=vec3(0.);
 let gn=normalize(view_normal(n));let derivatives=max(abs(dpdx(gn)),abs(dpdy(gn)));let gr=max(max(derivatives.x,derivatives.y),derivatives.z);
 let lx=dpdx(i.local);let ly=dpdy(i.local);let ux=dpdx(i.uv);let uy=dpdy(i.uv);
 let fine=1.-smoothstep(.04,.25,length(abs(lx)+abs(ly)));
 let dark=options.z;
 if(i.color.w<-.012){discard;}
 var c=i.color.rgb;var glow=vec3(0.);var leaf=0.;var rough=.8;var glass=0.;var metal=0.;
 let printed=i.uv.x>-.5;let p=i.local;var material=select(i32(round(-i.uv.x)),0,printed);
 var finish=abs(i.uv.y);let yard=material==30;let coated=material==28;let plain=c;
 if(material==28){c*=livery(i.uv.y,i.edition.x);material=select(1,6,i.uv.y<0.);finish=select(.42,.95,i.uv.y<0.);}
 else if(yard){material=4;}
 var slot=select(-1,i32(floor((i.uv.x+.5)*.5)),printed);
 var uv=vec2(i.uv.x-2.*f32(slot),i.uv.y);
 if(slot>=124&&uv.y<0.){slot+=128;uv.y+=1.;}
 // Broad change over a metre or two, different for each piece.
 let broad_q=vec2(p.x+p.z*1.3,p.y)+i.world.xz*.17;
 // Direct3D's compiler writes out every call, and with each material asking for its own noise
 // and scans the game took a minute longer to start. So the materials first say where they
 // want them, one loop fetches them all, and further down each finds its own in f and s1, s2.
 var at:array<vec2<f32>,7>;var wants=0;
 var scan_at:array<vec4<f32>,2>;var tiles=vec2(-1);
 var own=0.;var other=0.;var rubble=vec4(0.);
 if(printed){
    if(slot>=120&&slot<124){
       let q=grave_face(p,n,i.world.xz);wants=7;at[6]=(p.xy+i.world.xz*.7)*vec2(11.,17.);
       at[0]=q*1.9;at[1]=vec2(q.x*7.,q.y*1.6)+3.;at[2]=q*9.;at[3]=q*21.+i.world.xz;at[4]=q*2.6+7.;at[5]=vec2(q.x*5.,q.y*.55)+11.;
    }else if(slot==87||slot==103){tiles.x=9;scan_at[0]=vec4(p,.20);
    }else if(slot>=72&&(slot<104||slot>=252)){
       tiles.x=2;scan_at[0]=vec4(p+i.world.xzx*.01,.95);wants=2;at[0]=broad_q*1.9;at[1]=broad_q*7.;
    }
 }else if(material==1||material==2){
    tiles.x=material-1;scan_at[0]=vec4(p,select(.8,.42,material==2));wants=material-1;at[0]=broad_q*3.1;
 }else if(material==20){
    tiles=vec2(12,13);scan_at[0]=vec4(p,.30);scan_at[1]=vec4(p+i.world.xzx*.03,.38);
    wants=2;at[0]=broad_q*6.;at[1]=vec2(broad_q.x*11.,broad_q.y*3.);
 }else if(material==12||material==25){
    let q=outdoor(p,n,i.world);tiles=vec2(0,select(5,-1,material==25&&i.uv.y<0.));scan_at[0]=vec4(p,.8);scan_at[1]=vec4(p,.45);
    wants=select(5,6,material==12&&i.uv.y<0.);at[0]=q*4.1+i.world.xz*.07;at[1]=q*19.+7.;at[2]=vec2(q.x*17.,q.y*.8);at[3]=q*2.7+31.;at[4]=q*13.+3.;at[5]=vec2(q.x*15.,q.y*3.6)+53.;
 }else if(material==4||(material>=14&&material<=18)){
    let kind=mineral(material);tiles.x=i32(kind.x);scan_at[0]=vec4(p,kind.y);
    wants=select(1,2,material==17);at[0]=broad_q*2.7;at[1]=vec2((p.x+p.z)*5.,2.7);
    if(yard){let q=p.xz+fract(i.edition.x)*vec2(41.,67.);wants=4;at[0]=q*.9;at[1]=q*2.3+9.;at[2]=q*vec2(5.,1.1)+3.;at[3]=q*11.+5.;}
 }else if(material==19){tiles.x=3;scan_at[0]=vec4(p,.26);wants=1;at[0]=broad_q*4.+n.xz;
 }else if(material==5||material==11){
    tiles=vec2(2,6);scan_at[0]=vec4(p+i.world.xzx*.01,.95);scan_at[1]=vec4(p,.055);wants=1;at[0]=broad_q*1.9;
 }else if(material==22){
    let upright=i.uv.y<.65;let q=vec2(select(p.y+p.z,p.x+p.z,upright),select(p.x,p.y,upright))+i.world.xz*.31;
    wants=4;at[0]=q*vec2(9.,2.6);at[1]=q*1.7+5.;at[2]=q*vec2(14.,5.)+3.;at[3]=vec2(q.x*38.,q.y*2.1);
 }else if(material==23){
    let w=bricks(p,n,i.uv.y);own=wear_noise(w.brick*vec2(3.17,5.71)+i.world.xz*.37);
    tiles.x=8;scan_at[0]=vec4(p+vec3(own,own*1.7,own*.6),.42);
    let q=vec2(w.u+p.z*.7,w.h)+i.world.xz*.23;wants=4;at[0]=vec2(w.u,w.h)*6.;at[1]=q*vec2(5.,2.2);at[2]=q*vec2(7.,1.);at[3]=q*11.;
 }else if(material==24){
    let w=rubble_face(p,n);let bend=vec2(wear_noise(w*vec2(9.,13.)),wear_noise(w*vec2(11.,13.)+7.))-.5;
    rubble=stone(w+bend*vec2(.020,.010),vec2(fract(i.edition.x)*61.,3.));
    own=wear_noise(rubble.zw*vec2(3.1,5.3)+.5);other=wear_noise(rubble.zw*vec2(6.1,3.7)+2.5);
    tiles.x=8;scan_at[0]=vec4(p+vec3(own*2.,own,own*1.3),.62);
    let q=w+i.world.xz*.23;wants=5;at[0]=vec2(w.x*5.,w.y*46.)+own*9.;at[1]=vec2(w.x,w.y*3.)*8.+other*5.;at[2]=w*13.;at[3]=q*vec2(7.,1.);at[4]=q*6.;
 }else if(material==13){
    let q=cloth(p,n);tiles.x=9;scan_at[0]=vec4(p,.20);
    wants=5;at[0]=vec2(q.x*160.,q.y*24.);at[1]=vec2(q.x*24.,q.y*160.);at[2]=q*3.1+i.world.xz*.1;at[3]=vec2((p.x+p.z)*3.7,1.3);at[4]=q*6.+4.;
 }else if(material==10){tiles.x=2;scan_at[0]=vec4(p,.5);
 }else if(material==27){
    let q=grave_face(p,n,i.world.xz);wants=6;
    at[0]=q*1.9;at[1]=vec2(q.x*7.,q.y*1.6)+3.;at[2]=q*9.;at[3]=q*21.+i.world.xz;at[4]=q*2.6+7.;at[5]=vec2(q.x*5.,q.y*.55)+11.;
 }
 var f:array<f32,7>;for(var k=0;k<wants;k++){f[k]=prop_fbm(at[k]);}
 var found:array<Scan,2>;for(var k=0;k<2;k++){if(tiles[k]>=0){found[k]=scan(tiles[k],scan_at[k].xyz,lx,ly,scan_at[k].w);}}
 let s1=found[0];let s2=found[1];
 // How much grime goes over it at the end, how steep, and whether on plastic.
 var grime=vec3(0.,1.,0.);
 if(printed){
    let design=i32(i.edition.x);
    let led=slot>=50&&slot<60;
    var paint:vec3<f32>;
    if(led){
       // A new campaign rolls up every nine seconds.
       let t=i.edition.y/9.;let roll=uv.y+smoothstep(.93,1.,fract(t));
       let shown=design+4*(slot-50)+i32(floor(t))+select(0,1,roll>1.);
       paint=print_sample(slot,print_cell(50,shown),vec2(uv.x,fract(roll)),ux,uy);
    }else{
       paint=print_sample(slot,print_cell(slot,design),uv,ux,uy);
    }
    if(slot>=120&&slot<124){
       // An inscription in the stone it stands on: gilt, painted white or only cut in, and
       // from slot 123 the Jewish ones. A quarter of a cell is one plate; which of the twelve it
       // shows depends on the piece, so that one row differs from the next. On weathered stone
       // it is stored a whole cell further down.
       let worn_=uv.y<0.;let part=i32(step(.5,uv.x))+2*i32(step(.5,fract(uv.y)));let jewish=slot==123;
       var plate=select((part*5+design+slot)%12,12+part,jewish);
       // The two that end before 1931 aren't for polished stones.
       if(slot<122&&!worn_&&(plate==8||plate==9)){plate-=6;}
       let origin=vec2(f32(512*(plate/4)+2+254*(plate%2)),f32(6146+254*((plate%4)/2)));
       let foot=min(max(abs(ux),abs(uy))*1.5+.5/254.,vec2(.5));let place=clamp(fract(uv*2.),foot,1.-foot);let k=vec2(508.,508.)/vec2(2048.,8192.);
       let away=textureSampleGrad(relief,atlas_sampler,(origin+place*254.)/vec2(2048.,8192.),ux*k,uy*k).a;
       let texel=max(length(ux),length(uy))*508.;let soft=clamp(texel*.075,.015,.42);
       let way=select(slot-120,select(0,2,part<2),jewish);let old=select(select(.05,.40,way==2),select(.40,.95,way==2),worn_);let dark=smoothstep(.10,.16,dot(c,vec3(.3,.55,.15)));
       let wide=length(abs(lx)+abs(ly));let s=gravestone(c,i.local,n,wide,old,i.world.xz,f);c=s.rgb;rough=s.a;
       // Letters lose their gilt and weather away from below.
       let lost=smoothstep(.55,.80,f[6]+select(.0,.10,way==2)+select(0.,.05,jewish&&part<2));
       let ink=smoothstep(.5-soft,.5+soft,away)*(1.-select(.55,.70,way==2)*lost*options.x);
       if(way==0){c=mix(c,vec3(.60,.38,.095),ink);rough=mix(rough,.34,ink);metal=.75*ink;}
       else if(way==1){c=mix(c,mix(vec3(.60,.60,.57),vec3(.018),dark),ink);rough=mix(rough,.6,ink);}
       else{c*=1.-.80*ink;rough=mix(rough,.9,ink);}
    }else if(slot>=104&&slot<252){
       // Leaves and flowers. Both sides carry the normal of the whole plant, which rounds it.
       // A card seen along its edge would be a bright line, so it thins out first.
       let across=abs(dot(normalize(cross(wx,wy)),v));
       var d=detail_sample(slot,uv,ux,uy);if(slot==127){let q=fract(uv*2.)-.5;d.a*=1.-smoothstep(.30,.50,length(q)+.16*(wear_noise(uv*23.)-.5));}if(d.a<leaf_edge(ux,uy)+select(.8*(1.-smoothstep(.30,.62,across)),0.,slot==124||slot>125)){discard;}
       let green=smoothstep(-.02,.05,d.g-max(d.r,d.b)*.97);let own=wear_noise(i.world.xz*1.7+i.local.y);
       // Each garden has its own roses, rhododendrons and hydrangeas.
       let petal=select(smoothstep(.06,.22,d.r-d.g),smoothstep(.25,.55,(d.r-d.g)/(d.r+.01)),slot==110);let kind=u32(i.edition.x/3.)%5u;
       if(petal>0.&&(slot==108||slot==109||(slot==110&&kind!=0u))){
          let roses=array<vec3<f32>,5>(vec3(.62,.03,.04),vec3(.90,.36,.42),vec3(.95,.80,.55),vec3(.93,.92,.86),vec3(.95,.45,.20));
          let bells=array<vec3<f32>,5>(vec3(.88,.20,.38),vec3(.50,.22,.62),vec3(.92,.86,.88),vec3(.80,.10,.16),vec3(.70,.32,.62));
          let heads=array<vec3<f32>,5>(vec3(.90,.55,.62),vec3(.42,.48,.85),vec3(.92,.92,.84),vec3(.62,.42,.78),vec3(.85,.30,.45));
          let tone=select(select(heads[kind],bells[kind],slot==108),roses[kind],slot==110);
          let light_=select(min(d.r*1.9+.06,1.05),dot(d.rgb,vec3(.4,.3,.3))*1.95,slot!=110);
          d=vec4(mix(d.rgb,tone*light_,petal*.94),d.a);
       }
       c*=d.rgb*(.86+.28*own);
       // Leaves face every way, so no one highlight lies on the bush.
       let jitter=vec3(wear_noise(uv*vec2(41.,37.)),wear_noise(uv*vec2(33.,45.)+7.),wear_noise(uv*vec2(39.,31.)+13.))-.5;
       n=normalize(n+jitter*select(1.1,0.,slot==112||slot==119)*(1.-smoothstep(4.,14.,max(length(ux),length(uy))*508.)));
       // Frost takes the flowers and turns what dies back to straw; evergreens go duller.
       let evergreen=slot<108||slot==117||slot==124||slot==126;let cold=options.w;
       let straw=dot(d.rgb,vec3(.3,.55,.15))*vec3(1.05,.80,.50)*i.color.rgb;
       c=mix(c,select(straw,c*vec3(.95,.86,.80),evergreen),cold*select(1.,.6,evergreen));
       rough=select(.80,.62,slot==104||slot==107||slot==108||slot==117);leaf=.55*mix(.6,1.,green)*(1.-.6*cold);
    }else if(slot==87||slot==103){
       // Washing and rugs: drawn pale where they are to take a colour, cut out along the seams.
       let d=detail_sample(slot,uv,ux,uy);if(slot==87&&d.a<.5){discard;}
       let s=s1;c*=d.rgb*s.tone;slope=s.slope*.35;rough=.92;
    }else if(slot>=72){
       // From 88 on, the same cells cover a whole face; below, they are pasted on one.
       // Paint, plates and paper over the surface whose colour the vertex carries. Leaves and
       // torn paper have an outline of their own instead.
       // Six scribbles share a cell. Each piece carries its own one, and two in five carry none.
       let sprayed=(slot%16)==14||(slot%16)==15;var at=uv;
       if(sprayed){
          let place=clamp(floor(uv*vec2(2.,3.)),vec2(0.),vec2(1.,2.));let mark=(i32(place.x)+2*i32(place.y)+design*5+design/7+slot)%6;
          at+=(vec2(f32(mark%2),f32(mark/2))-place)*vec2(.5,.336);
       }
       var d=detail_sample(slot,at,ux,uy);if(sprayed&&(design*13+slot/16)%5<2){d.a=0.;}
       if((slot==80||slot==82)&&d.a<.45){discard;}
       if(slot<88&&d.a<.03){discard;}
       let s=s1;c*=mix(vec3(1.),s.tone,1.2);slope=s.slope*1.4;
       c=mix(c,prop_worn(c,p,n,fine,true),.6*options.x);
       // Spray keeps its colour; the sun takes some of it, and grime goes over all.
       let sun=.35*smoothstep(.35,.75,f[0]);
       let print=mix(d.rgb,vec3(dot(d.rgb,vec3(.3,.55,.15)))*.9+.05,sun)*(.86+.2*f[1]);
       let covers=select(d.a,1.,slot==80||slot==82||slot>=252);c=mix(c,print,covers);
       rough=mix(clamp(s.rough,.3,.9),select(.42,.7,slot==80||slot==82),covers);
       if(slot==83){c=vec3(.010);glow=d.rgb*mix(.75,.60,dark);rough=.12;glass=1.;slope=vec3(0.);}
       else if(slot<74){glass=1.;rough=.1;slope=vec3(0.);}
    }else if(slot==71){
       // Today's menu, in chalk that a sleeve has dragged and the rain has spotted.
       let foot=min(max(abs(ux),abs(uy))*.75+.002,vec2(.5));
       let at=vec2(.5+.25*f32(design%2)+.25*(8./512.+clamp(uv.x,foot.x,1.-foot.x)*496./512.),.75+.25*(8./512.+clamp(uv.y,foot.y,1.-foot.y)*496./512.));
       let chalk=textureSampleGrad(powder_coat,finish_sampler,at,ux*vec2(.242),uy*vec2(.242)).rgb;
       let place=i.world.xz*.37;let wiped=smoothstep(.50,.92,wear_noise(uv*vec2(3.1,2.3)+place));let spots=smoothstep(.80,.88,wear_noise(uv*vec2(58.,80.)+place))*smoothstep(.35,1.,uv.y);
       c=chalk*chalk*mix(1.,.55,.6*wiped)+vec3(.012)*wiped;c*=1.-.5*spots;c=mix(c,vec3(.085,.075,.062),.5*smoothstep(.86,1.02,uv.y+.06*wear_noise(uv.xx*vec2(19.,3.)+place)));rough=.9;
    }else if(led){
       c=vec3(.012);glow=paint*mix(.62,.55,dark);rough=.12;glass=1.;
    }else if(slot<10){
       // Tubes behind the paper: a little brighter by the lamps than in the corners.
       let tubes=.86+.14*cos((uv.y-.5)*18.85)*(1.-2.*abs(uv.x-.5));
       c*=paint*.93;glow=paint*i.color.rgb*(.55*dark*tubes);rough=.1;glass=1.;
       // The frame stands proud of the paper and shades its edges.
       let rim=min(min(uv.x,1.-uv.x)*1.2,min(uv.y*.7,(1.-uv.y)*1.75));c*=.55+.45*smoothstep(0.,.05,rim);
    }else if(slot<20){
       c*=paint*(1.-.10*wear_noise(uv*vec2(5.,3.)+f32(design)));rough=.46;
       if(slot>=15){
          let across=.62+.38*cos((fract(uv.x*3.)-.5)*5.);
          glow=paint*vec3(1.,.86,.64)*(dark*across*mix(.95,.22,smoothstep(0.,.95,uv.y)));
       }
    }else if(slot==70){
       // Ninety years of weather: chalky, washed out down the wall and gone in patches.
       let rain=wear_noise(vec2(i.world.x*1.3+i.world.z*1.7,i.world.y*.18));let gone=wear_noise(vec2(i.world.x+i.world.z*1.2,i.world.y)*.9+f32(design));
       let grey=vec3(dot(paint,vec3(.3,.55,.15)));
       c=mix(mix(grey,paint,.72),vec3(.46,.42,.34),clamp(.12+.5*smoothstep(.45,.85,gone)+.25*rain,0.,.85))*.86;rough=.95;
       let edge=min(min(uv.x,1.-uv.x),min(uv.y,1.-uv.y));
       if(edge<.05*wear_noise(uv*vec2(23.,31.)+f32(design))){discard;}
    }else{
       // Pasted paper cockles, yellows and catches the rain.
       let q=i.local.xy*vec2(1.,1.)+vec2(i.local.z*1.7,0.);
       let crease=wear_noise(q*26.)-.5;let damp=wear_noise(vec2(q.x*7.,q.y*1.3)+4.7);
       c*=paint*(1.+.16*crease*fine)*mix(vec3(1.),vec3(.80,.74,.62),.65*smoothstep(.55,.95,damp));
       rough=.86;
       if(slot<40||slot>=60){
          // Every sheet has its own age: bleached by the sun, and torn in from the edges down
          // to white pulp and then to whatever was pasted below.
          let age=fract(f32(design%64)*.618+f32(slot)*.371);
          c=mix(c,vec3(dot(c,vec3(.3,.55,.15)))*vec3(1.08,1.04,.92)+.05,.55*age*age);
          let edge=min(min(uv.x,1.-uv.x)*.6,min(uv.y,1.-uv.y)*.85);
          let at=uv*vec2(6.,8.5)+vec2(f32(slot)*3.7,f32(design%31)*1.9);
          let torn=.30*age*smoothstep(.52,.92,wear_noise(at*.45))+.012*(wear_noise(at*5.)-.4);
          if(edge<torn){discard;}
          let pulp=torn+.002+.013*pow(wear_noise(at*3.),2.);
          if(torn>.012){c=mix(mix(c,vec3(.50,.47,.41),.8),c,smoothstep(pulp,pulp+.003,edge));}
       }
    }
 }else{
    rough=finish;
    if(material==1||material==2){
       metal=f32(material-1);
       let s=s1;
       c*=mix(vec3(1.),s.tone,select(.75,1.,material==2));slope=s.slope*select(.8,1.6,material==2);
       rough=clamp(rough+(s.rough-.45)*select(.5,1.3,material==2),.2,.95);
       if(material==2){
          // Zinc dulls to a white bloom where water stands, and keeps its shine where hands go.
          let bloom=smoothstep(.45,.8,f[0])*options.x;c=mix(c,vec3(.36,.37,.37),.45*bloom);rough=mix(rough,.8,.7*bloom);metal=1.-.6*bloom;
       }
       grime=vec3(.6,2.1,0.);
       if(coated){
          // Lacquered sheet: smoother than painted steel, washed by rain that leaves faint runs.
          c=mix(c,plain*livery(i.uv.y,i.edition.x),.70);slope*=.3;grime.x=.18;rough=mix(rough,.36,.5);
          let run=wear_noise(vec2((p.x+p.z)*19.,p.y*.8)+i.world.xz*.13);c*=1.-.24*options.x*smoothstep(.52,.92,run)*(1.-abs(n.y));
          // The ceiling takes its light from the concrete below, sunlit by day and lit by its own lamps at night.
          if(i.uv.y>.75&&n.y<-.6){glow=c*(vec3(.96,1.,1.05)*light.radiance.y*.072+vec3(.23,.222,.20)*dark);}
       }
    }else if(material==20){
       // Stainless sheet, brushed round the barrel, then scratched and dulled by handling.
       metal=1.;let brushed=s1;let marks=s2;
       c*=mix(vec3(1.),brushed.tone,.9)*mix(vec3(1.),marks.tone,.8);slope=brushed.slope*1.5+marks.slope*2.;
       let handled=options.x*smoothstep(.35,.70,f[0]);
       rough=clamp(rough+(brushed.rough-.45)*.7+(marks.rough-.45)*1.1+.16*handled,.18,.92);
       // Dried beer and cellar dirt in the hollows and at the foot.
       let stain=options.x*(.55*smoothstep(.52,.80,f[1])+.35*(1.-smoothstep(0.,.10,p.y)));
       c=mix(c,vec3(.10,.088,.070),.6*stain);rough=mix(rough,.85,.7*stain);metal=1.-.75*stain;
    }else if(material==12||material==25){
       // Old outdoor paint: chalked, streaked by rain, rusting from its edges and joints.
       // A level face takes the pattern across it; rain only runs down upright ones.
       let level=abs(n.y)>.7;
       let firms=array<vec3<f32>,5>(vec3(.60,.17,.015),vec3(.62,.36,.02),vec3(.035,.13,.30),vec3(.05,.19,.09),vec3(.30,.31,.30));
       // 25 is a garage door: old oil paint, or below 0 the finish of a new sectional one.
       let garage=material==25;
       if(garage){
          let old=array<vec3<f32>,7>(vec3(.27,.25,.20),vec3(.085,.040,.024),vec3(.050,.105,.065),vec3(.20,.22,.22),vec3(.17,.042,.026),vec3(.085,.13,.17),vec3(.42,.37,.25));
          let fresh=array<vec3<f32>,5>(vec3(.66,.66,.63),vec3(.040,.044,.049),vec3(.075,.040,.024),vec3(.36,.37,.37),vec3(.20,.105,.045));
          let which=u32(i.edition.x);c*=select(old[which%7u],fresh[which%5u],i.uv.y<0.);
       }else if(i.uv.y<0.){c*=firms[u32(i.edition.x)%5u];}
       let q=outdoor(p,n,i.world);let run=q.x;
       let gone=uv_rust(i.uv.y);let tint=i.uv.y<0.&&!garage;let fresh_=garage&&i.uv.y<0.;
       let broad=f[0];let crisp=f[1];
       let streak=select(f[2]*wear_noise(vec2(run*5.,q.y*.35)+3.1),.3*wear_noise(q*4.),level);
       // Sun and rain: the colour chalks and runs.
       let chalk=select(.18+.30*wear_noise(q*1.3+11.),.05,fresh_);
       c=mix(c,vec3(dot(c,vec3(.33)))*1.15+.02,chalk);
       c*=mix(1.,.88+.24*(broad-.5)-.34*smoothstep(.25,.6,streak),select(1.,.3,fresh_));
       // Scratches down to primer and steel, longer where things are dragged and tipped.
       let slant=vec2(q.x*.94+q.y*.34,q.y*.94-q.x*.34);let steep=vec2(q.x*.5+q.y*.87,q.y*.5-q.x*.87);
       let mark=abs(wear_noise(vec2(slant.x*1.6,slant.y*58.))-.5);let mark_=abs(wear_noise(vec2(steep.x*2.1,steep.y*71.)+5.)-.5);
       let scored=select(0.,1.-smoothstep(.0,.026,min(mark,mark_)),tint)*smoothstep(.60,.80,f[3]+.26*gone)*fine;
       c=mix(c,vec3(.33,.31,.29),.75*scored*options.x);
       // Rust starts at edges, seams and the floor line; its rim is crisp, with a stain around it.
       let front=gone*1.05+(broad-.5)*1.15+(crisp-.5)*.55;
       let rust=select(smoothstep(.62,.68,front)*options.x,0.,fresh_);let halo=select(smoothstep(.40,.64,front)*options.x,0.,fresh_);
       c=mix(c,c*vec3(.62,.42,.30),.65*halo);
       let coat=s1;c*=mix(vec3(1.),coat.tone,.55);slope=coat.slope;
       rough=clamp(abs(i.uv.y)*.2+.36+.18*chalk+.4*(coat.rough-.45),.25,.95);
       if(rust>0.){
          let s=s2;let deep=smoothstep(.45,.75,f[4]);
          c=mix(c,mix(vec3(.135,.058,.026),vec3(.050,.027,.018),deep)*s.tone,rust);rough=mix(rough,s.rough,rust);
          // Rust swells, so the sound paint stands off round it.
          slope=mix(slope,s.slope*3.+(s.tone-1.)*.12,rust);
       }
       if(tint){
          // Splashes of mortar and plaster dust from the last site.
          // They run down the side in thin films; the rim is rubbed clean of them.
          let film=smoothstep(.62,.84,f[5])*smoothstep(.45,.8,wear_noise(q*1.1+2.));
          let splash=select(film,0.,level)*(1.-smoothstep(.80,1.02,p.y));
          c=mix(c,vec3(.27,.255,.225),.55*splash);rough=mix(rough,.95,splash);
       }
    }else if(material==3){glass=1.;
    }else if(material==4||(material>=14&&material<=18)){
       // Cement, sand, granite, brick, corrugated card and chipboard.
       let kind=mineral(material);let s=s1;
       c*=mix(vec3(1.),s.tone,kind.w);slope=s.slope*kind.z;rough=s.rough;
       c*=.80+.40*f[0];
       if(yard){
          // A station's concrete: each field cast on its own day, polished by tyres, spotted with
          // oil and diesel where cars stand.
          let grey=mix(1.,.62+.62*fract(i.edition.x*7.3),.35);
          let stood=smoothstep(.44,.66,f[0]);let oil=smoothstep(.58,.84,f[1]+.16*(f[3]-.5))*mix(.18,1.,stood);let tyres=smoothstep(.42,.72,f[2]);
          let spots=smoothstep(.68,.74,f[3])*.6*stood;
          c*=grey*(1.-.20*tyres)*(1.-.10*stood);c=mix(c,vec3(.050,.044,.036),options.x*clamp(.60*oil+.40*spots,0.,.8));
          rough=mix(rough,.42,.6*oil);grime.x=.4;
       }else if(material==17){
          // Card drinks from the pavement: a dark foot with a crisp tide mark.
          let tide=p.y-.05-.10*f[1];let wet=1.-smoothstep(-.02,.006,tide);
          c*=mix(vec3(1.),vec3(.52,.45,.38),wet);c=mix(c,c*.7,1.-smoothstep(0.,.008,abs(tide-.002)));
       }else if(material!=14){grime.x=select(1.,.6,material==15);}
    }else if(material==19){
       // Feet pressed from shredded tyres: crumbs of colour, dust in every pore.
       let s=s1;c*=s.tone;slope=s.slope*1.8;rough=s.rough;
       let dust=options.x*clamp(.25+.5*f[0]+.35*n.y,0.,1.);c=mix(c,vec3(.12,.112,.10),.26*dust);
       grime=vec3(.22,2.1,1.);
    }else if(material==5||material==11){
       if(material==11){
          // Household bins: mixed waste, paper, plastics or kitchen waste.
          let bins=array<vec3<f32>,6>(vec3(.022,.024,.026),vec3(.03,.032,.034),vec3(.022,.024,.026),vec3(.018,.075,.27),vec3(.70,.42,.02),vec3(.11,.055,.028));
          c*=bins[u32(i.edition.x)%6u];
       }
       // Moulded plastic: a fine grain from the mould, streaks, and pale scars where it was knocked.
       let s=s1;let grain=s2;
       let grey=dot(c,vec3(.3,.55,.15));
       c*=mix(vec3(1.),s.tone,1.5);
       c=mix(c,vec3(grey)*1.3+c*.6+.03,.34*smoothstep(1.12,1.36,s.tone.g)*options.x);
       // The sun takes the colour from the top down, unevenly.
       let sun=options.x*clamp(.55*smoothstep(.35,.75,f[0])+.45*smoothstep(-.1,.9,n.y),0.,1.);
       c=mix(c,c*.72+vec3(grey)*.42+.018,.6*sun);
       slope=s.slope*2.+grain.slope*.16;rough=clamp(s.rough+(abs(i.uv.y)-.5)*.6+.14*sun,.18,.98);
       let kept=1.-.5*smoothstep(.18,.55,c.g);
       grime=vec3(.7*kept,2.1,1.);
    }else if(material==6){glow=c*finish*select(dark,mix(.34,1.,dark),coated&&i.uv.y<-.75);rough=.4;
    }else if(material==29){
       if(!segment(i32(floor(abs(i.uv.y)*256.)),i.edition.x)){discard;}
       // Diodes shine by day as well; the pump's own figures are dark on a pale field.
       if(i.uv.y>0.){glow=c*mix(1.5,.8,dark);}rough=.4;
    }else if(material==7){
       // Timber. The number gives the way of the grain: .8 along x (.9 where it bends), .5 upright, .2 along z.
       let along=select(select(p.z,p.y,i.uv.y>.35),p.x,i.uv.y>.65);
       let across=select(select(p.x+p.y*1.7,p.x+p.z*1.7,i.uv.y>.35),select(p.z,0.,i.uv.y>.85)+p.y*1.7,i.uv.y>.65);
       let board=wear_noise(vec2(floor(across*4.4)*7.3,1.7)+i.world.xz*.013);
       let wave=across+.012*wear_noise(vec2(along*2.1,across*9.+board*40.));
       let rings=wear_noise(vec2(wave*46.,along*.7+board*30.));let fibre=wear_noise(vec2(across*230.,along*5.));
       let knot=smoothstep(.86,.97,wear_noise(vec2(across*13.+board*17.,along*3.1)));
       // The scan runs along the board, each board from another place in it.
       let axis=select(select(vec3(0.,0.,1.),vec3(0.,1.,0.),i.uv.y>.35),vec3(1.,0.,0.),i.uv.y>.65);
       let side=select(select(vec3(1.,1.7,0.),vec3(1.,0.,1.7),i.uv.y>.35),vec3(0.,1.7,1.),i.uv.y>.65);
       let lay=vec2(1./.9,1./.42);let s=scan_side(4,vec2(along,across)*lay+board*vec2(3.7,5.3),vec2(dot(axis,lx),dot(side,lx))*lay,vec2(dot(axis,ly),dot(side,ly))*lay);
       slope=2.6*((1.-2.*s.b.x)*axis-(1.-2.*s.b.y)*side)+axis*0.;
       c*=(.74+.34*board)*(.90+.16*rings+.06*(fibre-.5)*fine)*pow(s.a.rgb*2.,vec3(1.6));
       c=mix(c,c*vec3(.42,.33,.26),knot*fine);
       // Rained on for a season or two: silver, with grey-green in the damp.
       let old=options.x*(.25+.45*wear_noise(vec2(along*.8,across*3.)+board*9.));
       c=mix(c,vec3(dot(c,vec3(.33,.45,.22)))*vec3(1.02,1.,.95),old);rough=s.a.a+.05*old;
    }else if(material==22){
       // Painted timber of fences: the design gives the paint and its age. It chalks in the sun,
       // cracks along the grain, and flakes to grey wood from the ends and the lower edges up.
       let paints=array<vec3<f32>,6>(vec3(.70,.69,.63),vec3(.030,.105,.058),vec3(.115,.050,.024),vec3(.030,.021,.016),vec3(.56,.48,.32),vec3(.20,.27,.24));
       let kind=u32(i.edition.x);let paint=paints[kind%6u];let age=f32((kind/6u)%5u)*.25;
       let upright=i.uv.y<.65;let along=select(p.x,p.y,upright);let across=select(p.y+p.z,p.x+p.z,upright);
       let board=wear_noise(vec2(floor(across*select(8.,10.,upright))*7.3,1.7)+i.world.xz*.71);
       let axis=select(vec3(1.,0.,0.),vec3(0.,1.,0.),upright);let side=select(vec3(0.,1.,1.),vec3(1.,0.,1.),upright);
       let lay=vec2(1./.9,1./.30);let s=scan_side(4,vec2(along,across)*lay+board*vec2(3.7,5.3),vec2(dot(axis,lx),dot(side,lx))*lay,vec2(dot(axis,ly),dot(side,ly))*lay);
       let grain=dot(s.a.rgb,vec3(.66));let wood=vec3(.255,.235,.205)*pow(s.a.rgb*2.,vec3(1.8))*(.75+.5*board);
       let q=vec2(across,along)+i.world.xz*.31;
       let foot_=1.-smoothstep(.42,.95,p.y);let level=smoothstep(.5,.9,n.y);
       let crack=wear_noise(vec2(q.x*150.,q.y*7.));let patches=f[0];
       let gone=options.x*smoothstep(.70,.735,patches*.62+crack*.24+age*.33+foot_*.10+level*.10-.05);
       let lip=options.x*smoothstep(.655,.70,patches*.62+crack*.24+age*.33+foot_*.10+level*.10-.05)*(1.-gone);
       let sun=options.x*age*(.25+.5*f[1]);
       var coat=paint*(.93+.14*board)*(.90+.20*grain);coat=mix(coat,vec3(dot(coat,vec3(.3,.55,.15)))*1.1+.03,sun);coat*=1.-.28*lip;
       c*=mix(coat,wood,gone);slope=1.6*mix(.55,1.5,gone)*((1.-2.*s.b.x)*axis-(1.-2.*s.b.y)*side);
       // Green in the damp at the foot and on level tops, and what the rain brings down.
       let damp=options.x*(.55*foot_+.35*level)*smoothstep(.38,.72,f[2]);
       c=mix(c,vec3(.085,.095,.050),.6*damp);
       c*=1.-options.x*.22*smoothstep(.45,.8,f[3]);
       rough=clamp(mix(.38+.35*age,s.a.a+.1,gone)+.2*damp,.2,.95);
    }else if(material==23){
       // Brickwork in courses of 75 mm: stretcher and header by turns. The number is .2 along a
       // wall and .4 round a post, and .4 more where the bricks are glazed or burnt to clinker.
       let hard=i.uv.y>.5;let a=abs(n);let flat=a.y>.7;let w=bricks(p,n,i.uv.y);let u=w.u;let h=w.h;let brick=w.brick;
       let length_=w.wide;let b=w.along;let up=fract(h/.075)*.075;
       let e1=min(b,length_-b);let e2=min(up,.075-up);let e=min(e1,e2);
       let far_=smoothstep(.0015,.012,length(abs(lx)+abs(ly)));
       let ragged=select(.0022,.0008,hard)*(wear_noise(vec2(u,h)*190.)-.5);
       let joint=mix(1.-smoothstep(.0042,.0068,e+ragged),.13,far_);
       let burnt=step(.80,wear_noise(brick*vec2(7.3,2.9)+i.world.xz*.19+4.));
       let s=s1;
       var face=c*(.74+.52*own)*(1.-.32*burnt)*mix(vec3(1.),s.tone,select(1.1,.6,hard));
       face=mix(face,face*vec3(1.10,.97,.86),wear_noise(brick*3.3+9.));
       let mortar=vec3(.30,.285,.25)*s.tone*(.8+.4*f[0]);
       c=mix(face,mortar,joint);rough=mix(clamp(s.rough-select(0.,.34,hard),.22,.95),.95,joint);
       // The joints lie back; the arrises catch the light.
       let dip=(1.-far_)*(smoothstep(.0025,.005,e)-smoothstep(.0068,.0095,e));
       let toward=select(vec2(0.,select(-1.,1.,up<.0375)),vec2(select(-1.,1.,b<length_*.5),0.),e1<e2);
       let du=select(select(vec3(1.,0.,0.),vec3(0.,0.,1.),a.x>a.z),vec3(1.,0.,0.),flat);let dv=select(vec3(0.,1.,0.),vec3(0.,0.,1.),flat);
       slope=s.slope*select(2.2,.7,hard)-(du*toward.x+dv*toward.y)*dip*select(.9,.55,hard);
       // Lime weeps out under the cap, the foot is splashed and green.
       let salt=smoothstep(.60,.82,f[1])*options.x;
       c=mix(c,vec3(.42,.40,.35),.30*salt*select(1.,.5,hard));
       let low=1.-smoothstep(.02,.42,p.y+.18*f[2]);c=mix(c,c*vec3(.55,.54,.47),.65*low*options.x);
       c=mix(c,vec3(.085,.095,.050),.35*options.x*low*smoothstep(.45,.75,f[3]));
       grime.x=.55;
    }else if(material==24){
       // Marlstone rubble: flat plates of uneven size in pale lime mortar, roughly coursed.
       let a=abs(n);let flat=a.y>.7;let w=rubble_face(p,n);let u0=w.x;let h0=w.y;let st=rubble;let e=st.x;
       let far_=smoothstep(.003,.025,length(abs(lx)+abs(ly)));
       let bed=.0030+.0065*wear_noise(vec2(u0,h0)*6.+3.);let ragged=.0045*(wear_noise(vec2(u0,h0)*95.)-.5);
       let joint=mix(1.-smoothstep(bed,bed+.004,e+ragged),.20,far_);
       let s=s1;
       // Ochre, cream and grey plates, some with a rusty bed; each is layered along its length.
       var face=c*(.72+.62*own)*mix(vec3(.90,.95,1.02),vec3(1.12,.98,.78),other)*mix(vec3(1.),s.tone,1.15);
       face*=.86+.28*f[0];
       face=mix(face,face*vec3(1.05,.72,.45),.6*step(.78,own)*smoothstep(.4,.7,f[1]));
       let mortar=vec3(.40,.375,.32)*s.tone*(.72+.5*f[2]);
       let edge=(1.-far_)*(1.-smoothstep(bed+.002,bed+.016,e))*(1.-joint);
       c=mix(face*(1.-.22*edge),mortar,joint);
       let du=select(select(vec3(1.,0.,0.),vec3(0.,0.,1.),a.x>a.z),vec3(1.,0.,0.),flat);let dv=select(vec3(0.,1.,0.),vec3(0.,0.,1.),flat);
       let way=vec2(cos(st.y),sin(st.y));
       slope=s.slope*mix(3.2,1.4,joint)-(du*way.x+dv*way.y)*edge*.55;rough=clamp(s.rough+.08*joint,.5,.97);
       let low=1.-smoothstep(.02,.45,p.y+.18*f[3]);
       c=mix(c,c*vec3(.55,.54,.46),.6*low*options.x);c=mix(c,vec3(.095,.105,.055),.40*options.x*smoothstep(.52,.78,f[4])*(.35+low));
       grime.x=.4;
    }else if(material==13){
       // Upholstery: a plain weave with slubs, rubbed pale where people sat, and a tide mark
       // where it has soaked up rain from the pavement.
       let s=s1;slope=s.slope*.55;
       let slub=f[0]+f[1]-1.;
       c*=s.tone*(1.+.18*slub*fine);
       c=mix(c,vec3(dot(c,vec3(.33)))*1.35,.35*smoothstep(.45,.8,f[2])*smoothstep(.2,.9,n.y));
       let tide=p.y-.16-.13*f[3];
       c*=mix(vec3(.50,.46,.42),vec3(1.),smoothstep(-.03,.012,tide));
       c=mix(c,c*vec3(.70,.64,.55),(1.-smoothstep(.0,.035,abs(tide-.008)))*.7);
       c*=.86+.28*f[4];rough=s.rough;
    }else if(material==8){
       let q=vec2(p.x+p.z*1.7,p.y);c*=.80+.30*wear_noise(q*9.)+.18*(wear_noise(q*45.)-.5)*fine;
    }else if(material==9){
       // Debris netting: the tubes show through, and close to, the weave is open.
       let nets=array<vec3<f32>,4>(vec3(.09,.26,.17),vec3(.62,.64,.62),vec3(.08,.17,.34),vec3(.11,.30,.20));
       // A negative number is the black net round a trampoline, which has neither hem nor tubes.
       let round=i.uv.y<0.;let mesh=select(p.xy,vec2(atan2(p.x,p.z)*1.45,p.y),round);
       let weave=abs(fract(mesh*70.)-.5);
       // A sewn hem runs round the sheet, with an eyelet every quarter metre.
       let edge=select(min(1.25-abs(p.x),min(p.y,2.-p.y)),1.,round);let hem=edge<.042;
       let along=select(p.x,p.y,1.25-abs(p.x)<min(p.y,2.-p.y));
       let eyelet=length(vec2((fract(along*4.)-.5)*.25,edge-.021));
       // Once a hole is smaller than a pixel the netting is an even veil: the true mesh would
       // beat against the screen.
       let blur=smoothstep(.0028,.0062,length(abs(lx)+abs(ly)));
       let thread=step(select(.27,.40,round),max(weave.x,weave.y));
       let share=select(mix(thread,select(.70,.38,round),blur),1.,hem);if(share<=0.){discard;}
       cover_samples(share,i.clip.xy);
       let tubes=min(min(abs(p.y-.5),abs(p.y-1.)),min(abs(p.y-1.95),abs(abs(p.x)-1.25)));
       c*=select(nets[u32(i.edition.x)%4u]*(.72+.28*smoothstep(.015,.06,tubes)),vec3(1.),round)*(.86+.28*wear_noise(vec2(p.x*1.7,p.y*1.1)+i.world.xz*.31));
       c=mix(c,vec3(.25,.23,.19),.35*wear_noise(i.world.xy*.9+i.world.z));
       if(hem){c*=.80+.3*smoothstep(.0,.004,abs(edge-.036));c=mix(vec3(.05),c,smoothstep(.0065,.0085,eyelet));c=mix(c,vec3(.42,.43,.42),smoothstep(.0085,.0095,eyelet)*(1.-smoothstep(.0135,.0150,eyelet))*fine);}
    }else if(material==26){
       // Cord nets and wire netting: goals, nets against stray balls, tennis nets, court fences.
       let side=abs(cross(lx,ly));let flat_=side.y>max(side.x,side.z);
       let along_x=side.x>side.z;
       var q=select(select(p.xy,p.zy,along_x),p.xz,flat_);
       var qx=select(select(lx.xy,lx.zy,along_x),lx.xz,flat_);var qy=select(select(ly.xy,ly.zy,along_x),ly.xz,flat_);
       let kind=u32(clamp(i.uv.y*5.,0.,3.));
       let sizes=array<vec2<f32>,4>(vec2(.105,.0050),vec2(.120,.0036),vec2(.045,.0030),vec2(.050,.0027));
       let size=sizes[kind];
       if(kind==0u||kind==3u){q=vec2(q.x+q.y,q.x-q.y)*.7071;qx=vec2(qx.x+qx.y,qx.x-qx.y)*.7071;qy=vec2(qy.x+qy.y,qy.x-qy.y)*.7071;}
       let gap=(.5-abs(fract(q/size.x)-.5))*size.x;let across=max(abs(qx)+abs(qy),vec2(1e-6));
       // A cord thinner than a pixel covers a share of it, and far away the net is an even veil.
       let share=1.-(1.-strand(gap.x,size.y,size.x,across.x))*(1.-strand(gap.y,size.y,size.x,across.y));
       if(share<=.004){discard;}
       cover_samples(share,i.clip.xy);
       c*=.80+.35*wear_noise(q*5.+i.world.xz*.3);c*=.72+.28*smoothstep(0.,.35,p.y);
       rough=.85;if(kind==3u){rough=.5;}
    }else if(material==27){
       let s=gravestone(c,p,n,length(abs(lx)+abs(ly)),rough,i.world.xz,f);c=s.rgb;rough=s.a;
    }else if(material==10){
       // Retroreflective board: alternate red and white fields.
       let red=step(.5,fract((p.x+p.z)*2.+.25));
       c*=mix(vec3(.78),vec3(.62,.025,.02),red);
       // The foil is a honeycomb of sealed cells, scuffed and lifting where barriers are stacked.
       let h=vec2(p.x+p.z,p.y)*230.;let r0=vec2(1.,1.7320508);let h1=(fract(h/r0)-.5)*r0;let h2=(fract(h/r0+.5)-.5)*r0;
       let hx=abs(select(h1,h2,dot(h1,h1)>dot(h2,h2)));let wall=smoothstep(.40,.48,max(hx.x,dot(hx,vec2(.5,.8660254))));
       let near_foil=1.-smoothstep(.0008,.0026,length(abs(lx)+abs(ly)));
       let s=s1;c*=mix(vec3(1.),s.tone,1.3)*(1.-.22*wall*near_foil);slope=s.slope*2.;
       c=mix(c,vec3(.34,.33,.31),.6*smoothstep(1.12,1.3,s.tone.g)*options.x);rough=clamp(s.rough-.16,.2,.8);
       grime=vec3(.8,1.,1.);
    }
 }
 if(grime.x*options.x>0.){c=mix(c,worn(c,vec3(p.x,p.y*grime.y,p.z),n,fine,grime.z>.5),grime.x*options.x);}
 if(glass>0.&&i.uv.x>-.5){
    // Road film on the pane, heavier low down and combed by rain.
    let film=options.x*(.05+.13*wear_noise(vec2(i.local.x*9.+i.local.z*7.,i.local.y*.8))*wear_noise(i.local.xy*1.7+i.world.xz*.1)+.20*smoothstep(.80,1.02,fract(i.uv.y)));
    c=mix(c,vec3(.33,.31,.27),film);glow*=1.-.6*film;
 }
 // Relief that is smaller than a pixel turns into roughness.
 if(dot(slope,slope)>0.){let flat_n=n;n=scan_normal(n,slope,lx,ly,wx,wy);if(dot(n,v)<=.02){n=normalize(mix(n,flat_n,.7));}}
 rough=min(max(rough,.045)+gr,1.);
 let nv=clamp(dot(n,v),0.,1.);let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,nv),0.).rg;
 let cloud=base_cloud_lit(textureSampleLevel(clouds,cloud_sampler,base_cloud_uv(i.world.xz,light.cloud.xy,light.cloud.w),0.).r,light.cloud.z);
 let radiance=light.radiance.xyz*cloud*source_sun_visibility(i.world,n);
 let f0=vec3(.04);
 var color=source_direct_diffuse(n,v,light.sun.xyz,radiance,c,f0,1.)+source_direct_specular(n,light.sun.xyz,radiance,ggx(rough,n,v,light.sun.xyz),source_direct_compensation(fab,f0))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),c,source_single_scatter(fab,f0,1.),source_multi_scatter(fab,f0,1.));
 color+=c*source_lamp_light(i.world,n,false);
 if(leaf>0.){
    // Sun through the leaf, yellower than off it, strongest against the light.
    let through=clamp(.35-.65*dot(n,light.sun.xyz),0.,1.)*(.55+.9*pow(clamp(dot(-v,light.sun.xyz),0.,1.),3.));
    color+=radiance_through(i.world,cloud)*c*vec3(1.15,1.05,.45)*leaf*through*.318;
 }
 // Paint and metal mirror the street too, blurred: sky above, the dim road below.
 if(glass==0.&&rough<.7){
    let r=reflect(-v,n);let around=mix(light.ground.xyz*.4,light.sky.xyz,smoothstep(-.25-rough*.5,.35+rough*.6,r.y))*.318;
    let edgewise=mix(f0,c*.6+.09,metal);
    color+=(edgewise*fab.x+fab.y)*around;
 }
 if(glass>0.){
    // Two surfaces of glass, never quite flat.
    let ripple=(vec2(wear_noise(i.local.xy*2.3+i.local.z),wear_noise(i.local.xy*2.1+9.4+i.local.z))-.5)*.02;
    let r=reflect(-v,normalize(n+vec3(ripple.x,ripple.y,-ripple.x)));
    color+=street_mirror(r,i.world,dark)*.318*(.075+.925*pow(1.-nv,5.));
 }
 return bins_fog(vec4(color+glow,1.),i.depth);
}
/// Clear and tinted panes, drawn after everything solid (blended, colour already times cover).
/// Material 21: the vertex carries the glass's own colour, y how dirty the pane is. The runs
/// and scratches of details.py lie on it as prints.
@fragment fn fs_pane(i:PropOut)->@location(0) vec4<f32>{
 let v=normalize(-i.near);let lx=dpdx(i.local);let ly=dpdy(i.local);let ux=dpdx(i.uv);let uy=dpdy(i.uv);
 var n=normalize(i.normal);let up=n.y;if(dot(n,v)<0.){n=-n;}
 let dark=options.z;let p=i.local;let q=vec2(p.x+p.z*.7,p.y+p.z)+i.world.xz*.31;
 var film=vec4(0.);var pane=1.;
 if(i.uv.x>-.5){
    let slot=i32(floor((i.uv.x+.5)*.5));film=detail_sample(slot,vec2(i.uv.x-2.*f32(slot),i.uv.y),ux,uy);film=vec4(film.rgb*i.color.rgb,film.a);pane=0.;
    if(slot<85){film.a*=.96;}
 }else{
    // Dust everywhere, a grey bloom that rain has combed, more of it along the frame's foot.
    let dirt=options.x*i.uv.y;let comb=prop_fbm(vec2(q.x*13.,q.y*1.1));let cloud=prop_fbm(q*1.7+9.);
    film=vec4(.36,.34,.28,clamp(dirt*(.10+.85*comb*cloud+.35*smoothstep(.55,.85,cloud)),0.,.85));
 }
 let nv=clamp(dot(n,v),.02,1.);
 let cloud=base_cloud_lit(textureSampleLevel(clouds,cloud_sampler,base_cloud_uv(i.world.xz,light.cloud.xy,light.cloud.w),0.).r,light.cloud.z);
 let toward=select(n,-n,dot(n,light.sun.xyz)<0.);
 let sun=light.radiance.xyz*cloud*source_sun_visibility(i.world,toward)*abs(dot(n,light.sun.xyz));
 // Dirt glows a little when the sun is behind it.
 let through=select(1.,.55,dot(n,light.sun.xyz)<0.);
 let ambient=base_hemi(n,light.sky.xyz,light.ground.xyz);
 let lit=(sun*through+ambient)*.318+source_lamp_light(i.world,n,false);
 let body=i.color.rgb*pane;let tint=.30*pane*max(max(body.r,body.g),body.b)/.35;
 let edge=1./max(nv,.25);let own=clamp(tint*(.6+.4*edge),0.,.7);
 var color=body*lit*own*1.4;var cover=own;
 color=mix(color,film.rgb*lit,film.a);cover=film.a+cover*(1.-film.a);
 if(pane>0.){
    let ripple=(vec2(wear_noise(q*2.3),wear_noise(q*2.1+9.4))-.5)*.018;
    let r=reflect(-v,normalize(n+vec3(ripple.x,ripple.y,-ripple.x)));let fresnel=.075+.925*pow(1.-nv,5.);
    color=color*(1.-fresnel)+street_mirror(r,i.world,dark)*.318*fresnel*(1.-.7*film.a);
    let h=normalize(v+light.sun.xyz);
    color+=light.radiance.xyz*cloud*source_sun_visibility(i.world,toward)*.9*pow(max(abs(dot(n,h)),0.),900.)*(1.-film.a);
    cover=cover+fresnel*(1.-cover);
 }
 let fogged=bins_fog(vec4(color/max(cover,.02),1.),i.depth);
 return vec4(fogged.rgb*cover,cover);
}
