// Source shading.ts PATTERNS_GLSL +groundSeason.ts, using existing noise/GRIT.
struct LandSeason{grass:array<vec4<f32>,5>,wood:vec4<f32>,field:vec4<f32>,bed:vec4<f32>,cut:vec4<f32>};
struct LandLayer{colour_alpha:vec4<f32>,properties:vec4<f32>};
@group(1) @binding(5) var<uniform> land_season:LandSeason;
@group(1) @binding(6) var<uniform> land_layer:LandLayer;
@vertex fn vs_land(@location(0) position:vec3<f32>,@location(1) lay:f32)->Output{var o:Output;o.world=position;o.normal=vec3(0.,1.,0.);o.color=land_layer.colour_alpha.rgb;o.clip=camera.view_projection*vec4(position,1.);o.view_depth=o.clip.w;o.lay=lay;return o;}
@vertex fn vs_land_road(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) colour:vec3<f32>,@location(3) uv:vec2<f32>)->Output{
    var o:Output;
    let shadow=land_layer.properties.w>.5;
    o.world=position+select(vec3(0.),vec3(3.,0.,3.5),shadow);
    o.normal=normal;o.color=select(colour,land_layer.colour_alpha.rgb,shadow);
    o.clip=camera.view_projection*vec4(o.world,1.);
    o.view_depth=o.clip.w;o.lay=uv.x;
    return o;
}
@vertex fn vs_land_base(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) colour:vec3<f32>)->Output{var o:Output;o.world=position;o.normal=normal;o.color=land_layer.colour_alpha.rgb;o.clip=camera.view_projection*vec4(position,1.);o.view_depth=o.clip.w;o.lay=0.;return o;}
fn land_hash32(p:vec2<f32>)->vec3<f32>{var q=fract(vec3(p.x,p.y,p.x)*vec3(.1031,.1030,.0973));q+=vec3(dot(q,q.yxz+vec3(33.33)));return fract((q.xxy+q.yzz)*q.zyx);}
fn land_stones(p:vec2<f32>)->vec2<f32>{let i=floor(p);let f=fract(p);var d1=64.;var d2=64.;var id=0.;for(var y= -1;y<=1;y++){for(var x= -1;x<=1;x++){let g=vec2(f32(x),f32(y));let h=land_hash32(i+g);let r=g+h.xy*.8+vec2(.1)-f;let d=dot(r,r);if(d<d1){d2=d1;d1=d;id=h.z;}else if(d<d2){d2=d;}}}return vec2(sqrt(d2)-sqrt(d1),id);}
// webgpu.ts flowers. Blend the projected flower heads into the same
// seasonal drift colour as their individual cells become subpixel.
fn land_blossoms(c:vec3<f32>, p:vec2<f32>, clump:f32, width:f32)->vec3<f32>{
    let bloom = land_season.wood.w;
    let cluster = smoothstep(.25,.7,road_noise(p*2.5+vec2(5.)));
    let daisies = bloom*smoothstep(.4,.75,road_noise(p*.45+vec2(23.)))*cluster*.95;
    let dandelions = bloom*((1.-smoothstep(.2,.5,clump))*.22+.02);
    var out = mix(c,vec3(.82,.8,.74),daisies*.12);
    out = mix(out,vec3(.8,.6,.08),dandelions*.25);
    let seen = 1.-smoothstep(.015,.04,width);
    if(seen>0.){
        let g = p/.08;
        let cell = floor(g);
        let h = road_hash(cell+vec2(7.7));
        let pick = road_hash(cell+vec2(3.1));
        let white = step(pick,daisies);
        let yellow = step(1.-dandelions,pick);
        let small = h*.0035+.0075;
        let large = h*.005+.015;
        let head = select(small,large,yellow>.5);
        let room = 1.-head*25.;
        let offset = (fract(g)-((fract(h*vec2(13.1,29.3))-vec2(.5))*room+vec2(.5)))*.08;
        let r = length(offset);
        let a = atan2(offset.y,offset.x);
        let edge = max(width*.5,.0015);
        let tip = small*(abs(cos(a*7.+h*40.))*.3+.7);
        let petals = 1.-smoothstep(tip-edge,tip+edge,r);
        let eye = 1.-smoothstep(small*.3-edge,small*.3+edge,r);
        let pink = smoothstep(small*.6,small,r)*step(.6,fract(h*53.7))*.6;
        let daisy = mix(mix(vec3(.84,.83,.79),vec3(.8,.52,.6),pink),vec3(.86,.62,.08),eye);
        let rim = large*(sin(a*23.+h*31.)*.07+sin(a*37.+h*17.)*.05+.88);
        let florets = 1.-smoothstep(rim-edge,rim+edge,r);
        let dandelion = mix(vec3(.82,.42,.04),vec3(.88,.7,.1),smoothstep(0.,large*.7,r))*(1.-abs(sin(a*60.))*.15);
        let shade = (1.-smoothstep(head,head*1.5,r))*(white+yellow)*.3;
        let close = mix(c*(1.-shade),daisy,petals*white);
        out = mix(out,mix(close,dandelion,florets*yellow),seen);
    }
    return out;
}
// A lawn as it is seen by whoever stands on it: blades in tufts, clover and rosettes among
// them, thatch and bare spots. The sheet lies twice, turned and at another size, so that
// neither its edges nor its rosettes repeat.
fn land_turf(c:vec3<f32>,p:vec2<f32>,x:vec2<f32>,y:vec2<f32>,dry:f32,seen:f32,noise:vec3<f32>,trees:f32)->vec3<f32>{
 let a=mat2x2<f32>(.6157,.4811,-.4811,.6157);let b=mat2x2<f32>(-.2350,.8421,-.8421,-.2350);
 let one=textureSampleGrad(asphalt_scan,asphalt_sampler,a*p,a*x,a*y).a;
 let two=textureSampleGrad(asphalt_scan,asphalt_sampler,b*p,b*x,b*y).a;
 let low=textureSampleGrad(asphalt_grit,asphalt_sampler,b*p.yx,b*x.yx,b*y.yx).ba;
 let patchy=road_noise(p*.41+vec2(67.));
 let v=mix(one,two,smoothstep(.40,.60,noise.x+(two-one)*.35));
 // Thin and dry in one place, thick in another; a hand of bare earth here and there. Under
 // a tree it is thinner still, with moss and last year's leaves in it.
 let under=max(street_at(p).tree,trees);let speck=noise.z;
 let thin=smoothstep(.76,.95,noise.y*.5+(1.-patchy)*.3+speck*.28+under*.22);
 let height=v*(1.-.30*thin);
 var o=lawn_blade(c,height+.10*dry*smoothstep(.45,.7,v));
 let grey=dot(c,vec3(.3,.59,.11));
 o=mix(o,grey*vec3(1.16,1.02,.68)*(.22+v*2.3),thin*(1.-smoothstep(.20,.36,height))*.8);
 o=mix(o,c*vec3(.62,.78,.42)*(.55+1.1*v),under*smoothstep(.45,.75,patchy+(speck-.5)*.5)*(1.-smoothstep(.45,.6,v))*.8);
 // Clover and rosettes, more of them where the grass is thin, with blades over them.
 let plant=smoothstep(0.,.10,low.y-mix(.78,.14,smoothstep(.35,.68,patchy)))*(1.-smoothstep(.54,.70,v)*.7);
 o=mix(o,c*vec3(.76,.95,.90)*(.05+low.x*2.05),plant);
 if(under>.05){o=grime_leaves(o,p,under*.16,length(x)+length(y));}
 return mix(c,o*1.10,seen);
}
// Fallen leaves of all sizes and ages, thick in one place and thin in the next.
fn wood_leaves(c:vec3<f32>,p:vec2<f32>,thick:f32,pixel:f32)->vec3<f32>{
 let turned=vec2(p.x*.82-p.y*.57,p.x*.57+p.y*.82);
 let under=grime_leaves(c,turned*1.31+vec2(road_noise(p*3.3),road_noise(p*3.3+vec2(40.)))*.21,.25+thick*.7,pixel*1.31);
 let over=grime_leaves(under,p*.83+vec2(road_noise(p*2.1+vec2(7.)),road_noise(p*2.1+vec2(60.)))*.3,thick*.75,pixel*.83);
 // Rotting ones are nearly as dark as the earth.
 let old=road_noise(p*23.);
 return mix(c,over*mix(vec3(.30,.33,.42),vec3(.72,.68,.75),old),step(.0005,abs(over.x-c.x)));
}
fn wood_earth(v:f32,speck:f32,clump:f32)->vec3<f32>{
 return mix(vec3(.030,.024,.016),mix(vec3(.076,.060,.036),vec3(.128,.103,.066),speck),smoothstep(.12,.60,v))*(.72+.56*clump);
}
// How much of the floor of a wood shows, by how high the eye is and not by how far it looks:
// walking, the floor stays the same to the last tree. From above the wood keeps its own green.
fn wood_near(x:vec2<f32>,y:vec2<f32>)->f32{
 let long=sqrt(dot(x,x)+dot(y,y));let area=x.x*y.y-x.y*y.x;
 return 1.-smoothstep(.012,.032,2.83*area*area/max(long*long*long,1e-12));
}
// Earth and leaves that lie past the edge of a wood, in tongues over the first metre or two
// of the lawn. `laid` runs from 1 at the edge to 0 six metres out.
fn wood_fringe(i:Output,front:bool,laid:f32)->vec4<f32>{
 let p=vec2(i.world.x,-i.world.z);let x=dpdx(p);let y=dpdy(p);let seen=wood_near(x,y);
 // The other soft edges, along walls and streets, have no wood behind them.
 if(land_layer.properties.y<.5||seen<=0.||laid<.6){return vec4(0.);}
 let a=mat2x2<f32>(.5157,.4811,-.4811,.5157);let v=textureSampleGrad(asphalt_scan,asphalt_sampler,a*p,a*x,a*y).a;
 let clump=road_noise(p*1.27+vec2(51.));let speck=road_noise(p*6.1+vec2(9.));
 let out=laid*6.-5.+(clump-.5)*2.1+(speck-.5)*.8+(v-.5)*.7;
 // Darker in the rain, as the wood's own floor is, and gone under snow.
 let sky=asphalt_frame.weather;
 let c=grime_leaves(wood_earth(v,speck,clump),p,.3,length(x)+length(y))*mix(1.,.78,clamp(sky.x,0.,1.));
 return vec4(source_ground_lit(c,normalize(select(-i.normal,i.normal,front)),i.world,0.),smoothstep(-.10,.30,out)*seen*(1.-smoothstep(.01,.25,sky.y)));
}
// The floor of a wood: humus and rotting leaves with twigs in them, thin grass where light
// gets in, ivy, and dead leaves on top. `far` is the colour it has from above.
fn wood_floor(far:vec3<f32>,p:vec2<f32>)->vec3<f32>{
 let x=dpdx(p);let y=dpdy(p);let pixel=length(x)+length(y);
 let seen=wood_near(x,y);
 if(seen<=0.){return far;}
 let a=mat2x2<f32>(.5157,.4811,-.4811,.5157);let b=mat2x2<f32>(-.128,.349,-.349,-.128);
 let v=textureSampleGrad(asphalt_scan,asphalt_sampler,a*p,a*x,a*y).a;
 let low=textureSampleGrad(asphalt_grit,asphalt_sampler,b*p,b*x,b*y).ba;
 let light=road_noise(p*.31+vec2(3.));let clump=road_noise(p*1.27+vec2(51.));
 let speck=mix(.5,road_noise(p*6.1+vec2(9.)),1.-smoothstep(.05,.12,pixel));
 var o=wood_earth(v,speck,clump);
 if(pixel<.1){o=wood_leaves(o,p,clamp(clump*.9+speck*.5-.30,0.,1.),pixel);}
 let grass=smoothstep(.56,.84,light*.5+clump*.3+speck*.2)*.85;
 o=mix(o,lawn_blade(vec3(.074,.112,.040)*(.75+.5*speck),v),grass*smoothstep(.22,.42,v+(speck-.5)*.2));
 let ivy=smoothstep(.56,.68,road_noise(p*.37+vec2(88.))+(clump-.5)*.3)*smoothstep(0.,.08,low.y-.10);
 o=mix(o,vec3(.026,.050,.019)*(.25+2.*low.x),ivy);
 return mix(far,o,seen);
}
fn land_grass(c0:vec3<f32>,p:vec2<f32>,season:vec4<f32>)->vec3<f32>{return land_green(14u,c0,p,season);}
// Lawns and meadows, woods (6) and groves (31), whose grass is thin all over.
fn land_green(id:u32,c0:vec3<f32>,p:vec2<f32>,season:vec4<f32>)->vec3<f32>{
 var c=c0;let clump=lawn_clump(p);let hand=road_noise(p*2.3+vec2(17.));
 if(id==6u){c=c0*land_season.wood.rgb*(.75+.45*road_fbm(p*.12))+vec3((road_noise(p*3.)-.5)*.05);}
 else{c=lawn_tone(c0,p,season,clump,land_detail(p,1.2))*(1.+(hand-.5)*.2*land_detail(p,.45));}
 if(id==6u){return wood_floor(c,p);}
 let d=land_detail(p,.2);let speck=road_noise(p*13.);
 if(d>0.){c*=1.+((road_noise(p*7.3+vec2(5.))-.5)*.30+(speck-.5)*.30*land_detail(p,.12))*d;}
 // The narrow side of a pixel: a lawn seen along the ground still shows its blades across.
 let x=dpdx(p);let y=dpdy(p);let narrow=min(length(x),length(y));let seen=1.-smoothstep(.010,.034,narrow);
 if(seen>0.){c=land_turf(c,p,x,y,clamp(season.w-.4,0.,1.)*.6,seen,vec3(clump,hand,speck),select(0.,.65,id==31u));}
 return land_blossoms(c,p,clump,length(fwidth(p)));
}
fn land_dirt(c0:vec3<f32>,p:vec2<f32>)->vec3<f32>{var c=c0*(.85+.25*road_fbm(p*.5));let d=land_detail(p,.08);if(d>0.){c+=vec3((road_noise(p*12.)-.5)*.08*d);}return c;}
fn land_flower(c:vec3<f32>,p:vec2<f32>)->vec3<f32>{let soil=land_dirt(c,p);if(land_season.bed.x<=.01){return soil;}let pick=road_hash(floor(p/40.+vec2(road_noise(p*.2),road_noise(p*.2+vec2(9.)))*.5)+vec2(land_season.bed.z*17.));var bloom=vec3(.88,.72,.08);if(pick<.25){bloom=vec3(.62,.05,.05);}else if(pick<.42){bloom=vec3(.82,.3,.45);}else if(pick<.58){bloom=vec3(.86,.85,.8);}else if(pick<.72){bloom=vec3(.36,.12,.5);}else if(pick<.86){bloom=vec3(.88,.4,.04);}let cover=smoothstep(.3,.55,road_fbm(p*3.1)*.55+road_noise(p*9.)*.45);let d=land_detail(p,.15);let leaf=vec3(.09,.18,.055)*(.75+.5*road_noise(p*5.3+vec2(3.)));var fl=0.;if(d>0.){fl=smoothstep(.55,.72,road_noise(p*31.)*.7+road_noise(p*67.+vec2(4.))*.3)*cover*d;}let near=mix(soil,mix(leaf,bloom*(.8+.4*road_noise(p*13.)),fl*land_season.bed.y),cover);let far=mix(soil,mix(leaf*1.1,bloom,.45*land_season.bed.y),.85);return mix(soil,mix(far,near,d),land_season.bed.x);}
// Crushed stone, close enough to read individual facets between sleepers.
// Fade the individual faces before their footprint is smaller than a pixel.
fn land_ballast(base:vec3<f32>,p:vec2<f32>)->vec3<f32>{
 let dust=road_fbm(p*.6);
 let c=base*mix(vec3(.71,.81,.94),vec3(.99,.97,.94),dust);
 let foot=length(fwidth(p));
 let detail=1.-smoothstep(.009,.051,foot);
 var gravel=c*(.83+.28*road_noise(p*3.2));
 if(detail>0.){
    // Break the regular joints between neighbouring stones. Keep the
    // smallest chips below the antialiasing cutoff in a moving cab.
    let jitter=vec2(road_noise(p*34.),road_noise(p*37.+vec2(7.4)))-.5;
    let s=land_stones(vec2(dot(p,vec2(20.,12.)),dot(p,vec2(-13.,23.)))+.49*jitter);
    let chip=(road_noise(p*93.)-.5)*(1.-smoothstep(.004,.019,foot));
    let face=smoothstep(.005,.23,s.x+.17*chip);
    let stone=mix(vec3(.49,.46,.43),vec3(1.55,1.6,1.66),s.y);
    let facet=mix(.38,1.15,face)*(1.+.63*chip+.47*jitter.y);
    gravel=mix(gravel,c*stone*facet,detail);
 }
 return gravel*(.82+.29*dust+.12*road_noise(p*1.6));
}
fn land_pattern(id:u32,c0:vec3<f32>,p:vec2<f32>,q:vec2<f32>)->vec3<f32>{var c=c0;if(id==5u||id==6u||id==7u||id==13u||id==14u||id==15u||id==31u){c=land_green(id,c,p,land_season.grass[u32(land_layer.properties.y)]);if(id==7u){c*=.94+.1*step(.5,fract(p.x/6.));}return c;}if(id==25u){return land_flower(c,p);}if(id==11u){return land_ballast(c,p);}if(id==12u){c*=land_season.field.rgb;let cell=floor(p/90.);let a=road_hash(cell)*3.1416;let t=road_hash(cell+vec2(3.7));let row=fract(dot(p,vec2(cos(a),sin(a)))/1.6);c*=mix(vec3(.95,1.02,.9),vec3(1.07,1.,.88),t);c*=1.-.1*smoothstep(.35,.5,abs(row-.5))*land_detail(p,1.2);c*=.9+.2*road_fbm(p*.03);let fine=land_detail(p,.15);if(fine>0.){c+=vec3((road_noise(p*6.)-.5)*.04*fine);}return c;}if(id==9u){let b=land_blocks(q,vec2(3.,2.4));c*= (.9+.12*road_fbm(q*.4))*mix(.8,1.,smoothstep(.01,.04,b.x)*land_detail(q,1.)+1.-land_detail(q,1.));}if(id==4u){let d=land_detail(q,.4);var s=c*.95;if(d>0.){let b=land_blocks(q,vec2(.6,.4));s=mix(s,mix(c*.72,c*(.9+.15*b.y),smoothstep(.004,.015,b.x)),d);}c=s*(.93+.14*road_fbm(q*.15));}return c;}
// The entries below are compiled one by one. Direct3D's compiler takes far longer over
// one entry with two of these surfaces than over two entries with one each, so an entry
// holds only what its layers show; land_use.rs chooses between them.
// Ground laid with a pattern: the road finishes, which are never poured (4 and 9).
fn land_ground(i:Output,front:bool,id:u32)->vec4<f32>{
 let p=vec2(i.world.x,-i.world.z);let q=vec2(cos(i.lay)*p.x+sin(i.lay)*p.y,-sin(i.lay)*p.x+cos(i.lay)*p.y);
 return land_finish(i,land_pattern(id,i.color,p,q),select(-i.normal,i.normal,front),p,id);
}
fn land_surface(i:Output,front:bool,id:u32)->vec4<f32>{let p=vec2(i.world.x,-i.world.z);let q=vec2(cos(i.lay)*p.x+sin(i.lay)*p.y,-sin(i.lay)*p.x+cos(i.lay)*p.y);
 var normal=select(-i.normal,i.normal,front);
 var c:vec3<f32>;
 if((id==4u||id==9u)&&asphalt_frame.control.y*asphalt_frame.control.w>.5){
   let finish=land_pours(i.color,q,id==4u);
   c=finish.rgb;
   normal=land_tilt(i.world,normalize(normal),finish.a);
   normal=ground_tilt(normal,vec2(cos(i.lay)*land_lean.x-sin(i.lay)*land_lean.y,sin(i.lay)*land_lean.x+cos(i.lay)*land_lean.y));
 }else{
   c=land_pattern(id,i.color,p,q);
 }
 return land_finish(i,c,normal,p,id);
}
fn land_finish(i:Output,c0:vec3<f32>,normal:vec3<f32>,p:vec2<f32>,id:u32)->vec4<f32>{
 var c=c0;let laid=id==4u||id==9u;let open=laid&&asphalt_frame.control.z>.5;
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(open){c*=(1.-grit.x*.22)*(1.-grit.y*.12*land_detail(p,.6));}if(open){c=worn_pavement(c,p,street_at(p),land_joint,length(fwidth(p)));}
 // One garden differs from the next in drifts, not as a tinted polygon.
 var solid=1.;if(id==30u){solid=1.5*smoothstep(.3,.75,road_fbm2(p*.16+vec2(41.))*.85+road_noise(p*1.3)*.15);}
 return land_weathered(i,c,normal,p,id<=4u||id==9u||(id>=22u&&id<30u),id==1u||id==2u,open,f32(laid),solid);
}
// Rain, snow and light. `open` ground has a gloss of its own (land_rough) and `fine`
// is how much of the wet follows it; `solid` is the share of a layer that is there.
fn land_weathered(i:Output,c0:vec3<f32>,normal:vec3<f32>,p:vec2<f32>,paved:bool,road:bool,open:bool,fine:f32,solid:f32)->vec4<f32>{
 var c=c0*source_ground_relief(p);let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(paved&&w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}let soaked=ground_soak(wet,1.4-land_rough,land_detail(p,.12)*fine);if(wet>.01){let pixel=length(fwidth(p));if(paved){c=wet_ground(c,p,street_at(p),wet,soaked,.55,land_joint*.03-.035,pixel);shine=(.1+.4*wet_pool)*wet;}
  // Trodden earth goes dark, and water stands in its hollows.
  else if(open){c=wet_ground(c,p,street_at(p),wet,soaked,.6,-.03,pixel);wet_film*=.3;shine=.3*wet_pool*wet;}else{c*=mix(1.,.78,soaked);}}if(w.y>.01){let lie=select(select(1.,.15+.85*w.z,paved),w.z,road);let n=road_fbm2(p*.3+vec2(9.));let cover=smoothstep(n*.6,n*.6+.25,w.y*lie*1.15);var snow=vec3(.78,.8,.84)*(.94+.06*road_noise(p*4.));if(paved){snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);}c=mix(c,snow,cover);shine*=1.-cover;wet_covered(cover);}c=source_dig_colour(c,i.world,true);var lit:vec3<f32>;if(open){lit=ground_finish(c,normalize(normal),normalize(i.normal)*sign(dot(i.normal,normal)),i.world,mix(land_rough,mix(.42,.14,smoothstep(.1,.45,shine))+.3*land_joint,soaked),shine);}else{lit=source_ground_lit(c,normalize(normal),i.world,shine);}lit=wet_light(lit,normalize(normal),i.world);return source_apply_fog(vec4(max(lit,vec3(0.)),land_layer.colour_alpha.a*solid),i.view_depth);}

// A mend is asphalt of its own age (sop-world land_use/mends.rs): the lay holds
// 8 x tone plus the metres to its sawn edge, known up to .12.
fn road_mended(i:Output)->vec4<f32>{
    let p=vec2(i.world.x,-i.world.z);
    let tone=floor(i.lay/8.);
    road_mend_way=ground_gradient(p,i.lay);
    let h=grime_hash(vec2(tone,tone*.37+3.));
    let pixel=length(fwidth(p));
    let edge=i.lay-tone*8.+(road_noise(p*9.)-.5)*.012;
    road_mend=vec3(edge,h.y,select(1.,2.,h.x<.55));
    // Fresh asphalt is a shade darker, then it bleaches past the road around it.
    let shade=select(mix(.82,1.06,h.z),mix(.6,.8,h.z),h.x<.55);
    var o=i;
    // Of the road's own colour (sop-world bounded.rs).
    o.color=vec3(.195,.192,.19)*shade*mix(vec3(1.),vec3(.98,1.,1.015),step(h.x,.55));
    o.normal=vec3(0.,1.,0.);
    let c=road_surface(o,o.normal,false,true);
    // The kerb and the pavement behind it stay whole.
    let inside=smoothstep(-.04,.04,(ground_cue(p).r-.5)*6.4-.1);
    return vec4(c.rgb,smoothstep(0.,max(pixel*1.5,.012),edge)*inside);
}
// An old line or a utility's spray (tones from 64 up).
fn road_marked(i:Output)->vec4<f32>{
    let p=vec2(i.world.x,-i.world.z);
    let tone=floor(i.lay/8.);
    let pixel=length(fwidth(p));
    if(tone>=68.){
        // An old line: crumbs of paint left in the hollows, or the black that hid it.
        let black=tone>=69.;let crumbs=road_noise(p*61.)*.5+road_noise(p*17.)*.3+road_noise(p*2.1)*.4;
        let c=select(vec3(.3,.295,.28),vec3(.03,.03,.032),black)*source_ground_relief(p);
        let lit=ground_finish(c,vec3(0.,1.,0.),vec3(0.,1.,0.),i.world,select(.85,.55,black),0.);
        let left=mix(.42,smoothstep(select(.62,.42,black),select(.86,.7,black),crumbs),1.-smoothstep(.01,.05,pixel));
        return vec4(source_apply_fog(vec4(lit,1.),i.view_depth).rgb,left*select(.75,.85,black)*min(1.,.1/max(pixel,.05)));
    }
    let inks=array<vec3<f32>,4>(vec3(.82,.17,.03),vec3(.03,.15,.55),vec3(.78,.55,.03),vec3(.72,.72,.7));
    let c=inks[u32(tone)&3u]*source_ground_relief(p);
    let dust=smoothstep(.3,.62,road_noise(p*61.)*.6+road_noise(p*17.)*.4);
    let lit=source_ground_lit(c,vec3(0.,1.,0.),i.world,0.);
    return vec4(source_apply_fog(vec4(lit,1.),i.view_depth).rgb,dust*.75*min(1.,.03/max(pixel,.01)));
}
// Two courses of setts along the kerb (sop-world land_use/kerb_row.rs). The lay holds
// their direction in steps of two degrees and how far across them this point lies.
fn kerb_row(i:Output)->vec4<f32>{
    let p=vec2(i.world.x,-i.world.z);let code=i.lay-1024.;
    let way=floor(code*.5);let across=clamp(code-way*2.-.5,0.,.9999)*2.;let row=floor(across);
    let a=way*3.14159265/90.;let axes=vec2(cos(a),-sin(a));
    let foot=mat2x2<f32>(axes,vec2(-axes.y,axes.x))*mat2x2<f32>(dpdx(p),dpdy(p));
    // Grey 15/17 granite at road level, darkened by runoff against the kerb.
    let course=.16;
    let c=vec3(.108,.109,.111)*mix(.72,1.,smoothstep(0.,1.4,across));
    let stone=setts_stone(vec2(p.x*axes.x-p.y*axes.y,(across-row-.5)*course),way*2.+row+977.,course,.17);
    let bed=setts_bed(c,Laid(stone,vec2(1.,0.)),p,.25,foot);
    let lit=setts_lit(i,vec3(0.,1.,0.),true,p,axes,bed.colour,bed,street_at(p),0.);
    // From above two courses are thinner than a pixel and only tint the edge.
    return vec4(lit.rgb,1.-.65*smoothstep(.07,.2,min(length(foot[0]),length(foot[1]))));
}
// A cellar light at the foot of a house (sop-world land_use/cellar.rs): bars, a pierced
// plate or glass prisms in an iron frame, over a shaft full of leaves and dust.
fn cellar_light(i:Output)->vec4<f32>{
    let p=vec2(i.world.x,-i.world.z);let code=i.lay-2048.;let kind=floor(code/512.);let rest=code-kind*512.;
    let way=floor(rest*.5);let across=clamp(rest-way*2.-.5,0.,1.);
    let a=way*3.14159265/90.;let dir=vec2(cos(a),sin(a));let s=dot(p,dir);
    let foot=mat2x2<f32>(dpdx(p),dpdy(p));let along=max(abs(dot(foot[0],dir))+abs(dot(foot[1],dir)),.0008);
    let level=max(fwidth(across),.004);let pixel=length(vec2(length(foot[0]),length(foot[1])));
    // How much iron or glass a pixel holds, and the slope of its rounded edge along the wall.
    let pitch=select(select(.031,.045,kind>.5),.092,kind>1.5);let half_=select(select(.0062,.0135,kind>.5),.038,kind>1.5);
    let cell=(fract(s/pitch)-.5)*pitch;let row=(fract(across*select(5.,3.,kind>1.5))-.5)*select(.066,.11,kind>1.5);
    var inner=half_-abs(cell);var lean=clamp(-cell/half_,-1.,1.);
    if(kind>.5&&kind<1.5){inner=length(vec2(cell,row))-.0105;lean=0.;}
    if(kind>1.5){inner=min(inner,.047-abs(row));}
    let mean=select(select(.4,.83,kind>.5),.72,kind>1.5);
    let solid=mix(clamp(inner/along+.5,0.,1.),mean,smoothstep(.5,1.4,along/pitch));
    let frame=max(1.-smoothstep(.07-level,.07+level,across),smoothstep(.93-level,.93+level,across));
    let sunny=source_ground_relief(p);let near=1.-smoothstep(.003,.012,pixel);
    let patchy=road_noise(p*7.);let fine=road_noise(p*83.);
    // Soles keep the iron bright in the middle, rust and dirt sit by the wall.
    let worn=smoothstep(.4,.95,patchy*.35+across*.4+road_noise(p*31.)*.25)*mix(1.,.45+.8*fine,near);
    let rust=mix(vec3(.05,.04,.034),vec3(.115,.058,.03),smoothstep(.4,.8,road_noise(p*19.)*.7+patchy*.3));
    let iron=mix(rust,vec3(.13,.128,.122),worn*.65);
    let sludge=road_noise(p*37.+vec2(5.));let shaft=mix(vec3(.004),vec3(.03,.021,.012),smoothstep(.6,.85,sludge)*.6);
    var c=mix(shaft,iron,solid);var rough=mix(.95,mix(.82,.42,worn),solid);
    if(kind>1.5){
        // Old glass: green in its depth, scratched white, now and then patched with mortar.
        let id=road_hash(vec2(floor(s/pitch),floor(across*3.)+way));let scratch=smoothstep(.3,.9,road_noise(p*210.)*.35+fine*.3+patchy*.35);
        let glass=select(mix(vec3(.022,.04,.034),vec3(.19,.21,.19),scratch*.55),vec3(.23,.22,.2),id<.09);
        c=mix(iron*.8,glass,solid*(1.-frame));rough=mix(.8,select(mix(.34,.62,scratch),.9,id<.09),solid*(1.-frame));
    }else{c=mix(c,iron,frame);rough=mix(rough,mix(.82,.42,worn),frame);}
    c*=sunny*mix(.62,1.,smoothstep(0.,.5,across));
    let wet=asphalt_frame.weather.x;c*=mix(1.,.7,wet);rough=mix(rough,min(rough,.25),wet*max(solid,frame)*.8);
    let tilt=dir*lean*lean*lean*select(.8,.12,kind>1.5)*near*(1.-frame)*solid*asphalt_frame.control.y;
    let lit=ground_finish(c,normalize(vec3(tilt.x*-1.,1.,tilt.y)),vec3(0.,1.,0.),i.world,rough,wet*.12*max(solid,frame));
    return vec4(source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth).rgb,mix(1.,.8,smoothstep(.03,.1,pixel)));
}
// From the stairs of the metro the ground lies overhead: its underside, wanted in
// tunnels, would hide the sky there.
fn under_ground(front:bool)->bool{return !front && fract(asphalt_frame.control.z)>.1;}
fn wear_hidden(i:Output,front:bool)->bool{
    let dig=source_dig();
    return !front || source_cut_hidden(i.world) || distance(i.world.xz,dig.xy)<dig.z;
}
// Pattern 255. Mends and cellar lights have an entry of their own (`fs_wear_mend`).
@fragment fn fs_wear(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
    if wear_hidden(i,front) {discard;}
    if i.lay>=1000. {return kerb_row(i);}
    if i.lay>=8. {return road_marked(i);}
    // webgpu/soft.ts. Linearized display colour (.08,.07,.06),
    // squared interpolated alpha, no weather lighting or fog.
    let colour=vec3(.0071944093,.0059810596,.0048963101)/max(abs(land_season.bed.w),.001);
    // A sliver seen edge-on reads its lay outside the triangle, in the hundreds.
    let laid=clamp(i.lay,0.,1.);
    let dark=laid*laid*land_layer.colour_alpha.a;let fringe=wood_fringe(i,front,laid);
    let all=1.-(1.-dark)*(1.-fringe.a);
    return vec4((fringe.rgb*fringe.a+colour*dark*(1.-fringe.a))/max(all,.0001),all);
}
@fragment fn fs_wear_mend(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
    if wear_hidden(i,front) {discard;}
    if i.lay>=2000. {return cellar_light(i);}
    return road_mended(i);
}
@fragment fn fs_land(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if under_ground(front) {return vec4(0.);}return land_surface(i,front,u32(land_layer.properties.x));}
@fragment fn fs_land_cut(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if under_ground(front) {return vec4(0.);}let c=land_ground(i,front,u32(land_layer.properties.x));if(source_cut_hidden(i.world)){discard;}return c;}
// Asphalt (pattern 1): the base, and the courtyards laid over it.
fn base_road(i:Output,front:bool)->vec4<f32>{return road_surface(i,normalize(select(-i.normal,i.normal,front)),false,true);}
@fragment fn fs_base(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if under_ground(front) {return vec4(0.);}return base_road(i,front);}
@fragment fn fs_base_cut(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{let c=base_road(i,front);if(source_cut_hidden(i.world)){discard;}return c;}
@fragment fn fs_base_reveal(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if under_ground(front) {return vec4(0.);}let c=base_road(i,front);if(!source_cut_hidden(i.world)){discard;}return c;}

// surface.ts GROUND_DEPTH reuses the fully refined ground. The overhead
// lattice is already lowered by tiles.ts depthOnlyGround in the worker.
// A depth sheet a few centimetres behind a surface has to take the same rounding
// as that surface. Eight kilometres from the city's origin a position moved in
// world space rounds by more than the gap, and the sheet then cuts holes.
fn sheet_clip(surface:vec3<f32>,offset:vec3<f32>)->vec4<f32>{
    return camera.view_projection*vec4(surface,1.)+camera.view_projection*vec4(offset,0.);
}
@vertex fn vs_street_depth(@location(0) position:vec3<f32>)->Output {
    var o:Output;
    let offset=vec3(0.,-0.3,0.);
    o.world=position+offset;
    o.clip=sheet_clip(position,offset);
    o.view_depth=o.clip.w;
    return o;
}
@fragment fn fs_ground_depth(i:Output)->@location(0) vec4<f32>{
    if(source_cut_hidden(i.world)){discard;}
    return vec4(0.);
}

// surface.ts step walls. Instance one is the street-only depth sheet.
// Each vertical quad projects onto a single segment, hence laying.ts
// counts its edge more than once and has no unique outline direction.
@group(1) @binding(7) var quay_map:texture_2d<f32>;
@group(1) @binding(8) var concrete_map:texture_2d<f32>;
@group(1) @binding(9) var quay_sampler:sampler;
@vertex fn vs_wall_panel(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) colour:vec3<f32>,@location(3) uv:vec2<f32>)->Output{
    var o:Output;
    o.world=position;
    o.normal=normal;
    o.color=colour;
    o.wear_local=vec3(uv,0.);
    o.lay=0.;
    o.clip=camera.view_projection*vec4(position,1.);
    o.view_depth=o.clip.w;
    return o;
}
@fragment fn fs_wall_panel(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
    let lit=wall_surface(i,normalize(select(-i.normal,i.normal,front)),true);
    return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
@vertex fn vs_step_wall(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) colour:vec3<f32>,@location(3) uv:vec2<f32>,@builtin(instance_index) behind:u32)->Output{
    var o:Output;
    let bottom=uv.x<0.;
    let u=select(uv.x,-1.-uv.x,bottom);
    o.wear_local=vec3(u,uv.y,0.);
    var offset=normal*(-0.05*f32(behind));
    if bottom && behind!=0u {offset.y-=.35;}
    o.world=position+offset;
    o.normal=normal;
    o.color=colour;
    o.lay=0.;
    o.clip=sheet_clip(position,offset);
    o.view_depth=o.clip.w;
    return o;
}
@fragment fn fs_wall_back()->@location(0) vec4<f32>{return vec4(0.);}
@fragment fn fs_step_wall(i:Output)->@location(0) vec4<f32>{
    let lit=wall_surface(i,normalize(i.normal),false);
    let c=source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
    if(source_cut_hidden(i.world)){discard;}
    return c;
}
