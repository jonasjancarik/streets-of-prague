// Authenticated Source white Lambert sandstone, concrete finish and shared GRIT/weather.
@group(1) @binding(5) var<uniform> stone_cut:vec4<f32>;
fn stone_blocks(p:vec2<f32>)->f32{var q=p/vec2(3.,2.4);q.x+=step(1.,q.y-2.*floor(q.y/2.))*.5;let f=fract(q);let e=min(f,vec2(1.)-f)*vec2(3.,2.4);return min(e.x,e.y);}
@fragment fn fs_charles_stone(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 if(i.world.y>stone_cut.y&&distance(i.world.xz,stone_cut.xz)<stone_cut.w){discard;}
 let p=vec2(i.world.x,-i.world.z);let pixel=length(fwidth(p));let d=1.-smoothstep(.2,.7,pixel);let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
 var c=textureSample(asphalt_scan,asphalt_sampler,vec2(i.stone_uv.x,1.-i.stone_uv.y)).rgb;
 c*=(.9+.12*road_fbm(p*.4))*mix(.8,1.,smoothstep(.01,.04,stone_blocks(p))*d+1.-d);
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg);}
 c*=road_fbm(p*.004)*.14+.93;
 let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c*=mix(1.,.6,wet);let puddle=smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35)*smoothstep(.35,.9,wet);shine=(.1+.4*puddle)*wet;c*=1.-puddle*.35;if(w.w>.01&&dr*puddle>0.){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*dr*puddle;}}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*(.15+.85*w.z)*1.15);var snow=vec3(.78,.8,.84)*(road_noise(p*4.)*.06+.94);snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);c=mix(c,snow,cover);shine*=1.-cover;}
 let n=normalize(select(-i.normal,i.normal,front));var lit=source_ground_lit(c,n,i.world,shine);let slant=1.-max(normalize(camera.eye.xyz-i.world).y,0.);let s2=slant*slant;lit+=source_wet_mirror(i.world,shine)*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
