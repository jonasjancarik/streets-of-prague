// Source ground.ts strips hold and shading.ts pPaint. Existing 44B UV stores
// centre-line x/z offset; genuine width is fixed0.12m. eye.w is actual viewport.
fn paint_vertex(position:vec3<f32>,normal:vec3<f32>,colour:vec3<f32>,offset:vec2<f32>,width:f32)->Output{
 var o:Output;let clip=camera.view_projection*vec4(position,1.);
 // The view rotation is orthonormal: the xyz norm of VP's y row is P[1][1].
 let sy=length(vec3(camera.view_projection[0].y,camera.view_projection[1].y,camera.view_projection[2].y));
 let pixel=abs(clip.w)*2./max(sy*asphalt_frame.eye.w,1e-6);
 let p=position+vec3(offset.x,0.,offset.y)*(max(1.,1.6*pixel/width)-1.);
 o.world=p;o.normal=normal;o.color=colour;o.clip=camera.view_projection*vec4(p,1.);o.view_depth=o.clip.w;return o;
}
// Direct indexed draws retain their order and original 44-byte vertices.
@vertex fn vs_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>,@builtin(instance_index) kind:u32)->Output{
 let width=array<f32,8>(.12,.5,.13,.15,1.,.32,.30,.078)[kind];
 return paint_vertex(p,n,c,select(offset,vec2(0.),kind==4u),width);
}
@vertex fn vs_court(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.12);}
@vertex fn vs_zebra(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.5);}
@vertex fn vs_lane_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.13);}
@vertex fn vs_parking_paint(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.15);}
@vertex fn vs_arrow(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,vec2(0.),1.);}
@vertex fn vs_hatch(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.32);}
@vertex fn vs_taper(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.30);}
@vertex fn vs_cycle(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) offset:vec2<f32>)->Output{return paint_vertex(p,n,c,offset,.078);}
fn paint_colour(i:Output)->vec3<f32>{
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
 return c;
}
fn decorated_ground(i:Output,c0:vec3<f32>,front:bool)->vec4<f32>{
 var c=c0;let p=vec2(i.world.x,-i.world.z);let pixel=length(fwidth(p));let dr=1.-smoothstep(.024,.084,pixel);
 c*=source_ground_relief(p);let w=asphalt_frame.weather;var wet=w.x;var shine=0.;if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
 if(wet>.01){c*=mix(1.,.6,wet);let puddle=smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35)*smoothstep(.35,.9,wet);shine=(.1+.4*puddle)*wet;c*=1.-.35*puddle;if(w.w>.01){shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*dr*puddle;}}
 if(w.y>.01){let edge=road_fbm2(p*.3+vec2(9.))*.6;let cover=smoothstep(edge,edge+.25,w.y*(.15+.85*w.z)*1.15);let snow=vec3(.78,.8,.84)*(.94+.06*road_noise(p*4.));c=mix(c,mix(snow*vec3(.72,.7,.68),snow,w.z*w.z),cover);shine*=1.-cover;}
 let normal=normalize(select(-i.normal,i.normal,front));c=source_dig_colour(c,i.world,true);var lit=source_ground_lit(c,normal,i.world,shine);let slant=1.-max(normalize(asphalt_frame.eye.xyz-i.world).y,0.);let s2=slant*slant;lit+=source_wet_mirror(i.world,shine)*shine+source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
@fragment fn fs_court(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return decorated_ground(i,paint_colour(i),front);}
// Source laying angle is a genuine per-piece attribute. It has a dedicated
// varying, never a fake normal or another vertex/storage/bind layout.
struct TactileOutput{@builtin(position) clip:vec4<f32>,@location(0) world:vec3<f32>,@location(1) colour:vec3<f32>,@location(2) lay:f32,@location(3) view_depth:f32};
@vertex fn vs_tactile(@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) c:vec3<f32>,@location(3) uv:vec2<f32>)->TactileOutput{var o:TactileOutput;o.world=p;o.colour=c;o.lay=uv.x;o.clip=camera.view_projection*vec4(p,1.);o.view_depth=o.clip.w;return o;}
fn tactile_colour(i:TactileOutput,studs:bool)->vec3<f32>{let p=vec2(i.world.x,-i.world.z);let q=vec2(cos(i.lay)*p.x+sin(i.lay)*p.y,-sin(i.lay)*p.x+cos(i.lay)*p.y);let f=q/.4;let shift=step(1.,f.y-floor(f.y/2.)*2.)*.5;let b=fract(f+vec2(shift,0.));let edge=min(b,vec2(1.)-b)*.4;let tile=min(edge.x,edge.y);let d=1.-smoothstep(.012,.042,length(fwidth(q)));var c=i.colour*(.92+.1*road_fbm(q*3.));c*=mix(.86,1.,smoothstep(.004,.012,tile));var relief=0.;if(studs){let xy=fract(q/.06)-vec2(.5);let r=length(xy);let top=smoothstep(.27,.2,r);relief=top*(.12+.1*(xy.y-xy.x)/.3)-.14*smoothstep(.36,.27,r)*(1.-top);}else{let r=abs(fract(q.y/.075)-.5)*2.;relief=.14*smoothstep(.55,.25,r)-.1*smoothstep(.75,.95,r);}return c*(1.+relief*d);}
fn tactile_ground(i:TactileOutput,front:bool,studs:bool)->vec4<f32>{var o:Output;o.clip=i.clip;o.world=i.world;o.normal=vec3(0.,1.,0.);o.color=i.colour;o.view_depth=i.view_depth;return decorated_ground(o,tactile_colour(i,studs),front);}
@fragment fn fs_tactile_studs(i:TactileOutput,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tactile_ground(i,front,true);}
@fragment fn fs_tactile_ribs(i:TactileOutput,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return tactile_ground(i,front,false);}
