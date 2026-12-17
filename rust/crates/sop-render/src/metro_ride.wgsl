struct MetroPicture {dig:vec4<f32>,base:vec4<f32>,models:array<mat4x4<f32>,5>,flags:vec4<u32>,portals:array<vec4<f32>,4>};
@group(1) @binding(0) var<uniform> metro:MetroPicture;
fn metro_output(p:vec3<f32>,n:vec3<f32>,c:vec3<f32>)->Output{var o:Output;o.clip=camera.view_projection*vec4(p,1.);o.normal=n;o.color=c;o.world=p;o.view_depth=o.clip.w;return o;}
@vertex fn vs_tunnel(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>)->Output{
    if metro.flags.y!=0u {
        let ends=metro.portals[u32(n.x)];
        return metro_output(p+vec3(0.,mix(ends.x,ends.y,n.z),0.),vec3(0.,1.,0.),c);
    }
    return metro_output(p+vec3(0.,metro.base.x,0.),n,c);}
struct TrainOutput {
    @builtin(position) clip:vec4<f32>,
    @location(0) normal:vec3<f32>,
    @location(1) color:vec3<f32>,
    @location(2) world:vec3<f32>,
    @location(3) view_depth:f32,
    @location(4) @interpolate(flat) surface:u32
};
@vertex fn vs_train(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@builtin(instance_index)i:u32)->TrainOutput{
    let m=metro.models[i];
    let o=metro_output((m*vec4(p,1.)).xyz,(m*vec4(n,0.)).xyz,c);
    return TrainOutput(o.clip,o.normal,o.color,o.world,o.view_depth,metro.flags.z & (1u<<i));
}
@fragment fn fs_train(i:TrainOutput)->@location(0) vec4<f32>{
    if i.surface==0u && distance(i.world.xz,metro.dig.xy)>metro.dig.z {discard;}
    return source_apply_fog(vec4(source_lambert(i.color,normalize(i.normal),i.world),1.),i.view_depth);
}
@vertex fn vs_earth(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>)->Output{return metro_output(vec3(metro.dig.x+p.x*metro.dig.z,p.y+metro.base.x,metro.dig.y+p.z*metro.dig.z),n,c);}
@fragment fn fs_tunnel(i:Output)->@location(0) vec4<f32>{if distance(i.world.xz,metro.dig.xy)>metro.dig.z{discard;}return source_apply_fog(vec4(source_lambert(i.color,normalize(i.normal),i.world),1.),i.view_depth);}
fn metro_noise(p:vec2<f32>)->f32{let i=floor(p);let f=p-i;let cell=i-floor(i/256.)*256.;return textureSampleLevel(source_noise,cloud_sampler,(cell+f*f*(3.-2.*f)+.5)/256.,0.).r;}
fn metro_fbm(p0:vec2<f32>)->f32{var p=p0;var a=.5;var s=0.;for(var k=0;k<4;k++){s+=a*metro_noise(p);p=p*2.03+11.7;a*=.5;}return s;}
struct EarthOutput{@location(0)colour:vec4<f32>,@builtin(frag_depth)depth:f32};
@fragment fn fs_earth(i:Output)->EarthOutput{var o:EarthOutput;let c=i.color*(.8+.4*metro_fbm(vec2(i.world.x,-i.world.z)*.7));o.colour=source_apply_fog(vec4(source_lambert(c,normalize(i.normal),i.world),1.),i.view_depth);o.depth=1.;return o;}
