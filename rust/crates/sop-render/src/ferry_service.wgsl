// Source boats.ts / vehicleFittings.ts / wear.ts / webgpu/wake.ts.
struct FerryPose{model:mat4x4<f32>,normal:mat4x4<f32>,control:vec4<f32>};
@group(1)@binding(0)var<storage,read> ferry:array<FerryPose>;
struct FerryOutput{
 @builtin(position)clip:vec4<f32>,@location(0)n:vec3<f32>,@location(1)c:vec3<f32>,
 @location(2)world:vec3<f32>,@location(3)local:vec3<f32>,@location(4)local_n:vec3<f32>,
 @location(5)depth:f32,@location(6)glow:f32,@location(7)@interpolate(flat)role:u32,
 @location(8)uv:vec2<f32>,@location(9)opacity:f32,
};
@vertex fn vs_ferry(@location(0)p:vec3<f32>,@location(1)n:vec3<f32>,@location(2)c:vec3<f32>,@location(3)glow:f32,@location(4)uv:vec2<f32>,@builtin(instance_index)i:u32)->FerryOutput{
 let pose=ferry[i];let world=pose.model*vec4(p,1.);var o:FerryOutput;
 o.clip=camera.view_projection*world;o.world=world.xyz;o.n=(pose.normal*vec4(n,0.)).xyz;
 o.local=p;o.local_n=n;o.c=c;o.depth=o.clip.w;o.glow=glow;o.role=u32(pose.control.x);o.opacity=pose.control.y;o.uv=uv;return o;
}
fn ferry_wear(c0:vec3<f32>,p:vec3<f32>,n:vec3<f32>,fine:f32)->vec3<f32>{
 let along=p.x*.83+p.z*1.07;let q=vec2(along,p.y);
 let m=tram_noise(q*1.6+3.1)*.65+mix(.5,tram_noise(q*4.3+7.7),fine)*.35;
 var c=c0*(1.+FERRY_WEAR_MOTTLE*(m-.5)*2.);
 let s=tram_noise(vec2(along*9.,p.y*.7+along*.3));
 c=mix(c,vec3(.1,.095,.085),FERRY_WEAR_STREAKS*.6*(1.-abs(n.y))*fine*smoothstep(.5,.9,s)*(.5+m));
 let edge=(tram_noise(vec2(along*3.5,1.7))-.5)*FERRY_WEAR_FOOT*.6;
 let g=(1.-smoothstep(0.,max(FERRY_WEAR_FOOT,.001),p.y-edge))*(1.-.7*smoothstep(.6,.95,n.y));
 c=mix(c,vec3(.15,.125,.09),g*FERRY_WEAR_GRIME*.85*(.7+.6*m));
 let d=smoothstep(.6,.92,n.y)*smoothstep(.3,.8,mix(.55,tram_noise(p.xz*1.9+5.3),fine));
 return mix(c0,(mix(c,vec3(.27,.24,.195),d*FERRY_WEAR_DUST*.5)),select(1.,0.,light.sun.w>.5));
}
fn ferry_vnoise(p:vec2<f32>)->f32{
 let cell=floor(p);let f=p-cell;let wrapped=cell-floor(cell/256.)*256.;
 return textureSampleLevel(source_noise,cloud_sampler,(wrapped+f*f*(3.-2.*f)+.5)/256.,0.).r;
}
fn ferry_wake(uv:vec2<f32>,world:vec3<f32>,opacity:f32)->f32{
 let across=abs(uv.x*2.-1.);let along=uv.y;let fade=1.-along;
 let p=world.xz;let broken=ferry_vnoise(p*.8)*.6+ferry_vnoise(p*2.7+13.)*.4;
 let arms=smoothstep(.6,.86,across)*(1.-smoothstep(.9,1.,across))*pow(fade,1.3);
 let foam=(1.-smoothstep(.05,.34,across*(along*1.6+.7)))*fade*fade;
 let waves=(sin(along*70.-across*11.)*.5+.5)*(1.-across)*fade*.16;
 return clamp(arms*.5+foam*.95+waves,0.,1.)*(broken*1.1+.22)*smoothstep(0.,.035,along)*opacity;
}
@fragment fn fs_ferry(i:FerryOutput,@builtin(front_facing)front:bool)->@location(0)vec4<f32>{
 var n=normalize(i.n);if !front{n=-n;}let v=normalize(camera.eye.xyz-i.world);
 var c=i.c;var alpha=1.;
 // Derivatives stay outside the Source glass branch.
 let fine=1.-smoothstep(.04,.25,length(fwidth(i.local)));
 if i.role==0u&&!(dot(c,vec3(.3,.59,.11))<.04&&c.b>c.r*1.2){c=ferry_wear(c,i.local,normalize(i.local_n),fine);}
 if i.role==1u{c=FERRY_GLASS_COLOUR;alpha=FERRY_GLASS_ALPHA;}
 if i.role==2u{alpha=ferry_wake(i.uv,i.world,i.opacity);}
 var lit=source_lambert(c,n,i.world);
 if i.role==0u&&i.glow>.005&&light.control.y>.005{
  lit+=select(vec3(1.,.86,.62)*(.6*i.glow),c*1.6,i.glow>1.5)*light.control.y;
 }
 if i.role==1u{lit+=base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,FERRY_GLASS_SPECULAR,FERRY_GLASS_SHININESS,source_cloud(i.world));}
 return source_apply_fog(vec4(lit,alpha),i.depth);
}
