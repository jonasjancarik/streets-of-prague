// How the pavement pieces (table, chairs, A-board) answer the game's light: base colour x
// COLOR_0, normal and ORM maps. Needs material_closure.wgsl and light_models.wgsl before it and
// the game's `light`; binds nothing itself. Used by game_preview.py. Goods behind the glass are
// shaded by rust/shaders/shop_goods.wgsl.
struct Goods{base:vec3<f32>,rough:f32,metal:f32,ao:f32,n:vec3<f32>,gn:vec3<f32>,v:vec3<f32>};

/// The maps are OpenGL style: green points up the picture, and the bitangent is tangent.w times
/// cross(normal, tangent).
fn goods_normal(n:vec3<f32>,t:vec4<f32>,m:vec3<f32>)->vec3<f32>{
 let flat_=t.xyz-n*dot(n,t.xyz);if(dot(flat_,flat_)<1e-8){return n;}
 let x=normalize(flat_);return normalize(x*m.x+cross(n,x)*(t.w*m.y)+n*max(m.z,.05));
}
fn goods_ggx(rough:f32,f0:vec3<f32>,n:vec3<f32>,v:vec3<f32>,l:vec3<f32>)->vec3<f32>{
 let h=normalize(l+v);let nl=clamp(dot(n,l),0.,1.);let nv=clamp(dot(n,v),0.,1.);let nh=clamp(dot(n,h),0.,1.);let vh=clamp(dot(v,h),0.,1.);
 let a=rough*rough;let a2=a*a;let d=a2/(3.141592654*pow(1.-nh*nh*(1.-a2),2.));
 let gv=nl*sqrt(a2+(1.-a2)*nv*nv);let gl=nv*sqrt(a2+(1.-a2)*nl*nl);return source_fresnel(f0,1.,vh)*(.5/max(gv+gl,1e-6))*d;
}
/// What a smooth thing mirrors, blurred by its roughness.
fn pavement_around(r:vec3<f32>,rough:f32)->vec3<f32>{
 return mix(light.ground.rgb*.4,light.sky.rgb,smoothstep(-.25-rough*.5,.35+rough*.6,r.y))*.3183;
}
fn pavement_lit(g:Goods,fab:vec2<f32>,plain:bool)->vec3<f32>{
 let rough=clamp(g.rough,.045,1.);let nv=clamp(dot(g.n,g.v),0.,1.);let sun=light.sun.xyz;
 let metal=select(g.metal,0.,plain);let f0=mix(vec3(.04),g.base,metal);let diffuse=g.base*(1.-metal);
 let f=vec3(.04);let shown=clamp(dot(g.gn,sun)*8.,0.,1.);
 let c=source_direct_diffuse(g.n,g.v,sun,light.radiance.rgb*shown,diffuse,f,1.)
  +source_direct_specular(g.n,sun,light.radiance.rgb*shown,goods_ggx(rough,f0,g.n,g.v,sun),source_direct_compensation(fab,f0))
  +source_indirect_diffuse(base_hemi(g.n,light.sky.rgb,light.ground.rgb),diffuse,source_single_scatter(fab,f,1.),source_multi_scatter(fab,f,1.))*g.ao;
 if(plain){return c;}
 // Without something to mirror, metal is black and glaze is chalk.
 return c+(f0*fab.x+fab.y)*pavement_around(reflect(-g.v,g.n),rough)*source_specular_occlusion(nv,rough,g.ao);
}
/// Glasses on the table, premultiplied. Black is the contact shadow and mirrors nothing.
fn pavement_clear(c:vec4<f32>,n:vec3<f32>,v:vec3<f32>,plain:bool)->vec4<f32>{
 let lit=(light.sky.rgb+light.ground.rgb)*.3183*.5+light.radiance.rgb*.05;
 if(plain||max(c.r,max(c.g,c.b))<.004){return vec4(c.rgb*lit*c.a,c.a);}
 let nv=clamp(dot(n,v),0.,1.);let f=.04+.96*pow(1.-nv,5.);let cover=clamp(c.a+(1.-c.a)*pow(1.-nv,3.)*.45,0.,1.);
 let spark=pow(max(dot(n,normalize(v+light.sun.xyz)),0.),420.)*light.radiance.rgb*1.4;
 return vec4(c.rgb*lit*cover+pavement_around(reflect(-v,n),.05)*(f*1.6+.02)+spark,clamp(cover+f*.5,0.,1.));
}
