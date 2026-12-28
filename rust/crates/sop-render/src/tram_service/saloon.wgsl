// The stationary saloon travels with its own articulated body. The camera
// and passengers see the same seats, lighting and six moving door portals.
fn saloon_normal(uv:vec2f)->vec3f {
    let q=vec3f(uv,1.-dot(abs(uv),vec2f(1.)));
    return normalize(vec3f(q.xy+select(vec2f(-1.),vec2f(1.),q.xy<vec2f(0.))*max(0.,-q.z),q.z));
}
fn saloon_rgb(bits:u32)->vec3f {
    let a=vec3f(vec3u(bits>>16u,bits>>8u,bits)&vec3u(255u))*(1./255.);
    return a*a*(.77+.23*a);
}
fn saloon_cloth(pose:TramPose,item:u32)->vec3f {
    let shirt=saloon_rgb(pose.control);
    if item==0u {return shirt;}
    if item==1u {return select(vec3f(.031,.050,.078),vec3f(.025,.023,.024),(pose.caption&1u)!=0u);}
    if item==2u {return select(vec3f(.019,.013,.012),vec3f(.045,.054,.062),(pose.control&1u)!=0u);}
    if item==5u {return shirt*.5+select(vec3f(.026,.019,.016),vec3f(.117,.109,.099),(pose.control&8u)!=0u);}
    return saloon_rgb(pose.aft);
}
fn saloon_light(n:vec3f,lamps:bool)->vec3f {
    // Skylight from the tall side windows and the two linear ceiling strips.
    let ambient=mix(.63,.095,clamp(lamp_frame.control.y,0.,1.));
    let side=ambient*(.50+.32*abs(n.z)+.18*n.y)*vec3f(.87,.93,1.);
    let fill=select(.01,.34,lamps)*(.59+.41*n.y)*vec3f(1.,.914,.814);
    return side+fill;
}
fn saloon_passenger(i:TramOutput,v:vec3f)->vec3f {
    let n=normalize(i.local_n);
    let p=i.local;
    let item=i.settings.w;
    var c=i.c;
    if item==4u {
        // Both poses use the same head coordinates for the hairline and
        // brow. Local shading keeps the face legible at monitor resolution.
        let side=abs(p.z);
        let forehead=smoothstep(-.044,.05,p.x);
        let cut=select(.69,.60,(i.settings.z&2u)!=0u);
        let edge=mix(cut,.783,forehead)-.032*smoothstep(.052,.09,side);
        let hair=saloon_rgb(i.settings.z);
        let eye=length((vec2f(side,p.y)-vec2f(.034,.744))*vec2f(50.,110.));
        let nose=length((vec2f(side,p.y)-vec2f(0.,.726))*vec2f(66.,44.));
        let lip=length((vec2f(side,p.y)-vec2f(0.,.69))*vec2f(30.,112.));
        c*=1.+forehead*(.16*(1.-smoothstep(.45,1.2,nose))-.79*(1.-smoothstep(.4,1.3,eye))-.50*(1.-smoothstep(.27,1.,lip)));
        c=mix(c,hair,smoothstep(edge-.007,edge+.005,p.y));
    }else if item==0u {
        let zip=1.-smoothstep(.002,.006,abs(p.z));
        c=mix(c,vec3f(.024,.024,.021),zip*select(.0,.54,p.x>.015));
    }
    let lit=saloon_light(n,(i.settings.x&33554432u)!=0u);
    let rim=pow(clamp(1.-abs(dot(v,normalize(tram_turn(i.forward,n)))),0.,1.),3.);
    return (c+rim*.052*max(.15,n.y+.3))*lit;
}
fn saloon_bay(i:TramOutput,v:vec3f)->vec3f {
    let n=normalize(i.local_n);
    let lamps=i.settings.w!=0u;
    let s=saloon_light(n,lamps);
    let view=normalize(tram_turn(i.forward,n));
    let rim=pow(clamp(1.-abs(dot(v,view)),0.,1.),3.);
    let tag=u32(i.glow);
    var c=i.c;
    if tag==258u {
        // Opposite bands of window and ceiling strip follow the tube
        // normal, continuous through the elbow at the bottom of the post.
        let reflected=reflect(-v,view);
        let glint=smoothstep(.78,.97,abs(dot(reflected,i.forward)));
        let strip=smoothstep(.82,.99,reflected.y)*select(.27,1.,lamps);
        c=c*(.60+.82*rim)+.58*(glint+strip)+.081*max(0.,reflected.y);
    }else if tag==260u {
        let q=abs(i.uv-vec2f(.5,.38));
        if q.x<.427 && q.y<.313 {
            let rule=fract(i.uv.y*24.);
            let ink=select(.017,.32,rule<.23 && q.x<.32 && q.y<.21);
            c=vec3f(ink);
            if lamps && distance((i.uv-vec2f(.5,.151))*vec2f(1.,2.),vec2f(0.))<.055 {
                return cab_green;
            }
        }
        if q.x<.288 && abs(i.uv.y-.843)<.029 {c=vec3f(.041,.019,.015);}
    }else if tag==259u {
        c+=.071*rim;
    }else {
        c*=.77+.23*max(n.y,0.);
        c+=.026*rim;
    }
    return c*s;
}
fn saloon_fitting(i:TramOutput,v:vec3f)->vec4f {
    let p=i.local;
    let n=normalize(i.local_n);
    let id=u32(round(i.glow*100.));
    let lamps=(i.settings.w&2u)!=0u;
    var c=i.c;
    let s=saloon_light(n,lamps);
    if id==27u && p.y<.41 {
        // Slip-resistant floor. Soft contact bands under the seats.
        let under=smoothstep(.34,.91,abs(p.z));
        let seam=smoothstep(.483,.497,abs(fract(p.x*.62)-.5));
        c=vec3f(.255,.264,.274)*(.91-.37*under-.21*seam);
    }else if id==57u || id==34u || id==44u {
        // Red shells by the windows, pearl grey at the aisle. Eight
        // narrow pressed flutes fan out below the dark handhold.
        let window=abs(p.z)>.725;
        let h=smoothstep(.844,1.21,p.y);
        let z=(abs(p.z)-select(.51,.94,window))*(1.12-.19*h);
        let rib=cos(179.52*z);
        let flutes=(1.-smoothstep(.115,.145,abs(z)))*smoothstep(.837,.925,p.y)
            *(1.-smoothstep(1.034,1.161,p.y));
        let back=select(1.,.72,id==44u);
        let grip=smoothstep(1.189,1.215,p.y);
        let spec=pow(clamp(1.-abs(dot(v,normalize(tram_turn(i.forward,n)))),0.,1.),3.);
        let colour=select(vec3f(.596,.601,.619),vec3f(.602,.009,.017),window);
        c=mix(colour*back*(.96+flutes*(.19*rib-.13)),vec3f(.033,.034,.038),grip)
          +(.083*spec+.028*max(0.,n.y)+.022*flutes*max(0.,rib));
    }else if id==25u || id==24u || id==36u {
        c*=.81;
    }else if id==48u || id==50u {
        let gloss=1.-abs(dot(v,normalize(tram_turn(i.forward,n))));
        c=vec3f(.214,.239,.252)+.62*gloss*gloss;
    }else if id==120u {
        return vec4f(select(vec3f(.13,.129,.114),vec3f(1.17,1.09,.94),lamps),1.);
    }else if id!=43u {return vec4f(0.);}
    return vec4f(c*s,1.);
}
