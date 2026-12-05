// Source lightfx.ts / webgpu/glows.ts, unmarked primary-only additive objects.
struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>};
@group(0) @binding(0) var<uniform> camera:Camera;
struct Frame{control:vec4<f32>,spare:vec4<f32>};
@group(1) @binding(0) var<uniform> frame:Frame;
struct Vertex{@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) a:vec4<f32>,@location(4) b:vec4<f32>,@location(5) c:vec4<f32>,@location(6) d:vec4<f32>,@location(7) colour:vec4<f32>,@location(8) eye:vec4<f32>,@location(9) size:vec4<f32>};
struct Out{@builtin(position) clip:vec4<f32>,@location(0) local:vec3<f32>,@location(1) world:vec3<f32>,@location(2) normal:vec3<f32>,@location(3) colour:vec4<f32>,@location(4) eye:vec3<f32>,@location(5) size:vec3<f32>,@location(6) uv:vec2<f32>};
fn fx_vertex(v:Vertex)->Out{var o:Out;let m=mat4x4(v.a,v.b,v.c,v.d);o.world=(m*vec4(v.p,1.)).xyz;o.clip=camera.view_projection*vec4(o.world,1.);o.local=v.p;o.normal=normalize(v.a.xyz*v.n.x/dot(v.a.xyz,v.a.xyz)+v.b.xyz*v.n.y/dot(v.b.xyz,v.b.xyz)+v.c.xyz*v.n.z/dot(v.c.xyz,v.c.xyz));o.colour=v.colour;o.eye=v.eye.xyz;o.size=v.size.xyz;o.uv=v.uv;return o;}
@vertex fn vs_beam(v:Vertex)->Out{return fx_vertex(v);}
// Glints use the same public matrix/colour prefix, without spare beam attrs.
struct GlintVertex{@location(0) p:vec3<f32>,@location(1) n:vec3<f32>,@location(2) uv:vec2<f32>,@location(3) a:vec4<f32>,@location(4) b:vec4<f32>,@location(5) c:vec4<f32>,@location(6) d:vec4<f32>,@location(7) colour:vec4<f32>};
@vertex fn vs_glint(v:GlintVertex)->Out{var t:Vertex;t.p=v.p;t.n=v.n;t.uv=v.uv;t.a=v.a;t.b=v.b;t.c=v.c;t.d=v.d;t.colour=v.colour;t.eye=vec4(0.);t.size=vec4(0.);return fx_vertex(t);}
fn fx_add(c:vec3<f32>)->vec4<f32>{let v=clamp(c,vec3(0.),vec3(1.));return vec4(select(v/12.92,pow((v+vec3(.055))/1.055,vec3(2.4)),v>vec3(.04045))*5.,1.);}
@fragment fn fs_beam(i:Out)->@location(0) vec4<f32>{let t=i.local.x*i.colour.w;let through=abs(dot(normalize(i.normal),normalize(camera.eye.xyz-i.world)));let a=pow(1.-t,1.6)*smoothstep(0.,.07,t)*pow(through,1.5)*frame.control.x*.5;return fx_add(i.colour.rgb*a);}
@fragment fn fs_search(i:Out)->@location(0) vec4<f32>{let delta=i.local-i.eye;let distance=length(delta);let ray=delta/max(distance,.0001);let inverse=1./((step(vec3(0.),ray)*2.-vec3(1.))*max(abs(ray),vec3(.00001)));let a=(vec3(0.,-1.,-1.)-i.eye)*inverse;let b=(vec3(1.,1.,1.)-i.eye)*inverse;let near=min(a,b);let enter=max(0.,max(near.x,max(near.y,near.z)));let stride=max(distance-enter,0.)/12.;var optical=0.;for(var j=0u;j<12u;j++){let p=i.eye+ray*(enter+(f32(j)+.5)*stride);let radius=p.x*.98+.02;let radial=length(p.yz)/max(radius,.02);let density=pow(1.-smoothstep(.15,1.,radial),2.)*smoothstep(0.,.025,p.x)*(1.-smoothstep(.92,1.02,p.x))/(p.x*p.x*3.+1.);optical+=density*stride*length(ray*i.size);}let glow=clamp(optical*.065,0.,.65)*frame.control.x;return fx_add(i.colour.rgb*glow);}
@fragment fn fs_glint(i:Out)->@location(0) vec4<f32>{let d=length(i.uv*2.-vec2(1.));let f=1.-smoothstep(0.,1.,d);let g=f*f*.45+(1.-smoothstep(.1,.45,d))*.55;return fx_add(i.colour.rgb*g*frame.control.y);}
