// Early Prague 15T display. All segments live on the actual recessed panel.
// Top, upper-right, lower-right, bottom, lower-left, upper-left, centre.
fn cab_digit(p:vec2f, n:u32) -> bool {
    if any(p<vec2f(0.)) || any(p>vec2f(1.)){return false;}
    let bits=array<u32,10>(63u,6u,91u,79u,102u,109u,125u,7u,127u,111u)[n%10u];
    let x=abs(p.x-.5);
    let y=abs(p.y-.5);
    let mid=select(64u,select(8u,1u,p.y<.5),y>.25);
    let side=select(select(16u,32u,p.y<.5),select(4u,2u,p.y<.5),p.x>.5);
    return (x<.36 && (y<.05 || y>.4) && (bits&mid)!=0u) ||
        (x>.407 && y>.055 && y<.432 && (bits&side)!=0u);
}
fn cab_pair(p:vec2f,n:u32)->bool{
    return cab_digit(p,n/10u) || cab_digit(p-vec2f(1.24,0.),n);
}
fn cab_colour(p:vec2f,c:vec3f,n:vec3f,info:vec3f,flags:u32,tag:u32)->vec3f{
    let green=vec3f(.09,1.0,.38);
    let amber=vec3f(1.,.51,.028);
    let cyan=vec3f(.27,.78,1.);
    let red=vec3f(1.,.04,.015);
    let white=vec3f(.85,.95,1.);
    let open=(flags&1u)!=0u;
    let warn=(flags&2u)!=0u;
    let emergency=(flags&4u)!=0u;
    let slip=(flags&8u)!=0u;
    let held=(flags&16u)!=0u;
    let duty=(flags&32u)!=0u;
    let locked=(flags&64u)!=0u;
    let blink=warn && fract(info.z*2.)<.5;
    let back=vec3f(.004,.012,.021);
    if tag==1u {
        // Dial, digital speed, traction demand and low speed / track brakes.
        let q=(p-vec2f(.41,.448))*vec2f(1.66,1.);
        let r=length(q);
        let a=abs(atan2(q.x,-q.y));
        if cab_pair((q+vec2f(.135,.095))/vec2f(.121,.185),u32(round(info.x))) {return white;}
        if abs(r-.357)<.011 {return select(cyan*.62,red,info.x<.05);}
        if a<2.23 && r<.327 && r>.282 && abs(fract(a/.27+.5)-.5)<.065 {return white;}
        if abs(p.x-.815)<.093 && abs(p.y-.444)<.282 {
            let b=fract((p.x-.722)*21.5);
            if abs(p.y-.444)<.007 {return white;}
            if b<.68 {
                let t=(.444-p.y)*3.65;
                if t*info.y>0. && abs(t)<abs(info.y) {return select(green,amber,slip);}
                return vec3f(.018,.064,.046);
            }
        }
        if p.x>.72 && p.x<.91 && p.y>.752 && p.y<.802 {
            return select(select(back,red,held),select(back,red,emergency),p.x>.82);
        }
        if p.x>.09 && p.x<.91 && p.y>.872 && p.y<.956 && fract((p.x-.09)*7.317)<.83 {
            let door=u32((p.x-.09)*7.317);
            if (flags & (128u << door))!=0u {return red;}
            return select(select(green*.68,amber,open||locked),red,blink);
        }
        return back;
    }
    if tag==2u {
        let t=u32(info.z);
        let pos=(p-vec2f(.092,.091))/vec2f(.163,.221);
        if cab_pair(pos,t/3600u)||cab_pair(pos-vec2f(2.78,0.),(t/60u)%60u) {return amber;}
        if abs(pos.x-2.5)<.058 && abs(abs(pos.y-.5)-.23)<.048 {return amber;}
        if abs(p.y-.39)<.008 {return amber*.44;}
        if cab_digit((p-vec2f(.108,.48))/vec2f(.254,.408),9u) {return amber;}
        if p.x>.5 && p.x<.88 && abs(p.y-.584)<.044 {return select(amber,green,duty);}
        if p.x>.5 && p.x<.88 && abs(p.y-.775)<.044 {return select(green,red,locked);}
        return vec3f(.016,.012,.007);
    }
    if tag==3u {return white*.35;}
    if (tag==14u||tag==24u) && open {return green;}
    if (tag==16u||tag==26u) && blink {return red;}
    if tag==17u && emergency {return red;}
    if tag==7u {return amber;}
    if tag==24u {return vec3f(.025,.47,.19);}
    if tag==26u {return vec3f(.79,.018,.012);}
    return c;
}

// Printed symbols on the raised faces. Work in the same UVs as the display.
fn key_mark(uv:vec2f,id:u32)->bool{
    let q=uv-.5;
    let a=abs(q);
    let r=length(q);
    if id<=21u {return (a.x<.27 && a.y<.055)||(id==21u && a.y<.27 && a.x<.055);}
    if id==22u {
        return (a.x<.26 && q.y>.14 && q.y<.22) ||
            (abs(r-.21)<.05 && q.y<.12) || (abs(a.x-.21)<.05 && a.y<.14) ||
            (r<.065 && q.y>=0.) || (a.x<.052 && a.y>.22 && a.y<.34);
    }
    if id==23u {
        return (abs(r-.26)<.045 && !(q.y < -.12 && a.x<.125)) || (a.x<.05 && q.y<0. && q.y>-.36);
    }
    if id==25u {return abs(a.x-a.y)<.058 && a.x<.26 && a.y<.26;}
    let arrow=select(.13+a.y,.34-a.y,id==24u);
    return (abs(a.x-arrow)<.052 && a.y<.21) || (a.y<.043 && a.x<.32 && a.x>.06);
}
fn cab_finish(uv:vec2f,p:vec3f,n:vec3f,v:vec3f,base:vec3f,flags:u32,tag:u32)->vec3f{
    let gain=.40+.20*f32((flags>>13u)&7u);
    let edge=pow(1.-clamp(dot(n,v),0.,1.),4.);
    let sky=vec3f(.64,.77,.94);
    let sun=normalize(light.sun.xyz);
    let lit=clamp(light.radiance.y*.45,0.,1.);
    let h=normalize(v+sun);
    if tag==1u || tag==2u {
        let sheen=.004+.018*pow(1.-uv.y,3.)+.08*edge;
        return base*gain+sky*sheen*(.3+.7*lit)+vec3f(.14*pow(max(dot(n,h),0.),90.)*lit);
    }
    if tag>=20u {
        let ink=select(vec3f(.89,.92,.91),vec3f(.009,.014,.017),tag==22u||tag==24u||tag==25u);
        if key_mark(uv,tag){return ink;}
        // Match the cap under the printed legend.
        return cab_plastic(p,n,h,edge,lit,select(select(select(select(vec3f(.129,.157,.177),
            vec3f(1.,.54,.026),tag==22u),base,tag==24u),vec3f(.75,.79,.77),tag==25u),base,tag==26u),flags,tag-10u);
    }
    if tag==3u||tag==7u {return base*gain;}
    return cab_plastic(p,n,h,edge,lit,base,flags,tag);
}
fn cab_plastic(p:vec3f,n:vec3f,h:vec3f,edge:f32,lit:f32,base:vec3f,flags:u32,tag:u32)->vec3f{
    let key=tag>=10u;
    let enamel=key||base.r>.52||base.g>.36;
    let rubber=max(base.r,max(base.g,base.b))<.035;
    let grain=tram_noise(vec2f(p.z+p.x*.61,p.y+p.x*.84)*520.)-.5;
    let rough=select(select(.19,.08,enamel),.26,rubber);
    let bounce=.31+.23*max(n.y,0.)+.10*max(n.z,0.);
    let day=.36+.64*lit;
    let shade=smoothstep(-.49,-.18,p.y);
    let spec=pow(max(dot(n,h),0.),1./(rough*rough));
    let gloss=select(select(.08,.27,enamel),.021,rubber);
    let colour=base*(bounce+shade*.22+rough*grain+lit*.31*max(dot(n,light.sun.xyz),0.))*day;
    let reflection=vec3f(.76,.84,1.)*gloss*(spec*lit+.35*edge+.09*shade);
    let on=(tag==14u&&(flags&1u)!=0u)||(tag==16u&&(flags&2u)!=0u)||
        (tag==17u&&(flags&65536u)!=0u)||(key&&((flags>>17u)&15u)==tag-9u);
    return colour+reflection+select(vec3f(0.),base*.57,on);
}
