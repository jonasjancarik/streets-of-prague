struct View { extent:vec4<f32>, route:vec4<f32> };
@group(0) @binding(0) var<uniform> view:View;
override first_dot:u32=8192u;
override srgb_output:bool=false;
struct Out {
    @builtin(position) clip:vec4<f32>,
    @location(0) a:vec2<f32>,
    @location(1) b:vec2<f32>,
    @location(2) station:vec2<f32>,
    @location(3) @interpolate(flat) mark:u32,
};
fn centre(size:f32)->vec2<f32>{
    return vec2(view.extent.x-12.*view.extent.z-size*.5,view.extent.w+size*.5);
}
@vertex fn vertex(@location(0) a:vec2<f32>, @location(1) b:vec2<f32>,
                  @location(2) station:vec2<f32>, @builtin(vertex_index) v:u32,
                  @builtin(instance_index) instance:u32)->Out {
    let size=floor(150.*min(view.extent.z,2.)+.5)*max(1.,view.extent.z*.5);
    let scale=size/1120.;
    let c=centre(size);
    var o:Out;
    var p:vec2<f32>;
    if(instance>=first_dot){
        // Dots are already relative to the sampled player, independent of route offset.
        o.a=c+vec2(a.x,-a.y)*scale;
        o.b=o.a;
        o.mark=select(1u,2u,b.x>0.);
        let pad=3.*view.extent.z+1.;
        p=o.a+vec2(select(-pad,pad,(v&2u)!=0u),select(-pad,pad,(v&1u)!=0u));
    }else{
        o.mark=0u;
        o.a=c+vec2(a.x-view.route.x,-a.y+view.route.y)*scale;
        o.b=c+vec2(b.x-view.route.x,-b.y+view.route.y)*scale;
        let d=o.b-o.a;
        let unit=d/max(length(d),.000001);
        let n=vec2(-unit.y,unit.x);
        let pad=1.75*view.extent.z+1.;
        p=select(o.a-unit*pad,o.b+unit*pad,(v&2u)!=0u)+n*select(-pad,pad,(v&1u)!=0u);
    }
    o.clip=vec4(2.*p.x/view.extent.x-1.,1.-2.*p.y/view.extent.y,0.,1.);
    o.station=station;
    return o;
}
@fragment fn fragment(o:Out)->@location(0) vec4<f32>{
    let size=floor(150.*min(view.extent.z,2.)+.5)*max(1.,view.extent.z*.5);
    if(length(o.clip.xy-centre(size))>size*.5-view.extent.z){discard;}
    var alpha:f32;
    var c:vec3<f32>;
    let job=vec3(94.,230.,168.)/255.;
    if(o.mark!=0u){
        alpha=clamp(3.*view.extent.z+.5-length(o.clip.xy-o.a),0.,1.);
        c=select(vec3(91.,140.,255.)/255.,job,o.mark==2u);
    }else{
        if(o.station.y<view.route.z){discard;}
        let d=o.b-o.a;
        let t=clamp(dot(o.clip.xy-o.a,d)/max(dot(d,d),.000001),0.,1.);
        if(mix(o.station.x,o.station.y,t)<view.route.z){discard;}
        alpha=clamp(1.75*view.extent.z+.5-length(o.clip.xy-o.a-d*t),0.,1.);
        c=select(vec3(108.,196.,255.)/255.,job,view.route.w>0.);
    }
    let linear=select(c/12.92,pow((c+.055)/1.055,vec3(2.4)),c>vec3(.04045));
    return vec4(select(c,linear,srgb_output),alpha);
}
