//! Lossless transport of the unchanged337-vec4 Source M013 packed record.
//! Referenced skin bones are fetched lazily; fragments read only dye/control.
use super::{Mode,replace_one};
use anyhow::{Result,ensure};
pub fn bytes(capacity:usize)->usize{(capacity*crate::city_avatars::PACKED_POSE_BYTES).div_ceil(4096)*4096}
pub fn shader(mut s:String,mode:Mode)->Result<String>{
    if mode == Mode::Storage {
        // Keep the 80-bone array addressable. Loading Pose by value before
        // dynamic joint indexing can materialize all 5376 bytes in each
        // vertex invocation. Phone and dye paths need no skin data at all.
        for (old, new, count) in [
            ("let pose=poses[instance].pose;", "", 2),
            ("let pose=poses[in.person].pose;", "", 1),
            ("pose.body.bones[in.joints[i]]", "poses[instance].pose.body.bones[in.joints[i]]", 1),
            ("pose.body.model", "poses[instance].pose.body.model", 1),
            ("pose.body.normal", "poses[instance].pose.body.normal", 6),
            ("pose.phone_model", "poses[instance].pose.phone_model", 1),
            ("pose.phone_normal", "poses[instance].pose.phone_normal", 3),
            ("pose.body.top", "poses[in.person].pose.body.top", 2),
            ("pose.body.bottom", "poses[in.person].pose.body.bottom", 2),
        ] {
            ensure!(s.matches(old).count()==count,"Source M013 storage expression moved: {old}");
            s=s.replace(old,new);
        }
        return Ok(s);
    }
    replace_one(&mut s,"struct CityPose {pose:Pose,control:vec4<u32>};\n@group(1) @binding(0) var<storage,read> poses:array<CityPose>;","@group(1) @binding(0) var city_pose_texture:texture_2d<u32>;")?;
    for (old,new,count) in [
        ("let pose=poses[instance].pose;","",2usize),
        ("let pose=poses[in.person].pose;","let city_top=city_word(in.person*337u+7u);let city_bottom=city_word(in.person*337u+8u);",1),
        ("poses[instance].control.x","city_control(instance).x",1),
        ("pose.body.bones[in.joints[i]]","city_bone(instance,in.joints[i])",1),
        ("pose.body.model","city_body_model",1),
        ("pose.body.normal","city_body_normal",6),
        ("pose.phone_model","city_phone_model",1),
        ("pose.phone_normal","city_phone_normal",3),
        ("pose.body.top","city_top",2),
        ("pose.body.bottom","city_bottom",2),
    ]{
        ensure!(s.matches(old).count()==count,"Source M013 texture ABI expression moved: {old}");s=s.replace(old,new);
    }
    let body="@vertex fn vs_body(in:Input,@builtin(instance_index) instance:u32)->Output {";
    replace_one(&mut s,body,&format!("{body}\n let city_body_model=city_matrix(instance*337u);let city_body_normal=array<vec4<f32>,3>(city_word(instance*337u+4u),city_word(instance*337u+5u),city_word(instance*337u+6u));"))?;
    let phone="@vertex fn vs_phone(in:Input,@builtin(instance_index) instance:u32)->Output {";
    replace_one(&mut s,phone,&format!("{phone}\n let city_phone_model=city_matrix(instance*337u+329u);let city_phone_normal=array<vec4<f32>,3>(city_word(instance*337u+333u),city_word(instance*337u+334u),city_word(instance*337u+335u));"))?;
    s.push_str("\nfn city_word(at:u32)->vec4<f32>{return bitcast<vec4<f32>>(textureLoad(city_pose_texture,vec2<i32>(i32(at%256u),i32(at/256u)),0));}\nfn city_matrix(at:u32)->mat4x4<f32>{return mat4x4<f32>(city_word(at),city_word(at+1u),city_word(at+2u),city_word(at+3u));}\nfn city_bone(person:u32,joint:u32)->mat4x4<f32>{return city_matrix(person*337u+9u+joint*4u);}\nfn city_control(person:u32)->vec4<u32>{let at=person*337u+336u;return textureLoad(city_pose_texture,vec2<i32>(i32(at%256u),i32(at/256u)),0); }\n");
    ensure!(!s.contains("poses[")&&!s.contains("pose.body")&&!s.contains("pose.phone"),"unhandled Source M013 pose read");Ok(s)
}
