struct Map { extent:vec4<f32>, rect:vec4<f32>, view:vec4<f32>, actor:vec4<f32>, pin:vec4<f32>, colour:vec4<f32>, settings:vec4<f32> };
@group(0) @binding(0) var<uniform> map:Map;
override srgb_output:bool=false;
struct Out { @builtin(position) clip:vec4<f32>, @location(0) a:vec2<f32>, @location(1) b:vec2<f32> };
fn pixel(point:vec2<f32>)->vec2<f32> {return map.rect.xy+map.rect.zw*.5+(point-map.view.xy)*vec2(map.extent.w,-map.extent.w);}
fn clip(point:vec2<f32>)->vec4<f32>{return vec4(point/map.extent.xy*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);}
@vertex fn background(@builtin(vertex_index) v:u32)->Out {var o:Out;o.clip=vec4(select(-1.,1.,(v&2u)!=0u),select(-1.,1.,(v&1u)!=0u),0.,1.);o.a=vec2(0.);o.b=vec2(0.);return o;}
@vertex fn line(@location(0) a:vec2<f32>,@location(1) b:vec2<f32>,@builtin(vertex_index) v:u32)->Out {
    let pa=pixel(select(a+map.view.zw,a,map.settings.y>0.));let pb=pixel(select(b+map.view.zw,b,map.settings.y>0.));
    let d=pb-pa;let u=d/max(length(d),.000001);let n=vec2(-u.y,u.x);let r=map.settings.x*map.extent.z*.5+1.;
    let p=select(pa-u*r,pb+u*r,(v&2u)!=0u)+n*select(-r,r,(v&1u)!=0u);
    var o:Out;o.clip=clip(p);o.a=pa;o.b=pb;return o;
}
fn colour(rgb:vec3<f32>,alpha:f32)->vec4<f32> {let linear=select(rgb/12.92,pow((rgb+.055)/1.055,vec3(2.4)),rgb>vec3(.04045));return vec4(select(rgb,linear,srgb_output),alpha);}
fn inside(p:vec2<f32>)->bool{return all(p>=map.rect.xy)&&all(p<=map.rect.xy+map.rect.zw);}
fn segment_distance(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->f32{let d=b-a;return length(p-a-d*clamp(dot(p-a,d)/max(dot(d,d),.000001),0.,1.));}
@vertex fn boundary(@location(0) point:vec2<f32>)->Out {
    var o:Out;o.clip=clip(pixel(point));o.a=vec2(0.);o.b=vec2(0.);return o;
}
@fragment fn shade(o:Out)->@location(0) vec4<f32>{
    if(!inside(o.clip.xy)){discard;}
    return colour(vec3(20.,13.,12.)/255.,0.7);
}
@fragment fn paper(o:Out)->@location(0) vec4<f32> {return colour(vec3(236.,228.,214.)/255.,1.);}
@fragment fn stroke(o:Out)->@location(0) vec4<f32>{if(!inside(o.clip.xy)){discard;}let a=clamp(map.settings.x*map.extent.z*.5+.5-segment_distance(o.clip.xy,o.a,o.b),0.,1.)*map.colour.w;if(a<=0.){discard;}return colour(map.colour.xyz,a);}
@fragment fn markers(o:Out)->@location(0) vec4<f32>{let p=o.clip.xy;if(!inside(p)){discard;}let dpr=map.extent.z;let ink=vec3(20.,13.,12.)/255.;
    // The map centre is a selectable point with either keys or a pad.
    // Leave the actor, waypoint and road underneath fully visible.
    let delta=abs((p-map.rect.xy-map.rect.zw*.5)/dpr);
    let along=max(delta.x,delta.y);
    let across=min(delta.x,delta.y);
    if(along>=13. && along<23. && across<2.){
        return colour(select(vec3(1.),ink,along>=14. && along<22. && across<1.),1.);
    }
    let d=length(p-pixel(map.actor.xy));if(d<7.*dpr){return colour(select(ink,vec3(1.),d<5.*dpr),1.);}
    if(map.pin.z>0.){let at=pixel(map.pin.xy);let dot=length(p-at);if(dot<7.*dpr){return colour(select(ink,vec3(200.,36.,29.)/255.,dot<5.*dpr),1.);}
        if(abs(p.x-at.x)<.7*dpr&&abs(p.y-at.y)<12.*dpr||abs(p.y-at.y)<.7*dpr&&abs(p.x-at.x)<12.*dpr){return colour(ink,1.);}}
    // Alpha blending leaves the map untouched outside the markers. Keep
    // an explicit return here for the DX12 FXC fragment compiler.
    return vec4<f32>(0.);
}
