// Clip position of a vertex by way of its offset from the eye. Kilometres from the city's
// origin the plain `view_projection*world` loses centimetres of depth, and surfaces a few
// millimetres apart show through each other. Use both, and never add the eye back in between:
//   let near=eye_offset(model,position,camera.eye.xyz);
//   out.clip=eye_clip(camera.view_projection,near,camera.eye.xyz);
fn eye_offset(model:mat4x4<f32>,position:vec3<f32>,eye:vec3<f32>)->vec3<f32>{return (model*vec4(position,0.)).xyz+(model[3].xyz-eye);}
fn eye_clip(view_projection:mat4x4<f32>,near:vec3<f32>,eye:vec3<f32>)->vec4<f32>{return view_projection*vec4(near,0.)+view_projection*vec4(eye,1.);}
