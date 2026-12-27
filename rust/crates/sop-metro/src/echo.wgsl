// What a place in a station sees all round, folded into one square per place,
// each smaller level blurred for a rougher surface.
struct Fold {rough:f32,side:f32,pad:vec2f}
@group(0) @binding(0) var faces:texture_2d_array<f32>;
@group(0) @binding(1) var smooth_:sampler;
@group(0) @binding(2) var<uniform> fold:Fold;
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f{
 return vec4f(f32(i&1u)*4.-1.,f32(i>>1u)*4.-1.,0.,1.);
}
fn look(d:vec3f)->vec3f{
 let a=abs(d);
 var f=vec3f(0.,0.,sign(d.z));var u=vec3f(1.,0.,0.);var k=select(5,4,d.z>0.);
 if(a.x>=a.y&&a.x>=a.z){f=vec3f(sign(d.x),0.,0.);u=vec3f(0.,0.,1.);k=select(1,0,d.x>0.);}
 else if(a.y>=a.z){f=vec3f(0.,sign(d.y),0.);u=vec3f(0.,0.,1.);k=select(3,2,d.y>0.);}
 let m=dot(d,f)*1.02;let r=cross(f,u);
 return min(textureSampleLevel(faces,smooth_,vec2f(dot(d,r),-dot(d,u))/m*0.5+0.5,k,0.).rgb,vec3f(6.));
}
@fragment fn fs(@builtin(position) at:vec4f)->@location(0) vec4f{
 let q=(at.xy-0.5)/(fold.side-1.)*2.-1.;
 var n=vec3f(q,1.-abs(q.x)-abs(q.y));
 if(n.z<0.){n=vec3f((1.-abs(n.yx))*select(vec2f(-1.),vec2f(1.),n.xy>=vec2f(0.)),n.z);}
 n=normalize(n);
 if(fold.rough<0.01){return vec4f(look(n),1.);}
 let t=normalize(cross(n,select(vec3f(0.,0.,1.),vec3f(1.,0.,0.),abs(n.z)>0.9)));let b=cross(n,t);
 var sum=vec3f(0.);var w=0.;
 for(var i=0;i<64;i++){
  let r=sqrt((f32(i)+0.5)/64.)*fold.rough;let a=f32(i)*2.399963;
  let k=exp(-2.*r*r/(fold.rough*fold.rough));
  sum+=look(normalize(n+(t*cos(a)+b*sin(a))*r))*k;w+=k;
 }
 return vec4f(sum/w,1.);
}
