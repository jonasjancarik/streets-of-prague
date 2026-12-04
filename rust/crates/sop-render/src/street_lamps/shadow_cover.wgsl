// Source lamps.ts/webgpu/lamps.ts rounded body/cabin and body/head stretches.
// The signed half-length/half-width encode Source cars, people and cycle frames.
fn through(O:vec3<f32>,D:vec3<f32>,lo:vec3<f32>,hi:vec3<f32>,r:f32)->vec2<f32>{
 let t1=(lo-O)/D;let t2=(hi-O)/D;let tn=min(t1,t2);let tf=max(t1,t2);
 let t0=max(max(max(tn.x,tn.y),tn.z),0.);let t3=min(min(min(tf.x,tf.y),tf.z),1.);
 let m=O+D*(t0+t3)*.5;let half=(hi.xz-lo.xz)*.5;let c=abs(m.xz-(hi.xz+lo.xz)*.5);
 let keep=select(1.,1.-smoothstep(-.06,.06,length(max(c-half+r,vec2(0.)))-r),r>0.);
 return vec2(max(t3-t0,0.)*length(D)*keep,t3);
}
fn blocked(s:vec2<f32>,len:f32)->f32{return .92*smoothstep(0.,max(select(frame.shadow.y,frame.shadow.w,layer.x>=3u),.2+.06*(1.-s.y)*len),s.x);}
fn cover(id:i32,i:Out)->f32{
 if(id<0){return 0.;}let block=blocks[u32(id)];let a=block.at;let b=block.shape;let sd=vec2(-a.w,a.z);
 let bike=f32(b.x<=0.&&b.y<=0.);let car=f32(b.x<=0.)-bike;let person=f32(b.y<=0.)-bike;
 let hl=abs(b.x);let hw=abs(b.y);let r=car*.35+person*min(hl,hw);
 if(layer.x==2u&&i.lamp.y>=b.z){return 0.;}
 if(frame.shadow.x<1.5){let o=i.point-a.xy;let l=vec2(dot(o,a.zw),dot(o,sd));let d=length(max(abs(l)-vec2(hl,hw)+r,vec2(0.)))-r;return .55*(1.-smoothstep(0.,1.2,d))*(1.-smoothstep(1.5,3.,abs(i.height+frame.control.x-b.w)));}
 let o=i.lamp.xz-a.xy;let e=i.point-a.xy;let O=vec3(dot(o,a.zw),i.lamp.y-b.w,dot(o,sd));
 var D=vec3(dot(e,a.zw),i.height+frame.control.x-b.w,dot(e,sd))-O;D+=select(vec3(-.0001),vec3(.0001),D>=vec3(0.));
 let H=b.z-b.w;let len=length(D);let shaped=car+person;let belt=H*mix(1.,mix(.62,.83,person),shaped);
 let body=through(O,D,vec3(-hl,(1.-person)*.12,-hw),vec3(hl,belt,hw),r);
 let back=mix(.72,.67,person);let front=mix(.38,.67,person);let across=mix(.8,.42,person);
 let top=through(O,D,vec3(-hl*back,belt,-hw*across),vec3(hl*front,H,hw*across),select(r*.6,min(hl*.67,hw*.42),person>.5));
 return blocked(vec2(body.x+top.x*shaped,max(body.y,top.y*shaped)),len)*(1.-bike*.5);
}
