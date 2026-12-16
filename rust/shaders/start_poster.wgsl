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
};
struct Out {
    @builtin(position) pos: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) uv: vec4f,
    @location(2) @interpolate(flat) info: vec4f,
    @location(3) @interpolate(flat) mode: u32,
};
@vertex fn vs_main(@builtin(vertex_index) v:u32, data:In)->Out {
    let extra = select(vec2(0.), 0.02*data.info.z/data.info.xy, data.mode==1u);
    let p = mix(-extra, vec2(1.)+extra, vec2(f32(v&1u),f32(v>>1u)));
    return Out(vec4(mix(data.rect.xy,data.rect.zw,p),0.,1.),p,data.uv,data.info,data.mode);
}
fn encode(v:vec3f)->vec3f {
    return select(12.92*v,1.055*pow(v,vec3(1./2.4))-.055,v>vec3(.0031308));
}
fn output(rgb:vec3f,a:f32)->vec4f {
    let c = clamp(rgb,vec3(0.),vec3(1.));
    let linear = select(c/12.92,pow((c+.055)/1.055,vec3(2.4)),c>vec3(.04045));
    return vec4(select(c,linear,srgb_output),a);
}
fn sat(c:vec3f,s:f32)->vec3f { return mix(vec3(dot(c,vec3(.213,.715,.072))),c,s); }
fn hue(c:vec3f,deg:f32)->vec3f {
    let a = radians(deg);
    let y = vec3(dot(c,vec3(.213,.715,.072)));
    return y + cos(a)*(c-y) + sin(a)*vec3(dot(c,vec3(-.213,-.715,.928)),dot(c,vec3(.143,.14,-.283)),dot(c,vec3(-.787,.715,.072)));
}
fn sepia(c:vec3f,t:f32)->vec3f {
    return mix(c,vec3(dot(c,vec3(.393,.769,.189)),dot(c,vec3(.349,.686,.168)),dot(c,vec3(.272,.534,.131))),t);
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
        return output(mix(mix(ink,paper,edge),encode(tex.rgb),tex.a),max(max(tex.a,edge),shadow));
    }
    if i.mode==2u {
        let top=.78-.0699268*(p.x-.5)*size.x/size.y;
        let stripe=.783-.0699268*p.x*size.x/size.y;
        if p.y>top {
            let r=length(fract((p-vec2(0.,top))*size/(.009*size.y))-.5);
            let dots=(1.-smoothstep(.38,.42,r))*.22*clamp(((p.y-top)/.36-.05)/.65,0.,1.);
            return output(mix(vec3(200.,36.,29.)/255.,ink,dots),1.);
        }
        if p.y>top-.02 { return output(ink,1.); }
        if abs(p.y-stripe)<.007 {return output(paper,1.);}
        discard;
    }
    let light=i.mode%4u;
    let season=(i.mode/4u)%4u;
    let kind=i.mode/16u-1u;
    let uv=mix(i.uv.xy,i.uv.zw,p);
    var c=encode(textureSampleLevel(skyline,filtered,vec2(fract(uv.x),uv.y),0.).rgb);
    if light==0u {c=sat(hue(c,16.),.85)*1.3;}
    if light==1u {c=sat(sepia(c,.45),.7)*1.55;}
    if light==3u {c=hue(c*.45,-10.);}
    if kind==1u {c=sat(c,.45)*.85;}
    if kind==2u {c=sat(c,.5)*.75;}
    if kind==3u {c=sat(c,.45)*.6;}
    if kind==4u {c=(sat(c,.4)*.7+.15)*1.15;}
    if kind==5u {c=(sat(c,.3)*.85+.075)*1.2;}
    if season==0u {c=sat(hue(c,12.),.85)*1.08;}
    if season==2u {c=sat(sepia(c,.3),.85);}
    if season==3u {c=sat(c,.3)*.85;}
    let upright=size.x<.8*size.y;
    if !upright && (kind==0u || kind==4u) {
        let disc=array(vec3(.30,.07,.15),vec3(.16,.03,.12),vec3(.09,.05,.19),vec3(.12,.06,.09))[light];
        let r=disc.z*size.y*.5;
        let center=vec2((1.-disc.x)*size.x-r,disc.y*size.y+r);
        if distance(p*size,center)<r {
            let normal=light==0u || light==3u;
            c=mix(c,select(min(c/(1.-paper),vec3(1.)),paper,normal),select(select(1.,.92,normal),.45,kind==4u));
        }
    }
    c=weather(c,kind,p*size,p.y,t);
    var wedge=p.x<.46-.1*p.y;
    if size.x<=1.5*size.y {wedge=p.x<.56-.1*p.y;}
    if size.y<=500. && size.x>=size.y {wedge=p.x<.64-.08*p.y;}
    if upright {wedge=p.y<.76-.16*p.x;}
    return output(select(c,mix(c,ink,.93),wedge),1.);
}
