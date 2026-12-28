// 15T desk materials. Layout and typography live in assets/tram-15t.
// Only this close surface uses the ink atlas. The existing per-instance pose
// carries live instrument values, including the two brake latches.
// Fixed glazing relative to the lowered desk (cab::view::WINDOW).
const CAB_WINDOW_Y:f32=.112;
fn cab_motion(p:vec3f,n:vec3f,travel:vec3f,pressure:f32,tag:u32,flags:u32,state:vec4u,blade:f32)->vec3f {
    var at=p;
    if tag==11u || tag==17u {
        let length=f32((state.y>>12u)&255u)*(.504/255.);
        let travel=length*select(clamp((.645+CAB_WINDOW_Y-p.y)/.07,0.,1.),1.,tag==17u);
        at+=vec3f(.311,-1.,0.)*travel;
    }
    if tag==15u || tag==16u {
        let a=mix(-.797,.797,blade);
        let crank=vec2f(cos(a),sin(a));
        let yz=vec2f(-.769,.34)+crank*1.049*select(p.y,1.,tag==16u)+vec2f(select(0.,p.y,tag==16u),p.z);
        let curve=yz.y-.34;
        at=vec3f(1.285-.206*yz.x-.121*yz.x*yz.x-.237*curve*curve+p.x,yz);
        at.y+=CAB_WINDOW_Y;
    }
    let press=(flags>>17u)&127u;
    if (tag==12u || tag==53u || tag==72u || tag==9u) && p.y<-.9 {
        at.y+=(f32((state.w>>5u)&7u)-2.)*.026;
        if (tag==12u || tag==72u) && ((p.z<0. && press==77u)||(p.z>0. && press==78u)) {
            at.y-=.008*pressure;
        }
    }
    if tag>=100u && tag<228u && tag-99u==press {
        let stroke=select(.0014,.0028,tag>=104u&&tag<=108u);
        var axis=n;
        if travel.z>0. {
            // The edge of a moulded cap has its own normals. Translate
            // all rings along the panel normal, including on the folds.
            let angle=travel.z-1.;
            axis=vec3f(-.99955*cos(angle),.029996*cos(angle),sin(angle));
        }
        at-=axis*(pressure*select(stroke,.003,tag==102u));
    }
    let brake=(flags&65536u)!=0u;
    let rescue=(state.x&1048576u)!=0u;
    if (tag==18u && brake) || (tag==88u && rescue){at-=n*.008;}
    if tag==79u && select(brake,rescue,p.z<0.) {at+=travel;}
    if tag==80u && u32(travel.z)==press {at.z+=pressure*travel.y;}
    if (tag==86u && press==103u) || (tag==231u && press==102u) {at+=pressure*travel;}
    if tag==96u && press==104u {at.z+=pressure*.0014;}
    if tag==10u || tag==60u {
        // Receiver and elastic lead. The base, microphone and caller
        // display have zero travel in the same coordinate system.
        at+=travel*(f32((state.z>>24u)&15u)/15.);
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
    // Derivatives, tile margins and LCD scales are in design units.
    // Fractional LOD keeps the original distance filtering, while a
    // negative design LOD exposes the extra ink detail at close range.
    return textureSampleLevel(cab_ink,tram_sampler,p/cab_size,lod+log2(7./4.)).r;
}
// Preserve the black gutters around diacritics, numbers and menu rows.
// Coverage outside a tile is zero even when its neighbour is in use.
fn cab_tile(origin:vec2f,uv:vec2f,size:vec2f,lod:f32)->f32{
    let edge=min(uv,size-uv);
    let margin=min(edge.x,edge.y);
    if margin<.75{return 0.;}
    let level=clamp(min(lod,log2(max(1.,margin))-.34),-1.,1.7);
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
// Dispatch key captions and selection state on the same touch glass.
fn cab_radio_text(q:vec2f,id:u32,c:vec2f,scale:f32,lod:f32)->f32{
    let st=(q-c)/scale+vec2f(52.,8.5);
    return cab_tile(vec2f(811.+104.*f32(id%4u),283.+17.*f32(id/4u)),st,vec2f(104.,17.),lod);
}

// The dark APEX uses HH:MM for the duty and HH:MM:SS for its clock.
fn cab_timed_stop(q:vec2f,id:u32,y:f32,minute:u32,lod:f32) -> f32 {
    if q.x<54. {
        let clock=cab_clock(q,minute*60u,vec2f(42.,y),15.6,lod);
        return select(0.,clock,q.x<50.89);
    }
    return cab_word(q,id,vec2f(154.,y),197.,lod);
}

// The dark APEX in the service car. Graphics are in the display's own
// pixel grid. The glass uses the fixed auxiliary draw, which carries the
// actual street fleet number in place of the moving handle and speed.
fn cab_terminal(p:vec2f,i:TramOutput,lod:f32)->vec3f{
    let q=p*vec2f(256./424.,.6);
    let level=max(-1.,lod-.64);
    let stop=i.settings.z&63u;
    let service=(i.caption&32u)!=0u && stop<37u;
    let outbound=(i.settings.z&64u)!=0u;
    let dest=select(0u,36u,outbound);
    let announcing=(i.settings.x&8388608u)!=0u;
    let page=(i.settings.w>>27u)&3u;
    let diagram=(i.settings.w>>2u)&2047u;
    let minute=max(1u,diagram)-1u;
    let radio=u32(i.forward.y);
    let channel=radio&7u;
    let linked=(radio&8u)!=0u;
    let slot=(i.caption>>17u)&127u;
    let line=vec3f(.178,.211,.192);
    var paper=vec3f(.015,.018,.021)+vec3f(.008)*(1.-q.y/192.);
    var ink=vec3f(.805,.826,.763);
    var alpha=cab_tex(vec2f(260.,64.)+q,level);
    if q.y>=153. {
        let k=min(2u,u32(q.x/85.));
        let lit_key=(page==1u && k==1u)||((page==2u||channel!=0u) && k==0u)||(announcing && k==2u);
        if cab_inside(q,vec2f(43.+85.*f32(k),171.),vec2f(39.8,15.5)){
            if lit_key {paper=vec3f(.023,.163,.083);}
            if channel!=0u && k==0u {
                paper=select(vec3f(.26,.143,.014),vec3f(.041,.206,.098),linked);
                if channel==4u {paper=vec3f(.421,.026,.008);}
            }
            if slot==k+79u {paper=vec3f(.103,.322,.505);}
        }
        let emblem=abs(q.x-15.-85.*f32(k))<8. && abs(q.y-171.)<9.;
        if emblem {ink=array<vec3f,3>(cab_blue,vec3f(.42,.88,.79),cab_yellow)[k];}
        if page==2u && k==0u && cab_inside(q,vec2f(43.,171.),vec2f(38.,14.)) {
            alpha=cab_radio_text(q,select(7u,6u,channel!=0u),vec2f(43.,171.),.96,level);
            ink=cab_white;
        }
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
        // Names share ink. Consecutive calls at different platforms
        // of Nákladové nádraží Žižkov have their own departure times.
        var index=i32(stop);
        var due=minute;
        for(var leg=0u;leg<row;leg++){
            let step=(i.settings.w>>(13u+3u*leg))&7u;
            due=(due+1u+(step&3u))%1440u;
            if (step&4u)==0u {index+=select(-1,1,outbound);}
        }
        let y=14.+f32(row)*28.;
        alpha=0.;
        if index>=0 && index<37 {
            if row==0u {paper=vec3f(.029,.143,.128);}
            if abs(q.y-y)>13.2 {paper=line;}
            if diagram>0u {
                alpha=cab_timed_stop(q,u32(index),y,due,level);
            }else{
                alpha=cab_number(q,row+1u,1u,vec2f(16.,y),15.,level);
                alpha+=cab_word(q,u32(index),vec2f(139.,y),206.,level);
            }
        }
    }else if page==2u {
        if channel==0u {
            // Period APEX channel colours, in the order of the hard keys.
            let k=min(2u,u32(q.y/36.5));
            let y=18.5+36.5*f32(k);
            if cab_inside(q,vec2f(128.,y),vec2f(120.,16.)) {
                let colour=array<vec3f,3>(cab_blue,cab_yellow,cab_white)[k];
                let keyline=abs(q.y-y)>14.9 || abs(q.x-128.)>118.7;
                paper=select(colour*.105,colour*.63,keyline || q.x<19.);
                if slot==99u+k {paper=colour*.45;}
            }
            alpha=cab_radio_text(q,k,vec2f(128.,y),1.22,level);
        } else {
            if q.y<36. {
                paper=select(vec3f(.027,.102,.153),vec3f(.42,.025,.008),channel==4u);
            }
            alpha=cab_radio_text(q,channel-1u,vec2f(62.,18.),1.09,level);
            alpha+=cab_clock(q,u32(i.forward.z),vec2f(196.,18.),18.,level);
            alpha+=cab_radio_text(q,select(4u,5u,linked),vec2f(128.,56.),1.32,level);
            if q.y>36. && q.y<74. {ink=select(cab_yellow,vec3f(.42,.959,.529),linked);}
            if q.y>74. {
                paper=vec3f(.036,.054,.058);
                alpha+=cab_word(q,select(45u,stop,service),vec2f(128.,93.),206.,level);
            }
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
        // Keep emergency, beam, warning and announcement messages on
        // top. A normal open door need not hide the booked departure.
        let urgent=(i.caption&8070u)!=0u || (i.settings.x&1048576u)!=0u;
        if service && diagram>0u && !announcing && !urgent {
            let away=(minute*60u+86400u-u32(i.forward.z))%86400u;
            if q.x<54. {
                if away<=15u {ink=vec3f(.402,.935,.532);}
                if away>43200u {ink=vec3f(1.,.693,.194);}
            }
            alpha+=cab_timed_stop(q,stop,95.,minute,level);
        }else{
            if announcing {ink=vec3f(.319,.991,.534);}
            alpha+=cab_word(q,select(cab_status(i.caption,i.settings.x),51u,announcing),vec2f(128.,95.),191.,level);
        }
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
    return cab_tile(at,uv,size,max(-1.,lod-log2(scale)));
}
fn drive_legend(p:vec2f,id:u32,c:vec2f,scale:f32,lod:f32)->f32{
    let size=vec2f(51.,16.);
    let at=vec2f(11.,323.)+size*vec2f(f32(id%4u),f32(id/4u));
    let uv=(p-c)/scale+.5*size;
    if any(uv<vec2f(0.)) || any(uv>=size){return 0.;}
    return cab_tile(at,uv,size,max(-1.,lod-log2(scale)));
}
fn drive_screen(p:vec2f,i:TramOutput,lod:f32,paper:vec3f,ink:vec3f,amber:vec3f)->vec3f{
    // Match the eight pairs split over bogies A–D and the count table
    // pictured on page 13 of the handbook. 5 and 8 are contextual.
    let bits=(i.settings.z>>12u)&255u;
    let pair=(i.settings.z>>20u)&7u;
    let count=countOneBits(bits);
    let hp=(i.settings.w&2147483648u)!=0u;
    let edit=(i.settings.w&3u)==2u;
    let green=vec3f(.009,.209,.072);
    var field=paper;
    var pen=ink;
    var t=0.;
    if p.x>300. && p.y<277. {
        let w=abs(p-vec2f(358.,161.));
        let end=length(max(w-vec2f(11.,91.),vec2f(0.)));
        if end>10. && end<12. {return ink;}
        let bogie=u32(clamp(floor((p.y-56.)/52.),0.,3.));
        let y=83.+52.*f32(bogie);
        let axle=bogie*2u+u32(p.y>y);
        let dy=abs(abs(p.y-y)-7.);
        if w.x<20. && dy<5.5 {
            if w.x>18. || dy>4.5{return ink;}
            return select(green,cab_red,(bits&(1u<<axle))!=0u);
        }
        let arrow=p.x-311.;
        let focus=83.+52.*f32(pair/2u)+select(-7.,7.,(pair&1u)!=0u);
        if edit && arrow>0. && arrow<17. && abs(p.y-focus)<(17.-arrow)*.69{return amber;}
        t=desk_text(p,9u+bogie,vec2f(397.,y),1.08,lod);
    }else if p.y<94. {
        t=drive_legend(p,7u,vec2f(75.,74.),1.43,lod);
        t+=cab_number(p,count,1u,vec2f(146.,74.),23.,lod);
        t+=drive_legend(p,3u,vec2f(240.,74.),1.31,lod);
    }else if p.y<216. {
        let row=u32(clamp(floor((p.y-94.)/30.),0.,3.));
        let y=109.+30.*f32(row);
        let selected=row==u32(count>=3u)+u32(count>=6u)+u32(count==8u);
        if p.x>=22. && p.x<=294. {
            if abs(p.y-y)>14. || abs(p.x-146.)<.85 {return mix(ink,paper,.67);}
            if selected {
                field=select(select(green,cab_red,count==8u),amber,count>=3u && count<8u && !hp);
                pen=select(cab_white,vec3f(.018),count>=3u && count<8u && !hp);
            }
            if row!=3u {
                t=drive_legend(p,row+4u,vec2f(82.,y),1.35,lod);
                if row>0u {t+=drive_legend(p,2u,vec2f(191.,y),1.18,lod);}
                t+=cab_number(p,array<u32,3>(60,40,20)[row],2u,vec2f(242.,y),19.,lod);
            }else{
                t=cab_number(p,8u,1u,vec2f(82.,y),18.,lod);
                t+=cab_word(p,38u,vec2f(220.,y),124.,lod);
            }
        }
    }else if p.y<275. {
        if edit {
            t=cab_word(p,62u,vec2f(99.,246.),134.,lod);
            t+=desk_text(p,9u+pair/2u,vec2f(186.,246.),1.25,lod);
            t+=cab_number(p,1u+(pair&1u),1u,vec2f(201.,246.),20.,lod);
            if (bits&(1u<<pair))!=0u {pen=cab_red;}
        }else{
            t=cab_word(p,58u,vec2f(157.,246.),203.,lod);
            pen=amber;
        }
    }else if edit {
        let toggle=(bits&(1u<<pair))!=0u;
        let confirm=p.x>254.;
        let x=select(190.,317.,confirm);
        if abs(p.x-x)<54. && abs(p.y-296.)<18. && (!confirm || (count>=3u && count<8u)) {
            let frame=abs(p-vec2f(x,296.));
            if any(frame>vec2f(52.,16.)) {return ink;}
            field=select(mix(ink,paper,.875),green,confirm && hp);
            pen=select(ink,cab_white,confirm && hp);
            t=drive_legend(p,select(u32(toggle),2u,confirm),vec2f(x,296.),1.6,lod);
        }
    }
    return mix(field,pen,min(1.,t*1.36));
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
        return drive_screen(p,i,lod,paper,ink,amber);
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
// Camera labels on the schematic belong to the eight CCTV heads. Light
// the symbols from the actual header selection, independently of DISP.
fn cab_camera_ink(p:vec2f,paper:vec3f,ink:vec3f,feeds:u32)->vec3f {
    // Same 1L, 2P, 3P, 4L, 5L, 6L, 7PD and 8P positions as paint.mjs.
    // Pick the nearest column before the row. This avoids an eight-head
    // loop on every pixel of the plan.
    if p.x<335. || p.y>216. || p.y<10. {return ink;}
    var centre=vec2f(379.,15.);
    var id=5u;
    if p.x>401. {
        id=1u+u32(p.y>81.)+u32(p.y>160.);
        centre=vec2f(408.,array<f32,3>(48.,122.,198.)[id-1u]);
    } else if p.x<350. {
        id=4u;
        centre=vec2f(342.,48.);
    } else if p.y>54. {
        id=6u+u32(p.y>101.)+u32(p.y>173.);
        centre=vec2f(select(364.,366.,id==7u),array<f32,3>(66.,135.,210.)[id-6u]);
    }
    let q=p-centre;
    if abs(q.x)>6.6 || abs(q.y)>4.4 {return ink;}
    let lit=(feeds&(1u<<(id-1u)))!=0u;
    let body=select(q.x,-q.x,id==4u)< -2.;
    return select(mix(ink,paper,.64),select(cab_yellow,cab_blue,body),lit);
}
fn cab_camera_key(p:vec2f,uv:vec2f,signals:u32,lod:f32)->f32{
    let programme=1u+((signals>>26u)&3u);
    if (signals&8388608u)==0u {
        return cab_tile(vec2f(1248.,320.),uv*vec2f(60.,48.),vec2f(60.,48.),lod+.65);
    }
    if programme==4u {
        return cab_tile(vec2f(630.,432.),uv*vec2f(48.,18.),vec2f(48.,18.),lod+.15);
    }
    let size=vec2f(60.,48.);
    let label=cab_tile(vec2f(1248.,320.),uv*size*vec2f(1.26,1.),size,lod+.62);
    let num=cab_number(p,programme,1u,vec2f(288.,305.),13.,lod);
    return label+num;
}

// Cold-start self test. The segment timing and layout are game estimates.
// Gauges only appear when the control units have finished starting.
fn cab_boot(p:vec2f,remaining:u32,lod:f32)->vec3f {
    let paper=vec3f(.006,.009,.014);
    let status=vec3f(.68,.75,.73);
    let rail=vec3f(.098,.13,.15);
    let green=vec3f(.073,.67,.29);
    let mid=vec2f(212.,161.);
    let at=abs(p-mid);
    if at.x>144. || at.y>61. {return paper;}
    if at.x>142. || at.y>59. {return rail;}
    if p.y<133. {
        return mix(rail,status,cab_word(p,58u,vec2f(212.,118.),209.,lod));
    }
    let dx=p.x-92.;
    if dx>0. && dx<240. && abs(p.y-196.)<7. && dx%12.<10. {
        return select(rail,green,u32(dx/12.)<(60u-remaining)/3u);
    }
    let t=cab_number(p,remaining,2u,vec2f(212.,159.),32.,lod);
    return mix(paper,status,min(1.,t*1.35));
}
// The black message window also stores four short runs of service type.
// Mask its interior on the static dial before placing a dynamic message.
fn dot_legend(p:vec2f,key:u32,c:vec2f,k:f32,lod:f32)->f32{
    let size=vec2f(106.,19.);
    let at=vec2f(542.,559.)+size*vec2f(f32(key%2u),f32(key/2u));
    let q=(p-c)/k+size*.5;
    if any(q<vec2f(0.)) || any(q>=size){return 0.;}
    return cab_tile(at,q,size,max(-1.,lod-log2(k)));
}
fn dot_readout(p:vec2f,page:u32,readout:u32,distance:u32,lod:f32,paper:vec3f,ink:vec3f)->vec3f{
    let top=vec2f(208.,244.);
    let line=vec2f(208.,271.);
    var a=0.;
    var b=0.;
    var tint=ink;
    if page==9u {
        a=cab_word(p,57u,top,181.,lod);
        b=cab_number(p,distance/10u,4u,line-vec2f(9.,0.),21.,lod)
            +cab_number(p,distance%10u,1u,line+vec2f(29.,0.),21.,lod);
        if cab_inside(p,line+vec2f(20.,7.),vec2f(1.6,1.8)) {b=1.;}
    }else if page==10u {
        a=dot_legend(p,0u,top,1.7,lod);
        let negative=readout>=512u;
        let temp=select(readout,1024u-readout,negative);
        let n=select(1u,2u,temp>=100u);
        if negative {
            b=cab_glyph((p-line+vec2f(25.+f32(n)*7.,0.))/vec2f(13.4,21.)+.5,11u,lod);
        }
        b+=cab_number(p,temp/10u,n,line-vec2f(14.,0.),21.,lod)
            +cab_number(p,temp%10u,1u,line+vec2f(12.,0.),21.,lod)
            +desk_text(p,8u,line+vec2f(37.,-2.),1.24,lod);
        if cab_inside(p,line+vec2f(3.,7.),vec2f(1.6,1.8)){b=1.;}
    }else{
        a=dot_legend(p,1u,top,1.28,lod);
        b=cab_clock(p,(readout&2047u)*60u,line-vec2f(44.,0.),23.,lod);
        let armed=readout>=2048u;
        b+=dot_legend(p,select(2u,3u,armed),line+vec2f(53.,0.),.91,lod);
        if armed{tint=cab_green;}
    }
    return mix(mix(paper,ink,min(1.,a*1.52)),tint,min(1.,b*1.56));
}
fn cab_lcd(p:vec2f,i:TramOutput,lod:f32)->vec3f{
    let flags=i.caption;
    let settings=i.settings.x;
    let signals=i.settings.y;
    let extra=i.settings.z&0xffffffu;
    let meters=i.settings.z>>24u;
    let counter=u32(round(i.facet.x));
    let distance=(counter&0xf000u)|(extra>>12u);
    let ringing=(counter&2048u)!=0u;
    let selected=settings&63u;
    let speed=u32(round(i.forward.x));
    let dark=(settings&64u)!=0u;
    let page=((signals>>10u)&3u)|((signals>>22u)&12u);
    let paper=select(vec3f(.478,.509,.517),vec3f(.008,.010,.015),dark);
    let ink=select(vec3f(.009,.017,.024),vec3f(.853,.799,.726),dark);
    let alarms=(flags&4u)!=0u || (settings&1048576u)!=0u || (i.settings.w&117440512u)!=0u;
    if page>=1u && page<=8u && !alarms && !ringing {
        return desk_page(p,page,i,lod,paper,ink);
    }
    // The AUTO flag on the saloon page doubles as the alternate trip
    // window marker on the main page. The stop/line limit bits stay put.
    let reduced=page==0u && (signals&268435456u)!=0u;
    let isolated=select(0u,(extra>>12u)&255u,reduced);
    let message=cab_inside(p,vec2f(208.,259.),vec2f(111.,29.));
    let white=select(cab_tex(vec2f(440.,320.)+p,lod),0.,message);
    var brush=ink;
    if p.x>335. && white>.01 {brush=cab_camera_ink(p,paper,ink,flags>>24u);}
    var col=mix(paper,brush,min(1.,white*1.10));
    if p.y<30.{
        // Keep the one-shot alarm visible after leaving its page.
        // Leave the clock clear even with the longest digit combination.
        if (counter&3072u)!=0u && abs(p.x-286.)<10. {
            let b=p-vec2f(286.,17.);
            let dome=length(vec2f(b.x,max(0.,-b.y-.8)))-5.1;
            let bell=max(dome,b.y-3.);
            let lip=max(abs(b.x)-6.8,abs(b.y-3.5)-1.12);
            let clapper=length(b-vec2f(0.,5.8))-1.61;
            let mark=1.-smoothstep(-.4,.74,min(clapper,min(lip,bell)));
            let on=!ringing || fract(i.forward.z*2.)<.6;
            return mix(col,select(vec3f(.28,.136,.021),cab_yellow,on),mark);
        }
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
        if ringing && !alarms {
            let alert=dot_legend(p,1u,vec2f(214.,62.),1.64,lod);
            let back=select(cab_yellow,vec3f(.7,.3,.04),fract(i.forward.z)<.35);
            return mix(back,vec3f(.018,.014,.011),min(1.,alert*1.54));
        }
        if (i.settings.w&262144u)!=0u{
            let volume=(i.settings.w>>16u)&3u;
            let x=(p.x-122.)/46.;
            let lit=x>=0. && x<f32(volume)+1. && fract(x)<.87 && abs(p.y-62.)<11.;
            return select(vec3f(.036,.056,.075),select(cab_green,cab_red,volume==0u),lit);
        }
    }
    // A selected maximum and the vehicle and map limits are separate indications.
    let mapped=(extra>>6u)&63u;
    let ema=mapped>0u && (page==0u || page==9u);
    let q=p-vec2f(214.,130.);
    let r=length(q);
    if r<37. {
        let held=(flags&16u)!=0u;
        let ring=select(cab_green,cab_red,held);
        let green=select(vec3f(.014,.239,.062),vec3f(.095,.36,.016),dark);
        let centre=select(green,cab_red,(flags&4u)!=0u);
        let value=cab_number(p,speed,select(1u,2u,speed>9u),vec2f(214.,130.),47.,lod);
        col=mix(centre,ring,smoothstep(29.,31.,r));
        col=mix(col,select(ink,cab_white,dark),min(1.,1.31*value));
        return mix(col,paper,smoothstep(35.,37.,r));
    }
    if r<94. {
        if cab_marker(q,60.,3.2){return cab_red;}
        if selected!=0u && cab_marker(q,f32(selected),3.2){return cab_yellow;}
        if ema && cab_marker(q,f32(mapped),2.85){return cab_blue;}
        let a=(i.forward.x-40.)*.058;
        let axis=vec2f(sin(a),-cos(a));
        if dot(q,axis)>36. && dot(q,axis)<88. && abs(dot(q,vec2f(-axis.y,axis.x)))<1.6 {
            return cab_green;
        }
        if reduced && cab_inside(p,vec2f(214.,192.),vec2f(32.,17.)) {
            // Use the two counter rows to show isolated pairs and HP.
            let hp=(i.settings.w&2147483648u)!=0u;
            if p.y<192. && abs(p.x-214.)<28. {
                let j=u32((p.x-186.)/7.);
                return select(vec3f(.01,.132,.047),cab_red,(isolated&(1u<<j))!=0u);
            }
            let count=countOneBits(isolated);
            let regime=select(40u,20u,count>=6u);
            let lit=drive_legend(p,2u,vec2f(199.,201.),.83,lod);
            let kmh=cab_number(p,regime,2u,vec2f(229.,201.),14.,lod);
            return select(paper,mix(paper,cab_yellow,min(1.,1.5*(lit+kmh))),hp);
        }
        let total=cab_number(p,counter&1023u,7u,vec2f(214.,184.),13.4,lod);
        col=mix(col,ink,min(1.,1.39*total));
        if page==0u || page==9u {
            // U11 shows the last digit of the trip counter in amber.
            let trip=cab_number(p,distance,5u,vec2f(214.,200.),13.4,lod);
            col=mix(col,select(ink,cab_yellow,p.x>227.),min(1.,1.39*trip));
        }
    }
    if p.x<90. && p.y>43. && p.y<222. {
        // Four drive channels. Regenerative braking grows below zero.
        let parked=(flags&16u)!=0u && speed==0u;
        let d=134.-p.y;
        let x=p.x-21.;
        // The middle bogies carry more weight. Show the displayed request
        // per group. No independent wheel torque sensors in this model.
        let share=select(.91,1.09,x>14. && x<42.);
        let group=u32(clamp(floor(x/14.),0.,3.));
        let missing=countOneBits((isolated>>(2u*group))&3u);
        let power=(1.-.5*f32(missing))*select(1.,1.12,reduced);
        let force=clamp(i.forward.y*share*power,-1.,1.);
        let bar=d*force>0. && abs(d)<abs(force)*86.;
        if x>0. && x<56. && x%14.>2. && select(bar,d< -80.,parked) {
            return select(select(cab_red,cab_green,!parked && force>0.),cab_yellow,(flags&8u)!=0u);
        }
    }
    if p.y>258. && p.y<291. && p.x<86. {
        // The printed ranges are 0–1000 V (line) and 0–30 V (battery).
        // Both pass through zero when the corresponding circuit opens.
        let line=meters&15u;
        let batt=meters>>4u;
        let battery=p.x>47.;
        let volts=select(select(0.,540.+10.*f32(line),line>0u),select(0.,16.+f32(batt),batt>0u),battery);
        let y=289.-32.*volts/select(1000.,30.,battery);
        let edge=abs(p.x-select(33.,62.,battery));
        let coverage=(1.-smoothstep(4.7,5.6,edge))*smoothstep(y-.68,y+.68,p.y)*(1.-smoothstep(289.,290.,p.y));
        let colour=select(cab_green*.8,cab_yellow,battery && batt<=5u);
        if volts>0. {col=mix(col,colour,coverage);}
    }
    if p.x>340. && p.y<291. {
        // Three pairs of sanders, ahead of the first three bogies.
        let sand=(settings>>24u)&127u;
        let sanding=(settings&2147483648u)!=0u;
        if abs(abs(p.x-375.)-18.)<3.6 && (abs(p.y-42.)<4. ||
            abs(p.y-101.)<4. || abs(p.y-177.)<4.) {
            return select(select(select(ink,cab_green,sanding),cab_yellow,sand<10u),cab_red,sand==0u);
        }
        let y=array<f32,6>(66.,93.,135.,162.,210.,239.);
        for(var j=0u;j<6u;j++){
            let cell=abs(p-vec2f(394.,y[j]));
            if all(cell<vec2f(5.5,11.)) {
                // With demand enabled, the yellow border is independent
                // of the green closed / red open proof (DPP p.7).
                let open=(settings&(512u<<j))!=0u;
                let attention=(flags&(128u<<j))!=0u;
                let border=(i.settings.w&4194304u)!=0u && any(cell>vec2f(3.2,8.7));
                return select(select(cab_green*.44,cab_red,open),cab_yellow,attention || border);
            }
        }
        if abs(p.x-375.)<22. && (abs(p.y-54.)<5. || abs(p.y-112.)<5. ||
            abs(p.y-188.)<5. || abs(p.y-253.)<5.) {
            let bogie=u32(p.y>83.)+u32(p.y>150.)+u32(p.y>220.);
            let which=2u*bogie+u32(p.y>array<f32,4>(54.,112.,188.,253.)[bogie]);
            if (isolated&(1u<<which))!=0u {return cab_red;}
            if (signals&3145728u)!=0u {return cab_yellow;}
            // Four small green axle blocks, with a much darker middle.
            let ends=abs(p.x-375.)>17.;
            return select(mix(paper,ink,.053),cab_green*.32,ends);
        }
    }
    // Direction arrow to the right of the scale. Both ends of the route
    // are forward operation from the same cab.
    if cab_inside(p,vec2f(319.,119.),vec2f(12.,17.)) && (i.settings.w&3u)==3u {
        let d=vec2f(abs(p.x-319.),p.y-104.);
        if (d.y<18. && d.x<d.y*.59) || (d.y>14. && d.y<28. && d.x<4.) {return cab_green*.6;}
    }
    // DP kontakt 1/2018, p.14. A blue EMA badge means a known
    // map position. The adjacent number belongs to the driver's key.
    let blue=select(vec3f(.019,.065,.339),vec3f(.021,.162,.756),dark);
    let badge=p-vec2f(307.,211.);
    if ema && all(abs(badge)<vec2f(15.,14.)) {
        let radius=length(max(abs(badge)-vec2f(12.,11.),vec2f(0.)));
        let letter=cab_tile(vec2f(639.,451.),badge*vec2f(1.,.84)+vec2f(15.,10.5),vec2f(30.,21.),lod);
        let rim=select(blue,vec3f(.058,.747,1.),(signals&4194304u)!=0u);
        let panel=mix(blue,rim,smoothstep(.15,1.9,radius));
        return mix(mix(panel,cab_white,min(1.,letter*1.51)),paper,smoothstep(2.2,3.1,radius));
    }
    if selected>0u && p.x>256. && p.x<323. {
        if p.x<291. && abs(p.y-210.)<17. {
            let value=cab_number(p,selected,select(1u,2u,selected>9u),vec2f(273.5,210.),30.,lod);
            return mix(paper,blue,min(1.,value*1.52));
        }
        if abs(p.y-190.)<3.8 {
            let bar=p.x<258. || p.x>321. || abs(p.y-190.)>2.6;
            return select(paper,blue,bar || p.x<258.+63.*min(1.,i.forward.x/f32(selected)));
        }
    }
    if cab_inside(p,vec2f(208.,259.),vec2f(112.,29.)){
        let stop=extra&63u;
        let unused=(i.settings.w&4194304u)!=0u && (flags&7u)==0u && (settings&1048576u)==0u;
        var line1=select(cab_status(flags,settings),63u,unused);
        var line2=stop;
        if page>=9u && !alarms && (i.settings.w&524288u)==0u {
            return dot_readout(p,page,extra>>12u,distance,lod,paper,ink);
        }
        if (i.settings.w&524288u)!=0u {
            line1=58u;
            line2=select(select(56u,53u,(flags&65u)!=0u),55u,(i.settings.w&3u)<3u);
        }
        let t1=cab_word(p,line1,vec2f(208.,244.),181.,lod);
        let t2=cab_word(p,line2,vec2f(208.,271.),202.,lod);
        let warning=page==0u && (line1<=42u || line1==63u);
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
            var mask=0.;
            if glyph==0u {mask=cab_camera_key(p,uv,signals,lod);}
            else {mask=cab_tile(vec2f(1248.+60.*f32(glyph),320.),uv*vec2f(60.,48.),vec2f(60.,48.),lod+.65);}
            let green=select(vec3f(.006,.21,.036),cab_green,dark);
            let tint=select(ink,green,glyph==0u && (signals&8388608u)!=0u);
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
    if supply==1u && (i.settings.w&536870912u)!=0u{return id==17u || id==26u;}
    if (settings&65536u)!=0u{return true;}
    switch id {
        case 0u:{return (i.settings.w&2147483648u)!=0u;}
        case 1u:{return (signals&80u)!=0u && flash;}
        case 2u:{return (signals&96u)!=0u && flash;}
        case 3u:{return (signals&4u)!=0u;}
        case 4u:{return (signals&3u)!=0u;}
        case 5u:{return (signals&3u)==2u;}
        case 6u:{return (flags&69u)!=0u;}
        case 7u:{return (signals&64u)!=0u && flash;}
        case 8u:{return (signals&8u)!=0u;}
        // Three hardware LEDs on the left of the LCD. No thermal
        // fault is simulated. The red lens lights during the lamp test.
        case 9u:{return true;}
        case 35u:{return false;}
        case 36u:{
            let slot=(flags>>17u)&127u;
            return slot==4u || (slot>=11u && slot<=13u) ||
                (slot>=21u && slot<=30u) || (slot>=54u && slot<=58u) ||
                slot==72u || slot==73u;
        }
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
        case 23u:{
            let open=((settings>>9u)&63u)!=0u;
            let released=(i.settings.w&4194304u)!=0u;
            return select(released && flash,(flags&2u)==0u || flash,open);
        }
        case 24u:{return (i.settings.w&4194304u)!=0u && ((settings>>9u)&63u)!=0u;}
        case 25u:{return supply==2u;}
        case 26u:{return supply==1u;}
        case 33u:{return (i.settings.w&1073741824u)!=0u;}
        case 34u:{return (i.settings.z>>28u)<=5u;}
        case 27u,28u,29u:{return (i.settings.w&(4u<<(id-27u)))!=0u;}
        case 30u,31u:{return ((i.settings.w>>20u)&3u)==id-29u;}
        default:{return false;}
    }
}
fn cab_lens(id:u32)->vec3f{
    switch id {
        case 3u:{return cab_blue;}
        case 0u,6u,7u,10u,12u,23u,26u,31u,35u:{return cab_red;}
        case 8u,9u,11u,13u,19u,24u,25u,27u,28u,29u,30u,33u,34u:{return vec3f(1.,.51,.018);}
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