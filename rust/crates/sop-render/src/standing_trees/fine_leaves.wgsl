// Genuine webgpu/trees.ts leafState. Derivatives are evaluated before any discard.
fn source_leaf_state(i:Out,front:bool)->vec4<f32>{
 let tw=fwidth(length(i.tuft.xy));let sd=1.-smoothstep(.3,1.05,length(fwidth(i.tuft.xy*8.)));
 var normal=normalize(i.normal)*select(-1.,1.,front);var crease=1.;
 if(source_look_enabled()&&i.tuft.z>=0.&&tw<.3){
  let r=length(i.tuft.xy);let s=i.tuft.z*TAU;let k=TAU/5.;let a0=atan2(i.tuft.y,i.tuft.x);let top_edge=.44+cos((a0+s)*5.+3.1416)*.1;let top=step(r,top_edge);let a=a0+s+top*k*.5+r*.7;let f=a/k+.5;let leaf=floor(f);let mid=leaf*k-s-top*k*.5;
  let t=normalize(i.leaf_across);let b=normalize(i.leaf_along);let n0=normalize(cross(t,b));let n=select(n0,-n0,dot(n0,normal)<0.);let rnd=fract(sin(leaf*12.9+floor(i.tuft.z*4096.)*.01074)*43758.5);let tilt=mix(.95,.45,top)*(rnd*.8+.6)*smoothstep(.08,.22,r);let ln=normalize(n+(t*cos(mid+rnd-.5)+b*sin(mid+rnd-.5))*tilt);normal=normalize(mix(normal,ln,.6));
  let fr=fract(f);let gap=min(fr,1.-fr)*k*r;let w=tw+.008;crease=mix(.78,1.,smoothstep(0.,w*1.5,gap)+(1.-smoothstep(.1,.2,r)))*mix(.75,1.,smoothstep(0.,w*1.5,abs(r-top_edge)));
  if(sd>.01){let sl=small_leaves(i.tuft.xy*8.);let jit=vec2(hash12(sl.yy*91.),hash12(sl.yy*37.+vec2(3.)))-.5;normal=normalize(normal+(t*(sl.z*1.3+jit.x*.7)+b*(sl.w*1.3+jit.y*.7))*sd);crease*=mix(1.,(.78+sl.y*.38)*mix(.7,1.,smoothstep(0.,.12,sl.x)),sd);}
 }
 // Source TUFT_RIM and CROWN are independent of LEAVES/Look.
 if(i.tuft.z>=0.){crease*=mix(.5,1.1,1.-smoothstep(.35,.85,length(i.tuft.xy)));normal=normalize(mix(normal,normalize(i.leaf_crown.xyz),.5));crease*=mix(1.,.5,i.leaf_crown.w);}
 return vec4(normal,crease);
}
