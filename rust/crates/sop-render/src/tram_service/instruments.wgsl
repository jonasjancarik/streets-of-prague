// 15T desk materials. Layout and typography live in assets/tram-15t.
// Only this close surface uses the ink atlas. The existing per-instance pose
// carries live instrument values, including the two brake latches.
fn cab_motion(p:vec3f,n:vec3f,tag:u32,flags:u32,state:vec4u,blade:f32)->vec3f {
    var at=p;
    if tag==11u || tag==17u {
        let travel=f32((state.y>>12u)&255u)*(.532/255.);
        at.y-=travel*select(clamp((.645-p.y)/.07,0.,1.),1.,tag==17u);
    }
    if tag==15u || tag==16u {
        let a=mix(-.797,.797,blade);
        let crank=vec2f(cos(a),sin(a));
        let yz=vec2f(-.769,.34)+crank*1.049*select(p.y,1.,tag==16u)+vec2f(select(0.,p.y,tag==16u),p.z);
        let curve=yz.y-.34;
        at=vec3f(1.285-.206*yz.x-.121*yz.x*yz.x-.237*curve*curve+p.x,yz);
    }
    if tag==52u {
        let travel=f32((state.w>>8u)&255u)/255.;
        let angle=-1.09*smoothstep(0.,1.,travel);
        let hinge=vec2f(.208,1.525);
        let q=p.xz-hinge;
        let door=hinge+vec2f(q.x*cos(angle)-q.y*sin(angle),q.y*cos(angle)+q.x*sin(angle));
        at=vec3f(door.x,p.y,door.y);
    }
    let press=(flags>>17u)&127u;
    if (tag==12u || tag==53u || tag==9u) && p.y<-.9 {
        at.y+=(f32((state.w>>5u)&7u)-2.)*.026;
        if tag!=9u && ((p.z<0. && press==77u)||(p.z>0. && press==78u)) {
            at.y-=max(0.,p.x-.669)*.135;
        }
    }
    if tag>=100u && tag-99u==press {at-=n*select(.0014,.0028,tag>=104u&&tag<=108u);}
    if (tag==18u && (flags&65536u)!=0u) || (tag==88u && (state.x&1048576u)!=0u){
        at-=n*.004;
    }
    return at;
}

const cab_size=vec2f(1536.,640.);
const cab_green=vec3f(.061,.87,.098);
const cab_red=vec3f(1.,.026,.018);
const cab_blue=vec3f(.046,.314,1.);
const cab_yellow=vec3f(1.,.782,.029);
const cab_white=vec3f(.97,.939,.878);
fn cab_tex(p:vec2f,lod:f32)->f32{
    return textureSampleLevel(cab_ink,tram_sampler,p/cab_size,lod).r;
}
// Preserve the black gutters around diacritics, numbers and menu rows.
// Coverage outside a tile is zero even when its neighbour is in use.
fn cab_tile(origin:vec2f,uv:vec2f,size:vec2f,lod:f32)->f32{
    let edge=min(uv,size-uv);
    let margin=min(edge.x,edge.y);
    if margin<.75{return 0.;}
    let level=clamp(min(lod,log2(max(1.,margin))-.34),0.,1.7);
    return cab_tex(origin+uv,level)*smoothstep(.75,1.35,margin);
}
fn cab_word(p:vec2f,id:u32,centre:vec2f,width:f32,lod:f32)->f32 {
    let q=(p-centre)*(168./width)+vec2f(84.,8.5);
    if any(q<vec2f(0.)) || any(q>=vec2f(168.,17.)){return 0.;}
    let corner=vec2f(864.+168.*f32(id%4u),368.+17.*f32(id/4u));
    return cab_tile(corner,q,vec2f(168.,17.),lod);
}
fn cab_glyph(uv:vec2f,idx:u32,lod:f32)->f32{
    let size=vec2f(32.,48.);
    return cab_tile(vec2f(864.+32.*f32(idx),320.),size*uv,size,lod);
}
fn cab_number(p:vec2f,value:u32,digits:u32,centre:vec2f,h:f32,lod:f32)->f32{
    let q=(p-centre)/vec2f(h*.637,h)+vec2f(f32(digits)*.5,.5);
    if any(q<vec2f(0.)) || q.x>=f32(digits) || q.y>=1. {return 0.;}
    let place=digits-1u-u32(q.x);
    let scale=array<u32,7>(1,10,100,1000,10000,100000,1000000);
    return cab_glyph(fract(q),value/scale[place]%10u,lod);
}
fn cab_clock(p:vec2f,seconds:u32,centre:vec2f,h:f32,lod:f32)->f32{
    let q=(p-centre)/vec2f(h*.57,h)+vec2f(4.,.5);
    if any(q<vec2f(0.)) || q.x>=8. || q.y>=1. {return 0.;}
    let units=array<u32,8>(36000,3600,1,600,60,1,10,1);
    let k=u32(q.x);
    let digit=(seconds/units[k])%select(10u,6u,k==3u||k==6u);
    return cab_glyph(fract(q),select(digit,10u,k==2u||k==5u),lod);
}
fn cab_inside(p:vec2f,centre:vec2f,half_size:vec2f)->bool{
    return all(abs(p-centre)<half_size);
}
fn cab_status(flags:u32,settings:u32)->u32 {
    if (settings&1048576u)!=0u{return 41u;}
    if (flags&4u)!=0u{return 40u;}
    if (flags&8064u)!=0u{return 42u;}
    if (flags&2u)!=0u{return 39u;}
    if (flags&65u)!=0u{return 38u;}
    if (settings&8388608u)!=0u{return 51u;}
    return 46u;
}
// The dark APEX in the service car. Graphics are in the display's own
// pixel grid. The glass uses the fixed auxiliary draw, which carries the
// actual street fleet number in place of the moving handle and speed.
fn cab_terminal(p:vec2f,i:TramOutput,lod:f32)->vec3f{
    let q=p*vec2f(256./424.,.6);
    let level=max(0.,lod-.64);
    let stop=i.settings.z&63u;
    let service=(i.caption&32u)!=0u && stop<37u;
    let outbound=(i.settings.z&64u)!=0u;
    let dest=select(0u,36u,outbound);
    let announcing=(i.settings.x&8388608u)!=0u;
    let page=(i.settings.w>>27u)&3u;
    let slot=(i.caption>>17u)&127u;
    let line=vec3f(.178,.211,.192);
    var paper=vec3f(.015,.018,.021)+vec3f(.008)*(1.-q.y/192.);
    var ink=vec3f(.805,.826,.763);
    var alpha=cab_tex(vec2f(260.,64.)+q,level);
    if q.y>=153. {
        let k=min(2u,u32(q.x/85.));
        let lit_key=(page==1u && k==1u)||(page==2u && k==0u)||(announcing && k==2u);
        if cab_inside(q,vec2f(43.+85.*f32(k),171.),vec2f(39.8,15.5)){
            if lit_key {paper=vec3f(.023,.163,.083);}
            if slot==k+79u {paper=vec3f(.103,.322,.505);}
        }
        let emblem=abs(q.x-15.-85.*f32(k))<8. && abs(q.y-171.)<9.;
        if emblem {ink=array<vec3f,3>(cab_blue,vec3f(.42,.88,.79),cab_yellow)[k];}
    }else if q.y>112.{
        if service {
            if q.x<128. {alpha+=cab_number(q,9u,1u,vec2f(select(32.,96.,q.x>=64.),140.),18.,level);}
            else {alpha+=cab_number(q,9u,2u,vec2f(160.,140.),18.,level);}
        }
        alpha+=cab_number(q,u32(i.forward.x),4u,vec2f(224.,140.),18.,level);
    }else if page==1u && service {
        // List only stops remaining in this direction. The selected trip
        // is fixed by the relief, independent of the displayed page.
        let row=min(3u,u32(q.y/28.));
        let index=i32(stop)+select(-1,1,outbound)*i32(row);
        let y=14.+f32(row)*28.;
        alpha=0.;
        if index>=0 && index<37 {
            if row==0u {paper=vec3f(.029,.143,.128);}
            if abs(q.y-y)>13.2 {paper=line;}
            alpha=cab_number(q,row+1u,1u,vec2f(16.,y),15.,level);
            alpha+=cab_word(q,u32(index),vec2f(139.,y),206.,level);
        }
    }else if page==2u {
        alpha=cab_clock(q,u32(i.forward.z),vec2f(128.,19.),24.,level);
        alpha+=cab_word(q,select(45u,dest,service),vec2f(128.,51.),205.,level);
        let status=cab_status(i.caption,i.settings.x);
        if q.y>71. {
            paper=select(vec3f(.052,.109,.106),vec3f(.34,.051,.011),status==40u||status==41u);
            alpha+=cab_word(q,status,vec2f(128.,91.),210.,level);
        }
    }else if page==3u {
        alpha=cab_word(q,select(45u,dest,service),vec2f(128.,70.),235.,level);
        if service {alpha+=cab_number(q,9u,1u,vec2f(128.,26.),39.,level);}
    }else if q.y<77. {
        if q.x<172. {
            let first=q.y<38.;
            let id=select(dest,stop,first);
            let name=cab_word(q,select(45u,id,service),vec2f(86.,select(64.,27.,first)),161.,level);
            alpha+=name;
            if first && announcing {paper=vec3f(.035,.184,.075);}
        }else{
            alpha+=cab_clock(q,u32(i.forward.z),vec2f(212.,15.),16.7,level);
            // Direction of travel and car sections.
            if q.y>36. && q.y<61. && abs(q.x-213.)<13. &&
              abs(q.y-48.)<6.-select(1.,-1.,outbound)*(213.-q.x)*.5 {return ink;}
            if abs(q.x-213.)<26. && abs(q.y-68.)<2.6 && q.x%17.3>1.3 {return line;}
        }
    }else if q.y<111.{
        if announcing {ink=vec3f(.319,.991,.534);}
        alpha+=cab_word(q,select(cab_status(i.caption,i.settings.x),51u,announcing),vec2f(128.,95.),191.,level);
    }
    return mix(paper,ink,clamp(alpha*1.35,0.,1.));
}
fn cab_marker(q:vec2f,kmh:f32,w:f32)->bool{
    let a=(kmh-40.)*.058;
    let along=dot(q,vec2f(sin(a),-cos(a)));
    return along>72. && along<91. && abs(dot(q,vec2f(cos(a),sin(a))))<w;
}
// The menu uses F, the two bezel arrows and E. Page numbers match
// sop_core::trams::t15::Page. All values come from the driven vehicle.
fn desk_text(p:vec2f,id:u32,c:vec2f,scale:f32,lod:f32)->f32{
    let small=id>=6u;
    let unit_id=max(id,6u)-6u;
    let size=select(vec2f(212.,17.),vec2f(61.,21.),small);
    let at=select(vec2f(811.,5.)+size*vec2f(f32(id%2u),f32(id/2u)),
                  vec2f(1274.,5.)+size*vec2f(f32(unit_id%4u),f32(unit_id/4u)),small);
    let uv=(p-c)/scale+size*.5;
    if any(uv<vec2f(0.)) || any(uv>=size){return 0.;}
    return cab_tile(at,uv,size,max(0.,lod-log2(scale)));
}
fn desk_page(p:vec2f,page:u32,i:TramOutput,lod:f32,paper:vec3f,ink:vec3f)->vec3f{
    let aux=i.settings.w;
    let settings=i.settings.x;
    let signals=i.settings.y;
    let amber=select(vec3f(.64,.103,.015),vec3f(1.,.345,.065),(settings&64u)!=0u);
    var field=paper;
    var pen=ink;
    var t=0.;
    if page<=4u {
        let d=abs(p-vec2f(212.,160.));
        if all(d<vec2f(185.,117.)) && any(d>vec2f(183.,115.)){return mix(paper,ink,.44);}
        let row=u32(clamp((p.y-76.)/42.,0.,3.));
        t=desk_text(p,row,vec2f(212.,97.+42.*f32(row)),1.57,lod);
        if row+1u==page {pen=amber;}
    } else if p.y<55. {
        t=desk_text(p,page-5u,vec2f(212.,26.),1.56,lod);
        if abs(p.y-46.)<1. && abs(p.x-212.)<166. {return mix(ink,paper,.47);}
    } else if page==5u {
        // Three pairs of nozzles draw from a common estimated inventory.
        let sand=(settings>>24u)&127u;
        let flowing=(settings&2147483648u)!=0u;
        let pair=floor(clamp((p.x-29.)/122.,0.,2.));
        let x=90.+122.*pair;
        let d=abs(p-vec2f(x,153.));
        if all(d<vec2f(43.,80.)) {
            if any(d>vec2f(40.,77.)) {return ink;}
            if abs(d.x-19.)<14. && p.y>228.-1.50*f32(sand) {
                field=select(select(vec3f(.103,.395,.171),cab_green,flowing),amber,sand<10u);
            }
            if abs(d.x-35.)<4. && abs(fract((p.y-78.)/30.)-.5)>.457 {return ink;}
        }
        t=desk_text(p,9u+u32(pair),vec2f(x,60.),1.15,lod);
        t+=cab_number(p,sand,select(2u,3u,sand==100u),vec2f(x-9.,269.),32.,lod);
        t+=desk_text(p,13u,vec2f(x+31.,269.),1.26,lod);
    } else if page==7u {
        let powered=(aux&1073741824u)==0u && (aux&3u)==3u;
        let bogie=clamp(floor((p.y-60.)/58.),0.,3.);
        let y=89.+58.*bogie;
        if abs(p.y-y)<21. && abs(p.x-181.)<137. {
            field=select(vec3f(.30,.072,.045),vec3f(.027,.217,.078),powered);
            pen=cab_white;
        }
        t=cab_word(p,62u,vec2f(107.,y),161.,lod)+desk_text(p,9u+u32(bogie),vec2f(164.,y),1.1,lod);
        t+=cab_word(p,select(38u,63u,powered),vec2f(243.,y),129.,lod);
        // Longitudinal outline, two axle marks for each drive group.
        let b=abs(p-vec2f(366.,173.));
        if all(b<vec2f(26.,116.)) && any(b>vec2f(24.,114.)){return ink;}
        if abs(p.x-366.)<20. && abs(abs(p.y-y)-7.)<5.{return select(amber,cab_green,powered);}
    } else if page==8u {
        let lower=p.y>=167.;
        let temp=(i.settings.z>>select(6u,15u,lower))&511u;
        let y=select(107.,215.,lower);
        t=desk_text(p,select(6u,7u,lower),vec2f(107.,y-17.),1.68,lod);
        t+=cab_number(p,temp/10u,select(1u,2u,temp>=100u),vec2f(243.,y-15.),43.,lod);
        t+=cab_number(p,temp%10u,1u,vec2f(288.,y-12.),32.,lod);
        t+=desk_text(p,8u,vec2f(331.,y-21.),1.64,lod);
        if cab_inside(p,vec2f(272.,y-3.),vec2f(2.2,2.4)){return ink;}
        if !lower && p.y>110. {
            let mode=(signals>>26u)&3u;
            let col=p.x<212.;
            let x=select(289.,130.,col);
            let on=select(mode==2u,mode!=0u,col);
            if cab_inside(p,vec2f(x,138.),vec2f(73.,16.)) {
                field=select(mix(paper,ink,.15),vec3f(.016,.257,.069),on);
                pen=select(ink,cab_white,on);
            }
            t+=desk_text(p,select(5u,4u,col),vec2f(x,138.),1.05,lod);
        }
        if cab_inside(p,vec2f(212.,268.),vec2f(49.,22.)) {
            let is_auto=(signals&268435456u)!=0u;
            pen=select(mix(ink,paper,.55),ink,is_auto);
            t=cab_tex(vec2f(1278.,344.)+(p-vec2f(212.,268.))*vec2f(.605,.85),lod);
        }
    }
    return mix(field,pen,min(1.,t*1.25));
}
fn cab_lcd(p:vec2f,i:TramOutput,lod:f32)->vec3f{
    let flags=i.caption;
    let settings=i.settings.x;
    let signals=i.settings.y;
    let extra=i.settings.z;
    let selected=settings&63u;
    let speed=u32(round(i.forward.x));
    let dark=(settings&64u)!=0u;
    let page=((signals>>10u)&3u)|((signals>>22u)&12u);
    let paper=select(vec3f(.478,.509,.517),vec3f(.008,.010,.015),dark);
    let ink=select(vec3f(.009,.017,.024),vec3f(.853,.799,.726),dark);
    let alarms=(flags&4u)!=0u || (settings&1048576u)!=0u || (i.settings.w&117440512u)!=0u;
    if page>=1u && page<=8u && !alarms {
        return desk_page(p,page,i,lod,paper,ink);
    }
    let white=cab_tex(vec2f(440.,320.)+p,lod);
    var col=mix(paper,ink,min(1.,white*1.10));
    if p.y<30.{
        let t=cab_clock(p,u32(i.forward.z),vec2f(214.,18.),23.,lod);
        return mix(col,ink,min(1.,t*1.46));
    }
    // The parked vehicle has a red ring. An emergency message overlays the
    // top of the speed arc just as it does on the service display.
    if cab_inside(p,vec2f(214.,62.),vec2f(111.,19.)) {
        if (flags&4u)!=0u || (settings&1048576u)!=0u{
            let t=cab_word(p,cab_status(flags,settings),vec2f(214.,62.),211.,lod);
            return mix(vec3f(.945,.211,.03),vec3f(.014,.007,.004),min(1.,t*1.6));
        }
        let attention=(i.settings.w>>24u)&7u;
        if attention!=0u && (attention!=1u || fract(i.forward.z)<.72) {
            let code=select(select(47u,48u,attention==2u && speed==0u),49u,(attention&4u)!=0u);
            let t=cab_word(p,code,vec2f(214.,62.),211.,lod);
            return mix(select(cab_yellow,cab_red,(attention&2u)!=0u),vec3f(.012,.009,.006),min(1.,t*1.6));
        }
        if (i.settings.w&262144u)!=0u{
            let volume=(i.settings.w>>16u)&3u;
            let x=(p.x-122.)/46.;
            let lit=x>=0. && x<f32(volume)+1. && fract(x)<.87 && abs(p.y-62.)<11.;
            return select(vec3f(.036,.056,.075),select(cab_green,cab_red,volume==0u),lit);
        }
    }
    // A selected maximum and the vehicle limit are separate indications.
    let q=p-vec2f(214.,130.);
    let r=length(q);
    if r<37. {
        let held=(flags&16u)!=0u;
        let ring=select(cab_green,cab_red,held);
        let centre=select(vec3f(.099,.38,.012),cab_red,(flags&4u)!=0u);
        let value=cab_number(p,speed,select(1u,2u,speed>9u),vec2f(214.,130.),47.,lod);
        col=mix(centre,ring,smoothstep(29.,31.,r));
        col=mix(col,cab_white,min(1.,1.31*value));
        return mix(col,paper,smoothstep(35.,37.,r));
    }
    if r<94. {
        if cab_marker(q,60.,3.2){return cab_red;}
        if selected!=0u && cab_marker(q,f32(selected),3.2){return cab_yellow;}
        if cab_marker(q,f32((extra>>6u)&63u),2.3){return cab_blue;}
        let a=(i.forward.x-40.)*.058;
        let axis=vec2f(sin(a),-cos(a));
        if dot(q,axis)>36. && dot(q,axis)<88. && abs(dot(q,vec2f(-axis.y,axis.x)))<1.6 {
            return cab_green;
        }
        let meters=cab_number(p,(extra>>12u)*10u,7u,vec2f(214.,184.),13.4,lod);
        let trip=cab_number(p,extra>>12u,5u,vec2f(214.,200.),13.4,lod);
        col=mix(col,ink,min(1.,1.39*(meters+trip)));
    }
    if p.x<90. && p.y>43. && p.y<222. {
        // Four drive channels. Regenerative braking grows below zero.
        let parked=(flags&16u)!=0u && speed==0u;
        let d=134.-p.y;
        let x=p.x-21.;
        // The middle bogies carry more weight. Show the displayed request
        // per group. No independent wheel torque sensors in this model.
        let share=select(.91,1.09,x>14. && x<42.);
        let force=clamp(i.forward.y*share,-1.,1.);
        let bar=d*force>0. && abs(d)<abs(force)*86.;
        if x>0. && x<56. && x%14.>2. && select(bar,d< -80.,parked) {
            return select(select(cab_red,cab_green,!parked && force>0.),cab_yellow,(flags&8u)!=0u);
        }
    }
    if p.y>258. && p.y<291. && p.x<86. {
        if (abs(p.x-33.)<6. && p.y>271. && (i.settings.w&1073741824u)==0u) || (abs(p.x-62.)<6. && p.y>262.) {
            return cab_green*.8;
        }
    }
    if p.x>340. && p.y<291. {
        // Three pairs of sanders, ahead of the first three bogies.
        let sand=(settings>>24u)&127u;
        let sanding=(settings&2147483648u)!=0u;
        if abs(abs(p.x-375.)-20.)<4. && (abs(p.y-42.)<4. ||
            abs(p.y-101.)<4. || abs(p.y-177.)<4.) {
            return select(select(select(ink,cab_green,sanding),cab_yellow,sand<10u),cab_red,sand==0u);
        }
        let y=array<f32,6>(66.,93.,135.,162.,210.,239.);
        for(var j=0u;j<6u;j++){
            if cab_inside(p,vec2f(394.,y[j]),vec2f(4.5,10.)) {
                let open=(settings&(512u<<j))!=0u;
                let warning=(flags&(128u<<j))!=0u;
                return select(select(cab_green*.44,cab_red,open),cab_yellow,warning);
            }
        }
        if abs(p.x-375.)<22. && (abs(p.y-54.)<5. || abs(p.y-112.)<5. ||
            abs(p.y-188.)<5. || abs(p.y-253.)<5.) {
            return select(cab_green*.18,cab_yellow,(signals&3145728u)!=0u);
        }
    }
    // Direction arrow to the right of the scale. Both ends of the route
    // are forward operation from the same cab.
    if cab_inside(p,vec2f(319.,119.),vec2f(12.,17.)) && (i.settings.w&3u)==3u {
        let d=vec2f(abs(p.x-319.),p.y-104.);
        if (d.y<18. && d.x<d.y*.59) || (d.y>14. && d.y<28. && d.x<4.) {return cab_green*.6;}
    }
    if cab_inside(p,vec2f(307.,198.),vec2f(27.,15.)) && selected>0u{
        let value=cab_number(p,selected,2u,vec2f(307.,198.),29.,lod);
        return mix(paper,cab_blue,min(1.,value*1.52));
    }
    if cab_inside(p,vec2f(208.,259.),vec2f(112.,29.)){
        let stop=extra&63u;
        var line1=cab_status(flags,settings);
        var line2=stop;
        if page==9u {line1=57u;line2=37u;}
        if (i.settings.w&524288u)!=0u {
            line1=58u;
            line2=select(select(56u,53u,(flags&65u)!=0u),55u,(i.settings.w&3u)<3u);
        }
        let t1=cab_word(p,line1,vec2f(208.,244.),181.,lod);
        var t2=cab_word(p,line2,vec2f(208.,271.),202.,lod);
        if page==9u && (i.settings.w&524288u)==0u {
            t2=cab_number(p,extra>>12u,4u,vec2f(208.,271.),21.,lod);
            if cab_inside(p,vec2f(208.,279.),vec2f(1.6,1.8)) {t2=1.;}
        }
        let warning=page==0u && line1<=42u;
        let tint=select(ink,select(cab_red,cab_yellow,dark),warning);
        col=mix(col,tint,min(1.,t1*1.53));
        return mix(col,ink,min(1.,t2*1.51));
    }
    if p.y>295. && p.y<315. && p.x>=2. {
        let x=p.x-2.;
        let key=u32(x/42.);
        let presets=array<u32,10>(10,15,20,30,40,50,0,0,0,0);
        if key<10u && selected>0u && presets[key]==selected && abs(x%42.-21.)<19.{
            return mix(cab_yellow,vec3f(.008),min(1.,white*1.53));
        }
        if (key==6u || key==7u) && abs(x%42.-21.)<18. && abs(p.y-305.)<9.{
            let glyph=(key-6u)+select(0u,2u,i.forward.x>5.);
            let uv=vec2f((x%42.-3.)/36.,(p.y-296.)/18.);
            let mask=cab_tex(vec2f(1248.+60.*f32(glyph),320.)+uv*vec2f(60.,48.),lod+.65);
            let tint=select(ink,cab_green,key==6u && (signals&8388608u)!=0u);
            return mix(paper,tint,min(1.,mask*1.68));
        }
    }
    return col;
}

fn cab_lamp(id:u32,i:TramOutput)->bool{
    let flags=i.caption;
    let settings=i.settings.x;
    let signals=i.settings.y;
    let flash=fract(i.forward.z*1.35)<.52;
    let supply=i.settings.w&3u;
    if supply==0u{return false;}
    if (settings&65536u)!=0u{return true;}
    switch id {
        case 1u:{return (signals&80u)!=0u && flash;}
        case 2u:{return (signals&96u)!=0u && flash;}
        case 3u:{return (signals&4u)!=0u;}
        case 4u:{return (signals&3u)!=0u;}
        case 5u:{return (signals&3u)==2u;}
        case 6u:{return (flags&69u)!=0u;}
        case 7u:{return (signals&64u)!=0u && flash;}
        case 8u:{return (signals&8u)!=0u;}
        case 9u:{return (settings&256u)!=0u;}
        case 10u:{return (flags&16u)!=0u;}
        case 15u:{return (settings&128u)==0u;}
        case 16u:{return (settings&128u)!=0u;}
        case 17u:{return true;}
        case 18u:{return supply==3u;}
        case 19u:{return (flags&8u)!=0u;}
        case 20u:{return (settings&8388608u)!=0u;}
        case 21u:{return (settings&32768u)!=0u;}
        // Green on Opening proves closed. Red on Closing means open.
        case 22u:{return ((settings>>9u)&63u)==0u;}
        case 23u:{return ((settings>>9u)&63u)!=0u && ((flags&2u)==0u||flash);}
        case 24u:{return (i.settings.w&4194304u)!=0u && ((settings>>9u)&63u)!=0u;}
        case 25u:{return supply==2u;}
        case 26u:{return supply==1u;}
        case 27u,28u,29u:{return (i.settings.w&(4u<<(id-27u)))!=0u;}
        case 30u,31u:{return ((i.settings.w>>20u)&3u)==id-29u;}
        default:{return false;}
    }
}
fn cab_lens(id:u32)->vec3f{
    switch id {
        case 3u:{return cab_blue;}
        case 6u,7u,10u,12u,23u,26u,31u:{return cab_red;}
        case 8u,9u,11u,13u,19u,24u,25u,27u,28u,29u,30u:{return vec3f(1.,.51,.018);}
        default:{return cab_green;}
    }
}
fn cab_active(k:u32,i:TramOutput)->bool{
    let flags=i.caption;
    let settings=i.settings.x;
    let signals=i.settings.y;
    switch k {
        case 4u:{return (flags&3u)==1u && ((settings>>9u)&63u)==63u;}
        case 5u:{return (flags&3u)==1u && ((settings>>9u)&63u)==1u;}
        case 6u:{return (flags&1u)==0u || (flags&2u)!=0u && fract(i.forward.z*2.)<.5;}
        case 8u:{return (flags&3u)==1u && ((settings>>9u)&63u)!=63u;}
        case 12u:{return (settings&256u)!=0u;}
        case 14u,15u:{return (settings>>7u&1u)==k-14u;}
        case 32u,33u,34u:{return (signals&3u)==k-32u;}
        case 35u:{return (signals&4u)!=0u;}
        case 38u,39u,40u,41u:{return (signals>>7u&3u)==k-38u;}
        case 42u:{return (signals&512u)!=0u;}
        case 43u,44u,45u,46u:{return (settings>>21u&3u)==k-43u;}
        case 50u,51u:{return (signals>>20u&3u)==k-49u;}
        case 69u:{return (i.settings.w&8388608u)!=0u;}
        case 72u:{return (i.settings.w&524288u)!=0u;}
        case 75u:{return (settings&2147483648u)!=0u;}
        default:{return false;}
    }
}
fn cab_finish(i:TramOutput,v:vec3f)->vec3f{
    let tag=u32(round(i.glow));
    let flags=i.caption;
    let settings=i.settings.x;
    let slot=(flags>>17u)&127u;
    let day=clamp(light.radiance.y*.46,0.,1.);
    let sky=vec3f(.787,.881,1.);
    let warm=vec3f(1.,.85,.65);
    let lamp=f32((settings>>21u)&3u);
    let p=i.local;
    let reading=smoothstep(-.47,-.15,p.z);
    let cabin=select(lamp*.32,.65*reading,lamp==3.);
    let film=i.facet;
    let edge=min(film,vec2f(1.)-film);
    let n=normalize(i.local_n);
    let fresnel=pow(1.-clamp(dot(n,v),0.,1.),3.);
    let reflection=reflect(-v,n);
    let h=normalize(v+light.sun.xyz);
    let shiny=max(0.,dot(n,h));
    let texel=select(i.uv,i.uv*vec2f(424.,320.),tag==1u||tag==2u);
    let lod=clamp(log2(max(.01,max(length(dpdx(texel)),length(dpdy(texel)))))-.23,0.,5.);
    let grain=tram_noise(vec2f(p.z+p.x*.78,p.y-p.x*.93)*465.)-.5;
    let lamp_power=.59+.137*f32((settings>>17u)&7u);
    if tag==1u || tag==2u {
        if (i.settings.w&3u)<=1u || tag==2u && (i.settings.w&536870912u)!=0u {return vec3f(.008,.013,.017)+sky*(.015+.068*fresnel)*day;}
        var col=vec3f(0.);
        if tag==1u {col=cab_lcd(texel,i,lod);}
        else {col=cab_terminal(texel,i,lod);}
        let frame=smoothstep(0.,.027,min(edge.x,edge.y));
        let sheen=.005+.017*(1.-film.y)+.08*fresnel+.013*smoothstep(.57,.74,film.x-.31*film.y);
        let backlight=select(.47+.17*f32((flags>>13u)&7u),.54+.66*day,(settings&256u)!=0u);
        return col*(.64+.36*frame)*backlight+sky*day*sheen+warm*.013*cabin;
    }
    let sun=day*max(0.,dot(n,light.sun.xyz));
    let room=vec3f(.047,.052,.061)+sky*day*(.45+.23*max(n.y,0.))+warm*(cabin*.57+sun*.28);
    let d=film*2.-1.;
    let r=length(d);
    let lens=tag>=21u && tag<=51u;
    let key=tag>=100u;
    if tag==3u || key || lens {
        // The unmarked corner above the switch controls doubles as the
        // HVAC print tile. Keep the exposed sheet uniform, including mips.
        let hidden=tag==3u && (cab_inside(i.uv,vec2f(330.,366.),vec2f(108.,43.5)) ||
            cab_inside(i.uv,vec2f(1023.,30.),vec2f(222.,31.)) ||
            cab_inside(i.uv,vec2f(1396.,26.),vec2f(134.,26.5)));
        let mask=select(cab_tex(i.uv,lod),57./255.,hidden);
        let paper=vec3f(.007,.009,.012)+vec3f(.665,.696,.736)*pow(mask,2.4);
        // The laminated key surrounds are warmer than the grey steel below.
        let vinyl=vec3f(.073,.064,.043)*smoothstep(.235,.303,mask)*(1.-smoothstep(.352,.57,mask));
        let tint=smoothstep(.19,.62,mask);
        let text=warm*tint*.087*lamp_power*(1.-day);
        let ink_lit=smoothstep(.35,.91,mask);
        let side=smoothstep(.059,.39,-p.z)*.26+smoothstep(.639,.886,p.z)*.47;
        let bounce=.40+.18*smoothstep(-.4,-.17,p.y)+side;
        let surround=room*mix(bounce,1.,ink_lit);
        var surface=((paper+vinyl)*(1.+grain*.13))*surround+text;
        if tag==3u {
            // Light falloff from the rolled top lip and the two panel returns.
            let ao=(.34+.66*smoothstep(0.,.17,edge.y))*(.53+.47*smoothstep(0.,.053,edge.x));
            let broad=.0007+.0026*(1.-film.y)+.015*fresnel+.012*pow(shiny,24.)+.003*pow(1.-film.x,3.);
            let tint_dusk=vec3f(.032,.014,.006)*day*pow(max(0.,1.-8.*film.y),2.);
            surface+=tint_dusk+sky*day*side*.021+sky*day*max(grain,0.)*.0015;
            return (surface+sky*day*broad)*ao;
        }
        let k=tag-100u;
        let pushed=key && slot==k+1u;
        let selected_key=key && cab_active(k,i);
        let door=k==4u || k==5u || k==6u || k==8u;
        if lens || door || k==2u {
            let shape=select(r,max(abs(d.x),abs(d.y)),tag==30u||tag==31u);
            if shape>1.{discard;}
            let symbol=smoothstep(.078,.82,mask);
            let reflection_band=.066*smoothstep(.52,.98,-d.y)+.028*pow(shape,6.);
            if k==2u {return room*i.c+sky*reflection_band*.43*day;}
            let id=select(select(14u,12u,k==6u),tag-20u,lens);
            let colour=select(cab_lens(id),vec3f(1.,.55,.024),k==8u);
            let on=select(pushed,cab_lamp(id,i),lens);
            let face=.084+.916*symbol;
            let rim=1.-.49*smoothstep(.72,1.,shape);
            let dome=.79-.3*d.y+.11*max(0.,1.-shape*shape);
            let shell=room*(colour*select(.196,.485,door)+vec3f(.009))*rim*dome*(.057+.943*symbol);
            let source=mix(colour,vec3f(1.),.186*(1.-smoothstep(.24,.91,shape)));
            let bloom=source*lamp_power*select(0.,1.66,on)*(1.19-.68*shape);
            return shell+face*bloom+sky*reflection_band*(.16+.84*day);
        }
        let bevel=(1.-smoothstep(.6,1.,r))*.021*smoothstep(-.29,.74,-d.y);
        surface+=sky*day*bevel;
        if selected_key && (i.settings.w&3u)!=0u{
            let led=length(d-vec2f(-.51,-.49));
            surface+=cab_green*lamp_power*(1.-smoothstep(.1,.34,led));
        }
        if pushed {surface+=vec3f(.04,.08,.102)*(1.-smoothstep(.32,.91,r));}
        return surface;
    }
    if tag==13u {
        if r>1.{discard;}
        let head=normalize(vec3f(d.xy,sqrt(max(0.,1.-r*r))));
        let shine=pow(max(0.,dot(head,normalize(vec3f(-.37,-.61,.52)))),10.);
        let slot_dir=min(abs(d.x+.45*d.y),abs(d.y-.45*d.x));
        let recess=slot_dir<.128 && r<.6;
        let bolt=vec3f(.145+.84*shine-.097*d.y)*select(1.,.08,recess || r>.85);
        return bolt*(room+sky*day*.29);
    }
    if tag==18u || tag==88u {
        if r>1.{discard;}
        let cap=vec3f(.75,.018,.012)*(.8+.41*smoothstep(.76,.94,r));
        let lettering=cab_tex(vec2f(1488.,320.)+i.uv*48.,lod+.15);
        return mix(cap,vec3f(.791),lettering)*room+sky*day*(.046-.037*d.y);
    }
    if tag==11u {
        let thread=tram_noise(vec2f(p.z*390.,p.y*6600.));
        return (i.c+vec3f(thread*.023))*room+sky*day*(.022+.06*film.y);
    }
    if tag==4u {
        // Rounded chrome reflects the bright window, its dark header and the
        // lower desk. The highlight travels with the quadrant.
        let up=reflection.y;
        let glass=smoothstep(.01,.18,up)*(1.-smoothstep(.51,.68,up));
        let stripe=smoothstep(-.016,.005,up)*(1.-smoothstep(.005,.042,up));
        let sheen=.55*smoothstep(.58,.87,abs(reflection.z));
        let bands=.037+(.49+sheen)*glass+.19*smoothstep(.43,.85,up)+.86*pow(shiny,95.)+.33*stripe;
        let wear=tram_noise(vec2f(p.x+p.z,p.y)*vec2f(940.,44.));
        let red_reflect=vec3f(.26,.021,.005)*smoothstep(.0,.13,-up)*(1.-smoothstep(.13,.21,-up));
        return (sky*bands+red_reflect)*(.06+.93*day)*(.92+wear*.15)+warm*(.045+.25*glass)*cabin+i.c*.052;
    }
    if tag==12u || tag==19u {
        let rib=abs(fract(select(film.y*9.,film.x*23.,tag==19u))-.5);
        let comb=select(.13+.234*smoothstep(.15,.24,rib),.05+.71*smoothstep(.14,.28,rib),tag==19u);
        return (i.c+vec3f(.083))*room*comb;
    }
    if tag==14u {
        // Contact shadows at the roller, the end of the pen and the sheet.
        let z=abs(p.z);
        let recess=length(max(abs(p.xz-vec2f(.597,-.418))-vec2f(.108,.052),vec2f(0.)));
        let cap=length(vec2f(p.x-.706-(p.z+.542)*.39,max(0.,abs(p.z+.542)-.065)));
        let side=mix(.37,1.,smoothstep(.334,.417,z));
        let lip=1.-.92*smoothstep(.586,.807,p.x+max(0.,z-.398)*.37);
        let ao=(.35+.65*smoothstep(0.,.045,recess))*(.19+.81*smoothstep(.003,.019,cap));
        let brushed=tram_noise(p.xz*vec2f(196.,9.));
        let glow=.087*exp(-abs(p.z+.643+.21*p.x)*11.)*day;
        let hand=length((p.xz-vec2f(.385,-.522))*vec2f(.86,1.35));
        let polish=.042*(1.-smoothstep(.04,.196,hand));
        let lines=.31*(1.-smoothstep(.316,.43,brushed))*(1.-smoothstep(.12,.27,hand));
        let chip=tram_hash(floor(p.xz*1107.))>.997;
        let residue=select(0.,.11,chip)*(1.-smoothstep(.4,.6,p.x));
        let glint=polish*abs(.5+grain+lines)+residue;
        return (i.c*(1.+grain*.092+brushed*.051)*room+sky*(glow+day*glint))*side*lip*ao;
    }
    if tag==55u {
        if r>1. {discard;}
        let lip=smoothstep(.72,.74,r)*(1.-smoothstep(.97,.995,r));
        let brass=vec3f(.28,.183,.124)*(.35+day)+sky*day*.39*max(0.,-d.y);
        let globe=vec3f(.29,.26,.23)*room*(.28+.51*r*r)+warm*cabin*1.41;
        return mix(globe,brass,lip);
    }
    if tag==56u {return vec3f(.003,.005,.009)+sky*(.011+.054*fresnel)*day;}
    if tag==54u || tag==57u {return rack_surface(i,tag,lod,room,slot);}
    if tag==58u {
        let rim=1.-smoothstep(.056,.118,min(edge.x,edge.y));
        let glint=smoothstep(.57,.77,film.x-.33*film.y);
        return room*(vec3f(.146,.006,.003)+sky*(.36*rim+glint*.056+fresnel*.14));
    }
    if tag==59u {
        if r>1.{discard;}
        let grille=length(fract(film*vec2f(16.,13.))-.5);
        return room*vec3f(.008+.037*smoothstep(.21,.32,grille)+.16*smoothstep(.84,.91,r));
    }
    if tag==60u {
        let ribs=abs(fract(p.y*196.+p.x*33.)-.5);
        return room*(vec3f(.009)+vec3f(.063)*smoothstep(.15,.43,ribs));
    }
    if tag==9u && n.y>.55 {
        let stitch=abs(fract(vec2f(p.x+p.z,p.z-p.x)*24.)-.5);
        let tread=(1.-smoothstep(.11,.18,stitch.x))*(1.-smoothstep(.26,.41,stitch.y));
        return (i.c+vec3f(.107*tread+grain*.03))*room*.73;
    }
    if tag==8u {
        let contact=1.-.78*smoothstep(.57,.942,p.x);
        let edge_light=.008+.03*pow(shiny,36.)+.053*fresnel;
        let fall=mix(.12,.59,smoothstep(.436,.58,-p.y))*(1.-.83*smoothstep(.63,1.18,-p.y));
        let brushed=tram_noise(vec2f((p.x+p.z)*18.,p.y*830.))-.5;
        let ao=select(.68,contact*fall,p.y<-.4);
        return (i.c*room*(1.+brushed*.044)+sky*day*edge_light)*ao;
    }
    if tag==15u || tag==16u {
        return i.c*room*.48+vec3f(.013)*max(n.y,0.)*day;
    }
    let vinyl=tag==7u||tag==5u;
    let polished=tag==6u;
    let rough=select(select(.2,.31,vinyl),.12,polished);
    let strength=select(select(.052,.031,vinyl),.245,polished);
    let spec=pow(shiny,1./(rough*rough));
    let gloss=strength*(spec+.55*fresnel+.24*smoothstep(.14,.81,reflection.y));
    let ao=select(1.,.71+.29*smoothstep(-.01,.012,n.y),vinyl);
    let nick=tram_noise(vec2f((p.z+.277*p.y)*362.,p.x*102.));
    let clearcoat=select(0.,.064*smoothstep(.02,.84,reflection.y)+.037*pow(shiny,7.),polished);
    let bump=select(grain*rough*.54,.047*grain+.077*nick,vinyl);
    let surface=i.c*(1.+bump)+sky*clearcoat*day;
    return (surface*room+sky*gloss*day+warm*gloss*cabin)*ao;
}
