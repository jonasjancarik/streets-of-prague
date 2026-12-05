@group(1) @binding(0) var landmark_atlas:texture_2d<f32>;
@group(1) @binding(1) var landmark_sampler:sampler;
struct LandmarkCut {value:vec4<f32>};
@group(1) @binding(2) var<uniform> landmark_cut:LandmarkCut;
struct LandmarkStyle {value:vec4<u32>};
@group(1) @binding(3) var<uniform> landmark_style:LandmarkStyle;
// Actual src/shading.ts NOISE_GLSL/roofTiles + LANDMARK_ROOF specialization.
// Same shared Source noise atlas; explicit level0 repeat/linear uses the
// existing atlas sampler, without another texture or per-frame material owner.
fn lm_hash12(p:vec2<f32>)->f32{var p3=fract(vec3(p.x,p.y,p.x)*.1031);p3+=vec3(dot(p3,p3.yzx+vec3(33.33)));return fract((p3.x+p3.y)*p3.z);}
fn lm_noise(p:vec2<f32>)->f32{let i=floor(p);let f=p-i;return textureSampleLevel(source_noise,landmark_sampler,((i-256.*floor(i/256.))+f*f*(vec2(3.)-2.*f)+vec2(.5))/256.,0.).r;}
fn lm_fbm(p0:vec2<f32>)->f32{var p=p0;var a=.5;var s=0.;for(var i=0;i<4;i++){s+=a*lm_noise(p);p=p*2.03+vec2(11.7);a*=.5;}return s;}
fn lm_blocks(p:vec2<f32>,size:vec2<f32>)->vec2<f32>{var q=p/size;let row=floor(q.y);q.x+=step(1.,row-2.*floor(row/2.))*.5;let c=floor(q);let f=fract(q);let e=min(f,vec2(1.)-f)*size;return vec2(min(e.x,e.y),lm_hash12(c));}
fn lm_width(p:vec2<f32>)->f32{return length(abs(dpdxCoarse(p))+abs(dpdyCoarse(p)));}
fn lm_mottle(q:vec2<f32>,w:f32,row_map:f32)->f32{let fine=(lm_noise(vec2(q.x/1.4,q.y/.6)+vec2(3.7))-.5)*.2;let broad=(lm_noise(vec2(q.x/4.5,q.y/1.8)+vec2(11.3))-.5)*.16;return 1.+fine*(1.-smoothstep(row_map*1.2,row_map*2.6,w))+broad;}
fn lm_slate(c0:vec3<f32>,wp:vec2<f32>,n:vec3<f32>)->vec3<f32>{
 let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0001));let across=vec2(-down.y,down.x);let size=vec2(.3,.22);let q=vec2(dot(wp,across),dot(wp,down)/max(n.y,.3));let b=lm_blocks(q,size);let row=fract(q.y/size.y);let row_tone=.96+.08*lm_hash12(vec2(floor(q.y/size.y),4.7));var t=c0*(.9+.2*b.y);t*=mix(vec3(1.07,.95,.86),vec3(.95,1.,1.05),fract(b.y*7.3));t*=(.8+.25*smoothstep(0.,.4,row))*row_tone;t=mix(t*.72,t,smoothstep(0.,.012,b.x));let mean=c0*vec3(.98,.945,.925);let rows=mean*(.8+.25*smoothstep(0.,.4,row))*row_tone;let row_map=max(n.y,.3)*size.y;let w=lm_width(wp);let tiles_seen=1.-smoothstep(size.x*.25,size.x*.7,w);let rows_seen=1.-smoothstep(row_map*.3,row_map*.7,w);var c=mix(mean*.99,mix(rows,t,tiles_seen),rows_seen)*lm_mottle(q,w,row_map);c*=.88+.24*lm_fbm(wp*.22);return mix(c,c*vec3(.86,.9,.8),smoothstep(.62,.75,lm_fbm(wp*.09+vec2(4.)))*.7);
}
fn lm_beaver_end(x:f32)->f32{let u=fract(x)*2.-1.;return 1.-.32*(1.-sqrt(max(0.,1.-u*u)));}
fn lm_beaver(c0:vec3<f32>,wp:vec2<f32>,n:vec3<f32>)->vec3<f32>{
 let down=normalize(vec2(n.x,-n.z)+vec2(0.,.0001));let q=vec2(dot(wp,vec2(-down.y,down.x)),dot(wp,down)/max(n.y,.3))/vec2(.18,.3);let row=floor(q.y);let fy=fract(q.y);let top=step(fy,lm_beaver_end(q.x));let under=(1.-top)*step(fy,lm_beaver_end(q.x+.5));let x=q.x+.5*(1.-top);let col=floor(x);let fx=fract(x);let h=lm_hash12(vec2(col,row*2.+1.-top));let weather_patch=lm_noise(vec2(col,row)*.23);let row_tone=.96+.08*lm_hash12(vec2(row,4.7));var t=c0*(.8+.28*h)*(1.08-.28*smoothstep(.55,.85,weather_patch));t*=mix(vec3(1.06,.97,.9),vec3(.9,.94,1.),fract(h*7.3));t*=(.9+.14*smoothstep(0.,.6,fy))*row_tone;t*=mix(1.,mix(.45,.72,under),1.-top);t*=mix(.62,1.,smoothstep(0.,.05,min(fx,1.-fx)));let mean=c0*vec3(.93,.905,.9);let a=1.-clamp((1.-fy)/.32,0.,1.);let gap=1.-sqrt(max(0.,1.-a*a));let rows=mean*(.9+.14*smoothstep(0.,.6,fy))*(1.-.42*gap)*row_tone;let row_map=max(n.y,.3)*.3;let w=lm_width(wp);let tiles_seen=1.-smoothstep(.045,.126,w);let rows_seen=1.-smoothstep(row_map*.3,row_map*.7,w);var c=mix(mean*.99*.971,mix(rows,t,tiles_seen),rows_seen)*lm_mottle(q*vec2(.18,.3),w,row_map);c*=.9+.2*lm_fbm(wp*.22);return mix(c,c*vec3(.86,.9,.8),smoothstep(.62,.75,lm_fbm(wp*.09+vec2(4.)))*.7);
}
fn lm_roof(color:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 let face=cross(dpdxCoarse(world),dpdyCoarse(world));let n=normalize(face*select(-1.,1.,face.y>=0.));let mx=max(color.r,max(color.g,color.b));let mn=min(color.r,min(color.g,color.b));let hue=(color.g-color.b)/max(mx-mn,.001)/6.;let lightness=dot(color,vec3(.299,.587,.114));let warm=max(smoothstep(.18,.3,(mx-mn)/max(mx,.001))*(1.-smoothstep(.11,.16,hue)),1.-smoothstep(.02,.06,lightness))*step(max(color.g,color.b),color.r+.01)*smoothstep(.15,.3,n.y)*(1.-smoothstep(.94,.98,n.y));let c=vec3(.4183,.1199,.0671)*clamp(lightness/.15,.15,1.7);var tile:vec3<f32>;if max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b))>.08{tile=lm_beaver(c,vec2(world.x,-world.z),n);}else{tile=lm_slate(c,vec2(world.x,-world.z),n);}return mix(color,tile,warm);
}
@group(1)@binding(4)var<uniform>landmark_roof_weather:vec4<f32>;
@fragment fn fs_landmark(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 var color=textureSample(landmark_atlas,landmark_sampler,input.landmark_uv).rgb;
 if(input.world.y>landmark_cut.value.y&&distance(input.world.xz,landmark_cut.value.xz)<landmark_cut.value.w){discard;}
 if landmark_style.value.x==2u&&landmark_roof_weather.y<.5{color=lm_roof(color,input.world);}
 var normal=normalize(input.normal);if landmark_style.value.y!=0u&&!front{normal=-normal;}
 return source_apply_fog(vec4(source_lambert(color,normal,input.world),1.),input.view_depth);
}
