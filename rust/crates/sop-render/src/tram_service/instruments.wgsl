// Early Prague 15T display. All segments live on the actual recessed panel.
// Top, upper-right, lower-right, bottom, lower-left, upper-left, centre.
fn cab_digit(p:vec2f, n:u32) -> bool {
    if any(p<vec2f(0.)) || any(p>vec2f(1.)){return false;}
    let bits=array<u32,10>(63u,6u,91u,79u,102u,109u,125u,7u,127u,111u)[n%10u];
    let x=abs(p.x-.5);
    let y=abs(p.y-.5);
    let mid=select(64u,select(8u,1u,p.y<.5),y>.25);
    let side=select(select(16u,32u,p.y<.5),select(4u,2u,p.y<.5),p.x>.5);
    return (x<.36 && (y<.074 || y>.38) && (bits&mid)!=0u) ||
        (x>.364 && y>.055 && y<.432 && (bits&side)!=0u);
}
fn cab_pair(p:vec2f,n:u32)->bool{
    return cab_digit(p,n/10u) || cab_digit(p-vec2f(1.24,0.),n);
}
fn cab_colour(p:vec2f,c:vec3f,n:vec3f,info:vec3f,flags:u32,tag:u32)->vec3f{
    let blink=(flags&2u)!=0u && fract(info.z*2.)<.5;
    let settings=u32(n.x);
    if tag==1u || tag==2u {
        let level=select(.40+.20*f32((flags>>13u)&7u),.35+.75*clamp(light.radiance.y*.45,0.,1.),(settings&256u)!=0u);
        return level*cab_lcd(p,info,flags,settings,tag);
    }
    return cab_switch(p,c,flags,settings,tag,blink);
}
fn cab_lcd(p:vec2f,info:vec3f,flags:u32,settings:u32,tag:u32)->vec3f{
    let green=vec3f(.09,1.0,.38);
    let amber=vec3f(1.,.51,.028);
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

    let limit=settings&127u;
    let night=(flags&4194304u)!=0u;
    let test=(flags&8388608u)!=0u;
    let ink=select(vec3f(.009,.014,.026),white,night);
    let paper=select(vec3f(.47,.55,.69),back,night);
    let t=u32(info.z);
    if tag==1u {
        // Skoda display: motor currents, dial, six portals and soft-key strip.
        let q=(p-vec2f(.502,.405))*vec2f(1.50,1.);
        let r=length(q);
        let a=atan2(q.x,-q.y);
        let km=u32(round(info.x));
        if p.y<.103 {
            let time=(p-vec2f(.36,.019))/vec2f(.036,.065);
            if cab_pair(time,t/3600u)||cab_pair(time-vec2f(2.8,0.),t/60u%60u)||cab_pair(time-vec2f(5.6,0.),t%60u){return ink;}
            if min(abs(time.x-2.5),abs(time.x-5.3))<.09 && abs(abs(time.y-.5)-.24)<.1{return ink;}
        }
        if r<.116 {
            if cab_pair((q+vec2f(.081,.055))/vec2f(.071,.11),km){return vec3f(.003);}
            if r>.095 && (info.x<.05 || held){return red;}
            return vec3f(.035,.48,.128);
        }
        if abs(a)<2.33 {
            if abs(r-.286)<.004 {return ink;}
            let step=round(a/.29);
            if r<.285 && r>select(.26,.236,i32(abs(step))%2==0) && abs(a-step*.29)<.019 {return ink;}
            let major=round(a/.58);
            let xy=q-vec2f(sin(major*.58),-cos(major*.58))*.205;
            if cab_pair((xy+vec2f(.032,.023))/vec2f(.029,.046),u32(major+4.)*10u){return ink;}
            if limit>0u && abs(a-(f32(limit)-40.)*.058)<.053 && r>.241 && r<.299{return red;}
            if abs(a-(info.x-40.)*.058)<.027 && r<.282{return ink;}
        }
        if p.x<.209 && p.x>.035 {
            let b=fract((p.x-.035)*23.);
            if abs(p.y-.376)<.005 {return ink;}
            let bar=(.376-p.y)*4.;
            if b<.7 && abs(bar)<1. {
                if bar*info.y>0. && abs(bar)<abs(info.y){return select(vec3f(.024,.32,.067),amber,slip);}
                return mix(paper,ink,.12);
            }
            if p.y>.697 && p.y<.818 && b<.64 {return select(ink,red,held);}
        }
        let car=abs(p.x-.886);
        if p.y>.063 && p.y<.844 && car<.076 {
            if car>.069 || abs(fract((p.y-.063)*3.84)-.5)>.457 {return ink;}
            let door=u32((p.y-.063)*7.68);
            if p.x>.929 && abs(fract((p.y-.063)*7.68)-.5)<.29 {
                let mask=(settings>>9u)&63u;
                let enabled=mask==0u || (mask&(1u<<door))!=0u;
                if (flags&(128u<<door))!=0u {return amber;}
                return select(vec3f(.008,.26,.048),select(red,amber,blink),locked&&enabled);
            }
            return mix(paper,ink,.18);
        }
        if p.y>.87 {
            let cell=p.x*8.;
            let k=array<u32,8>(10u,15u,20u,30u,40u,50u,5u,5u)[min(7u,u32(cell))];
            if abs(fract(cell)-.5)>.473 || abs(p.y-.935)>.059 {return ink;}
            if cab_pair((vec2f(fract(cell),p.y)-vec2f(.18,.904))/vec2f(.29,.064),k){return ink;}
            if k==limit{return amber;}
        }
        if abs(q.x)<.24 && abs(p.y-.758)<.057 {
            if emergency {return red;}
            if limit>0u && cab_pair((q-vec2f(-.041,.31))/vec2f(.038,.075),limit){return ink;}
            return mix(paper,ink,.12);
        }
        return paper;
    }
    if tag==2u {
        let pos=(p-vec2f(.35,.114))/vec2f(.10,.19);
        if cab_pair(pos,t/3600u)||cab_pair(pos-vec2f(2.78,0.),(t/60u)%60u) {return ink;}
        if abs(pos.x-2.5)<.058 && abs(abs(pos.y-.5)-.23)<.048 {return ink;}
        if abs(p.y-.39)<.008 {return ink;}
        if cab_digit((p-vec2f(.07,.1))/vec2f(.17,.21),9u) {return ink;}
        if p.x>.08 && p.x<.9 && abs(p.y-.584)<.044 {return select(amber,green,duty);}
        if p.x>.08 && p.x<.9 && abs(p.y-.775)<.044 {return select(green,red,locked);}
        return paper;
    }
    return paper;
}
fn cab_switch(p:vec2f,c:vec3f,flags:u32,settings:u32,tag:u32,blink:bool)->vec3f{
    let green=vec3f(.09,1.0,.38);
    let amber=vec3f(1.,.51,.028);
    let red=vec3f(1.,.04,.015);
    let white=vec3f(.85,.95,1.);
    let open=(flags&1u)!=0u;
    let emergency=(flags&4u)!=0u;
    let held=(flags&16u)!=0u;
    let locked=(flags&64u)!=0u;
    let test=(flags&8388608u)!=0u;
    if tag==3u{return white*.72;}
    if tag>=60u && tag<80u {
        let on=test||(tag==71u&&locked)||(tag==72u&&held)||(tag==73u&&emergency)||tag==68u;
        return c*select(.26,2.4,on);
    }
    if tag>=110u {
        let id=tag-110u;
        let v=p-.5;
        let d=abs(v);
        let r=length(v);
        let border=max(d.x,d.y);
        let cap=id>=4u && id<=8u;
        let mark=vec3f(.005);
        let ring=abs(r-.41)<.041;
        if cap {
            if r>.52 {return vec3f(.036);}
            let lens=1.09-.76*r+.40*smoothstep(.22,.41,-v.y);
            if id==7u {return select(red,white,ring || (d.x<.19&&d.y<.051));}
            let arrow=select(.13+d.y,.34-d.y,id==4u||id==5u);
            let shape=abs(d.x-arrow)<.058 && d.y<.22 && (id!=5u || v.x>0.);
            let icon=select(shape,abs(d.x-d.y)<.064&&d.x<.27,id==6u);
            let colour=select(select(green,red,id==6u),amber,id==8u);
            let on=test||(open&&id==4u)||(blink&&id==6u)||(id==8u&&((settings>>9u)&63u)!=0u);
            return select(colour*lens*select(.42,1.3,on),mark,ring||icon||d.x<.024);
        }
        let pressed=((flags>>17u)&31u)==id+1u;
        let on=pressed||test||(id==9u && (settings&32768u)!=0u)||(id==12u && (settings&256u)!=0u)
            ||(id==14u+(settings>>7u&1u));
        var symbol=false;
        if id==0u || id==1u || id==26u || id==27u {
            symbol=(d.y<.062&&d.x<.26)||((id==1u||id==26u)&&d.x<.062&&d.y<.26);
        } else if id==3u {symbol=abs(r-.24)<.07 && v.x<.14;}
        else if id==14u {symbol=(abs(v.x+.13)<.06&&d.y<.25)||(abs(v.y-.22)<.055&&d.x<.2);}
        else if id==15u {symbol=(abs(v.x+.13)<.06&&d.y<.25)||(abs(length(v-vec2f(0.,-.1))-.14)<.06);}
        else if (id>=16u && id<=19u)||id==51u||id==52u {
            let axis=select(v,v.yx,id==18u||id==19u);
            symbol=abs(axis.y*select(1.,-1.,id==17u||id==19u||id==52u)+.21-abs(axis.x))<.075 && abs(axis.x)<.28;
        } else if id>=20u && id<=27u {
            symbol=cab_digit((p-vec2f(.30,.19))/vec2f(.4,.62),id-19u);
        } else if id>=68u {symbol=cab_digit((p-vec2f(.3,.19))/vec2f(.4,.62),id-59u);}
        else if id==10u {symbol=r<.26&&v.x<0.;}
        else if id==2u {
            symbol=(abs(r-.20)<.052&&v.y<.05)||(d.x<.28&&abs(v.y-.10)<.055)||length(v-vec2f(0.,.23))<.07;
        } else if id==11u||id==13u {
            symbol=r<.114 || (r>.17 && r<.32 && (min(d.x,d.y)<.045 || abs(d.x-d.y)<.055));
        } else if id==12u||id==9u {
            symbol=(abs(d.x-(v.y+.26)*.46)<.052&&d.y<.27)||(d.x<.17&&abs(v.y-.08)<.04);
        } else if id==41u {
            symbol=(d.x<.15 && d.y<.12+v.x*.7)||(abs(r-.31)<.05&&v.x>.13);
        } else if id==42u||id==43u {
            symbol=d.x<.068&&(abs(v.y-.08)<.17||abs(v.y+.21)<.05);
        } else if id==44u||id==45u {
            symbol=abs(d.x-.16)<.045&&d.y<.19||d.y<.06&&d.x<.12;
        } else if id==48u||id==53u {
            symbol=(abs(v.x+.16)<.05&&d.y<.27)||(d.x<.20&&(d.y<.04||abs(v.y+.23)<.04||(id==53u&&abs(v.y-.23)<.04)));
        } else {symbol=r<.10;}
        if id==2u {return select(amber,mark,symbol||ring);}
        let key=select(vec3f(.022,.028,.034),green*.56,on);
        return select(key,white*.83,symbol||border>.415);
    }
    return c;
}
fn cab_finish(uv:vec2f,p:vec3f,n:vec3f,v:vec3f,base:vec3f,flags:u32,tag:u32)->vec3f{
    let edge=pow(1.-clamp(dot(n,v),0.,1.),4.);
    let sky=vec3f(.64,.77,.94);
    let lit=clamp(light.radiance.y*.45,0.,1.);
    let h=normalize(v+normalize(light.sun.xyz));
    if tag==1u || tag==2u {

        let frame=smoothstep(0.,.028,min(min(uv.x,1.-uv.x),min(uv.y,1.-uv.y)));
        let sheen=.006+.027*(1.-uv.y)+.11*edge+.022*smoothstep(.67,.70,uv.x-.23*uv.y);
        return base*(.66+.34*frame)+sky*lit*sheen;
    }
    if tag>=110u||tag==3u{return base*(.51+.46*lit)+sky*.03*edge;}
    // Shadow under the return lip falls over the brushed kick plate.
    if tag==4u||tag==5u {
        let grain=tram_noise(vec2f(p.z*54.,p.y*950.));
        let bevel=abs(fract(p.y*123.)-.5);
        let rib=select(.16,.06+.064*bevel,tag==4u);
        return (rib+grain*.027)*sky*(.42+.58*lit)*smoothstep(.42,.56,-p.y);
    }
    if tag==6u {
        let highlight=pow(max(0.,dot(n,normalize(vec3f(-1.,.51,.1)))),28.);
        return base*vec3f(.95,.50,.40)*(.42+.47*lit)+sky*(.19*highlight+.05*edge);
    }
    let enamel=base.r>.52||base.g>.36;
    let rubber=max(base.r,max(base.g,base.b))<.021;
    let grain=tram_noise(vec2f(p.z+p.x*.61,p.y+p.x*.84)*520.)-.5;
    let rough=select(select(.19,.08,enamel),.26,rubber);
    let bounce=.31+.23*max(n.y,0.)+.10*max(n.z,0.);
    let day=.36+.64*lit;
    let shade=smoothstep(-.49,-.18,p.y);
    let spec=pow(max(dot(n,h),0.),1./(rough*rough));
    let gloss=select(select(.08,.27,enamel),.021,rubber);
    let colour=base*(bounce+shade*.22+rough*grain+lit*.31*max(dot(n,light.sun.xyz),0.))*day;
    let reflection=sky*gloss*(spec*lit+.35*edge+.09*shade);
    let ao=1.-.37*smoothstep(-.245,-.177,p.y)-.23*smoothstep(.364,.442,-p.y);
    let sweep=.017*exp(-abs(p.z+.51+p.y*.38)*7.);
    return (colour+reflection)*ao+sky*sweep*lit+select(vec3f(0.),base*.24,tag>=60u);
}
