// The same millimetre positions feed the print, raised faces and ray picking.
// The atlas uses linear coverage. Lamps and button lenses receive colour in WGSL.
export async function paint({font,width,height,stops,density}){
  const face=await new FontFace('Inter','url(data:font/ttf;base64,'+font+')',{weight:'100 900'}).load();
  document.fonts.add(face);
  const surface=document.createElement('canvas'),s=2*density;
  surface.width=width*2;surface.height=height*2;
  const g=surface.getContext('2d',{alpha:false,willReadFrequently:true});
  const buttons={},lamps=[];
  // Seven facets. The unprinted margin of the pilot-light sheet
  // extends off the atlas. The shader supplies bare paint there.
  const tiles={'-3':[-151,0,150,320],'-2':[796,0,460,320],'-1':[-36,0,230,320],
               0:[194,0,386,320],1:[580,0,216,320],2:[0,320,440,320],3:[1256,0,280,320]};
  let side,offset;
  const black='#060606',grey='#393939',ink='#e8e8e8',foil='#505050',key='#111111';
  function plate(n,w,origin=0){
    side=n;offset=origin;
    const [x,y,tw,th]=tiles[n];
    g.setTransform(s*tw/w,0,0,s*th/260,s*x,s*y);
    g.fillStyle=grey;
    g.fillRect(0,0,w,260);
    g.translate(origin,0);
    g.lineJoin=g.lineCap='round';
  }
  function box(x,y,w,h,r,fill,line=null,weight=1){
    g.beginPath();g.roundRect(x-w/2,y-h/2,w,h,r);
    if(fill){g.fillStyle=fill;g.fill();}
    if(line){g.strokeStyle=line;g.lineWidth=weight;g.stroke();}
  }
  function label(msg,x,y,px=5.8,max=100,colour=ink,weight=630){
    g.textAlign='center';g.textBaseline='middle';g.fillStyle=colour;
    g.font=weight+' '+px+'px Inter';
    const lines=msg.split('|');
    lines.forEach((v,i)=>g.fillText(v,x,y+(i-(lines.length-1)/2)*px*1.1,max));
  }
  // A canvas middle baseline ignores the height of Czech accents.
  // Reserve a black sampling gutter on every side of each LCD tile.
  function displayType(t,x,y,w,h,px,weight){
    if(!t)return;
    g.save();
    g.translate(x,y);
    g.textAlign='center';g.textBaseline='alphabetic';
    g.font=weight+' '+px+'px Inter';
    g.fillStyle=ink;
    const m=g.measureText(t);
    const a=m.actualBoundingBoxAscent,d=m.actualBoundingBoxDescent;
    g.scale(1,Math.min(1,(h-3.5)/(a+d)));
    g.fillText(t,0,.5*(a-d),w-5);
    g.restore();
  }
  function path(d,c=ink,t=1.1,fill=null){
    const p=new Path2D(d);
    if(fill){g.fillStyle=fill;g.fill(p);}
    if(c){g.strokeStyle=c;g.lineWidth=t;g.stroke(p);}
  }
  function symbol(id,x,y,scale=1,c=ink){
    g.save();g.translate(x,y);g.scale(scale,scale);
    const line=d=>path(d,c,1.3);
    const solid=d=>path(d,null,0,c);
    switch(id){
      case 'day':
        box(-4,0,6.6,6.6,3.3,c);box(4,0,6.6,6.6,3.3,null,c,1.66);break;
      case 'voice':
        line('M6 -8Q0 -4 3 -2L0 1L3 2Q1 7 6 7M-2 -2Q-4 0 -2 2M-4 -4Q-7 0 -4 4M-6 -5Q-10 0 -6 5');
        box(5,-3,1.6,1.6,.8,c);break;
      case 'doorA':
        box(0,0,7,13,1.7,null,c,.92);box(0,-2.8,4.4,4.4,.4,null,c,.87);
        label('A',0,3.3,6,6,c);break;
      case 'HP':
        label('HP',0,-4,6.2,10,c);symbol('tram',0,2.4,.63,c);break;
      case 'rail1':case 'rail2':
        box(-6,3,4,4,2,null,c);box(6,3,4,4,2,null,c);
        line('M-3 2H3V5H-3Z');
        for(const a of id==='rail1'?[0]:[-2.2,2.2])line('M'+a+' -6v6m-2 -2l2 2 2 -2');break;
      case 'keyOpen':case 'keyClose':
        box(0,0,9,16,2,null,c);box(0,-3,6,6,.5,null,c);
        label('K',0,4,7,6,c);solid(id==='keyOpen'?'M6 -3L9 0L6 3Z':'M9 -3L6 0L9 3Z');break;
      case 'brake':case 'relief':
        box(0,0,9,9,4.5,null,c,.92);
        path('M-6 -4Q-9 0 -6 4M6 -4Q9 0 6 4M-12 0H-7M7 0H12',c,.76);
        solid('M-11 -1.6L-8 0L-11 1.6ZM11 -1.6L8 0L11 1.6Z');
        if(id==='relief')label('N',0,0,7,6,c);break;
      case 'switch0':case 'switch1':
        line('M-6 1L6 3.6L-6 6ZM6 -6L-6 -3.4L6 -1Z');
        if(id==='switch0')line('M-8 -7L8 7M-8 7L8 -7');break;
      case 'ledtest':line('M-9 0H-4M4 0H9M-2.7 -2.7L2.7 2.7M-2.7 2.7L2.7 -2.7');
        box(0,0,8,8,4,null,c);break;
      case 'sun':
        box(0,0,6,6,3,c);
        for(let i=0;i<8;i++){line('M0 -5V-7');g.rotate(Math.PI/4);}break;
      case 'moon':solid('M0 -6A6 6 0 0 0 0 6Z');box(0,0,12,12,6,null,c);break;
      case 'up':solid('M-7 0L0 -7L7 0H2V7H-2V0Z');break;
      case 'down':g.rotate(Math.PI);symbol('up',0,0,1,c);break;
      case 'left':g.scale(-1,1);symbol('right',0,0,1,c);break;
      case 'right':line('M-7 -2H1V-6L7 0L1 6V2H-7Z');break;
      case 'warning':line('M-8 6L0 -8L8 6ZM-4 4L0 -3L4 4Z');break;
      case 'speaker':line('M-7 -2H-4L1 -6V6L-4 2H-7ZM4 -3Q7 0 4 3M6 -5Q11 0 6 5');break;
      case 'wiper':line('M-9 -4Q0 -10 9 -4L5 5Q0 3 -5 5ZM-4 4L2 -2M0 -5V-9M-4 -5L-6 -8M4 -5L6 -8');break;
      case 'network':solid('M1 -8L-5 1H-1L-2 8L5 -2H1L4 -8Z');break;
      case 'lamp':case 'dip':case 'rear':
        if(id==='rear')g.scale(-1,1);
        line('M1 -6Q10 -6 8 2Q7 6 1 6Q-2 0 1 -6Z');
        for(let i=-5;i<=5;i+=3.3)line('M-3 '+i+'l-5 '+(id==='dip'?2:0));
        if(id==='rear')line('M-6 -7Q-8 -4 -6 0T-6 7');
        break;
      case 'position':
        line('M-1 -5Q-8 -4 -4 3L-1 5ZM1 -5Q8 -4 4 3L1 5ZM-7 -3L-9 -5M-7 0H-10M-7 3L-9 5M7 -3L9 -5M7 0H10M7 3L9 5');break;
      case 'battery':line('M-7 -4H7V5H-7ZM-5 -6H-3M3 -6H5M-5 0H-2M2 0H5M3.5 -1.5V1.5');break;
      case 'axle':case 'slip':
        box(-5,2,4,4,2,null,c);box(5,2,4,4,2,null,c);
        line('M-7 -2H7M-2 2H2');
        if(id==='slip')line('M-9 6L-4 5L0 6L4 5L9 6');break;
      case 'profile':
        path('M-8 3V0L-4 -5H8V3ZM-3 -3H3V0H-3ZM-9 0H-12M-9 2L-12 3M9 0H12M9 2L12 3',c,.96);
        box(-5,4,3.2,3.2,1.6,c);box(5,4,3.2,3.2,1.6,c);break;
      case 'cablight':
        box(-.8,-4.5,6.6,2.7,.64,c);
        line('M-2 -2L-5 1M-1 -2V2M0 -2L3 1M-2 6H5V0M-4 5H-3');break;
      case 'tram':case 'lock':
        box(0,0,11,11,2,null,c);line('M-4 6L-7 8M4 6L7 8M-5 1H5M-4 -7H4');
        if(id==='lock')line('M-8 -8L8 8M-8 8L8 -8');break;
      case 'glass':
        line('M-8 6V-4Q-8 -6 -6 -6H6Q8 -6 8 -4V6M-8 3H8M-5 0L-3 -3L0 0L3 -3L5 0');break;
      case 'mirror':
        line('M-6 6V-4H3V6');
        line('M-6 6H3M-1 -4V-7H6V6M-3 -2L0 0L-3 2L0 4');break;
      case 'foot':
        solid('M-9 -4L-6 -7L-3 -3L5 -8L8 -6L6 -3L-2 2L-3 4Z');
        line('M-1 6L1 3L3 6L5 3L7 6');break;
      case 'shadeup':case 'shadedown':
        line('M-7 -7H7V6H-7Z');solid('M-6 -6H6V-2H-6Z');symbol(id==='shadeup'?'up':'down',0,2,.48,c);break;
      case 'knob':solid('M-9 -4L-6 -7L-3 -3L3 -7L6 -6L6 -4L-3 2L-6 2Z');line('M-6 6L7 -3');break;
      case 'air':line('M-5 7Q0 4 -3 0T-4 -7M0 7Q5 4 2 0T1 -7M5 7Q10 4 7 0T6 -7');break;
      default:label(id,0,0,id.length>2?6.6:12,16,c,700);
    }
    g.restore();
  }
  function button(id,x,y,w=20,h=w){
    if(!id)return;
    if(buttons[id])throw Error('repeated '+id);
    buttons[id]=[side,x+offset,y,w,h];
  }
  function lamp(name,x,y,id=0,n=20){
    // The emitters sit behind a translucent cover in the printed foil.
    // Leave a narrow unlit rim between the lit area and the white keyline.
    box(x,y,n,n,(id===10||id===11)?2.4:n/2,'#8e8e8e');
    box(x,y,n*.91,n*.91,(id===10||id===11)?2.4:n*.46,'#ececec');
    if(name)symbol(name,x,y,n/24,black);
    lamps.push({label:name||'spare',data:[side,x+offset,y,n,id]});
  }
  // Print the tiny contact shadow into the shared single-channel mask.
  // Bright ink and the lamp symbols keep their own coverage.
  function socket(x,y,w,h,r){
    g.save();
    g.shadowColor='rgba(0,0,0,.64)';
    g.shadowBlur=s*2.3;
    g.shadowOffsetY=s*1.6;
    box(x,y,w,h,r,'#222222');
    g.restore();
  }
  function capsule(x,y,w=26,h=56){
    socket(x,y,w,h,Math.min(w,h)*.42);
    box(x,y,w,h,Math.min(w,h)*.42,foil,ink,1.23);
  }
  function tactile(id,x,y,mark='',d=19){
    socket(x,y,d+.6,d+.6,d/2+.3);
    // Narrow white printed keyline outside the raised black cap.
    box(x,y,d+2.42,d+2.42,d/2+1.21,ink);
    box(x,y,d,d,d/2,key);
    if(mark)symbol(mark,x,y,d/22);
    button(id,x,y,d,d);
  }
  function selector(x,y,keys,caption,w=83,h=62){
    // U5, U8 and U9 place all four legends inside their laminate.
    const extension=11;
    socket(x,y+extension/2,w,h+extension,7);
    box(x,y+extension/2,w,h+extension,7,foil,ink);
    const count=keys.length,da=2.58/count,outer=h*.78,inner=h*.4;
    g.save();g.translate(x,y+h*.32);
    keys.forEach(([id,mark],i)=>{
      const a=da*(i-(count-1)/2);
      // Filleted keystones. The gap stays the same width along the
      // full length of a spoke, including around the washer button.
      const half=da*.5, gap=1.48, fillet=2.15;
      const outside=half-gap/outer,inside=half-gap/inner;
      const side=(r,b)=>[r*Math.sin(b),-r*Math.cos(b)];
      const left=(r,b)=>side(r,-b);
      g.save();g.rotate(a);g.beginPath();
      g.arc(0,0,outer,-Math.PI/2-outside+fillet/outer,-Math.PI/2+outside-fillet/outer);
      g.quadraticCurveTo(...side(outer,outside),...side(outer-fillet,outside));
      g.lineTo(...side(inner+fillet,inside));
      g.quadraticCurveTo(...side(inner,inside),...side(inner,inside-fillet/inner));
      g.arc(0,0,inner,-Math.PI/2+inside-fillet/inner,-Math.PI/2-inside+fillet/inner,true);
      g.quadraticCurveTo(...left(inner,inside),...left(inner+fillet,inside));
      g.lineTo(...left(outer-fillet,outside));
      g.quadraticCurveTo(...left(outer,outside),...left(outer,outside-fillet/outer));
      g.closePath();g.fillStyle=key;g.fill();g.strokeStyle=ink;g.lineWidth=1.42;g.stroke();
      const r=(outer+inner)*.5;
      if(mark.length<3)symbol(mark,0,-r,count===5 ? .53 : .63);
      else label(mark,0,-r,5.2,da*r*.76);
      if(id)button(id,Math.round(x+Math.sin(a)*r),Math.round(y+h*.32-Math.cos(a)*r),Math.floor(da*r*.89),Math.round(outer-inner));
      g.restore();
    });
    g.restore();
    if(caption)label(caption,x,y+h*.5+5,5.4,w-7);
  }
  function soft(id,x,y,mark,w=20,h=19){
    socket(x,y,w,h,1.6);
    box(x,y,w,h,1.6,key,ink,1.35);
    symbol(mark,x,y,.81);
    button(id,x,y,w,h);
  }
  // Forward plate. Status indicators and the physical keys are independent.
  plate(-1,252,65);
  const signals=[
    ['left','HP',1,0],['','',12,13],['','network',13,33],
    ['','lamp',14,3],['position','dip',4,5],['right','lock',2,6]
  ];
  signals.forEach(([a,b,i,j],k)=>{
    const x=42+k*23;
    capsule(x,58,23,49);lamp(a,x,47,i,19);lamp(b,x,69,j,19);
  });
  label('VLEVO',42,27,5,23);label('VPRAVO',157,27,5,23);
  label('POZIČNÍ|SVĚTLA',134,24,5.1,23);
  ['HAVARIJNÍ|POJEZD','','SÍŤ','DÁLKOVÁ|SVĚTLA','TLUMENÁ|SVĚTLA','BLOKOVÁNÍ|ROZJEZDU'].forEach((t,i)=>label(t,42+23*i,90,4.7,22));
  for(const [y,id] of [[121,12],[198,13]]){
    capsule(-12,y,24,51);lamp('',-12,y-11,id,18);tactile(null,-12,y+11,'',16);
  }
  for(const x of [42,66,108,133,158])capsule(x,133,24,52);
  tactile('Bright',42,122,'+',17);tactile('Dim',42,144,'−',17);
  label('TEST',66,117,5,20);symbol('ledtest',66,126,.7);
  tactile('Test',66,144,'',17);
  label('JAS|SIGNÁLEK',42,166,4.8,23);label('TEST|SIGNÁLEK',66,166,4.8,23);
  lamp('',108,122,14,18);tactile(null,108,144,'',17);
  lamp('warning',133,122,7,18);tactile('Hazard',133,144,'',17);
  lamp('rear',158,122,8,18);tactile('Fog',158,144,'',17);
  label('VAROVNÁ|SVĚTLA',133,166,5,24);label('ZADNÍ|MLHOVKA',158,166,5,24);
  capsule(66,204,24,50);
  tactile('CabDoorOpen',66,193,'keyOpen',16);tactile('CabDoorClose',66,215,'keyClose',16);
  label('DVEŘE|KABINY',66,237,5.1,30);
  selector(135,206,[['LightsOff','0'],['Position','POZIČNÍ'],['Dipped','TLUMENÁ']],'VNĚJŠÍ OSVĚTLENÍ',83,55);
  symbol('profile',135,217,.81);

  plate(0,324,-155);
  // LCD and membrane. The F display has nine keys above and ten below.
  box(324,130,285,236,4,'#474747',black,1.8);
  box(317,130,232,174,3,black,'#252525',3);
  for(let i=0;i<12;i++)box(208+i*21,7,17,3,1.4,black);
  // U11. The wide identification key occupies two pitches. The three
  // inactive positions are printed but have no controller binding.
  const upper=[['Day','day'],['Volume','voice'],['Help','i'],[null,''],[null,'V>0'],[null,'V=0'],['Brightness','sun'],['AutoBrightness','◐'],['Functions','F']];
  upper.forEach(([id,mark],i)=>{
    const x=217+23*i+(i>3?23:i===3?11.5:0);
    soft(id,x,28,mark,i===3?40:17,17);
    if(i===3){symbol('△',x-9,28,.94);box(x+13,28,1.3,1.3,.65,ink);}
  });
  [[64,'Reset','C'],[96,'PageUp','up'],[126,'PageDown','down'],[164,'Enter',''],[202,'Trip','•']].forEach(([y,id,mark])=>soft(id,449,y,mark,19,id==='Enter'?40:23));
  label('E',449,153,9);box(449,175,1.3,1.3,.65,ink);
  ['Ten','Fifteen','Twenty','Thirty','Forty','Fifty','Plus','Minus','CameraLeft','CameraRight'].forEach((id,i)=>soft(id,209+25*i,232,String((i+1)%10),20,19));
  label('Light|sensor',191,65,4.3,14);
  // DPP p.8, red temperature warning, amber status, green key feedback.
  for(const [y,id] of [[190,35],[199,9],[208,36]])lamp('',191,y,id,4);

  plate(1,126,-490);
  label('MECHANICKÁ BRZDA',553,14.7,5.7,98);
  label('NOUZOVÉ ODBRZDĚNÍ',553,91.7,5.7,100);
  capsule(553,40,103,27);capsule(553,68,103,23);
  for(let i=0;i<4;i++){
    const x=517+24*i;
    label('ABCD'[i],x,21.5,5.6);label('ABCD'[i],x,84.6,5.6);
    lamp('brake',x,40,10,22);lamp('relief',x,68,11,20);
  }
  // Mirror directional pad, with separate selection LEDs.
  for(const [i,id] of ['West','Up','East','Down'].entries()){
    const a=(i-1)*Math.PI/2;
    g.save();g.translate(553,137);g.rotate(a);
    path('M-13.6 -21.2L-1.6 -34Q0 -35.6 1.6 -34L13.6 -21.2Q15.1 -19.3 13 -17.9L11 -16.3Q10.4 -15.6 9 -15.6H-9Q-10.4 -15.6 -11 -16.3L-13 -17.9Q-15.1 -19.3 -13.6 -21.2Z',ink,1.25,key);
    g.restore();
    button(id,Math.round(553+24*Math.sin(a)),Math.round(137-24*Math.cos(a)),20,20);
  }
  box(551,138,8,11,1.5,null,ink);path('M551 132V130H558V143M558 130V128',ink);
  for(const [x,id,mark] of [[524,'Left','L'],[582,'Right','P']]){
    g.save();g.translate(x,166);g.scale(id==='Left'?1:-1,1);
    path('M-9 -16Q-9 -19 -6 -16L13 4Q15.5 7 11 7H-7Q-9 7 -9 5Z',ink,1.3,key);
    g.restore();symbol(mark,x,165,.72);button(id,x,166,19);
    lamp('',x,107,id==='Left'?15:16,5);
  }
  label('ZRCÁTKA',553,180,5.8);
  // The unmarked position below the mirror pad lights up in U6.
  // DPP pp.6,10 put the duplicate release on the grab itself.
  capsule(529,215);lamp('',529,203,32,19);tactile(null,529,227);
  capsule(576,215);tactile('ShadeUp',576,203,'shadeup');tactile('ShadeDown',576,227,'shadedown');
  label('SLUNEČNÍ CLONA',570,250,5.5,61);

  plate(-2,380);
  // Left electrical, heating and cab light groups.
  capsule(53,92,28,58);
  tactile('BatteryOn',53,79);tactile('BatteryOff',53,105);
  for(const [y,t] of [[79,'ZAP'],[105,'VYP']]){label(t,53,y-4,4.5);symbol('battery',53,y+2,.65);}
  capsule(81,92,27,58);lamp('battery',81,79,17);lamp('battery',81,105,34);
  label('BATERIE',67,56,6.6);label('BATERIE',53,128,5.4,28);label('PODPĚTÍ',81,128,5.4,28);
  selector(71,184,[['SystemOff','VYPNUTO'],['Standby','ZAPNUTO'],['Traction','TRAKCE']],'ŘÍZENÍ',112,69);
  lamp('',112,179,18,4);lamp('',48,157,25,4);lamp('',26,210,26,4);
  capsule(155,92,29,59);label('SOS',155,73,6.2);
  path('M155 80V85M153 79Q152 81 153 83M157 79Q158 81 157 83M151 78Q149.7 81 151 84M159 78Q160.3 81 159 84M149 77Q147.4 81 149 85M161 77Q162.6 81 161 85',ink,.85);
  box(155,80,2.2,2.2,1.1,ink);
  tactile('Distress',155,105);label('TÍSEŇ',155,128,6.2);
  capsule(207,92);lamp('',207,80,13);tactile(null,207,104);
  selector(305,87,[['CabOff','0'],['CabHalf','1/2'],['CabFull','2/2'],['CabReading','ULIČKA']],'OSVĚTLENÍ KABINY',102,64);
  symbol('cablight',305,99,.96);
  for(const [x,mark,t,id] of [[155,'tram','MYCÍ|STROJ',14],[207,'glass','TOPENÍ|SKLA',27],[234,'mirror','TOPENÍ|ZRCÁTEK',28],[288,'foot','TOPENÍ|PODNOŽKY',29]]){
    capsule(x,180);lamp(mark,x,168,id);tactile(({207:"HeatGlass",234:"HeatMirrors",288:"HeatFoot"})[x],x,192);label(t,x,219,5.5,23.5);
  }
  capsule(315,180);tactile('FootUp',315,168,'knob');tactile('FootDown',315,192,'knob');
  symbol('up',319,171,.37);symbol('down',319,195,.37);
  label('PODNOŽKA',315,216,5,23.5);

  plate(2,352,-7);
  // Right wing. The first amber indication is a slip light, not the bell.
  for(const [x,icon,id] of [[40,'slip',19],[155,'',13]]){
    capsule(x,63);lamp(icon,x,51,id);tactile(x===40?'Sander':null,x,75);
  }
  label('SKLUZ',40,98,6.2);
  capsule(98,63);tactile('RailTwo',98,51,'rail2');tactile('RailOne',98,75,'rail1');
  label('KOLEJNICOVÉ|BRZDY',98,98,5.4,53);
  capsule(40,138);symbol('lamp',40,126,.86);tactile('Beam',40,150);label('DÁLKOVÁ|SVĚTLA',40,173.3,5.45);
  capsule(40,208);lamp('speaker',40,196,20);tactile('Announce',40,220);
  label('HLÁŠENÍ|ZASTÁVEK',40,244,5.4,38);
  // The text sits on the foil, below the raised rim even from the
  // oblique driving position. U5 also puts DVEŘE just above centre.
  // U5, adjacent controls on the same foil register the four centres.
  // Leave the upper-left LEDs off the plunger and on their fixed bezel.
  socket(128,172,102,130,7);
  box(128,172,102,130,7,foil,ink);
  for(const [name,x,y,t] of [['Open',99,132,'OTVÍRÁNÍ'],['Close',157,132,'ZAVÍRÁNÍ'],['First',99,204,'PRVNÍ'],['Release',157,204,'UVOLNĚNÍ']]){
    socket(x,y,36,36,18);
    box(x,y,35,35,18,black,'#888',.76);
    box(x,y,27,27,13.5,'#eeeeee');
    g.save();g.translate(x,y);
    if(name==='Close'){
      path('M-10 -9L-1 0L-10 9ZM10 -9L1 0L10 9Z',black,1.1,black);
    }else{
      const fill=name==='Release'?null:black;
      path('M1 -10L10 0L1 10Z',black,1.3,fill);
      if(name==='First')label('1',-5,0,13,9,black,850);
      else path('M-1 -10L-10 0L-1 10Z',black,1.3,fill);
    }
    g.restore();
    if(name!=='First')lamp('',x-11,y-11,({Open:22,Close:23,Release:24})[name],6);
    button(name,x,y,29);
    label(t,x,y+26,5.65,51);
  }
  label('DVEŘE',128,168,7.5);
  capsule(218,130);lamp('doorA',218,118,21);tactile('Automatic',218,142);label('DVEŘE|AUTOMAT',218,166.4,5.5);
  label('VYPNUTÍ|REKUPERACE',277,86,5.6);
  for(const [x,j] of [[277,0],[304,1]]){
    capsule(x,124);lamp('switch'+j,x,112,j+30);tactile(j?'PointThrow':'PointCoast',x,136);
    label('VÝHYBKA|'+(j?'I':'0'),x,161,5,26);
  }
  selector(292,205,[['Single','1'],['WiperOff','0'],['Intermittent','C'],['Slow','1/2'],['Fast','2/2']],'STĚRAČ A OSTŘIKOVAČ',98,64);
  box(292,217,19,19,10,key,ink,1);symbol('wiper',292,217,.83);button('Wash',292,217,19);
  socket(218,197,36,36,18);
  box(218,197,36,36,18,'#111111','#666666',.7);
  button('TurnLeft',204,197,23,34);button('TurnRight',232,197,23,34);
  label('SMĚROVKY',218,229,5.65);

  plate(3,370);
  // U12 and the right wing of 9326. The small round insert, perforations
  // and lower window next to the glass are shaded in finish.wgsl.
  box(145,125,179,141,7,key,'#777',1.1);
  box(145,125,173,135,6,black,'#272727');
  label('NOUZOVÁ BRZDA',329,164,5.9,57);
  button('Emergency',329,131,44);
  buttons.Rescue=[-3,46,171,44,44];
  buttons.Bell=[6,0,0,31,31];
  buttons.Grip=[6,0,0,76,44];
  buttons.Flash=[6,0,0,20,29];
  buttons.RailRelease=[7,0,0,30,30];
  buttons.RailAnnounce=[7,0,0,36,26];
  // Fixed right pillar. The symbol belongs to the physical cap, off the film.
  buttons.CabDoorToggle=[8,0,0,38,38];
  buttons.Intercom=[5,53,191,52,207];
  // Dedicated geometry on the movable seat. Dimensions of the touch surfaces.
  buttons.Armrest=[9,0,0,236,64];
  buttons.SeatRaise=[9,0,0,49,32];
  buttons.SeatLower=[9,0,0,49,32];
  buttons.SandPedal=[4,0,0,58,58];
  buttons.BellPedal=[4,0,0,58,58];

  // APEX. These texels sit under the opaque centre glass, separated
  // from its exposed frame by a gutter for filtered and mipmapped edges.
  label('APEX',73,203,7.8,29,'#aaa',500);
  g.setTransform(s,0,0,s,260*s,64*s);
  g.fillStyle='black';g.fillRect(0,0,256,192);
  const fields=['Příští zastávka','Cílová zastávka'];
  fields.forEach((v,i)=>label(v,40,9+i*37,9.3,75,ink,490));
  path('M4 78H252M4 111H252',ink,.65);
  ['Hlásič','Orientace','Linka','Ev. číslo'].forEach((v,i)=>{
    label(v,32+i*64,121,9.6,60,ink,500);
    if(i>0)path('M'+(i*64)+' 116v32','#777',.75);
  });
  const softKeys=['Dispečer','Menu','Vyhlaš'];
  const touch=['ApexDispatch','ApexMenu','ApexAnnounce'];
  for(const [k,v] of softKeys.entries()){
    const x=43+k*85;
    box(x,171,80,31,2,'#0e0e0e',ink,1.4);
    label(v,x+9,171,11.8,53,ink,645);
    g.save();g.translate(x-28,171);
    if(k===0)path('M-7 -5L7 -2V2L-7 5ZM-4 5L-3 8H0L-1 5',ink,1,ink);
    else if(k===1){
      box(0,0,13,13,1,null,ink);
      path('M-4 -3H4M-4 0H4M-4 3H4',ink,1.2);
    }else symbol('speaker',0,0,.91);
    g.restore();
    button(touch[k],Math.round(67+x*156/256),171,49,21);
  }
  button('ApexStop',119,78,104,21);
  button('ApexDestination',119,100,104,21);
  // Alternative targets on the same glass when the dispatch menu is open.
  ['ApexTraffic','ApexVehicle','ApexOperations'].forEach((name,j)=>
    button(name,145,78+22*j,146,20));

  // Equipment rack below the terminal. Use the unprinted upper-right
  // corner of the wiper panel and the hidden patch behind the APEX glass.
  side=5;offset=0;
  g.setTransform(s,0,0,s,228*s,328*s);
  g.fillStyle=grey;g.fillRect(0,0,204,76);
  box(102,38,201,73,9,'#929292',ink,1.1);
  box(169,22,55,34,2,black,'#575757');
  const switches=['Power','Mode','Fan','Vents','Fresh','Down','Up'];
  const commandX=[15,39,63,87,111,155,183];
  for(const [k,v] of commandX.entries()){
    box(v,59,18.5,18.5,9.25,black,ink,.8);
    if(k===0)path('M12 55A5 5 0 1 0 18 55M15 53V58',ink,1.45);
    if(k===1)symbol('air',v,59,.73);
    if(k===2){
      g.save();g.translate(v,59);
      for(let j=0;j<4;j++){path('M0 0Q-5 -7 0 -7Q4 -6 0 0',null,0,ink);g.rotate(Math.PI/2);}
      g.restore();
    }
    if(k===3)symbol('up',v,59,.66);
    if(k===4)path('M105 59H117M114 56L117 59L114 62M108 56L105 59L108 62',ink,1.2);
    if(k>4)label(k===5?'−':'+',v,59,13);
    button('Climate'+switches[k],174+Math.round(v*1.5),145,31,32);
  }
  for(const [j,x] of [39,63,87,111].entries())for(let k=0;k<4;k++){
    const y=10+10.3*k;
    if(j===3&&k<2)continue;
    box(x,y,7.8,7.8,4,black,ink,.5);
    label([['A','≈','❄','≋'],['A','I','II','III'],['A','↑','↕','↓'],['','','→','↺']][j][k],x,y,6,6.6);
  }
  // A separate patch in the unprinted area behind and left of the LCD.
  // Mask it from the surrounding graphite on the APEX sheet.
  g.setTransform(s,0,0,s,1266*s,82*s);
  g.fillStyle='black';g.fillRect(0,0,160,142);
  function stack(x,y,legend,hotKey){
    box(x,y,24,33,5,'#767676',ink,.85);
    label(legend,x,y-22,5.9,42,ink,650);
    box(x,y+6,13,13,6.5,key,ink,.85);
    box(x,y-8,11,11,5.5,'#eee');
    if(hotKey)button(hotKey,166+x*2,194+(y+6)*2,33,33);
  }
  stack(36,31,'ZÁŘIVKY','SalonLamps');
  path('M31 23H41M32 25V26M36 25V26M40 25V26',black,1);
  box(109,31,66,33,5,'#787878',ink,.7);
  box(109,37,13,13,6.5,key,ink,.85);
  label('SALÓN',109,9,6.8);
  path('M106 36A3.5 3.5 0 1 0 112 36M109 33V37',ink,.8);
  button('SalonAuto',384,268,37,35);
  for(const x of [88,109,130])box(x,21,6,6,3,'#eee');
  label('AUTO',109,28,5.3);
  symbol('air',130,29,.41);
  stack(36,76,'SBĚRAČ|NAHORU','CollectorUp');
  stack(80,76,'SBĚRAČ|DOLŮ','CollectorDown');
  for(const x of [36,80])path('M'+x+' 64l4 4 -4 3 -4 -3ZM'+(x-4)+' 63h8',black,.85);
  stack(36,120,'UZEMNĚNÍ');
  path('M36 108V112M32 112H40M33 114H39M35 116H37',black,.85);
  stack(80,120,'REZERVA');
  stack(124,120,'RESET OIS','OisReset');
  label('OIS',124,112,5,10,black);

  // LCD underprint. Keep the fine rules legible at the seated distance.
  g.setTransform(s,0,0,s,440*s,320*s);
  g.fillStyle='black';g.fillRect(0,0,424,320);
  const x=214,y=130,rad=90;
  label('TAH [%]',49,18,10,75,ink,510);
  label('A    B    C    D',49,33,10.5);
  for(let i=-10;i<=10;i++){
    const t=134+i*8.6;
    path('M16 '+t+'h'+(i%5===0?10:4)+'M80 '+t+'h'+(i%5===0?-10:-4),ink,.9);
  }
  path('M16 134H80',ink,1.15);
  for(const [t,n] of [[48,100],[134,0],[220,100]])for(const xx of [9,87])label(String(n),xx,t,6.6,13,ink,540);
  label('BRZDA [%]',49,233,10.3,76);label('SÍŤ   [V]   BAT',49,251,9.3,74);
  for(let j=0;j<=5;j++){
    const t=289-j*6.4;
    label(String(j*200),13,t,5.9,19,ink,530);
    label(String(j*6),80,t,5.9,14,ink,530);
    path('M23 '+t+'h4M72 '+t+'h-4',ink,.8);
  }
  path('M22 292H72M22 256H72',ink,.9);
  g.save();g.translate(x,y);
  g.beginPath();g.arc(0,0,rad,-Math.PI/2-2.32,-Math.PI/2+2.32);
  g.lineWidth=1.35;g.strokeStyle=ink;g.stroke();
  for(let n=0;n<=16;n++){
    const a=(n-8)*.29,outer=n%2===0?69:80;
    g.save();g.rotate(a);path('M0 -90V-'+outer,ink,n%2===0?2.2:1.17);g.restore();
    if(n%2===0)label(String(n*5),Math.sin(a)*58,-Math.cos(a)*58,13,24,ink,575);
  }
  g.restore();
  // The live speed readout is opaque inside r=37. These two small
  // runs fit in the otherwise unused centre of the printed scale.
  displayType('Kvad',214,121,48,18,16,600);
  displayType('EMA',214,136,30,11,11,620);
  displayType('zap',214,146.5,30,10,10.5,635);
  box(214,184,60,14,1,null,ink);box(214,200,43,13,1,null,ink);
  for(let j=1;j<7;j++)path('M'+(184+60*j/7)+' 177v14',ink,.6);
  for(let j=1;j<5;j++)path('M'+(192.5+43*j/5)+' 194v12',ink,.6);
  box(208,259,227,61,1,null,ink,1.2);
  // U11. The small numbers refer to the CCTV heads, separate from
  // the six door leaves on the right. 7PD points out of the doorway.
  box(375,155,46,253,16,null,ink,1.2);
  for(const l of [54,112,188,253])box(375,l,44,13,1,null,ink,1.15);
  for(const l of [116,192])box(375,l,46,5,1,null,ink,.91);
  for(const t of [66,93,135,162,210,239])box(394,t,10,22,1,null,ink,1.38);
  for(const [name,x,y] of [['1L',408,48],['2P',408,122],['3P',408,198],
                            ['4L',342,48],['5L',379,15],['6L',364,66],
                            ['7PD',366,135],['8P',364,210]]){
    label(name,x,y+9,8.2,21,ink,600);
    g.save();g.translate(x,y);
    if(name==='4L')g.scale(-1,1);
    path('M-3 -3Q-7 -4 -6 -1L-4 0M-3 -3L4 0L0 4Z',ink,1,ink);
    g.restore();
  }
  for(let i=0;i<10;i++){
    box(23+42*i,305,38,19,1,null,ink,1.3);
    if(i<6)label(String([10,15,20,30,40,50][i]),23+42*i,305,13);
    if(i>7)label(i===8?'L':'P',23+42*i,305,13);
  }

  // Reusable text runs. The shader never has to synthesize a 7-segment number.
  g.setTransform(s,0,0,s,864*s,320*s);
  g.fillStyle='black';g.fillRect(0,0,672,320);
  [...'0123456789:−'].forEach((n,i)=>displayType(n,16+32*i,24,32,48,42,680));
  ['AUTO','Disp','+5','−5'].forEach((n,i)=>label(n,414+60*i,25,19,55));
  // Three curved STOP legends around each red mushroom.
  g.save();g.translate(648,24);
  for(let i=0;i<3;i++){
    for(const [j,l] of [...'STOP'].entries()){
      g.save();g.rotate((j-1.5)*.352);label(l,0,-16,8.5,6.6,ink,770);g.restore();
    }
    g.rotate(Math.PI*2/3);
  }
  g.restore();
  const messages=[
    'BLOKOVÁNÍ JÍZDY','ZAVÍRÁNÍ DVEŘÍ','NOUZOVÁ BRZDA','ZÁCHRANNÁ BRZDA',
    'PŘEKÁŽKA VE DVEŘÍCH','ZASTÁVKA','PŘÍŠTÍ ZASTÁVKA','BEZ CESTUJÍCÍCH',
    'JÍZDA','BDĚLOST','ZAPARKUJTE','ZAPNUTO → TRAKCE','PÍSEK  %','OHLÁŠENO','RYCHLOST','DVEŘE',
    'KAMERY','BATERIE','KONTROLA','DENNÍ KM','DIAGNOSTIKA','OTEVŘENO','ZAVŘENO','VÝSTRAHA','PODVOZEK','UVOLNĚNÍ DVEŘÍ',
  ];
  [...stops,'', ...messages].forEach((t,i)=>{
    displayType(t,84+(i%4)*168,56.5+17*Math.floor(i/4),168,17,13.2,575);
  });

  // Type for F pages. Split over two unprinted header margins. These
  // rectangles are masked back out of the paint layer by cab_finish.
  g.setTransform(s,0,0,s,811*s,5*s);
  g.fillStyle='black';g.fillRect(0,0,424,51);
  const items=['STAV PÍSKOVAČŮ','KAMEROVÝ SYSTÉM',
    'VYPÍNÁNÍ POHONŮ PODVOZKŮ/NÁPRAV','TOPENÍ A VENTILACE SALÓNU',
    'VĚTRÁNÍ','TOPENÍ'];
  items.forEach((v,j)=>displayType(v,106+(j%2)*212,8.5+17*Math.floor(j/2),212,17,12.6,505));
  g.setTransform(s,0,0,s,1274*s,5*s);
  g.fillStyle='black';g.fillRect(0,0,244,42);
  ['SALÓN','KABINA','°C','A','B','C','D','%'].forEach((v,j)=>
    displayType(v,30.5+(j%4)*61,10.5+Math.floor(j/4)*21,61,21,15,550));

  g.setTransform(s,0,0,s,811*s,283*s);
  g.fillStyle='black';g.fillRect(0,0,416,34);
  ['Dopravní','Vlakový','Provozní','Tíseň','Volání','Spojeno','Ukončit','Zpět'].forEach((v,j)=>
    displayType(v,52+(j%4)*104,8.5+17*Math.floor(j/4),104,17,14,610));

  // Context soft keys and table legend on the drive isolation page.
  // Above the rail brake keys, so the legend over the points stays clear.
  g.setTransform(s,0,0,s,11*s,323*s);
  g.fillStyle='black';g.fillRect(0,0,204,32);
  ['VYPNOUT','ZAPNOUT','HP1','km/h','0–2','3–5','6–7','NÁPRAVA'].forEach((v,j)=>
    displayType(v,25.5+51*(j%4),8+16*Math.floor(j/4),51,16,11.8,595));

  // Inside the empty message box of the dial. cab_lcd blanks this
  // rectangle before compositing the active warning or dot-key page.
  g.setTransform(s,0,0,s,542*s,559*s);
  g.fillStyle='black';g.fillRect(0,0,212,38);
  ['VENKOVNÍ TEPLOTA','BUDÍK','VYPNUTO','ZAPNUTO'].forEach((v,j)=>
    displayType(v,53+(j%2)*106,9.5+19*Math.floor(j/2),106,19,14,610));

  // Light inscription visible on the edge of the controller plate in
  // U7. Keep the oval and weight of the light print but draw a generic
  // lever diagram instead of a manufacturer badge. Below the APEX glass.
  g.setTransform(s,0,0,s,1270*s,274*s);
  g.fillStyle='black';g.fillRect(0,0,188,39);
  g.save();
  g.transform(1,0,-.32,1,7,0);
  box(27,19,42,27,15,null,ink,2.2);
  path('M14 24A15 15 0 0 1 40 24M27 27L21 12M18 12H24',ink,2.1);
  box(27,26,5,5,2.5,ink);
  label('Ruční řadič',117,20,23,126,ink,615);
  g.restore();

  // Supersample type and single-pixel line art independently of game AA.
  const out=document.createElement('canvas');out.width=width;out.height=height;
  const c=out.getContext('2d',{alpha:false});
  c.imageSmoothingQuality='high';c.drawImage(surface,0,0,width,height);
  const a=c.getImageData(0,0,width,height).data;
  let str='';for(let i=0;i<a.length;i+=4)str+=String.fromCharCode(a[i]);
  return {buttons,lamps,tiles,pixels:btoa(str)};
}
