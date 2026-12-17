struct BusPose{model:mat4x4<f32>,doors:vec4<f32>,control:vec4<f32>,driver_dent:vec4<f32>,blows:DentRows};
struct BusFittings{boards:array<mat4x4<f32>,10>,drivers:array<mat4x4<f32>,2>};
@group(1) @binding(0) var<storage,read> bus_poses:array<BusPose>;
@group(1) @binding(1) var bus_labels:texture_2d_array<f32>;
@group(1) @binding(5) var bus_rears:texture_2d_array<f32>;
@group(1) @binding(2) var bus_roofs:texture_2d_array<f32>;
@group(1) @binding(3) var bus_sampler:sampler;
@group(1) @binding(4) var<uniform> bus_fittings:BusFittings;
struct BusOutput{@builtin(position)clip:vec4<f32>,@location(0)n:vec3<f32>,@location(1)c:vec3<f32>,@location(2)world:vec3<f32>,@location(3)depth:f32,@location(4)uv:vec2<f32>,@location(5)@interpolate(flat)surface:u32,@location(6)@interpolate(flat)caption:u32,@location(7)lit:f32,@location(8)@interpolate(flat)area:u32,@location(9)wear_local:vec3<f32>,@location(10)wear_original:vec3<f32>,@location(11)impact:vec4<f32>};
fn bus_swing(p:vec2<f32>,tag:f32,doors:vec4<f32>)->vec2<f32>{if tag<.5||tag>4.5{return p;}var a=-doors.x;if tag>=1.5{a=doors.y;}if tag>=2.5{a=-doors.z;}if tag>=3.5{a=doors.w;}let c=cos(a);let s=sin(a);return vec2(p.x*c+p.y*s,p.y*c-p.x*s);}
@vertex fn vs_bus(@location(0)position:vec3<f32>,@location(1)normal:vec3<f32>,@location(2)colour:vec3<f32>,@location(3)hinge:vec3<f32>,@location(4)painted:f32,@builtin(instance_index)i:u32)->BusOutput{
 let pose=bus_poses[i];let kind=u32(pose.control.x);let surface=u32(pose.control.y);var p=position;var n=normal;var c=colour;var lit=0.;
 var impact=vec4(0.);
 if surface<3u{n=dent_normal(p,n,i);p+=dent_move(p,i);
 if (u32(pose.control.w)&128u)==0u {impact=impact_vertex(position,normal,colour,painted,p-position,false,i);}
 p=vec3(hinge.x+bus_swing(p.xz-hinge.xy,hinge.z,pose.doors).x,p.y,hinge.y+bus_swing(p.xz-hinge.xy,hinge.z,pose.doors).y);n=vec3(bus_swing(n.xz,hinge.z,pose.doors).x,n.y,bus_swing(n.xz,hinge.z,pose.doors).y);let own=f32(u32(floor(painted))%16u);let lamp=floor(own*.5+.01);c*=mix(vec3(1.),vec3(.5775804,.005181517,.027320891),own-2.*lamp);if lamp>.5{let flags=u32(pose.control.w);let tail=f32((flags/32u)%4u);lit=select(select(tail*.45,1.5,tail>1.5),f32((flags/16u)%2u),lamp<2.5);if (flags/u32(exp2(lamp-1.)))%2u>0u{lit=-1.;c=vec3(.05,.05,.055);}}}
 if surface==3u{let fitted=bus_fittings.drivers[kind];p=(fitted*vec4(p*pose.driver_dent.y,1.)).xyz;p.y+=(pose.driver_dent.y-1.)*fitted[3].y;p.z-=sign(fitted[3].z)*min(pose.driver_dent.x,abs(fitted[3].z));n=normalize((fitted*vec4(n,0.)).xyz);c*=.78;}
 if surface>=4u{let group_index=select(kind,2u,kind==1u && pose.driver_dent.z>0.);let at=bus_fittings.boards[select(group_index*3u+surface-4u,9u,surface==7u)];p=(at*vec4(p,1.)).xyz;n=normalize((at*vec4(n,0.)).xyz);}
 if (u32(pose.control.w)&128u)!=0u{let own=f32(u32(floor(painted))%16u);let baked=colour*mix(vec3(1.),vec3(.5775804,.005181517,.027320891),select(0.,1.,own==1.));let g=.02+.05*(baked.r+baked.g+baked.b)/3.;c=vec3(g,g,g*1.05);lit=0.;}
 let world=pose.model*vec4(p,1.);var o:BusOutput;o.clip=camera.view_projection*world;o.n=(pose.model*vec4(n,0.)).xyz;o.c=c;o.impact=impact;o.wear_local=position;o.wear_original=colour;o.world=world.xyz;o.depth=o.clip.w;o.uv=position.xy+vec2(.5);o.lit=lit;o.surface=surface;o.caption=u32(pose.control.z);o.area=(u32(pose.control.w)/256u)%7u;return o;
}
@fragment fn fs_bus(i:BusOutput,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{
 // Derivatives belong to uniform entry flow; surface/caption select each draw.
 let uv=vec2(i.uv.x,1.-i.uv.y);let label_dx=dpdx(uv);let label_dy=dpdy(uv);
 let n=normalize(select(-i.n,i.n,front));let v=normalize(camera.eye.xyz-i.world);let hit=impact_finish(i.c,i.wear_local,i.impact,i.surface==2u);
 let colour=select(source_car_wear(car_weather(select(hit.rgb,i.c,i.lit< -.5),n),i.wear_local,i.world,i.wear_original,n,1.),i.c,i.surface>=3u);
 // Sample the strips before any per-surface branch; labels/driver remain Lambert.
 let illumination=vehicle_light(colour,n,i.world,true,true);let mirrored=car_coat(colour,n,v,illumination.lamps,f32(i.area));
 if i.surface>=4u{var tex:vec4<f32>;if i.surface==7u{tex=textureSampleGrad(bus_rears,bus_sampler,uv,i32(i.caption),label_dx,label_dy);}else if i.surface==6u{tex=textureSampleGrad(bus_roofs,bus_sampler,uv,i32(i.caption),label_dx,label_dy);}else{tex=textureSampleGrad(bus_labels,bus_sampler,uv,i32(i.caption*2u+select(0u,1u,i.surface==5u)),label_dx,label_dy);}return source_apply_fog(tex,i.depth);}
 var lit=illumination.diffuse;if i.surface!=3u{lit+=base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(.22),45.,illumination.direct)+mirrored;}lit+=i.c*max(i.lit,0.)*1.6;return source_apply_fog(vec4(lit,select(1.,impact_alpha(.7,hit.a),i.surface==2u)),i.depth);
}
