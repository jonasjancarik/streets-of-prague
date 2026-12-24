// src/webgpu/buildings.ts. The two owners supply their existing lm_noise
// sampler. No second atlas, sun clock or per-material uniform is needed.
fn lm_hash12(p:vec2<f32>)->f32{var p3=fract(vec3(p.x,p.y,p.x)*.1031);p3+=vec3(dot(p3,p3.yzx+vec3(33.33)));return fract((p3.x+p3.y)*p3.z);}
fn lm_fbm(p0:vec2<f32>)->f32{var p=p0;var a=.5;var s=0.;for(var i=0;i<4;i++){s+=a*lm_noise(p);p=p*2.03+vec2(11.7);a*=.5;}return s;}
fn lm_blocks(p:vec2<f32>,size:vec2<f32>)->vec2<f32>{var q=p/size;let row=floor(q.y);q.x+=step(1.,row-2.*floor(row/2.))*.5;let c=floor(q);let f=fract(q);let e=min(f,vec2(1.)-f)*size;return vec2(min(e.x,e.y),lm_hash12(c));}
fn lm_width(p:vec2<f32>)->f32{return length(abs(dpdxCoarse(p))+abs(dpdyCoarse(p)));}
fn lm_mottle(q:vec2<f32>,w:f32,row_map:f32)->f32{let fine=(lm_noise(vec2(q.x/1.4,q.y/.6)+vec2(3.7))-.5)*.2;let broad=(lm_noise(vec2(q.x/4.5,q.y/1.8)+vec2(11.3))-.5)*.16;return 1.+fine*(1.-smoothstep(row_map*1.2,row_map*2.6,w))+broad;}

// Keep level faces finite even if the orientation cancels the Source nudge.
fn lm_down(n:vec3<f32>)->vec2<f32>{
    let d=vec2(n.x,-n.z)+vec2(0.,.0001);
    if dot(d,d)==0. {return vec2(0.,1.);}
    return normalize(d);
}

// Metres on the slope: x along the eave, y down the fall. For roofs without places of their own.
fn lm_slope(wp:vec2<f32>,n:vec3<f32>)->vec2<f32>{
    let down=lm_down(n);
    return vec2(dot(wp,vec2(-down.y,down.x)),dot(wp,down)/max(n.y,.3));
}
// A line `half_` metres to either side of d=0, as much of it as a pixel of px metres holds:
// it thins into the surface instead of breaking up or crawling.
fn lm_line(d:f32,half_:f32,px:f32)->f32{return clamp((half_+px*.5-abs(d))/px,0.,1.)*min(1.,2.*half_/px);}

// x is the resolved row, y is the average over the full row. Keep the
// mean directional at normal overhead zoom after individual edges fade.
fn lm_relief(n:vec3<f32>,down:vec2<f32>,along:f32,lip:f32,sun:vec3<f32>)->vec2<f32>{
    let flat=vec3(down.x,0.,-down.y);
    let tangent=flat-n*dot(flat,n);
    let facing=dot(sun,tangent*inverseSqrt(max(dot(tangent,tangent),1e-20)));
    let onto=max(dot(sun,n),.12);
    let reach=clamp(-facing/onto*lip,0.,.6);
    let shadow=vec2(1.-smoothstep(.6*reach,reach+.02,along),.8*reach+.01)*step(.01,reach);
    let lit=vec2(smoothstep(.82,.97,along),.105)*max(facing,0.);
    let tucked=vec2(1.-smoothstep(0.,.12,along),.06);
    return vec2(1.)-.42*shadow+.3*lit-.2*tucked;
}

// One course lying on the next, light from top to bottom by fade.xy over its first fade.z,
// averaged over a pixel 2*p courses tall: its shadow is often narrower than that.
fn lm_course(n:vec3<f32>,down:vec2<f32>,y:f32,p:f32,lip:f32,fade:vec3<f32>,sun:vec3<f32>)->f32{
    let ys=fract(vec3(y-p*.667,y,y+p*.667)+vec3(1.));let l=fade.x+fade.y*smoothstep(vec3(0.),vec3(fade.z),ys);
    return (l.x*lm_relief(n,down,ys.x,lip,sun).x+l.y*lm_relief(n,down,ys.y,lip,sun).x+l.z*lm_relief(n,down,ys.z,lip,sun).x)/3.;
}

fn lm_seam(seam:f32,rib:f32)->f32{
    let forward=max(rib,0.);
    let back=max(-rib,0.);
    let a=1.+(1.-smoothstep(.02,.07,seam))*forward*.3-smoothstep(.84,.97,seam)*forward*.28;
    let b=1.+smoothstep(.93,.98,seam)*back*.3-(1.-smoothstep(.03,.16,seam))*back*.28;
    return a*b;
}

// q: metres on the slope, from lm_slope or the roof's own.
fn lm_tiles(c0:vec3<f32>,q:vec2<f32>,wp:vec2<f32>,n:vec3<f32>,w:f32,slate:bool)->vec3<f32>{
    let down=lm_down(n);
    let size=select(vec2(.26,.32),vec2(.3,.22),slate);
    let b=lm_blocks(q,size);
    let row=fract(q.y/size.y);
    let row_tone=.96+.08*lm_hash12(vec2(floor(q.y/size.y),4.7));
    let relief=lm_relief(n,down,row,.14,light.sun.xyz);
    let row_map=max(n.y,.3)*size.y;
    let overlap=lm_course(n,down,row,min(w*.35/row_map,.5),.14,vec3(.86,.16,.4),light.sun.xyz);
    var t=c0*(.9+.2*b.y);
    t*=mix(vec3(1.07,.95,.86),vec3(.95,1.,1.05),fract(b.y*7.3));
    t*=overlap;
    t*=(1.-.24*lm_line(b.x,.008,w*.7))*row_tone;
    let mean=c0*vec3(1.,.965,.945)*.98;
    let rows=mean*overlap*row_tone;
    let far=mean*.988*relief.y;
    let tiles_seen=1.-smoothstep(size.x*.25,size.x*.7,w);
    let rows_seen=1.-smoothstep(row_map*.3,row_map*.7,w);
    let c=mix(far,mix(rows,t,tiles_seen),rows_seen)*lm_mottle(q,w,row_map);
    return c*(.92+.16*lm_fbm(wp*.22));
}

fn lm_beaver_end(x:f32)->f32{let u=fract(x)*2.-1.;return 1.-.32*(1.-sqrt(max(0.,1.-u*u)));}
// The shadow under a course's round ends, averaged across the course and summed from its top to
// y: differences give what one pixel sees of a line much thinner than it.
fn lm_ends_sum(y:f32)->f32{let a=clamp(1.-(1.-y)/.32,0.,1.);return .32*(a-.5*(a*sqrt(max(0.,1.-a*a))+asin(a)));}
fn lm_beaver(c0:vec3<f32>,s:vec2<f32>,wp:vec2<f32>,n:vec3<f32>,w:f32)->vec3<f32>{
    let down=lm_down(n);
    let q=s/vec2(.18,.3);
    let row=floor(q.y);
    let fy=fract(q.y);
    let top=step(fy,lm_beaver_end(q.x));
    let under=(1.-top)*step(fy,lm_beaver_end(q.x+.5));
    let x=q.x+.5*(1.-top);
    let col=floor(x);
    let fx=fract(x);
    let h=lm_hash12(vec2(col,row*2.+(1.-top)));
    let batch=lm_noise(vec2(col,row)*vec2(.09,.13)+vec2(5.));
    let row_tone=.97+.06*lm_hash12(vec2(row,4.7));
    let relief=lm_relief(n,down,fy,.16,light.sun.xyz);
    let row_map=max(n.y,.3)*.3;
    let p=clamp(w*.35/row_map,.01,.5);
    let overlap=lm_course(n,down,fy,p,.16,vec3(.92,.1,.6),light.sun.xyz);
    // Tiles come out of the kiln unalike; here and there a roofer has laid a few new ones.
    var t=c0*(.80+.32*h);
    t*=mix(vec3(1.06,.97,.9),vec3(.9,.94,1.),fract(h*7.3));
    t*=mix(vec3(1.),vec3(1.20,1.06,.98),step(.80,batch+.10*h));
    let shape=overlap*mix(1.,mix(.45,.72,under),1.-top)*mix(.7,1.,smoothstep(0.,.05,min(fx,1.-fx)));
    let mean=c0*vec3(.95,.925,.92);
    let gap=(lm_ends_sum(fy+p)-lm_ends_sum(fy-p)+lm_ends_sum(fy+1.+p)-lm_ends_sum(fy+1.-p))/(2.*p);
    let course=overlap*(1.-.42*gap);
    let far=mean*(.99*.971)*relief.y;
    // The round ends are thinner than a pixel well before the tiles' own tones are: kept any
    // longer they turn into dashes.
    let ends_seen=1.-smoothstep(.030,.066,w);
    let tiles_seen=1.-smoothstep(.050,.126,w);
    let rows_seen=1.-smoothstep(row_map*.22,row_map*.6,w);
    let near=mix(mean,t,tiles_seen)*mix(course,shape,ends_seen)*row_tone;
    let c=mix(far*mix(vec3(1.),t/max(mean,vec3(.001)),tiles_seen*.8),near,rows_seen)*lm_mottle(s,w,row_map);
    return c*(.93+.14*lm_fbm(wp*.22));
}
