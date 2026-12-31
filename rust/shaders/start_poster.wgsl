// index.html loading illustration. Work in CSS sRGB, convert for sRGB surfaces.
override srgb_output: bool = false;
@group(0) @binding(0) var skyline: texture_2d<f32>;
@group(0) @binding(1) var faces: texture_2d<f32>;
@group(0) @binding(2) var filtered: sampler;
const paper = vec3(236.,228.,214.) / 255.;
const ink = vec3(20.,13.,12.) / 255.;
struct In {
    @location(0) rect: vec4f,
    @location(1) uv: vec4f,
    @location(2) info: vec4f,
    @location(3) mode: u32,
    @location(7) r:vec4f,
    @location(8) g:vec4f,
    @location(9) b:vec4f,
    @location(10) disc:vec4f,
    @location(11) weights:vec4f,
    @location(12) extras:vec4f,
};
struct Out {
    @builtin(position) pos: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) uv: vec4f,
    @location(2) @interpolate(flat) info: vec4f,
    @location(3) @interpolate(flat) mode: u32,
    @location(4) @interpolate(flat) r:vec4f,
    @location(5) @interpolate(flat) g:vec4f,
    @location(6) @interpolate(flat) b:vec4f,
    @location(7) @interpolate(flat) disc:vec4f,
    @location(8) @interpolate(flat) weights:vec4f,
    @location(9) @interpolate(flat) extras:vec4f,
};
@vertex fn vs_main(@builtin(vertex_index) v:u32, data:In)->Out {
    let extra = select(vec2(0.), 0.02*data.info.z/data.info.xy, data.mode==1u);
    let p = mix(-extra, vec2(1.)+extra, vec2(f32(v&1u),f32(v>>1u)));
    return Out(vec4(mix(data.rect.xy,data.rect.zw,p),0.,1.),p,data.uv,data.info,data.mode,data.r,data.g,data.b,data.disc,data.weights,data.extras);
}
fn encode(v:vec3f)->vec3f {
    return select(12.92*v,1.055*pow(v,vec3(1./2.4))-.055,v>vec3(.0031308));
}
fn output(rgb:vec3f,a:f32)->vec4f {
    let c = clamp(rgb,vec3(0.),vec3(1.));
    let linear = select(c/12.92,pow((c+.055)/1.055,vec3(2.4)),c>vec3(.04045));
    return vec4(select(c,linear,srgb_output),a);
}
// Screen-space coverage keeps the same width through the entrance animation.
fn coverage(pixels:f32)->f32 {return smoothstep(-.65,.65,pixels);}
fn face(p:vec2f, u:vec4f, size:vec2f)->vec4f {
    let edge = .06*clamp((p.y-.22)/.78,0.,1.);
    let mask=coverage((min(p.x,1.-p.x)-edge)*size.x)*coverage(min(p.y,1.-p.y)*size.y);
    if mask==0. {return vec4(0.);}
    // Same alpha-weighted footprint as portraits.wgsl. The atlas bounds
    // are already inset by half a texel. Keep all taps inside this slot.
    let uv=mix(u.xy,u.zw,p);
    let step_uv=(u.zw-u.xy)/size;
    let extent=step_uv*vec2f(textureDimensions(faces));
    if max(extent.x,extent.y)<=1. {
        let v=textureSampleLevel(faces,filtered,clamp(uv,u.xy,u.zw),0.);
        return vec4(v.rgb,v.a*mask);
    }
    var sum=vec4(0.);
    for(var k=0u;k<4u;k++){
        let delta=(vec2f(f32(k&1u),f32(k>>1u))-.5)*step_uv*.5;
        let v=textureSampleLevel(faces,filtered,clamp(uv+delta,u.xy,u.zw),0.);
        sum+=vec4(v.rgb*v.a,v.a);
    }
    return vec4(sum.rgb/max(sum.a,1e-6),sum.a*.25*mask);
}
fn sky_colour(uv:vec2f,step_uv:vec2f)->vec3f {
    let size=step_uv*vec2f(textureDimensions(skyline));
    if max(size.x,size.y)<=1. {
        return textureSampleLevel(skyline,filtered,vec2(fract(uv.x),uv.y),0.).rgb;
    }
    // Preserve the skyline's wrapping at both ends of a slow pan.
    var sum=vec3(0.);
    for(var k=0u;k<4u;k++){
        let p=uv+(vec2f(f32(k&1u),f32(k>>1u))-.5)*step_uv*.5;
        sum+=textureSampleLevel(skyline,filtered,vec2(fract(p.x),p.y),0.).rgb;
    }
    return sum*.25;
}
fn weather(c:vec3f, kind:u32, p:vec2f, y:f32, t:f32)->vec3f {
    if kind==1u { return mix(c,ink,max(.5-y,0.)); }
    if kind==4u { return mix(c,paper,clamp(min(.6*(y-.25),.18+.711111*(y-.55)),0.,.5)); }
    if kind==2u || kind==3u {
        let q = fract((p-vec2(0.,t*160./select(.45,.3,kind==3u)))/vec2(120.,160.))*vec2(120.,160.);
        let starts = array(vec2(22.,6.),vec2(84.,38.),vec2(50.,92.),vec2(104.,110.),vec2(12.,118.),vec2(68.,2.));
        for(var i=0u;i<6u;i++){
            let d=q-starts[i];
            let line=select(vec2(-5.,30.),vec2(-4.,22.),i==5u);
            let f=clamp(dot(d,line)/dot(line,line),0.,1.);
            let alpha=coverage(.75-length(d-line*f));
            if alpha>0. { return mix(c,paper,.45*alpha); }
        }
    }
    if kind==5u {
        let q=fract((p-vec2(0.,t*160./7.))/160.)*160.;
        let flakes=array(vec3(20.,24.,2.5),vec3(96.,12.,1.6),vec3(60.,70.,3.),vec3(132.,52.,2.),vec3(28.,112.,1.8),vec3(110.,124.,2.8),vec3(76.,148.,1.5));
        for(var i=0u;i<7u;i++){
            let alpha=coverage(flakes[i].z-distance(q,flakes[i].xy));
            if alpha>0. {return mix(c,paper,.8*alpha);}
        }
    }
    return c;
}
@fragment fn fs_main(i:Out)->@location(0) vec4f {
    let p=i.local;
    let size=i.info.xy;
    let t=i.info.z;
    if i.mode==1u {
        let tex=face(p,i.uv,size);
        let d=.005*t/size;
        let edge=max(max(face(p+vec2(d.x,0.),i.uv,size).a,face(p-vec2(d.x,0.),i.uv,size).a),face(p-vec2(0.,d.y),i.uv,size).a);
        let shadow=.55*face(p-.012*t/size,i.uv,size).a;
        return output(mix(mix(ink,paper,edge),encode(tex.rgb),tex.a),i.info.w*max(max(tex.a,edge),shadow));
    }
    // A camera card. info.z is how far its slanted sides lean over its height.
    if i.mode==3u {
        let lean=i.info.z;
        let x=p.x*size.x-lean*(1.-p.y);
        let side=min(x,size.x-lean-x)/length(vec2(1.,lean/size.y));
        let shown=coverage(side);
        if shown==0. {discard;}
        let uv=mix(i.uv.xy,i.uv.zw,p);
        let step_uv=(i.uv.zw-i.uv.xy)/size;
        var sum=vec3(0.);
        for(var k=0u;k<4u;k++){
            let q=uv+(vec2f(f32(k&1u),f32(k>>1u))-.5)*step_uv*.5;
            sum+=textureSampleLevel(faces,filtered,clamp(q,i.uv.xy,i.uv.zw),0.).rgb;
        }
        let picture=encode(sum*.25);
        // The other two wait in the dark, almost without colour.
        let grey=vec3(dot(picture,vec3(.213,.715,.072)));
        let waiting=mix(ink,mix(grey,picture,.35),.55);
        return output(mix(waiting,picture,i.info.w),shown);
    }
    if i.mode==2u {
        let top=.78+t-.0699268*(p.x-.5)*size.x/size.y;
        let stripe=.783-.0699268*p.x*size.x/size.y;
        let signed_y=(p.y-top)*size.y;
        let edge=coverage(signed_y+.02*size.y);
        let dash=coverage((.007-abs(p.y-stripe))*size.y)*coverage((i.info.w-p.x)*size.x);
        if max(edge,dash)==0. {discard;}
        let diameter=.009*size.y;
        let r=length(fract((p-vec2(0.,top))*size/diameter)-.5);
        let dots=coverage((.4-r)*diameter)*.22*clamp(((p.y-top)/.36-.05)/.65,0.,1.);
        let red=mix(vec3(200.,36.,29.)/255.,ink,dots);
        let colour=mix(ink,red,coverage(signed_y));
        let white=dash*(1.-edge);
        return output((colour*edge+paper*white)/max(edge+white,1e-6),edge+white);
    }
    let uv=mix(i.uv.xy,i.uv.zw,p);
    let sky=encode(sky_colour(uv,(i.uv.zw-i.uv.xy)/size));
    let base=vec4(sky,1.);
    var c=vec3(dot(i.r,base),dot(i.g,base),dot(i.b,base));
    let disc=i.disc;
    let upright=size.x<.8*size.y;
    if !upright && disc.w>0. {
        let r=disc.z*size.y*.5;
        let center=vec2((1.-disc.x)*size.x-r,disc.y*size.y+r);
        let glow=mix(min(c/(1.-paper),vec3(1.)),paper,i.extras.y);
        c=mix(c,glow,disc.w*coverage(r-distance(p*size,center)));
    }
    let clean=c;
    for(var k=0u;k<4u;k++){
        if i.weights[k]>0. { c+=i.weights[k]*(weather(clean,k+1u,p*size,p.y,t)-clean); }
    }
    if i.extras.x>0. { c+=i.extras.x*(weather(clean,5u,p*size,p.y,t)-clean); }
    c=mix(c,paper,i.extras.z*i.weights.z);
    let x=p.x+i.info.w;
    var wedge=(.46-.1*p.y-x)*size.x;
    if size.x<=1.5*size.y {wedge=(.56-.1*p.y-x)*size.x;}
    if size.y<=500. && size.x>=size.y {wedge=(.64-.08*p.y-x)*size.x;}
    if upright {wedge=(.76-.16*x-p.y)*size.y;}
    return output(mix(c,ink,.93*coverage(wedge)),1.);
}
