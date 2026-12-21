// Native fitted road and patrol bodies. Fractional codes come from sedanFinish.
// The integer part of painted remains entirely reserved for paint and damage.
fn street_glazing(i:Output)->vec4<f32> {
    let dy=max(.0001,fwidth(i.street.y));
    if i.lit< -1.5 {return vec4(1.);} // Burnt shell
    let code=round(i.street.w);
    if code==0. {return vec4(1.,1.,1.,.7);} // Original unformed windows
    let eye=normalize(camera.eye.xyz-i.world);
    let edge=1.-clamp(abs(dot(normalize(i.normal),eye)),0.,1.);
    let grazing=edge*edge*edge;
    // Same clear polycarbonate as the formed sedan. Let the modelled projector,
    // chrome reflector and brake light cells show through even with lamps off.
    if code==8. {return vec4(1.,1.,1.,.085+.26*grazing);}
    let rear=code==7.;
    let alpha=select(.42,.60,rear)+.32*grazing;
    // Fine heater traces on the backlight. The tinted side windows share
    // the same finish, so test the original pane's local normal as well.
    if rear && i.street.z< -.30 && dy<.012 {
        let d=abs(fract(i.street.y/.036)-.5)*.036;
        let line=clamp(.5+(.00065-d)/dy,0.,min(1.,.0013/dy));
        let wire=line*(1.-smoothstep(.004,.012,dy));
        return vec4(mix(vec3(1.),vec3(7.,2.2,.9),wire),min(.98,alpha+wire*.10));
    }
    return vec4(1.,1.,1.,alpha);
}

fn street_opaque(i:Output)->Output {
    var surface=i;
    let code=round(i.street.w);
    let wheel=i.street.xyz;
    // Derivatives before branching. Filter the moulded shoulder and sidewall
    // detail away when one pixel covers a large fraction of a tread block.
    let pixel=fwidth(wheel.xy);
    let width=max(pixel.x,pixel.y);
    if i.lit< -.5 {return surface;}
    if code==2. {surface.coat=1.;}   // Brightwork, door pulls and mirror glass
    if code==3. {surface.coat=.018;} // Fabric
    if code==4. {surface.coat=.065;} // Seals and textured plastic
    if code==5. {surface.coat=.90;}  // Optics under the clear shell
    if code==6. {surface.coat=.085;} // Instrument panel
    if code!= -1. {return surface;}

    let r=length(wheel.xy);
    if r<.75 {
        // The machined spoke faces catch light above the darker barrel.
        let face=smoothstep(.04,.31,dot(i.color,vec3(.30,.59,.11)));
        surface.coat=mix(.13,.83,face);
        return surface;
    }

    surface.coat=.055;
    if width>=.055 {return surface;}
    let visible=1.-smoothstep(.021,.055,width);
    let angle=atan2(wheel.y,wheel.x);
    // Stagger the tread blocks on opposite shoulders. Anchor them to the
    // undeformed spinning mesh so wheel travel and steering never slide them.
    let phase=angle*44.+abs(wheel.z)*18.+select(0.,2.15,wheel.z<0.);
    let block=smoothstep(.38,.93,cos(phase));
    let shoulder=smoothstep(.865,.94,r);
    let mould=1.-smoothstep(.005,.012+width,abs(r-.788));
    let relief=1.-.33*block*shoulder+.32*mould;
    surface.color=i.color*mix(1.,relief,visible);
    surface.coat*=mix(1.,1.-.69*block*shoulder,visible);
    return surface;
}
