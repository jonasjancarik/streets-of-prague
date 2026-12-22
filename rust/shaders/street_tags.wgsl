// buildings.ts wallTags. Coverage, in linear space, in the first two layers of the array.
@group(1) @binding(14) var wall_scans:texture_2d_array<f32>;
@group(1) @binding(15) var wall_scan_sampler:sampler;
fn tag_hash(p:vec2<f32>)->f32{
 var v=fract(p.xyx*.1031);v+=vec3(dot(v,v.yzx+vec3(33.33)));return fract((v.x+v.y)*v.z);
}
fn spray(p:f32)->vec3<f32>{
 if p<.46{return vec3(.012,.012,.014);}
 if p<.58{return vec3(.50,.51,.52);}
 if p<.68{return vec3(.74,.73,.70);}
 if p<.78{return vec3(.36,.035,.03);}
 if p<.87{return vec3(.03,.07,.30);}
 if p<.93{return vec3(.04,.20,.09);}
 return vec3(.42,.08,.26);
}
fn tag_cell(x:f32,seed:f32,width:f32,salt:f32)->vec2<f32>{
 let along=x/width+tag_hash(vec2(seed,salt))*7.;
 return vec2(fract(along)*width,tag_hash(vec2(floor(along),seed+salt)));
}
fn tag_position(cell:vec2<f32>,y:f32,span:f32,w:f32,middle:f32,slant:f32)->vec3<f32>{
 let p=vec2(cell.x-mix(w*.5,span-w*.5,fract(cell.y*53.7)),y-middle);
 let q=vec2(-(p.x+p.y*slant),p.x*slant-p.y)/vec2(w,w*.5);
 return vec3(q,step(abs(q.x),.5)*step(abs(q.y),.5));
}
fn tag_sample(uv:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>)->f32{
 // The sheet of 2048 by 1536 lies in three rows, each cut in two halves laid one above the
 // other in a square of 1024: the rows are layer 0 grey, layer 0 alpha and layer 1 grey.
 let row=clamp(floor(uv.y*3.),0.,2.);let right=step(.5,uv.x);
 let at=vec2(uv.x*2.-right,(right+uv.y*3.-row)*.5);let k=vec2(2.,1.5);
 let ink=textureSampleGrad(wall_scans,wall_scan_sampler,at,i32(row*.5),dx*k,dy*k);
 return select(ink.g,ink.a,row==1.);
}
fn wall_tags(base:vec3<f32>,f:vec4<f32>,world:vec3<f32>,dx:vec2<f32>,dy:vec2<f32>,more:f32)->vec3<f32>{
 let footprint=length(abs(dx)+abs(dy));
 if f.y>=2.5 || footprint>=.12{return base;}
 let seed=(floor(fract(f.w)*32768.)+.5)/32768.*97.;
 let weight=fade(footprint,.028,.098);
 let hood=vnoise(world.xz*.0045+vec2(17.3));
 let luck=tag_hash(vec2(seed,3.1));
 let rate=(clamp((hood-.3)*2.4,0.,1.)*mix(smoothstep(.2,.75,luck),1.,more)
  +smoothstep(.93,1.,luck)*.25)*(1.+more)+more*.12;
 let buff=tag_cell(f.x,seed,2.9,5.);
 let bw=mix(.9,2.3,fract(buff.y*17.3));
 let top=mix(1.1,2.1,fract(buff.y*29.1))+vnoise(vec2(f.x*7.,seed))*.05;
 let bx=abs(buff.x-1.45)-bw*.5+vnoise(vec2(f.y*9.,seed))*.03;
 let over=(1.-smoothstep(0.,footprint+.006,max(bx,max(f.y-top,.42-f.y))))*step(buff.y,rate*.25+.02)*weight;
 let paint=mix(base,dot(base,vec3(.299,.587,.114))*vec3(1.02,1.,.96),fract(buff.y*71.9)*.6)*mix(.93,1.17,fract(buff.y*41.3));
 var c=mix(base,paint,over*.9);
 let big=tag_cell(f.x,seed,4.6,9.);
 let w=mix(1.5,2.5,fract(big.y*13.1));
 let pos=tag_position(big,f.y,4.6,w,mix(.95,1.45,fract(big.y*37.9)),(fract(big.y*91.7)-.5)*.12);
 let tile=floor(fract(big.y*vec2(19.3,113.9))*vec2(3.,2.));
 let size=vec2(.25,1./6.);
 let scale=size/vec2(w,w*.5);
 let uv=(tile+pos.xy+vec2(.5))*size;
 let coverage=pos.z*step(big.y,rate*.22)*weight*mix(.6,.95,fract(big.y*7.7));
 let pick_fill=fract(big.y*61.3);
 let fill=select(select(spray(fract(big.y*23.9)*.4+.6),vec3(.80,.78,.72),pick_fill<.75),vec3(.62,.63,.64),pick_fill<.5);
 c=mix(c,fill,tag_sample(uv+vec2(0.,2./3.),dx*scale,dy*scale)*coverage);
 c=mix(c,vec3(.014,.014,.016),tag_sample(uv+vec2(0.,1./3.),dx*scale,dy*scale)*coverage);
 for(var i=0;i<2;i++){
  let span=select(1.7,2.3,i==1);
  let tag=tag_cell(f.x,seed,span,f32(i+1));
  let r=fract(tag.y*13.1);
  let width=mix(.55,1.5,r*(r*.5+.5));
  let at=tag_position(tag,f.y,span,width,mix(.95,1.8,fract(tag.y*37.9)),(fract(tag.y*91.7)-.5)*.34);
  let t=floor(fract(tag.y*vec2(19.3,113.9))*vec2(8.,4.));
  let tiles=vec2(.125,1./12.);
  let k=tiles/vec2(width,width*.5);
  let ink=tag_sample((t+at.xy+vec2(.5))*tiles,dx*k,dy*k);
  let painted=at.z*step(tag.y,rate*select(1.,.55,i==1))*weight;
  c=mix(c,spray(fract(tag.y*23.9)),ink*painted*mix(.45,.96,fract(tag.y*7.7)));
 }
 return c;
}
