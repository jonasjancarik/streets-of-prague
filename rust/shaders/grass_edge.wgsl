// Where grass ends (sop-world land_use/grass_edge.rs). The strip lies over both sides of
// the edge: in the grass it uncovers earth, over the hard ground it lays turf, dirt and
// moss. The lay holds four times what meets there (0 loose, 1 stone, 2 asphalt, 3 a kerb,
// and four times the grass) and how far across a point lies: 1 out over the hard ground,
// 2 on the edge, 3 in the grass.
// A dry blade lying at random, at most one to a cell.
fn edge_straw(p:vec2<f32>,cell:f32,salt:f32,pixel:f32)->f32{
 let q=p/cell;let h=grime_hash(floor(q)+vec2(salt,salt*1.7));if h.x>.55 {return 0.;}
 let a=h.y*6.2832;let t=vec2(cos(a),sin(a));let d=(fract(q)-vec2(.5))*cell;
 let along=abs(dot(d,t))-cell*(.2+.25*h.z);let side=abs(d.x*t.y-d.y*t.x+along*along*4.*(h.z-.5));
 let half_=max(.0011,pixel*.35);return (1.-smoothstep(half_*.5,half_*1.5,side))*(1.-smoothstep(-.004,0.,along))*min(1.,.0011/half_*1.4);
}
@fragment fn fs_grass_edge(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 if wear_hidden(i,front) {discard;}
 let p=vec2(i.world.x,-i.world.z);let pixel=length(fwidth(p));
 let code=floor(i.lay*.25);let across=i.lay-code*4.-2.;let green=floor(code*.25);let hard=u32(code-green*4.);
 let raised=hard==1u||hard==3u;
 // Metres into the grass; more than that where a corner is trodden and the strip wider.
 let d=across*select(array<f32,4>(.3,.12,.2,.12)[hard],.45,across>0.);
 // Worn back in one place and grown over the edge in another, metres apart.
 let worn=smoothstep(.34,.68,road_noise(p*.43+vec2(61.))*.55+road_noise(p*1.6+vec2(17.))*.45);
 let line=mix(-array<f32,4>(.17,.04,.11,.04)[hard],array<f32,4>(.2,.15,.24,.12)[hard],worn);
 // Tufts, then single blades, each gone before it is thinner than the pixel.
 let wide=open_seen(pixel,.19);let close=open_seen(pixel,.06);
 let tufts=(road_noise(p*5.3+vec2(3.))-.5)*.2*wide;
 // Blades lie a few centimetres long, two ways, so the fringe is no lace.
 let blades=(road_noise(p*15.)-.5)*.08*close+(road_noise((mat2x2<f32>(.8,.6,-.6,.8)*p)*vec2(24.,96.))-.5)*.12*open_seen(pixel,.011)+(road_noise(mat2x2<f32>(.6,.8,-.8,.6)*p*47.)-.5)*.07*open_seen(pixel,.02)+(road_noise((mat2x2<f32>(.28,.96,-.96,.28)*p)*vec2(33.,140.))-.5)*.11*open_seen(pixel,.0085);
 let inside=d-line+(tufts+blades)*mix(.45,1.,smoothstep(-.04,.08,d));
 let soft=max(.01,pixel*.7)+.13*(1.-close);
 // Beside the bare ground the grass still stands thin; close by its blades show that.
 let turf=smoothstep(-soft,soft,inside)*(1.-.4*(1.-close)*smoothstep(0.,.05,d)*(1.-smoothstep(.05,.4,d)));
 // Earth: crumbs, grit and dry blades, dark under the grass and where it packs against stone.
 let cloud=road_noise(p*2.3+vec2(31.));let crumb=road_noise(p*29.+vec2(13.));let scan=open_scan(p,1.7,vec2(.8,.6));let fine=open_scan(p,.6,vec2(-.6,.8));
 var c=mix(vec3(.13,.105,.066),vec3(.228,.187,.121),cloud*.6+worn*.3+(crumb-.5)*.5*close)*(1.+scan.x*1.8+fine.x*1.2);
 let near=open_seen(pixel,.012);
 if near>0. {c=mix(c,vec3(.34,.285,.175),max(edge_straw(p,.055,3.,pixel),edge_straw(p,.031,19.,pixel))*.75*near);}
 c*=1.-.5*smoothstep(-.045,.005,inside)*close;
 let seam=1.-smoothstep(.004,.02+pixel*.5,abs(d-.008+(crumb-.5)*.02));
 if raised {c*=1.-.5*seam;}
 c=grime_leaves(c,p,.02+.16*street_at(p).tree,pixel);
 // The strip lies a little higher than the lawn, so it draws the turf itself as far as a
 // low glance could slip under; and a pixel astride the edge has samples on both sides.
 let over=1.-smoothstep(max(pixel,.03),max(pixel*2.,.055),d);var alpha=1.-turf;
 if over>0. {
  // What was washed and trodden out of the lawn thins away over a few centimetres.
  let far=array<f32,4>(.15,.045,.08,.04)[hard]*(.3+1.4*road_noise(p*2.9+vec2(7.)));
  let film=clamp(smoothstep(-far,0.,d)*1.5-.75*mix(.5,road_noise(p*67.)*.6+crumb*.4,close),0.,1.)*mix(.7,1.,worn);
  if raised {grime_close=1.-smoothstep(.002,.007,pixel);c=grime_moss(c,(1.-worn)*.8*smoothstep(.35,.7,road_noise(p*3.7+vec2(83.))),p);}
  let blade=land_grass(vec3(.155,.255,.076)*select(vec3(1.),vec3(1.45,1.4,1.36),green-2.*floor(green*.5)>.5),p,land_season.grass[min(u32(green*.5),4u)]);
  c=mix(c,blade,turf*over);
  alpha=mix(alpha,max(film,turf)*smoothstep(-1.,-.85,across),over);
 }
 if raised&&d>0. {alpha=max(alpha,seam*(.25+.5*cloud));}
 alpha*=1.-smoothstep(.75,1.,across);
 let n=ground_tilt(normalize(select(-i.normal,i.normal,front)),(scan.yz*.7+fine.yz*.5)*(1.-turf)*asphalt_frame.control.y*asphalt_frame.control.w);
 return land_weathered(i,c,n,p,false,false,false,0.,alpha);
}
