// Prague's enamelled street and house number plates, as label_art/enamel.rs builds them.
// facade.xy are metres on the plate from its lower left corner, detail.x is 300, ten for each
// kind (street, red, blue) and up to nine for age, detail.w is 0 sheet, 1 letter, 2 bare metal.
struct Enamel {color:vec3<f32>,slope:vec2<f32>,rough:f32};
fn enamel_cover(d:f32,w:f32)->f32{return smoothstep(-w,w,d);}
// Distance inside the white of the lines that run along one side of the woven frame, in units of
// one line's width: a along the side from the corner, b in from it, s from the middle of the side.
fn enamel_strand(a:f32,b:f32,s:f32)->f32{
 let notch=min(b-.75+s,2.25+s-b);let tip=min(12.6-a-b,5.5-a+b);
 var d=min(min(min(b,1.-b),notch),max(3.-a,a-4.));
 d=max(d,min(min(b-2.,3.-b),notch));
 d=max(d,min(min(b-.5,2.5-b),min(.8+abs(b-1.5)-s,notch)));
 d=max(d,min(min(b-4.,5.-b),12.6-a-b));
 d=max(d,min(min(min(b-3.,5.-b),tip),a+abs(b-3.5)-7.7));
 return min(d,a);
}
fn enamel_past_arm(a:f32,b:f32)->f32{return max(b-5.,max(a+b-12.6,a-b-5.5));}
fn enamel_frame(base:vec3<f32>,p:vec2<f32>,size:vec2<f32>,width:f32)->vec3<f32>{
 let unit=.01035;let q=min(p,size-p)/unit-1.4;let s=abs(p-size*.5)/unit;let w=max(width/unit*.7,.04);
 let white=max(max(enamel_strand(q.x,q.y,s.x),enamel_strand(q.y,q.x,s.y)),min(min(q.x,q.y),min(3.-q.x,3.-q.y)));
 var red=min(min(q.x,q.y)-3.,min(enamel_past_arm(q.x,q.y),enamel_past_arm(q.y,q.x)));
 red=max(red,max(min(q.y-2.25-s.x,min(3.2-q.y,q.x-5.)),min(q.x-2.25-s.y,min(3.2-q.x,q.y-5.))));
 return mix(mix(vec3(.0085,.0095,.062),base,enamel_cover(red+.4,w)),vec3(.80,.82,.77),enamel_cover(white,w));
}
fn enamel_at(base:vec3<f32>,code:f32,part:f32,p:vec2<f32>)->Enamel{
 let kind=floor((code-300.)/10.);let seed=floor((code-300.-kind*10.)*100.+.5);let age=seed/900.;
 if(part>1.5){return Enamel(base,vec2(0.),mix(.35,.8,age));}
 var size=vec2(.8,.4);var hole=vec2(.030);
 if(kind>.5){size=select(vec2(.32,.25),vec2(.25,.20),kind>1.5);hole=vec2(.011);}
 let width=max(length(dpdxCoarse(p)),length(dpdyCoarse(p)));let q=min(p,size-p);let edge=min(q.x,q.y);
 var c=base;
 if(part<.5){
  if(kind<.5){c=enamel_frame(base,p,size,width);}
  else{
   // A thin line that steps round the bolts.
   let line=min(edge-.0065,length(q-hole)-.0165);
   c=mix(base,vec3(.80,.82,.77),enamel_cover(min(line,.0036-line),max(width*.7,.0003)));
  }
 }
 // Years of sun chalk the glass: red goes to brick, white to bone.
 let old=age*age;let grey=dot(c,vec3(.2126,.7152,.0722));
 c=mix(c,mix(c,vec3(grey),.22)*vec3(.50,.60,.52)+vec3(.010,.009,.007),old*.85);
 let at=p+vec2(seed*.0137,seed*.0071);let near=fade(width,.0012,.005);
 // Soot and rain: a film in streaks, thickest under the upper lip and along the lower edge.
 let streak=vnoise(at*vec2(95.,7.))*.6+vnoise(at*vec2(230.,19.))*.4;
 let lodged=exp(-edge/.012)*.55+exp(-(size.y-p.y)/.03)*.30+exp(-p.y/.022)*.35;
 let film=clamp((.05+.55*age)*(lodged*(.45+.9*streak)+.42*streak*streak),0.,.8);
 c=mix(c,vec3(.060,.052,.042),film);
 var rough=mix(.13,.52,old)+film*.35;
 // The glass springs off where the sheet was bent, bolted too tight or hit; black ground coat
 // shows first, then rusting steel, and the rust runs.
 let bolt=length(q-hole);let grain=vnoise(at*170.)*.55+vnoise(at*430.)*.45;
 let blow=vec2(.18+.64*hash_of(seed,3.),.22+.5*hash_of(seed,5.))*size;
 let struck=step(hash_of(seed,7.),age*.75)*exp(-pow(length((p-blow)*vec2(1.,1.25))/(.007+.008*hash_of(seed,9.)),2.))*.62;
 let force=old*(exp(-edge/.007)*.66+exp(-max(bolt-.004,0.)/.008)*.62)+struck;
 let loose=force+(grain-.5)*.62*smoothstep(0.,.12,force);let soft=mix(.16,.02,near);
 let lip=.40-.13*vnoise(at*61.+11.)*vnoise(at*143.);let coat=smoothstep(lip-soft,lip+soft,loose);let bare=smoothstep(.43-soft,.43+soft,loose);
 let below=hole.y+step(size.y*.5,p.y)*(size.y-2.*hole.y)-p.y;
 let run=exp(-abs(q.x-hole.x+(vnoise(at*vec2(9.,40.))-.5)*.006)/.0045)*smoothstep(-.002,.006,below)*exp(-max(below,0.)/.075);
 let from_blow=step(hash_of(seed,7.),age*.75)*exp(-abs(p.x-blow.x)/.004)*smoothstep(0.,.008,blow.y-p.y)*exp(-max(blow.y-p.y,0.)/.05);
 let stain=clamp((run+from_blow*.8)*smoothstep(.25,.8,age)*(.5+.7*streak),0.,.85);
 c=mix(c,vec3(.235,.088,.030),stain*.8);rough=mix(rough,.75,stain);
 let rust=mix(vec3(.040,.022,.016),vec3(.205,.074,.026),vnoise(at*260.+7.));
 c=mix(mix(c,mix(c*.3,vec3(.017,.015,.017),.7),coat*.9),rust,bare);rough=mix(rough,.92,bare);
 // Fired glass is never quite flat, and a chip has a rim.
 let ripple=vec2(vnoise(at*31.)-.5,vnoise(at*31.+19.)-.5)*.045;
 let pit=vec2(vnoise(at*430.)-.5,vnoise(at*430.+23.)-.5)*(.9*bare*near);
 return Enamel(c,ripple*(1.-bare)+pit,min(rough,.95));
}
// What the glass mirrors: open sky above the roofs across the street, their shaded walls below.
fn enamel_mirror(n:vec3<f32>,world:vec3<f32>,rough:f32,bounce:vec3<f32>)->vec3<f32>{
 let eye=normalize(camera.eye.xyz-world);let r=reflect(-eye,n);let polish=(1.-rough)*(1.-rough);
 let f=.045+.955*pow(1.-max(dot(n,eye),0.),5.);
 let roofs=.30+(vnoise(r.xz*3.1+vec2(41.))-.5)*.34;let blur=.05+rough*.5;
 let house=light.sky.rgb*.055+bounce*.16;
 return mix(house,light.sky.rgb*.36,smoothstep(roofs-blur,roofs+blur,r.y))*(f*polish);
}
