// Source ground.ts strips hold and shading.ts pPaint. Existing 44B UV stores
// centre-line x/z offset; genuine width is fixed0.12m. eye.w is actual viewport.
@vertex fn vs_court(@location(0) position:vec3<f32>,@location(1) normal:vec3<f32>,@location(2) colour:vec3<f32>,@location(3) offset:vec2<f32>)->Output{
 var o:Output;let clip=camera.view_projection*vec4(position,1.);
 // The view rotation is orthonormal: the xyz norm of VP's y row is P[1][1].
 let sy=length(vec3(camera.view_projection[0].y,camera.view_projection[1].y,camera.view_projection[2].y));
 let pixel=abs(clip.w)*2./max(sy*asphalt_frame.eye.w,1e-6);
 let p=position+vec3(offset.x,0.,offset.y)*(max(1.,1.6*pixel/.12)-1.);
 o.world=p;o.normal=normal;o.color=colour;o.clip=camera.view_projection*vec4(p,1.);o.view_depth=o.clip.w;return o;
}
@fragment fn fs_court(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let p=vec2(i.world.x,-i.world.z);let pixel=length(fwidth(p));let near=1.-smoothstep(.008,.028,pixel);let dg=1.-smoothstep(.12,.42,pixel);let dr=1.-smoothstep(.024,.084,pixel);
 var c=i.color*vec3(.93,.92,.88)*(.88+.14*road_fbm(p*.35));
 let wear=smoothstep(.5,.8,road_fbm(p*1.1+vec2(13.))*.7+road_noise(p*4.3)*.3);
 let flaky=smoothstep(.45,.7,road_fbm(p*2.3+vec2(5.)));
 let chips=smoothstep(.55,.7,road_noise(p*34.))*flaky*near;
 let specks=smoothstep(.86,.95,road_noise(p*61.+vec2(7.)))*near;
 c=mix(c,vec3(.3,.3,.29),clamp(wear*.72+chips*.7,0.,.85));c*=1.-specks*.35;
 let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;
 let grit2=textureSample(asphalt_grit,asphalt_noise_sampler,(p+vec2(41.))/512.).rg;
 if(asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*dg)*(1.-grit2.x*.22)*(1.-grit2.y*.12*dg);}
 c*=source_ground_relief(p);let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c*=mix(1.,.6,wet);let puddle=smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35)*smoothstep(.35,.9,wet);shine=(.1+.4*puddle)*wet;c*=1.-.35*puddle;if(w.w>.01){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*dr*puddle;}}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*(.15+.85*w.z)*1.15);let snow=vec3(.78,.8,.84)*(.94+.06*road_noise(p*4.));c=mix(c,mix(snow*vec3(.72,.7,.68),snow,w.z*w.z),cover);shine*=1.-cover;}
 let normal=normalize(select(-i.normal,i.normal,front));var lit=source_ground_lit(c,normal,i.world,shine);let slant=1.-max(normalize(asphalt_frame.eye.xyz-i.world).y,0.);let s2=slant*slant;lit+=source_wet_mirror(i.world,shine)*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
