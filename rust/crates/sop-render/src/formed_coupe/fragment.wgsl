// Source passengerMaterials for coupe shell and passenger glazing.
fn coupe_fog(c:vec4<f32>,depth:f32)->vec4<f32>{COUPE_FOG}
fn coupe_shade(i:Output,front:bool,glass:bool)->vec4<f32>{
 let n=normalize(select(-i.normal,i.normal,front));let v=normalize(camera.eye.xyz-i.world);
 let uv=vec2(i.plate.x,1.-i.plate.y);let dx=dpdx(uv);let dy=dpdy(uv);var c=i.color;
 if(!glass&&i.plate.x>=0.){c*=textureSampleGrad(registration,registration_sampler,uv,dx,dy).rgb;}
 let hit=impact_finish(c,i.wear_local,i.impact,glass);c=hit.rgb;
 if(i.lit<-.5){c=vec3(.05,.05,.055);}
 let snow=smoothstep(.75,.95,n.y)*smoothstep(.1,.6,weather.y)*.6;c=mix(c,vec3(.8,.82,.86),snow);
 c*=mix(1.,.85,weather.x*smoothstep(.35,.9,n.y));
 c=source_car_wear(c,i.wear_local,i.world,i.wear_original,n,weather.z);
 let cloud=source_cloud(i.world)*COUPE_SUN;let spec=select(.22*i.coat,.22,glass);let shine=45.;
 let lamps=CAR_LAMP;
 let lit=c*COUPE_DIFFUSE+base_lambert(c,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),cloud,1.)+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(spec),shine,cloud)+i.color*max(i.lit,0.)*1.6
  +select(i.coat,1.,glass)*car_coat(c,n,v,lamps,f32(i.car_area));
 let alpha=.7;
 return coupe_fog(vec4(lit,select(1.,impact_alpha(alpha,hit.a),glass)),i.view_depth);
}
@fragment fn fs_opaque(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return coupe_shade(i,front,false);}
@fragment fn fs_glazing(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return coupe_shade(i,front,true);}
