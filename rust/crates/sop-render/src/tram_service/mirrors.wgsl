@group(0) @binding(0) var rear: texture_2d<f32>;
struct Screen {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) settings:u32,
};
@vertex fn vertex(@builtin(vertex_index) n:u32, @location(0) pos:vec4f, @location(1) flags:u32) -> Screen {
    let v=vec2f(f32(n&1u),f32((n>>1u)&1u));
    return Screen(pos,v,flags);
}

// Four rows on the render target become four quadrants on the LCD. Clamp
// every bilinear tap to that channel to avoid bleeding through the cross.
fn sample_picture(uv:vec2f,rows:f32,row:u32)->vec3f {
    let size=vec2f(textureDimensions(rear))/vec2f(1.,rows);
    let texel=clamp(uv*size-.5,vec2f(0.),size-1.001);
    let xy=vec2i(floor(texel))+vec2i(0,i32(row)*i32(size.y));
    let f=fract(texel);
    let a=mix(textureLoad(rear,xy,0).rgb,textureLoad(rear,xy+vec2i(1,0),0).rgb,f.x);
    let b=mix(textureLoad(rear,xy+vec2i(0,1),0).rgb,textureLoad(rear,xy+vec2i(1,1),0).rgb,f.x);
    let hdr=max(mix(a,b,f.y),vec3f(0.));
    return pow(hdr/(hdr+.78),vec3f(.4545));
}

fn digit(uv:vec2f,id:u32)->f32{
    let cell=vec2i(floor(uv));
    if any(cell<vec2i(0)) || cell.x>2 || cell.y>4 {return 0.;}
    let bits=array<u32,10>(31599u,11415u,29671u,29647u,23497u,31183u,31215u,29257u,31727u,31695u);
    return f32((bits[min(9u,id)]>>u32(14-cell.y*3-cell.x))&1u);
}

fn monitor(s:Screen)->vec3f{
    let quad=(s.settings&65536u)!=0u;
    let tile=vec2u(s.uv*2.);
    let row=select(0u,tile.y*2u+tile.x,quad);
    let channel=(s.settings>>(row*4u))&15u;
    let uv=select(s.uv,fract(s.uv*2.),quad);
    let edge=min(uv,1.-uv);
    let standby=(s.settings>>17u)&7u;
    if edge.x<.003 || edge.y<.004 || (quad && row>=standby){return vec3f(.03,.04,.05);}
    let view=vec2f(select(uv.x,1.-uv.x,channel<=4u),uv.y);
    let rgb=sample_picture(view,select(1.,4.,quad),row);
    let shade=smoothstep(.002,.047,min(edge.x,edge.y))*.21+.79;
    let scan=.974+.026*sin(3.1415926*s.clip.y);
    let sheen=.027+.031*(1.-s.uv.y)+.043*smoothstep(.54,.62,s.uv.x-.43*s.uv.y);
    let out=(rgb*vec3f(.84,.9,.946)+vec3f(.025,.037,.049))*shade*scan+sheen;
    let scale=select(1.,1.62,quad);
    let text=vec2f((uv.x-.925)/scale*146.,(uv.y-.89)/scale*105.);
    let shadow=digit(text-.41,channel);
    let key=digit(text,channel);
    let programme=(s.settings>>20u)&7u;
    let lamp=vec2f((s.uv.x-.034)*140.,(s.uv.y-.041)*96.);
    let mode=digit(lamp-vec2f(5.,0.),programme);
    let led=length(lamp-vec2f(1.,2.5))<1.6;
    if led {return select(vec3f(1.,.68,.22),vec3f(.37,.99,.47),programme>0u);}
    return mix(out*(1.-.6*shadow),vec3f(1.,.965,.821),max(key,mode));
}

@fragment fn fragment(s: Screen) -> @location(0) vec4f {
    if (s.settings&65535u)!=0u {return vec4f(monitor(s),1.);}
    let size=vec2f(textureDimensions(rear));
    let q = abs(s.uv-.5)*size - size*.5 + 21.;
    let rim = length(max(q,vec2f(0.))) + min(max(q.x,q.y),0.) - 21.;
    if rim > 0. { discard; }
    let t=s.uv-.5;
    let bevel=clamp(1.-abs(rim+3.)*.28,0.,1.);
    let shine=bevel*(.12-.108*t.y);
    if rim > -7. {
        let seal=select(.058,.136+shine,rim > -5.);
        return vec4f(vec3f(seal*.94,seal,seal*1.12),1.);
    }
    let uv=.5+t*(.921+.23*dot(t,t));
    let rgb=sample_picture(vec2f(1.-uv.x,uv.y),1.,0u);
    let shadow=.66+.34*smoothstep(7.,15.,-rim);
    let heated=(s.settings&16777216u)!=0u;
    let water=select(.13,.006,heated)*smoothstep(.24,.59,length(t));
    return vec4f(mix((rgb*vec3f(.94,.99,1.)+.022)*shadow,vec3f(.67,.698,.71),water),1.);
}
