struct Mask { scale:f32, width:f32, size:f32, texture_size:f32 };
@group(0) @binding(0) var<uniform> mask:Mask;
struct RoadOut { @builtin(position) clip:vec4<f32>, @location(0) a:vec2<f32>, @location(1) b:vec2<f32> };
@vertex fn road_vertex(@location(0) a:vec2<f32>, @location(1) b:vec2<f32>, @builtin(vertex_index) v:u32)->RoadOut {
    let pa=vec2(a.x,-a.y)*mask.scale+vec2(mask.size*.5);
    let pb=vec2(b.x,-b.y)*mask.scale+vec2(mask.size*.5);
    let d=pb-pa;
    let unit=d/max(length(d),.000001);
    let u=select(unit,vec2(1.,0.),length(d)<.000001);
    let n=vec2(-u.y,u.x);
    let pad=mask.width*.5+1.;
    let base=select(pa-u*pad,pb+u*pad,(v&2u)!=0u);
    let p=base+n*select(-pad,pad,(v&1u)!=0u);
    var out:RoadOut;
    out.clip=vec4(2.*p.x/mask.size-1.,1.-2.*p.y/mask.size,0.,1.);
    out.a=pa;out.b=pb;return out;
}
fn segment_distance(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->f32 {
    let d=b-a;let t=clamp(dot(p-a,d)/max(dot(d,d),.0000001),0.,1.);
    return length(p-a-d*t);
}
@fragment fn road_fragment(in:RoadOut)->@location(0) vec4<f32> {
    let coverage=clamp(mask.width*.5+.5-segment_distance(in.clip.xy,in.a,in.b),0.,1.);
    return vec4(coverage,0.,0.,1.);
}
struct Panel { extent:vec4<f32>, layer:vec4<f32>, goal:vec4<f32> };
override srgb_output:bool=false;
@group(0) @binding(0) var<uniform> panel:Panel;
@group(0) @binding(1) var thin:texture_2d<f32>;
@group(0) @binding(2) var mid:texture_2d<f32>;
@group(0) @binding(3) var wide:texture_2d<f32>;
@group(0) @binding(4) var filtered:sampler;
struct PanelOut { @builtin(position) clip:vec4<f32> };
@vertex fn panel_vertex(@builtin(vertex_index) v:u32)->PanelOut {
    let dpr=panel.extent.z;
    let size=floor(150.*min(dpr,2.)+.5)*max(1.,dpr*.5);
    let centre=vec2(panel.extent.x-12.*dpr-size*.5,panel.extent.w+size*.5);
    let reach=size*.5+4.*dpr;
    let p=centre+vec2(select(-reach,reach,(v&2u)!=0u),select(-reach,reach,(v&1u)!=0u));
    var out:PanelOut;out.clip=vec4(2.*p.x/panel.extent.x-1.,1.-2.*p.y/panel.extent.y,0.,1.);return out;
}
fn over(base:vec4<f32>,rgb:vec3<f32>,alpha:f32)->vec4<f32> {
    return vec4(rgb*alpha+base.rgb*(1.-alpha),alpha+base.a*(1.-alpha));
}
fn linear_colour(c:vec3<f32>)->vec3<f32> {
    return select(c/12.92,pow((c+.055)/1.055,vec3(2.4)),c>vec3(.04045));
}
fn picture(in:PanelOut,marks_only:bool,background_only:bool)->vec4<f32> {
    let dpr=panel.extent.z;
    let size=floor(150.*min(dpr,2.)+.5)*max(1.,dpr*.5);
    let centre=vec2(panel.extent.x-12.*dpr-size*.5,panel.extent.w+size*.5);
    let p=in.clip.xy-centre;
    let radius=size*.5-dpr;
    let disk=clamp(radius+.5-length(p),0.,1.);
    let shadow=clamp(size*.5+.5-length(p-vec2(3.*dpr)),0.,1.)*.3;
    var colour=vec4(0.,0.,0.,shadow);
    let paper=vec3(236.,228.,214.)/255.;let ink=vec3(20.,13.,12.)/255.;
    var map_colour=vec4(ink*.78,.78);
    let scale=size/1120.;
    let uv=(p+vec2(panel.layer.x,-panel.layer.y)*scale+vec2(size*1.5))/(900.*max(1.,dpr*.5));
    let a=textureSampleLevel(thin,filtered,uv,0.).r*.55;
    let b=textureSampleLevel(mid,filtered,uv,0.).r*.55;
    let c=textureSampleLevel(wide,filtered,uv,0.).r*.55;
    map_colour=over(map_colour,paper,a);map_colour=over(map_colour,paper,b);map_colour=over(map_colour,paper,c);
    if(marks_only){colour=vec4(0.);map_colour=vec4(0.);}
    if(!background_only&&panel.goal.z>0.) {
        // Source job goal: north-up, beyond-map targets wait at the edge.
        var goal=vec2(panel.goal.x,-panel.goal.y)*scale;
        let d=length(goal);let edge=size*.5-7.*dpr;
        if(d>edge) {goal*=edge/d;}
        let signed_goal=length(p-goal)-5.*dpr;
        map_colour=over(map_colour,select(vec3(108.,196.,255.),vec3(94.,230.,168.),panel.goal.w>0.)/255.,clamp(-signed_goal+.5,0.,1.));
        map_colour=over(map_colour,ink,clamp(dpr+.5-abs(signed_goal),0.,1.));
    }
    if(!background_only){
    // Inverse of source Canvas.rotate(-heading), in CSS-pixel arrow space.
    let q=vec2(panel.layer.z*p.x-panel.layer.w*p.y,panel.layer.w*p.x+panel.layer.z*p.y)/dpr;
    let vertices=array<vec2<f32>,4>(vec2(8.,0.),vec2(-6.,6.),vec2(-3.,0.),vec2(-6.,-6.));
    var inside=false;var distance=1000.;
    for(var i=0u;i<4u;i++) {
        let x=vertices[i];let y=vertices[(i+1u)%4u];
        distance=min(distance,segment_distance(q,x,y));
        if((x.y>q.y)!=(y.y>q.y)) {
            if(q.x<(y.x-x.x)*(q.y-x.y)/(y.y-x.y)+x.x) {inside=!inside;}
        }
    }
    let signed=select(distance,-distance,inside)*dpr;
    map_colour=over(map_colour,paper,clamp(-signed+.5,0.,1.));
    map_colour=over(map_colour,ink,clamp(.75*dpr+.5-abs(signed),0.,1.));
    }
    colour=over(colour,map_colour.rgb/max(map_colour.a,.000001),map_colour.a*disk);
    if(!marks_only){colour=over(colour,paper,clamp(.75*dpr+.5-abs(length(p)-radius),0.,1.)*.45);}
    if(colour.a<=0.) {discard;}
    let rgb=colour.rgb/colour.a;
    return vec4(select(rgb,linear_colour(rgb),srgb_output),colour.a);
}

@fragment fn panel_fragment(in:PanelOut)->@location(0)vec4<f32>{return picture(in,false,false);}
@fragment fn panel_background(in:PanelOut)->@location(0)vec4<f32>{return picture(in,false,true);}
@fragment fn panel_marks(in:PanelOut)->@location(0)vec4<f32>{return picture(in,true,false);}
