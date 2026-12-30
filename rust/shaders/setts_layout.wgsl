// Where each granite sett lies. Shared by the paving and by the paint on it.
// One hewn stone: how far in from its edge, the way out, where on the stone, its
// own numbers, and the middle of its place along the course.
struct Sett{inside:f32,out:vec2<f32>,at:vec2<f32>,own:vec3<f32>,middle:f32};
// `l` runs along the course and across it from the course's middle line.
fn setts_stone(l:vec2<f32>,row:f32,course:f32,long:f32)->Sett{
 let start=road_hash(vec2(row,3.))*7.;let x=l.x/long+start;
 let ends=vec3(floor(x)-1.,floor(x),floor(x)+1.);
 let cut=ends+vec3(road_hash(vec2(ends.x,row)),road_hash(vec2(ends.y,row)),road_hash(vec2(ends.z,row)))*.42-vec3(.21);
 var k=ends.y;var a=cut.y;var b=cut.z;
 if(x<cut.y){k=ends.x;a=cut.x;b=cut.y;}else if(x>=cut.z){k=ends.z;a=cut.z;b=ends.z+1.+road_hash(vec2(ends.z+1.,row))*.42-.21;}
 let own=grime_hash(vec2(k,row)+vec2(311.,17.));
 var at=vec2((x-(a+b)*.5)*long,l.y+(own.y-.5)*.006);
 let turn=(own.x-.5)*.12;at=vec2(at.x-at.y*turn,at.y+at.x*turn);
 // Hewn by hand: the outline is never straight.
 var hewn=vec2(0.);if(asphalt_frame.control.w>.5){hewn=(vec2(road_noise(l*31.+vec2(row*3.7,0.)),road_noise(l*31.+vec2(19.,row*5.3)))-vec2(.5))*.011;}
 let half_=vec2((b-a)*long,course)*.5-vec2(.0045+.005*own.z);let w=at+hewn;
 let r=.02;let q=abs(w)-half_+vec2(r);let m=max(q,vec2(0.));let far=length(m);
 let inside=r-far-min(max(q.x,q.y),0.);
 let out=select(select(vec2(0.,1.),vec2(1.,0.),q.x>q.y),m/max(far,.0001),far>0.)*sign(w);
 return Sett(inside,out,at,own,((a+b)*.5-start)*long);
}
// Small setts lie in flat segmental arcs, strips 1.4 m wide with a rise of a
// seventh. Every stone is laid square to its arc, and a stone belongs to the strip
// its middle is in, so neighbouring strips interlock and no seam runs between
// them. A street has one bond, told by its laying angle.
const SETT_ARC:f32=1.325;
struct Laid{stone:Sett,turn:vec2<f32>};
fn setts_strip(q:vec2<f32>,strip:f32)->Laid{
 let x=q.x-(strip+.5)*1.4;let s0=clamp(x/SETT_ARC,-.9,.9);let c0=sqrt(1.-s0*s0);
 let up=(q.y-SETT_ARC*c0)/.105+road_hash(vec2(strip,5.));let row=floor(up);let v=(up-row-.5)*.105;
 // The foot of this point on its own course.
 let s=clamp(s0-v*c0*s0/SETT_ARC,-.9,.9);let c=sqrt(1.-s*s);
 var one=setts_stone(vec2(SETT_ARC*asin(s)+30.,v*c),row+strip*53.,.105*c,.108);
 if(abs(one.middle-30.)>.735){one.inside=-1.;}
 return Laid(one,vec2(c,-s));
}
// Large setts in straight courses across the street.
fn setts_courses(q:vec2<f32>)->Laid{let up=q.y/.145;let row=floor(up);return Laid(setts_stone(vec2(q.x,(up-row-.5)*.145),row,.145,.17),vec2(1.,0.));}
fn setts_arcs(q:vec2<f32>)->Laid{
 let strip=floor(q.x/1.4);let x=q.x-(strip+.5)*1.4;
 let one=setts_strip(q,strip);if(abs(x)<.6){return one;}
 let two=setts_strip(q,strip+sign(x));
 var g=one;var other=two.stone.inside;if(two.stone.inside>one.stone.inside){g=two;other=one.stone.inside;}
 // Where stones of two strips meet they are knocked to fit.
 g.stone.inside=min(g.stone.inside,(g.stone.inside-other)*.7-.003);
 return g;
}
fn setts_laid(q:vec2<f32>,lay:f32)->Laid{
 // See `bond` in pavement_laying.rs.
 if(lay>3.141){return setts_arcs(q);}
 return setts_courses(q);
}
// A single course of longer headers on the stone side of an asphalt cut.
// Paving and the paint above it use the same stones and the same tilt.
fn setts_at_cut(q:vec2<f32>,lay:f32,cut:vec4<f32>,offset:vec2<f32>,rotation:mat2x2<f32>)->Laid{
 if(cut.w<.4){
  let d=cut.w+dot(offset,vec2(-cut.y,cut.x));
  if(d<.19){
   let stone=setts_stone(vec2(cut.z+dot(offset,cut.xy),d-.104),173.,.172,.235);
   return Laid(stone,rotation*cut.xy);
  }
 }
 return setts_laid(q,lay);
}
