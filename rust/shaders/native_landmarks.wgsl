@group(2) @binding(8) var<uniform> lm_environment:vec4<f32>;
@group(2) @binding(9) var lm_strips:texture_2d<f32>;
@group(2) @binding(10) var lm_sampler:sampler;
fn lm_glass(uv:vec2<f32>,world:vec3<f32>,n:vec3<f32>)->vec3<f32>{
 if uv.x<=0.{return vec3(0.);}
 let eye=normalize(camera.eye.xyz-world);
 let ray=reflect(-eye,n);
 let day=dot(light.sky_ref.rgb,vec3(.3,.59,.11));
 let haze=mix(light.sky_ref.rgb,vec3(day),.64);
 let sky=mix(haze*8.,light.sky_ref.rgb*3.2,smoothstep(.05,.85,ray.y));
 var glaze=mix(light.street_ref.rgb,sky,smoothstep(-.12,.14,ray.y));
 let v=.806*(1.-ray.y/max(length(ray.xz),.001)/.7);
 if lm_environment.x>.5&&v>=0.&&v<=1.{
  let at=vec2(atan2(ray.z,ray.x)/6.2831853+.5,1.-(uv.y+clamp(v,.01,.99))/7.);
  let strip=textureSampleLevel(lm_strips,lm_sampler,at,2.);
  glaze=mix(glaze,strip.rgb*dot(light.street_ref.rgb,vec3(.3,.59,.11))*18.,strip.a);
 }
 let sunward=dot(ray.xz,light.sun.xz)/max(length(ray.xz)*length(light.sun.xz),.001);
 let silver=smoothstep(.59,.97,sunward)*smoothstep(-.42,-.02,ray.y);
 glaze+=vec3(1.,.99,.94)*day*24.*silver*smoothstep(.003,.018,day);
 let slant=1.-clamp(abs(dot(eye,n)),0.,1.);
 return glaze*uv.x*(.46+.74*slant*slant);
}
@group(1) @binding(5) var landmark_detail:texture_2d<f32>;
fn landmark_finish(s:vec4<f32>, world:vec3<f32>, n:vec3<f32>)->f32{
 let k=floor(s.z*8.+.5);
 let metres=s.xy*512.;
 var rate=vec2(.24);
 if k==3.{rate=vec2(.68,1.22);}
 if k==4.{rate=vec2(1.,.42);}
 if k==5.{rate=vec2(.5,2.);}
 if k==7.{rate=vec2(.86,.64);}
 let grain=textureSample(landmark_detail,landmark_sampler,metres*rate).rgb-vec3(.5);
 let wear=textureSample(landmark_detail,landmark_sampler,metres*vec2(.119,.073)).r-.5;
 var finish=1.;
 if k==1.||k==6.{finish+=grain.r*select(.95,1.28,k==1.)+wear*.72;}
 if k==2.||k==3.||k==7.{finish+=grain.g*1.62+wear*.55;}
 if k==4.{finish+=grain.b*1.72+wear*.48;}
 if k==5.{
  let eye=normalize(camera.eye.xyz-world);
  let ray=reflect(-eye,n);
  let grazing=1.-clamp(abs(dot(eye,n)),0.,1.);
  finish+=grain.b*.64+.48*grazing*grazing+.31*smoothstep(.05,.46,ray.y)+1.15*smoothstep(.89,1.,dot(ray,light.sun.xyz));
 }
 return max(.28,finish)*(1.-s.w*select(.34,.15,k==0.));
}
@group(1) @binding(0) var landmark_atlas:texture_2d<f32>;
@group(1) @binding(1) var landmark_sampler:sampler;
struct LandmarkCut {value:vec4<f32>,parameters:vec4<f32>};
@group(1) @binding(2) var<uniform> landmark_cut:LandmarkCut;
struct LandmarkStyle {value:vec4<u32>};
@group(1) @binding(3) var<uniform> landmark_style:LandmarkStyle;
// Survey landmarks use the same staggered Source tile pattern as slate,
// with the size selected by the brightness-scaled photograph palette.
fn lm_noise(p:vec2<f32>)->f32{let i=floor(p);let f=p-i;return textureSampleLevel(source_noise,landmark_sampler,((i-256.*floor(i/256.))+f*f*(vec2(3.)-2.*f)+vec2(.5))/256.,0.).r;}
fn lm_roof(color:vec3<f32>,world:vec3<f32>)->vec3<f32>{
 let face=cross(dpdxCoarse(world),dpdyCoarse(world));
 let w=lm_width(world.xz);let wp=vec2(world.x,-world.z);
 let n=face*select(-1.,1.,face.y>=0.)*inverseSqrt(max(dot(face,face),1e-20));
 let mx=max(color.r,max(color.g,color.b));let mn=min(color.r,min(color.g,color.b));let hue=(color.g-color.b)/max(mx-mn,.001)/6.;let lightness=dot(color,vec3(.299,.587,.114));let warm=max(smoothstep(.18,.3,(mx-mn)/max(mx,.001))*(1.-smoothstep(.11,.16,hue)),1.-smoothstep(.02,.06,lightness))*step(max(color.g,color.b),color.r+.01)*smoothstep(.15,.3,n.y)*(1.-smoothstep(.94,.98,n.y));let c=vec3(.41828947,.11987420,.06709923)*clamp(lightness/.15,.15,1.7);
 let slate=max(c.r,max(c.g,c.b))-min(c.r,min(c.g,c.b))<=.08;
 return mix(color,lm_tiles(c,lm_slope(wp,n),wp,n,w,slate),warm);
}
@group(1)@binding(4)var<uniform>landmark_roof_weather:vec4<f32>;
@fragment fn fs_landmark(input:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 var color=textureSample(landmark_atlas,landmark_sampler,input.landmark_uv).rgb;
 if landmark_style.value.x==2u&&landmark_roof_weather.y<.5{color=lm_roof(color,input.world);}
 if(input.world.y>landmark_cut.value.y&&distance(input.world.xz,landmark_cut.value.xz)<landmark_cut.value.w){discard;}
 var normal=normalize(input.normal);if input.color.g>.5&&!front{normal=-normal;}
 color*=landmark_finish(input.finish,input.world,normal);
 let rgba=vec4(source_lambert(color,normal,input.world)+lm_glass(input.wear_local.xy,input.world,normal),input.color.r);
 return skyline_mix(rgba,input.world,input.view_depth,landmark_cut.parameters.z,source_atmosphere.fog_control,source_atmosphere.fog_color.rgb);
}
