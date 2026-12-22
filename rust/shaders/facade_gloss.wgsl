// Light glancing off painted joinery, coated metal and glass trim: the sun, the sky and
// the painted street strip the windows already reflect. Shared by paint and metals.
fn gloss_env(input:Output,f:vec4<f32>,ray:vec3<f32>,rough:f32)->vec3<f32>{
 let up=ray.y+rough*.25;
 let sky=mix(atmosphere.horizon.rgb,atmosphere.zenith.rgb,smoothstep(0.,1.,up))*smoothstep(-.05,.45+rough*.3,up);
 let style=floor(f.w);let zone=select(select(select(1.,3.,style==4.),2.,style==3.),0.,style==1.);
 let height=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);
 var street=vec4(0.);
 if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel(strips,strip_sampler,vec2(atan2(ray.z,ray.x)/6.283185307179586+.5,1.-(zone+clamp(height,.08,.92))/7.),1.5+rough*3.);}
 let low=light.ground.rgb*.3183*(1.-smoothstep(-.35,.05,ray.y));
 return (sky+low)*input.sky+street.rgb*street.a*(1.-smoothstep(.42,.77,ray.y))*smoothstep(-.35,.05,ray.y)*(1.-light.control.w*.8);
}
struct Gloss {diffuse:f32,light:vec3<f32>};
fn facade_gloss(input:Output,f:vec4<f32>,albedo:vec3<f32>,n:vec3<f32>,metal:f32,rough:f32,sun:vec3<f32>,occlusion:f32)->Gloss{
 let view=normalize(camera.eye.xyz-input.world);let nv=max(dot(n,view),.02);
 let base=mix(vec3(.045),albedo,metal);
 let fresnel=base+(max(vec3(1.-rough),base)-base)*pow(1.-nv,5.);
 // Lazarov's fit for what a rough surface keeps of the sky around it.
 let r=rough*vec4(-1.,-.0275,-.572,.022)+vec4(1.,.0425,1.04,-.04);
 let a004=min(r.x*r.x,exp2(-9.28*nv))*r.x+r.y;let ab=vec2(-1.04,1.04)*a004+r.zw;
 var shine=gloss_env(input,f,reflect(-view,n),rough)*(base*ab.x+vec3(ab.y))*occlusion;
 let to=normalize(transforms.sun_position.xyz-transforms.sun_target.xyz);let half=normalize(to+view);
 let nl=max(dot(n,to),0.);let nh=max(dot(n,half),0.);let a=max(rough*rough,.02);
 let d=a*a/(3.14159*pow(nh*nh*(a*a-1.)+1.,2.));
 let k=a*.5;let g=.25/((nl*(1.-k)+k)*(nv*(1.-k)+k));
 shine+=sun*nl*min(d*g,24.)*(base+(vec3(1.)-base)*pow(1.-max(dot(half,view),0.),5.))*occlusion;
 // Street lamps have no single direction here, so they only lend a broad sheen.
 shine+=source_lamp_light(input.world,n,true)*fresnel*(1.-rough)*.8;
 return Gloss((1.-metal)*(1.-max(fresnel.r,max(fresnel.g,fresnel.b))*.5),shine);
}
