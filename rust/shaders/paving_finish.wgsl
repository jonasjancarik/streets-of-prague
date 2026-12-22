fn land_detail(p:vec2<f32>,period:f32)->f32{return 1.-smoothstep(period*.2,period*.7,length(fwidth(p)));}
fn land_blocks(p:vec2<f32>,size:vec2<f32>)->vec2<f32>{var q=p/size;q.x+=step(1.,q.y-floor(q.y/2.)*2.)*.5;let c=floor(q);let f=fract(q);let e=min(f,vec2(1.)-f)*size;return vec2(min(e.x,e.y),road_hash(c));}
// webgpu.ts slabAt, slabTilt, stoneSlabs and castConcrete. The colour
// sees chipped edges while normals use the intact joint at the same station.
// How the slab climbs along its two sides; taken from its shape, because a slope read
// from neighbouring pixels breaks into dots where one slab ends.
var<private> land_lean:vec2<f32>;
var<private> land_joint:f32;
// Dry roughness: sawn granite is polished by soles, concrete stays open and matt.
var<private> land_rough:f32=.76;
fn land_pours(c:vec3<f32>,q:vec2<f32>,stone:bool)->vec4<f32>{
 let size=select(vec2(3.,2.4),vec2(.6,.4),stone);
 let row=floor(q.y/size.y);
 let g=q/size+vec2(step(1.,row-2.*floor(row*.5))*.5,0.);
 let id=road_hash(floor(g));
 let f=fract(g);
 let e=min(f,vec2(1.)-f)*size;
 let edge=min(e.x,e.y);
 let chip=edge+(road_noise(q*23.+vec2(id*57.))-.5)*select(.008,.004,stone);
 let aa=max(.0015,length(fwidth(q))*.62);
 // A joint is as blurred as the pixel is wide across it: the long side of a pixel seen
 // from walking height must not wipe out the joints that run away from you.
 let wide=fwidth(q);let across=max(.0015,select(wide.y,wide.x,e.x<e.y)*.62);let thin=min(1.,.0067/across);
 let near=land_detail(q,.05);
 let mid=land_detail(q,.3);
 let fade=1.-smoothstep(.04,.14,across);
 let whole=(1.-smoothstep(.06,.2,min(wide.x,wide.y)))*(1.-smoothstep(.2,.7,max(wide.x,wide.y)));
 let narrow=1.-smoothstep(.0022,.0045,aa);
 let slope=vec2(road_hash(vec2(id,1.3)),road_hash(vec2(id,2.9)))-vec2(.5);
 land_lean=slope*select(.012,.03,stone);
 let grain=(textureSample(asphalt_scan,asphalt_sampler,q*(select(1.4,3.1,stone)/4.)).r-.5)*mid;
 var k=c;
 // Worn arrises round over into the joint, and the joint itself lies flat.
 let reach=select(.02,.012,stone);let side=select(vec2(0.,1.),vec2(1.,0.),e.x<e.y)*sign(f-vec2(.5));
 let rounded=1.-smoothstep(.002,reach,chip);
 land_lean=(land_lean-side*rounded*rounded*.8)*smoothstep(.0005,.004,edge);
 let rub=(vec2(road_noise(q*83.),road_noise(q*83.+vec2(7.)))-vec2(.5))*.2*near;
 land_lean=(land_lean+rub)*(1.-smoothstep(.006,.022,aa))*asphalt_frame.control.y*asphalt_frame.control.w;
 var h=0.;
 if(stone){
   let joint=(1.-smoothstep(.004-across,.004+across,chip))*thin;
   let arris=1.-smoothstep(.006,.02,chip)-joint;
   let verge=1.-smoothstep(.006,.06,chip);
   let tint=mix(vec3(1.04,1.,.95),vec3(.96,.99,1.04),road_hash(vec2(id,8.9)));
   k*=(id*.2+.89)*tint;
   k*=vec3(1.)+vec3(1.5,1.4,1.25)*grain;
   // Sawn granite: pale, grey and black crystals a few millimetres across.
   let sharp=(1.-smoothstep(.0009,.0042,aa*1.6))*near*asphalt_frame.control.w;
   if(sharp>0.){
     let at=mat2x2<f32>(.81,.59,-.59,.81)*q;
     let g=at*400.+(vec2(road_noise(at*260.),road_noise(at*260.+vec2(31.,7.)))-vec2(.5))*1.6;
     let big=grime_grain(g*.43+vec2(71.,13.));let small=grime_grain(g+vec2(big*9.));
     k*=mix(1.,select(select(mix(1.01,1.13,big),.9,small<.46),.55,small<.11)*1.02,sharp*.8);
     // Quartz and mica break smooth, feldspar dull.
     land_rough-=select(-.05,.14,small<.46)*sharp;
   }
   k*=1.+(road_noise(q*150.)-.5)*.16*near;
   land_joint=joint*fade;
   land_rough=mix(land_rough-.12*smoothstep(.3,.7,road_noise(q*.9+vec2(id*23.)))+.14*verge+grain*.25,.97,land_joint);
   k*=road_noise(q*1.7+vec2(id*41.,id*13.))*.14+.93;
   k*=1.-verge*.1+arris*.08*fade;
   k*=mix(1.-(1.-smoothstep(.004,.015,chip))*.28,1.-joint*.55,fade);
   k=mix(c*.95,k,whole)*(.93+.14*road_fbm(q*.15));
 }else{
   let joint=(1.-smoothstep(.005-across,.005+across,chip))*thin;
   let verge=1.-smoothstep(.01,.09,chip);
   let tint=mix(vec3(1.03,1.01,.96),vec3(.97,1.,1.03),road_hash(vec2(id,3.7)));
   k*=((id-.5)*.12+1.)*tint;
   k*=road_noise(q*.45+vec2(id*9.,4.))*.16+.92;
   k*=grain*.6+1.;
   k*=(road_noise(q*vec2(.7,48.)+vec2(id*31.))-.5)*.07*near+1.;
   let fine=road_noise(q*63.);
   k*=1.-smoothstep(.76,.9,fine)*.22*near+(1.-smoothstep(.08,.22,fine))*.12*near;
   // The trowel closed the skin in broad strokes; pores and laitance stay open.
   land_rough=.9-.22*smoothstep(.45,.75,road_noise(q*vec2(1.1,9.)+vec2(id*13.)))*(1.-verge*.6)+.08*smoothstep(.76,.9,fine)*near-grain*.3;
   let damp=road_noise(q*.3+vec2(id*5.,1.));
   k*=1.-smoothstep(.62,.84,damp)*.13;
   let seam=abs(road_noise(q*.8+vec2(id*17.))-.5);
   let broken=step(.6,id)*smoothstep(.48,.6,damp);
   k*=1.-(1.-smoothstep(0.,max(.01,aa*1.4),seam))*min(1.,.0071/aa)*(1.-smoothstep(.02,.045,aa))*broken*mid*.3;
   k=mix(k,k*vec3(.8,.88,.68),(1.-smoothstep(.25,.5,damp))*verge*.55);
   land_joint=joint*fade;land_rough=mix(land_rough,.97,land_joint);
   k*=1.-verge*.1;
   k*=mix(1.-(1.-smoothstep(.01,.04,chip))*.2,1.-joint*.6,fade);
   let d=land_detail(q,1.);
   let b=land_blocks(q,size);
   let old=c*(.9+.12*road_fbm(q*.4))*mix(.8,1.,smoothstep(.01,.04,b.x)*d+1.-d);
   k=mix(old,k,d);
   h-=(1.-smoothstep(0.,.012,seam))*broken*.002*narrow;
 }
 return vec4(k,h*(1.-smoothstep(.008,.05,aa))*asphalt_frame.control.y*asphalt_frame.control.w);
}
fn land_tilt(position:vec3<f32>,n:vec3<f32>,h:f32)->vec3<f32>{
 let a=dpdx(position);
 let b=dpdy(position);
 let r1=cross(b,n);
 let r2=cross(n,a);
 let det=dot(a,r1);
 let grad=(r1*dpdx(h)+r2*dpdy(h))*sign(det);
 return normalize(n*abs(det)-grad);
}
