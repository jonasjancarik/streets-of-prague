// What roof coverings are made of: zinc and painted sheet with raised seams, copper,
// split slate, fired clay. Colour and courses come from roof_tiles.wgsl and
// native_roof_clutter.wgsl; this gives each its relief, its roughness and its shine.
// Grain comes from the scans of wall_materials.wgsl. Joined between the two.
// tint colours the covering; bare is what shows where it has worn off, by its alpha.
struct Skin {tint:vec3<f32>,tilt:vec2<f32>,rough:f32,metal:f32,bare:vec4<f32>};
fn rk_across(n:vec3<f32>)->vec3<f32>{let d=lm_down(n);return vec3(-d.y,0.,-d.x);}
// How far a sheet's colour is plain grey, so bare zinc and not paint.
fn rk_grey(c:vec3<f32>)->f32{let hi=max(c.r,max(c.g,c.b));return 1.-smoothstep(.15,.42,(hi-min(c.r,min(c.g,c.b)))/max(hi,.001));}
// Photographs taken in low sun turn old clay yellow and orange. Fired tiles are red brown,
// and go dusty rose or plain brown with age: the yellower the picture, the older the roof.
fn rk_clay(c:vec3<f32>,l:f32)->vec3<f32>{
 let warm=c.r-c.b;if(warm<.03){return c;}
 let yellow=clamp((c.g-c.b)/warm,0.,1.);let h=lm_hash12(floor(c.xy*255.)+vec2(3.));
 let old=mix(vec3(1.62,.80,.60),vec3(1.40,.88,.72),h);let brown=mix(vec3(1.40,.90,.62),vec3(1.50,.84,.68),h);
 let aged=mix(mix(vec3(2.05,.62,.40),old,smoothstep(.06,.26,yellow)),brown,smoothstep(.30,.58,yellow));
 let dull=l/(1.+max(l-.09,0.)*mix(2.2,3.8,smoothstep(.2,.6,yellow)));
 return mix(c*.94,aged*dull,mix(.50,.92,smoothstep(.08,.26,yellow))*smoothstep(.03,.08,warm));
}
// The photographs show zinc in the colour of the sun; weathered, it is a dull blue grey.
fn rk_base(c:vec3<f32>,kind:f32)->vec3<f32>{
 let l=dot(c,vec3(.299,.587,.114));
 if(kind<1.5){return rk_clay(c,l);}if(kind<2.5){return c;}
 if(kind>3.5){
  // Verdigris is a dull grey green, never mint; each roof keeps some of its own lean.
  let h=lm_hash12(floor(c.xy*255.)+vec2(19.));let dark=l/(1.+max(l-.07,0.)*3.6);
  return dark*mix(mix(vec3(.80,1.06,.93),vec3(.90,1.03,.90),h),c/max(l,.01),.18);
 }
 let dull=l/(1.+max(l-.08,0.)*3.2);
 return mix(c,dull*vec3(.80,.97,1.16),rk_grey(c)*.9);
}
// s: metres on the roof. edges: the distances to its ends, as rc_lines reads them.
fn rk_skin(kind:f32,base:vec3<f32>,s:vec2<f32>,n:vec3<f32>,edges:vec3<f32>)->Skin{
 let dx=dpdxCoarse(s);let dy=dpdyCoarse(s);let pixel=length(abs(dx)+abs(dy));let up=vec2(1.,-1.);
 var k=Skin(vec3(1.),vec2(0.),.8,0.,vec4(0.));
 if(kind<1.5){ // fired clay: sandy, a little porous
  let g=wall_scan(RENDER,s*up,dx*up,dy*up);k.tint=vec3(mix(1.,g.tone,.55));k.tilt=g.slope*vec2(.7,-.7);k.rough=.80;return k;
 }
 if(kind<2.5){
  // Slates split along their grain: no two lie, wear or shine quite alike.
  let size=vec2(.3,.22);var q=s/size;let row=floor(q.y);q.x+=step(1.,row-2.*floor(row/2.))*.5;let one=vec2(floor(q.x),row);let f=fract(q);
  let h=vec3(lm_hash12(one+vec2(2.)),lm_hash12(one+vec2(9.)),lm_hash12(one+vec2(23.)));let near=1.-smoothstep(.035,.10,pixel);let fine=1.-smoothstep(.012,.05,pixel);
  let g=wall_scan(LIME,s*up*vec2(1.9,.8)+h.xy*7.,dx*up*vec2(1.9,.8),dy*up*vec2(1.9,.8));
  k.tint=mix(vec3(1.),(.80+.40*h.z)*mix(vec3(.95,1.01,1.06),vec3(1.05,1.,.95),h.x),near)*mix(1.,g.tone,.8);
  // The lower edge is a hand's breadth of broken stone, five millimetres thick.
  let ragged=(vnoise(vec2(s.x*26.,row*3.1))-.5)*.05;let lip=smoothstep(.925+ragged,.965+ragged,f.y)*fine;let under=(1.-smoothstep(.0,.10,f.y))*near;
  let side=(smoothstep(.975,.99,f.x)-smoothstep(.025,.01,f.x))*fine;
  k.tint*=(1.-.45*under)*(1.-.35*abs(side));
  k.tilt=(h.xy-.5)*vec2(.11,.09)*near+g.slope*vec2(1.,-1.)+vec2(side*.4,lip*.9);
  k.rough=mix(.52,mix(.42,.74,h.z),near);return k;
 }
 // Sheet: pans 60 cm wide between standing seams, laid in lengths of 2 m, as rc_sheet draws them.
 let copper=kind>3.5;let grey=select(rk_grey(base),0.,copper);let at=s.x/.6;let pan=floor(at);let len=s.y*.5+.5*(pan-2.*floor(pan*.5))+lm_hash12(vec2(pan,3.7))*.3;let sheet=floor(len);
 let h=vec2(lm_hash12(vec2(pan,sheet)+vec2(4.)),lm_hash12(vec2(pan,sheet)+vec2(31.)));
 // From farther off sheets are one surface: what sets one apart from the next must fade first,
 // or a whole roof turns into a chequerboard.
 let near=1.-smoothstep(.025,.075,pixel);let fine=1.-smoothstep(.010,.040,pixel);
 let g=wall_scan(METAL,s*up+vec2(pan*.37,pan*.61),dx*up,dy*up);
 // Thin metal bellies between its fixings.
 let belly=vec2((fract(at)-.5)*.09+(vnoise(vec2(pan*7.3+at*.8,s.y*.42))-.5)*.16,(vnoise(vec2(pan*3.7+5.,s.y*.6))-.5)*.13)*near;
 let off=(fract(at+.5)-.5)*.6;let rib=(1.-smoothstep(.008,.017+pixel*.4,abs(off)))*fine;let foot=(1.-smoothstep(.014,.055,abs(off)))*(1.-rib)*fine;
 let lap=fract(len)*2.;// Some joints are pressed flat and hardly show, others gape.
 let gape=lm_hash12(vec2(sheet,pan)+vec2(57.));let fold=(1.-smoothstep(.004+.004*gape,.011+.006*gape+pixel*.4,abs(lap-.02)))*fine*(1.-rib)*mix(.12,1.,gape*gape);
 // White bloom and dust run down from the folds and lie along the seams.
 // Streaks narrower than a pixel or two give way to their mean, or they would crawl.
 let broad=1.-smoothstep(.025,.075,pixel);let thin=1.-smoothstep(.007,.024,pixel);
 let run=.5+(vnoise(vec2(s.x*7.+pan*3.1,s.y*.35))-.5)*.6*broad+(vnoise(vec2(s.x*23.,s.y*1.1))-.5)*.4*thin;
 let bloom=smoothstep(.45,.80,run+.25*(1.-smoothstep(0.,.9,lap))*fine+foot*.25);
 let old=lm_hash12(floor(base.xy*255.)+vec2(7.));
 // Rust starts where water stands, at the folds and seams of an old roof, and runs down.
 let wet=max((1.-smoothstep(.0,.2+1.1*h.x,lap))*smoothstep(.45,.75,run)*step(.80,h.y)*fine,foot*smoothstep(.55,.8,run)*.8)*grey;
 let rust=clamp(wet*(.35+g.last)*smoothstep(.35,.85,old)*1.2,0.,1.)*select(1.,0.,copper);
 let paint=(1.-grey)*select(1.,0.,copper);
 k.tint=vec3(mix(1.,g.tone,select(mix(.22,.50,grey),.12,copper)))*(1.+(h.x-.5)*.10*fine)*mix(1.,select(1.05,.92,copper),bloom)*(1.-.28*foot)*(1.-.30*fold);
 k.tint=mix(k.tint,vec3(.62,.36,.22)*mix(1.,.55,grey),rust*.75);
 k.tilt=belly+g.slope*vec2(.55,-.55)+vec2(sign(off)*rib*.9,fold*.8);
 if(copper){
  // Verdigris grows in long smooth runs, pale where rain spreads it, brown where it is thin.
  let long_=.5+(vnoise(vec2(s.x*4.3+pan*5.1,s.y*.30))-.5)*.65*near+(vnoise(vec2(s.x*17.,s.y*.55+pan))-.5)*.35*thin;
  k.tint*=mix(vec3(.86,.89,.86),vec3(1.10,1.09,1.08),smoothstep(.2,.8,long_));
  k.bare=vec4(.115,.075,.050,smoothstep(.66,.95,1.-long_+foot*.30)*.5*broad);
 }
 if(paint>0.){
  // Brushed paint: chalky on top, chipped to the zinc along seams and joints.
  let edge=max(1.-smoothstep(.0,.085,abs(off)),(1.-smoothstep(.0,.13,lap))*gape);
  let flake=vnoise(s*vec2(61.,47.))*.45+vnoise(s*vec2(19.,13.)+vec2(4.))*.55;
  // Most seams hold. One stretch in ten has gone, one sheet in twelve peels all over,
  // and the lowest hand's breadths above the gutter are worst.
  let seam=lm_hash12(vec2(floor(at+.5),sheet)+vec2(83.));let peel=smoothstep(.915,.96,h.y);
  let ends=floor((edges+vec3(.01))/100.);let low=1.-smoothstep(.05,.55,rc_near(ends,max(edges-ends*100.,vec3(0.)),3.)+flake*.25);
  let gone=edge*.42*smoothstep(.86,.95,seam)+peel*(.13+.22*edge)+low*(.10+.24*old);
  let chip=smoothstep(.66,.70,flake*.62+gone)*fine;
  k.bare=vec4(vec3(.15,.16,.17)*g.tone,chip*paint);
 }
 k.rough=mix(select(mix(.58,.60,grey),.70,copper)+(h.y-.5)*.14*fine,.80,clamp(bloom*.7+rust,0.,1.));

 // Dark sheet is patina or old paint through and through, and mirrors far less.
 // So is the palest: aluminium paint, chalky by its second summer. Zinc in between is half dull.
 let pale=dot(base,vec3(.299,.587,.114));
 k.metal=max(grey*mix(.10,.55,smoothstep(.08,.34,pale))*(1.-.75*smoothstep(.38,.55,pale))*(1.-rust)*(1.-bloom*.45),k.bare.a*paint*.35);return k;
}
// Light thrown back without going into the colour: the sun, and the sky as far as the
// roughness lets it hold together. Grey zinc gives most. xyz to add, w what is left.
fn rk_shine(world:vec3<f32>,m:vec3<f32>,k:Skin,sun_seen:f32)->vec4<f32>{
 let eye=normalize(camera.eye.xyz-world);let sun=light.sun.xyz;let nv=clamp(dot(m,eye),.04,1.);let nl=max(dot(m,sun),0.);
 let f0=mix(.035,.31,k.metal);let h=normalize(eye+sun);let nh=max(dot(m,h),0.);
 let a=k.rough*k.rough;let d=nh*nh*(a*a-1.)+1.;let g=a*.5;
 let spec=min(a*a/(3.14159*d*d)*.25/((nl*(1.-g)+g)*(nv*(1.-g)+g)),3.)*(f0+(1.-f0)*pow(1.-max(dot(h,eye),0.),5.));
 let r=reflect(-eye,m);let up=clamp(r.y,0.,1.);let low=(1.-up)*(1.-up);
 let sky=light.sky.rgb*.31831;let plain=dot(sky,vec3(.299,.587,.114));
 // Square on, a dull face shows the whole sky mixed, not its blue.
 let open=mix(vec3(plain)*vec3(.97,1.,1.03),sky,.35)*mix(.80,1.45,low);
 let seen=mix(mirror_wall(r)*.4,open,smoothstep(-.15,.25,r.y));
 let aslant=max(1.-k.rough,f0)*.75;let share=f0+(aslant-f0)*pow(1.-nv,5.)*step(f0,aslant);
 let whole=select(1.,.45,k.metal<.02);
 return vec4(light.radiance.rgb*(spec*nl*sun_seen)+seen*(share*mix(whole,1.,k.metal)*(1.-.35*k.rough)),1.-f0*.8);
}
