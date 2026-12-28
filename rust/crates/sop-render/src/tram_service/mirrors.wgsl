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

// Brightness of the two overhead monitors, adjusted only from F.
// The centre preview remains visible even with both monitors off.
fn monitor_controls(uv:vec2f,level:u32)->vec3f{
    let p=uv*vec2f(424.,320.);
    let base=vec3f(.013,.019,.027);
    let warm=vec3f(.931,.918,.835);
    let gold=vec3f(.982,.671,.157);
    let status=select(gold,vec3f(.367,.935,.413),level>0u);
    let a=p-vec2f(37.,297.);
    let r=length(a);
    let rays=abs(cos(4.*atan2(a.y,a.x)));
    let sun=r<6. || (r>8. && r<13. && rays>.81);
    if sun{return warm;}
    let cell=(p.x-62.)/28.;
    if cell>=0. && cell<4. && fract(cell)<.9 && abs(p.y-297.)<7. {
        return select(vec3f(.078,.102,.127),status,cell<f32(level));
    }
    let v=digit((p-vec2f(185.,287.))*.25,level);
    if v>0.{return status;}
    // Align the + and - legends with physical keys 7 and 8.
    let plus=p.x<313.5;
    let key=abs(p-vec2f(select(337.,290.,plus),297.));
    if key.x<=20. && key.y<=14. {
        let rule=key.x>=18.5 || key.y>=12.5;
        let bar=key.x<8. && key.y<1.6;
        let stem=plus && key.x<1.6 && key.y<8.;
        return select(vec3f(.008),warm,rule||bar||stem);
    }
    return base;
}

fn monitor(s:Screen)->vec3f{
    let level=(s.settings>>23u)&7u;
    let central=(s.settings&134217728u)!=0u;
    if central && (s.settings&67108864u)!=0u && s.uv.y>.86 {
        return monitor_controls(s.uv,level);
    }
    let quad=(s.settings&65536u)!=0u;
    let tile=min(vec2u(1),vec2u(s.uv*2.));
    let row=select(0u,tile.y*2u+tile.x,quad);
    let channel=(s.settings>>(row*4u))&15u;
    let uv=select(s.uv,fract(s.uv*2.),quad);
    let edge=min(uv,1.-uv);
    let standby=(s.settings>>17u)&7u;
    if edge.x<.003 || edge.y<.004 || (quad && row>=standby){return vec3f(.03,.04,.05);}
    let view=vec2f(select(uv.x,1.-uv.x,channel<=4u),uv.y);
    let rgb=sample_picture(view,select(1.,4.,quad),row);
    // Wide-angle CCTV with its own exposure. Lift shadows in the
    // vestibules without clipping sunlit platform edges or the street.
    let sensor=2.24*rgb/(1.+1.45*rgb);
    let shade=.955-.29*dot(uv-.5,uv-.5);
    let scan=.984+.016*sin(3.1415926*s.clip.y);
    let sheen=.017+.027*(1.-s.uv.y)+.034*smoothstep(.54,.62,s.uv.x-.43*s.uv.y);
    let gain=select(array<f32,5>(0.,.20,.51,1.,1.43)[min(level,4u)],1.,central);
    let out=(sensor*vec3f(1.,1.013,1.02)+vec3f(.017,.026,.034))*shade*scan*gain+sheen;
    // In AUTO4 the four small channel numbers surround the centre cross.
    let corner=select(vec2f(.918,.856),vec2f(.054,.064),tile==vec2u(1u));
    let anchor=select(vec2f(.922,.89),corner,quad);
    let text=(uv-anchor)*vec2f(152.,107.)*select(1.,.61,quad);
    let shadow=digit(text-.41,channel);
    let key=digit(text,channel);
    if quad {return mix(out*(1.-.6*shadow),vec3f(1.,.978,.864)*gain,key);}
    let programme=(s.settings>>20u)&7u;
    let lamp=vec2f((s.uv.x-.034)*140.,(s.uv.y-.041)*96.);
    let mode=digit(lamp-vec2f(5.,0.),programme);
    let led=length(lamp-vec2f(1.,2.5))<1.6;
    if led {return select(vec3f(1.,.68,.22),vec3f(.37,.99,.47),programme>0u);}
    return mix(out*(1.-.6*shadow),vec3f(1.,.965,.821)*gain,max(key,mode));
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
