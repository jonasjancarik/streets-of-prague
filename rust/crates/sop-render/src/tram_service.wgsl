struct TramPose{model:mat4x4<f32>,control:u32,surface:u32,caption:u32,aft:u32,text:vec4<f32>};
@group(1) @binding(0) var<storage,read> tram_poses:array<TramPose>;
@group(1) @binding(1) var tram_labels:texture_2d_array<f32>;
@group(1) @binding(2) var tram_sampler:sampler;
@group(1) @binding(3) var cab_ink:texture_2d<f32>;
struct TramOutput {
    @builtin(position) clip:vec4f,
    @location(0) @interpolate(flat) forward:vec3f,
    @location(1) c:vec3f,
    @location(2) world:vec3f,
    @location(3) depth:f32,
    @location(4) uv:vec2f,
    @location(5) glow:f32,
    @location(6) @interpolate(flat) surface:u32,
    @location(7) @interpolate(flat) caption:u32,
    @location(8) local:vec3f,
    @location(9) local_n:vec3f,
    @location(10) @interpolate(flat) settings:vec4u,
    @location(11) facet:vec2f,
};
@vertex fn vs_tram(@location(0)p:vec3f,@location(1)normal:vec4f,@location(2)c:vec3f,
    @location(3)opening:vec3f,@location(4)glow:f32,@location(5)uv0:vec2f,
    @builtin(instance_index)i:u32)->TramOutput {
    let n=normal.xyz;
    let pose=tram_poses[i];
    var o:TramOutput;
    o.surface=pose.surface&7u;
    o.caption=pose.caption;
    o.forward=pose.model[0].xyz;
    o.settings=vec4u(0);
    o.facet=vec2f(0.);
    o.local_n=n;
    o.local=p;
    o.c=c;
    o.glow=glow;
    o.uv=uv0;
    var at=p;
    if o.surface!=7u {
        at+=opening*bitcast<f32>(select(pose.control,pose.aft,p.x<0.));
    }
    if o.surface==1u { o.settings.w=pose.surface>>3u; }
    if o.surface==1u && uv0.x<=-778. {
        o.uv.x=0.;
        if pose.text.y>0. && pose.text.w<511. {
            // Rotate the rigid arms about their pins. Preserve both link
            // lengths and keep the pickup shoe level throughout the stroke.
            let fold=1.-smoothstep(0.,1.,pose.text.w/511.);
            let a=fold*.478;
            let b=-fold*.627;
            let lower=mat2x2f(cos(a),sin(a),-sin(a),cos(a));
            let upper=mat2x2f(cos(b),sin(b),-sin(b),cos(b));
            let pin=vec2f(1.702,3.8188);
            let joint=vec2f(.349,4.6354);
            let elbow=pin+lower*(joint-pin);
            if uv0.x==-779. {
                at=vec3f(pin+lower*(p.xy-pin),p.z);
                o.local_n=vec3f(lower*n.xy,n.z);
            }else if uv0.x==-780. {
                at=vec3f(elbow+upper*(p.xy-joint),p.z);
                o.local_n=vec3f(upper*n.xy,n.z);
            }else{
                let end=vec2f(1.3,5.51);
                at=p+vec3f(elbow+upper*(end-joint)-end,0.);
            }
            o.local=at;
        }
    }
    if o.surface==1u && uv0.x==-776. {
        o.uv.x=0.;
        if o.settings.w!=0u {at=vec3f(0.);}
    }
    if o.surface==1u && uv0.x==-777. {
        // Only marked complete triangles of the original street model.
        o.uv.x=0.;
        if pose.text.y>0. {at=vec3f(0.);}
    }
    if o.surface==1u && pose.text.y>0. {
        // High bit marks ONLY the staffed leading body. Other sections
        // also have a side wall at x = 3.9 m.
        o.settings.z=u32(pose.text.z)|2147483648u;
        let switches=u32(pose.text.y)-1u;
        if p.x>5. && p.y<1.1 && glow>2. {
            let beam=switches&3u;
            o.glow=glow*select(select(f32(beam)*.19,1.,beam==2u),1.48,(switches&4u)!=0u);
            let dir=select(16u,32u,p.z>0.);
            if (switches&(64u|dir))!=0u && fract(pose.text.x*1.35)<.52 && abs(p.z)>.94 {
                o.glow=2.7;
                o.c=vec3f(1.,.254,.016);
            }
        }
    }
    if o.surface==2u && pose.text.y>0. {
        o.settings=vec4u(1u+u32(pose.text.x*60.),u32(pose.text.y)-1u,u32(pose.text.z),u32(pose.text.w));
    }
    if o.surface==7u && glow>=257. {
        // The two half-bays of a body stretch only their window fascia.
        // The last component moves the validator as one piece.
        o.surface=9u;
        at.x+=dot(opening,pose.text.xyz);
        o.local=at;
        o.settings.w=pose.control;
    }
    if o.surface==7u && glow==256. {
        o.surface=8u;
        let seated=(pose.control&16777216u)!=0u;
        at=select(opening,p,seated);
        let width=pose.text.y;
        let height=pose.text.x;
        // Feet stay at floor level in both postures. A seated traveller's
        // pelvis stays on the base, including when their height changes.
        at*=vec3f(width,select(height,1.,seated && p.y<0.),width);
        let lean=select(smoothstep(.86,1.81,at.y),smoothstep(.08,.78,at.y),seated);
        let sway=sin(pose.text.z*1.27)+.48*sin(pose.text.z*2.7);
        let hand=select(1.,.36,seated);
        at.x+=lean*hand*(.006*sway-pose.text.w*.036);
        at.z+=lean*hand*.011*cos(pose.text.z*1.36);
        o.local_n=select(saloon_normal(uv0),n,seated);
        o.settings=vec4u(pose.control,pose.aft,pose.caption,u32(c.x));
        o.c=saloon_cloth(pose,u32(c.x))*c.y;
    }
    if o.surface==7u {
        o.caption=u32(pose.text.z)|(pose.caption&0xff000000u);
        let motion=u32(abs(pose.text.x));
        let pressure=f32(motion>>21u)/7.;
        o.forward=vec3f(f32(motion&2047u)*.05,f32((motion>>11u)&1023u)*.002-1.,pose.text.w);
        if u32(glow)==2u {
            // Fixed APEX display carries fleet, radio state and clock.
            let combined=u32(pose.text.w);
            o.forward=vec3f(f32(motion&16383u),f32(combined>>17u),f32(combined&131071u));
        }
        o.settings=vec4u(pose.caption&0xffffffu,pose.control&0xffffffu,pose.aft&0xffffffu,u32(pose.text.y));
        // WIPER carries the crank as a float, not a row of switches.
        // Match the blinds on the rack and desk even during a full wipe.
        if pose.text.x<0. {o.settings.y=(pose.caption>>24u)<<12u;}
        let indications=pose.surface>>3u;
        o.settings.x|=(indications&255u)<<24u;
        o.settings.w|=((indications>>8u)&255u)<<24u;
        o.settings.y|=((indications>>16u)&31u)<<24u;
        o.settings.z|=(indications>>21u)<<24u;
        o.facet=opening.xy;
        if u32(glow)==1u {
            // The main display has no moving face. Keep its extra
            // counters exact without extending the interpolator list.
            o.facet=vec2f(f32((pose.control>>24u)|((pose.aft>>24u)<<8u)),0.);
        }
        var normal=n;
        at=cab_motion(p,n,opening,pressure,u32(glow),o.caption,o.settings,bitcast<f32>(pose.control));
        if opening.z== -9. {
            // Fixed rack draw. The seat moves as a unit above its gaiter.
            // Keep the weave attached but shade the new local position.
            if u32(glow)==228u {
                let a=-1.54*f32(pose.aft>>24u)/255.;
                let rot=mat2x2f(cos(a),sin(a),-sin(a),cos(a));
                let pin=vec2f(-.154,-.324);
                at=vec3f(pin+rot*(p.xy-pin),p.z);
                normal=vec3f(rot*n.xy,n.z);
            }
            if opening.x>0. && opening.x==f32((o.caption>>17u)&127u) {at.z-=.003*pressure;}
            let lift=(f32((motion>>14u)&127u)-40.)*.001;
            at.y+=lift;
            o.local=at;
            if glow==228. {o.facet.x=p.x;}
            if glow==87. || glow==89. {o.facet.x=lift;}
        }
        if u32(glow)==52u || u32(glow)==97u {
            // Door leaf and its glass share the exact same pivot. The rails
            // and the independent door switch are fixed to the car.
            let fraction=f32((o.settings.w>>8u)&255u)/255.;
            let a=-1.53*smoothstep(0.,1.,fraction);
            let rot=mat2x2f(cos(a),sin(a),-sin(a),cos(a));
            let pin=vec2f(.207,1.567);
            let q=pin+rot*(p.xz-pin);
            at=vec3f(q.x,p.y,q.y);
            let xz=rot*n.xz;
            normal=vec3f(xz.x,n.y,xz.y);
            if u32(glow)==97u {
                // Transparent range of the same desk. Side-pane coordinates
                // stay attached to the glass while the rain and clock run.
                o.surface=10u;
                o.local=p+vec3f(3.935,1.878,-.34);
                o.settings=vec4u(1u+u32(pose.text.w*60.),0u,o.settings.w,0u);
            }
        }
        if u32(glow)==95u {
            // Expected deflection under the current longitudinal effort.
            // Rotate the bows, blades and tabs together around the shank.
            let arm=select(vec2f(.592,-.61),vec2f(.581,-.557),p.z>0.);
            let angle=-.119*o.forward.y;
            let turn=mat2x2f(cos(angle),sin(angle),-sin(angle),cos(angle));
            at=vec3f(arm+turn*(p.xy-arm),p.z);
            normal=vec3f(turn*n.xy,n.z);
        }
        if u32(glow)>=61u && u32(glow)<=63u && (o.settings.y&48u)!=0u {
            // 20° about the upright of the raked panel. 'opening' is the
            // radius from the pivot, weighted by the gaiter's flexibility.
            let axis=vec3f(.029996,.99955,0.);
            let s=select(-.34202,.34202,(o.settings.y&32u)!=0u);
            at+=cross(axis,opening)*s+(dot(opening,axis)*axis-opening)*.0603074;
            normal+=cross(axis,n)*s+(dot(n,axis)*axis-n)*.0603074;
        }
        o.local_n=(pose.model*vec4f(normal,0.)).xyz;
        if o.surface==7u && glow!=1. && glow!=2. {
            // Share the two unused speed/effort components of static
            // surfaces with daylight. The clock stays live on every lamp.
            let side=normalize(pose.model[2].xz);
            o.forward=vec3f(side.y,-side.x,o.forward.z);
        }
    }
    let world=pose.model*vec4f(at,1.);
    o.clip=eye_clip(camera.view_projection,eye_offset(pose.model,at,camera.eye.xyz),camera.eye.xyz);
    o.world=world.xyz;
    o.depth=o.clip.w;
    if o.surface==4u{let num=u32(pose.text.x);let slot=u32(glow);var digit=0u;if slot==0u{digit=num/1000u;}else if slot==1u{digit=(num/100u)%10u;}else if slot==2u{digit=(num/10u)%10u;}else{digit=num%10u;}o.uv.x=(f32(digit)+uv0.x)/10.;}return o;}
fn tram_label(uv:vec2<f32>,layer:u32,surface:u32)->vec4<f32>{var size=vec2(448.,72.);if surface==4u{size=vec2(400.,64.);}if surface==6u{size=vec2(128.,64.);}let coord=(vec2(uv.x,1.-uv.y)*(size-1.)+.5)/vec2(448.,72.);return textureSample(tram_labels,tram_sampler,coord,i32(layer));}
// wear.ts VEHICLE_WEAR, with tramStreet's lower foot/grime on fitted enamel.
fn tram_hash(p:vec2<f32>)->f32{var q=fract(vec3(p.x,p.y,p.x)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
fn tram_noise(p:vec2<f32>)->f32{let i=floor(p);let t=fract(p);let u=t*t*(3.-2.*t);return mix(mix(tram_hash(i),tram_hash(i+vec2(1.,0.)),u.x),mix(tram_hash(i+vec2(0.,1.)),tram_hash(i+1.),u.x),u.y);}
fn tram_wear_values(c0:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32,foot:f32,grime:f32,streak:f32,dust:f32,mottle:f32)->vec3<f32>{let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);let m=tram_noise(q*1.6+3.1)*.65+mix(.5,tram_noise(q*4.3+7.7),fine)*.35;var c=c0*(1.+mottle*(m-.5)*2.);let s=tram_noise(vec2(along*9.,p.y*.7+along*.3));c=mix(c,vec3(.1,.095,.085),streak*.6*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(.5+m));let edge=(tram_noise(vec2(along*3.5,1.7))-.5)*foot*.6;let g=(1.-smoothstep(0.,max(foot,.001),p.y-edge))*(1.-.7*smoothstep(.6,.95,n.y));c=mix(c,vec3(.15,.125,.09),g*grime*.85*(.7+.6*m));let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,tram_noise(p.xz*1.9+5.3),fine));return mix(c0,(mix(c,vec3(.27,.24,.195),d*dust*.5)),select(1.,0.,light.sun.w>.5));}
fn tram_wear(c0:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32,foot:f32,grime:f32)->vec3<f32>{return tram_wear_values(c0,p,n,fine,foot,grime,.35,.45,.08);}
// webgpu/wear.ts uses the actual camera-facing triangle after the model
// transform. Retain the shading normal if f32 map coordinates coincide.
fn transport_face(world:vec3<f32>,fallback:vec3<f32>)->vec3<f32>{
 let geometric=cross(dpdx(world),dpdy(world));
 let length2=dot(geometric,geometric);
 var face=fallback;
 if length2>0. && length2<=bitcast<f32>(0x7f7fffffu){face=normalize(geometric);}
 return face*select(1.,-1.,dot(face,camera.eye.xyz-world)<0.);
}
fn transport_glass(c:vec3<f32>)->bool{return dot(c,vec3(.3,.59,.11))<.04&&c.b>c.r*1.2;}

@fragment fn fs_tram(i:TramOutput,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{var n=normalize(tram_turn(i.forward,i.local_n));if !front{n=-n;}let v=normalize(camera.eye.xyz-i.world);var c=i.c;var alpha=1.;
if i.surface==7u {
    return vec4f(cab_finish(i,v),1.);
}
if i.surface==8u {
    return source_apply_fog(vec4f(saloon_passenger(i,v),1.),i.depth);
}
if i.surface==9u {
    return source_apply_fog(vec4f(saloon_bay(i,v),1.),i.depth);
}
let footprint=length(fwidth(i.local));
if i.surface==10u {
    return cab_glass(i,normalize(i.local_n),v,footprint);
}
// Cut the interior lining as well as the continuous side window. This must
// run before the material override on the saloon dado and sill.
let front_cab=(i.surface==1u && (i.settings.z&2147483648u)!=0u) ||
              (i.surface==2u && i.settings.x!=0u);
if front_cab && i.local.x>3.60 && i.local.x<4.143 && i.local.z>1.088 &&
   i.local.y>.286 && i.local.y<2.59 {discard;}
if i.surface==1u && i.settings.w!=0u && i.local.y<3.01 &&
    i.local.y>.38 && abs(i.local.z)<1.198 && i.glow>0. {
    let lightness=saloon_fitting(i,v);
    if lightness.a>0. {return source_apply_fog(lightness,i.depth);}
}
if i.surface==2u && i.settings.x!=0u && i.local.x>3.32 {
    let section_eye=dot(camera.eye.xyz-i.world,i.forward)+i.local.x;
    if section_eye>3.32 && section_eye<4.2 && i.depth<2.6 {
        return cab_glass(i,n,v,footprint);
    }
}
let fine=1.-smoothstep(.04,.25,footprint);var finish=select(0u,u32(round(i.uv.x)),i.surface<2u);let own=finish>0u;if !own&&i.surface<2u&&!transport_glass(i.c){finish=tram_guess(i.c,i.local,i.local_n,i.glow);}let relief=tram_relief(finish,i.local,i.local_n);let bump=tram_bump(i.local,normalize(i.local_n),dpdx(i.local),dpdy(i.local),dpdx(relief),dpdy(relief));let frame_normal=transport_face(i.world,n);if finish>0u{return source_apply_fog(vec4(tram_finished(i,finish,own,normalize(tram_turn(i.forward,bump)),v,fine),1.),i.depth);}let worn=tram_wear(c,i.local,frame_normal,fine,select(.9,.6,i.surface==1u),select(.75,.55,i.surface==1u));if (i.surface==0u||i.surface==1u)&&!transport_glass(i.c){c=worn;}if i.surface==3u||i.surface==6u{let tex=tram_label(i.uv,i.caption,i.surface);return source_apply_fog(tex,i.depth);}if i.surface==4u{let tex=tram_label(i.uv,i.caption,i.surface);if tex.a<.33{discard;}c*=tex.rgb;}if i.surface==5u{c*=vec3(.7304607,.7083758,.6375969);}let illumination=vehicle_light(c,n,i.world,i.surface!=2u&&i.surface!=4u,i.surface<2u);var lit=illumination.diffuse;if i.surface==1u||i.surface==2u{let spec=select(vec3(.0295568,.0331048,.0295568),vec3(.462077,.5647115,.5840784),i.surface==2u);lit+=base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,spec,select(27.,110.,i.surface==2u),illumination.direct);}if i.surface==1u{lit+=i.c*(i.glow*lamp_frame.control.y+max(0.,i.glow-1.5)*.12);}if i.surface==0u&&dot(i.c,vec3(.3,.59,.11))<.03&&i.c.b>i.c.r{lit+=tram_mirror(n,v,.6,i.world)*mirror_fresnel(clamp(dot(n,v),0.,1.),.07);lit+=vec3(1.,.88,.7)*.5*lamp_frame.control.y;}if i.surface==2u{let graze=pow(clamp(1.-abs(dot(n,v)),0.,1.),2.);let film=tram_film(i.local,fine);alpha=mix(.36,.25,lamp_frame.control.y)+.40*graze+.5*film;lit+=illumination.diffuse/max(c,vec3(.02))*vec3(.36,.34,.30)*film;lit+=car_street_soft(reflect(-v,n),1.,0.)*(.74+1.1*graze);}return source_apply_fog(vec4(lit,alpha),i.depth);}

// A section turns about the vertical, then pitches; its forward axis gives the rest.
fn tram_turn(x:vec3<f32>,n:vec3<f32>)->vec3<f32>{let z=normalize(vec3(-x.z,0.,x.x));return x*n.x+cross(z,x)*n.y+z*n.z;}
// Dust on the panes: streaks that ran down, thickest at the foot of the glass.
fn tram_film(p:vec3<f32>,fine:f32)->f32{let along=p.x+p.z*1.3;let run=tram_noise(vec2(along*21.,p.y*.8));let cloud=tram_noise(vec2(along*1.7,p.y*2.3));return (.05+.09*cloud+.10*smoothstep(.55,.9,run)*fine)*mix(1.,.45,smoothstep(1.7,2.3,p.y));}
fn tram_mirror(n:vec3<f32>,v:vec3<f32>,soft:f32,at:vec3<f32>)->vec3<f32>{return car_street_soft(reflect(-v,n),1.,soft);}

// ---- The native T3R.P: a substance in uv.x and the sky each vertex sees in uv.y (assets/trams/t3.mjs). ----
// Height off the surface in metres. It is laid out in the car's own metres, so it holds
// still far from the map's origin.
fn tram_flat(p:vec3<f32>,n:vec3<f32>)->vec2<f32>{return select(vec2(p.x*.83+p.z*1.07,p.y),p.xz,abs(n.y)>.72);}
fn tram_relief(kind:u32,p:vec3<f32>,n:vec3<f32>)->f32{
 let q=tram_flat(p,n);
 switch kind{
  // Pressed panels are never quite flat, and brushed enamel has a fine orange peel.
  case 1u{return tram_noise(q*vec2(1.9,2.6)+11.)*.0021+tram_noise(q*5.3+3.)*.00035+tram_noise(q*190.)*.000022;}
  // Rubbery roof paint, rolled on thick, over sheets welded every 1.45 m.
  case 2u{let weld=abs(fract(p.x/1.45+.31)-.5)*1.45;return tram_noise(q*150.)*.00033+tram_noise(q*31.)*.0004+tram_noise(q*2.3)*.0025+.0022*(1.-smoothstep(.004,.013,weld));}
  case 3u{return tram_noise(q*320.)*.00007+tram_noise(q*24.)*.0003;}
  case 4u{return tram_noise(q*vec2(40.,600.))*.00003;}
  case 5u{return tram_noise(q*85.)*.0009+tram_noise(q*230.)*.0004;}
  case 6u,7u{return tram_noise(q*210.)*.00004+tram_noise(q*16.)*.0003;}
  case 9u{return tram_noise(q*260.)*.00006;}
  case 12u{return tram_noise(q*vec2(500.,60.))*.00006;}
  default{return 0.;}
 }
}
fn tram_bump(p:vec3<f32>,n:vec3<f32>,dx:vec3<f32>,dy:vec3<f32>,hx:f32,hy:f32)->vec3<f32>{
 let a=cross(dy,n);let b=cross(n,dx);let area=dot(dx,a);
 // Past one pixel of a grain the slope is only noise: let it go.
 let near=1.-smoothstep(.006,.03,length(dx)+length(dy));
 let slope=(hx*a+hy*b)*sign(area)/max(abs(area),1e-12);
 let steep=length(slope);return normalize(n-slope*(min(steep,.35)/max(steep,1e-6))*mix(.25,1.,near));
}
// The older models name no substance: read it from the colour and the place.
fn tram_guess(c:vec3<f32>,p:vec3<f32>,n:vec3<f32>,glow:f32)->u32{
 let high=max(c.r,max(c.g,c.b));let chroma=(high-min(c.r,min(c.g,c.b)))/max(high,.001);
 if glow>1.{return 10u;}if glow>0.{return 9u;}
 if p.y<.62&&high<.2{return select(6u,5u,c.r>c.b*1.4);}
 if chroma>.6&&c.g>c.b*4.&&p.y>3.1{return 7u;}
 if n.y>.85&&p.y>2.9&&chroma<.2&&high<.5{return 2u;}
 if high<.05{return select(6u,1u,p.y>1.&&p.y<3.1);}
 return select(6u,1u,chroma>.3||high>.3);
}
struct TramSkin{c:vec3<f32>,f0:vec3<f32>,shine:f32,soft:f32,gloss:f32};
fn tram_skin(kind:u32,c0:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32,open:f32,own:bool)->TramSkin{
 let q=tram_flat(p,n);let broad=tram_noise(q*1.3+4.1);let mid=tram_noise(q*5.1+9.7);let grain=mix(.5,tram_noise(q*47.),fine);
 var s=TramSkin(c0,vec3(.045),260.,1.6,1.);
 var soil=0.;var soil_colour=vec3(.150,.122,.088);
 // Where wheels and blocks throw rust: both bogies, strongest at the lip.
 let bogie=min(abs(p.x-3.4),abs(p.x+3.4));let thrown=exp(-bogie*bogie*.45)*(1.-smoothstep(.35,1.15,p.y+(broad-.5)*.5))*select(0.,1.,own);
 let roof=smoothstep(.55,.9,n.y);
 switch kind{
  case 1u{
   // Old enamel: bleached a little where the sun stands on it, unevenly polished.
   let luma=dot(c0,vec3(.3,.59,.11));s.c=mix(c0,vec3(luma)*vec3(1.04,1.,.95),.05+.07*broad*smoothstep(.0,.5,n.y+.35))*(.93+.14*mix(broad,mid,.4));
   s.shine=mix(420.,120.,mid);s.soft=1.1+1.3*mid;
   // Spray off the road: heavy on the skirt, thinning out by the belt.
   let edge=(tram_noise(vec2(q.x*2.7,1.7))-.5)*.34+(tram_noise(vec2(q.x*13.,p.y*3.))-.5)*.12;
   soil=(1.-smoothstep(.36,1.22,p.y-edge))*(.42+.38*mid)*(1.-roof);
   // Rain brings the roof's black down in runs from the gutter and under the sills.
   let run=tram_noise(vec2(q.x*17.,p.y*.55+q.x*.4));let thin=tram_noise(vec2(q.x*61.,p.y*.9));
   let eave=select(3.02,2.72,own);let under=smoothstep(eave-.8,eave,p.y)*(1.-smoothstep(eave,eave+.03,p.y))*.75+smoothstep(1.02,1.60,p.y)*(1.-smoothstep(1.60,1.64,p.y))*select(0.,.5,own);
   let streak=under*smoothstep(.52,.88,run*.7+thin*.3)*(1.-roof);
   s.c=mix(s.c,s.c*vec3(.42,.40,.37),streak*.75);
   // Soot settled on the shoulders of the roof, washed clean in places.
   var settled=smoothstep(.25,.95,n.y)*(.28+.42*smoothstep(.3,.75,mix(broad,mid,.5)));
   settled*=select(.4,1.,own);s.c=mix(s.c,vec3(.17,.155,.13),settled);s.gloss=1.-.6*settled-.5*streak;
   // Dirt keeps to the corners the brushes of the wash don't reach.
   soil=max(soil,(1.-smoothstep(.25,.62,open))*.45*(.5+grain));
  }
  case 2u{
   s.c=c0*(.72+.5*mix(broad,mid,.45))*(.9+.2*grain);s.f0=vec3(.035);s.shine=34.;s.soft=3.6;s.gloss=.55;
   // Tide marks where water stood, and pale dust left behind it.
   let pool=mix(broad,mid,.35);let ring=1.-smoothstep(.0,.035,abs(pool-.56));
   s.c=mix(s.c,vec3(.23,.215,.19),.34*smoothstep(.5,.78,pool)+.16*ring);
   // Carbon and copper off the strips, blown back along the roof from the pantograph.
   let back=p.x-3.15;let trail=select(exp(-back*back*2.2),exp(back*.52),back<0.)*exp(-p.z*p.z*4.5)*select(0.,1.,own);
   let blown=tram_noise(vec2(p.x*1.1,p.z*15.))*.6+tram_noise(vec2(p.x*3.7,p.z*41.))*.4;
   s.c=mix(s.c,vec3(.018,.0175,.0175),clamp(trail*(.35+.85*blown),0.,.85));s.gloss*=1.-.7*trail;
   // Boot-worn paint, down to grey primer in flecks.
   let worn=smoothstep(.80,.88,mix(mid,tram_noise(q*23.),.55))*fine;s.c=mix(s.c,vec3(.30,.30,.29),worn*.55);
  }
  case 3u{s.c=mix(c0,vec3(.085,.080,.072),.25+.35*mid);s.f0=vec3(.035);s.shine=24.;s.soft=3.8;s.gloss=.5;soil=.45*(1.-smoothstep(.4,1.0,p.y));}
  case 4u{s.c=c0*(.55+.35*grain);s.f0=c0*.75;s.shine=95.;s.soft=2.6;let rust=smoothstep(.60,.80,mix(mid,grain,.35))*.5;s.c=mix(s.c,vec3(.13,.055,.022),rust);s.gloss=1.-rust;}
  case 5u{
   let rust=smoothstep(.28,.72,mix(mid,grain,.45));s.c=mix(c0*.8,vec3(.125,.058,.026),rust*.75)*(.7+.6*broad);
   s.f0=vec3(.05);s.shine=16.;s.soft=4.;s.gloss=.35;soil=.35+.3*mid;soil_colour=vec3(.105,.070,.044);
  }
  case 6u{s.c=c0*(.86+.28*mid);s.shine=46.;s.soft=3.;s.gloss=.7;soil=max(.4*(1.-smoothstep(.35,.95,p.y)),.38*roof*(.4+.6*broad));soil_colour=mix(vec3(.150,.122,.088),vec3(.20,.185,.16),roof);}
  case 7u{
   // Pantograph yellow, chipped to primer and greasy round the joints.
   let chip=smoothstep(.80,.86,mix(grain,mid,.45));s.c=mix(c0*(.80+.30*mid),vec3(.12,.075,.045),chip*.8);s.shine=70.;s.soft=2.6;s.gloss=.8;
   s.c=mix(s.c,vec3(.05,.043,.035),.35*smoothstep(.45,.85,broad)+.35*roof);
  }
  case 8u{s.c=c0*.35;s.f0=c0*.72;s.shine=190.;s.soft=1.6+1.2*mid;soil=.18*mid;}
  case 9u{s.c=c0*(.88+.24*mid);s.shine=30.;s.soft=3.5;s.gloss=.35;}
  case 10u{s.f0=vec3(.06);s.shine=600.;s.soft=.6;}
  case 11u{s.c=c0*(.8+.3*mid);s.f0=vec3(.06);s.shine=320.;s.soft=1.2;s.c=mix(s.c,vec3(.05,.045,.04),.45*roof);}
  default{s.c=c0*(.8+.4*grain);s.f0=vec3(.07);s.shine=40.;s.soft=3.;s.gloss=.6;}
 }
 if kind!=9u&&kind!=10u{
  s.c=mix(s.c,vec3(.115,.060,.031),clamp(thrown*(.25+.65*mid)*select(.35,1.,p.y<.8),0.,.75));soil=max(soil,thrown*.35);
 }
 soil=clamp(soil*select(.65,1.,own),0.,.9);s.c=mix(s.c,soil_colour*(.75+.5*grain),soil);s.gloss*=1.-.85*soil;s.shine=mix(s.shine,18.,soil);s.f0=mix(s.f0,vec3(.03),soil);
 return s;
}
fn tram_finished(i:TramOutput,kind:u32,own:bool,n0:vec3<f32>,v:vec3<f32>,fine:f32)->vec3<f32>{
 let n=normalize(n0+v*max(0.,.02-dot(n0,v)));let open=select(1.,clamp(i.uv.y,0.,1.),own);
 var s=tram_skin(kind,i.c,i.local,normalize(i.local_n),fine,open,own);
 if light.sun.w>.5{s=TramSkin(i.c,vec3(.04),60.,3.,.5);}
 let inside=kind==9u;
 if !inside{s.c=car_weather(s.c,n);}
 let wet=car_environment.control.z*select(1.,0.,inside);s.gloss=mix(s.gloss,1.,wet*.6);s.soft=mix(s.soft,min(s.soft,1.2),wet);s.shine=mix(s.shine,max(s.shine,200.),wet);
 let light_in=vehicle_light(s.c,n,i.world,true,true);
 // The vertex shade is for skylight; the sun has its own shadows.
 var lit=light_in.diffuse-s.c*base_hemi(n,light.sky.xyz,light.ground.xyz)*(.318309886*(1.-open));
 let seen=smoothstep(.15,.75,open)*s.gloss;
 lit+=base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,s.f0*s.gloss,s.shine,light_in.direct);
 let nv=clamp(dot(n,v),0.,1.);let edge=pow(1.-nv,5.);
 lit+=tram_mirror(n,v,s.soft,i.world)*(s.f0+(vec3(max(.7-s.soft*.13,.08))-s.f0)*edge)*seen;
 // The red tail lenses occupy only a few pixels even on the nearest
 // articulated car. Keep their coloured light in the reflected pass too.
 // Only emissive red lens material qualifies, never the red body paint.
 let tail=kind==10u && i.glow>1.45 && i.c.r>4.*max(i.c.g,i.c.b);
 if tail {lit+=i.c*vec3(3.,.4,0.)*(i.glow*lamp_frame.control.y);}
 return lit+i.c*(i.glow*lamp_frame.control.y+max(0.,i.glow-1.5)*.12);
}
