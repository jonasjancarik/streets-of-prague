// Literal Source webgpu/water.ts, pWater and RiverBanks, using the existing shared sky/weather.
struct WaterFrame{control:vec4<f32>,a:vec4<f32>,b:vec4<f32>,cut:vec4<f32>,settings:vec4<f32>};
struct WaterLayer{properties:vec4<f32>};
@group(2) @binding(0) var<uniform> water_frame:WaterFrame;
@group(2) @binding(1) var bank_atlas:texture_2d<f32>;
@group(2) @binding(2) var bank_sampler:sampler;
@group(2) @binding(3) var<uniform> water_layer:WaterLayer;
// Source RIVER_MIRROR (mirror.ts renderRiverMirror): the river models drawn
// from the camera reflected in the bank plane, in the sink's top-left
// control.yz part; control.x active, control.w one sink texel.
struct RiverMirror{matrix:mat4x4<f32>,control:vec4<f32>};
@group(2) @binding(4) var<uniform> river_mirror:RiverMirror;
@group(2) @binding(5) var river_models:texture_2d<f32>;
@vertex fn vs_water(@location(0) position:vec3<f32>,@location(1) scalar:f32)->Output{var o:Output;o.world=position;o.normal=vec3(0.,1.,0.);o.color=vec3(1.);o.clip=camera.view_projection*vec4(position,1.);o.view_depth=o.clip.w;o.scalar=scalar;return o;}
fn water_linear(c:vec3<f32>)->vec3<f32>{return select(c/12.92,pow((c+vec3(.055))/1.055,vec3(2.4)),c>vec3(.04045));}
fn water_turn(p:vec2<f32>,a:f32)->vec2<f32>{return vec2(p.x*cos(a)-p.y*sin(a),p.x*sin(a)+p.y*cos(a));}
fn water_detail(p:vec2<f32>,s:f32)->f32{return 1.-smoothstep(s*.2,s*.7,length(fwidth(p)));}
fn water_slope(p:vec2<f32>,time:f32,quiet:bool)->vec2<f32>{if(water_frame.settings.x<.5){return vec2(0.);}var s=vec2(0.);if(!quiet&&water_frame.control.z>.5){let q=water_turn(p,-.48);let a=q.y*15.1+q.x*1.8;let b=q.y*7.8-q.x*2.5;let phase=road_noise(q*.36+vec2(time*.075))-.5;let drift=road_noise(q*.14+vec2(18.,time*(-.042)))-.5;let gust=road_noise(q*vec2(.61,.22)+vec2(time*.11));let small=cos(a+phase*7.1+gust*2.5-time*4.2)*.047*(gust*.97+.35)*(1.-smoothstep(.65,2.9,fwidth(a)));let wind=cos(b+drift*7.3-time*2.65)*.033*(gust*(-.50)+1.19)*(1.-smoothstep(.65,2.9,fwidth(b)));let cross=cos(q.x*4.1+q.y*2.6+phase*3.-time*1.65)*.012;let swell=cos(q.y*1.15+q.x*.48+drift*4.-time*.67)*.017;s=water_turn(vec2(small*.12-wind*.32+swell*.42+cross,small+wind+swell+cross*.63),.48);}else{let b=water_turn(p,-.9)*vec2(1.1,.62)+vec2(time*(-.4),time*.27);s=(vec2(road_noise(b),road_noise(b+vec2(19.4)))-vec2(.5))*select(.16,.04,quiet);if(!quiet){let a=water_turn(p,.5)*vec2(.13,.21)+vec2(time*.06,time*.1);s+=(vec2(road_noise(a),road_noise(a+vec2(37.2)))-vec2(.5))*.3;}}return s*(1.+asphalt_frame.weather.w*.6);}
fn water_normal(s:vec2<f32>)->vec3<f32>{return normalize(vec3(-s.x,1.,s.y));}
fn water_azimuth(d:vec3<f32>)->f32{return fract(atan2(d.x,-d.z)*.15915494309189535+.5);}
fn water_bank(station:vec4<f32>,w:vec3<f32>,r:vec3<f32>)->vec4<f32>{let cell=vec2((station.w-4.*floor(station.w/4.))*512.,floor(station.w/4.)*66.);let dc=vec2((station.w-8.*floor(station.w/8.))*256.,floor(station.w/8.)*48.+736.);let h=clamp((.5759586531581288-asin(clamp(r.y,-1.,1.)))/.6283185307179586,0.,1.);let look=vec2((dc.x+2.5+water_azimuth(r)*251.)/2048.,1.-(dc.y+2.5+h*43.)/1024.);let radius=max(5.,textureSampleLevel(bank_atlas,bank_sampler,look,0.).a*510.);let dir=normalize(r.xz);let offset=w.xz-station.xz;let local=offset*min(1.,radius*.86/max(1.,length(offset)));let along=dot(local,dir);let travel=sqrt(max(1.,along*along+radius*radius-dot(local,local)))-along;let at=local+dir*travel;let up=w.y-station.y+r.y*travel/max(.15,length(r.xz));let ray=normalize(vec3(at.x,up,at.y));let elevation=asin(clamp(ray.y,-1.,1.));let row=clamp((.5759586531581288-elevation)/.6283185307179586,0.,1.)*61.+2.5;let uv=vec2((cell.x+2.5+water_azimuth(ray)*507.)/2048.,1.-(cell.y+row)/1024.);let c=textureSampleLevel(bank_atlas,bank_sampler,uv,0.);let range=1.-smoothstep(145.,275.,length(offset));let top=1.-smoothstep(.47,.575,elevation);let leafy=smoothstep(.004,.052,c.g-max(c.r,c.b));let same=1.-smoothstep(1.5,4.,abs(w.y-station.y));let cover=c.a*range*top*same*(1.-leafy*water_frame.control.w*.6);return vec4(c.rgb*cover,cover);}
fn water_shine(w:vec3<f32>,p:vec2<f32>,s:vec2<f32>,time:f32,quiet:bool,lamps:vec3<f32>)->vec3<f32>{if(water_frame.settings.x<.5){return vec3(0.);}let v=normalize(asphalt_frame.eye.xyz-w);let n=water_normal(s);let r=reflect(-v,n);let mirror=pow(1.-max(dot(n,v),0.),3.)*.9+.05;var out=light.sky_ref.rgb*5.3*(1.5-r.y*.5)*mirror;if(mirror>.2){let up=vec3(r.x,max(r.y,.03),r.z);let old=mix(.3,1.,smoothstep(.03,.14,up.y));let band=select(mix(old,mix(.63,.95,smoothstep(0.,.23,up.y)),water_frame.control.z),old,quiet);let diffuse=mix(source_atmosphere.horizon.rgb,source_atmosphere.zenith.rgb,smoothstep(0.,.58,up.y)*.57);var model=vec4(0.);if(!quiet){model=water_models(w,s);}var seen=diffuse*band;if(quiet||model.a<.97){seen=water_sky(up,w.xz).rgb;if(!quiet){seen=mix(seen,diffuse,water_frame.control.z*.54);}seen*=band;if(!quiet&&water_frame.control.x>.001&&r.y<.58){let bank=mix(water_bank(water_frame.a,w,r),water_bank(water_frame.b,w,r),water_frame.control.y);let illumination=light.sky_ref.rgb*12.+light.radiance.rgb*.095;let amount=water_frame.control.x*.93;seen=seen*(1.-bank.a*amount)+bank.rgb*illumination*amount;}}if(!quiet){seen=seen*(1.-model.a*.85)+model.rgb*vec3(.81,.84,.82);}out=mix(out,seen*mirror,smoothstep(.2,.35,mirror));}out+=lamps*smoothstep(.05,.2,length(s))*.45;let near=water_detail(p,.5);if(near>0.){let q=water_turn(p,1.9)*vec2(3.7,2.3)+vec2(time*(-.9),time*.7);let f=s*2.+(vec2(road_noise(q),road_noise(q+vec2(7.7)))-vec2(.5))*select(mix(.7,.31,water_frame.control.z),.14,quiet);let glint=pow(max(dot(reflect(-v,water_normal(f)),light.sun.xyz),0.),160.);out+=light.radiance.rgb*glint*.22*near;let drops=asphalt_frame.weather.w*(1.-smoothstep(.004,.016,length(fwidth(p))));if(drops>.01){let ring=wet_rings(p,.19,time,.85);out+=light.sky_ref.rgb*5.3*(length(ring.xy)*.9+ring.z*.8)*drops;}}return out;}
// waterShine's `model`: RIVER_MIRROR.matrix, offset by the slope, read only
// inside the picture; clamped to its own edge texels (LinearFilter, clamp).
fn water_models(w:vec3<f32>,s:vec2<f32>)->vec4<f32>{if(river_mirror.control.x<.5){return vec4(0.);}let projected=river_mirror.matrix*vec4(w,1.);if(projected.w<=0.){return vec4(0.);}let uv=projected.xy/projected.w+vec2(s.x+s.y*.27,s.y)*vec2(.2,.145);if(!(uv.x>0.&&uv.y>0.&&uv.x<1.&&uv.y<1.)){return vec4(0.);}let rect=river_mirror.control.yz;let edge=vec2(river_mirror.control.w*.5);return textureSampleLevel(river_models,bank_sampler,clamp(uv*rect,edge,rect-edge),0.);}
// webgpu.ts pWater and groundGraph. With waves disabled the river
// retains its animated mottling and a constant sky/lamp reflection.
fn water_base(p:vec2<f32>,t:f32,view_y:f32)->vec3<f32>{
    var c=water_linear(vec3(77.,118.,128.)/255.);
    let drift=p*vec2(.05,.012)+vec2(0.,t*.03);
    let detail=water_detail(p,.5);
    if(water_frame.settings.x>.5){
        let flat=pow(1.-max(view_y,0.),3.)*.9+.05;
        c*=vec3(.56,.69,.63)*(.85+.3*road_fbm2(drift));
        c*=1.-flat*.9;
    }else{
        c*=.88+.2*road_fbm(drift);
        if(detail>0.){
            let streak=road_fbm(p*vec2(.5,.09)+vec2(t*.02,t*.12));
            c+=vec3(smoothstep(.72,.8,streak)*.1*detail);
        }
    }
    return c*source_ground_relief(p);
}
@fragment fn fs_water(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
    let kind=u32(water_layer.properties.x);
    let cut=water_frame.cut;
    let clipped=cut.w>0.&&distance(i.world.xz,cut.xz)<cut.w&&i.world.y>cut.y;
    // Source webgpu/soft.ts applies exposure before blending the shore.
    let shade=water_linear(vec3(.08,.07,.06))/max(abs(water_frame.settings.y),.001);
    var result=vec4(shade,i.scalar*i.scalar*.35);
    if(kind<=1u){
        let p=vec2(i.world.x,-i.world.z);
        let t=asphalt_frame.control.x;
        let quiet=kind==1u;
        let c=source_dig_colour(water_base(p,t,normalize(asphalt_frame.eye.xyz-i.world).y),i.world,true);
        let slope=water_slope(p,t,quiet);
        let n=water_normal(slope);
        let facing=select(-n,n,front);
        var lit=vec3(0.);
        if(water_frame.settings.x>.5){
            let l=source_lamp_light(i.world+vec3(slope.x,0.,slope.y)*6.,facing,false);
            lit=source_ground_unlit(c,facing,i.world)+c*l+water_shine(i.world,p,slope,t,quiet,l);
        }else{
            lit=source_ground_lit(c,facing,i.world,.35)+light.sky_ref.rgb*.35;
        }
        result=source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
    }
    let dig=source_dig();
    if(clipped||(kind==2u&&distance(i.world.xz,dig.xy)<dig.z)){discard;}
    return result;
}

// The exact Source street depth translation; never changes colour/support geometry.
@vertex fn vs_water_depth(@location(0) position:vec3<f32>,@location(1) scalar:f32)->Output{var o:Output;o.world=position-vec3(0.,.3,0.);o.normal=vec3(0.,1.,0.);o.color=vec3(1.);o.clip=camera.view_projection*vec4(o.world,1.);o.view_depth=o.clip.w;o.scalar=scalar;return o;}
@fragment fn fs_water_depth(i:Output)->@location(0) vec4<f32>{let c=water_frame.cut;if(c.w>0.&&distance(i.world.xz,c.xz)<c.w&&i.world.y>c.y){discard;}return vec4(0.);}
