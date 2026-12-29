// Sheet, switchgear and close fittings for the 15T. See cab/geometry.rs.
// Trace the sun back to the side windows or the raked windscreen. These
// are cab-space dimensions from geometry.rs. The street shadow map takes
// over outside the body. The stock shadow caster has no interior detail.
fn cab_daylight(i:TramOutput,n:vec3f,tag:u32)->vec3f {
    let light_dir=light.sun.xyz;
    let cosine=dot(light_dir,n);
    if light.radiance.y<.066 || cosine<.002 || light_dir.y<.001 {return vec3f(0.);}
    // The displays carry instrument data instead of a heading. Their flat
    // normal fixes the same frame, including the 1.030 rad terminal facet.
    var axis=i.forward.xy;
    if tag==1u || tag==2u {
        let q=normalize(n.xz);
        axis=select(-q,-.514819*q+.857299*vec2f(-q.y,q.x),tag==2u);
    }
    let dir=vec3f(dot(light_dir.xz,axis),light_dir.y,dot(light_dir.xz,vec2f(-axis.y,axis.x)));
    let on_grip=(tag>=66u && tag<=68u)||tag==80u||tag==102u;
    let p=select(i.local,vec3f(.544,-.311,-.356),on_grip);
    // A broad, soft reveal on the jamb. The narrow dark band on the
    // right is the fixed edge of the driver's door.
    let side=select(-.807,1.486,dir.z>0.);
    let side_t=abs(side-p.z)/max(.001,abs(dir.z));
    let side_p=p.xy+side_t*dir.xy;
    let side_gap=min(min(.724-side_p.y,side_p.y+.153),
        min(side_p.x+.412,.787-side_p.x-.181*side_p.y));
    let jamb=select(1.,smoothstep(.019,.046,abs(side_p.x-.215)),dir.z>0.);
    let lateral=smoothstep(-.018,.021,side_gap)*jamb;

    // Roof header and the two A-pillars. The small gap outside the fabric
    // remains open when its rail follows the guide to the last stop.
    let rake=dir.x+.246*dir.y;
    let front_t=(1.03-p.x-.246*p.y)/max(rake,.001);
    let at=p+front_t*dir;
    let gap=min(min(.624-at.y,at.y+.174),1.-abs(at.z-.34));
    let blind_t=(.8445-p.x-.311*p.y)/max(dir.x+.311*dir.y,.001);
    let blind=p+dir*blind_t;
    let hem=.687-f32((i.settings.y>>12u)&255u)*(.504/255.);
    let weave=smoothstep(-.014,.016,min(blind.y-hem,.934-abs(blind.z-.34)));
    let shade=select(1.,1.-.94*weave,blind_t>=0.);
    let front=smoothstep(-.02,.022,gap)*shade*step(.01,rake);

    // Low sunlight grazing over the red dash must clear the top return
    // before it can hit the pan or the footboard.
    let top_ray=p.xz+dir.xz*max(0.,-.149-p.y)/dir.y;
    let lip=top_ray.x+.96*max(0.,abs(top_ray.y)-.36);
    let over=select(1.,1.-smoothstep(.69,.81,lip),p.y<-.205);
    let opening=max(lateral,front)*over;
    if opening<.002 {return vec3f(0.);}
    let travel=select(front_t,side_t,lateral>front);
    let outside=i.world+light_dir*(min(travel,2.4)+.24);
    let street=source_cloud(outside)*source_sun_visibility(outside,light_dir);
    return light.radiance.xyz*(opening*street*cosine);
}

// Close views of 9326 and U12 have an ivory insert with a metal rim,
// a pinhole, eight pairs of perforations and a small recessed window.
// All distances below are in millimetres on the stationary APEX sheet.
fn cab_terminal_trim(base:vec3f,mm:vec2f,px:f32,room:vec3f,shine:f32)->vec3f {
    let q=mm-vec2f(254.,112.);
    if abs(q.x)>23. || abs(q.y)>68. { return base; }
    let aa=clamp(.65*px,.32,3.8);
    let metal=room*vec3f(.29,.335,.366);
    let seal=room*vec3f(.009,.009,.012);
    let eye=q+vec2f(0.,48.);
    let r=length(eye);
    if r<18. {
        let hilite=smoothstep(.15,.83,abs(dot(eye,vec2f(.9,-.436)))/max(1.,r));
        let rim=metal*(.33+1.6*hilite+.42*shine);
        let bevel=1.-smoothstep(.68-aa,.68+aa,abs(r-12.));
        let lens=room*vec3f(.95,.86,.695)*(.91-.019*eye.y);
        let cap=mix(lens,mix(seal,rim,bevel),smoothstep(8.7-aa,8.7+aa,r));
        return mix(cap,base,smoothstep(14.-aa,14.+aa,r));
    }
    if q.y>27. {
        let slot=abs(q-vec2f(0.,48.))-vec2f(11.,6.);
        let sdf=length(max(slot,vec2f(0.)))+min(max(slot.x,slot.y),0.)-3.1;
        let tint=smoothstep(43.,49.,q.y);
        let window=room*mix(vec3f(.27,.31,.52),vec3f(.76,.753,.677),tint)+metal*shine;
        let cut=mix(window,seal,smoothstep(-3.9-aa,-3.9+aa,sdf));
        let rim=mix(cut,metal*.72,smoothstep(-1.3-aa,-1.3+aa,sdf));
        return mix(rim,base,smoothstep(-aa,aa,sdf));
    }
    let port=length(q+vec2f(0.,26.));
    let a=abs(q);
    let rays=vec2f(max(a.x,a.y),min(a.x,a.y));
    let fold=select(rays,vec2f(rays.x+rays.y,rays.x-rays.y)*.707107,rays.y>.414214*rays.x);
    let pair=length(vec2f(abs(fold.x-9.)-3.2,fold.y));
    let bore=min(port-2.6,pair-2.04);
    let rim=(1.-smoothstep(.2,1.56+aa,abs(bore-.58)))*clamp(.03+.046*fold.y,0.,.12);
    return mix(seal*.34,base+metal*rim,smoothstep(-aa,aa,bore));
}

fn cab_finish(i:TramOutput,v:vec3f)->vec3f{
    let tag=u32(round(i.glow));
    let flags=i.caption;
    let settings=i.settings.x;
    let slot=(flags>>17u)&127u;
    let day=clamp(.19*light.radiance.y+.57*light.sky.y-.035,0.,1.);
    let sky=vec3f(.787,.881,1.);
    let warm=vec3f(1.,.85,.65);
    let lamp=f32((settings>>21u)&3u);
    let p=i.local;
    let reading=smoothstep(-.47,-.15,p.z);
    let cabin=select(lamp*.32,.65*reading,lamp==3.);
    let film=i.facet;
    let edge=min(film,vec2f(1.)-film);
    var n=normalize(i.local_n);
    let face=cross(dpdx(i.local_n),dpdy(i.local_n));
    if i.facet.y< -4. && dot(face,face)>1e-22 {
        n=normalize(face)*select(-1.,1.,dot(face,n)>0.);
    }
    let fresnel=pow(1.-clamp(dot(n,v),0.,1.),3.);
    let reflection=reflect(-v,n);
    let h=normalize(v+light.sun.xyz);
    let shiny=max(0.,dot(n,h));
    let texel=select(i.uv,i.uv*vec2f(424.,320.),tag==1u||tag==2u);
    let lod=clamp(log2(max(.01,max(length(dpdx(texel)),length(dpdy(texel)))))-.23,-1.,5.);
    let footprint=max(length(dpdx(p)),length(dpdy(p)));
    let grain=(tram_noise(vec2f(p.z+p.x*.78,p.y-p.x*.93)*726.)-.5)
        *(1.-smoothstep(.0008,.0032,footprint));
    let lamp_power=.59+.137*f32((settings>>17u)&7u);
    let direct=cab_daylight(i,n,tag);
    if tag==1u || tag==2u {
        let supply=i.settings.w&3u;
        let boot=(i.settings.w&536870912u)!=0u;
        if supply==0u || tag==2u && (supply==1u || boot) {
            return vec3f(.008,.013,.017)+sky*(.015+.068*fresnel)*day+direct*.048;
        }
        var col=vec3f(0.);
        if tag==1u && supply==1u && boot {
            col=cab_boot(texel,(i.settings.z>>12u)&63u,lod);
        } else if tag==1u {col=cab_lcd(texel,i,lod);}
        else {col=cab_terminal(texel,i,lod);}
        let frame=smoothstep(0.,.027,min(edge.x,edge.y));
        let pane=smoothstep(.54,.65,film.x-.38*film.y);
        let sheen=.003+.011*(1.-film.y)+.077*fresnel+.005*pane;
        // The small line terminal reflects the light side window more
        // strongly than the recessed diagnostic LCD below the central lip.
        let reveal=film.x*.46-.453*film.y+reflection.y*.84;
        let glazing=smoothstep(-.662,-.018,reveal);
        let pillar=1.-smoothstep(.012,.098,abs(reveal+.267));
        let window=select(.005*glazing,(.043+.132*fresnel)*(.92-.71*film.y)
            +(.127+.058*fresnel)*glazing*(1.-.47*pillar),tag==2u);
        let backlight=select(.47+.17*f32((flags>>13u)&7u),.54+.66*day,(settings&256u)!=0u);
        return col*(.64+.36*frame)*backlight+sky*day*(sheen+window)+warm*.013*cabin+direct*(.031+.011*fresnel);
    }
    let outside=mix(sky,clamp(light.sky.xyz,vec3f(.41),vec3f(1.47)),.37);
    let room=vec3f(.047,.052,.061)+outside*day*(.424+.21*max(n.y,0.))+
        warm*cabin*.57+direct*.53;
    let d=film*2.-1.;
    let r=length(d);
    let pixel=max(.01,length(fwidth(film)));
    let auxiliary=tag>=90u && tag<95u;
    let lens=tag>=20u && tag<=51u || auxiliary;
    let key=tag>=100u && tag<228u;
    if tag==3u || key || lens {
        // The unmarked corner above the switch controls doubles as the
        // HVAC print tile. Keep the exposed sheet uniform, including mips.
        let hidden=tag==3u && (i.uv.x<0. || cab_inside(i.uv,vec2f(330.,365.),vec2f(108.,43.)) ||
            cab_inside(i.uv,vec2f(113.,339.),vec2f(107.,19.)) ||
            cab_inside(i.uv,vec2f(1023.,30.),vec2f(222.,31.)) ||
            cab_inside(i.uv,vec2f(1019.,301.),vec2f(216.,21.)) ||
            cab_inside(i.uv,vec2f(1396.,26.),vec2f(134.,26.5)) ||
            cab_inside(i.uv,vec2f(1346.,153.),vec2f(86.,77.)) ||
            cab_inside(i.uv,vec2f(1364.,294.),vec2f(98.,24.)));
        let mask=select(cab_tex(i.uv,lod),57./255.,hidden);
        // A 1 mm line is subpixel at the driving distance. Recover its
        // coverage against the darker laminate without whitening bare paint.
        let print=pow(mask,2.35)+.103*smoothstep(.35,.68,mask)*(1.-smoothstep(.69,.94,mask));
        let paper=vec3f(.006,.007,.010)+vec3f(.888,.883,.864)*print;
        // The small laminated surrounds have a warm grey substrate and
        // narrow screened keylines. Bare graphite under the wing takes
        // cooler light from the windows. The ink is a single R8 channel.
        let satin=smoothstep(.232,.309,mask)*(1.-smoothstep(.342,.591,mask));
        let vinyl=vec3f(.342,.273,.139)*satin;
        let tint=smoothstep(.19,.62,mask);
        let text=warm*tint*.081*lamp_power*(1.-day)*select(0.,1.,(i.settings.w&3u)>1u);
        let ink_lit=smoothstep(.35,.91,mask);
        let side=smoothstep(.21,.56,-p.z)*.33+smoothstep(.58,.866,p.z)*.48;
        let bounce=.45+.21*smoothstep(-.4,-.17,p.y)+side;
        let surround=room*mix(bounce,1.,ink_lit);
        // The red TÍSEŇ insert surrounds the unilluminated button on
        // the battery panel. Keep its narrow white keyline and type.
        let distress=cab_inside(i.uv,vec2f(983.63,113.23),vec2f(18.,37.));
        let film_colour=select(vinyl,vec3f(.356,-.027,-.016)*satin,distress);
        var surface=((paper+film_colour)*(1.+grain*.071))*surround+text;
        if tag==3u {
            // Light falloff from the rolled top lip and the two panel returns.
            let rescue=(i.uv.x<0. && p.z<-.64 && film.x>.5) ||
                (i.uv.x>=796. && i.uv.x<834. && p.z<-.59);
            let across=select(edge.x,.5,rescue);
            let seam=.44+.56*smoothstep(.0,.056,across);
            let falloff=.32+.68*smoothstep(0.,.142,edge.y);
            let chamfer=1.-smoothstep(.0,.006,min(across,edge.y));
            let rake=.46+.54*smoothstep(-.4,.51,p.z+.46*p.x);
            let soft=.0015+.007*rake*(1.-film.y)+.022*fresnel+.013*pow(shiny,24.);
            let lip=vec3f(.074,.019,.009)*pow(max(0.,1.-12.*film.y),2.);
            // A soft broken reflection of the two side windows. The
            // broad light moves with the observer, the powder coat stays
            // attached to the sheet. Fall away below the sill.
            let lateral=dot(reflection.xz,vec2f(-i.forward.y,i.forward.x));
            let x=abs(lateral+.15*p.z+.19*film.x);
            let mullion=1.-smoothstep(.014,.154,abs(x-.71));
            let sill=smoothstep(-.91,.56,reflection.y+.32-.34*film.y);
            let pane=smoothstep(.05,.81,x)*sill*(1.-.44*mullion);
            let window=(.036+.064*satin+.037*fresnel)*pane;
            let coat=(.003+.009*side)*(1.-.59*ink_lit)+.002*grain;
            // The broad wash from the upper glass falls across several
            // adjacent sheets. Keep it continuous over the panel joints.
            let softbox=1.-smoothstep(.0,.394,abs(abs(p.z+.084*lateral)-.218));
            let sky_wash=(.008+.063*softbox)*(1.-smoothstep(.08,.72,film.y));
            let spill=sky*(coat+.017*side+.009*chamfer+window)+lip+
                vec3f(.90,.92,1.)*sky_wash*(1.-.52*ink_lit)+
                direct*(.017+.046*pow(shiny,15.));
            // Contact on the door group and stalk. Coordinates are in the
            // print's millimetres, relative to the upper left of tile 2.
            var glow=vec3f(0.);
            var occlusion=1.;
            if i.uv.y>320. && i.uv.x<440. {
                let mm=(i.uv-vec2f(0.,320.))*vec2f(352./440.,260./320.);
                let centres=abs(mm-vec2f(121.7,170.6))-vec2f(29.,36.);
                let button=smoothstep(16.6,22.7,length(centres));
                let gaiter=smoothstep(16.8,25.9,length(mm-vec2f(212.,201.)));
                occlusion=.37+.63*min(button,gaiter);
                // Pilot lights at the top left of Open, Close and Release.
                // The fourth key (First) has no pilot. The raised nickel
                // collars mask the small pool of light on the laminate.
                let dial=mm-vec2f(110.,157.);
                let distance=length(abs(dial)-vec2f(29.,36.));
                if distance<10. && (dial.x>0. || dial.y<0.) {
                    let light_id=select(select(22u,23u,dial.x>0.),24u,dial.y>0.);
                    if cab_lamp(light_id,i) {
                        glow=cab_lens(light_id)*(.19*lamp_power*(1.-smoothstep(1.,10.,distance)));
                    }
                }
            }
            // Soft red spill from the four bulbs over the adjacent
            // silkscreen. Stay on the narrow brake plate (tile 1).
            if i.uv.x>=580. && i.uv.x<=796. && i.uv.y<85. && cab_lamp(10u,i) {
                let b=(i.uv-vec2f(688.,49.23))/vec2f(20.57,14.77);
                let rim=length(vec2f(max(0.,abs(b.x)-3.),b.y));
                let halo=1.-smoothstep(.72,2.18,rim);
                glow=vec3f(.192,.002,.006)*halo*lamp_power;
            }
            // The side window reflects from the grey foil below ŘÍZENÍ
       // differently than from bare graphite on the same panel. Keep
       // the grey substrate and the white screen print separate even
       // in the filtered texels inside small lettering (U5 and U9).
       let wing=smoothstep(.204,.519,-p.z);
       let grey=satin*(1.-ink_lit);
       let foil_light=1.-grey*day*(.035+.276*wing);
       // Ink in the R8 atlas tops out at 232/255. Recover the white
       // end of its coverage ramp only on labels, never on a lit key.
       let white=ink_lit*day*(.196+.108*(1.-ink_lit));
       var plate=(surface+day*(spill+sky*soft))*foil_light+white*surround+glow;
            if i.uv.x>=1256. {
                let mm=(i.uv-vec2f(1256.,0.))*vec2f(370./280.,260./320.);
                let lcd=abs(mm-vec2f(145.,125.))-vec2f(85.5,66.5);
                let shade=smoothstep(-.4,6.,max(lcd.x,lcd.y));
                let stop=smoothstep(19.,34.,length(mm-vec2f(330.,133.)));
                plate=cab_terminal_trim(plate,mm,footprint*1000.,room,pow(shiny,23.));
                plate*=mix(.48,1.,shade)*mix(.38,1.,stop);
            }
            return plate*seam*falloff*occlusion;
        }
        let k=tag-100u;
        let pushed=key && slot==k+1u;
        let door=k==4u || k==5u || k==6u || k==8u;
        if lens || door || k==2u {
            let brake=tag==30u||tag==31u;
            // The symbols are screen printed on square inserts with
            // rounded corners. Round bulbs sit behind the red row.
            let round_box=length(max(abs(d)-vec2f(.78),vec2f(0.)))+.78;
            let shape=select(r,round_box,brake);
            if shape>1.{discard;}
            let symbol=smoothstep(.074,.826,mask);
            let band=.039*smoothstep(.69,.98,-d.y)+.014*pow(shape,6.);
            if k==2u {
                let bevel=smoothstep(.73,.94,r);
                return room*i.c*(.53+.41*bevel)+sky*day*(band+.063*bevel*max(0.,-d.y));
            }
            let lens_id=select(tag-20u,tag-90u+32u,auxiliary);
            let id=select(select(14u,12u,k==6u),lens_id,lens);
            let colour=select(cab_lens(id),vec3f(1.,.55,.024),k==8u);
            let on=select(pushed,cab_lamp(id,i),lens);
            let row=id==10u;
            let miniature=id==9u || id==35u || id==36u || id==15u || id==16u || id==18u || (id>=22u && id<=26u);
            let transmission=select(.025,select(.145,.26,on),row);
            let face=mix(.022+.978*symbol,1.,transmission);
            let rim=1.-.41*smoothstep(.78,1.,shape);
            let dome=.91-.14*d.y+.121*max(0.,1.-r*r);
            let amber=id==24u || id==25u;
            let yellow=id==19u || id==13u || id==11u || (id>=27u && id<=30u) || id==34u;
            let pigment=select(select(.393,.761,yellow),.678,door||miniature);
            let paint=select(colour*pigment+vec3f(.016),colour*pigment*vec3f(1.055,.905,.66)+vec3f(.014,.010,.006),yellow);
            let shell=room*paint*rim*dome*face;
            // A thin highlight on the clear cover, with the printed
            // symbol below it. Keep the centre transparent to the bulb.
            let glint=1.-smoothstep(.02,.17,abs(d.y+.76-.24*d.x*d.x+.065*reflection.y));
            let arch=glint*(1.-smoothstep(.29,.85,abs(d.x+.23)));
            let cover=.013*pow(shiny,39.)+.063*arch+.024*fresnel;
            let edge_light=sky*(band+.002+grain*.003+cover)*(.16+.84*day);
            if !on {return shell+edge_light;}
            if row {
                // Red optical filter over a circular emitter (U4–U6).
                // The printed shaft crosses the lit part of the window.
                // At high intensity the filament clips before the filter.
                let flare=select(smoothstep(.86,1.55,lamp_power),1.,(settings&65536u)!=0u);
                // Away from the lamp test the strongest reflection is a
                // small off-axis point behind the red filter (U5).
                let spot=length(d-vec2f(.133,.065)*(1.-flare));
                let core=1.-smoothstep(.027+.03*flare,.163+.109*flare+pixel*.29,spot);
                let ring=1.-smoothstep(.787,.961,r);
                let inner=1.-smoothstep(.016,.076+pixel*.28,abs(r-.493));
                let rim_ring=1.-smoothstep(.016,.078+pixel*.26,abs(r-.79));
                let lens_red=vec3f(2.25,.0001,.020);
                let optic=.155+.845*ring+.08*(1.-min(r,1.))+.18*rim_ring-.084*inner;
                let filament=mix(vec3f(1.1,.07,.155),vec3f(2.92,1.87,.88),flare);
                // The black axle symbol sits in front of the emitter.
                // Keep its inner hairline distinct from the glowing ring.
                let light=lens_red*optic*(.085+.915*symbol)+filament*core;
                return shell*.11+light*lamp_power+edge_light*(.53-.435*ring);
            }
            // Narrow white emitter visible through the translucent
            // lens. Inactive inserts keep the colour of the plastic.
            let hotspot=1.-smoothstep(.054,.779,r);
            // The three bezel indicators in U5 keep their colour even
            // in the luminous centre. The EMA telltales have clear tips.
            let bezel=id>=22u && id<=24u;
            let scatter=select(select(.126,.56,miniature||amber),.12,bezel);
            let source=mix(colour,vec3f(1.),scatter*hotspot);
            let strength=select(1.51,2.62,miniature);
            let halo=.33+.52*hotspot+.22*(1.-smoothstep(.69,.94,r));
            return shell+source*(lamp_power*halo*face*strength)+edge_light;
        }
        let pad=k>=14u && k<=19u;
        let selector=(k>=32u && k<=34u)||(k>=38u && k<=41u)||
            (k>=43u && k<=46u)||k==58u||(k>=61u && k<=63u);
        let soft=k==3u||k>=10u && k<=12u||k>=20u && k<=29u||k>=53u && k<=57u||k==71u||k==72u;
        // Three small indicators on the outer corners of C, 1/2 and
        // 2/2 (U5, U6). The other two wiper keys have no diode.
        // Their physical key patch is 17 by 24 mm, including the bevel.
        if k>=39u && k<=41u {
            let at=array<vec2f,3>(vec2f(-5.96,-7.03),vec2f(-2.28,-9.22),vec2f(3.14,-8.53))[k-39u];
            let mm=length(d*vec2f(8.5,12.)-at);
            let aa=clamp(footprint*470.,.22,1.3);
            let pin=1.-smoothstep(1.52-aa,1.52+aa,mm);
            if pin>0. {
                let on=cab_lamp(k-2u,i);
                let white=room*vec3f(.42,.397,.363)+sky*.023*day;
                let led=select(white,vec3f(1.85,1.24,1.28)*lamp_power,on);
                return mix(surface,led,pin);
            }
        }
        // A rectangular pick target may cover a triangular or arc-shaped
        // membrane. Only the dark elastomer is raised above the printed foil.
        if (selector||pad) && mask>.152 {discard;}
        if !selector && !pad && !soft && r>.99 {discard;}
        let bevel=select(1.-smoothstep(.42,.98,r),.27,pad||selector);
        let centre=sky*day*(.011+.028*smoothstep(-.63,.69,-d.y))*bevel;
        let polish=.042*max(0.,-d.y)*smoothstep(.61,.79,r)*(1.-smoothstep(.79,.98,r));
        let shoulder=smoothstep(.71,.95,r)*(1.-smoothstep(.955,1.,r));
        let sheen=.072*pow(shiny,36.)+.034*max(0.,reflection.y)+.034*fresnel;
        surface+=centre+day*sky*select(polish+.64*shoulder*sheen,.0,pad||selector||soft);
        if key && cab_active(k,i) && !pad && (i.settings.w&3u)!=0u{
            let led=length(d-vec2f(-.51,-.49));
            surface+=cab_green*lamp_power*(1.-smoothstep(.078,.267,led));
        }
        if pushed {surface=mix(surface,.78*surface+vec3f(.023,.042,.044),bevel);}
        return surface;
    }
    if tag==13u {
        if r>1.{discard;}
        // Each physical fastener has a fixed recess angle. The polished
        // annulus picks up two strips of glass and the dark pillar between.
        let key=i.uv;
        let turned=abs(vec2f(dot(d,key),dot(d,vec2f(-key.y,key.x))));
        let blade=min(turned.x,turned.y)+r*.049;
        let slot=(1.-smoothstep(.051,.092+pixel*.54,blade))*(1.-smoothstep(.245,.43+pixel*.3,r));
        let dx=dot(d,vec2f(.62,.785))+.16*reflection.y;
        let dip=1.-smoothstep(.036,.122+pixel*.42,abs(r-.453));
        let ring=1.-smoothstep(.018,.125+pixel*.21,abs(r-.721));
        let sky_arc=smoothstep(.19,.60,abs(dx))*(1.-smoothstep(.64,.94,r));
        let glint=1.-smoothstep(.028,.114+pixel*.40,abs(dx+.25-.47*r));
        let band=clamp(.104-.14*dx+.64*sky_arc+.61*glint+.48*ring-.086*dip,.038,1.36);
        let steel=(vec3f(1.,.876,.741)*band+sky*ring*.135)*room;
        let edge=vec3f(.012,.010,.009)*room;
        let cut=max(slot,smoothstep(.788,.925,r));
        let recessed=select(.16,.76,i.c.r>.14);
        let bright=i.c.r>.53;
        let head=select(steel,steel+room*.44,bright);
        return mix(head,edge,cut)*select(recessed,.89,bright);
    }
    if tag==18u || tag==88u {
        if r>1.{discard;}
        let cap=vec3f(.594,.008,.014)*(.676+.47*smoothstep(.73,.97,r));
        let lettering=cab_tex(vec2f(1488.,320.)+i.uv*48.,lod+.15);
        return mix(cap,vec3f(.745),lettering)*room+sky*day*(.027-.018*d.y+.021*fresnel);
    }
    if tag==11u {
        // A charcoal screen backed by daylight. Tie the weave to the
        // moving hem so that the threads do not stretch during lowering.
        let hang=.07+f32((i.settings.y>>12u)&255u)*(.504/255.);
        let strip=(1.-film.y)*hang;
        let edge=1.-smoothstep(.004,.008,strip);
        let pick=tram_noise(vec2f(p.z*42.,strip*1164.));
        let weave=tram_noise(vec2f(p.z*721.,strip*387.));
        let rib=tram_noise(vec2f(p.z*352.,strip*9.));
        let cloth=vec3f(.014,.019,.027)+sky*(.012*pick+.008*weave+.007*grain);
        let sunlit=sky*day*(.012+.006*film.y)*(.63+.56*rib);
        return (cloth*room+sunlit)*(1.-.52*edge);
    }
    if tag==17u {
        return i.c*room*.48+sky*day*(.003+.016*fresnel+.026*pow(shiny,52.));
    }
    if tag==4u || tag==62u || tag==66u || tag==68u {
        // A broad window, dark strip under the monitors and red reflected
        // return. Reflection bands follow the tilted stainless stem and
        // the chrome sleeve independently as the controller pivots.
        let up=reflection.y;
        let window=smoothstep(.017,.139,up)*(1.-smoothstep(.535,.72,up));
        let stripe=smoothstep(-.01,.018,up)*(1.-smoothstep(.025,.081,up));
        let corona=pow(shiny,94.);
        let at=i.uv*2.-1.;
        var bands=.036+.64*window+.20*smoothstep(.43,.88,up)+.74*corona+.385*stripe;
        let lower=vec3f(.234,.023,.009)*smoothstep(.0,.13,-up)*(1.-smoothstep(.13,.21,-up));
        let brushed=tram_noise(vec2f(at.x*84.,p.z*1560.));
        if tag==66u {
            // The stem, unlike its end collars, has a lengthwise grain.
            let wear=tram_noise(vec2f(at.x*148.,p.y*75.))-.5;
            let glint=1.-smoothstep(.014,.093,abs(at.x-.512-.08*dot(n,v)));
            let bright=1.-smoothstep(.024,.422,abs(at.x-.79));
            let polished=.037+.49*glint+.078*bright+.18*bands+.047*wear;
            let pin=vec3f(.38,.115,.013)*(1.-smoothstep(.0,.065,abs(at.x-.265)));
            let contact=.29+.71*smoothstep(.069,.084,p.y)*(1.-smoothstep(.149,.172,p.y));
            return contact*((sky*polished+pin+lower*.45)*(.067+.908*day)+warm*.188*cabin);
        }
        if tag==68u {
            let frame=1.-smoothstep(.001,.004,abs(p.z+.009+.012*at.y));
            let sunstrip=1.-smoothstep(.022,.196,abs(at.y+.49));
            let rolled=smoothstep(.0,.004,min(abs(p.z+.024),abs(p.z-.001)));
            let cloud=.19+.13*window+.048*sunstrip;
            // Under the lip the polished sleeve reflects a narrow pane.
            // Retain a metallic edge in the shade and feather the highlights.
            bands=(bands*.48+cloud)*(.89-.64*frame)*(.55+.45*rolled);
        }
        return (sky*bands+lower)*(.047+.94*day)*(.958+brushed*.068)+warm*(.045+.25*window)*cabin+i.c*.047;
    }
    if tag==61u || tag==63u || tag==64u || tag==67u || tag==80u {
        // Black phenolic grip, elastic gaiter and the door key's rubber
        // collar have distinct roughness. The enamel catches light in a
        // narrow band along each tapered end of the handle.
        let slick=tag==67u||tag==61u||tag==80u;
        let highlight=pow(shiny,select(14.,65.,slick));
        let band=1.-smoothstep(.0,select(.25,.082,slick),abs(.63-reflection.y));
        let skylight=smoothstep(-.045,.27,reflection.y);
        let rim=pow(1.-clamp(dot(n,v),0.,1.),5.);
        let sheen=select(.017,.071,slick)*band+.008*skylight+.12*rim;
        var shell=select(.48,.31,slick)*i.c*(1.+grain*.104);
        var gloss=select(.054,.21,slick)*highlight;
        if tag==63u || tag==61u {
            // The steep faces of the bellows pick up the window while the
            // interior folds stay dark. Directions follow the actual stalk.
            let around=(i.uv-.5)*2.;
            let rib=1.-smoothstep(.064,.46,abs(around.x+.43+.24*reflection.y));
            let skirt=select(.55,1.,tag==61u);
            shell+=vec3f(.021)*skirt*(1.+around.y*.49);
            gloss+=skirt*(.067*max(0.,-around.y)+rib*.113*skylight+.11*fresnel);
        }
        return shell*room+(sheen+gloss)*(sky*day+warm*.35*cabin);
    }
    if tag==65u {
        // The narrow metal door bezels reflect the window in separated
        // arcs. Keep the recessed rubber collar between the two rims.
        let circle=i.uv*2.-1.;
        let theta=dot(circle,vec2f(.767,.642));
        let height=reflection.y-.23*theta;
        let pane=smoothstep(-.05,.17,height)*(1.-smoothstep(.58,.88,height));
        let bar=1.-smoothstep(.019,.136,abs(height-.39));
        let flash=1.-smoothstep(.047,.239,abs(theta-.62+.21*reflection.y));
        let band=.53+.42*pane+.31*flash+.14*circle.x-.19*bar;
        let metal=vec3f(.925,.919,.903)*clamp(band+grain*.052,.064,1.05);
        let dash=vec3f(.12,.018,.009)*(1.-smoothstep(.03,.20,abs(height+.39)));
        return (metal+dash+sky*(.18*fresnel+.55*pow(shiny,49.)))*room;
    }
    if tag==69u {
        // The return of the ABS housing is darker than its shallow lip.
        // The bracket has its own moulded highlight around the aperture.
        let bracket=i.uv.x<0.;
        let bead=1.-smoothstep(.00035,.002,abs(i.uv.x-.012));
        let seam=1.-smoothstep(.0005,.0021,abs(i.uv.x-.052));
        let sky_band=smoothstep(-.11,.34,reflection.y);
        let stripe=1.-smoothstep(.054,.294,abs(reflection.y-.363));
        let part=select(1.-.69*seam,.78+.22*i.uv.y,bracket);
        let highlights=.019*sky_band+.046*stripe+.118*fresnel+.138*pow(shiny,42.);
        return (i.c*(1.+grain*.09)+sky*highlights+vec3f(.031*bead))*part*room;
    }
    if tag==70u {
        // Fallback reflection at the edge of vision while the render
        // targets belong to the saloon displays.
        let rim=min(min(i.uv.x,1.-i.uv.x),min(i.uv.y,1.-i.uv.y)*1.86);
        let shade=smoothstep(.005,.029,rim);
        let glass=mix(vec3f(.105,.097,.083),sky*.38,1.-i.uv.y);
        return mix(i.c,glass,shade)*room;
    }
    if tag==71u {
        // Polished grab bar under the right switch panel. The window
        // reflection wraps along it as the seated eye moves.
        let stripe=1.-smoothstep(.018,.161,abs(reflection.y-.31));
        let skyline=smoothstep(.011,.361,reflection.y)*(1.-smoothstep(.37,.69,reflection.y));
        // Two diagonal yarns in the lacquer. At road-view distance
        // their pitch is subpixel and reads only as a dark tube.
        let k=vec2f(p.z-p.x*.447,p.y-.32*p.x);
        let weave=cos(2390.*(k.x+k.y))*cos(2390.*(k.x-k.y));
        let twill=weave*(1.-smoothstep(.00046,.00174,footprint));
        let lacquer=vec3f(.018,.016,.017)*(1.+grain*.052+.4*twill);
        // The bar sits under the projecting ledge. Most of the window
        // misses the clear coat. The narrow light across it breaks at
        // the yarns on a closer glance down at the door controls.
        let glint=.021*pow(shiny,72.)+.036*stripe+.016*skyline+.014*fresnel;
        return lacquer*room+glint*(sky*day+warm*.39*cabin)*(1.+.47*twill);
    }
    if tag==229u || tag==230u {
        // Rolled dashboard return, continuous up to the rubber glass seal.
        let ledge=tag==230u;
        let y=select(p.y+.181,p.y+.464,ledge);
        let under=smoothstep(-.137,.005,y);
        let grain2=tram_noise(vec2f(p.x*514.,p.y*317.+p.z*517.))-.5;
        let fleck=grain2*(1.-smoothstep(.0008,.0032,footprint));
        let blue=select(vec3f(.04,.053,.064),vec3f(.115,.143,.163),ledge);
        let strip=.021*max(n.y,0.)+.084*pow(shiny,19.)+.027*fresnel;
        let contact=1.-.73*smoothstep(.689,.918,p.x);
        var pad=select(.68+.32*under,contact,ledge);
        var bounce=vec3f(0.);
        if ledge {
            // The rounded foot and the curved overhang of the APEX end
            // meet the grey shelf. Use its local frame on the shelf only.
            let d=p.xz-vec2f(.5698,.7046);
            let q=vec2f(dot(d,vec2f(.514819,.857299)),dot(d,vec2f(-.857299,.514819)));
            let span=clamp(q.y,-.19,.12);
            let foot=length(q-vec2f(.036,span))-.0315;
            let wing=length((q-vec2f(.084,.159))*vec2f(.59,1.));
            pad*=mix(.21,1.,smoothstep(-.003,.033,foot))*(.62+.38*smoothstep(.011,.118,wing));
            bounce=vec3f(.041,.003,.001)*(1.-smoothstep(.0,.105,wing))*max(n.y,0.);
        }
        return room*pad*(blue*(.81+.16*under+.095*fleck+.079*grain)+sky*strip+bounce);
    }
    if tag==228u {
        // Moulded aisle arm. UVs follow the axis of the hinged pad.
        let q=i.uv;
        let tip=smoothstep(.381,.393,q.y);
        let join=1.-smoothstep(.00046,.00173,abs(q.y-.391));
        let tube=abs(q.x)+tip*.007;
        let pipe=1.-smoothstep(.0006,.0023,abs(tube-.0207));
        let line=1.-smoothstep(.0007,.0019,abs(tube-.0185));
        let up=-i.facet.x-.154-.02*q.y;
        let lid=smoothstep(.005,.028,up);
        let welt=1.-smoothstep(.00064,.00148,abs(up+.011));
        let leather=tram_noise(vec2f(q.x*589.+up*326.,q.y*321.))-.5;
        let body=mix(vec3f(.053,.056,.055),vec3f(.079,.081,.082),lid);
        let satin=body*(1.-.76*tip+.21*grain+.24*leather);
        let gloss=.004+.029*fresnel+.044*pow(shiny,29.);
        return (satin+gloss*sky)*room*(1.+.26*pipe-.43*line-.73*join-.57*welt);
    }
    if tag==87u || tag==89u {
        // The printed centre insert folds over the front of the pan
        // and over the headrest. The rear remains dark, with a tighter
        // weave at the sewn edge than on the blue-grey bolsters.
        let pan=tag==89u;
        let u=p.z;
        let y=p.y-i.facet.x;
        let cap=y+.44*u*u+.54*(p.x+.28);
        let x=select(cap,p.x+1.24*u*u-.64*max(0.,-.53-y),pan);
        let crown=select(smoothstep(-.032,.04,y),0.,pan);
        let width=.14-crown*.053;
        let hem=abs(u)-width;
        let rolloff=1.-smoothstep(.00037,.0018,footprint);
        let pile=cos(u*3725.+x*96.)*cos(x*4430.)*rolloff;
        let warp=cos(u*1326.)*(1.-smoothstep(.0012,.0038,footprint));
        let cords=cos(u*713.)*(1.-smoothstep(.0022,.0052,footprint));
        let grain2=tram_noise(vec2f(u*517.+x*25.,x*388.))-.5;
        let binding=1.-smoothstep(.0006,.0023,abs(hem-.009));
        let stripe=1.-smoothstep(.0013,.0033,abs(hem+.006));
        let nap=.90+.19*pile+.23*grain+.076*warp+.27*grain2;
        let face=select(smoothstep(-.301,-.259,p.x-.4*u*u),1.,pan);
        let accent=1.-smoothstep(-.004,.003,hem+.016);
        let twill=vec3f(.18,.149,.301)*(.84+.19*cords+.14*warp);
        var yarn=mix(vec3f(.092,.102,.136),twill,1.-smoothstep(-.001,.001,hem));
        let pitch=mix(.049,.074,crown);
        // In the rear sight line the last red bar rolls over the crown
        // and disappears behind the seam. The rear backing is unprinted.
        let bands=fract((x+.001-.023*crown)/pitch);
        let print=(1.-smoothstep(.209,.251,abs(bands-.5)))*accent;
        let amber=1.-smoothstep(.012,.014,abs(u-.004));
        let colours=mix(vec3f(.523,.001,.006),vec3f(.749,.157,.003),amber);
        let tip=1.-smoothstep(.083,.090,abs(u));
        yarn=mix(yarn,colours*(.29+.71*tip),print);
        let seam=1.-smoothstep(.0006,.0023,abs(hem));
        yarn*=1.-seam*.65-.23*binding+.41*stripe;
        let insert=clamp(face+crown*.18*smoothstep(-.318,-.283,p.x),0.,1.);
        yarn=mix(vec3f(.026,.029,.037),yarn,insert);
        if !pan {
            // Violet woven shoulder facing, with a bound joint at the
            // dark rear shell. The seam follows the curved shoulder.
            let shoulder=smoothstep(.147,.184,abs(u))*(1.-crown);
            let along=p.x-.38*u*u+.270;
            let front=smoothstep(-.004,.003,along);
            let join=1.-smoothstep(.0008,.0027,abs(along));
            let cloth=vec3f(.122,.102,.195)*(.94+.09*cords);
            yarn=mix(yarn,mix(vec3f(.037,.042,.047),cloth,front),shoulder);
            yarn*=1.-.52*join*shoulder;
        }
        let fuzz=sky*(.01+.038*fresnel+.016*max(n.y,0.));
        let back=(.32+.17*smoothstep(-.15,.88,n.y))*
            (1.-.84*crown*(1.-smoothstep(-.285,-.224,p.x)));
        let shade=select(back,
            (.49+.51*smoothstep(-.14,.097,p.x))*(1.-.67*smoothstep(.211,.259,abs(u))),pan);
        return room*shade*(yarn*nap+fuzz);
    }
    if tag==52u {
        let q=p.xy-vec2f(-.064,-.801);
        let edge=1.-smoothstep(.20,.268,abs(q.x));
        let kick=select(0.,1.,p.y< -1.01 && p.z<1.50);
        let ribs=(.5+.5*cos(p.y*703.))*(1.-smoothstep(.002,.006,footprint));
        let pads=length(vec2f(abs(p.x+.1625)-.0925,p.y+.64));
        let shade=.6+.4*smoothstep(.021,.071,pads);
        let metal=select(.017,.153,i.c.x>.255);
        let gloss=sky*day*(.013+.09*fresnel+metal*pow(shiny,29.));
        let ambient=.68+.32*edge-.24*kick*ribs;
        return (i.c*(1.+grain*.07)*ambient*room+gloss)*shade;
    }
    if tag==96u {
        // Pair of opposed door chevrons engraved in the amber plunger.
        let q=abs((p.xy-vec2f(-.385,-.369))/.019);
        let mark=max(abs(q.x+.86*q.y-.686)-.11,q.y-.442);
        let icon=1.-smoothstep(-.044,.061,mark);
        let lit=(i.settings.w&8388608u)!=0u;
        let light=select(.012,.43,lit)+select(0.,.26,slot==104u);
        return (i.c*(room+light)+sky*day*(.086*pow(shiny,31.)+.043*fresnel))*(1.-.94*icon);
    }
    if tag==86u || tag==231u {
        // Satin plungers on the side and back of the right grab.
        let glint=pow(shiny,38.)*.15+.31*fresnel+.55*max(n.y,0.);
        return room*(.39+glint)*(vec3f(.207,.22,.236)+.42*i.c);
    }
    if tag==53u || tag==72u {
        let sheen=smoothstep(.04,.44,reflection.y);
        return (i.c*(.18+.32*sheen)+sky*(.012+.061*fresnel+.066*pow(shiny,51.)))*room;
    }
    if tag==73u {
        // Ribbed rubber mat under the side window, distinct from the
        // concentric knurl on the moving bell and sand plungers.
        let inset=min(edge.x*2.,edge.y);
        let grain_line=.5+.5*cos(p.z*1070.);
        let filtered=mix(grain_line,.5,smoothstep(.001,.004,footprint));
        let lip=smoothstep(.013,.023,inset)*(1.-smoothstep(.023,.037,inset));
        let mat=vec3f(.006,.008,.009)*(.84+.38*filtered+grain*.061);
        return (mat+sky*(.022*lip+.012*fresnel+.015*pow(shiny,11.)))*room;
    }
    if tag==12u {
        if r>1.{discard;}
        let band=.08+.27*smoothstep(.74,.97,r);
        let knurl=cos(r*29.)*(1.-smoothstep(.067,.23,pixel));
        return (vec3f(.031+band*.12+knurl*.012)+sky*band*.08)*room;
    }
    if tag==19u {
        let rib=abs(fract(film.x*23.)-.5);
        let comb=.05+.71*smoothstep(.14,.28,rib);
        return (i.c+vec3f(.083))*room*comb;
    }
    if tag==14u {
        // Contact shadows at the roller, the end of the pen and the sheet.
        let z=abs(p.z);
        let recess=length(max(abs(p.xz-vec2f(.588,-.353))-vec2f(.077,.037),vec2f(0.)));
        let pen=p.xz-vec2f(.651,-.535);
        let barrel=dot(pen,vec2f(.739,.674));
        let lateral=dot(pen,vec2f(.674,-.739));
        let cap=length(vec2f(lateral,max(0.,abs(barrel)-.069)));
        let side=mix(.37,1.,smoothstep(.30,.39,z));
        let under=p.x+max(0.,z-.412)*1.09;
        let lip=1.-.911*smoothstep(.596,.876,under);
        let rear=p.x-(.326+(z-.36)*(.15+.704*(z-.36)));
        let gap=smoothstep(-.012,-.0006,rear)*(1.-smoothstep(.0,.0013,rear));
        let cover=p.z<0. && i.c.r<.03;
        let ledge=select(0.,gap,p.z<0.&&z<.726);
        let ao=(.31+.69*smoothstep(0.,.043,recess))*(.13+.87*smoothstep(.002,.014,cap));
        let brushed=tram_noise(p.xz*vec2f(196.,9.));
        let glow=.057*exp(-abs(p.z+.643+.21*p.x)*11.)*day;
        let hand=length((p.xz-vec2f(.452,-.502))*vec2f(.86,1.35));
        let polish=.026*(1.-smoothstep(.04,.196,hand));
        let lines=.31*(1.-smoothstep(.316,.43,brushed))*(1.-smoothstep(.12,.27,hand));
        let wipe=tram_noise((p.xz+vec2f(.032*p.z,.018*p.x))*vec2f(53.,122.));
        let glint=polish*abs(.35+.45*grain+lines+wipe*.27);
        let dark=1.-.26*smoothstep(.427,.617,p.x)*(1.-smoothstep(.36,.622,z));
        let window=1.-smoothstep(.0,.193,abs(p.z+.544-.064*reflection.y));
        let brushed_out=window*(.19+.81*smoothstep(.13,.5,p.x));
        let roller=1.-smoothstep(.0,.117,length((p.xz-vec2f(.336,-.442))*vec2f(1.12,1.91)));
        let cap_colour=vec3f(.037,.0003,.0009)*(1.-smoothstep(.005,.021,cap));
        let light=sky*(glint+.062*brushed_out)*(1.-roller*.74);
        let sheen=sky*(.43*glow)+day*(light+cap_colour)+warm*cabin*.013;
        let contact=1.-.66*ledge;
        var finish=i.c*(1.+grain*.091+brushed*.051)*room+sheen;
        if cover {
            // Light type and two narrow abrasion arcs on the removable sheet.
            let uv=vec2f(p.z+.601,.466-p.x)*2210.+vec2f(94.,19.5);
            let ink=cab_tile(vec2f(1270.,274.),uv,vec2f(188.,39.),
                clamp(log2(max(.01,footprint*2210.)),0.,2.2));
            let rub=length(p.xz-vec2f(.418,-.394));
            let scuff=1.-smoothstep(.0001,.0011+.5*footprint,min(abs(rub-.152),abs(rub-.157)));
            let wear=scuff*max(0.,.019-.028*brushed)*smoothstep(.435,.476,p.x);
            finish=finish*(.73+.24*smoothstep(.35,.52,p.x))+
                room*(.84*ink+wear);
        }
        return finish*side*max(lip,.22)*ao*dark*contact;
    }
    // Four frosted lenses behind recessed annular reflectors. At half light
    // use only the centre pair. The aisle is on the right of the driver's seat.
    if tag==55u {
        if r>1. {discard;}
        let centre=abs(p.z-.075)<.145;
        let lit=lamp==2. || (lamp==1. && centre) || (lamp==3. && p.z>.241);
        let rim=1.-.63*smoothstep(.82,1.,r);
        let sky_line=smoothstep(.009,.17,d.y+(p.z-.075)*d.x);
        let ribs=.5+.5*cos(r*70.);
        let lamp_glass=vec3f(.199,.142,.118)*room+day*(.026*sky_line+.012*grain+.003*ribs);
        let diffuser=(1.34-.72*r*r+.036*ribs)*vec3f(1.,.839,.642);
        return (lamp_glass+select(vec3f(0.),diffuser,lit))*rim;
    }
    if tag==77u {
        // Curved stamped bezel. The inner and outer lips reflect the
        // darker ceiling before the bright wall of the cab. The left
        // window is closer and the two inner rings pick up the red hood.
        let z=p.z-.075;
        let arc=i.uv*2.-1.;
        let az=arc.x*sign(z);
        let radial=i.facet.x-.026;
        let seam=arc.y-az*(.19+abs(z)*.86)+.34*reflection.y;
        let wall=smoothstep(.124,.213,abs(z));
        let window=smoothstep(.21,.56,abs(az))*wall;
        let ceiling=vec3f(.016,.012,.014);
        let red=vec3f(.66,.071,.085)+vec3f(.19,.109,.094)*smoothstep(.41,.97,az);
        let chrome=mix(ceiling,red,smoothstep(-.19,-.13,seam));
        let outside=mix(vec3f(.36,.347,.279),vec3f(.514,.51,.493),smoothstep(-.28,.27,z));
        let band=1.-smoothstep(.032,.096,abs(seam+.24));
        let edge=pow(1.-min(1.,abs(dot(v,n))),3.);
        let glint=band*.2+edge*.15+.48*pow(shiny,72.);
        let return_lip=1.-.48*smoothstep(.0029,.005,abs(radial));
        let pillar=1.-.61*(1.-smoothstep(.024,.125,abs(seam+.48)));
        let polish=.80+.23*smoothstep(-.64,.62,reflection.y)+.07*grain;
        let colour=mix(chrome,outside,window)*polish*pillar+sky*glint;
        let pin=select(0.,1.-smoothstep(.018,.051,abs(arc.x+.62)),arc.y>.6 && wall>.5);
        let gasket=return_lip*(1.-.45*pin);
        return colour*(.048+.74*day+.24*cabin)*gasket;
    }
    if tag==74u || tag==75u || tag==76u || tag==78u {
        let q=abs(i.uv);
        let ridge=pow(1.-min(1.,abs(dot(n,v))),2.);
        let polish=.017*ridge+.011*pow(shiny,20.);
        if tag==76u {
            let frame=min(.129-q.x,.1045-q.y);
            let edge=smoothstep(0.,.004,frame);
            let inside=max(q.x-.114,q.y-.080);
            let inset=.41+.59*smoothstep(0.,.006,inside);
            return vec3f(.012,.012,.014)*room*edge*inset+sky*day*polish*.36;
        }
        let recess=max(abs(q.x-.145)-.129,abs(i.uv.y+.026)-.1045);
        let lower=tag==74u;
        let upper=tag==75u;
        let aperture=length(vec2f(min(abs(q.x-.226),abs(q.x-.093)),i.uv.y-.004));
        let seal=select(1.,.43+.57*smoothstep(.031,.039,aperture),upper);
        let socket=select(1.,.31+.69*smoothstep(-.002,.012,recess),lower);
        let in_shade=1.-.45*smoothstep(.05,.156,i.uv.y);
        let fin=abs(q.x-.145)-.129;
        let divider=select(1.,.55+.45*smoothstep(.0,.014,abs(fin)),lower && i.uv.y>.04);
        let hood=seal*socket*divider*in_shade;
        // The valance sits under the cab roof. Keep the paint in deep
        // shade even with a bright sky pouring in through the windscreen.
        let red=vec3f(.39,.010,.011)*(.89-1.10*i.uv.y+.053*grain);
        let tint=sky*day*(.003+polish)+warm*cabin*.009;
        return (red*room*.66+tint)*hood;
    }
    if tag==56u {return vec3f(.003,.005,.009)+sky*(.011+.054*fresnel)*day;}
    if tag==54u || tag==57u {return rack_surface(i,tag,lod,room,slot);}
    if tag==58u {
        let rim=1.-smoothstep(.056,.118,min(edge.x,edge.y));
        let glint=smoothstep(.57,.77,film.x-.33*film.y);
        return room*(vec3f(.146,.006,.003)+sky*(.36*rim+glint*.056+fresnel*.14));
    }
    if tag==10u {
        if i.c.x>.4 {
            // Light-coloured casing with three shallow vents below the grille.
            let q=i.uv;
            let y=round((q.y-.315)/.008);
            let d=abs(q.y-.315-y*.008);
            let mask=select(0.,1.,y>=0. && y<=2.);
            let slot=mask*(1.-smoothstep(.0012,.0027,d))*(1.-smoothstep(.015,.021,abs(q.x)));
            let seam=1.-smoothstep(.0005,.0017,abs(abs(q.x)-.038));
            let rub=pow(shiny,36.)*.21+.047*fresnel+.026*grain;
            return room*(i.c+sky*rub)*(.91-.53*slot-.27*seam);
        }
        if i.c.x>.18 {
            // Perforated receiver caps. UVs follow the two flat grilles.
            let xy=i.uv-.5;
            if length(xy)> .5 {discard;}
            let hole=length(fract(xy*vec2f(11.,8.))-.5);
            return room*vec3f(.006+.038*smoothstep(.18,.37,hole))*(1.-.78*length(xy));
        }
        if i.c.x>.1 {
            let digit=i.settings.z>>28u;
            let light=red_segment((i.uv-.5)*vec2f(25.,34.),digit);
            let frame=vec3f(.028,.009,.009)*room+sky*day*.014*fresnel;
            return frame+select(vec3f(0.),light,digit!=0u);
        }
        let thumb=smoothstep(.135,.182,i.uv.y)*(1.-smoothstep(.208,.247,i.uv.y));
        let rub=thumb*(1.-smoothstep(.01,.024,abs(i.uv.x)));
        let glint=pow(shiny,47.)*.093+.026*fresnel+.007*grain;
        return (.026+rub*.022+glint*sky)*room;
    }
    if tag==59u {
        // Recessed oval microphone grille with a raised, dark edge.
        let xy=2.*(i.uv-.5);
        let rim=length(xy);
        if rim>1.{discard;}
        let grille=length(fract(i.uv*vec2f(17.,15.))-.5);
        let rib=cos(xy.y*39.)*.013;
        return room*vec3f(.008+(.037+rib)*smoothstep(.21,.32,grille)+.092*smoothstep(.84,.91,rim));
    }
    if tag==60u {
        // Pitch in the relaxed cord, parameterised by arc length. Lifting
        // the receiver stretches the winding instead of sliding its ribs.
        let turns=i.uv.x*246.+i.uv.y;
        let rib=.5+.5*cos(turns*6.283185);
        let detail=1.-smoothstep(.0014,.005,footprint);
        let sheen=.011+.09*pow(shiny,41.)+.03*fresnel;
        return room*vec3f(.006+.019*mix(.5,rib,detail)+sheen*mix(.18,rib*rib,detail));
    }
    if tag==98u {
        // Speckled anti-slip surface under the adjustable footboard.
        let m=tram_noise(p.xz*461.)-.5;
        let grit=m*(1.-smoothstep(.0012,.0042,footprint));
        let base=vec3f(.194,.198,.203)*(.93+.27*grain+.36*grit);
        let seat=length(max(abs(p.xz-vec2f(-.053,0.))-vec2f(.199,.211),vec2f(0.)));
        let plate=length(max(abs(p.xz-vec2f(.621,0.))-vec2f(.277,.325),vec2f(0.)));
        let ao=.29+.71*smoothstep(0.,.12,min(seat,plate));
        return base*ao*room*(.63+.34*smoothstep(.03,.61,p.z));
    }
    if tag==95u {
        // Warm brass and cool nickel pick up the shelving and side light.
        let glint=smoothstep(.018,.19,reflection.y+.6*reflection.z);
        let edge=pow(shiny,42.);
        let coat=select(.16,.88,p.z>0.);
        let metal=i.c*(coat+.92*glint+.29*fresnel+.066*grain);
        return room*metal+sky*(.27*edge+.08*glint*day);
    }
    if tag==99u {
        let q=p.zy;
        let recess=length(vec2f(abs(q.x)-.198,q.y+.788));
        let seam=smoothstep(.26,.316,abs(q.x));
        let hair=tram_noise(q*vec2f(2361.,32.))-.5;
        let steel=vec3f(.263,.252,.21)*(1.+hair*.22+grain*.14);
        let window=.16*(1.-smoothstep(.007,.178,abs(q.x+.162+.24*reflection.y)));
        let shadow=.43+.53*smoothstep(.0,.041,recess);
        let well=.25+.26*smoothstep(-.21,.19,q.x)*smoothstep(-.917,-.679,q.y);
        return room*(steel+window*sky+.14*fresnel)*(.82-.55*seam)*shadow*well;
    }
    if tag==9u && n.y<=.55 {
        let roll=smoothstep(-.968,-.949,p.y);
        return (vec3f(.056,.057,.058)+sky*(.18*fresnel+.13*roll))*room;
    }
    if tag==9u && n.y>.55 {
        // Four parallel ribs per diamond, with alternate groups turned
        // through a right angle. Filter to the mean beyond the pedals.
        let q=vec2f(p.x+p.z,p.z-p.x)*12.;
        let cell=floor(q+.5);
        let d0=fract(q+.5)-.5;
        let d=select(d0,d0.yx,fract((cell.x+cell.y)*.5)>.1);
        let along=d.x-.035*d.y;
        let pitch=(d.y+.27)/.135;
        let across=fract(pitch)-.5;
        let rib=length(vec2f(along*3.48,across*2.99));
        let high=(1.-smoothstep(.59,.99,rib))*(1.-smoothstep(.223,.26,abs(d.y)));
        // The lit side of a rolled rib changes as the eye moves over
        // the shelf. Keep the opposite edge in relief in low sun.
        let side=select(1.,-1.,fract((cell.x+cell.y)*.5)>.1);
        let glint=high*(.062-.063*along-(.221+.149*side*reflection.z)*across);
        let tread=mix(glint,.007,smoothstep(.0014,.006,footprint));
        let pedal=length(vec2f((p.x-.825)/cos(.164),abs(p.z-.058)-.149));
        let ao=(.24+.76*smoothstep(.021,.069,pedal))*(1.-smoothstep(.242,.36,abs(p.z))*.77)
              *(1.-smoothstep(.801,.988,p.x)*.69);
        let wear=1.-smoothstep(.025,.205,pedal);
        let polish=.55+.65*wear+grain*.061;
        let patina=tram_noise(p.xz*vec2f(13.,23.));
        let iron=vec3f(.043,.042,.039)*(.74+grain*.32+patina*.47);
        let band=.047*exp(-abs(p.z+.127-.089*p.x+.13*reflection.z)*9.);
        let edge=1.-smoothstep(.001,.006,abs(p.x-.352));
        let scuff=.031*wear+.069*edge+.016*tram_noise(p.xz*vec2f(51.,231.));
        let shade=.64+.36*smoothstep(-.19,.25,p.z);
        return (iron+sky*(band+scuff)*shade+vec3f(max(-.013,tread)*polish*2.07))*room*ao;
    }
    if tag==81u {
        // Toe board, folded edge just above the guides and screw line.
        let height=-p.y;
        let ledge=smoothstep(.504,.611,height)*(1.-smoothstep(.624,.695,height));
        let rib=1.-smoothstep(.001,.004,abs(height-.637));
        let corners=smoothstep(.229,.356,abs(p.z));
        let shade=(.74+.37*ledge-.51*corners)*(1.-smoothstep(.719,1.22,height)*.72);
        let rub=tram_noise(p.zy*vec2f(53.,126.));
        // The pale cross panel on 9326 goes into shadow below the lip.
        // Leave the return below the stainless sheet in deep shade.
        let enamel=vec3f(.251,.284,.272)*(.95+grain*.05+rub*.061);
        let paint=mix(enamel,vec3f(.028,.031,.034),smoothstep(.66,.704,height));
        return (paint+sky*(.006*fresnel+.012*ledge+.021*rib))*room*shade*.42;
    }
    if tag==82u {
        // Cool pale lacquered steel under the shelves. Window and hatch
        // shadows fade towards the floor, away from the silver latches.
        let right=p.z>0.;
        let lip=select(.47,.515,right);
        let wall=smoothstep(lip-.04,lip+.126,-p.y);
        let depth=1.-smoothstep(.47,1.21,-p.y)*.5;
        let centre=select(vec2f(.592,-.61),vec2f(.630,-.692),right);
        let size=select(vec2f(.044,.059),vec2f(.056,.118),right);
        let socket=length(max(abs(p.xy-centre)-size,vec2f(0.)));
        let vent=length(p.xy-vec2f(.774,-.57));
        let lock=select(vec2f(.477,-.598),vec2f(.581,-.557),right);
        let latch=max(length(p.xy-lock)-.015,0.);
        let ao=.38+.62*smoothstep(.001,.017,min(min(socket,latch),vent-.055));
        let strip=1.-smoothstep(.67,.94,p.x)*.67;
        if p.z>.42 {
            let collar=length(vec2f(p.y+.557,min(abs(p.z-.861),abs(p.z-.934))));
            let seam=(.32+.68*smoothstep(.012,.033,collar))*(.54+.46*wall);
            let sill=1.-.65*smoothstep(.627,.89,-p.y);
            return vec3f(.474,.529,.517)*room*seam*sill*(1.+grain*.059);
        }
        let bounce=select(.76,.98,right)*(.51+.49*wall)*strip*depth*ao;
        let enamel=vec3f(.29,.354,.358)*(1.+grain*.031);
        let gloss=sky*(.016*fresnel+.012*pow(shiny,29.));
        return (enamel+gloss)*room*bounce;
    }
    if tag==83u || tag==84u {
        // Slotted nickel quarter-turn locks and the brass pivot insert.
        if r>1.{discard;}
        let brass=tag==84u;
        let key=vec2f(.931,-.365);
        let ray=vec2f(dot(d,key),dot(d,vec2f(-key.y,key.x)));
        let slot=select(max(abs(ray.y)*5.,abs(ray.x)),max(abs(ray.y)*1.25,abs(ray.x)*6.),brass);
        let groove=1.-smoothstep(.27,.44+pixel*.41,slot);
        let turned=abs(dot(d,vec2f(.64,.768)));
        let bevel=smoothstep(.49,.67,r)*(1.-smoothstep(.70,.80,r));
        let rim=select(smoothstep(.80,.89,r),smoothstep(.60,.71,r),brass);
        let specular=.25+.42*turned-.24*d.y+.54*bevel+.05*grain;
        let metal=select(vec3f(.592,.644,.716),vec3f(.604,.393,.176),brass);
        let seal=vec3f(.007,.009,.012)+sky*.092*smoothstep(.85,1.,r)*turned;
        return mix(metal*specular,seal,max(groove,rim))*room;
    }
    if tag==85u {
        let sheen=1.-smoothstep(.008,.127,abs(reflection.y-.481));
        let rim=pow(1.-clamp(dot(n,v),0.,1.),4.);
        let rel=p.xz-vec2f(.651,-.535);
        let at=dot(rel,vec2f(.739,.674));
        let perpendicular=dot(rel,vec2f(.674,-.739));
        let seam=1.-smoothstep(.00025,.00145,abs(at+.0132));
        let lettering=step(abs(at+.038),.014)*step(abs(perpendicular+.0036),.0015);
        let print=lettering*(.32+.34*cos(at*1680.))*(1.-smoothstep(.0007,.00186,footprint));
        return ((vec3f(.533,.009,.021)+sky*(.167*sheen+.049*rim+.071*pow(shiny,23.)))*
            (1.-.49*seam)+vec3f(print))*room;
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
    if tag==6u {
        // Rolled red lacquer. A skylight reflected in the clear coat
        // does not get multiplied by a second dose of direct sun.
        // Keep a thin highlight along the curved shoulder and a dark
        // return under the lip, as seen from behind the seat in U7.
        let up=reflection.y;
        let window=smoothstep(.07,.53,up)*(1.-smoothstep(.58,.93,up));
        let strip=1.-smoothstep(.011,.058,abs(up-.36));
        let clear=.008+.018*window+.082*strip+.105*fresnel;
        let curve=.45+.55*smoothstep(-.76,.39,n.y);
        let pigment=i.c*vec3f(.614,.55,.72)*curve*(1.+grain*.045);
        let glint=pow(shiny,82.);
        return pigment*room+(sky*day+warm*cabin)*clear+direct*.213*glint;
    }
    let polished=tag==79u;
    let rough=select(select(.2,.31,vinyl),.12,polished);
    let strength=select(select(.045,.047,vinyl),.181,polished);
    let spec=pow(shiny,1./(rough*rough));
    let gloss=strength*(spec+.55*fresnel+.24*smoothstep(.14,.81,reflection.y));
    let ao=select(1.,.56+.44*smoothstep(-.31,.27,n.y),vinyl);
    let nick=tram_noise(vec2f((p.z+.277*p.y)*362.,p.x*102.));
    let line=1.-smoothstep(.019,.063,abs(reflection.y-.36));
    let clearcoat=select(0.,.019*smoothstep(.02,.84,reflection.y)+.016*pow(shiny,7.)+.087*line,polished);
    let bump=select(grain*rough*.54,.047*grain+.077*nick,vinyl);
    let base=select(i.c,i.c*vec3f(.695,.55,.72),polished);
    let surface=base*(1.+bump)+sky*clearcoat*day;
    return (surface*room+sky*gloss*day+warm*gloss*cabin+
        direct*gloss*select(.26,.91,polished))*ao;
}
