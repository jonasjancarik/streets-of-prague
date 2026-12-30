// Native-resolution temporal resolve. Geometry and HUD stay on the original pixel grid.
struct Frame {
    previous: mat4x4<f32>,
    relative: mat4x4<f32>,
    control: vec4<f32>,
};
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var history: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> frame: Frame;

@vertex fn vertex(@builtin(vertex_index) i:u32) -> @builtin(position) vec4<f32> {
    return vec4(f32(i&1u)*4.-1., f32(i>>1u)*4.-1., 0., 1.);
}

fn point(p:vec2<i32>) -> vec4<f32> {
    let uv=(vec2<f32>(p)+.5)/vec2<f32>(textureDimensions(scene));
    return vec4(uv*vec2(2.,-2.)+vec2(-1.,1.),textureLoad(depth,p,0),1.);
}
fn pos(h:vec4<f32>) -> vec3<f32> {
    let r=frame.relative*h;
    return r.xyz/max(1e-6,r.w);
}

// Five bilinear taps approximate separable Catmull-Rom. Omit the four
// small corner weights and renormalize so a flat patch keeps its brightness.
// Only colour gets negative lobes. Depth rejection uses the original sample.
fn reconstruct(pixel:vec2<f32>,inv:vec2<f32>) -> vec3<f32> {
    let base=floor(pixel-.5)+.5;
    let f=pixel-base;
    let left=-.5*f*(1.-f)*(1.-f);
    let right=-.5*f*f*(1.-f);
    let middle=1.-left-right;
    let centre=base+f*(.5+f*(2.-1.5*f))/middle;
    let x=vec3(left.x,middle.x,right.x)*middle.y;
    let y=vec2(left.y,right.y)*middle.x;
    let sum=textureSampleLevel(history,linear_sampler,centre*inv,0.).rgb*x.y
        +textureSampleLevel(history,linear_sampler,vec2(base.x-1.,centre.y)*inv,0.).rgb*x.x
        +textureSampleLevel(history,linear_sampler,vec2(base.x+2.,centre.y)*inv,0.).rgb*x.z
        +textureSampleLevel(history,linear_sampler,vec2(centre.x,base.y-1.)*inv,0.).rgb*y.x
        +textureSampleLevel(history,linear_sampler,vec2(centre.x,base.y+2.)*inv,0.).rgb*y.y;
    return sum/(x.x+x.y+x.z+y.x+y.y);
}

@fragment fn resolve(@builtin(position) xy:vec4<f32>) -> @location(0) vec4<f32> {
    let p=vec2<i32>(xy.xy);
    let size=vec2<i32>(textureDimensions(scene));
    let now=textureLoad(scene,p,0).rgb;
    let clip=point(p);
    let local=frame.relative*clip;
    let distance=1./max(1e-6,local.w);
    let here=local.xyz*distance;
    // Keep silhouettes and vertical surfaces out of history. An invalid
    // distance also prevents their colour bleeding onto freshly exposed road.
    if here.y>-.6 || here.y < -6. || distance>45. || any(p<vec2(1)) || any(p>=size-1) {
        return vec4(now,0.);
    }
    let right=pos(point(p+vec2(1,0)))-here;
    let down=pos(point(p+vec2(0,1)))-here;
    let n=cross(right,down);
    if abs(n.y)<.86*length(n) || max(length(right),length(down))>distance*.022 {
        return vec4(now,0.);
    }
    let fresh=vec4(now,distance);
    let old=frame.previous*clip;
    let uv=old.xy/max(old.w,.0001)*vec2(.5,-.5)+.5;
    let old_pixel=uv*vec2<f32>(size);
    if frame.control.x==0. || old.w<=0. || any(old_pixel<vec2(.5)) || any(old_pixel>vec2<f32>(size)-.5) {
        return fresh;
    }
    let sample=textureSampleLevel(history,linear_sampler,uv,0.);
    let mismatch=abs(sample.a-old.w*distance);
    let valid=1.-smoothstep(.007,.023,mismatch/distance);
    if valid<=0. {return fresh;}
    // Clip to the current neighbourhood before combining moving light and
    // geometry. Keep extra contrast away from moving silhouettes.
    let a=textureLoad(scene,p+vec2(1,0),0).rgb;
    let b=textureLoad(scene,p-vec2(1,0),0).rgb;
    let c=textureLoad(scene,p+vec2(0,1),0).rgb;
    let d=textureLoad(scene,p-vec2(0,1),0).rgb;
    let low=min(now,min(min(a,b),min(c,d)));
    let high=max(now,max(max(a,b),max(c,d)));
    let sharp=reconstruct(old_pixel,1./vec2<f32>(size));
    let prior=clamp(mix(sample.rgb,sharp,.8*valid),low,high);
    let luma=vec3(.2126,.7152,.0722);
    let change=abs(dot(prior-now,luma))/(.035+dot(now+prior,luma));
    let reactive=1.-smoothstep(.25,.68,change);
    let weight=valid*reactive*mix(.52,.81,smoothstep(1.7,5.,distance));
    let detail=now-(a+b+c+d)*.25;
    let filtered=mix(now,prior,weight)+detail*(weight*.072);
    return vec4(clamp(filtered,low,high),distance);
}

@fragment fn present(@builtin(position) xy:vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(scene,vec2<i32>(xy.xy),0);
}
