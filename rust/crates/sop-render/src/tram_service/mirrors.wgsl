@group(0) @binding(0) var rear: texture_2d<f32>;
struct Screen {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) settings:u32,
    @location(2) @interpolate(flat) eye:vec4f,
    @location(3) @interpolate(flat) span:vec2f,
    @location(4) aperture:vec3f,
};
@vertex fn vertex(@builtin(vertex_index) n:u32, @location(0) pos:vec4f, @location(1) flags:u32,
                  @location(2) eye:vec4f, @location(3) span:vec2f,
                  @location(4) aperture:vec3f) -> Screen {
    let v=vec2f(f32(n&1u),f32((n>>1u)&1u));
    return Screen(pos,v,flags,eye,span,aperture);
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
    let split=(s.settings&(1u<<28u))!=0u;
    let rgb=sample_picture(view,select(select(1.,4.,quad),2.,split),select(row,1u,split));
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

// A field attached to the mirror, distinct from drops on the windscreen.
// Six bits of water, one side bit and nine bits of 32 Hz phase. Each
// droplet's lifetime divides the 16 s cycle. A new reflection does not
// reset the water pattern when switching between a mirror and its inset.
fn mirror_drop(p:vec2f,water:f32,phase:f32,pixel:f32)->vec4f {
    var seed=fract(floor(p).xyx*vec3f(.1031,.1030,.0973));
    seed+=dot(seed,seed.yzx+33.33);
    let dice=fract((seed.xxy+seed.yzz)*seed.zyx);
    let life=fract(dice.z+phase*(2.+floor(3.*dice.y)));
    let run=smoothstep(.35,1.,life)*(.06+.31*dice.x);
    let radius=(.078+.111*dice.z)*(.61+.39*water);
    // Keep the entire stretched meniscus in its 10 mm cell, including
    // the end of the run. Old rows could cut it off on a straight line.
    let base=vec2f(.25+.49*dice.x,.24+.11*dice.y);
    let q=(fract(p)-base-vec2f(.018*run,run))*vec2f(1.,1.-.41*run);
    let d=length(q)/radius;
    let a=clamp(.055*pixel/radius,.18,.84);
    let beading=smoothstep(0.,.26,life)*(1.-smoothstep(.76,1.,life))
        *smoothstep(dice.x-.12,dice.x+.03,water)*smoothstep(0.,.16,water);
    let wet=(1.-smoothstep(1.-a,1.+a,d))*beading;
    let lip=(1.-smoothstep(.07,.31+.4*a,abs(d-.78)))*wet;
    let glare=(1.-smoothstep(.03,.41+.3*a,length(q/radius-vec2f(-.21,-.5))))*wet;
    return vec4f(q*wet,.36*lip,.42*glare+(.10+.068*q.y/radius)*lip);
}

// Kovoplast 2318. Trace from the current eye through the stationary
// surround to the near intersection with the motorised 1.9 m sphere.
// The sphere centre is behind the tangent origin in the glass frame.
fn silver_point(s:Screen)->vec3f {
    let dz=vec3f(0.,0.,1.9);
    let rel=s.eye.xyz+dz;
    let dir=normalize(s.aperture-s.eye.xyz);
    let closest=-dot(rel,dir);
    let h2=1.9*1.9-dot(rel,rel)+closest*closest;
    if h2<=0. {return vec3f(1.);}
    return s.eye.xyz+dir*(closest-sqrt(h2));
}
fn silver_ray(s:Screen,point:vec3f)->vec2f {
    let eye=s.eye.xyz;
    let normal=(point+vec3f(0.,0.,1.9))/1.9;
    let ray=reflect(point-eye,normal);
    let axis=normalize(vec3f(-eye.xy,eye.z));
    let up=vec3f(0.,sqrt(1.-s.eye.w*s.eye.w),s.eye.w);
    let right=normalize(cross(axis,up));
    let vertical=cross(right,axis);
    let tangent=vec2f(dot(ray,right),-dot(ray,vertical))/dot(ray,axis);
    return .5+.5*tangent/s.span;
}

@fragment fn fragment(s: Screen) -> @location(0) vec4f {
    let size=vec2f(181.,366.);
    let pixel=clamp(max(length(dpdx(s.uv*size)),length(dpdy(s.uv*size))),.3,2.4);
    if (s.settings&255u)!=0u {return vec4f(monitor(s),1.);}
    // Millimetres on the physical glass, independent of the camera
    // resolution. The visible corner arc also defines the pointer target.
    let q = abs(s.uv-.5)*size - size*.5 + 19.;
    let rim = length(max(q,vec2f(0.))) + min(max(q.x,q.y),0.) - 19.;
    if rim > 0. { discard; }
    let t=s.uv-.5;
    let inward=-rim;
    let radial = normalize(max(q,vec2f(.002)))*sign(t);
    let arc=.5-.39*radial.y-.15*radial.x;
    let crown=1.-smoothstep(.24,1.81+pixel*.27,abs(inward-2.18));
    let thread=1.-smoothstep(.07,.34+pixel*.5,abs(inward-4.81));
    let seal=vec3f(.079,.088,.096)+vec3f(.032,.036,.038)*(1.-s.uv.y)
        +vec3f(.14,.155,.17)*(crown*arc+.41*thread)
        -vec3f(.043)*smoothstep(3.,4.7,inward);
    if inward < 6.-pixel { return vec4f(seal,1.); }
    // The projected edge of the glass can recede behind the lip at
    // extreme trim. Darken the reveal, never stretch the last texel.
    let point=silver_point(s);
    let edge=abs(point.xy)*1000.-size*.5+19.;
    let margin=19.-length(max(edge,vec2f(0.)))-min(max(edge.x,edge.y),0.);
    if margin < -pixel {return vec4f(seal*.58,1.);}
    let uv=silver_ray(s,point);
    let water=f32((s.settings>>16u)&63u)/63.;
    var drop=vec4f(0.);
    if water>0. {
        let phase=f32(s.settings>>23u)/512.;
        let shift=f32((s.settings>>22u)&1u)*52.;
        let glass_uv=.5+point.xy*vec2f(1000.,-1000.)/size;
        drop=mirror_drop(glass_uv*vec2f(18.,36.)+shift,water,phase,pixel);
    }
    let warped=uv+drop.xy*vec2f(-.078,.044);
    let rows=select(1.,2.,(s.settings&256u)!=0u);
    let rgb=sample_picture(warped,rows,0u);
    let shadow=.56+.44*smoothstep(6.,13.,inward);
    let silver=(rgb*vec3f(.94,.99,1.)+.022)*shadow;
    let sheen=(.11+.87*rgb.g)*vec3f(.851,.92,1.);
    let film=water*(.042+.23*smoothstep(.23,.59,length(t)));
    let reflected=mix(silver,vec3f(.19,.235,.252)+.66*sheen,film);
    let lip=1.-smoothstep(.08,.38+pixel*.4,abs(inward-6.64));
    let image=reflected*(1.-drop.z)+sheen*(drop.w+.44*arc*lip);
    let insert=mix(seal*.58,image,smoothstep(-.6*pixel,.6*pixel,margin));
    return vec4f(mix(seal,insert,smoothstep(6.-.6*pixel,6.+.6*pixel,inward)),1.);
}
