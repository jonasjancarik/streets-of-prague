// What each finish is made of: its own roughness, relief and wear at real scale.
// Codes come from sedanFinish.ts and cabinGeometry.ts; every triangle has one.
// A rough surface leaves the lacquer's mirror (`coat`) and takes a broad lobe instead.
var<private> street_rough:f32=0.;
var<private> street_f0:vec3<f32>=vec3(.04);
// How much of the shared brown road film shows: washed-in grey on black parts, not mud.
var<private> street_grime:f32=1.;
// Cabin linings: no road film, spray or birds.
var<private> street_inside:bool=false;

// Metres across the face, and which local axes they run along.
struct StreetFace {uv:vec2<f32>,u:vec3<f32>,v:vec3<f32>};
fn street_face(p:vec3<f32>,across:f32,up:f32)->StreetFace {
    if abs(across)>.62 {return StreetFace(p.zy,vec3(0.,0.,1.),vec3(0.,1.,0.));}
    if abs(up)>.70 {return StreetFace(p.xz,vec3(1.,0.,0.),vec3(0.,0.,1.));}
    return StreetFace(p.xy,vec3(1.,0.,0.),vec3(0.,1.,0.));
}
// Tilt the normal over noise `pitch` metres apart, by at most about `slope`.
fn street_relief(i:Output,f:StreetFace,n:vec3<f32>,pitch:f32,slope:f32)->vec3<f32> {
    let q=f.uv/pitch;let h=source_car_wear_noise(q);
    let g=vec2(source_car_wear_noise(q+vec2(.35,0.))-h,source_car_wear_noise(q+vec2(0.,.35))-h)*(slope/.35);
    let l=f.u*g.x+f.v*g.y;
    let w=vec3(i.along.x*l.x-i.along.y*l.z,l.y,i.along.y*l.x+i.along.x*l.z);
    return normalize(n-(w-n*dot(w,n)));
}
fn street_opaque(i:Output)->Output {
    var s=street_shape(i);
    let code=round(i.street.w);let p=i.wear_local;
    let step=fwidth(p);let pixel=max(step.x,max(step.y,step.z));
    if i.lit< -.5 || i.plate.x>=0. {return s;}
    let n=normalize(i.normal);let dirt=f32(i.car_area/16u);
    let f=street_face(p,i.street.z,n.y);
    street_inside=abs(i.coat-.065)<.002; // only cabins carry this coat
    if street_inside {street_grime=0.;}
    let bright=dot(i.wear_original,vec3(.30,.59,.11));
    if code== -1. {return street_wheel(i,s,pixel,dirt);}
    if code==0. {street_grime=.4;return s;} // the closed floor under the car
    if code==1. {
        // Lacquer over sprayed metal: faint orange peel. Only silvers, greys and
        // blues have flakes; whites, blacks and strong reds are solid colours.
        let near=1.-smoothstep(.002,.006,pixel);
        if near>0. {s.normal=street_relief(i,f,n,.011,.0055*near);}
        let c=i.color;let high=max(c.r,max(c.g,c.b));let chroma=(high-min(c.r,min(c.g,c.b)))/max(high,.001);
        let metal=smoothstep(.02,.06,high)*(1.-smoothstep(.45,.62,high))*(1.-smoothstep(.55,.8,chroma));
        let fine=metal*(1.-smoothstep(.0004,.0011,pixel));
        if fine>0. {s.color*=1.+fine*(.26*source_car_wear_hash(floor(f.uv/.0009))-.13);}
        return s;
    }
    if code==2. {
        // Plated trim is a mirror; black gloss and door pulls are moulded, so a shade softer.
        s.coat=mix(.72,1.,smoothstep(.02,.20,bright));
        return s;
    }
    if code==3. {
        // Woven seat cloth: threads over and under every 3 mm, a heathered yarn and a
        // fuzzy rim where the pile catches light. No mirror at all.
        let close=1.-smoothstep(.0007,.0022,pixel);
        let q=f.uv/.003;let cell=floor(q);let over=fract((cell.x+cell.y)*.5)*2.;let t=fract(q);
        let thread=mix(sin(t.y*3.1416),sin(t.x*3.1416),over);
        let yarn=source_car_wear_noise(vec2(cell.x*mix(.09,1.,over),cell.y*mix(1.,.09,over)));
        s.color*=mix(1.,(.62+.52*thread)*(.80+.40*yarn),close)*(.90+.20*source_car_wear_noise(f.uv*31.));
        let edge=1.-clamp(abs(dot(n,normalize(camera.eye.xyz-i.world))),0.,1.);
        s.color*=1.+1.1*edge*edge*edge;
        s.coat=0.;street_rough=1.;street_f0=vec3(.022);
        return s;
    }
    if code==4. {
        let cabin=street_inside;if !cabin {street_grime=.30;}
        // Seals and shut lines are authored a cooler black than any plastic; baked
        // shading scales the colour but keeps this ratio.
        let cool=i.wear_original.b/max(i.wear_original.r,.0001);
        if !cabin && cool>1.33 && cool<1.7 {
            // Rubber: dull, greyed with dust, no grain.
            s.color=mix(s.color,vec3(.030,.028,.025),.10+.05*dirt);
            s.coat=0.;street_rough=.86;street_f0=vec3(.036);
            return s;
        }
        // Moulded plastic with a leather grain. Outside, sun and washing fade it unevenly.
        let close=1.-smoothstep(.0005,.0019,pixel);
        if close>0. {
            s.normal=street_relief(i,f,n,select(.0013,.0019,cabin),.36*close);
            s.color*=1.+close*.30*(source_car_wear_noise(f.uv/.0013)-.55);
        }
        let cloud=source_car_wear_noise(f.uv*7.3+vec2(4.7));
        if !cabin {
            let fade=(.10+.07*dirt)*(.45+.55*smoothstep(-.1,.8,n.y))*(.55+.9*cloud);
            s.color=mix(s.color,vec3(.058,.057,.055),clamp(fade,0.,.55));
        }
        s.coat=0.;street_rough=select(.52,.60,cabin)+.13*(cloud-.5);
        return s;
    }
    return s;
}
fn street_wheel(i:Output,shaped:Output,pixel:f32,dirt:f32)->Output {
    var s=shaped;let w=i.street.xyz;let r=length(w.xy);let turn=atan2(w.y,w.x);
    let front=select(.72,1.,i.wear_local.x>0.);
    street_grime=.35;
    if r<.75 {
        // Satin cast alloy under brake dust, which cakes the hub and the flanks of the
        // spokes and thins towards the turned lip. The front brakes make most of it.
        let face=smoothstep(.04,.31,dot(i.color,vec3(.30,.59,.11)));
        let streak=source_car_wear_noise(vec2(turn*5.5,r*9.));
        let dust=clamp((.16+.085*dirt)*front*(1.15-smoothstep(.36,.66,r))*(.55+.9*streak)*mix(1.5,.85,face),0.,.82);
        let bare=i.color*mix(1.,.94+.12*source_car_wear_noise(vec2(r*140.,turn*2.)),1.-smoothstep(.002,.006,pixel));
        s.color=mix(bare*mix(1.,.42,face),vec3(.034,.026,.020),dust);
        s.coat=.16*face*(1.-dust);
        street_f0=mix(vec3(.04),bare*.92,face)*(1.-.85*dust);
        street_rough=mix(.66,mix(.33,.80,dust),face);
        return s;
    }
    // Tyre: a dull sidewall with fine moulded rings, brown where dried road water
    // stood, and a tread worn smoother and greyer than the shoulders.
    let tread=smoothstep(.955,.985,r)*(1.-smoothstep(.30,.40,abs(w.z)));
    let close=1.-smoothstep(.0012,.004,pixel);
    let rings=1.+.16*close*sin(r*210.)*smoothstep(.80,.83,r)*(1.-smoothstep(.90,.93,r));
    let stain=(.10+.075*dirt)*(.35+.65*source_car_wear_noise(vec2(turn*3.,r*14.)))*smoothstep(.76,.97,r);
    // On the outline of the tyre its colour is carried past the edge, to nothing or below.
    let blocks=clamp(dot(s.color,vec3(1.))/max(dot(i.color,vec3(1.)),.0001),0.,2.);
    s.color=mix(max(i.color,vec3(0.)),vec3(.066,.060,.051),clamp(stain,0.,.6));
    s.color=mix(s.color,vec3(.040,.039,.037),.75*tread)*blocks*rings;
    s.coat=0.;street_f0=vec3(.034);street_rough=mix(.90,.70,tread);
    return s;
}
// Sun and surroundings in a surface too rough for the mirrored street.
fn street_sheen(n:vec3<f32>,v:vec3<f32>,sun:f32)->vec3<f32> {
    if street_rough<=0. {return vec3(0.);}
    let nv=clamp(dot(n,v),0.,1.);let l=light.sun.xyz;let half_way=normalize(l+v);
    let a=street_rough*street_rough;let nh=clamp(dot(n,half_way),0.,1.);let lh=max(dot(l,half_way),.1);
    let d=nh*nh*(a*a-1.)+1.00001;
    let lobe=a*a/(12.566*d*d*max(.1,lh*lh)*(street_rough+.5));
    let direct=light.radiance.xyz*(clamp(dot(n,l),0.,1.)*sun*min(lobe,24.));
    // Split-sum fit for the blurred sky and ground round the car.
    let k=street_rough*vec4(-1.,-.0275,-.572,.022)+vec4(1.,.0425,1.04,-.04);
    let b=min(k.x*k.x,exp2(-9.28*nv))*k.x+k.y;let ab=vec2(-1.04,1.04)*b+k.zw;
    let round_car=mix(light.ground.xyz,light.sky.xyz,smoothstep(-.25-.45*street_rough,.25+.45*street_rough,reflect(-v,n).y));
    return direct*street_f0+round_car*.31831*(street_f0*ab.x+vec3(ab.y));
}
