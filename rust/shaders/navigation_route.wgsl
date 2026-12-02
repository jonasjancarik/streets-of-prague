struct Camera{view_projection:mat4x4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
@group(1) @binding(0) var<uniform> progress:vec4<f32>;
struct Out{@builtin(position) clip:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) station:f32};
@vertex fn vertex(@location(0) position:vec3<f32>,@location(1) uv:vec2<f32>,@location(2) station:f32)->Out{var o:Out;o.clip=camera.view_projection*vec4(position,1.);o.uv=uv;o.station=station;return o;}
fn linear(c:vec3<f32>)->vec3<f32>{return select(c/12.92,pow((c+.055)/1.055,vec3(2.4)),c>vec3(.04045));}
@fragment fn fragment(o:Out)->@location(0)vec4<f32>{
 // Literal Source canvas motif: 64x32, translucent band and six-point arrow.
 let p=vec2(fract(o.uv.x+progress.y)*64.,o.uv.y*32.);
 let v=array<vec2<f32>,6>(vec2(18.,4.),vec2(34.,4.),vec2(50.,16.),vec2(34.,28.),vec2(18.,28.),vec2(34.,16.));
 var inside=false;for(var i=0u;i<6u;i++){let a=v[i];let b=v[(i+1u)%6u];if((a.y>p.y)!=(b.y>p.y)){if(p.x<(b.x-a.x)*(p.y-a.y)/(b.y-a.y)+a.x){inside=!inside;}}}
 let band=select(0.,.45,p.y>=4.&&p.y<=28.);let alpha=select(band,1.,inside)*.85*clamp((o.station-progress.x-1.)/14.,0.,1.);
 if(alpha<=0.){discard;}let colour=select(vec3(108.,196.,255.),vec3(94.,230.,168.),progress.z>0.)/255.;return vec4(linear(colour),alpha);
}
