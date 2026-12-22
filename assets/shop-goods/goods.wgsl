// How goods answer the game's light: base colour x COLOR_0, normal and ORM maps. Needs
// material_closure.wgsl and light_models.wgsl before it, and binds nothing itself.
// Used by game_preview.py; written so that a shop goods pipeline can take it as it is.
struct GoodsLight{sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,room:vec4<f32>}; // room: dark, open
struct Goods{base:vec3<f32>,rough:f32,metal:f32,ao:f32,n:vec3<f32>,gn:vec3<f32>,v:vec3<f32>};

/// The maps are OpenGL style: green points up the picture, and the bitangent is tangent.w times
/// cross(normal, tangent).
fn goods_normal(n:vec3<f32>,t:vec4<f32>,m:vec3<f32>)->vec3<f32>{
 let x=normalize(t.xyz-n*dot(n,t.xyz));return normalize(x*m.x+cross(n,x)*(t.w*m.y)+n*max(m.z,.05));
}
fn goods_ggx(rough:f32,f0:vec3<f32>,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>)->vec3<f32>{
 let h=normalize(l+v);let nl=clamp(dot(n,l),0.,1.);let nv=clamp(dot(n,v),0.,1.);let nh=clamp(dot(n,h),0.,1.);let vh=clamp(dot(v,h),0.,1.);
 let a=rough*rough;let a2=a*a;let d=a2/(3.141592654*pow(1.-nh*nh*(1.-a2),2.));
 let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);return source_fresnel(f0,1.,vh)*(.5/max(gv+gl,1e-6))*d;
}
// The shop's lamps, as in shop_kit.wgsl: spots every metre or so along the window.
fn goods_lamps(n:vec3<f32>,x:f32,room:vec2<f32>)->mat2x3<f32>{
 let swing=(fract(x*.95)-.5)/.95;let pool=mix(.42,1.25,exp(-swing*swing*9.));
 let to=normalize(vec3(swing,1.7,.35));let level=room.y*mix(.32,1.,room.x);
 let around=.22+.16*max(-n.z,0.)+.10*max(n.y,0.);
 return mat2x3(vec3(1.,.74,.45)*((max(dot(n,to),0.)*pool*1.9+around)*level),to*level*pool);
}
/// What a smooth thing mirrors, blurred by its roughness. In a window: the bright street in
/// front, the dim room behind and the lit ceiling over it.
fn goods_around(r:vec3<f32>,rough:f32,l:GoodsLight,inside:bool)->vec3<f32>{
 let soft=.08+rough*.9;
 if(!inside){return mix(l.ground.xyz*.4,l.sky.xyz,smoothstep(-.25-rough*.5,.35+rough*.6,r.y))*.318;}
 let front=smoothstep(-soft,soft+.25,r.z);let up=smoothstep(-soft,soft,r.y);
 let street=mix(l.ground.xyz*.45,l.sky.xyz*.9,smoothstep(-.1-soft,.3+soft,r.y))*.318;
 let room=vec3(1.,.74,.45)*(l.room.y*mix(.32,1.,l.room.x)*mix(.10,.55,up));
 return mix(room,street,front*.85);
}
fn goods_shade(g:Goods,l:GoodsLight,fab:vec2<f32>,x:f32,inside:bool,plain:bool)->vec3<f32>{
 let rough=clamp(g.rough,.045,1.);let nv=clamp(dot(g.n,g.v),0.,1.);
 let metal=select(g.metal,0.,plain);let f0=mix(vec3(.04),g.base,metal);let diffuse=g.base*(1.-metal);
 var c:vec3<f32>;
 if(inside){
  let day=((l.sky.xyz+l.ground.xyz)*(.12+.30*max(g.n.z,0.))+base_hemi(g.n,l.sky.xyz,l.ground.xyz)*.10+l.radiance.xyz*.035)*.3183;
  let lamps=goods_lamps(g.n,x,l.room.xy);c=diffuse*(day+lamps[0]*.42)*g.ao;
  let half=normalize(g.v+normalize(lamps[1]+vec3(0.,.001,0.)));let a=max(rough*rough,.02);let nh=max(dot(g.n,half),0.);
  let d=a*a/(3.14159*pow(nh*nh*(a*a-1.)+1.,2.));c+=lamps[0]*(min(d,12.)*.045*g.ao)*mix(vec3(1.),f0*4.,metal);
 }else{
  let f=vec3(.04);let shown=clamp(dot(g.gn,l.sun.xyz)*8.,0.,1.);
  c=source_direct_diffuse(g.n,g.v,l.sun.xyz,l.radiance.xyz*shown,diffuse,f,1.)
   +source_direct_specular(g.n,l.sun.xyz,l.radiance.xyz*shown,goods_ggx(rough,f0,g.n,g.v,l.sun.xyz),source_direct_compensation(fab,f0))
   +source_indirect_diffuse(base_hemi(g.n,l.sky.xyz,l.ground.xyz),diffuse,source_single_scatter(fab,f,1.),source_multi_scatter(fab,f,1.))*g.ao;
 }
 if(plain){return c;}
 // Without something to mirror, metal is black and glaze is chalk.
 let r=reflect(-g.v,g.n);let shut=source_specular_occlusion(nv,rough,g.ao);
 return c+(f0*fab.x+fab.y)*goods_around(r,rough,l,inside)*shut;
}
/// goods-glass, premultiplied. Black is the contact shadow and mirrors nothing.
fn goods_glass(c:vec4<f32>,n:vec3<f32>,v:vec3<f32>,l:GoodsLight,x:f32,inside:bool,plain:bool)->vec4<f32>{
 var lit=(l.sky.xyz+l.ground.xyz)*.3183*.5+l.radiance.xyz*.05;
 if(inside){lit=(l.sky.xyz+l.ground.xyz)*.08+goods_lamps(n,x,l.room.xy)[0]*.42;}
 let body=c.rgb*lit*c.a;
 if(plain||max(c.r,max(c.g,c.b))<.004){return vec4(body,c.a);}
 // More cover where the wall is seen edge on, and what it mirrors on top of that.
 let nv=clamp(dot(n,v),0.,1.);let f=.04+.96*pow(1.-nv,5.);let cover=clamp(c.a+(1.-c.a)*pow(1.-nv,3.)*.45,0.,1.);
 let r=reflect(-v,n);let to=select(l.sun.xyz,normalize(vec3(0.,1.7,.35)),inside);
 let spark=pow(max(dot(n,normalize(v+to)),0.),420.)*select(l.radiance.xyz*1.4,vec3(1.,.8,.55)*(2.2*l.room.y),inside);
 return vec4(c.rgb*lit*cover+goods_around(r,.05,l,inside)*(f*1.6+.02)+spark,clamp(cover+f*.5,0.,1.));
}
