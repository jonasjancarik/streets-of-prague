// Pure inactive source skyAt composition with explicit sample values. No bindings.
// Perspective only. Actual inverse projection / camera world matrices, top-left
// physical sample and extent; viewport/pixel-center/DPI policy belongs to host.
fn sky_perspective_ray(inverse_projection:mat4x4<f32>,camera_world:mat4x4<f32>,sample:vec2<f32>,extent:vec2<f32>)->vec3<f32> {
    let ndc=vec2<f32>(sample.x/extent.x*2.0-1.0,1.0-sample.y/extent.y*2.0);
    let view=inverse_projection[0]*ndc.x+inverse_projection[1]*ndc.y+inverse_projection[2]*0.5+inverse_projection[3];
    return normalize(camera_world[0].xyz*view.x+camera_world[1].xyz*view.y+camera_world[2].xyz*view.z);
}
struct SourceDome {
    zenith:vec3<f32>, horizon:vec3<f32>, lit:vec3<f32>, base:vec3<f32>,
    disc:vec3<f32>, glow:vec3<f32>, dusk:vec3<f32>,
    sun:vec4<f32>, shade:vec4<f32>, air:vec4<f32>,
}
struct SourceSkySamples {
    deck_noise:vec4<f32>, bank_a:vec4<f32>, bank_b:vec4<f32>,
    bank_c:vec4<f32>, bank_d:vec4<f32>, cloud:vec3<f32>, bank_ready:bool,
}
fn sky_hash12(p:vec2<f32>)->f32 {
    let q=fract(vec3<f32>(p.x,p.y,p.x)*0.1031);
    let a=q+vec3<f32>(dot(q,q.yzx+vec3<f32>(33.33)));
    return fract((a.x+a.y)*a.z);
}
fn sky_star_input(d:vec3<f32>)->vec2<f32> {
    let id=floor(d*190.0);
    return vec2<f32>(id.x+id.z*57.3,id.y+id.z*13.7);
}
fn sky_sunward(d:vec3<f32>,sun:vec3<f32>)->f32 {
    let t=dot(normalize(d.xz),normalize(sun.xz))*0.5+0.5;
    return t*t;
}
fn sky_base(d:vec3<f32>,sun:vec3<f32>,zenith:vec3<f32>,horizon:vec3<f32>,dusk:vec3<f32>,glow:vec3<f32>,dusk_amount:f32)->vec3<f32> {
    let up=max(d.y,0.0);let low=1.0-up;
    let mu=max(dot(d,sun),0.0);let sunward=sky_sunward(d,sun);
    let band=pow(low,7.0)*mix(0.12,1.0,sunward)+pow(low,2.5)*sunward*sunward*0.09;
    let sky=mix(mix(zenith,horizon,pow(low,4.0)),dusk,clamp(band*dusk_amount,0.0,1.0));
    return sky+glow*(pow(mu,6.0)*0.5+pow(mu,48.0)*1.2)*(1.0-up*0.5);
}
fn sky_deck_noise(n:vec4<f32>)->f32 { return (n.x*2.0+n.y)/3.0*0.67+(n.z*2.0+n.w)/3.0*0.23+0.08; }
fn sky_deck(n:f32,amount:f32)->f32 {let threshold=mix(1.06,-0.19,amount);return smoothstep(threshold,threshold+0.39,n);}
fn sky_deck_shade(n:f32,amount:f32)->f32 {let threshold=mix(1.06,-0.19,amount);return smoothstep(threshold+0.13,threshold+0.77,n);}
fn sky_deck_color(lit:vec3<f32>,base:vec3<f32>,shade:f32)->vec3<f32> {return mix(lit,base,shade*0.72+0.13);}
fn sky_deck_blend(sky:vec3<f32>,horizon:vec3<f32>,color:vec3<f32>,haze:f32,deck:f32)->vec3<f32> {return mix(sky,mix(horizon,color,haze*0.60+0.40),deck*haze);}
fn sky_detail(cloud:vec2<f32>,haze:f32)->f32 {return (cloud.x-0.5+(cloud.y-0.5)*0.32)*haze;}
fn sky_fair_cloud(lit:vec3<f32>,base:vec3<f32>,dusk:vec3<f32>,glow:vec3<f32>,sunward:f32,dusk_amount:f32,brightness:f32,mu:f32)->vec3<f32> {
    let dusk_lit=mix(lit,dusk*1.1,sunward*dusk_amount*0.36);
    let dusk_base=mix(base,base*vec3<f32>(0.8,0.76,0.86),dusk_amount*0.6);
    return mix(dusk_base,dusk_lit,brightness*0.86+0.07)+glow*pow(mu,12.0)*0.21;
}
fn sky_fair_blend(sky:vec3<f32>,horizon:vec3<f32>,color:vec3<f32>,haze:f32,fair:f32)->vec3<f32> {return mix(sky,mix(horizon,color,haze*0.70+0.30),fair*haze);}
fn sky_disc(sky:vec3<f32>,disc:vec3<f32>,sun:vec4<f32>,d:vec3<f32>,cover:f32)->vec3<f32> {return sky+disc*smoothstep(sun.w,sun.w+(1.0-sun.w)*0.25,dot(d,sun.xyz))*(1.0-cover);}
fn sky_star(d:vec3<f32>,seed:f32)->f32 {
    let in_cell=fract(d*190.0)-vec3<f32>(0.5);
    return step(0.972,seed)*smoothstep(0.26,0.04,length(in_cell))*(fract(seed*531.0)*0.8+0.2);
}
fn sky_stars(sky:vec3<f32>,star:f32,amount:f32,cover:f32,d:vec3<f32>)->vec3<f32> {return sky+vec3<f32>(0.9,0.93,1.0)*star*amount*(1.0-cover)*smoothstep(0.01,0.3,d.y);}
fn sky_horizon(sky:vec3<f32>,horizon:vec3<f32>,d:vec3<f32>)->vec4<f32> {return vec4<f32>(mix(horizon,sky,smoothstep(-0.02,0.01,d.y)),1.0);}
// Full source order, explicit textures and star seed. Requires sky_samples.wgsl.
fn sky_compose_sampled(direction:vec3<f32>,u:SourceDome,s:SourceSkySamples,seed:f32)->vec4<f32> {
    let d=normalize(direction);let mu=max(dot(d,u.sun.xyz),0.0);
    let sunward=sky_sunward(d,u.sun.xyz);let haze=smoothstep(0.025,0.32,d.y);
    let n=sky_deck_noise(s.deck_noise);let deck=sky_deck(n,u.air.y);
    let base=sky_base(d,u.sun.xyz,u.zenith,u.horizon,u.dusk,u.glow,u.air.w);
    let deck_color=sky_deck_color(u.lit,u.base,sky_deck_shade(n,u.air.y));
    let sky=sky_deck_blend(base,u.horizon,deck_color,haze,deck);
    var cover_fair=0.0;var lit=0.48;
    if u.air.x>0.005 && d.y>0.02 {
        if s.bank_ready {
            let angles=sky_angles(d);
            let sample=sky_view_mix(s.bank_a,s.bank_b,s.bank_c,s.bank_d,angles.x,angles.y);
            let details=sky_detail(s.cloud.xy,haze);
            cover_fair=sky_cover(sample,details);lit=sky_lit(sample,u.shade.xyz,details);
        } else {cover_fair=smoothstep(0.62,0.84,s.cloud.z);lit=0.45;}
    }
    let fair=cover_fair*u.air.x;let cover=max(fair,deck);
    let cloud=sky_fair_cloud(u.lit,u.base,u.dusk,u.glow,sunward,u.air.w,lit,mu);
    let mixed=sky_fair_blend(sky,u.horizon,cloud,haze,fair);
    let disc=sky_disc(mixed,u.disc,u.sun,d,cover);
    return sky_horizon(sky_stars(disc,sky_star(d,seed),u.air.z,cover,d),u.horizon,d);
}
fn sky_compose(direction:vec3<f32>,u:SourceDome,s:SourceSkySamples)->vec4<f32> {
    let d=normalize(direction);
    return sky_compose_sampled(direction,u,s,sky_hash12(sky_star_input(d)));
}
