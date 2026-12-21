// Genuine Source webgpu.ts graniteKerb/kerbHeight. Existing scan/grit,
// per-material Source detail/look/closeRelief and shared weather only.
fn surface_kerb_q(p:vec2<f32>,lay:f32)->f32{let v=lay+road_noise(p*23.)*.006;return v-3.12*floor(v/3.12);}
fn surface_kerb_edge(q:f32)->f32{return min(min(q,3.12-q),min(abs(q-1.08),abs(q-2.02)));}
fn surface_kerb_id(lay:f32,q:f32)->f32{return floor(lay/3.12)*3.+step(1.08,q)+step(2.02,q);}
fn surface_kerb_chip(lay:f32)->f32{
 let cell=floor(lay);
 let nick=step(.98,road_noise(vec2(cell,7.)));
 let centre=road_noise(vec2(cell,13.))*.8+.1;
 return (1.-smoothstep(0.,.024,abs(fract(lay)-centre)))*.009*nick;
}
fn surface_kerb_wear(c:vec3<f32>,id:f32,fade:f32,lay:f32,k:f32)->vec3<f32>{
 let ka=max(fwidth(k),.0015);
 let edge=abs(k);
 let chip=surface_kerb_chip(lay);
 let chipped=(1.-smoothstep(chip-ka,chip+ka,edge))*smoothstep(0.,.005,chip)*fade;
 let worn=(1.-smoothstep(0.,max(.025,ka*2.),edge))*fade;
 var stone=c*(1.+worn*.3)*(1.+chipped*.12);
 if k<0. {
  stone*=mix(vec3(.8,.79,.78),vec3(.46,.43,.38),smoothstep(.01,.13,-k));
  let scraped=smoothstep(.45,.7,road_noise(vec2(lay*.27,id*.13+5.)));
  let smear=smoothstep(.35,.7,road_noise(vec2(lay*2.2,k*55.)))*smoothstep(.02,.045,-k)*(1.-smoothstep(.08,.13,-k));
  return mix(stone,vec3(.03,.03,.032),scraped*smear*.8*fade);
 }
 // A course of small setts on the pavement side follows the kerb around bends.
 let across=smoothstep(.22-ka,.22+ka,k);
 let centre=floor(lay/.08);
 let gap=abs(fract(lay/.08+.5)-.5)*.08;
 let joint=1.-smoothstep(.002-ka,.002+ka,gap);
 let course=stone*vec3(.37,.39,.42)*(.85+.3*road_hash(vec2(centre,3.)))*(1.-.52*joint);
 return mix(stone,course,across*fade);
}
fn surface_kerb_colour(base:vec3<f32>,p:vec2<f32>,lay:f32,y:f32,k:f32)->vec3<f32>{
 let aa=max(.0015,fwidth(lay)*.62);let q=surface_kerb_q(p,lay);let edge=surface_kerb_edge(q);let joint=1.-smoothstep(.007-aa,.007+aa,edge);let arris=1.-smoothstep(.009,.022,edge)-joint;let id=surface_kerb_id(lay,q);let bed=road_noise(vec2(id,17.3))*.19+.89;let grain=textureSample(asphalt_scan,asphalt_sampler,(vec2(lay,y)+p)*3.1/4.).r-.5;let mineral=vec3(1.+grain*1.7,1.+grain*1.55,1.+grain*1.4);let fine=(vec2(lay,y)+p)*70.;let speck=1.-smoothstep(.7,.86,road_noise(fine))*.25+smoothstep(.74,.9,road_noise(fine+vec2(17.3)))*.14;let fade=1.-smoothstep(.025,.15,aa);let detailed=base*bed*mineral*speck*(1.+(arris*.12-joint*.48)*fade);
 // Source's low-detail material is concrete with the independent Look grit.
 var block=p/vec2(3.,2.4);block.x+=step(1.,block.y-2.*floor(block.y/2.))*.5;let e=min(fract(block),vec2(1.)-fract(block))*vec2(3.,2.4);let dl=1.-smoothstep(.2,.7,length(fwidth(p)));var plain=base*(road_fbm(p*.4)*.12+.9)*mix(.8,1.,smoothstep(.01,.04,min(e.x,e.y))*dl+1.-dl);let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){plain*=(1.-grit.x*.22)*(1.-grit.y*.12*(1.-smoothstep(.12,.42,length(fwidth(p)))));}
 // The joints gather soil and green over where it stays damp.
 let damp=smoothstep(.4,.7,road_noise(p*.35+vec2(19.)));
 let soiled=mix(detailed,detailed*vec3(.62,.58,.5),joint*fade);
 let wear=surface_kerb_wear(grime_moss(soiled,joint*fade*damp*.8,p),id,fade,lay,k);return select(plain,select(detailed,wear,asphalt_frame.control.w>.5),asphalt_frame.control.y>.5);
}
fn surface_kerb_height(p:vec2<f32>,lay:f32,y:f32,k:f32)->f32{let aa=max(.0015,fwidth(lay)*.62);let q=surface_kerb_q(p,lay);let edge=surface_kerb_edge(q);let joint=(1.-smoothstep(.003,max(.016,aa*5.),edge))*(1.-smoothstep(.0022,.0045,aa));let id=surface_kerb_id(lay,q);let lean=(road_noise(vec2(id,4.7))-.5)*.1;let grain=textureSample(asphalt_scan,asphalt_sampler,(vec2(lay,y)+p)*3.1/4.).r-.5;let worn=1.-smoothstep(0.,.03,abs(k));let chip=max(0.,surface_kerb_chip(lay)-abs(k));return (-joint*.005+lean*(q-1.5)+grain*.0007-worn*worn*.007-chip*.2)*(1.-smoothstep(.008,.05,aa))*asphalt_frame.control.y*asphalt_frame.control.w;}
