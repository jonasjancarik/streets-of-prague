// The colours of the sky, from what a ray saw of the clouds. No bindings.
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
// What a ray saw. fair: cover of the fair-weather clouds, how sunlit they are, and how much
// of them the air in between lets through. deck: the same of the closed layer above them,
// with its shade (0 thin, 1 thick) for the light. veil: cover of ice cloud.
struct SkySeen {
    fair:vec3<f32>, deck:vec3<f32>, veil:f32,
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
fn sky_deck(n:f32,amount:f32)->f32 {let threshold=mix(1.06,-0.19,amount);return smoothstep(threshold,threshold+0.39,n);}
fn sky_deck_shade(n:f32,amount:f32)->f32 {let threshold=mix(1.06,-0.19,amount);return clamp((n-threshold-0.13)/0.64,0.0,1.3);}
fn sky_deck_color(lit:vec3<f32>,base:vec3<f32>,shade:f32)->vec3<f32> {return mix(lit,base,shade*0.72+0.13);}
fn sky_fair_cloud(lit:vec3<f32>,base:vec3<f32>,dusk:vec3<f32>,glow:vec3<f32>,sunward:f32,dusk_amount:f32,brightness:f32,mu:f32)->vec3<f32> {
    let dusk_lit=mix(lit,dusk*1.1,sunward*dusk_amount*0.36);
    let dusk_base=mix(base,base*vec3<f32>(0.8,0.76,0.86),dusk_amount*0.6);
    return mix(dusk_base,dusk_lit,brightness*0.86+0.07)+glow*pow(mu,12.0)*0.21;
}
fn sky_disc(sky:vec3<f32>,disc:vec3<f32>,sun:vec4<f32>,d:vec3<f32>,cover:f32)->vec3<f32> {return sky+disc*smoothstep(sun.w,sun.w+(1.0-sun.w)*0.25,dot(d,sun.xyz))*(1.0-cover);}
fn sky_star(d:vec3<f32>,seed:f32)->f32 {
    let in_cell=fract(d*190.0)-vec3<f32>(0.5);
    return step(0.972,seed)*smoothstep(0.26,0.04,length(in_cell))*(fract(seed*531.0)*0.8+0.2);
}
fn sky_stars(sky:vec3<f32>,star:f32,amount:f32,cover:f32,d:vec3<f32>)->vec3<f32> {return sky+vec3<f32>(0.9,0.93,1.0)*star*amount*(1.0-cover)*smoothstep(0.01,0.3,d.y);}
fn sky_horizon(sky:vec3<f32>,horizon:vec3<f32>,d:vec3<f32>)->vec4<f32> {return vec4<f32>(mix(horizon,sky,smoothstep(-0.03,0.05,d.y)),1.0);}
// The order of things in the sky, from far to near.
fn sky_compose_seeded(direction:vec3<f32>,u:SourceDome,s:SkySeen,seed:f32)->vec4<f32> {
    let d=normalize(direction);let mu=max(dot(d,u.sun.xyz),0.0);
    let sunward=sky_sunward(d,u.sun.xyz);
    let base=sky_base(d,u.sun.xyz,u.zenith,u.horizon,u.dusk,u.glow,u.air.w);
    let ice=mix(u.lit,u.dusk*1.1,sunward*u.air.w*0.5)+u.glow*pow(mu,8.0)*0.25;
    let veiled=mix(base,ice,s.veil);
    // The air in front of a far cloud looks like the empty sky beside it.
    let deck_color=sky_deck_color(u.lit,u.base,s.deck.y);
    let decked=mix(veiled,mix(base,deck_color,s.deck.z),s.deck.x);
    let cloud=sky_fair_cloud(u.lit,u.base,u.dusk,u.glow,sunward,u.air.w,s.fair.y,mu);
    let mixed=mix(decked,mix(base,cloud,s.fair.z),s.fair.x);
    let cover=max(s.fair.x,s.deck.x);
    let disc=sky_disc(mixed,u.disc,u.sun,d,max(cover,s.veil*0.5));
    return sky_horizon(sky_stars(disc,sky_star(d,seed),u.air.z,cover,d),u.horizon,d);
}
fn sky_compose(direction:vec3<f32>,u:SourceDome,s:SkySeen)->vec4<f32> {
    var seed=0.0;
    if u.air.z>0.0 {seed=sky_hash12(sky_star_input(normalize(direction)));}
    return sky_compose_seeded(direction,u,s,seed);
}
