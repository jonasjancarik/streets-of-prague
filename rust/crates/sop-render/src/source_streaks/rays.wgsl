@group(2) @binding(25) var wet_scene:acceleration_structure;

// The projection of a box along the ray is bounded by three pairs of
// parallel lines. Measure clearance to the closest silhouette edge in metres.
fn wet_clearance(axis:vec3f,centre:vec3f,u:vec3f,v:vec3f)->f32{
 let l2=dot(axis,axis);
 if l2<1e-10 {return 1e4;}
 return (abs(dot(axis,u))+abs(dot(axis,v))-abs(dot(axis,centre)))*inverseSqrt(l2);
}

fn wet_transmission(hit:RayIntersection,start:vec3f,dir:vec3f,d:f32,radius:f32)->f32{
 let end=smoothstep(.08,.26,d-hit.t);
 if hit.instance_custom_data==1u {
  // The box is twice as wide as the actor. Intersect the actual
  // ellipsoid in local space and integrate the projected lamp radius
  // across both sides of the silhouette, including rays that just miss.
  let extent=vec3f(2.,1.,2.);
  let o=(hit.world_to_object*vec4f(start,1.))*extent;
  let v=(hit.world_to_object*vec4f(dir,0.))*extent;
  let t=clamp(-dot(o,v)/dot(v,v),0.,d);
  let p=o+v*t;
  let m=hit.object_to_world;
  let axes=vec3f(length(m[0]),length(m[1]),length(m[2]))/extent;
  let q=length(p);
  let scale=max(q,.01)/max(length(p/axes),.01/min(axes.x,axes.z));
  let width=min(.95*scale,.035+min(radius,.30)*(t/d));
  let coverage=1.-smoothstep(-width,width,(q-1.)*scale);
  return 1.-end*coverage*(1.-smoothstep(.85,1.,abs(p.y)));
 }
 let m=hit.object_to_world;
 let centre=m[3]-start;
 let x=wet_clearance(cross(dir,m[0]),centre,m[1],m[2]);
 let y=wet_clearance(cross(dir,m[1]),centre,m[2],m[0]);
 let z=wet_clearance(cross(dir,m[2]),centre,m[0],m[1]);
 let width=.035+min(radius,.6)*(hit.t/d);
 let shadow=smoothstep(0.,width,min(x,min(y,z)));
 return 1.-shadow*end;
}

// One deterministic visibility ray. The blocker transform gives continuous
// penumbra coverage without quantised multi-ray bands or temporal dithering.
fn wet_visibility(origin:vec3f,ray:vec3f,radius:f32)->f32{
 let start=origin+vec3f(0.,.035,0.);
 let to=ray-vec3f(0.,.035,0.);
 let d=length(to);
 if d<.24 {return 1.;}
 let dir=to/d;
 var q:ray_query;
 // A grazing edge can be in front of an opaque wall or a parked car.
 // The nearest triangle alone would flash the light back on at that
 // edge. Take the darkest coverage along the segment. This is independent
 // of traversal order and never doubles a shadow at a box's exit face.
 rayQueryInitialize(&q,wet_scene,RayDesc(RAY_FLAG_FORCE_NO_OPAQUE,255u,.025,d-.08,start,dir));
 var shown=1.;
 while rayQueryProceed(&q) {
  let hit=rayQueryGetCandidateIntersection(&q);
  shown=min(shown,wet_transmission(hit,start,dir,d,radius));
  if shown<=.001 {
   rayQueryTerminate(&q);
   return 0.;
  }
 }
 return shown;
}
