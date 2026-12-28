// Lower right equipment rack. The small controller uses a red segment
// display, separate from the LCD speedometer. Its modes have three
// independent indicator columns and a two-position recirculation switch.
fn red_segment(xy:vec2f,digit:u32)->vec3f{
    var p=xy;
    p.x+=.097*p.y;
    let states=array<u32,10>(63,6,91,79,102,109,125,7,127,111);
    let enabled=states[digit%10u];
    let row=clamp(round(p.y/11.),-1.,1.);
    let index=select(select(0u,3u,row>0.),6u,row==0.);
    let h=length(vec2f(max(abs(p.x)-4.3,0.),p.y-row*11.));
    let v=length(vec2f(abs(p.x)-6.3,max(abs(abs(p.y)-5.5)-3.4,0.)));
    let side=select(select(5u,4u,p.y>0.),select(1u,2u,p.y>0.),p.x>0.);
    let bit=select(index,side,v<h);
    let intensity=select(.025,1.28,(enabled&(1u<<bit))!=0u);
    let d=min(h,v);
    return vec3f(1.,.017,.006)*intensity*((1.-smoothstep(.77,1.73,d))+.14*exp(-d*.41));
}

fn rack_surface(i:TramOutput,tag:u32,level:f32,room:vec3f,slot:u32)->vec3f{
    let ink=cab_tex(i.uv,level);
    let e=i.settings.z;
    let supply=i.settings.w&3u;
    let voltage=(i.settings.w&1073741824u)==0u;
    let test=supply!=0u && (i.settings.x&65536u)!=0u;
    let shade=.64+.24*smoothstep(.04,.62,i.facet.x);
    var face=(vec3f(.007,.009,.012)+vec3f(.83,.854,.846)*pow(ink,1.97))*room*shade;
    if tag==54u {
        let q=i.uv-vec2f(228.,328.);
        let on=(e&128u)!=0u && supply==3u && voltage;
        if cab_inside(q,vec2f(169.,22.),vec2f(26.5,16.5)){
            let twin=q.x>169.;
            let temperature=(e>>15u)&31u;
            let number=select(temperature/10u,temperature%10u,twin);
            let diode=red_segment(q-vec2f(select(157.,181.,twin),22.),select(number,8u,test));
            return face+select(vec3f(0.),diode,test||on)+vec3f(.017,.007,.009)*(1.-i.facet.y);
        }
        let positions=array<f32,7>(15.,39.,63.,87.,111.,155.,183.);
        if q.y>46. {
            for(var k=0u;k<7u;k++){
                let v=(q-vec2f(positions[k],59.))/9.;
                let r=length(v);
                if r<1. {
                    let pressed=slot==k+84u;
                    face+=vec3f(.015,.021,.028)*smoothstep(.44,.94,-v.y);
                    if pressed {face+=vec3f(.031,.077,.115);}
                    if k==0u && on {face+=cab_green*ink*.94;}
                }
            }
        }else if q.x>=28. && q.x<121. && q.y>=4. {
            let col=min(3u,u32((q.x-27.)/24.));
            let row=min(3u,u32((q.y-4.)/10.3));
            let led=vec2f(39.+24.*f32(col),10.+10.3*f32(row));
            let d=distance(q,led);
            let state=select((e>>(8u+2u*col))&3u,2u+((e>>14u)&1u),col==3u);
            if (test||on && state==row) && (col!=3u||row>=2u) && d<8. {
                var shade_led=select(cab_white,cab_green,row==0u);
                if col==0u && row>0u {shade_led=array<vec3f,4>(cab_green,cab_white,cab_blue,cab_red)[row];}
                face+=shade_led*(.41+ink)*(1.-smoothstep(2.6,4.2,d))+.21*shade_led*exp(-.108*d*d);
            }
        }
        return face;
    }
    let q=i.uv-vec2f(1293.,82.);
    let run=(e>>20u)&3u;
    let keys=array<vec2f,5>(vec2f(36.,37.),vec2f(109.,37.),vec2f(36.,82.),vec2f(80.,82.),vec2f(124.,126.));
    for(var k=0u;k<5u;k++){
        let delta=q-keys[k];
        if length(delta)<6.6 {
            face+=vec3f(.019,.024,.031)*smoothstep(2.5,6.6,-delta.y);
            if slot==k+91u {face+=vec3f(.03,.065,.09);}
        }
    }
    for(var k=0u;k<3u;k++){
        let d=distance(q,vec2f(88.+21.*f32(k),21.));
        if d<3. {
            // The white ventilation lamp flashes through delayed shutdown.
            let cool=run==3u && k==0u && fract(i.forward.z)<.5;
            let lit=cool || (run<3u && select(select(run==1u,run==2u,k==2u),run>0u,k==1u));
            let tint=array<vec3f,3>(cab_white,cab_green,cab_yellow)[k];
            return tint*select(.08,1.13,lit||test)*(.63+.45*ink);
        }
    }
    let cut=(i.settings.w&536870912u)!=0u;
    let raised=(e&8388608u)!=0u;
    let labels=array<vec2f,5>(vec2f(36.,23.),vec2f(36.,68.),vec2f(80.,68.),vec2f(36.,112.),vec2f(124.,112.));
    let lit=array<bool,5>((e&4194304u)!=0u,raised&&voltage,!raised,false,cut);
    let colours=array<vec3f,5>(cab_white,cab_yellow,cab_green,cab_red,cab_white);
    for(var k=0u;k<5u;k++){
        if distance(q,labels[k])<=5.4 {
            return colours[k]*ink*select(.19,1.06,test || supply!=0u && lit[k]);
        }
    }
    return face;
}
