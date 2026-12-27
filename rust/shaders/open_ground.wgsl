// Ground with no joints: sand, brick dust, trodden earth, park grit and sports rubber.
// Each entry holds one family, so Direct3D's compiler stays quick (native_land_use.wgsl).
// All fine detail is measured against the pixel and gone before it is smaller.
fn open_seen(pixel:f32,size:f32)->f32{return 1.-smoothstep(size*.4,size*1.2,pixel);}
// Crushed stone from the asphalt scan at another size. Its mips keep the grain even
// where a pixel is long along the view: x is the height, yz the way it leans.
fn open_scan(p:vec2<f32>,size:f32,turn:vec2<f32>)->vec3<f32>{
 let q=vec2(p.x*turn.x-p.y*turn.y,p.x*turn.y+p.y*turn.x);
 // From above the scan would only show how it repeats.
 let narrow=min(length(dpdx(p)),length(dpdy(p)));let s=(textureSample(asphalt_scan,asphalt_sampler,q/size).rgb-vec3(.5))*(1.-smoothstep(.012,.04,narrow));
 return vec3(s.x,s.y*turn.x+s.z*turn.y,s.z*turn.x-s.y*turn.y);
}
// Soft ground is never level: how high it stands here and how it climbs.
fn open_swell(p:vec2<f32>)->vec3<f32>{
 let a=road_noise(p);return vec3(a-.5,(vec2(road_noise(p+vec2(.25,0.)),road_noise(p+vec2(0.,.25)))-vec2(a))*4.);
}
// At most one print to a cell: a shallow bowl with what it pushed up around it.
fn open_print(p:vec2<f32>,cell:f32,size:vec2<f32>,share:f32,salt:f32)->vec3<f32>{
 let q=p/cell;let i=floor(q);let h=grime_hash(i+vec2(salt,salt*1.7));if(h.x>=share){return vec3(0.);}
 let own=fract(h*vec3(37.1,53.3,91.7));let a=own.x*6.2832;let t=vec2(cos(a),sin(a));
 let d=(fract(q)-vec2(.5)-(h.yz-vec2(.5))*.2)*cell;
 let half_=size*(.38+.14*own.y);let v=vec2(d.x*t.x+d.y*t.y,d.y*t.x-d.x*t.y)/half_;let r=length(v);
 if(r>=1.7){return vec3(0.);}
 let deep=.45+.55*own.z;let b=clamp((r-.4)/.7,0.,1.);let u=clamp((r-1.)/.7,0.,1.);
 // The bowl climbs to its rim, and the rim falls away outside.
 let height=b*b*(3.-2.*b)*1.35-1.-.35*u*u*(3.-2.*u);
 let climb=b*(1.-b)*6.*1.35/.7-.35*u*(1.-u)*6./.7;
 let g=v/max(r,.001)/half_*climb;
 return vec3(height,vec2(g.x*t.x-g.y*t.y,g.x*t.y+g.y*t.x)*min(size.x,size.y)*.5)*deep;
}
// Sand trodden again and again: every point lies in the hollow of the last foot nearest
// to it, some long, some round, with soft crests between them.
fn open_trodden(p:vec2<f32>)->vec3<f32>{
 let i=floor(p);let f=fract(p);var near=9.;var way=vec2(0.);var deep=0.;
 for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
  let g=vec2(f32(x),f32(y));let h=grime_hash(i+g);let a=h.z*6.2832;let t=vec2(cos(a),sin(a));let d=f-g-h.xy;
  // A sole is longer than it is wide.
  let u=vec2(d.x*t.x+d.y*t.y,d.y*t.x-d.x*t.y)*vec2(.8,1.45);let r=dot(u,u);
  if(r<near){near=r;let v=u*vec2(.8,1.45);way=vec2(v.x*t.x-v.y*t.y,v.x*t.y+v.y*t.x);deep=.35+.65*fract(h.z*17.3+h.x);}
 }}
 let b=clamp(near/.42,0.,1.);
 return vec3((b*b*(3.-2.*b)-1.)*deep,way*(12./.42)*b*(1.-b)*deep);
}
// Loose stones on finer ground, from the asphalt's own crushed stone.
fn open_stones(c:vec3<f32>,p:vec2<f32>,per:f32,salt:f32,share:f32,pixel:f32,pale:vec3<f32>)->vec3<f32>{
 let seen=open_seen(pixel,.5/per);if(seen<=0.||share<=0.){return c;}
 let q=p+(vec2(road_noise(p*per*1.9),road_noise(p*per*1.9+vec2(37.)))-vec2(.5))*.5/per;
 let g=asphalt_size(mat2x2<f32>(.83,.56,-.56,.83)*q*per,salt,share);
 let edge=smoothstep(0.,.12+pixel*per,g.inside);
 let tone=mix(c,pale*mix(vec3(.93,.98,1.06),vec3(1.08,1.,.88),g.own.y),.75)*(.62+.62*g.own.x);
 // A stone lies half buried: lit on its back, and in its own shade below.
 let shape=.72+.4*smoothstep(0.,.55,g.inside);
 open_slope-=g.out*(1.-smoothstep(.05,.6,g.inside))*edge*seen*.42;
 return mix(c,tone*shape,edge*seen);
}
var<private> open_slope:vec2<f32>;
fn open_earth(id:u32,c0:vec3<f32>,p:vec2<f32>,q:vec2<f32>,pixel:f32)->vec3<f32>{
 var c=c0;let near=1.-smoothstep(.0025,.009,pixel);let cloud=road_fbm(p*.42);let broad=road_noise(p*.11+vec2(29.));
 if(id==26u){
  // Play sand: scuffed all over by small shoes, damp and darker where it was dug.
  let trodden=smoothstep(.3,.7,road_noise(p*.37+vec2(3.))*.7+broad*.3);let damp=smoothstep(.5,.78,road_noise(p*.9+vec2(51.))*.55+cloud*.55);
  c*=.86+.24*cloud;c*=mix(vec3(1.),vec3(.84,.82,.79),damp*.75);
  let wide=open_seen(pixel,.4);let step_=open_seen(pixel,.11);
  let a=open_swell(p*1.15);let b=open_swell(mat2x2<f32>(.8,.6,-.6,.8)*p*4.7+vec2(9.));
  c*=1.+a.x*.14*wide+b.x*.12*step_;open_slope+=a.yz*.16*wide+vec2(b.y*.8+b.z*.6,b.z*.8-b.y*.6)*.14*step_;
  if(step_>0.){
   let feet=open_trodden(p*3.1+(vec2(road_noise(p*7.),road_noise(p*7.+vec2(19.)))-vec2(.5))*.5);let often=.4+.6*trodden;
   c*=1.+(feet.x+.45)*.2*step_*often;open_slope+=feet.yz*.13*step_*often;
  }
  let grain=open_scan(p,1.7,vec2(.8,.6));let coarse=open_scan(p,5.3,vec2(-.6,.8));c*=1.+grain.x*.6+coarse.x*.42;open_slope+=grain.yz*.55+coarse.yz*.3;
  if(near>0.){
   let at=mat2x2<f32>(.81,.59,-.59,.81)*p*410.;let g=grime_grain(at+(vec2(road_noise(at*.61),road_noise(at*.61+vec2(31.,7.)))-vec2(.5))*1.5);
   c*=1.+select(select(0.,.2,g>.8),-.38,g<.09)*near+(g-.5)*.16*near;
  }
  c=open_stones(c,p,61.,5.,.05+.09*damp,pixel,vec3(.33,.3,.26));
  return grime_leaves(c,p,.0015+.12*street_at(p).tree,pixel);
 }
 if(id==27u){
  // Brick dust, dragged along the court with a mat and scraped by sliding feet.
  let bands=road_noise(vec2(q.x*.07,q.y*1.35)+vec2(5.));let brushed=road_noise(vec2(q.x*.8,q.y*17.));let hair=road_noise(vec2(q.x*2.1,q.y*61.)+vec2(13.));
  c*=.84+.22*cloud;c*=1.+(bands-.5)*.15;c*=1.+(brushed-.5)*.15*open_seen(pixel,.07)+(hair-.5)*.14*open_seen(pixel,.018);
  // Dry dust bleaches, watered dust goes deep red.
  c*=mix(vec3(.8,.72,.7),vec3(1.06,1.08,1.1),smoothstep(.3,.68,road_noise(p*.23+vec2(71.))*.65+cloud*.4));
  let step_=open_seen(pixel,.07);let used=smoothstep(.42,.72,road_noise(p*.21+vec2(17.)));
  let slide=open_print(q,.95,vec2(.62,.085),.12+.5*used,23.);let foot=open_print(mat2x2<f32>(.8,.6,-.6,.8)*q,.7,vec2(.28,.105),.1+.45*used,71.);
  c*=1.+(slide.x*.1+foot.x*.1)*step_;open_slope+=(slide.yz*.09+vec2(foot.y*.8+foot.z*.6,foot.z*.8-foot.y*.6)*.09)*step_;
  let ball=grime_spot(q,.5,.16*used,.012,.026,pixel);c=mix(c,c*vec3(1.22,1.3,1.36),ball*.5*open_seen(pixel,.03));
  open_slope.y+=(brushed-.5)*.1*open_seen(pixel,.07);
  let grain=open_scan(p,1.9,vec2(.8,.6));let coarse=open_scan(p,5.7,vec2(-.6,.8));c*=1.+grain.x*.65+coarse.x*.4;open_slope+=grain.yz*.5+coarse.yz*.3;
  if(near>0.){
   let at=mat2x2<f32>(.81,.59,-.59,.81)*p*390.;let g=grime_grain(at+(vec2(road_noise(at*.61),road_noise(at*.61+vec2(31.,7.)))-vec2(.5))*1.5);
   c*=1.+select(select(0.,.26,g>.84),-.3,g<.1)*near;
  }
  return open_stones(c,p,120.,5.,.16,pixel,c0*1.15);
 }
 // Trodden earth, or crushed stone rolled into a park path: walked smooth and pale in
 // places, open with loose grit in others, and dark in the hollows where water stands.
 let grit=id==28u;let share=select(.45,1.,grit);
 let loose=smoothstep(.36,.68,road_noise(p*.55+vec2(13.))*.6+road_noise(p*2.3+vec2(41.))*.4);
 let hollow=smoothstep(.52,.8,road_noise(p*.33+vec2(77.))*.7+cloud*.35);
 c*=.86+.24*cloud;c*=mix(vec3(1.05,1.045,1.03),vec3(.86,.85,.84),loose*.6);c*=mix(vec3(1.),select(vec3(.7,.66,.6),vec3(.78,.76,.73),grit),hollow*.65);
 let lump=open_swell(p*2.9);open_slope+=lump.yz*.09*open_seen(pixel,.15);c*=1.+lump.x*.12*open_seen(pixel,.15);
 let grain=open_scan(p,select(2.3,1.55,grit),vec2(.8,.6));c*=1.+grain.x*(.95+.75*loose);open_slope+=grain.yz*(.65+.45*loose);
 let coarse=open_scan(p,6.1,vec2(-.6,.8));c*=1.+coarse.x*(.7+.6*loose);open_slope+=coarse.yz*.35;
 let fines=open_scan(p,.71,vec2(-.6,.8));c*=1.+fines.x*.55*near;open_slope+=fines.yz*.4*near;
 let pale=select(c0*1.12,vec3(.36,.335,.295),grit);
 c=open_stones(c,p,96.,3.,(.2+.5*loose)*share,pixel,pale);
 c=open_stones(c,p,41.,41.,(.03+.2*loose*loose)*share,pixel,pale);
 if(!grit){c=mix(c,c*vec3(.74,.86,.52),smoothstep(.58,.78,road_noise(p*3.1+vec2(7.))*.6+road_noise(p*11.)*.4)*.35*open_seen(pixel,.09));}
 return grime_leaves(c,p,.003+.2*street_at(p).tree,pixel);
}
// How much of a worn patch is bare: trodden ground frays into the grass around it.
fn open_ragged(p:vec2<f32>,pixel:f32)->f32{
 let tufts=road_noise(p*7.3)*.5+road_noise(p*19.)*.3*open_seen(pixel,.05)+road_noise(p*2.1+vec2(5.))*.45;
 return smoothstep(.3,.62,tufts);
}
fn open_ground(i:Output,front:bool,id:u32)->vec4<f32>{
 let p=vec2(i.world.x,-i.world.z);let q=vec2(cos(i.lay)*p.x+sin(i.lay)*p.y,-sin(i.lay)*p.x+cos(i.lay)*p.y);let pixel=length(fwidth(p));
 open_slope=vec2(0.);var c=i.color;let detail=asphalt_frame.control.w>.5;
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;c*=1.-grit.x*.16;
 c=open_earth(id,c,p,q,pixel);
 // The shade between grains is part of the colour; the slope is for light only.
 var n=normalize(select(-i.normal,i.normal,front));n=ground_tilt(n,open_slope*asphalt_frame.control.y*f32(detail)*(1.-.5*asphalt_frame.weather.x));
 land_rough=.96;
 let faint=land_layer.colour_alpha.a;let solid=select(1.,open_ragged(p,pixel),faint<.95);
 return land_weathered(i,c,n,p,id==28u,false,asphalt_frame.control.z>.5,.6,solid);
}
@fragment fn fs_open(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if under_ground(front) {return vec4(0.);}return open_ground(i,front,u32(land_layer.properties.x));}
@fragment fn fs_open_cut(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if under_ground(front) {return vec4(0.);}let c=open_ground(i,front,u32(land_layer.properties.x));if(source_cut_hidden(i.world)){discard;}return c;}

// Rubber granules bound with resin, or an acrylic coat on asphalt: one skin over the
// whole court, with a seam only where two rolls or two days' pours meet.
fn court_skin(c0:vec3<f32>,p:vec2<f32>,q:vec2<f32>,pixel:f32)->vec3<f32>{
 var c=c0;let cloud=road_noise(q*.27+vec2(3.))*.6+road_noise(q*.71+vec2(19.))*.4;let patchy=road_noise(q*.13+vec2(53.));
 c=mix(c,vec3(dot(c,vec3(.3,.59,.11))),.10)*(.80+.32*cloud);
 // Sun and soles bleach it in some places, dust and rain darken it in others.
 let grey=dot(c,vec3(.3,.59,.11));let bleached=smoothstep(.45,.8,patchy*.6+cloud*.45);
 c=mix(c,mix(vec3(grey),c,.8)*1.16+vec3(.006),bleached*.6);
 // Rain stands in the shallows of a court and leaves its silt there, thickest along the shore.
 let deep=road_noise(q*.33+vec2(87.))*.68+road_noise(q*1.3+vec2(23.))*.22+road_noise(q*6.1)*.10;
 let silt=smoothstep(.56,.70,deep);let shore=silt*(1.-smoothstep(.60,.65,deep));
 c=mix(c,vec3(.135,.142,.150),silt*(.16+.24*road_noise(q*2.7+vec2(61.)))+shore*.16);
 // Old coats flake off the asphalt, by the handful and where most is played.
 let old=road_hash(vec2(floor(q.y/9.6+.27)+.5,71.));let flake_edge=max(pixel*1.5,.004)*7.;
 let flakes=road_noise(q*7.3+vec2(5.))*.55+road_noise(q*21.+vec2(41.))*.28+road_noise(q*.42+vec2(11.))*.45-.17*old;
 let bare=smoothstep(1.0-flake_edge,1.0+flake_edge,flakes)*open_seen(pixel,.09);
 c=mix(c,vec3(.078,.083,.090)*(.8+.4*road_noise(q*33.)),bare*.85);
 let across=max(fwidth(q.y),.001);let at=abs(fract(q.y/9.6+.27)-.5)*9.6;let seam=clamp((.003-at)/across+.5,0.,1.)*min(1.,.006/across);c*=1.-seam*.55;
 let step_=open_seen(pixel,.05);
 // Black marks of soles that turned or slid.
 let busy=smoothstep(.35,.7,road_noise(q*.16+vec2(7.)));let mark=open_print(q,.8,vec2(.42,.03),.16+.55*busy,29.);let scuff=max(0.,-mark.x)*smoothstep(.35,.6,road_noise(q*23.));
 c*=1.-scuff*.5*step_;
 let mottle=road_noise(q*9.7)*.5+road_noise(q*31.+vec2(9.))*.5;c*=1.+(mottle-.5)*.24*open_seen(pixel,.07);
 let grain=open_scan(q,1.13,vec2(.8,.6));c*=1.+grain.x*.85;open_slope+=grain.yz*.5;
 let near=1.-smoothstep(.0022,.0085,pixel);
 if(near>0.){
  // Granules of two shades and a few black ones, two or three millimetres across.
  let g=mat2x2<f32>(.81,.59,-.59,.81)*q*400.;let bent=g+(vec2(road_noise(g*.61),road_noise(g*.61+vec2(31.,7.)))-vec2(.5))*1.6;let one=grime_grain(bent);
  c=mix(c,c*select(select(.86+.3*one,1.32,one>.93),.5,one<.1),near*.8);
 }
 return grime_leaves(c,p,.0008+.12*street_at(p).tree,pixel);
}
@fragment fn fs_court_skin(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if under_ground(front) {return vec4(0.);}
 let p=vec2(i.world.x,-i.world.z);let q=vec2(cos(i.lay)*p.x+sin(i.lay)*p.y,-sin(i.lay)*p.x+cos(i.lay)*p.y);let pixel=length(fwidth(p));
 open_slope=vec2(0.);let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;
 let c=court_skin(i.color*(1.-grit.x*.14),p,q,pixel);
 let slope=vec2(cos(i.lay)*open_slope.x-sin(i.lay)*open_slope.y,sin(i.lay)*open_slope.x+cos(i.lay)*open_slope.y)*asphalt_frame.control.y*asphalt_frame.control.w;
 let n=ground_tilt(normalize(select(-i.normal,i.normal,front)),slope);
 land_rough=.88;
 return land_weathered(i,c,n,p,true,false,asphalt_frame.control.z>.5,1.,1.);
}
