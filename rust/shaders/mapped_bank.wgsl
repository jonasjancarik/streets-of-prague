// ground.ts draws quay slabs, concrete weirs and the plain foam strip
// in the water order, with the regular ground mirror and ground weather.
// The single instance carries the part kind, constant over every triangle.
@vertex fn vs_bank(@location(0) position:vec3<f32>,@location(1) lay:f32,@builtin(instance_index) kind:u32)->Output{
    var o:Output;
    o.world=position;
    o.clip=camera.view_projection*vec4(position,1.);
    o.view_depth=o.clip.w;
    o.bank=vec2(lay,f32(kind));
    return o;
}
fn water_linear(c:vec3<f32>)->vec3<f32>{return select(c/12.92,pow((c+vec3(.055))/1.055,vec3(2.4)),c>vec3(.04045));}
fn water_turn(p:vec2<f32>,a:f32)->vec2<f32>{return vec2(p.x*cos(a)-p.y*sin(a),p.x*sin(a)+p.y*cos(a));}
fn water_detail(p:vec2<f32>,s:f32)->f32{return 1.-smoothstep(s*.2,s*.7,length(fwidth(p)));}
fn water_blocks(p:vec2<f32>,size:vec2<f32>)->vec2<f32>{var q=p/size;q.x+=step(1.,q.y-2.*floor(q.y/2.))*.5;let f=fract(q);let e=min(f,vec2(1.)-f)*size;return vec2(min(e.x,e.y),road_hash(floor(q)));}

@fragment fn fs_bank(i:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
    let kind=u32(round(i.bank.y));
    let p=vec2(i.world.x,-i.world.z);
    let q=water_turn(p,-i.bank.x);
    // Source flat (foam), slabs and concrete all use paved weather.
    let grit_surface=kind==3u||kind==4u;
    var c=water_linear(vec3(223.,230.,226.)/255.);
    let slab=water_detail(q,.4);
    let concrete=water_detail(q,1.);
    let grit=textureSample(asphalt_grit,asphalt_noise_sampler,p/512.).rg;
    let fine=water_detail(p,.6);
    let ripple=water_detail(p,.12);
    var n=select(vec3(0.,-1.,0.),vec3(0.,1.,0.),front);
    if(asphalt_frame.control.y*asphalt_frame.control.w>.5){
        // Keep derivatives uniform across the foam and both solid strips.
        let base=water_linear(select(vec3(154.,151.,141.),vec3(124.,119.,108.),kind==3u)/255.);
        let finish=land_pours(base,q,kind==3u);
        let a=i.bank.x;
        let lean=vec2(cos(a)*land_lean.x-sin(a)*land_lean.y,sin(a)*land_lean.x+cos(a)*land_lean.y);
        let tilted=ground_tilt(land_tilt(i.world,n,finish.a),lean);
        c=select(c,finish.rgb,grit_surface);
        n=select(n,tilted,grit_surface);
    }else if(kind==3u){
        c=water_linear(vec3(124.,119.,108.)/255.);
        var stone=c*.95;
        if(slab>0.){
            let b=water_blocks(q,vec2(.6,.4));
            stone=mix(stone,mix(c*.72,c*(.9+.15*b.y),smoothstep(.004,.015,b.x)),slab);
        }
        c=stone*(.93+.14*road_fbm(q*.15));
    }else if(kind==4u){
        c=water_linear(vec3(154.,151.,141.)/255.);
        let b=water_blocks(q,vec2(3.,2.4));
        c*=(.9+.12*road_fbm(q*.4))*mix(.8,1.,smoothstep(.01,.04,b.x)*concrete+1.-concrete);
    }
    if(grit_surface&&asphalt_frame.control.z>.5){c*=(1.-grit.x*.22)*(1.-grit.y*.12*fine);}
    c*=source_ground_relief(p);
    let w=asphalt_frame.weather;
    var wet=w.x;
    if(w.y>.01){wet=max(wet,w.y*(1.-w.z)*.8);}
    var shine=0.;
    var rough=.86;
    if(wet>.01){
        c*=mix(1., .6,wet);
        let puddle=smoothstep(.66,.71,road_fbm2(p*.3+vec2(31.))*.75+road_fbm2(p*.04+vec2(7.))*.35)*smoothstep(.35,.9,wet);
        shine=(.1+.4*puddle)*wet;
        rough=mix(rough,mix(.45,.14,puddle),wet);
        c*=1.-puddle*.35;
        if(w.w>.01&&ripple*puddle>0.){
            shine+=road_ripples(p,asphalt_frame.control.x)*w.w*.8*ripple*puddle;
        }
    }
    if(w.y>.01){
        let edge=road_fbm2(p*.3+vec2(9.))*.6;
        let lie=.15+.85*w.z;
        let cover=smoothstep(edge,edge+.25,w.y*lie*1.15);
        var snow=vec3(.78,.8,.84)*(.94+.06*road_noise(p*4.));
        snow=mix(snow*vec3(.72,.7,.68),snow,w.z*w.z);
        c=mix(c,snow,cover);
        shine*=1.-cover;
    }
    c=source_dig_colour(c,i.world,true);
    let s=1.-max(normalize(asphalt_frame.eye.xyz-i.world).y,0.);
    let s2=s*s;
    let lit=ground_finish(c,n,vec3(0.,select(-1.,1.,front),0.),i.world,rough,shine)+source_wet_mirror(i.world,shine)*shine
        +source_atmosphere.horizon.rgb*(s2*s2*s2)*min(shine*2.5,.6);
    if(source_cut_hidden(i.world)){discard;}
    return source_apply_fog(vec4(max(lit,vec3(0.)),1.),i.view_depth);
}
