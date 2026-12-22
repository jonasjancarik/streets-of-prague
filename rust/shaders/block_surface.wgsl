// Metres on a face of an authored block: across it and up it, ledges by their depth.
// z is the distance out of the wall, turn the way the wall faces.
fn block_point(f:vec2<f32>,z:f32,n:vec3<f32>,turn:f32)->vec2<f32>{
 if(abs(n.y)>.72){return vec2(f.x,-z);}
 let way=vec2(n.x*sin(turn)+n.z*cos(turn),n.x*cos(turn)-n.z*sin(turn));
 return vec2((f.x*way.x-z*way.y)/max(length(way),.001),f.y);
}
fn block_normal(n:vec3<f32>,slope:vec2<f32>,turn:f32)->vec3<f32>{
 var t=vec3(cos(turn),0.,-sin(turn));var up=vec3(-sin(turn),0.,-cos(turn));
 if(abs(n.y)<=.72){t=normalize(vec3(n.z,0.,-n.x));up=cross(n,t);}
 return normalize(n+t*slope.x+up*slope.y);
}
// The sun glancing off a dull surface, against what the surface scatters: worn granite,
// oil paint and hard render shine at low angles, lime hardly at all, and all of them when wet.
fn dull_shine(n:vec3<f32>,world:vec3<f32>,dry:f32,colour:vec3<f32>)->vec3<f32>{
 let rough=mix(dry,min(dry,.36),frame.parameters.x*.8);
 let eye=normalize(camera.eye.xyz-world);let sun=sun_way();let h=normalize(eye+sun);
 let nl=max(dot(n,sun),.02);let nh=max(dot(n,h),0.);let nv=max(dot(n,eye),.05);let a=max(rough*rough,.04);let k=a*.5;
 let d=nh*nh*(a*a-1.)+1.;let f=.04+.96*pow(1.-max(dot(h,eye),0.),5.);
 return vec3(min(a*a/(d*d)*.25/((nl*(1.-k)+k)*(nv*(1.-k)+k))*f,6.))/max(colour,vec3(.02));
}
// What a surface mirrors of the open sky at a slant.
fn sky_sheen(n:vec3<f32>,world:vec3<f32>,dry:f32)->f32{
 let rough=mix(dry,min(dry,.36),frame.parameters.x*.8);
 let eye=normalize(camera.eye.xyz-world);let g=(1.-rough)*(1.-rough);
 return g*(.05+.95*pow(1.-max(dot(n,eye),0.),5.))*smoothstep(-.1,.5,reflect(-eye,n).y);
}
