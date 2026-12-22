// What the mouldings, reveals, frames and steps of the authored blocks are made of. Read once
// per pixel by read_stone; the shared stone shader then takes it as colour and as relief.
var<private> stone_scan:Scan;var<private> stone_warm:vec3<f32>;var<private> stone_turn:f32;var<private> blocks_near:f32;
fn read_stone(input:Output,f:vec4<f32>,width:f32){
 stone_scan=Scan(1.,vec2(0.),.9);stone_warm=vec3(.275,.265,.248);blocks_near=0.;stone_turn=0.;
 let code=relief_code(max(input.detail.x-1000.,0.));let n=normalize(input.geometry_normal);let kind=floor(input.detail.z+.5);
 let house=f32(u32(fract(f.w)*32768.));let p=block_point(f.xy,input.detail.w,n,code.y)+vec2(fract(house*.137),fract(house*.311))*5.;
 let dx=dpdxCoarse(p);let dy=dpdyCoarse(p);if(input.detail.x<999.5){return;}
 blocks_near=fade(width,.022,.07);if(blocks_near<=0.){return;}
 stone_turn=code.y;var what=STUCCO;
 // Window frames cut in stone are sandstone, on some houses granite like every step.
 if(kind==4.){let h=trim_hash(vec2(house,3.));let frame_=step(input.detail.w,.031);what=select(GRANITE,SANDSTONE,frame_*h>.25);stone_warm=mix(stone_warm,vec3(.46,.40,.315),frame_*(.35+.65*h));}
 // The scanned sandstone was hewn; dressed frames show the same tooling at half the size.
 let fine=select(1.,1.9,what==SANDSTONE);stone_scan=wall_scan(what,p*fine,dx*fine,dy*fine);stone_scan.slope=stone_scan.slope*blocks_near*select(1.,.62,what==SANDSTONE);
}
fn block_view(input:Output,f:vec4<f32>)->vec3<f32>{
 if(blocks_near<=0.){return relief_view(input,f);}
 return normalize((transforms.view*vec4(transforms.relief_normal*block_normal(normalize(input.geometry_normal),stone_scan.slope,stone_turn),0.)).xyz);
}
// Dirt washed off a window ledge on to the stucco below it: tongues along its whole
// width, and a thread or two from each end that runs further.
fn ledge_dirt(input:Output,f:vec4<f32>,width:f32)->f32{
 let list=u32(relief_code(input.detail.x-1000.).x+.5);if(list==0u||abs(input.geometry_normal.y)>.5){return 0.;}
 let cell=relief_cell(f);let open=relief_opening(list,cell.z);let d=open.y-cell.y-.09;if(open.z<=open.x||d<=0.||d>1.6){return 0.;}
 let house=f32(u32(fract(f.w)*32768.)%997u);let which=vec2(floor(f.x-cell.x+.5),floor(f.y-cell.y+.5)+house);let age=.5+.5*trim_hash(vec2(house*1.37+3.,house*.61+11.));
 let under=smoothstep(open.x-.14,open.x-.02,cell.x)*(1.-smoothstep(open.z+.02,open.z+.14,cell.x));
 let tongue=.04+.75*pow(vnoise(vec2(f.x*9.+which.x*3.,which.y))*.6+vnoise(vec2(f.x*33.,which.y+4.))*.4,2.);
 var dirt=under*(1.-smoothstep(tongue*.15,tongue,d))*.85;
 for(var k=0;k<2;k++){
  let much=trim_hash(which+vec2(f32(k)*5.,1.7));let long=mix(.3,1.5,much);let wander=(vnoise(vec2(f.y*2.3,which.x+f32(k)*9.))-.5)*.16*min(d*1.5,1.);
  let x=cell.x-select(open.x-.08,open.z+.08,k==1)+wander;let broad=.008+d*.05;
  dirt=max(dirt,exp(-x*x/(broad*broad))*(1.-smoothstep(long*.2,long,d))*mix(.45,1.,vnoise(vec2((f.x+wander)*85.,f.y*1.3))));
 }
 return dirt*age*fade(width,.05,.16);
}
