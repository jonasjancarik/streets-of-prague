// Source car.ts blowAt/dentCap/crumple and WHEEL_BEND, eight real blows.
struct DentRows { rows:array<vec4<f32>,16> };
@group(1) @binding(2) var<storage,read> dents_bank:array<DentRows>;
fn dent_move(p:vec3<f32>, instance:u32)->vec3<f32> {
 var m=vec3(0.);if dents_bank[instance].rows[1].w<=0. {return m;}
 for(var i=0u;i<8u;i++) {
  let a=dents_bank[instance].rows[i*2u];let b=dents_bank[instance].rows[i*2u+1u];
  if b.w<=0. {break;}if a.w==0. {continue;}
  let r=p-a.xyz;let s=max(dot(r,b.xyz),0.);let flat=dot(b.xz,b.xz)>.1;
  let h=select(1.,length(b.xz),flat);let e1=select(vec3(1.,0.,0.),vec3(-b.z/h,0.,b.x/h),flat);
  let e2=cross(b.xyz,e1);let u=dot(r,e1);let v=dot(r,e2);let landed=select(0.,1.,a.w<0.);
  let seed=fract(sin(a.x*12.9898+a.z*78.233)*43758.5453)*7.;let end=abs(b.x);
  let w=1.-smoothstep(.3*(1.-end)*abs(a.w),abs(a.w),length(vec2(u,v*landed)));
  let fold=1.2*abs(fract(u*2.4+v*.6+seed)-.5)+.8*abs(fract(v*3.3-u*.5+seed*1.7)-.5);
  let zone=.35+1.1*b.w;let t=min(s/zone,1.);let keep=1.-.65*smoothstep(.85,1.35,p.y)*(1.-landed);
  let push=b.w*w*(1.+.45*(fold-.5))*(1.-t)*keep;let crest=.3+.15*fract(seed);
  let ridge=select((1.-t)/(1.-crest),t/crest,t<crest);
  let tent=.18*sqrt(b.w*zone)*w*ridge*(.85+.3*fold)*smoothstep(.6,.85,p.y)*end*keep*(1.-landed);
  m+=b.xyz*push+vec3(0.,tent,0.);
 }
 let l2=dot(m,m);if l2==0. {return m;}
 let q=l2/pow((.4-.1*m.z*m.z/l2)*1.25,2.);return m/pow(1.+q*q,.25);
}
fn dent_normal(p:vec3<f32>,n:vec3<f32>,instance:u32)->vec3<f32> {
 if dents_bank[instance].rows[1].w<=0. || dot(n,n)==0. {return n;}
 let a=select(vec3(1.,0.,0.),vec3(0.,1.,0.),abs(n.y)<.9);
 let u=normalize(cross(n,a));let v=cross(n,u);let m=dent_move(p,instance);
 let du=u*.03+dent_move(p+u*.03,instance)-m;let dv=v*.03+dent_move(p+v*.03,instance)-m;
 return normalize(cross(du,dv));
}
fn dent_wheel(p:vec3<f32>,instance:u32)->vec3<f32> {
 let m=dent_move(p,instance);let l=length(m);return m*select(0.,min((l-.1)*.6,.12)/max(l,.000001),l>.1);
}
