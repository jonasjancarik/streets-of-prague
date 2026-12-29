// The outer shell takes street reflections. Viewed through the driver's
// windscreen, the reflection is the dim inside of the cab. Work in metres
// on the pane, with a history derived from the exact crank phase rather
// than accumulating screen-space streaks as the vehicle moves.
fn cab_wipe(p:vec2f, state:vec4u)->vec3f {
    let history=state.w;
    let phase=f32(history&1023u)/1023.;
    let previous=(history&1024u)!=0u;
    let idle=f32((history>>11u)&63u)*.1;
    let period=select(1.55,.92,((state.y>>7u)&3u)==3u);
    let at=clamp(p.x/1.049,-.716,.716);
    let crossing=acos(clamp(-asin(at)/.797,-1.,1.))*.15915494;
    let track=p.y-1.221-1.049*sqrt(1.-at*at);
    let blade=max(abs(p.x)-.751,abs(track)-.519);
    let zone=1.-smoothstep(-.006,.006,blade);
    var age=select(10.,idle+period*(crossing+phase),previous);
    if phase>=crossing && phase>0. {
        age=period*(phase-select(crossing,1.-crossing,phase>=1.-crossing));
    }
    let clear=zone*(1.-smoothstep(.06,3.8,age));
    let lip=zone*(1.-smoothstep(.0,.034,age));
    return vec3f(clear,lip,track);
}

// A drop sits on the pane until its weight overcomes surface tension.
// The short run and its thinning tail stay within this droplet's cell.
// Periods divide the day, so the water stays continuous at midnight.
fn cab_beads(p:vec2f, time:f32, water:f32, pixel:f32)->vec2f {
    let tile=floor(p);
    let seed=tram_hash(tile);
    let drift=tram_hash(tile+3.1);
    let slot=tram_hash(tile-8.5);
    let life=fract(slot+time*((1.+floor(3.*seed))/12.));
    let wet=smoothstep(seed,seed+.16,water);
    let travel=.27*smoothstep(.71,.95,life)*smoothstep(.42,.91,drift);
    let centre=vec2f(.19+.62*drift,.51+.27*slot-travel);
    let offset=fract(p)-centre;
    let size=(.036+.091*drift)*(.57+.43*smoothstep(0.,.75,life));
    let q=offset*vec2f(1.,.92-.55*travel)/size;
    let d=length(q);
    let a=clamp(pixel*.57/size,.12,.87);
    let ball=(1.-smoothstep(1.-a,1.+a,d))*smoothstep(0.,.1,life)
        *(1.-smoothstep(.89,1.,life));
    // The thin lens transmits the road through its centre. It has a
    // dark upper rim, a sky line below and a small specular point.
    let rim=1.-smoothstep(.09,.28+.44*a,abs(d-.8));
    let arc=smoothstep(.12,.87,-q.y-.23*q.x);
    let spot=1.-smoothstep(.06,.38+.39*a,length(q-vec2f(-.26,.41)));
    let tail=smoothstep(.05,.21,travel)*(1.-smoothstep(.87,1.,life))
        *(1.-smoothstep(.011,.026+.31*pixel,abs(offset.x)))
        *smoothstep(.10,.18,offset.y)*(1.-smoothstep(travel-.06,travel,offset.y));
    return wet*vec2f(ball*(.35+.59*rim)+.13*tail,
        ball*(.044+.76*arc*rim+.92*spot)+.05*tail);
}

// Project the view ray reflected by the actual curved windscreen back
// into the front section. The light edge follows the seven folds of the
// moulding even when the driver leans back. No extra scene pass or
// screen-space texture. All distances below are in cab coordinates.
fn cab_reflection(i:TramOutput,n:vec3f,v:vec3f,sky:f32,dust:f32)->vec3f {
    let z=normalize(vec3f(-i.forward.z,0.,i.forward.x));
    let reflected=reflect(-v,n);
    let ray=vec3f(dot(i.forward,reflected),dot(cross(z,i.forward),reflected),dot(z,reflected));
    let p=i.local-vec3f(3.935,1.99,-.34);
    let lamp=select(0u,i.settings.y&3u,(i.settings.z&3u)>1u);
    let glow=select(f32(lamp)*.43,.57,lamp==3u);
    // Specular return from daylight entering the left and right side
    // windows. Fade the pillars into a broad penumbra on the laminate.
    let side=select(-.89,1.57,ray.z>=0.);
    let at=abs(side-p.z)/max(.03,abs(ray.z));
    let opening=p.xy+at*ray.xy;
    let reveal=smoothstep(-.86,-.47,opening.x)*(1.-smoothstep(.59,.87,opening.x));
    let sky_band=smoothstep(-.44,-.13,opening.y)*(1.-smoothstep(.47,.78,opening.y));
    let frame=1.-.52*(1.-smoothstep(.015,.074,abs(opening.x-.201)));
    let light=vec3f(.745,.844,.987)*sky*(.011+.023*abs(ray.z));
    var image=light*frame*reveal*sky_band*smoothstep(.04,.22,abs(ray.z));
    if ray.y<-.028 && p.y>-.165-CAB_WINDOW_Y {
        // First intersection at the crown, then one correction for the
        // fall towards the ends. Model both sides of the rolled red lip.
        let ref_y=p.y+.119+CAB_WINDOW_Y;
        let z0=p.z-ray.z*ref_y/ray.y;
        let fall=.029*smoothstep(.13,.72,abs(z0));
        let t=(ref_y+fall)/-ray.y;
        let q=p.xz+t*ray.xz;
        let l=max(-q.y-.162,0.);
        let r=max(q.y-.162,0.);
        let depth=.907-.121*l-.981*max(l-.25,0.)-.06*r
                         -.385*max(r-.126,0.)-.849*max(r-.448,0.);
        let curve=abs(q.x-depth);
        let width=.026+.016*smoothstep(.34,.69,abs(q.y));
        let rim=1.-smoothstep(.008,width+.041,curve);
        let highlight=1.-smoothstep(.003,.018,abs(q.x-depth+.023));
        let ends=1.-smoothstep(.706,.828,abs(q.y));
        let parallax=smoothstep(.0,.08,t)*(1.-smoothstep(1.03,1.56,t));
        let intensity=.022*sky+.009*glow+.0007;
        let tint=vec3f(.91,.033,.052)*rim+vec3f(.193,.139,.129)*highlight;
        image+=tint*ends*parallax*intensity;
    }
    return image*(1.-min(.3,dust));
}

fn cab_glass(i:TramOutput,n:vec3f,v:vec3f,pixel:f32)->vec4f {
    let windshield=i.local.x>4.5;
    let p=select(i.local.xy,i.local.zy,windshield);
    let time=f32(i.settings.x-1u)/60.;
    let front=select(0.,1.,windshield);
    let sky=1.-lamp_frame.control.y;
    let graze=pow(1.-clamp(abs(dot(n,v)),0.,1.),3.);
    let trail=cab_wipe(p,i.settings);
    let rain=clamp(car_environment.control.z,0.,1.);
    let spray=f32(i.settings.w>>17u)*.01*front;
    let glass_heat=(i.settings.z&4u)!=0u;
    let rim=smoothstep(.66,1.10,abs(p.x))+.67*(1.-smoothstep(1.33,1.68,p.y));
    let edge=clamp(rim,0.,1.);
    let clean=trail.x*front;
    let paper=tram_film(i.local,1.);
    let dusty=paper*(1.-clean*.75);
    let indoor=f32((i.settings.y>>9u)&255u)/255.;
    let mist=rain*edge*select(.11,.021,glass_heat)+indoor*(.06+.24*edge);
    let spray_area=1.-smoothstep(.13,.51,abs(abs(p.x)-.33)+.45*abs(p.y-1.91));
    let drops=clamp(rain*1.14+spray_area*smoothstep(0.,.26,spray)*1.6,0.,1.);
    let water=drops*(1.-clean*.988);
    var bead=vec2f(0.);
    if drops>.001 {
        bead=cab_beads(p*25.,time,water,pixel*25.)+.45*cab_beads(p*54.,time,water,pixel*54.);
    }
    let contact=trail.y*drops*front;
    let bands=tram_noise(vec2f(trail.z*210.,p.x*1.3));
    let smear=contact*.16+clean*bands*rain*.031;
    let reflection=vec3f(.041,.052,.059)*(.2+.8*sky)+vec3f(.12,.13,.14)*(edge*rain+dusty)
        +vec3f(.32,.367,.4)*indoor*(.21+.79*sky);
    let gleam=vec3f(.76,.87,1.)*(.105+sky*.96)*(bead.y+.31*contact);
    let opacity=.035+.17*graze+.21*dusty+mist+water*.045+bead.x*.58+smear;
    let a=clamp(opacity,.015,.85);
    var inside=vec3f(0.);
    if windshield {
        inside=cab_reflection(i,n,v,sky,dusty)*(1.-.6*mist);
    }
    return vec4f(reflection+gleam+inside/a,a);
}
