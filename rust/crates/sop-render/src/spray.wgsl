@group(1)@binding(0)var<storage,read>drops:array<f32>;
struct SprayFrame{view:mat4x4<f32>,tint:vec4<f32>,control:vec4<f32>};
@group(1)@binding(1)var<uniform>spray:SprayFrame;
struct SprayOut{@builtin(position)clip:vec4<f32>,@location(0)q:vec2<f32>,@location(1)alpha:f32,@location(2)depth:f32,@location(3)clearance:f32};
@vertex fn vs_spray(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->SprayOut{
 let quad=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
 let offset=i*7u;let t=spray.control.z-drops[offset+3u];let k=t/.7;let live=t>=0.&&k<1.;
 let alpha=select(0.,(1.-k)*min(1.,k*8.),live);
 // Dead slots must not evaluate the sentinel's enormous ballistic position.
 let age=select(0.,t,live);let start=vec3(drops[offset],drops[offset+1u],drops[offset+2u]);
 let velocity=vec3(drops[offset+4u],drops[offset+5u],drops[offset+6u]);
 let p=start+velocity*age+vec3(0.,-4.9*age*age,0.);let view=spray.view*vec4(p,1.);let clip=camera.view_projection*vec4(p,1.);
 var across=0.;if alpha>0.&&view.z<0.{across=spray.control.y*1.4*.9*(.6+k)/(-view.z);}
 let q=quad[v];var o:SprayOut;o.clip=vec4(clip.xy+q*across/spray.control.xy*clip.w,clip.zw);o.q=q;o.alpha=alpha;o.depth=-view.z;
 // A flat depth-tested sprite slices a sharp chord through the road.
 // Feather near the tyre's emission plane. The original depth test is
 // authoritative on grades, bridges and around the rest of the car.
 let radius=1.4*.9*(.6+k)*spray.control.w;
 o.clearance=.25+age*(velocity.y-4.9*age)+dot(q,spray.view[1].xy)*radius;
 return o;
}
@fragment fn fs_spray(i:SprayOut)->@location(0)vec4<f32>{
 let alpha=i.alpha*(1.-smoothstep(.1,1.,length(i.q)))*.3*smoothstep(-.02,.12,i.clearance);if alpha<.004{discard;}
 let colour=min(max(spray.tint.rgb*1.1,vec3(.26,.28,.3)),vec3(.9));
 return weather_effect_rgba(colour,alpha,i.depth,spray.tint.w);
}
