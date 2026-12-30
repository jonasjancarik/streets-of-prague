// The same water coverage, bump normal and raindrops as the ground shader.
// Every receiver tests only the sources in its horizontal sector. No proxy
// strip, screen-space visibility test, or depth bias on the tram crossing.
struct WetEmitter { at:vec4f, colour:vec4f, axes:vec4f };
struct WetSources { control:vec4f, sectors:array<vec4u,128>, lights:array<WetEmitter,128> };
@group(2) @binding(24) var<uniform> wet_sources:WetSources;
fn wet_visibility(origin:vec3f,ray:vec3f,radius:f32)->f32{return 1.;}
fn wet_lamp_list()->bool{return asphalt_frame.control.y>.5 && wet_sources.control.w>0.;}

// The three local shadow maps follow the camera. They refine visibility
// where present, never the number, position or energy of the lamp lobes.
fn wet_lamp_shadow(ordinal:i32,w:vec3f,ray:vec3f,coarse:f32)->f32{
 let slots=lamp_frame.selected.xyz==vec3i(ordinal);
 if !any(slots) {return coarse;}
 let i=select(select(2u,1u,slots.y),0u,slots.x);
 let weight=lamp_frame.close[i].dir.w;
 // A posed mesh and its ray proxy describe the same blocker. Let the
 // more detailed shadow take over gradually, without stacking both.
 return mix(coarse,source_lamp_gloss(i,w,ray,coarse),smoothstep(0.,1.,weight));
}

fn wet_highlights(w:vec3f,n:vec3f,view:vec3f)->vec3f{
 if n.y<=.28 || !wet_lamp_list() {return vec3f(0.);}
 let control=wet_sources.control;
 let distance_to_eye=length(w.xz-asphalt_frame.eye.xz);
 if distance_to_eye<.04 {return vec3f(0.);}
 let bearing=(w.xz-asphalt_frame.eye.xz)/distance_to_eye;
 let index=u32(floor(fract(atan2(bearing.y,bearing.x)*.15915494309)*128.))%128u;
 let sector=wet_sources.sectors[index];
 if all(sector==vec4u(0u)) {return vec3f(0.);}
 let p=vec2f(w.x,-w.z);
 // Anchor the facets to the pavement and progressively integrate the
 // unresolved bands. Only raindrops disturb the level pools.
 let grain=1.-smoothstep(.007,.032,wet_pixel);
 let broad=1.-smoothstep(.032,.16,wet_pixel);
 let micro=(vec2f(road_noise(p*34.),road_noise(p*34.+vec2f(19.)))-.5)*(.11*grain);
 let ripple=(vec2f(road_noise(p*8.+vec2f(5.)),road_noise(p*8.+vec2f(31.)))-.5)*(.05*broad);
 let facet=clamp(n.xz,vec2f(-.22),vec2f(.22))*.46+micro+ripple;
 let still=vec2f(-wet_lean.x,wet_lean.y)+ripple*(.25+.68*control.y);
 let strength=smoothstep(.03,.38,control.x)*lamp_frame.control.y*smoothstep(.28,.8,n.y);
 var sum=vec3f(0.);
 for(var word=0u;word<4u;word++){
  var mask=sector[word];
  while mask!=0u {
   let id=word*32u+firstTrailingBit(mask);
   mask=mask&(mask-1u);
   let lamp=wet_sources.lights[id];
   let cosine=dot(lamp.axes.xy,bearing);
   if cosine<=lamp.colour.w {continue;}
   let edge=smoothstep(lamp.colour.w,mix(lamp.colour.w,1.,.62),cosine);
   let delta=lamp.at.xyz-w;
   if delta.y<=.015 {continue;}
   // Find the point on the aperture closest to this vertical reflection plane.
   // The glass runs along the facade. A camera-facing proxy would pass through
   // its own wall on one side and stick out over the pavement on the other.
   let tangent=vec3f(-bearing.y,0.,bearing.x);
   let fixed_lamp=lamp.at.w<0.;
   let radius=abs(lamp.at.w);
   let window=radius>.5 && !fixed_lamp && any(lamp.axes.zw!=vec2f(0.));
   let axis=select(tangent,vec3f(lamp.axes.w,0.,-lamp.axes.z),window);
   let offset=dot(tangent,delta)/max(.08,dot(axis,tangent));
   let ray=delta-axis*clamp(offset,-radius,radius);
   let r2=max(.01,dot(ray,ray));
   let direction=ray*inverseSqrt(r2);
   var beam=1.;
   if !fixed_lamp && any(lamp.axes.zw!=vec2f(0.)) {
    beam=smoothstep(.05,.58,-dot(direction.xz,lamp.axes.zw));
   }
   let h=view+direction;
   let slope=h.xz/max(h.y,.035);
   let film=slope-facet;
   let pool=slope-still;
   let film_lobe=exp2(-dot(film,film)*55.);
   let pool_lobe=exp2(-dot(pool,pool)*360.);
   let lobe=film_lobe*clamp(wet_film,0.,1.4)+pool_lobe*wet_pool*1.95;
   if !fixed_lamp && beam*edge*lobe<.0005 {continue;}
   let nv=clamp(dot(normalize(h),view),0.,1.);
   let e=1.-nv;let e2=e*e;
   let fresnel=.045+.955*e2*e2*e;
   let falloff=1./(1.+r2*.0018);
   var power=beam*edge*lobe*control.w*fresnel*falloff;
   if fixed_lamp {
    // At higher angles the bulb also glints in the clear coat. The
    // road, setts and pavement share this lobe but keep their own facets.
    let k=.012/(.012+.5*dot(film,film));
    let coat=k*k*clamp(wet_film,0.,1.4)+pool_lobe*wet_pool*.72;
    let reach=(1.-smoothstep(16.,44.,sqrt(r2)))/(1.+r2*.006);
    power=power*.58+edge*coat*.78*reach;
    if power<.0004 {continue;}
   }
   // A narrow lens is one area light. Test its centre for visibility
   // even when a facet reflects the edge of the glass. Large windows
   // instead reflect the local section of the facade.
   var visible=wet_visibility(w,select(delta,ray,window),radius);
   if fixed_lamp {visible=wet_lamp_shadow(i32(lamp.axes.z),w,delta,visible);}
   sum+=lamp.colour.rgb*(power*visible);
  }
 }
 return sum*strength;
}
