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
fn face(p:vec2f, u:vec4f)->vec4f {
    let edge = .06*clamp((p.y-.22)/.78,0.,1.);
    if p.x<edge || p.x>1.-edge || p.y<0. || p.y>1. { return vec4(0.); }
    return textureSampleLevel(faces,filtered,mix(u.xy,u.zw,p),0.);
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
            if length(d-line*f)<.75 { return mix(c,paper,.45); }
        }
    }
    if kind==5u {
        let q=fract((p-vec2(0.,t*160./7.))/160.)*160.;
        let flakes=array(vec3(20.,24.,2.5),vec3(96.,12.,1.6),vec3(60.,70.,3.),vec3(132.,52.,2.),vec3(28.,112.,1.8),vec3(110.,124.,2.8),vec3(76.,148.,1.5));
        for(var i=0u;i<7u;i++){ if distance(q,flakes[i].xy)<flakes[i].z {return mix(c,paper,.8);} }
    }
    return c;
}
@fragment fn fs_main(i:Out)->@location(0) vec4f {
    let p=i.local;
    let size=i.info.xy;
    let t=i.info.z;
    if i.mode==1u {
        let tex=face(p,i.uv);
        let d=.005*t/size;
        let edge=max(max(face(p+vec2(d.x,0.),i.uv).a,face(p-vec2(d.x,0.),i.uv).a),face(p-vec2(0.,d.y),i.uv).a);
        let shadow=.55*face(p-.012*t/size,i.uv).a;
        return output(mix(mix(ink,paper,edge),encode(tex.rgb),tex.a),i.info.w*max(max(tex.a,edge),shadow));
    }
    if i.mode==2u {
        let top=.78+t-.0699268*(p.x-.5)*size.x/size.y;
        let stripe=.783-.0699268*p.x*size.x/size.y;
        if p.y>top {
            let r=length(fract((p-vec2(0.,top))*size/(.009*size.y))-.5);
            let dots=(1.-smoothstep(.38,.42,r))*.22*clamp(((p.y-top)/.36-.05)/.65,0.,1.);
            return output(mix(vec3(200.,36.,29.)/255.,ink,dots),1.);
        }
        if p.y>top-.02 { return output(ink,1.); }
        if p.x<i.info.w && abs(p.y-stripe)<.007 {return output(paper,1.);}
        discard;
    }
    let uv=mix(i.uv.xy,i.uv.zw,p);
    let sky=encode(textureSampleLevel(skyline,filtered,vec2(fract(uv.x),uv.y),0.).rgb);
    let base=vec4(sky,1.);
    var c=vec3(dot(i.r,base),dot(i.g,base),dot(i.b,base));
    let disc=i.disc;
    let upright=size.x<.8*size.y;
    if !upright && disc.w>0. {
        let r=disc.z*size.y*.5;
        let center=vec2((1.-disc.x)*size.x-r,disc.y*size.y+r);
        if distance(p*size,center)<r {
            let glow=mix(min(c/(1.-paper),vec3(1.)),paper,i.extras.y);
            c=mix(c,glow,disc.w);
        }
    }
    let clean=c;
    for(var k=0u;k<4u;k++){
        if i.weights[k]>0. { c+=i.weights[k]*(weather(clean,k+1u,p*size,p.y,t)-clean); }
    }
    if i.extras.x>0. { c+=i.extras.x*(weather(clean,5u,p*size,p.y,t)-clean); }
    c=mix(c,paper,i.extras.z*i.weights.z);
    let x=p.x+i.info.w;
    var wedge=x<.46-.1*p.y;
    if size.x<=1.5*size.y {wedge=x<.56-.1*p.y;}
    if size.y<=500. && size.x>=size.y {wedge=x<.64-.08*p.y;}
    if upright {wedge=p.y<.76-.16*x;}
    return output(select(c,mix(c,ink,.93),wedge),1.);
}
