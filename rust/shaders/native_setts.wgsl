// Actual Source pSetts pattern2; raw scan/laid normal, procedural far joints.
// Colour, slope and gloss of granite setts bedded in sand. Everything smaller than
// a pixel goes over into the mean it has from afar.
// `hidden` is how much of the stones' tilt the pixel no longer shows.
struct Bed{colour:vec3<f32>,slope:vec2<f32>,rough:f32,joint:f32,high:f32,hidden:f32};
fn setts_bed(base:vec3<f32>,g:Laid,p:vec2<f32>,trodden:f32,foot:mat2x2<f32>)->Bed{
 // At walking height a pixel is long along the view and narrow across it. What shows
 // from there is decided by its narrow side, and from above both sides are the same.
 let one=length(foot[0]);let two=length(foot[1]);let pixel=length(vec2(one,two));
 let s=g.stone;let own=s.own;let seen=(1.-smoothstep(.025,.085,min(one,two)))*(1.-smoothstep(.1,.42,max(one,two)));let near=(1.-smoothstep(.003,.012,pixel))*asphalt_frame.control.y*asphalt_frame.control.w;
 let more=fract(own*vec3(37.1,53.7,91.3));
 // The pixel's width across the nearest edge.
 let edge=vec2(s.out.x*g.turn.x-s.out.y*g.turn.y,s.out.x*g.turn.y+s.out.y*g.turn.x);
 let across=max(abs(dot(foot[0],edge))+abs(dot(foot[1],edge)),.0024);let far=max(smoothstep(.035,.14,across),smoothstep(.028,.055,min(one,two)));
 // A pixel across two stones takes the mean of both.
 let whole=smoothstep(-.004,max(across*.5,.004),s.inside)*(1.-far*.7);
 // Bluish and warm grey granite, now and then a rusty or a black one.
 var tint=mix(vec3(.93,.985,1.07),vec3(1.07,1.,.92),smoothstep(.35,.65,more.x));
 tint=mix(tint,vec3(1.17,.96,.8),step(.93,more.y));
 var stone=base*mix(vec3(.95,.935,.93),tint*mix(.72,1.22,own.x)*mix(1.,.52,step(.955,more.z)),whole);
 // Places are kept to about half a millimetre far out in the city, so nothing is finer.
 var grain=.5;var rub=vec2(0.);
 if(near>0.){
  let a=mat2x2<f32>(.81,.59,-.59,.81)*p;grain=road_noise(a*89.);rub=vec2(road_noise(a*83.+vec2(9.)),grain)-vec2(.5);
  stone*=1.+(grain-.5)*.2*near;
  // Crystals of a few millimetres: pale feldspar, grey quartz, black mica. Bent
  // cells keep their edges sharp and lose the square.
  let sharp=1.-smoothstep(.0009,.0042,pixel);
  if(sharp>0.){
   let g=a*400.+(vec2(road_noise(a*260.),road_noise(a*260.+vec2(31.,7.)))-vec2(.5))*1.5+rub*.8;let big=grime_grain(g*.43+vec2(71.,13.));let small=grime_grain(g+vec2(big*9.));
   let mineral=select(select(mix(1.02,1.2,big),.86,small<.46),.42,small<.13);
   stone*=mix(1.,mineral*1.03,sharp*.85);
  }
 }
 stone*=mix(1.,.86+.28*road_noise(p*21.+own.xy*50.),seen);
 // Tops are worn pale and smooth, shoulders stay rough and hold the dirt.
 let shoulder=mix(1.-smoothstep(.002-across*.5,.021+across*.5,s.inside),.3,far);
 stone*=mix(vec3(1.03),vec3(.7,.67,.61),shoulder*.75);
 // A few stones are gone and the hole has silted up.
 let gone=step(own.z*.5+more.x*.5,.035);
 // The share of the pixel's width that lies in the joint, some 14 mm of sand.
 let sandy=max(.014,-2.*s.inside);let filled=clamp((min(s.inside+across*.5,0.)-max(s.inside-across*.5,-sandy))/across,0.,1.);
 let joint=mix(max(gone*whole,filled),.22,far);
 let sand=vec3(.112,.096,.074)*(.7+.6*road_noise(p*47.))*(1.+((grain-.5)*.4+(road_noise(p*290.)-.5)*.75)*near)*mix(1.,.62,(1.-smoothstep(-.006,0.,s.inside))*(1.-gone));
 let c=mix(base*.76,mix(stone,sand,joint),seen);
 // Each stone is a flat cushion set at its own angle.
 let level=1.-smoothstep(.03,.12,max(one,two));let fall=s.out*(shoulder*shoulder*1.15+.05)*(1.-smoothstep(.008,.05,across))+s.at*1.1*level;
 let lean=(vec2(own.y,own.z)-vec2(.5))*mix(.17,.1,trodden);
 var slope=(lean*whole*level-fall)*(1.-joint)+rub*mix(.2,.7,joint)*near;
 slope=vec2(slope.x*g.turn.x-slope.y*g.turn.y,slope.x*g.turn.y+slope.y*g.turn.x);
 let rough=mix(mix(.74,.5,trodden)+.2*shoulder+.12*far+(grain-.5)*.2*near,.97,joint);
 return Bed(c,slope*seen,mix(.82,rough,seen),joint*seen,mix(.5,mix(.55+.3*own.x-.3*shoulder,.05,joint),seen),1.-seen*level);
}
// How the courses read from above, where single stones no longer do: every batch of
// stone has its tone and the arcs meet in darker lines. Fades by its own 1.4 metres.
fn setts_far(q:vec2<f32>,lay:f32,pixel:f32)->f32{
 let seen=smoothstep(.02,.07,pixel)*(1.-smoothstep(.3,.7,pixel));if(seen<=0.){return 1.;}
 if(lay>3.141){
  let strip=floor(q.x/1.4);let x=q.x-(strip+.5)*1.4;
  let up=q.y-sqrt(max(SETT_ARC*SETT_ARC-x*x,0.));
  let batch=road_noise(vec2(strip*7.3+.5,up/.62));
  return 1.+((batch-.5)*.3+.03-.13*smoothstep(.45,.7,abs(x)))*seen;
 }
 let batch=road_noise(vec2(q.x*.3,q.y/.7))*.6+road_noise(vec2(q.x*.55+9.,q.y/.29))*.4;
 return 1.+(batch-.5)*.42*seen;
}
fn setts_surface(input:Output,n0:vec3<f32>,dig:bool)->vec4<f32>{
 let p=vec2(input.world.x,-input.world.z);
 let axes=vec2(cos(input.lay),-sin(input.lay));let q=vec2(p.x*axes.x-p.y*axes.y,p.x*axes.y+p.y*axes.x);
 var c=input.color*.85;var bed=Bed(c,vec2(0.),.8,0.,.5,1.);
 let street=street_at(p);let trodden=1.-smoothstep(.15,.6,abs(street.lane-.85));
 // From high above the stones run together and only their mean is left.
 // Project the pixel into the same laying frame as the stone edges.
 let rotation=mat2x2<f32>(axes,vec2(-axes.y,axes.x));
 let dx=dpdx(p);let dy=dpdy(p);let foot=rotation*mat2x2<f32>(dx,dy);
 let one=length(dx);let two=length(dy);let span=max(one,two);
 if(span<.42&&min(one,two)<.085){
  // At grazing angles a pixel straddles several faces along the line of sight.
  // Average their material before lighting. Keep a single sample close up and
  // overhead, and let unresolved joints converge to the distant granite tone.
  let grazing=smoothstep(1.3,2.4,span/max(.001,min(one,two)));
  let split=grazing*smoothstep(.004,.012,span);
  let offset=select(dy,dx,one>two)*(.27*split);
  let dq=rotation*offset;
  let cut=input.paint_hold;
  bed=setts_bed(c,setts_at_cut(q-dq,input.lay,cut,-offset,rotation),p-offset,trodden,foot);
  if(split>0.){
   let b=setts_bed(c,setts_at_cut(q+dq,input.lay,cut,offset,rotation),p+offset,trodden,foot);
   bed=Bed((bed.colour+b.colour)*.5,(bed.slope+b.slope)*.5,(bed.rough+b.rough)*.5,
           (bed.joint+b.joint)*.5,(bed.high+b.high)*.5,(bed.hidden+b.hidden)*.5);
  }
  let lost=grazing*smoothstep(.035,.125,span);
  bed=Bed(mix(bed.colour,c*.76,lost),bed.slope*(1.-lost),mix(bed.rough,.82,lost),
          bed.joint*(1.-lost),mix(bed.high,.5,lost),mix(bed.hidden,1.,lost));
  // About 18 mm of dark seal against the asphalt, a few millimetres
  // chipped off the lip and a recessed bedding joint behind the headers.
  // Integrate over the pixel width across the cut and fade at street zoom.
  if(cut.w<.24){
   let normal=vec2(-cut.y,cut.x);
   let width=max(.002,abs(dot(dx,normal))+abs(dot(dy,normal)));
   let seen=1.-smoothstep(.018,.075,width);
   let grit=road_noise(p*84.);
   let chip=(grit-.5)*.006+(road_noise(p*22.)-.5)*.009;
   let seal=clamp(.5+(.018+chip-cut.w)/width,0.,1.)*seen;
   let sand=clamp(.5+(.007-abs(cut.w-.19+chip*.35))/width,0.,1.)*seen;
   let joint=max(seal,sand);
   bed.colour=mix(bed.colour,mix(vec3(.092,.077,.061),vec3(.039,.036,.034),seal)*(.8+.4*grit),joint);
   bed.slope*=1.-joint;
   bed.high=mix(bed.high,.045,joint);
   bed.rough=mix(bed.rough,.82-.22*seal,joint);
   bed.joint=max(joint,bed.joint);
  }
  c=bed.colour;
 }else{c*=.76;}
 // Sun on the tops outshines the joints from afar; the paving keeps the tone it always had from above.
 c*=mix(1.,1.36,smoothstep(.012,.03,min(one,two)))*setts_far(q,input.lay,max(one,two));
 return setts_lit(input,n0,dig,p,axes,c,bed,street,trodden);
}
// Dirt, weather and light on a bed of setts, wherever it lies.
fn setts_lit(input:Output,n0:vec3<f32>,dig:bool,p:vec2<f32>,axes:vec2<f32>,c0:vec3<f32>,bed:Bed,street:Street,trodden:f32)->vec4<f32>{
 var c=c0;let pixel=length(fwidth(p));let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);let close=asphalt_frame.control.y>.5;
 let broad=road_fbm(p*.2);c*=(broad*.12+.94)*(smoothstep(.5,.68,broad)*.1+.97);
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg);}
 let joint=bed.joint;let high=bed.high;
 let kerbside=1.-smoothstep(.1,.9,street.kerb);
 // Tyres polish the tops: darker close up among the stones, paler seen from above.
 c=mix(c,c*mix(vec3(.86,.85,.83),vec3(1.14,1.13,1.12),smoothstep(.02,.07,pixel)),trodden*.6);
 // Soil fills the joints and greens where wheels do not reach it.
 c=mix(c,c*vec3(.55,.5,.42),joint*dr*(1.-trodden)*.6);
 grime_close=1.-smoothstep(.002,.007,pixel);c=grime_moss(c,joint*dr*(1.-trodden)*smoothstep(.5,.75,road_noise(p*.13+vec2(77.))*.75+road_noise(p*1.9)*.25+kerbside*.2)*.6,p);
 c=mix(c,worn_pavement(c,p,street,0.,pixel),.55);
 let gutter=street.road*(1.-smoothstep(.02,.5,street.kerb));
 c=grime_grit(c,p,gutter*smoothstep(.3,.65,road_noise(p*.55+vec2(61.)))*.8,pixel);c*=1.-gutter*.2;
 c=grime_leaves(c,p,gutter*(.02+.35*street.tree),pixel);
 c*=source_ground_relief(p);
 let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 var rough=bed.rough;var level=0.;if(wet>.01){c=wet_ground(c,p,street,wet,ground_soak(wet,high,dr),.62,(.5-high)*.06*dr,pixel);var gloss=1.;if(asphalt_frame.control.y>.5){gloss=high*1.2+.45;}shine=(wet_pool*.4+gloss*.1)*wet;level=wet_pool;wet_film*=gloss;rough=mix(rough,mix(.42,.12,wet_pool),ground_soak(wet,high,dr));}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*w.z*1.15);var snow=vec3(.78,.8,.84)*(road_noise(p*4.)*.06+.94);snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);c=mix(c,snow,cover);shine*=1.-cover;wet_covered(cover);}

 // Stones too small to see still face many ways: together they shine as a rough surface,
 // or wet setts glitter in a low sun.
 if(close){let sharp=rough*rough;rough=min(sqrt(sqrt(sharp*sharp+.07*bed.hidden*(1.-level))),1.);}
 var n=n0;if(close){
  let v=bed.slope*(1.-level*.85);
  n=ground_tilt(n,vec2(v.x*axes.x+v.y*axes.y,v.y*axes.x-v.x*axes.y));
 }
 c=source_dig_colour(c,input.world,dig);
 // Continue the road glint across the tram bed. Each stone's tilt breaks
 // up the wet film, while water between stones stays level.
 var lit=ground_finish(c,n,n0,input.world,rough,shine)+road_lamp_glints(input.world,n,shine*(1.-wet_pool),.014);
 lit=wet_light(lit,n,input.world);
 return source_apply_fog(vec4(max(lit,vec3(0.)),1.),input.view_depth);
}

@fragment fn fs_setts(input:Output)->@location(0) vec4<f32>{return setts_surface(input,normalize(input.normal),true);}
@fragment fn fs_setts_double(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return setts_surface(input,normalize(select(-input.normal,input.normal,front)),true);}
