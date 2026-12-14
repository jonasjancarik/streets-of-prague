@group(1)@binding(0)var<storage,read>puffs:array<mat4x4<f32>>;
struct PuffOut{@builtin(position)clip:vec4<f32>,@location(0)q:vec2<f32>,@location(1)tint:vec4<f32>,@location(2)depth:f32,@location(3)@interpolate(flat)kind:u32};
@vertex fn vs_puff(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->PuffOut{
 let quad=array<vec2<f32>,6>(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
 let p=puffs[i];let q=quad[v];let kind=u32(p[2].w);var radius=abs(p[0].w);
 if kind==4u{radius*=1.4/length(vec3(camera.view_projection[0].y,camera.view_projection[1].y,camera.view_projection[2].y));}
 let right=normalize(vec3(camera.view_projection[0].x,camera.view_projection[1].x,camera.view_projection[2].x));
 let up=normalize(vec3(camera.view_projection[0].y,camera.view_projection[1].y,camera.view_projection[2].y));
 var r=vec2(p[2].x*q.x-p[2].y*q.y,p[2].y*q.x+p[2].x*q.y);
 var world=p[0].xyz+(right*r.x+up*r.y)*radius;
 if kind==2u{
  let scale=length(vec3(camera.view_projection[0].y,camera.view_projection[1].y,camera.view_projection[2].y));
  let depth=(camera.view_projection*vec4(p[0].xyz,1.)).w;
  radius=max(radius,depth*p[3].w/max(scale,.0001));
  let vel=vec2(dot(p[3].xyz,right),dot(p[3].xyz,up));let len=length(vel);
  let direction=select(vec2(1.,0.),vel/max(len,.0001),len>.0001);
  let streak=max(len*.045,radius);r=direction*(q.x*.5-.5)*streak+vec2(-direction.y,direction.x)*q.y*radius;
  world=p[0].xyz+right*r.x+up*r.y;
 }else if kind==3u{
  let angle=atan2(p[2].y,p[2].x);r.x*=.55+.45*fract(p[2].z*7.31);
  if p[0].w>=0.{r.x*=.25+.75*abs(cos(angle*1.7+p[2].z*6.));}
  world=p[0].xyz+(right*r.x+up*r.y)*radius;
 }
 if p[0].w<0.{world=p[0].xyz+vec3(r.x,0.,r.y)*radius;}
 var out:PuffOut;out.clip=camera.view_projection*vec4(world,1.);out.q=q;out.tint=p[1];out.depth=out.clip.w;out.kind=kind;return out;
}
@fragment fn fs_puff(i:PuffOut)->@location(0)vec4<f32>{
 var alpha=i.tint.a;
 if i.kind==2u{alpha*=(1.-i.q.y*i.q.y)*(.35+.65*(i.q.x*.5+.5));}
 else if i.kind==3u{if abs(i.q.x)+abs(i.q.y)>1.3{discard;}}
 else{alpha*=1.-smoothstep(select(.15,.3,i.kind==4u),1.,length(i.q));}
 if alpha<.004{discard;}
 if i.kind==1u||i.kind==2u{return vec4(i.tint.rgb*alpha,0.);}
 // Nonemissive packet RGB already carries the same Source WeatherFx.tint.
 return source_apply_fog(vec4(i.tint.rgb,alpha),i.depth);
}
