struct Frame {box_xz:vec4<f32>,control:vec4<f32>};
struct Pool {at:vec4<f32>,shape:vec4<f32>,colour:vec4<f32>};
@group(0) @binding(0) var<uniform> frame:Frame;
@group(0) @binding(1) var<storage,read> pools:array<Pool>;
@group(0) @binding(2) var<uniform> layer:vec4<u32>;
struct Out {@builtin(position) clip:vec4<f32>,@location(0) q:vec2<f32>,@location(1) colour:vec3<f32>,@location(2) height:f32,@location(3) up:f32,@location(4) beam:f32};
@vertex fn vs_main(@builtin(vertex_index) v:u32,@builtin(instance_index) i:u32)->Out{
 let corners=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(-1.,1.),vec2(-1.,1.),vec2(1.,-1.),vec2(1.,1.));let q=corners[v];let p=pools[i];let kind=u32(p.at.w)%8u;let high=kind==2u||kind==3u;let dir=p.shape.xy;let spot=kind==4u;let beam=kind%2u==1u;let l=select(q,vec2(q.x*.5+.5,q.y),beam);let off=select(dir*l.x*p.shape.z+vec2(-dir.y,dir.x)*l.y*p.shape.w,q*p.shape.z,spot);var o:Out;
 o.clip=select(vec4(2.,2.,2.,1.),vec4((p.at.xy+off-frame.box_xz.xy)*frame.box_xz.zw,0.,1.),u32(high)==layer.x);o.q=l;o.beam=select(f32(beam),2.,spot);o.colour=p.colour.rgb*select(1.,frame.control.z,p.at.w>=8.);o.height=p.at.z-frame.control.x;o.up=select(0.,sqrt(p.shape.z*p.shape.w)/(p.colour.a*.6),!spot&&!beam&&p.colour.a>2.9);return o;
}
@fragment fn fs_main(i:Out)->@location(0) vec4<f32>{let d=dot(i.q,i.q);var f=0.;if(i.beam>1.5){let edge=1.-smoothstep(.45,1.,length(i.q));f=edge*edge;}else if(i.beam>.5){let t=i.q.x;let a=abs(i.q.y)/(.25+.75*t);f=(1.-t)*(1.-t)*(1.-smoothstep(.35,1.,a))*smoothstep(0.,.1,t);}else if(i.up>0.){let e=d*i.up*i.up+1.;f=inverseSqrt(e)/e*(1.-smoothstep(.5,1.,d))*1.8;}else if(d<1.){f=(1.-d)*(1.-d);}if(f<.002){discard;}return vec4(i.colour*f,i.height*dot(i.colour,vec3(.3,.59,.11))*f);}
