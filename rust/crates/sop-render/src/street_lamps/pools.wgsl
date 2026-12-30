struct LampClose {matrix:mat4x4<f32>,pool:vec4<f32>,dir:vec4<f32>,colour:vec4<f32>,head:vec4<f32>};
struct Frame {box_xz:vec4<f32>,control:vec4<f32>,shadow:vec4<f32>,near:vec4<f32>,close:array<LampClose,3>,roi:vec4<f32>,selected:vec4<i32>};
struct Pool {at:vec4<f32>,shape:vec4<f32>,colour:vec4<f32>};
@group(0) @binding(0) var<uniform> frame:Frame;
@group(0) @binding(1) var<storage,read> pools:array<Pool>;
@group(0) @binding(2) var<uniform> layer:vec4<u32>;
struct Block {at:vec4<f32>,shape:vec4<f32>};struct Pick {a:vec4<i32>,b:vec4<i32>,c:vec4<i32>};
@group(0) @binding(3) var<storage,read> blocks:array<Block>;@group(0) @binding(4) var<storage,read> picks:array<Pick>;
struct Out {@builtin(position) clip:vec4<f32>,@location(0) q:vec2<f32>,@location(1) colour:vec3<f32>,@location(2) height:f32,@location(3) up:f32,@location(4) beam:f32,@location(5) point:vec2<f32>,@location(6) lamp:vec3<f32>,@location(7) @interpolate(flat) a:vec4<i32>,@location(8) @interpolate(flat) b:vec4<i32>,@location(9) @interpolate(flat) c:vec4<i32>};
@vertex fn vs_main(@builtin(vertex_index) v:u32,@builtin(instance_index) instance:u32)->Out{
 let corners=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(-1.,1.),vec2(-1.,1.),vec2(1.,-1.),vec2(1.,1.));let q=corners[v];let kept=layer.x==4u;let selected=frame.selected[min(instance,2u)];let i=select(instance,u32(max(selected,0)),kept);let p=pools[i];let kind=u32(p.at.w)%8u;let high=kind==2u||kind==3u;let dir=p.shape.xy;let spot=kind==4u;let beam=kind%2u==1u;let l=select(q,vec2(q.x*.5+.5,q.y),beam);let off=select(dir*l.x*p.shape.z+vec2(-dir.y,dir.x)*l.y*p.shape.w,q*p.shape.z,spot);var o:Out;
 let box=select(frame.box_xz,vec4(frame.near.xy,frame.near.zz),layer.x>=3u);let mine=select(select(!high,high,layer.x==1u),selected>=0,kept);
 o.point=p.at.xy+off;o.lamp=vec3(p.at.x+select(0.,dir.x,spot),p.at.z+p.colour.a,p.at.y+select(0.,dir.y,spot));let ids=picks[i];o.a=ids.a;o.b=ids.b;o.c=ids.c;
 o.clip=select(vec4(2.,2.,2.,1.),vec4((p.at.xy+off-box.xy)*box.zw,0.,1.),mine);o.q=l;o.beam=select(f32(beam),2.,spot);o.colour=p.colour.rgb*select(1.,frame.control.z,p.at.w>=8.)*select(1.,frame.close[min(instance,2u)].dir.w,kept);o.height=p.at.z-frame.control.x;o.up=select(0.,sqrt(p.shape.z*p.shape.w)/(p.colour.a*.6),!spot&&!beam&&p.colour.a>2.9);return o;
}
@fragment fn fs_main(i:Out)->@location(0) vec4<f32>{let d=dot(i.q,i.q);var f=0.;if(i.beam>1.5){let edge=1.-smoothstep(.45,1.,length(i.q));f=edge*edge;}else if(i.beam>.5){let t=i.q.x;let a=abs(i.q.y)/(.25+.75*t);f=(1.-t)*(1.-t)*(1.-smoothstep(.35,1.,a))*smoothstep(0.,.1,t);}else if(i.up>0.){let e=d*i.up*i.up+1.;f=inverseSqrt(e)/e*(1.-smoothstep(.5,1.,d))*1.8;}else if(d<1.){f=(1.-d)*(1.-d);}if(f<.002){discard;}if(frame.shadow.x>.5&&(layer.x!=2u||frame.shadow.x>1.5)){var c=0.;for(var k=0u;k<4u;k++){c=max(c,max(cover(i.a[k],i),cover(i.b[k],i)));if(frame.shadow.x>2.5){c=max(c,cover(i.c[k],i));}}f*=select(1.-c,c,layer.x==4u);}
 // Soften the outer 12 metres of the light atlas as it follows the camera.
 // Scale the height moment with the flux to preserve surface altitude.
 if layer.x<3u {
  let edge=1./frame.box_xz.zw-abs(i.point-frame.box_xz.xy);
  f*=smoothstep(0.,12.,min(edge.x,edge.y));
 }
 return vec4(i.colour*f,select(i.height*dot(i.colour,vec3(.3,.59,.11))*f,0.,layer.x==4u));}
