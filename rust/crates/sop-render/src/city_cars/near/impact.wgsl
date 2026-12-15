
// car.ts SCRAPED, BROKEN_GLASS and webgpu/vehicles.ts crackFor.
// One signed varying: paint carries negative local displacement, glazing
// carries positive impact exposure. Never read a physics body in the pixel path.
fn impact_level(p:vec3<f32>,instance:u32)->f32 {
 var hit=0.;
 for(var j=0u;j<8u;j++){
  let b=dents_bank[instance].rows[2u*j+1u];
  if b.w<=0. {break;}
  let a=dents_bank[instance].rows[2u*j];
  let radius=abs(a.w);
  if radius==0. {continue;}
  let rel=p-a.xyz;
  var side=vec3(1.,0.,0.);
  if dot(b.xz,b.xz)>.1 {side=normalize(vec3(-b.z,0.,b.x));}
  let along=max(0.,dot(rel,b.xyz));
  let across=length(vec2(dot(rel,side),select(0.,dot(rel,cross(b.xyz,side)),a.w<0.)));
  hit+=b.w*(1.-smoothstep(.6*radius,1.8*radius,across))*(1.-smoothstep(1.6,2.6,along));
 }
 return min(3.,hit*(2./.24));
}
fn impact_vertex(p:vec3<f32>,normal:vec3<f32>,colour:vec3<f32>,painted:f32,
                 displacement:vec3<f32>,coach_glass:bool,instance:u32)->vec4<f32>{
 let own=u32(floor(painted))%16u;
 var level=0.;
 if (own&1u)!=0u {level=-length(displacement);}
 else if own==0u && (coach_glass || (dot(colour,vec3(.3,.59,.11))<.04 && colour.b>colour.r*1.25)) {
  level=impact_level(p,instance);
 }
 return vec4(normal,level);
}
fn impact_hash(c:vec2<f32>)->f32 {
 return fract(sin(dot(c,vec2(127.1,311.7)))*43758.5453);
}
fn impact_noise(p:vec2<f32>)->f32 {
 let i=floor(p);let f=fract(p);let u=f*f*(vec2(3.)-2.*f);
 return mix(mix(impact_hash(i),impact_hash(i+vec2(1.,0.)),u.x),
            mix(impact_hash(i+vec2(0.,1.)),impact_hash(i+vec2(1.)),u.x),u.y);
}
fn impact_line(d:f32,w:f32,aa:f32)->f32 {
 return clamp((w+.5*aa-d)/aa,0.,1.)*min(1.,2.*w/aa);
}
fn impact_scrape(c:vec3<f32>,p:vec3<f32>,push:f32,u:f32,fw:f32)->vec3<f32>{
 let amount=smoothstep(.05,.22,push);let share=amount*.14;
 let h=impact_hash(vec2(floor(u),floor(p.x*3.+p.z*3.)));
 let edge=abs(fract(u)-.5);
 var coverage=1.-step(.07,edge);
 if fw>0. {coverage=1.-smoothstep(.07,.07+fw,edge);}
 let line=step(h,share)*(.4+.6*fract(h*7.13))*coverage;
 return mix(c*(1.-.15*amount),vec3(.5,.51,.52),mix(line,share*.14,smoothstep(.4,1.2,fw)));
}
// rgb, frost (negative means missing glass). Keep the original fragment's
// alpha for undamaged material, including opaque windows and cab covers.
fn impact_glass(c:vec3<f32>,q:vec2<f32>,aa:f32,laminated:f32,level:f32)->vec4<f32>{
 let grid=q/.75;let cell=floor(grid);let f=fract(grid);
 var best=8.;var second=8.;var offset=vec2(0.);var seed=0.;
 for(var i=-1;i<=1;i++){for(var j=-1;j<=1;j++){
  let o=vec2(f32(i),f32(j));let a=cell+o;
  let hash=vec2(impact_hash(a),fract(sin(dot(a,vec2(269.5,183.3)))*43758.5453));
  let rel=o+(hash*.6+vec2(.2))-f;let d=length(rel);
  if d<best {second=best;best=d;offset=rel;seed=hash.x;}else{second=min(second,d);}
 }}
 let r=best*.75;
 var angle=0.;
 if best>0. {angle=atan2(offset.y,offset.x);}
 let spokes=floor(seed*5.)+9.;
 let s=angle/6.2832*spokes+seed*7.+sin(r*31.+angle*2.)*.12;
 let spoke=impact_line(abs(fract(s)-.5)*r*6.2832/spokes,.0006,aa)*(.8-.5*smoothstep(.25,.7,r));
 let k=r*16.+sin(angle*5.+seed*9.)*.15;
 let ring=impact_line(abs(fract(k)-.5)/16.,.0006,aa)*step(.45,impact_hash(vec2(floor(k),floor(s))))*(1.-smoothstep(.1,.26,r))*laminated;
 let seam=impact_line((second-best)*.375,.0006,aa)*.7;
 let crush=(1.-smoothstep(.006,.035,r))*laminated;
 let t=vec2(q.x*.88-q.y*.48,q.x*.48+q.y*.88)*100.;
 let v=t+vec2(sin(t.y*.37),sin(t.x*.41))*.3;
 let u=vec2(v.x+floor(v.y)*.5,v.y);
 let e=fract(u);let h=impact_hash(floor(u));
 let joint=impact_line(min(min(e.x,1.-e.y),min(e.y,1.-e.x))/100.,.00035,aa)*(.6-.6*smoothstep(.0018,.0035,aa));
 let tone=mix(.46,mix(.36,.56,h),1.-smoothstep(.0015,.005,aa));
 let tempered=1.-laminated;
 let gone=step(.64,impact_noise(q*1.7)+(h-.5)*(.06-.05*smoothstep(.0015,.004,aa)))*step(2.5,level)*tempered;
 if gone>.5 {return vec4(.02,.02,.022,-1.);}
 let lines=max(max(spoke,ring),max(seam,joint*tempered));
 let frost=tone*tempered;let pale=vec3(.72,.75,.77);
 return vec4(mix(mix(c,pale,frost*.55+crush*.45),pale,lines),max(frost,max(crush,lines)));
}
fn impact_finish(c:vec3<f32>,p:vec3<f32>,impact:vec4<f32>,windows:bool)->vec4<f32>{
 // Derivatives must be in uniform control flow, before the impact branches.
 let u=p.y*100.+sin(p.x*4.1+p.z*3.7)*1.5;let fw=fwidth(u);
 let n=abs(impact.xyz);let side=n.z>=max(n.x,n.y);
 let q=select(select(p.xz,p.zy,n.x>=n.y),p.xy,side);
 let aa=max(.0002,max(fwidth(q.x),fwidth(q.y)));
 if impact.w< -.002 {return vec4(impact_scrape(c,p,-impact.w,u,fw),0.);}
 if windows && impact.w>1.5 {
  return impact_glass(c,q,aa,select(0.,1.,impact.x>.25 && p.x>0. && !side),impact.w);
 }
 return vec4(c,0.);
}
fn impact_alpha(alpha:f32,frost:f32)->f32 {
 return select(mix(alpha,.94,frost),0.,frost<0.);
}
