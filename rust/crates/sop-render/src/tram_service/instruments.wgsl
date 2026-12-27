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
    if tag==4u && open {return green;}
    if tag==5u && blink {return red;}
    if tag==6u && emergency {return red;}
    if tag==7u {return amber;}
    return c*(.42+.45*max(n.y,0.)+.19*max(-n.x,0.));
}
