// Each six-vertex ribbon has the same side order, including the second,
// vertical face of thin cables. Interpolate camera-relative metres so fine
// derivatives remain stable far from the origin of the map.
struct WireOut {
 @builtin(position) clip:vec4<f32>,
 @location(0) depth:f32,
 @location(1) offset_side:vec4<f32>,
};
@vertex fn vs_wire(@location(0) position:vec3<f32>,@builtin(vertex_index) vertex:u32)->WireOut {
 var out:WireOut;
 out.clip=camera.view_projection*vec4(position,1.);
 out.depth=out.clip.w;
 let i=vertex%6u;
 let side=select(-1.,1.,i==0u || i==2u || i==3u);
 out.offset_side=vec4(position-camera.eye.xyz,side);
 return out;
}

@fragment fn fs_wire(in:WireOut)->@location(0) vec4<f32>{
 var c=material.wire.rgb;
 if material.beams[0].w>0. {
  let dx=dpdx(in.offset_side);
  let dy=dpdy(in.offset_side);
  // Travel along a constant ribbon side to recover the actual sagging axis.
  let axis=dx.xyz*dy.w-dy.xyz*dx.w;
  let t=axis*inverseSqrt(max(dot(axis,axis),1.e-16));
  let view=-in.offset_side.xyz;
  let v=view*inverseSqrt(max(dot(view,view),.0001));
  var shine=vec3(0.);
  for(var i=0u;i<4u;i++){
   let at=material.beams[i*3u];
   if at.w<=0. {break;}
   let cone=material.beams[i*3u+1u];
   let ray=in.offset_side.xyz-at.xyz;
   let along=dot(cone.xy,ray.xz);
   let side=abs(dot(vec2(-cone.y,cone.x),ray.xz));
   // Only the faint spill above the dipped beam catches overhead metal.
   let reach=smoothstep(1.,6.,along)*(1.-smoothstep(.65,1.2,along/cone.z));
   let height=1.-smoothstep(.24,.62,abs(ray.y)/max(along,1.));
   let width=1.-smoothstep(.35,1.,side/(.9+cone.w*max(along,0.)/cone.z));
   let d2=max(dot(ray,ray),1.);
   let l=-ray*inverseSqrt(d2);
   // A cylinder has a mirror normal for any half vector perpendicular
   // to its axis. Integrate across the unresolved width of the cable.
   let slope=dot(l+v,t);
   let glint=exp2(-62.*slope*slope);
   let grazing=1.-max(dot(v,l),0.);
   let energy=(.015+glint*(.27+.38*grazing))*at.w*reach*height*width;
   shine+=material.beams[i*3u+2u].rgb*(energy/(1.+d2*.006));
  }
  c+=shine*(1.-smoothstep(38.,64.,length(view)));
 }
 return wire_fog(vec4(c,1.),in.depth);
}
