// Source railProfile/graniteKerb; shared GRIT, accepted cosmetic weather and sky.
struct TramBounds{bounds:vec4<f32>};
struct TramFrame{cut:vec4<f32>,held:vec4<f32>};
@group(2) @binding(0) var<uniform> tram_frame:TramFrame;
@group(2) @binding(1) var tram_mask:texture_2d<f32>;
@group(2) @binding(2) var<uniform> tram_bounds:TramBounds;
fn tram_cut(p:vec3<f32>){let c=tram_frame.cut;if(c.w>0.&&distance(p.xz,c.xz)<c.w&&p.y>c.y){discard;}}
fn tram_keep(p:vec3<f32>){tram_cut(p);let b=tram_bounds.bounds;if(b.z>b.x){let uv=vec2((p.x-b.x)/(b.z-b.x),(-p.z-b.y)/(b.w-b.y));let size=vec2<i32>(textureDimensions(tram_mask));let at=vec2<i32>(floor(vec2(uv.x,1.-uv.y)*vec2<f32>(size)));if(any(at<vec2(0))||any(at>=size)){discard;}if(textureLoad(tram_mask,at,0).r<.5){discard;}}}
fn tram_linear(c:vec3<f32>)->vec3<f32>{return select(c/12.92,pow((c+vec3(.055))/1.055,vec3(2.4)),c>vec3(.04045));}
fn tram_output(position:vec3<f32>,coordinate:f32,instance:u32)->Output{var o:Output;o.world=position;o.normal=vec3(0.,1.,0.);o.color=vec3(1.);o.clip=camera.view_projection*vec4(position,1.);o.view_depth=o.clip.w;o.lay=coordinate;o.source_ground=instance;return o;}
fn tram_normal(p:vec3<f32>,front:bool)->vec3<f32>{let n=cross(dpdx(p),dpdy(p));let up=normalize(select(n,-n,n.y<0.));return select(-up,up,front);}
@vertex fn vs_static_tram(@location(0) position:vec3<f32>,@location(1) coordinate:f32,@builtin(instance_index) instance:u32)->Output{return tram_output(position,coordinate,instance);}
@vertex fn vs_deck_paint(@location(0) position:vec3<f32>,@location(1) coordinate:f32,@location(2) hold:vec3<f32>,@builtin(instance_index) instance:u32)->Output{let depth=(camera.view_projection*vec4(position,1.)).w;let grow=max(1.,tram_frame.held.y*tram_frame.held.x*depth/hold.z)-1.;let world=position+vec3(hold.x,0.,hold.y)*grow;var o=tram_output(world,coordinate,instance%2u);o.paint_hold=vec4(hold,select(0.,coordinate,instance<2u));return o;}
fn tram_band(u:f32,a:f32,b:f32,w:f32)->f32{return smoothstep(a-w,a+w,u)-smoothstep(b-w,b+w,u);}
fn tram_profile(base:vec3<f32>,u:f32,p:vec2<f32>)->vec3<f32>{
 let footprint=fwidth(u);
 let w=max(.004,footprint*.6);
 let keeper=tram_band(u,.1,.235,w);
 let groove=tram_band(u,.25,.483,w);
 let head=tram_band(u,.483,.865,w);
 var steel=(base*.83+vec3(.12,.12,.105)*keeper)*(1.-groove*.58)+vec3(.20,.225,.23)*head+vec3(.064,.069,.066)*tram_band(u,.54,.67,w);
 if(asphalt_frame.control.y*asphalt_frame.control.w>.5){
   let patches=road_noise(p*1.7+vec2(23.));
   let fine=road_noise(p*13.+vec2(5.));
   let rust=mix(vec3(.075,.048,.032),vec3(.12,.07,.042),fine);
   steel=mix(steel,rust*(patches*.5+.75),keeper*.7);
   let grime=mix(vec3(.035,.032,.03),vec3(.09,.05,.03),smoothstep(.4,.7,patches));
   steel=mix(steel,mix(grime,vec3(.2,.18,.15),smoothstep(.62,.78,fine*.5+patches*.5)),groove*.9);
   steel=mix(steel,vec3(.3,.32,.33)*(fine*.15+.92),head*.6);
   let seal=tram_band(u,0.,.1,w)+tram_band(u,.865,1.,w);
   let stained=smoothstep(.55,.8,patches)*.6;
   steel=mix(steel,mix(vec3(.045,.045,.048),vec3(.12,.07,.04),stained),seal*.85);
 }
 return mix(base,steel,1.-smoothstep(.12,.72,footprint));
}
fn tram_granite(base:vec3<f32>,p:vec2<f32>,along:f32,y:f32)->vec3<f32>{let aa=max(.0015,fwidth(along)*.62);var stone=base;if(asphalt_frame.control.y>.5){let q=along+road_noise(p*23.)*.006;let u=q-3.12*floor(q/3.12);let edge=min(min(u,3.12-u),min(abs(u-1.08),abs(u-2.02)));let joint=1.-smoothstep(.007-aa,.007+aa,edge);let arris=1.-smoothstep(.009,.022,edge)-joint;let id=floor(along/3.12)*3.+step(1.08,u)+step(2.02,u);let bed=road_noise(vec2(id,17.3))*.19+.89;let grit=textureSample(asphalt_scan,asphalt_sampler,p*3.1/4.).r-.5;let mineral=vec3(1.+grit*1.7,1.+grit*1.55,1.+grit*1.4);let fine=(vec2(along,y)+p)*70.;let specks=1.-smoothstep(.7,.86,road_noise(fine))*.25+smoothstep(.74,.9,road_noise(fine+vec2(17.3)))*.14;stone=base*bed*mineral*specks*(1.+(arris*.12-joint*.48)*(1.-smoothstep(.025,.15,aa)));}else{var q=p/vec2(3.,2.4);q.x+=step(1.,q.y-floor(q.y/2.)*2.)*.5;let f=fract(q);let edges=min(f,vec2(1.)-f)*vec2(3.,2.4);let d=1.-smoothstep(.2,.7,length(fwidth(p)));stone=base*(.9+.12*road_fbm(p*.4))*mix(.8,1.,smoothstep(.01,.04,min(edges.x,edges.y))*d+1.-d);let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){stone*=(1.-grit.x*.22)*(1.-grit.y*.12*(1.-smoothstep(.12,.42,length(fwidth(p)))));}}return stone;}
fn tram_detail(p:vec2<f32>,size:f32)->f32{return 1.-smoothstep(size*.2,size*.7,length(fwidth(p)));}
fn tram_bumped(world:vec3<f32>,h:f32,front:bool)->vec3<f32>{let n=tram_normal(world,front);let dpx=dpdx(world);let dpy=dpdy(world);let r1=cross(dpy,n);let r2=cross(n,dpx);let det=dot(dpx,r1);let grad=(r1*dpdx(h)+r2*dpdy(h))*sign(det);return normalize(n*abs(det)-grad);}
fn tram_kerb_height(i:Output,p:vec2<f32>)->f32{let aa=max(.0015,fwidth(i.lay)*.62);let q0=i.lay+road_noise(p*23.)*.006;let q=q0-3.12*floor(q0/3.12);let edge=min(min(q,3.12-q),min(abs(q-1.08),abs(q-2.02)));let joint=(1.-smoothstep(.003,max(.016,aa*5.),edge))*(1.-smoothstep(.0022,.0045,aa));let id=floor(i.lay/3.12)*3.+step(1.08,q)+step(2.02,q);let lean=(road_noise(vec2(id,4.7))-.5)*.1;let grain=textureSample(asphalt_scan,asphalt_sampler,(vec2(i.lay,i.world.y)+p)*3.1/4.).r-.5;return (joint*(-.005)+lean*(q-1.5)+grain*.0007)*(1.-smoothstep(.008,.05,aa))*asphalt_frame.control.y;}
fn tram_lit(i:Output,c0:vec3<f32>,id:u32,front:bool)->vec4<f32>{
 let p=vec2(i.world.x,-i.world.z);let w=asphalt_frame.weather;let paved=id==20u||id>=22u;
 var c=c0*source_ground_relief(p);var wet=w.x;if(paved&&w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}var shine=0.;let ripple=tram_detail(p,.12);
 if(wet>.01){c*=mix(1.,select(.78,.6,paved),wet);if(paved){let puddle=smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35)*smoothstep(.35,.9,wet);var gloss=1.;if(id==18u){gloss=tram_band(i.lay,.483,.865,.01)*1.5+.8;}shine=(puddle*.4+gloss*.1)*wet;c*=1.-puddle*.35;if(w.w>.01&&ripple*puddle>0.){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*ripple*puddle;}}}
 if(w.y>.01&&id!=17u){let edge=road_fbm2(p*.3+vec2(9.))*.6;let lie=select(1.,.15+.85*w.z,paved);let cover=smoothstep(edge,edge+.25,w.y*lie*1.15);var snow=vec3(.78,.8,.84)*(road_noise(p*4.)*.06+.94);if(paved){snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);}c=mix(c,snow,cover);shine*=1.-cover;}
 var n=tram_normal(i.world,front);if(id==18u){let aa=max(.004,fwidth(i.lay)*.6);let h=tram_band(i.lay,.25,.483,max(aa,.008))*(-.025)*(1.-smoothstep(.008,.05,aa))*asphalt_frame.control.y;n=tram_bumped(i.world,h,front);}else if(id==27u){n=tram_bumped(i.world,smoothstep(0.,.012,path_border_edge(p,i.lay,i.color.x))*.005*asphalt_frame.control.w,front);}else if(id==20u){n=tram_bumped(i.world,tram_kerb_height(i,p),front);}
 c=source_dig_colour(c,i.world,i.source_ground==1u);var lit=source_ground_lit(c,n,i.world,shine);let slant=1.-max(normalize(asphalt_frame.eye.xyz-i.world).y,0.);let s2=slant*slant;lit+=light.sky_ref.rgb*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);if(id==12u||id==13u||i.source_ground==13u){tram_cut(i.world);}else{tram_keep(i.world);}return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
@fragment fn fs_tram_rail(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tram_lit(i,tram_profile(tram_linear(vec3(58.,59.,61.)/255.),i.lay,vec2(i.world.x,-i.world.z)),18u,front);}
@fragment fn fs_tram_kerb(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tram_lit(i,tram_granite(tram_linear(vec3(171.,167.,158.)/255.),vec2(i.world.x,-i.world.z),i.lay,i.world.y),20u,front);}
@fragment fn fs_tram_asphalt(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{var o=i;o.color=tram_linear(vec3(109.,108.,106.)/255.);let c=road_surface(o,tram_normal(i.world,front),false,i.source_ground!=0u);tram_keep(i.world);return c;}
@fragment fn fs_tram_survey_pavement(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{var o=i;o.color=tram_linear(vec3(146.,144.,140.)/255.);let c=road_surface(o,tram_normal(i.world,front),false,i.source_ground!=0u);tram_cut(i.world);return c;}
@fragment fn fs_tram_survey_road(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{var o=i;o.color=tram_linear(vec3(98.,98.,100.)/255.);let c=road_surface(o,tram_normal(i.world,front),false,i.source_ground!=0u);tram_cut(i.world);return c;}
fn tram_hash32(p:vec2<f32>)->vec3<f32>{var q=fract(vec3(p.x,p.y,p.x)*vec3(.1031,.1030,.0973));q+=vec3(dot(q,q.yxz+vec3(33.33)));return fract((q.xxy+q.yzz)*q.zyx);}
fn tram_stones(p:vec2<f32>)->vec2<f32>{let i=floor(p);let f=fract(p);var d1=64.;var d2=64.;var id=0.;for(var y= -1;y<=1;y++){for(var x= -1;x<=1;x++){let g=vec2(f32(x),f32(y));let h=tram_hash32(i+g);let r=g+h.xy*.8+vec2(.1)-f;let d=dot(r,r);if(d<d1){d2=d1;d1=d;id=h.z;}else if(d<d2){d2=d;}}}return vec2(sqrt(d2)-sqrt(d1),id);}
@fragment fn fs_tram_gravel(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
    // The instance tag is flat and identical for the entire draw. Zero
    // and one retain the original deck and projected street semantics.
    let tag=i.source_ground;
    var material=i;
    if(tag>=2u){material.source_ground=select(0u,1u,(tag>=9u&&tag<=12u)||tag>=18u);}
    let p=vec2(i.world.x,-i.world.z);
    let d=1.-smoothstep(.01,.035,length(fwidth(p)));
    var c=tram_linear(select(select(vec3(153.,148.,138.),vec3(108.,98.,88.),tag==1u),vec3(93.,87.,80.),tag==4u||tag==15u||tag==18u)/255.);
    if(tag==21u){c=tram_linear(vec3(102.,94.,85.)/255.);}
    if(tag==22u){c=tram_linear(vec3(86.,83.,79.)/255.);}
    var g=c;
    if(d>0.){let s=tram_stones(p*22.);g=c*(s.y*.3+.84)*mix(.7,1.,smoothstep(.02,.1,s.x));g=mix(g,c*vec3(1.18,1.16,1.12),step(.94,road_hash(floor(p*7.)))*.5);}
    g=mix(c*(road_noise(p*4.)*.1+.93),g,d)*(road_fbm(p*.35)*.16+.9)*mix(1.,.93,smoothstep(.6,.7,road_fbm(vec2(p.x*.05,p.y*.8)+vec2(5.))));
    if(tag==7u){g=tram_linear(vec3(110.,138.,78.)/255.)*(.82+.32*road_fbm(p*.18));g=mix(g,g*vec3(1.05,.9,.7),smoothstep(.6,.8,road_fbm2(p*.15+vec2(3.)))*.6);g*=1.+(road_noise(p*2.3+vec2(17.))-.5)*.2*tram_detail(p,.45);}
    var id=select(11u,select(12u,13u,tag==8u),tag==7u||tag==8u);
    if(tag==9u){g=tram_linear(vec3(131.,125.,118.)/255.);}
    if(tag==10u){g=tram_linear(vec3(73.,62.,56.)/255.);}
    if(tag==11u){g=tram_linear(vec3(73.,71.,70.)/255.);id=23u;}
    if(tag==12u){g=tram_linear(vec3(170.,169.,164.)/255.);id=17u;}
    if(tag==14u){g=tram_linear(vec3(143.,138.,130.)/255.);}
    if(tag==16u){g=tram_linear(vec3(139.,129.,117.)/255.);}
    if(tag==17u){g=tram_linear(vec3(196.,190.,177.)/255.);id=17u;}
    if(tag==5u||tag==19u){g=tram_linear(vec3(129.,121.,111.)/255.);}
    if(tag==3u||tag==6u||tag==20u){g=tram_linear(vec3(170.,169.,164.)/255.);id=17u;}
    let lit=tram_lit(material,g,id,front);
    // Keep derivative evaluation uniform. The native two-sided variant
    // must not show railway paint through the underside of a bridge.
    if(tag>=2u && tag<=6u && !front){discard;}
    return lit;
}

@fragment fn fs_deck_paint(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 var paint=i;
 paint.color=tram_linear(vec3(239.,237.,228.)/255.);
 let coat=paint_colour(paint);
 let lit=tram_lit(i,coat.rgb,22u,front);
 if(coat.a<.5){discard;}
 return lit;
}

@fragment fn fs_end_curtain(i:Output)->@location(0) vec4<f32>{tram_cut(i.world);return vec4(0.);}

@vertex fn vs_path_border(@location(0) position:vec3<f32>,@location(1) coordinate:f32,@location(2) across:vec3<f32>,@builtin(instance_index) instance:u32)->Output{
 var o=tram_output(position,coordinate,instance);
 o.color=across;
 return o;
}
fn path_border_edge(p:vec2<f32>,lay:f32,k:f32)->f32{
 let q=(lay+(road_noise(p*32.)-.5)*.006)/.22;
 return min(min(k,.13-k),abs(fract(q+.5)-.5)*.22);
}
@fragment fn fs_path_border(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let p=vec2(i.world.x,-i.world.z);
 let k=i.color.x;
 let edge=path_border_edge(p,i.lay,k);
 let aa=max(.001,fwidth(edge)*.6);
 let joint=smoothstep(.003-aa,.005+aa,edge);
 let block=road_noise(vec2(floor(i.lay/.22),7.3))*.28+.86;
 let grain=(textureSample(asphalt_scan,asphalt_sampler,p*3.1/4.).r-.5)*1.6+1.;
 var stone=tram_linear(vec3(183.,175.,160.)/255.)*grain*block*(joint*.54+.46);
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;
 if asphalt_frame.control.z>.5 {stone*=(1.-grit.x*.22)*(1.-grit.y*.12*(1.-smoothstep(.12,.42,length(fwidth(p)))));}
 let flecks=road_noise(p*55.);
 let wear=max(.009,road_noise(p*2.8)*.085+flecks*.055-.045);
 let grass=smoothstep(.008,.11,-k)*.65;
 let soil=mix(vec3(.175,.128,.077),vec3(.14,.20,.057),grass)*grain*(flecks+.55)*(smoothstep(0.,.022,-k)*.49+.51);
 let c=tram_lit(i,select(stone,soil,k<0.),27u,front);
 if k < -wear {discard;}
 return c;
}
