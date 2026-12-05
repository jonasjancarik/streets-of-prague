// Genuine Source webgpu.ts graniteKerb/kerbHeight. Existing scan/grit,
// per-material Source detail/look/closeRelief and shared weather only.
fn surface_kerb_q(p:vec2<f32>,lay:f32)->f32{let v=lay+road_noise(p*23.)*.006;return v-3.12*floor(v/3.12);}
fn surface_kerb_edge(q:f32)->f32{return min(min(q,3.12-q),min(abs(q-1.08),abs(q-2.02)));}
fn surface_kerb_id(lay:f32,q:f32)->f32{return floor(lay/3.12)*3.+step(1.08,q)+step(2.02,q);}
fn surface_kerb_colour(base:vec3<f32>,p:vec2<f32>,lay:f32,y:f32)->vec3<f32>{
 let aa=max(.0015,fwidth(lay)*.62);let q=surface_kerb_q(p,lay);let edge=surface_kerb_edge(q);let joint=1.-smoothstep(.007-aa,.007+aa,edge);let arris=1.-smoothstep(.009,.022,edge)-joint;let id=surface_kerb_id(lay,q);let bed=road_noise(vec2(id,17.3))*.19+.89;let grain=textureSample(asphalt_scan,asphalt_sampler,p*3.1/4.).r-.5;let mineral=vec3(1.+grain*1.7,1.+grain*1.55,1.+grain*1.4);let fine=(vec2(lay,y)+p)*70.;let speck=1.-smoothstep(.7,.86,road_noise(fine))*.25+smoothstep(.74,.9,road_noise(fine+vec2(17.3)))*.14;let fade=1.-smoothstep(.025,.15,aa);let detailed=base*bed*mineral*speck*(1.+(arris*.12-joint*.48)*fade);
 // Source's low-detail material is concrete with the independent Look grit.
 var block=p/vec2(3.,2.4);block.x+=step(1.,block.y-2.*floor(block.y/2.))*.5;let e=min(fract(block),vec2(1.)-fract(block))*vec2(3.,2.4);let dl=1.-smoothstep(.2,.7,length(fwidth(p)));var plain=base*(road_fbm(p*.4)*.12+.9)*mix(.8,1.,smoothstep(.01,.04,min(e.x,e.y))*dl+1.-dl);let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){plain*=(1.-grit.x*.22)*(1.-grit.y*.12*(1.-smoothstep(.12,.42,length(fwidth(p)))));}
 return select(plain,detailed,asphalt_frame.control.y>.5);
}
fn surface_kerb_height(p:vec2<f32>,lay:f32,y:f32)->f32{let aa=max(.0015,fwidth(lay)*.62);let q=surface_kerb_q(p,lay);let edge=surface_kerb_edge(q);let joint=(1.-smoothstep(.003,max(.016,aa*5.),edge))*(1.-smoothstep(.0022,.0045,aa));let id=surface_kerb_id(lay,q);let lean=(road_noise(vec2(id,4.7))-.5)*.1;let grain=textureSample(asphalt_scan,asphalt_sampler,(vec2(lay,y)+p)*3.1/4.).r-.5;return (-joint*.005+lean*(q-1.5)+grain*.0007)*(1.-smoothstep(.008,.05,aa))*asphalt_frame.control.y*asphalt_frame.control.w;}
