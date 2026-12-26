struct Scene { vp:mat4x4f, player:vec4f, info:vec4f }
@group(0) @binding(0) var<uniform> scene:Scene;
struct V {
 @builtin(position) clip:vec4f,
 @location(0) pos:vec3f,
 @location(1) color:vec3f,
 @location(2) @interpolate(flat) kind:u32
}
@vertex fn vs(@location(0) p:vec3f,@location(1) c:vec3f,@location(2) k:f32)->V{
 return V(scene.vp*vec4f(p,1),p,c,u32(k));
}
fn seam(uv:vec2f)->f32{
 let d=abs(fract(uv+0.5)-0.5);
 let w=max(fwidth(uv),vec2f(0.001));
 return min(1.,min(d.x/w.x,d.y/w.y));
}
@fragment fn fs(v:V)->@location(0) vec4f{
 let p=v.pos;
 let top=scene.player.w>0.;
 let n=abs(normalize(cross(dpdx(p),dpdy(p))));
 let uv=vec2f(select(p.x,p.y,n.x>n.y),p.z);
 let k=v.kind;
 var c=v.color;
 let t=scene.info.x;
 let ds=distance(p,scene.player.xyz);
 let glow=0.5+0.5*cos(p.x*1.257+p.y*0.1);
 var l=0.68+0.15*n.z+0.13*glow;
 if p.z < -37. && p.x>=213. {
 let height=p.z+43.3;
 let y=abs(p.y);
 let edge=abs(y-3.8);
 let pier=abs(fract((p.x-266.5)/7.+0.5)-0.5)*7.;
 let ao=1.-smoothstep(0.12,1.6,length(vec2f(edge,max(0.,pier-1.5))));
 if p.x>261. && p.x<310. {l*=1.-0.45*ao*(1.-smoothstep(0.,1.4,height));}
 if k==0u && c.r>0.49 && c.g<0.44 {
 c*=0.81+0.14*n.x+0.12*seam(uv*vec2f(1.5,2.2))+0.05*cos(p.z*21.+sin(p.x*3.));
 }
 if k==1u {l+=0.12*pow(max(0.,cos((y-7.)*1.4)),6.);}
 }
 if k==1u{
 let tile=floor(p.xy*1.5);
 let noise=fract(sin(dot(tile,vec2f(15.17,31.9)))*9231.);
 c*= (0.91+0.09*noise)*(0.76+0.24*seam(p.xy*1.5));
 }else if k==3u{
 c*=0.75+0.25*seam(uv*vec2f(1.25,2.5));
 }else if k==6u{
 let q=fract(uv*2.)-0.5;
 let r=length(q);
 let relief=select(0.,q.y*1.1-q.x*0.35,r<0.44);
 c*= (0.94+relief)*(0.65+0.35*seam(uv*2.));
 }else if k==5u{
 let speed=select(0.65,-0.65,p.y>1.5);
 let step=fract((p.x-speed*t)*2.5);
 c*=select(0.55,1.,step>0.22);
 if abs(p.y-round(p.y/3.)*3.)>1.12 {c=vec3f(1.,0.74,0.12);}
 }else if k==2u{
 c*=0.86+0.14*seam(vec2f(p.x,p.y+p.z)*vec2f(0.65,1.));
 }
 if k==4u || v.color.r>0.99{ l=1.12; }
 if top{
 if k==2u || (p.x<261. && p.z<scene.player.z-7. && p.x>210. && abs(p.y)>4.5){discard;}
 if p.z>scene.player.z+7. && p.x>210. && scene.player.z< -43.2 {discard;}
 let d=p.xy-scene.player.xy;
 let a=vec2f(cos(scene.info.y),sin(scene.info.y));
 if length(d)<0.58 || (dot(d,a)>0. && length(d)<1.1 && abs(dot(d,a.yx*vec2f(-1,1)))<0.19){
 return vec4f(select(vec3f(0.02),vec3f(1.,0.48,0.05),length(d)<0.45 || length(d)>0.58),1.);
 }
 }
 c=mix(c*l,vec3f(0.055,0.09,0.14),smoothstep(6.,120.,ds)*0.84);
 return vec4f(c,1.);
}
