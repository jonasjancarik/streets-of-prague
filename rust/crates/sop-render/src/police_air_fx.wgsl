struct PoliceFx{model:mat4x4<f32>,inverse:mat4x4<f32>,colour:vec4<f32>,data:vec4<f32>,size:vec4<f32>};
@group(1)@binding(0)var<storage,read>fx:array<PoliceFx>;
struct FxOut{@builtin(position)clip:vec4<f32>,@location(0)local:vec3<f32>,@location(1)depth:f32,@location(2)@interpolate(flat)row:u32};
fn circle(v:u32,n:u32)->vec3<f32>{let triangle=v/3u;let corner=v%3u;if corner==0u{return vec3(0.);}let angle=6.28318530718*f32(triangle+corner-1u)/f32(n);return vec3(cos(angle),0.,-sin(angle));}
fn cone(v:u32)->vec3<f32>{
 let triangle=v/3u;let corner=v%3u;let segment=triangle/4u;let face=triangle%4u;
 let a=6.28318530718*f32(segment)/32.;let b=6.28318530718*f32(segment+1u)/32.;
 let p0=vec3(0.,-.1*cos(a),.1*sin(a));let p1=vec3(1.,-cos(a),sin(a));let p2=vec3(1.,-cos(b),sin(b));let p3=vec3(0.,-.1*cos(b),.1*sin(b));
 if face==0u{return array<vec3<f32>,3>(p0,p1,p2)[corner];}if face==1u{return array<vec3<f32>,3>(p0,p2,p3)[corner];}
 if face==2u{return array<vec3<f32>,3>(vec3(0.),p0,p3)[corner];}return array<vec3<f32>,3>(vec3(1.,0.,0.),p2,p1)[corner];
}
@vertex fn vs_fx(@builtin(vertex_index)v:u32,@builtin(instance_index)i:u32)->FxOut{
 let p=fx[i];let kind=u32(p.data.x);var local=vec3(0.);
 if kind==0u{let q=array<vec2<f32>,6>(vec2(-1.,-.5),vec2(0.,-.5),vec2(0.,.5),vec2(-1.,-.5),vec2(0.,.5),vec2(-1.,.5))[v];local=vec3(q.x,0.,-q.y);}
 else if kind==1u{local=circle(v,12u);}else if kind==2u{local=circle(v,48u);}else{local=cone(v);}
 let world=p.model*vec4(local,1.);var out:FxOut;out.clip=camera.view_projection*world;out.local=local;out.depth=out.clip.w;out.row=i;return out;
}
fn fx_linear(v:vec3<f32>)->vec3<f32>{return mix(v/12.92,pow((v+.055)/1.055,vec3(2.4)),step(vec3(.04045),v));}
@fragment fn fs_fx(i:FxOut)->@location(0)vec4<f32>{
 let p=fx[i.row];let kind=u32(p.data.x);
 if kind==3u{
  let eye=(p.inverse*vec4(camera.eye.xyz,1.)).xyz;let delta=i.local-eye;let distance=length(delta);let ray=delta/max(distance,.000001);
  let safe=select(vec3(.000001),ray,abs(ray)>vec3(.000001));
  let a=(vec3(0.,-1.,-1.)-eye)/safe;let b=(vec3(1.,1.,1.)-eye)/safe;let near=min(a,b);let enter=max(0.,max(near.x,max(near.y,near.z)));
  let stride=max(distance-enter,0.)/12.;var optical=0.;
  for(var n=0u;n<12u;n++){let at=eye+ray*(enter+(f32(n)+.5)*stride);let radius=.02+.98*at.x;let radial=length(at.yz)/max(radius,.02);let edge=1.-smoothstep(.15,1.,radial);
   let density=edge*edge*smoothstep(0.,.025,at.x)*(1.-smoothstep(.92,1.02,at.x))/(3.*at.x*at.x+1.);optical+=density*stride*length(ray*p.size.xyz);}
  let glow=clamp(optical*.065,0.,.65)*p.data.y;return vec4(fx_linear(clamp(p.colour.rgb*glow,vec3(0.),vec3(1.)))*5.,0.);
 }
 var alpha=p.colour.a;if kind==2u{let radius2=dot(i.local.xz,i.local.xz);alpha*=pow(max(1.-radius2,0.),3.);}
 let shaded=source_apply_fog(vec4(p.colour.rgb,alpha),i.depth);return vec4(shaded.rgb*alpha,0.);
}
