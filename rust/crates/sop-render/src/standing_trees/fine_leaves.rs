//! Installed Source leafState adapter; frozen tree shader/vertex ABI unchanged.
use anyhow::{Result,ensure};
const CODE:&str=include_str!("fine_leaves.wgsl");
const FIELDS:&str=",@location(10) leaf_across:vec3<f32>,@location(11) leaf_along:vec3<f32>,@location(12) leaf_crown:vec4<f32>";
const AXES:&str="o.leaf_across=(tree.matrix*vec4(across,0.)).xyz;o.leaf_along=(tree.matrix*vec4(along,0.)).xyz;let crown_edge=smoothstep(.7,1.05,length(position.xz))*(1.-smoothstep(.1,.45,position.y));o.leaf_crown=vec4((tree.matrix*vec4(position-vec3(0.,.1,0.),0.)).xyz,crown_edge);";
const FRAGMENT:&str="let leaf_state=source_leaf_state(i,front);";
pub(super) const CPU_BYTES:usize=3*(CODE.len()+FIELDS.len()+AXES.len()+FRAGMENT.len()+2*"i.tuft.z>=0.&&frame.weather.w<.5".len());
fn change(s:&mut String,old:&str,new:&str)->Result<()>{ensure!(s.matches(old).count()==1,"actual Source fine-leaf adapter moved: {old}");*s=s.replacen(old,new,1);Ok(())}
pub(super) fn shader(source:&str)->Result<String>{
 let mut s=source.replace("\r\n","\n");
 change(&mut s,"@interpolate(flat) kind:u32};",&format!("@interpolate(flat) kind:u32{FIELDS}}};"))?;
 change(&mut s,"o.state=vec4(bare,own,year,leafy);return o;",&format!("o.state=vec4(bare,own,year,leafy);{AXES}return o;"))?;
 // Existing weather.w is Source CANOPY_SHOWN, not the street-view bit.
 change(&mut s,"i.tuft.z>=0.&&frame.weather.w<.5","i.tuft.z>=0.&&frame.weather.w>.5")?;
 let head="@fragment fn fs_tree(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{";
 change(&mut s,head,&format!("{CODE}\n{head}{FRAGMENT}"))?;
 change(&mut s,"if(i.tuft.z>=0.){let rim=smoothstep(.72,.94,length(i.tuft.xy));c*=mix(1.,.5,rim);}n=select(-n,n,front);","c*=leaf_state.w;n=leaf_state.xyz;")?;
 Ok(s)
}
