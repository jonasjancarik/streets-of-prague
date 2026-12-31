// End-to-end pilot with the live fleet. No clock, traffic or tram overrides.
import assert from 'node:assert/strict';
import {appendFileSync} from 'node:fs';
import {join} from 'node:path';
import {publishedStreet,railProfile} from './rust-tram-line9.mjs';
import {lookout,driverStep,legWatch,liveDrivers,railLookout,stationaryProbes,queueDrivers,queueObjects} from './rust-tram-lookout.mjs';

export async function drivePilot({call,step,shot,id,s,check,passenger,out,stops,limits,track,deskOnly,routeOnly=false,wetNight=false,working=null,retain=null,holds=null}){
 const trace=(kind,data)=>appendFileSync(join(out,'pilot.jsonl'),JSON.stringify({kind,...data})+'\n');
 const actor=()=>passenger(s,id);
 const profile=working&&railProfile(id,trace,track);
 const platforms=[];
 // Optional moving frames on the same live service. Keep the camera and
 // timing of the normal run unchanged when no moving views were requested.
 const portals=working&&retain?[
   ...(working.first?[
     ['spojovaci-exit',17565],
     ['luka-in',17928],
     ['luka-sign',18062],
     ['strazni-in',18689],
     ['strazni-sign',18782],
     ['ohrada-in',19451],
     ['olsanska-in',20869],
     ['bulhar-approach',22839],
     ['bulhar-viaduct',22870],
     ['bulhar-exit',22905],
   ]:[
     ['slanska-west',478],['slanska-hill',573,'overhead'],['slanska-platform',665,'overhead'],['slanska-cab',685],
     ['spalena-in',10297],['spalena-crossing',10318,'overhead'],
   ]),
   ['wilsonova-approach',working.first?22991:11782],
   ['wilsonova-in',working.first?23001:11789],
   ['wilsonova',working.first?23029:11836],
   ['wilsonova-out',working.first?23060:11865],
   ['wilsonova-depart',working.first?23078:11877],
   ['wilsonova-overhead',working.first?23084:11890,'overhead'],
   ...(working.first?[
     ['spalena-in',24538],['spalena-crossing',24561,'overhead'],
     ['legii-in',25406],
     ['legii-east',25419],
     ['legii-west',25750],
     ['legii-out',25762],
     ['andel-in',26479],
     ['klamovka-in',28166],
     ['kavalirka-in',29998],
     ['postovka-in',30811],
     ['golf-in',31460],
     ['motol-in',32434],
     ['motol-bend',32582],
     ['hlusickova-in',33674],
     ['hlusickova-sign',33788],
     ['slanska-bend',34599],
   ]:[]),
 ].filter(([name])=>retain.has(name)):[];
 const scan=lookout(track,working?.clearance);
 const rails=working&&railLookout(track);
 let lastNotice=s.police.runtime?.last_notice?.sequence??0;
 let lastQueueObjects=-Infinity;
 let requested=false;
 const incidents=[];
 // The forward lookout deliberately ignores traffic behind the cab. Retain
 // independent evidence of vehicles alongside all three sections, including
 // a follower coming into contact with the tail on a bend.
 const alongside=(parts,fleet)=>liveDrivers(fleet)
   .filter(c=>parts.some(p=>(p.x-c.x)**2+(p.y-c.y)**2 < 14**2))
   .map(({id,x,y,h,vx,vy,angular_velocity,braking,class:car,kind,height,level,transform})=>
     ({id,x,y,h,vx,vy,yaw:angular_velocity,braking,kind:car??kind,height,level,
       body_z:transform?.origin?.[2],up:transform?.axes?.[2]?.[2]}));
 // Rail reservations, braking and real bodies have separate evidence.
 // Keep near-line IDs so that an approach can be reconstructed from
 // chainage even if it clears before the next screenshot.
 const nearbyTrams=({parts})=>{
   const {actors,lines}=s.trams.runtime;
   const {x,y}=parts[1];
   return actors.filter(v=>v.id!==id && (v.parts[1].x-x)**2+(v.parts[1].y-y)**2<85**2)
     .map(({id,line,station,speed,dwell,wait_for,ghost})=>({
       id,line,ref:lines[line].ref,station,speed,dwell,wait_for,ghost,
     }));
 };
 const observeIncident=()=>{
   const notice=s.police.runtime?.last_notice;
   if(notice && notice.sequence>lastNotice){
     const parts=s.trams.runtime.actors.find(v=>v.id===id)?.parts??[];
     trace('notice',{...notice,time:s.progress.clock,parts,beside:alongside(parts,s.traffic),
       detached:alongside(parts,s.motion)});
     incidents.push(notice.crime);
     lastNotice=notice.sequence;
   }
 };
 const manual=()=>s.trams.runtime.manual;
 const run=()=>manual().duty;
 let aboard=working?0:56;
 const checkLoad=()=>{
   const load=manual().t15.load;
   assert(aboard>=0 && aboard<=200,'15T occupancy outside design load');
   assert.deepEqual(load,{aboard,mass_kg:43800+aboard*75},'rider accounting at the doors');
   assert.equal(s.trams.render?.saloon_figures,aboard,'articulated saloon at the doors');
   return load;
 };
 checkLoad();
 // The 15T nose is on call zero while its rear bogie is still on the
 // previous loop. Unroll the same centreline over this single direction.
 const nose=()=>{
   const p=actor().station+15.55;
   return working && p>stops[0][0]+working.length/2?p-working.length:p;
 };
 const gap=station=>station-nose();
 const diagram=working?s.trams.runtime.trip.calls:null;
 const booked=run().timing?.departure_minute;
 const toDeparture=()=>{
   const due=run().timing.departure_minute*60;
   return (due-s.progress.clock%86400+129600)%86400-43200;
 };
 assert(Number.isInteger(booked)&&booked>=0&&booked<1440,'line 9 running card at relief');
 const advance=async (input,count,betweenStops=false)=>{
   s=await step(input,count,betweenStops);
   observeIncident();
   if(working&&s.physics?.ready===false)s=await publishedStreet(s,call);
 };
 const capture=async (label,view='eye')=>{s=await shot(label,view);observeIncident();};
 const lens=async (label,yaw,pitch,magnification,settle=12)=>{
   const fov=s.camera.fov;
   const scroll=async delta_y=>{
     const state=await call({op:'pointer',kind:'wheel',delta_y});
     assert(state.pointer_consumed,'desk wheel not consumed');
   };
   await scroll(-400*Math.log(magnification));
   s=await shot(label,'eye',yaw,pitch,1,settle);
   const ratio=Math.tan(fov*Math.PI/360)/Math.tan(s.camera.fov*Math.PI/360);
   assert(Math.abs(ratio-magnification)<.001,'cab magnification '+ratio);
   if(label==='climate'){
     await click('ClimateFan');
     assert.equal(panel().equipment.fan,2);
   }
   if(label==='instruments'){
     await click('Ten');
     assert.equal(panel().limit,10);
     s=await shot('selected-ten','eye',yaw,pitch,1,3);
     assert.equal(manual().t15.pressed,layout.indexOf('Ten')+1);
     await click('Ten');
     assert.equal(panel().limit,0);
   }
   await scroll(500);
   await advance({},6);
 };
 const clicked=new Set();
 const layout=(await call({op:'status'})).pointer_ui.tram_keys;
 if(!routeOnly)assert.equal(layout.length,108);
 const panel=()=>manual().t15.panel;
 const meters=()=>panel().electrical;
 const mirror=()=>panel().equipment.mirror;
 const firstWater=mirror().water;
 if(wetNight)assert(firstWater>.9,'rain on mirrors at relief');
 else if(s.progress.weather.conditions.rain===0)assert.equal(firstWater,0);
 const mirrorCheck=()=>{
   trace('mirror-glass',{initial:firstWater,...mirror(),time:s.progress.clock});
   if(wetNight)assert(mirror().water>0 && mirror().water<firstWater*.72,'heat must clear the rain film gradually');
 };
 const checkPower=()=>{
   const p=meters();
   assert(p.charging && p.battery_v>24 && p.battery_v<30,'24 V charging circuit');
   assert(p.line_v>=600 && p.line_v<=750 && Math.abs(p.line_a)<=1200.01,'DC feeder limits');
   assert(p.aux_kw>0 && p.aux_kw<=60,'auxiliary demand');
   return p;
 };
 const awaitClosure=async max=>{
   for(let j=0;manual().locked&&j<max;j++){
     if(run().held!==0){
       trace('retry',{held:run().held,time:s.progress.clock});
       await click('Close');
       assert(run().warning>0);
     }
     await advance({},30);
   }
 };
 const press=async name=>{
   const index=layout.indexOf(name);
   assert(index>=0,'unknown control '+name);
   let points=(await call({op:'status'})).pointer_ui?.tram_panel;
   if(!points?.[index]){
     // Turn the actual driver's head. The side wings can be outside
     // the current aspect and the bell travels with the parked handle.
     const left=['Bell','Flash','Grip','Rescue','Distress','CabHalf','CabReading','CabOff','CabFull','Traction','Standby','SystemOff','BatteryOn','BatteryOff','HeatGlass','HeatMirrors','HeatFoot','FootUp','FootDown'].includes(name);
     const rack=/^(Climate|Collector|Salon|Ois|Intercom)/.test(name);
     const jamb=name==='CabDoorToggle';
     s=await shot('look-'+name,'eye',jamb ? -1.72 : rack ? -.86 : left ? .62 : -.62,rack ? -.69 : -.25);
     points=s.pointer_ui?.tram_panel;
   }
   assert(points?.[index],'key not visible '+name+' '+JSON.stringify(points));
   const [x,y]=points[index];
   for(const kind of ['move','press']){
     s=await call({op:'pointer',kind,...(kind==='move'?{x,y}:{})});
     assert(!s.error,s.error);
     if(kind!=='move')assert(s.pointer_consumed,'missed button '+name);
   }
   return {index,x,y};
 };
 const letGo=async()=>{
   s=await call({op:'pointer',kind:'release'});
   assert(s.pointer_consumed && !s.pointer_ui.pressed,'release captured desk contact');
 };
 const click=async name=>{
   const {index,x,y}=await press(name);
   await letGo();
   assert.equal(manual().t15.pressed,index+1,'wrong control '+name);
   clicked.add(name);
   trace('click',{index,name,x,y,time:s.progress.clock});
 };
 // Hold a real edge picture. A manual orbit or a "view" command in
 // the middle would mask a failed press or a failure to look back.
 const glance=async (side,prefix='')=>{
   const name=prefix+(side?'platform':'driver');
   const before=s.camera;
   const delta=(a,b)=>a.map((v,i)=>v-b[i]);
   const length=a=>Math.hypot(...a);
   const dot=(a,b)=>a.reduce((d,x,i)=>d+x*b[i],0);
   const unit=a=>a.map(v=>v/length(a));
   const facing=c=>unit(delta(c.target,c.eye));
   const [x,y]=s.pointer_ui.tram_mirrors[side];
   await call({op:'pointer',kind:'move',x,y});
   const down=await call({op:'pointer',kind:'press'});
   assert(down.pointer_consumed && down.pointer_ui.pressed);
   s=await shot('turn-'+name,null,0,0,1,7);
   assert(s.pointer_ui.pressed && s.camera.fov<before.fov);
   const partial=dot(facing(before),facing(s.camera));
   s=await shot('glance-'+name,null,0,0,1,14);
   assert.equal(s.pointer_ui.tram_mirrors,null);
   assert(s.pointer_ui.pressed && length(delta(before.eye,s.camera.eye))<.002);
   const f=facing(before), [a,b,c]=before.up;
   const right=unit([f[1]*c-f[2]*b,f[2]*a-f[0]*c,f[0]*b-f[1]*a]);
   const centre=unit([.7097,.285,side?1.73:-1.05]);
   const look=facing(s.camera);
   assert(Math.abs(dot(right,look)-centre[2])<.001);
   assert(Math.abs(dot(before.up,look)-centre[1])<.001);
   assert(partial>dot(f,look)&&partial<.99999,'continuous head turn');
   const fov=s.camera.fov;
   assert(fov>18&&fov<32);
   await letGo();
   s=await shot('return-'+name,null,0,0,1,17);
   assert.equal(s.pointer_ui.tram_mirrors.length,2);
   assert.equal(s.camera.fov,before.fov);
   assert(length(delta(facing(before),facing(s.camera)))<.001);
   assert.deepEqual(panel().mirrors,[[0,0],[0,0]]);
   trace('glance',{name,x,y,partial,fov,time:s.progress.clock});
 };
 // Grab the rendered cylinder, then keep capture outside its bounds.
 const drag=async travel=>{
   s=await shot('grab-'+travel,'eye',.58,-.34);
   const index=layout.indexOf('Grip');
   const [x,y]=s.pointer_ui.tram_panel[index];
   const dist=s.pointer_ui.tram_stroke_px;
   await call({op:'pointer',kind:'move',x,y});
   s=await call({op:'pointer',kind:'press'});
   assert(s.pointer_consumed && manual().t15.pressed===index+1);
   const move=async (h,v)=>{
     s=await call({op:'pointer',kind:'move',x:x+h*dist,y:y-v*dist});
     assert(s.pointer_consumed);
   };
   clicked.add('Grip');
   if(travel==='cab-tip'){
     await move(.5,0);
     assert(panel().tilt>0 && !panel().cab_open);
     assert(!manual().locked && !run().warning && !manual().t15.roll_release);
   }else if(travel==='tip'||travel==='tip-hold'){
     await move(.5,0);
     assert(panel().tilt>0 && run().warning>0);
     await move(.75,.6);
     assert(run().warning>0,'tip is one shot');
     const prolonged=travel==='tip-hold';
     await advance({},prolonged?207:36);
     assert(panel().tilt>.12 && run().close_held && run().warning>0);
     assert(manual().locked && run().strokes.some(t=>t>.7));
     if(prolonged){
       trace('warn-held',{source:'grip',time:s.progress.clock,warning:run().warning});
       await move(.05,0);
       await advance({},3);
       assert(!run().close_held && run().warning===0);
     }
   }else if(travel==='blocked'){
     await move(0,1);
     await advance({},36);
     assert.equal(actor().speed,0);
     assert.equal(manual().t15.cruise,null);
   }else{
     await move(0,.14);
     await advance({},90);
     assert.equal(manual().t15.cruise,5);
     assert(actor().speed>0 && actor().speed*3.6<6);
     trace('detent',{speed:actor().speed,time:s.progress.clock});
     profile?.observe(s,nose());
     await move(0,-.8);
     for(let j=0;j<20&&actor().speed>0;j++)await advance({},12);
     assert.equal(actor().speed,0);
     assert.equal(manual().t15.cruise,null);
   }
   s=await call({op:'pointer',kind:'release'});
   assert(s.pointer_consumed && !s.pointer_ui.pressed);
   trace('grip',{index,travel,x,y,time:s.progress.clock});
   s=await shot('release-'+travel,'eye');
 };
 check(s);
 if(!routeOnly)await exerciseDesk();
 else if(wetNight){
   await click('HeatGlass');
   await click('HeatMirrors');
   await click('Dipped');
   await click('Slow');
   await advance({},42);
   assert(panel().heaters.slice(0,2).every(t=>t>0));
   assert.equal(panel().exterior,'Dipped');
   assert.equal(panel().sweep.mode,2);
   assert(mirror().water>firstWater*.95);
   assert(panel().sweep.phase>.1);
   await capture('wet-relief');
 }
 // The start menu sets the initial weather. On a working lasting nearly
 // an hour showers can move on and the 10-minute heating timers can expire.
 // Inspect the actual instruments at the platform before the door warning.
 const glassAtStop=async i=>{
   const rain=s.progress.weather.conditions.rain;
   const hour=s.progress.clock%86400/3600;
   if(wetNight)assert(hour>=22||hour<6,'night working left the night period');
   if(i===1 && wetNight){
     assert(rain>.9 && panel().sweep.swept && panel().sweep.mode===2);
     mirrorCheck();
   }
   if(rain>.25){
     if(!panel().heaters[0])await click('HeatGlass');
     if(!panel().heaters[1])await click('HeatMirrors');
     if(panel().exterior!=='Dipped')await click('Dipped');
     if(!panel().sweep.mode)await click('Slow');
   }else if(rain<.08 && panel().sweep.mode===2){
     await click('WiperOff');
   }
   trace('glass',{i,time:s.progress.clock,rain,water:mirror().water,heat:panel().heaters[1],
     wiper:panel().sweep.mode,lights:panel().exterior});
 };
 async function exerciseDesk(){
   const seated=s.camera.eye;
   const wheel=async delta_y=>assert((await call({op:'pointer',kind:'wheel',delta_y})).pointer_consumed);
   const fromDoor=async label=>{
     for(let i=0;i<3;i++){await wheel(500);await advance({},2);}
     s=await shot(label,'eye',0,-.37);
   };
   if(deskOnly){
     // Pull back from the detent. Both wings should be clickable without
     // panning, with the original field of view and real parallax.
     const {eye,fov}=s.camera;
     const seatPitch=s.camera.target.reduce((sum,n,i)=>sum+(n-eye[i])*s.camera.up[i],0);
     assert(Math.abs(seatPitch+Math.sin(.246))<.001,'default seated pitch');
     await wheel(500);
     s=await shot('over-seat','eye',0,0);
     assert.equal(s.camera.fov,fov);
     assert(s.camera.eye[1]>eye[1]+.3);
     for(const name of ['Emergency','Rescue','ApexMenu','BatteryOn','Grip','Open','CabDoorOpen']){
       assert(s.pointer_ui.tram_panel[layout.indexOf(name)],'not in overview '+name);
     }
     await click('Help');
     assert(panel().help);
     await click('Help');
     assert(!panel().help);
     await click('ShadeDown');
     await click('ShadeDown');
     await advance({},38);
     await capture('sunshade-over-seat');
     const high=s.camera.eye;
     await wheel(500);
     await click('ShadeDown');
     await advance({},24);
     s=await shot('over-shoulder','eye',0,0);
     assert.equal(panel().shade,.75);
     assert(Math.abs(s.camera.fov-49.7)<1e-6);
     assert(high[1]-s.camera.eye[1]>.12 && s.camera.eye[1]-eye[1]>.18);
     for(const name of ['Open','ApexMenu','BatteryOn','Grip','ShadeUp']){
       assert(s.pointer_ui.tram_panel[layout.indexOf(name)],'not behind seat '+name);
     }
     // Same two real inspection cameras at both extremes of lift. The
     // projected points must move with the sloped tray and retrace the
     // lift stroke. Keep the driver's original setting.
     const liftTray=async(up,label)=>{
       assert.equal(panel().footrest,2);
       const feet=()=>['SandPedal','BellPedal'].map(name=>s.pointer_ui.tram_panel[layout.indexOf(name)]?.[1]);
       const before=feet();
       for(let i=0;i<2;i++)await click(up?'FootUp':'FootDown');
       s=await shot(label,'eye',0,0);
       assert.equal(panel().footrest,up?4:0);
       const after=feet();
       assert(after.every((y,i)=>(y-before[i])*(up?-1:1)>10),'both pedal strokes '+label);
       trace('footboard',{label,before,after,notch:panel().footrest});
       for(let i=0;i<2;i++)await click(up?'FootDown':'FootUp');
       assert.equal(panel().footrest,2);
       assert(feet().every((y,i)=>Math.abs(y-before[i])<1),'restored pedal centres');
     };
     await liftTray(true,'raised-tread');
     for(let i=0;i<3;i++)await click('ShadeUp');
     await advance({},51);
     assert.equal(panel().shade,0);
     await wheel(500);
     s=await shot('beside-seat','eye',0,0);
     assert(Math.abs(s.camera.fov-51.403)<.001);
     await liftTray(false,'lowered-tread');
     assert(Math.hypot(...s.camera.eye.map((x,i)=>x-eye[i]))>.48);
     for(const name of ['Open','CabDoorClose','ApexMenu','BatteryOn','Grip','Emergency']){
       assert(s.pointer_ui.tram_panel[layout.indexOf(name)],'not beside seat '+name);
     }
     await click('Help');
     assert(panel().help);
     await click('Help');
     assert(!panel().help);
     await wheel(-500);
     s=await shot('seated-again','eye',0,0);
     assert.equal(s.camera.fov,fov);
     assert(Math.abs(s.camera.eye[1]-eye[1])<.025);
     s=await shot('desk-left','eye',.58,-.21);
     s=await shot('desk-right','eye',-.58,-.21);
     s=await shot('desk-detail','eye',0,-.16);
     await lens('instruments',0,-.18,3);
     await lens('door-switches',-.442,-.206,2.85);
     await lens('left-switches',.612,-.188,2.7);
     await lens('driver-mirror',.976,.47,2.45);
     await lens('platform-mirror',-1.18,.393,2.45);
     await lens('grip',.72,-.36,2.59);
     await lens('controller-plate',.73,-.462,2.8);
     await lens('line-terminal',-.79,-.14,3);
   }

   // Only the oblique door position exposes the adjusters. Recompute
   // the hit every time to catch stale projections as the seat moves.
   const chair=()=>panel().chair;
   for(const name of ['Armrest','SeatRaise','SeatLower']){
     assert(!s.pointer_ui.tram_panel[layout.indexOf(name)],name+' through the cushion');
   }
   await fromDoor('seat-adjust');
   const side=s.camera.eye;
   const point=name=>s.pointer_ui.tram_panel[layout.indexOf(name)];
   const tab=point('SeatRaise');
   assert(tab&&point('SeatLower')&&point('Armrest'));
   await click('SeatRaise');
   await advance({},18);
   assert.equal(chair().height,1);
   await click('SeatRaise');
   await advance({},20);
   assert.equal(chair().lift_mm,40);
   assert(Math.abs(point('SeatRaise')[1]-tab[1])>3);
   const folded=point('Armrest');
   await click('Armrest');
   s=await shot('armrest-moving','eye',0,-.37,1,18);
   assert(chair().lowered&&chair().fold>.38&&chair().fold<.62);
   s=await shot('armrest-down','eye',0,-.37,1,26);
   assert.equal(chair().fold,1);
   assert(Math.hypot(...s.camera.eye.map((x,i)=>x-side[i]))<.002);
   assert(Math.hypot(...point('Armrest').map((x,i)=>x-folded[i]))>40);
   await click('Armrest');
   await advance({},44);
   assert.equal(chair().fold,0);
   await wheel(-500);
   s=await shot('seat-high','eye');
   const dy=s.camera.eye[1]-seated[1];
   trace('seat',{dy,tab,folded});
   assert(Math.abs(dy-.04)<.001,'seat height '+dy);
   if(deskOnly)await lens('seat-high-mirror',-1.18,.393,2.45);
   await fromDoor('seat-raised');
   for(let j=0;j<2;j++){
     await click('SeatLower');
     await advance({},18);
   }
   await wheel(-500);
   s=await shot('seat-normal','eye');
   assert.equal(chair().height,0);
   assert.equal(chair().lift_mm,0);
   assert(Math.hypot(...s.camera.eye.map((x,i)=>x-seated[i]))<.001);
   if(deskOnly) {
     await glance(0);
     await glance(1);
   }

   await click('Flash');
   assert(panel().flash>0 && !panel().high_beam);
   if(deskOnly)await lens('flash-plunger',.72,-.36,2.59,5);
   await advance({},38);
   assert.equal(panel().flash,0);
   await click('Beam');
   assert(panel().high_beam);
   await click('Flash');
   assert.equal(panel().flash,0);
   assert(!panel().high_beam);
   await click('Volume');
   assert.equal(panel().volume,3);
   await capture('alert-level');
   await click('Help');
   assert(panel().help);
   await click('Help');
   await click('CabDoorOpen');
   await advance({throttle:1},68);
   assert.equal(actor().speed,0);
   assert.equal(panel().cab_stroke,1);
   await drag('blocked');
   s=await shot('cab-door','eye',-1.6,-.26);
   assert(s.pointer_ui.tram_panel[layout.indexOf('CabDoorToggle')]);
   await click('CabDoorToggle');
   assert(!panel().cab_open && !manual().locked);
   await advance({throttle:1},24);
   s=await shot('cab-ajar','eye',-1.6,-.26,1,6);
   assert(actor().speed===0 && panel().cab_stroke>.45 && panel().cab_stroke<.55);
   await click('CabDoorToggle');
   assert(panel().cab_open && !manual().locked);
   await advance({},36);
   assert.equal(panel().cab_stroke,1);
   await capture('cab-interlock');
   await click('CabDoorClose');
   await advance({throttle:1},30);
   assert.equal(actor().speed,0);
   assert(panel().cab_stroke>0);
   await advance({},42);
   assert.equal(panel().cab_stroke,0);
   s=await shot('cab-closed','eye',-1.6,-.26);
   await click('CabDoorToggle');
   assert(panel().cab_open && !manual().locked);
   await advance({},60);
   await drag('cab-tip');
   await advance({},65);
   assert.equal(panel().cab_stroke,0);
   s=await shot('switches','eye',.58,-.16);
   await click('BatteryOff');
   assert.equal(panel().supply,'Traction','disconnect needs controls off');
   await click('Standby');
   await click('SystemOff');
   assert.equal(panel().supply,'Off');
   await click('BatteryOff');
   if(panel().startup.pending_off){
     assert(panel().equipment.cooling_s>0);
     await advance({},Math.ceil(panel().equipment.cooling_s*60)+2);
   }
   assert.equal(panel().supply,'Disconnected');
   await click('CabDoorToggle');
   assert(!panel().cab_open);
   await click('Distress');
   assert.equal(panel().radio.channel,'Idle');
   await click('RailAnnounce');
   assert.equal(panel().announcement,0);
   await click('RailRelease');
   await press('RailRelease');
   await advance({},36);
   await letGo();
   assert(!manual().locked && !run().demand);
   assert.equal(meters().battery_v,0);
   assert.equal(meters().line_a,0);
   await capture('battery-cut');
   s=await shot('battery','eye',.58,-.16);
   await click('Traction');
   assert.equal(panel().supply,'Disconnected');
   await click('SystemOff');
   assert.equal(panel().supply,'Disconnected');
   await click('BatteryOn');
   assert.equal(panel().supply,'Disconnected','a tap must not connect the battery');
   const contact=async frames=>{
     await press('BatteryOn');
     await advance({},frames);
     assert.equal(panel().startup.key,'On');
     trace('battery-contact',{frames,time:s.progress.clock,...panel().startup,supply:panel().supply});
   };
   await contact(240);
   assert.equal(panel().supply,'Disconnected');
   assert(Math.abs(panel().startup.held_s-4)<.02);
   s=await call({op:'pointer',kind:'release'});
   assert(s.pointer_consumed && !s.pointer_ui.pressed);
   assert.equal(panel().startup.held_s,0);
   await contact(299);
   assert.equal(panel().supply,'Disconnected');
   await advance({},1);
   assert.equal(panel().supply,'Off');
   s=await call({op:'pointer',kind:'release'});
   assert(s.pointer_consumed);
   assert(Math.abs(panel().startup.boot_s-60)<.02);
   await click('Standby');
   await click('Traction');
   assert.equal(panel().supply,'Off','boot interlock');
   await advance({throttle:1},60);
   assert.equal(actor().speed,0);
   await advance({},1500);
   await lens('booting',0,-.18,2.85);
   assert(panel().startup.boot_s>30 && panel().startup.boot_s<35);
   await advance({},Math.ceil(panel().startup.boot_s*60)+1);
   assert.equal(panel().startup.boot_s,0);
   await capture('boot-complete');
   await click('Traction');
   assert.equal(panel().supply,'Off','switch on before requesting traction');
   await click('Standby');
   assert.equal(panel().supply,'Standby');
   await advance({throttle:1},36);
   assert.equal(actor().speed,0);
   await click('Traction');
   assert.equal(panel().supply,'Traction');
   const equipment=()=>panel().equipment;
   s=await shot('right-rack','eye',-.86,-.69);
   const handset=layout.indexOf('Intercom');
   const resting=s.pointer_ui.tram_panel[handset];
   assert(resting && !panel().intercom.lifted);
   await click('Intercom');
   await advance({},10);
   assert(panel().intercom.lifted && panel().intercom.travel>0 && panel().intercom.travel<1);
   s=await shot('receiver-up','eye',-.86,-.69);
   const raised=s.pointer_ui.tram_panel[handset];
   assert.equal(panel().intercom.travel,1);
   assert(raised && Math.hypot(raised[0]-resting[0],raised[1]-resting[1])>47);
   await click('Intercom');
   await advance({},21);
   assert(!panel().intercom.lifted && panel().intercom.travel===0);
   if(deskOnly)await lens('receiver',-.62,-.69,2.4);
   await click('ClimatePower');
   assert(!equipment().enabled);
   await click('ClimatePower');
   assert(equipment().enabled && equipment().mode==='Auto');
   await click('ClimateUp');
   assert.equal(equipment().trim,1);
   await click('ClimateDown');
   assert.equal(equipment().trim,0);
   await click('ClimateMode');
   assert.equal(equipment().mode,'Air');
   await click('ClimateFan');
   await click('ClimateFresh');
   await click('ClimateVents');
   assert.equal(equipment().fan,1);
   assert.equal(equipment().vents,1);
   assert(equipment().recirculate);
   if(deskOnly)await lens('climate',-.91,-.52,2.4);
   await click('ClimatePower');
   await click('ClimatePower');
   assert.equal(equipment().mode,'Auto');
   assert.equal(equipment().fan,0);
   assert.equal(equipment().vents,0);
   assert(!equipment().recirculate);
   await click('SalonLamps');
   await click('SalonAuto');
   assert(equipment().backup_lamps && !equipment().salon_auto);
   await click('SalonLamps');
   await click('SalonAuto');
   assert(!equipment().backup_lamps && equipment().salon_auto);
   await click('OisReset');
   assert(equipment().reboot>0);
   if(deskOnly)await capture('ois-restart');
   await click('CollectorDown');
   await advance({throttle:1},150);
   assert(!equipment().collector_up);
   assert.equal(equipment().collector,0);
   assert.equal(meters().line_v,0);
   assert.equal(meters().line_a,0);
   assert(!meters().charging && meters().battery_v>18);
   trace('battery-only',meters());
   assert.equal(actor().speed,0);
   assert.equal(equipment().reboot,0);
   if(deskOnly){
     await capture('collector-dropped','third');
     await capture('disconnected-wire');
   }
   await click('CollectorUp');
   await advance({throttle:1},55);
   assert(equipment().collector>0 && equipment().collector<1);
   assert.equal(actor().speed,0);
   await advance({},96);
   assert.equal(equipment().collector,1);
   trace('wire-restored',checkPower());
   assert.equal(actor().speed,0);
   if(deskOnly)await capture('collector-on-wire','third');
   s=await shot('systems-on','eye',.58,-.16);
   await click('HeatGlass');
   await click('HeatMirrors');
   await click('HeatFoot');
   assert(panel().heaters.every(n=>n>0));
   if(wetNight)assert(mirror().water>firstWater*.95);
   await click('FootUp');
   assert.equal(panel().footrest,3);
   s=await shot('footwell','eye',0,-.8);
   const sand=panel().sand.remaining;
   await click('SandPedal');
   await advance({},12);
   assert(panel().sand.active && panel().sand.remaining<sand);
   const pedalRing=actor().ring??0;
   await click('BellPedal');
   assert.equal(actor().ring,pedalRing+1);
   s=await shot('heaters','eye',.72,-.19);
   await click('FootDown');
   assert.equal(panel().footrest,2);
   await capture('supply-restored');
   await click('Dipped');
   s=await shot('wiper-bank','eye',-.55,-.16);
   await click('Sander');
   assert(panel().sand.manual>1.);
   await advance({},12);
   assert(panel().sand.active);
   if(deskOnly)await capture('sanding');
   await click('PointThrow');
   assert.equal(panel().point,2);
   await click('PointCoast');
   assert.equal(panel().point,1);
   await advance({throttle:1},15);
   assert.equal(meters().line_a,0);
   assert(!meters().charging && meters().line_v>0);
   trace('currentless',meters());
   assert.equal(actor().speed,0);
   if(deskOnly){
     // The real pointer edge selects once. Keeping the relay depressed
     // must outlive a tap, then trip I without disabling the independent 0.
     s=await shot('point-keys','eye',-.55,-.16);
     const {index}=await press('PointThrow');
     await advance({},96);
     assert.equal(manual().t15.pressed,index+1);
     assert.equal(panel().point,2);
     assert(panel().point_held_s>1.5 && panel().point_cooldown_s===0);
     if(retain?.has('point-throw'))s=await shot('point-throw',null,0,0,1,1);
     await advance({},30);
     assert.equal(panel().point,0);
     assert(panel().point_cooldown_s>4.7);
     assert.equal(manual().t15.pressed,index+1);
     if(retain?.has('point-protected'))s=await shot('point-protected',null,0,0,1,1);
     await letGo();
     await advance({},10);
     await click('PointThrow');
     assert.equal(panel().point,0);
     await press('PointCoast');
     await advance({},90);
     assert.equal(panel().point,1);
     assert.equal(meters().line_a,0);
     assert(!meters().charging && meters().line_v>0);
     trace('point-protection',{secondsLeft:panel().point_cooldown_s,current:meters().line_a});
     await letGo();
     await advance({},210);
     assert.equal(panel().point_cooldown_s,0);
     assert.equal(panel().point,0);
     await click('PointThrow');
     assert.equal(panel().point,2);
     assert.equal(actor().speed,0);
   }
   await click('Single');
   assert.equal(panel().sweep.washes,1);
   assert.equal(panel().sweep.spray,0);
   if(wetNight)await capture('rain-sweep');
   await advance({},105);
   assert.equal(panel().sweep.washes,0);
   assert.equal(panel().sweep.phase,0);
   assert.equal(panel().point,0);
   s=await shot('parked','eye',0,0);
   await click('Dim');
   assert.equal(panel().lamp_level,-1);
   await click('Bright');
   assert.equal(panel().lamp_level,0);
   assert.equal(manual().t15.brightness,0);
   await click('Day');
   assert(!panel().night);
   await capture('day-display');
   await click('Day');
   await click('Brightness');
   assert.equal(manual().t15.brightness,1);
   await click('AutoBrightness');
   assert(panel().automatic);
   await click('Test');
   assert(panel().lamp_test>0);
   await capture('lamp-test');
   if(deskOnly){
     // Compare the brake strip, door pilots and three wiper points at
     // the exact viewing angle of the unlit switch bank in door-switches.
     await lens('lamp-test-wing',-.442,-.206,2.85,4);
     await lens('intercom-segments',-.62,-.69,2.4);
     assert(panel().lamp_test>0);
   }
   await click('Right');
   await click('Up');
   await click('East');
   assert.deepEqual(panel().mirrors,[[0,0],[1,1]]);
   await capture('right-mirror');
   await click('Down');
   await click('West');
   await click('Left');
   assert.deepEqual(panel().mirrors,[[0,0],[0,0]]);
   if(deskOnly){
     // One motor, no repeat on release, no movement on the unselected side.
     await advance({},12);
     assert.deepEqual(mirror().trim,[[0,0],[0,0]]);
     const {x,y}=await press('West');
     assert.deepEqual(panel().mirrors,[[-1,0],[0,0]]);
     await advance({},3);
     const mid=mirror().trim[0][0];
     assert(mid<0 && mid>-1,'mirror should travel through intermediate angles');
     await advance({},34);
     const stops=panel().mirrors[0][0];
     assert(stops<=-3 && stops>=-5,'held switch should keep trimming');
     await letGo();
     await advance({},14);
     assert.deepEqual(mirror().trim,[[stops,0],[0,0]]);
     trace('mirror-adjust',{x,y,mid,stops,time:s.progress.clock});
     await lens('trim-left',.976,.47,2.45);
     for(let j=stops;j<0;j++)await click('East');
     await advance({},40);
     assert.deepEqual(mirror().trim,[[0,0],[0,0]]);
   }
   for(const [name,speed] of Object.entries({Ten:10,Fifteen:15,Twenty:20,Thirty:30,Forty:40,Fifty:50})){
     await click(name);
     assert.equal(panel().limit,speed);
   }
   await click('Fifty');
   assert.equal(panel().limit,0);
   // Exterior mirror adjustments and the two CCTV monitors are independent.
   assert.equal(panel().camera_auto,4);
   if(deskOnly) {
     s=await shot('eight-channels','eye',-.11,.8,4);
     await capture('mirror-return');
   }
   await click('Plus');
   assert.equal(panel().camera_auto,1);
   if(deskOnly)await lens('auto-one',0,-.18,3);
   assert.equal(panel().limit,0);
   await click('Minus');
   assert.equal(panel().camera_lcd,1);
   if(deskOnly){
     // Hold an edge view while the front LCD is showing a door camera.
     // Both insets and the preview must be available on returning to the road.
     s=await shot('camera-and-mirrors','eye',0,0,2);
     assert.equal(s.pointer_ui.tram_mirrors?.length,2);
     await glance(1,'preview-');
     assert.equal(panel().camera_lcd,1);
     s=await shot('camera-lcd','eye',0,-.18);
     assert.equal(s.pointer_ui.tram_mirrors,null);
   }
   await click('CameraLeft');
   if(deskOnly){
     // The published photo has both monitors showing the nose. Reach
     // the same arrangement with the real channel keys, including wrap.
     for(let k=0;k<6;k++)await click('CameraRight');
     assert.deepEqual(panel().camera,[5,5]);
     s=await shot('front-pair','eye',-.11,.8,2);
     await capture('back-to-desk');
     for(let k=0;k<3;k++)await click('CameraRight');
   }else await click('CameraRight');
   await click('CameraLeft');
   assert.deepEqual(panel().camera,[6,8]);
   assert.equal(panel().camera_auto,0);
   assert.equal(panel().camera_lcd,0);
   assert.deepEqual(panel().mirrors,[[0,0],[0,0]]);
   if(deskOnly)await lens('manual-six-eight',0,-.18,3);
   if(deskOnly)s=await shot('saloon-pair','eye',-.11,.8);
   await capture('road-mirrors');
   for(let i=1;i<=3;i++){
     await click('Plus');
     assert.equal(panel().camera_auto,i);
   }
   await click('CameraRight');
   assert.deepEqual(panel().programmed[0],[4,6]);
   await click('Plus');
   assert.equal(panel().camera_auto,4);
   await click('Functions');
   assert.equal(panel().page,1);
   await click('PageDown');
   assert.equal(panel().page,2);
   await click('PageUp');
   if(deskOnly)await lens('functions',0,-.18,3);
   await click('Enter');
   assert.equal(panel().page,5);
   if(deskOnly)await lens('sand-level',0,-.18,3);
   await click('Functions');
   await click('PageDown');
   await click('Enter');
   assert.equal(panel().camera_lcd,1);
   await click('PageUp');
   assert.equal(panel().camera_lcd,8);
   if(deskOnly) {
     const original=panel().camera_auto;
     for(const level of [2,1,0,0]){
       await click('Minus');
       assert.equal(panel().monitor_level,level);
       assert.equal(panel().camera_auto,original);
       assert.equal(panel().camera_lcd,8);
       if(level===1)s=await shot('dim-monitors','eye',-.11,.8,4);
     }
     s=await shot('monitors-off','eye',-.11,.8);
     await lens('monitor-controls',0,-.17,3);
     // Even with the header dark the central preview follows the selected
     // articulated car and the in-car load is still present.
     await click('PageUp');
     assert.equal(panel().camera_lcd,7);
     checkLoad();
     await lens('middle-saloon',0,-.17,3);
     await click('PageUp');
     assert.equal(panel().camera_lcd,6);
     await lens('first-saloon',0,-.17,3);
     await click('PageDown');
     await click('PageDown');
     assert.equal(panel().camera_lcd,8);
     // A change of viewing direction has no effect on the F menu.
     for(const level of [1,2,3,4,4]){
       await click('Plus');
       assert.equal(panel().monitor_level,level);
     }
     s=await shot('bright-monitors','eye',-.11,.8,4);
     await click('Minus');
     assert.equal(panel().monitor_level,3);
     assert.equal(panel().camera_auto,original);
     assert.equal(panel().camera_lcd,8);
     assert.equal(panel().limit,0);
   }
   await click('Functions');
   assert.equal(panel().camera_lcd,0);
   assert.equal(panel().page,2);
   await click('PageDown');
   await click('Enter');
   assert.equal(panel().page,7);
   if(deskOnly){
     await lens('drive-groups',0,-.18,3);
     // The same bottom keys have a different role on the pair diagram.
     const limit=panel().limit;
     await click('Forty');
     await click('Minus');
     assert.equal(panel().drives.isolated,0);
     assert.equal(panel().limit,limit);
     assert.equal(panel().camera_lcd,0);
     await click('Standby');
     await click('PageUp');
     assert.equal(panel().drives.selected,7);
     await click('PageDown');
     for(let i=0;i<3;i++){
       if(i)await click('PageDown');
       await click('Forty');
       assert.equal(panel().drives.isolated,(2<<i)-1);
     }
     await lens('drive-isolated',0,-.18,3);
     assert(!panel().drives.hp);
     await click('Minus');
     assert(panel().drives.hp);
     await lens('drive-hp',0,-.18,3);
     await click('Enter');
     await click('Traction');
     await lens('hp-gauges',0,-.18,3);
     await click('Standby');
     await click('Functions');
     await click('PageDown');
     await click('PageDown');
     await click('Enter');
     for(let i=2;i>=0;i--){
       await click('Forty');
       if(i)await click('PageUp');
     }
     assert.deepEqual(panel().drives,{isolated:0,selected:0,hp:false});
     await click('Traction');
     assert.equal(panel().page,7);
   }
   await click('PageDown');
   await click('Enter');
   assert.equal(panel().page,8);
   if(deskOnly)await lens('salon',0,-.18,3);
   await click('Enter');
   assert.equal(panel().page,0);
   await click('Trip');
   assert.equal(panel().page,9);
   if(deskOnly){
     await lens('daily',0,-.18,3);
     await click('Trip');
     assert.equal(panel().page,10);
     assert(Number.isFinite(equipment().outside_c));
     await lens('outside',0,-.18,3);
     await click('Trip');
     assert.equal(panel().page,11);
     const clock=()=>panel().alarm;
     const before=clock().clock_min;
     assert.equal(clock().draft,(before+5)%1440);
     await click('PageUp');
     assert.equal(clock().draft,(before+6)%1440);
     const delay=s.progress.clock%60>53?2:1;
     for(let k=6;k>delay;k--)await click('PageDown');
     const target=(before+delay)%1440;
     assert.equal(clock().draft,target);
     await lens('alarm-set',0,-.18,3);
     await click('Enter');
     assert.equal(panel().page,0);
     assert.equal(clock().target,target);
     await lens('alarm-armed',0,-.18,3);
     for(let k=0;k<37&&clock().ringing_s===0;k++)await advance({},120);
     assert(clock().ringing_s>0,'alarm failed to ring at the selected minute');
     assert.equal(clock().clock_min,target);
     assert.equal(clock().target,null);
     trace('alarm',{target,outside:equipment().outside_c,time:s.progress.clock});
     await lens('alarm',0,-.18,3);
     await click('Reset');
     assert.equal(clock().ringing_s,0);
     await click('Trip');
   }
   await click('Enter');
   assert.equal(panel().trip_m,0);
   assert.equal(panel().page,0);
   for(const [name,value] of [['LightsOff','Off'],['Position','Position'],['Dipped','Dipped']]){
     await click(name);
     assert.equal(panel().exterior,value);
   }
   await click('Fog');
   await click('Hazard');
   await click('ShadeDown');
   await click('ShadeDown');
   await advance({},42);
   assert.equal(panel().shade,.5);
   s=await shot('wing','eye',-.47,-.19);
   await click('Beam');
   await click('TurnLeft');
   assert.equal(panel().turn,-1);
   if(deskOnly)await lens('stalk-left',-.505,-.26,3);
   await click('TurnRight');
   assert.equal(panel().turn,1);
   if(deskOnly)await lens('stalk-right',-.505,-.26,3);
   await click('TurnRight');
   assert.equal(panel().turn,0);
   for(const [name,mode] of [['Intermittent',1],['Slow',2],['Fast',3]]){
     await click(name);
     assert.equal(panel().sweep.mode,mode);
     if(deskOnly){
       assert.equal(panel().lamp_test,0);
       await lens('wiper-mode-'+mode,-.598,-.247,3,4);
       assert.equal(panel().sweep.mode,mode);
     }
   }
   await click('Wash');
   assert.equal(panel().sweep.washes,3);
   assert(panel().sweep.spray>0);
   assert(panel().fog && panel().hazards && panel().high_beam);
   await click('RailOne');
   assert.equal(panel().rail_stage,1);
   await click('RailTwo');
   assert.equal(panel().rail_stage,2);
   await click('RailAnnounce');
   assert(panel().announcement>0);
   if(deskOnly)await lens('grab-announcement',-.404,-.26,3,5);
   await advance({},13);
   const fromGrab=panel().announcement;
   await click('Announce');
   assert(panel().announcement>fromGrab);
   await capture('sweep');
   await click('WiperOff');
   await click('Beam');
   await click('ShadeUp');
   await click('ShadeUp');
   await click('Hazard');
   await click('Fog');
   await advance({},30);
   assert.equal(panel().rail_stage,0);
   assert.equal(panel().shade,0);
   s=await shot('controller','eye',.58,-.33);
   for(const [i,name] of ['CabHalf','CabFull','CabReading','CabOff'].entries()){
     await click(name);
     assert.equal(panel().cabin,(i+1)%4);
     if(name==='CabFull')s=await shot('light','eye',.47,-.28);
     if(deskOnly && name==='CabFull')s=await shot('header-lights','eye',-.11,.8,4);
   }
   const old=actor().ring??0;
   await click('Bell');
   assert.equal(actor().ring,old+1);
   if(deskOnly)await lens('bell-plunger',.72,-.36,2.59,5);
   await click('Rescue');
   assert(manual().t15.rescue_latched);
   assert.equal(actor().ring,old+2);
   if(deskOnly)await lens('rescue-latched',1.,-.246,2.6);
   await click('Rescue');
   assert(!manual().t15.rescue_latched);
   assert(panel().rescue_cutout);
   await advance({throttle:1},40);
   assert.equal(actor().speed,0);
   if(deskOnly)await capture('rescue-cutout');
   await click('Standby');
   assert(!panel().rescue_cutout);
   await click('Traction');
   assert.equal(panel().supply,'Traction');
   s=await shot('terminal','eye',-.83,-.23);
   await click('ApexMenu');
   assert.equal(panel().terminal,1);
   if(deskOnly)await lens('upcoming-stops',-.79,-.14,3);
   await click('ApexStop');
   assert.equal(panel().terminal,0);
   await click('ApexDispatch');
   assert.equal(panel().terminal,2);
   await advance({},6);
   if(deskOnly)await lens('dispatch',-.79,-.14,3);
   const radio=()=>panel().radio;
   for(const channel of ['Traffic','Vehicle','Operations']){
     await click('Apex'+channel);
     assert.equal(radio().channel,channel);
     assert(!radio().connected);
     if(channel==='Vehicle'&&deskOnly)await lens('calling',-.79,-.14,3);
     await advance({},98);
     assert(radio().connected);
     if(channel==='Vehicle'){
       if(deskOnly)await lens('connected',-.79,-.14,3);
       await click('Distress');
       assert.equal(radio().channel,'Priority');
       assert(radio().connected&&!manual().t15.emergency_latched);
       if(deskOnly)await lens('priority-call',-.79,-.14,3);
     }
     await click('ApexDispatch');
     assert.equal(radio().channel,'Idle');
     assert.equal(panel().terminal,2);
     await advance({},6);
   }
   await click('ApexDispatch');
   assert.equal(panel().terminal,0);
   await advance({},6);
   await click('ApexDestination');
   assert.equal(panel().terminal,3);
   await click('ApexDestination');
   assert.equal(panel().terminal,0);
   await click('ApexAnnounce');
   assert(panel().announcement>0);
   if(deskOnly)await lens('announcement',-.79,-.14,3);
   await click('Emergency');
   await advance({throttle:1},30);
   assert.equal(actor().speed,0);
   assert(manual().t15.emergency_latched);
   await capture('emergency');
   if(deskOnly)await lens('emergency-latched',-.79,-.14,3);
   await click('Reset');
   assert(manual().t15.emergency_latched);
   await click('Emergency');
   assert(!manual().t15.emergency_latched);
   await capture('ready');
   if(deskOnly)await lens('heated-platform-mirror',-1.18,.393,2.45);
   mirrorCheck();
 }
 // In the missed-call drill the same train drives past the second
 // platform without releasing its doors, then hands back at call three.
 const drill=!!working?.miss;
 const end=deskOnly?0:drill?2:stops.length-1;
 for(const [i,[station,name]] of stops.entries()){
   if(i>end)break;
   if(drill&&i===1){
     platforms.push({});
     continue;
   }
   if(i>0){
     let waiting=null,still=0,bridge=false,previous=[],box=null;
     const queued=[];
     const checkProgress=legWatch(s.progress.clock,nose());
     for(let k=0;;k++){
       const a=actor(),distance=gap(station);
       if(distance<=8&&a.speed===0)break;
       assert(distance>=-9,'missed '+name);
       const {grade,handle,acceleration,effort,ema,load}=manual().t15;
       assert(ema && ema.limit>0 && ema.ceiling<=ema.limit,'EMA route supervision');
       const front=nose();
       profile?.observe(s,front);
       if(portals.length && front>=portals[0][1]){
         const [label,at,view]=portals.shift();
         assert(front-at<24,'passed camera position '+label);
         s=await shot(label,view??null,0,0,1,1);
         observeIncident();
         if(view)await call({op:'view',view:'eye'});
         continue; // recompute live gaps and controller after the capture
       }
       const lead=s.trams.runtime.physics?.frozen?.find(v=>v.id===a.id)?.parts?.[2];
       const drivers=liveDrivers(s.traffic,s.motion);
       const sight=scan(front,a.speed,drivers,grade,manual().t15.wet,load.mass_kg,previous,!!working,lead,
         working?{clock:s.progress.clock,last:box,actors:s.trams.runtime.actors}:null);
       box=sight.box;
       previous=sight.cars;
       const rail=rails?.(front,a,s.trams.runtime.actors,grade,manual().t15.wet,load.mass_kg);
       const separate=working?.clearance?.(front,Math.max(32,a.speed*4))??false;
       const sample={name,distance,speed:a.speed,front,separate,grade,handle,acceleration,effort,ema,load,power:checkPower(),time:s.progress.clock,
         cars:sight.cars,box:box??undefined,roadLimit:sight.limit,emergency:sight.emergency,beside:alongside(a.parts,s.traffic),parts:a.parts,
         rail_z:lead?.matrix?.[3]?.[1],otherDeck:sight.otherDeck.length?sight.otherDeck:undefined,
         rail,nearby:nearbyTrams(a),waiting:a.wait_for,heat:s.police.heat,overspeed:run().overspeed_s};
       if(!working || k%6===0 || distance<10 || waiting!==a.wait_for || sight.emergency || rail?.emergency || sight.otherDeck.length)trace('drive',sample);
       // Between the two riverbanks on the Újezd – Národní divadlo leg.
       // Count distance to the platform, independent of queues and braking.
       if((working ? name==='Národní divadlo'&&stops[i-1][1]==='Újezd' : i===4) && !bridge && distance<=333){
         bridge=true;
         await capture('bridge');
       }
       if(k%100===0||waiting!==a.wait_for)console.log(name,Math.round(distance),a.speed.toFixed(1),a.wait_for);
       waiting=a.wait_for;
       const released=still>=25 && a.speed!==0;
       still=a.speed===0?still+1:0;
       if(working && (still>=25 || released)){
         // Keep the first blocker even if another car replaces it.
         for(const c of sight.cars){
           if(c.conflicting && !queued.some(q=>q.id===c.id && q.gen===c.gen))
             queued.push({id:c.id,gen:c.gen});
         }
         const objects=s.progress.clock-lastQueueObjects>=5
           ?queueObjects(s.physics,drivers,queued):undefined;
         if(objects)lastQueueObjects=s.progress.clock;
         if(still===25 || released || still%15===0 || objects){
           const runtime=s.trams.runtime;
           trace('queue',{time:s.progress.clock,front,name,released,
             drivers:queueDrivers(runtime,drivers,queued,s.crowd?.state?.poses??[]),objects,
             clearance:runtime.rail_clearance?.request,
             obstruction:runtime.obstruction??undefined,assistance:runtime.trip?.assistance,
             probes:stationaryProbes(s,working.network,a.parts[1],id)});
         }
         if(released)queued.length=0;
       }
       if(still===25)await capture('waiting-'+i);
       // Explicit drill only. Use the actual desk and wait for the real
       // radio connection. The no-progress deadline remains in force.
       if(working?.reportObstruction && !requested && a.speed===0 &&
          s.trams.runtime.obstruction?.stage==='available' && panel().radio.channel==='Idle'){
         requested=true;
         trace('report',{time:s.progress.clock,obstruction:s.trams.runtime.obstruction});
         s=await shot('dispatch-offer','eye',-.83,-.23);
         if(panel().terminal!==2)await click('ApexDispatch');
         await advance({},6);
         await click('ApexTraffic');
         assert.equal(panel().radio.channel,'Traffic');
         await advance({},135);
         assert(panel().radio.connected);
         s=await shot('dispatch-call',null);
         await capture('dispatch-response');
         const r=s.trams.runtime;
         trace('dispatch',{time:s.progress.clock,obstruction:r.obstruction,assistance:r.trip.assistance});
         holds?.add(sample,s.progress.clock);
         continue;
       }
       const stalled=checkProgress(s.progress.clock,front,a.speed);
       if(stalled){
         trace('blocked',{...sample,reason:stalled,traffic_holds:holds?.summary()});
         await capture('blocked-'+i);
         throw Error(stalled+' before '+name+' '+JSON.stringify(sample));
       }
       const {throttle,ticks,handbrake=false}=driverStep({front,distance,speed:a.speed,handle,
         grade,mass:load.mass_kg,limits,separate,road:Math.min(sight.limit,rail?.limit??Infinity),waiting,
         bookedIn:diagram?(60*diagram[i].minute-s.progress.clock%86400+129600)%86400-43200:null,
         wet:manual().t15.wet,ceiling:working?ema.ceiling:Infinity,emergency:sight.emergency||rail?.emergency});
       await advance({throttle,handbrake},ticks,!!working);
       holds?.add(sample,s.progress.clock);
     }
   }
   assert.equal(actor().speed,0);
   assert(Math.abs(gap(station))<=9,'stop position '+name);
   profile?.observe(s,nose());
   console.log('Arrived',id,name,gap(station));
   await capture('stop-'+i);
   const demand=i===1&&!routeOnly;
   if(demand)await click('Automatic');
   await click(demand?'Release':'Open');
   for(let j=0;j<80&&!manual().locked;j++)await advance({},15);
   if(!manual().locked)await capture('no-release-'+i);
   assert(manual().locked);
   // A selected stop can exercise the actual mirror inset while the doors
   // open. Reuse 38 ticks of the ordinary 75-tick observation window.
   if(working&&retain?.has('glance-stop-'+i+'-platform')){
     s=await shot('doors-stop-'+i,'eye',0,0,1,22);
     observeIncident();
     await glance(1,'stop-'+i+'-');
     observeIncident();
     assert(manual().locked&&actor().speed===0&&run().strokes.some(t=>t>0),'platform glance during exchange at '+name);
     await advance({},15);
   }else await advance({},75);
   if(i===0&&!routeOnly){
     await click('Open');
     assert.equal(run().warning,0);
     await drag('tip');
     await advance({throttle:1},20);
     assert(run().warning>0);
     await click('Open');
     assert.equal(run().warning,0);
     assert(manual().locked);
   }
   if(i===0){
     const prefix=working?'origin':name==='Újezd'?'ujezd':'andel';
     await capture(prefix+'-exterior','third');
     await capture(prefix+'-overhead','overhead');
     await capture(prefix+'-open');
   }
   if(routeOnly){
     await advance({},240);
     if(working)await glassAtStop(i);
     // Keep the platform available until the departure warning. Use
     // live seconds including traffic delays, never jump the clock.
     const hold=working&&i===stops.length-1 ? 0 : toDeparture()-3.8;
     if(hold>0){
       trace('hold',{name,seconds:hold,time:s.progress.clock});
       for(let ticks=Math.ceil(hold*60);ticks>0;ticks-=240){
         await advance({},Math.min(ticks,240));
         assert(manual().locked && actor().speed===0);
       }
     }
     await capture('boarding-'+i);
     assert(manual().locked);
   }
   if(demand){
     assert(run().automatic && run().demand);
     assert(run().strokes.some(t=>t>0));
     trace('requests',{mask:run().released,time:s.progress.clock});
     await capture('automatic-demand');
   }else{
     await click('Close');
     await advance(routeOnly?{}:{throttle:1},60);
     assert.equal(actor().speed,0);
     assert(run().warning>0);
     if(i===0)await capture('warning');
   }
   await awaitClosure(180);
   if(demand)await click('Automatic');
   if(manual().locked)await capture('interlock-'+i);
   assert(!manual().locked,'door lock '+JSON.stringify(run()));
   if(drill&&i===0){
     const {on,off}=s.trams.runtime.passengers;
     await click('Open');
     for(let j=0;j<80&&!manual().locked;j++)await advance({},15);
     assert(manual().locked);
     await advance({},240);
     await click('Close');
     await awaitClosure(180);
     assert(!manual().locked);
     assert.equal(s.trams.runtime.passengers.on,on);
     assert.equal(s.trams.runtime.passengers.off,off);
     trace('reopened',{name,on,off,served:run().served});
   }
   const skipped=Number(drill&&i>1);
   assert.equal(run().served,i+1-skipped);
   assert.equal(run().missed,skipped);
   const timing=run().timing;
   assert.equal(timing.call,actor().halt);
   assert.equal(timing.departure_minute,diagram?diagram[i].minute:(booked+[0,1,2,3,6,8][i])%1440,'booked departure at '+name);
   if(working){
     const t=s.trams.runtime.trip;
     assert.equal(actor().halt,working.first+i);
     assert.equal(t.halt,working.first+i);
     assert(t.calls[i].served&&Number.isInteger(t.calls[i].arrival_s));
     assert.equal(t.served,i+1-skipped);
     assert.equal(t.missed,skipped);
     if(i===stops.length-1)assert.equal(t.phase,'ready');
   }
   assert.equal(Number.isInteger(timing.last_delta_s),i>0&&!skipped,'departure sample at '+name);
   if(routeOnly){
     if(!working || i<stops.length-1)assert(toDeparture()<=0,'premature closure at '+name);
     if(i>0&&!skipped)assert(timing.last_delta_s>=0,'early pull-away from '+stops[i-1][1]);
   }
   aboard+=s.trams.runtime.passengers.on-s.trams.runtime.passengers.off;
   const {trip_m,mileage_m}=panel();
   assert(mileage_m>=trip_m && trip_m>=0);
   if(i>0)assert(trip_m>100);
   if(working){
     const {on,off}=s.trams.runtime.passengers;
     const {destinations,queued_on}=s.trams.runtime.passengers;
     assert.equal(destinations,aboard,'future alightings after '+name);
     assert(queued_on>=0 && queued_on<=on,'platform count at '+name);
     const q=s.stop_waiting;
     assert(q.ready && q.tram_catalog>0,'waiting platform catalogue at '+name);
     const berthed=q.queues.map(row=>row.vehicle?.Tram).filter(id=>id!=null);
     assert.equal(new Set(berthed).size,berthed.length,'one platform queue per tram at '+name);
     platforms.push({gap:gap(station),aboard,on,off,rain:s.progress.weather.conditions.rain,
       stop_s:s.trams.runtime.passengers.timer,queued_on,queues:q.queues.length,network_tram_boardings:q.boarded[1]});
   }
   // Keep the accepted rendering tier, actual traffic and physics load
   // at each exchange even when the multi-megabyte capture is discarded.
   const scene=s.physics?.scene, view=s.settings?.graphics?.view;
   const street={choice:view?.choice,tier:view?.auto_tier,render:view?.render_size,
     detailed:s.cycles?.view?.detailed_people,crowd:s.cycles?.view?.extra_people,
     // Counts from simulation owners, distinct from the LOD counts above.
     active:s.traffic?.state?.active,people:s.crowd?.state?.active,
     road:s.traffic?.poses?.length,cycles:s.traffic?.cycle_poses?.length,
     parked:s.parking?.live?.pool_active,buses:s.buses?.runtime?.actors?.length,
     fleet:s.trams?.runtime?.actors_total??s.trams?.runtime?.actors?.length,ambulances:s.medical?.runtime?.rigs?.length,
     refuse:s.refuse?.runtime?.rounds?.length,signals:s.traffic_signals?.ready,
     headless:s.headless===true,frames:s.frames,tick:scene?.steps,
     chunks:scene?.chunks,detached:scene?.detached,sleeping:scene?.sleeping,
     suspended_posts:scene?.suspended_posts,required_missing:s.streaming?.required_missing,
     tree_search:s.physics?.trunks?.selection_required_new_bodies_work_peak};
   if(working)platforms[i].street=street;
   trace('service',{street,name,platform:stops[i][2],halt:actor().halt,gap:gap(station),time:s.progress.clock,duty:run(),load:checkLoad(),power:checkPower(),trip_m,mileage_m,
     arrival_s:working?s.trams.runtime.trip.calls[i].arrival_s:undefined,
     trackWalks:working&&profile.stats.route?{...profile.stats.route.trackWalks}:undefined,
     people:s.trams.runtime.passengers,heat:s.police.heat,takeovers:s.trams.runtime.takeovers});
   if(i===0&&!routeOnly){
     const {on,off}=s.trams.runtime.passengers;
     await click('First');
     assert.equal(run().released,1);
     await advance({},60);
     assert(manual().locked);
     // The first three seconds are a minimum. Both the red button
     // and the tipped lever have to keep the warning live beyond it.
     const close=await press('Close');
     assert(run().warning>0 && manual().t15.pressed===close.index+1);
     await advance({},207);
     assert(run().close_held && run().warning>0 && run().strokes[0]>.7);
     assert(manual().locked && manual().t15.feedback_left>=.099);
     trace('warn-held',{source:'red',time:s.progress.clock,warning:run().warning});
     await letGo();
     await advance({},3);
     assert(!run().close_held && run().warning===0 && run().closing>0);
     await click('Release');
     assert(run().demand && run().released===1 && run().closing===0);
     assert.equal(run().strokes.filter(t=>t>0).length,1,'restore only unproved door');
     await advance({throttle:1},24);
     assert(manual().locked && actor().speed===0 && run().strokes[0]>.7);
     await click('Close');
     await awaitClosure(90);
     assert(!manual().locked);
     await click('First');
     await advance({},24);
     await drag('tip-hold');
     await awaitClosure(90);
     assert(!manual().locked);
     assert.equal(run().served,1);
     assert.equal(s.trams.runtime.passengers.on,on);
     assert.equal(s.trams.runtime.passengers.off,off);
     await click('Automatic');
     assert(run().automatic);
     // The duplicate release is on the outside of the right-hand
     // grab. Neither a tap nor two partial holds can add up to a request.
     s=await shot('right-grab','eye',-.42,-.33);
     await click('RailRelease');
     assert(!manual().locked && !run().demand);
     const rail=await press('RailRelease');
     await advance({},29);
     assert(!manual().locked && !run().demand);
     assert.equal(manual().t15.pressed,rail.index+1);
     await letGo();
     await press('RailRelease');
     await advance({},24);
     assert(!manual().locked && !run().demand);
     await call({op:'pointer',kind:'move',x:20,y:20});
     await advance({},10);
     assert(!s.pointer_ui.pressed && !manual().locked && !run().demand);
     await call({op:'pointer',kind:'release'});
     await press('RailRelease');
     await advance({},29);
     assert(!manual().locked && !run().demand);
     await advance({},1);
     assert(run().demand && manual().locked,'continuous half second on grab');
     assert(manual().t15.feedback_left>=.099);
     trace('grab-demand',{time:s.progress.clock,ticks:30,selected:run().released});
     await letGo();
     await awaitClosure(90);
     assert(!manual().locked);
     await click('Release');
     assert(run().demand);
     await advance({},45);
     assert.equal(run().released,0);
     assert(run().strokes.every(t=>t===0));
     await awaitClosure(90);
     assert(!manual().locked);
     await click('Automatic');
     assert(!run().automatic);
     await click('Release');
     assert(run().demand && manual().locked && run().released===0);
     if(deskOnly)await lens('unused-release',0,-.18,3);
     await click('Close');
     assert(!manual().locked && !run().demand && !run().warning);
     assert.equal(run().served,1);
     assert.equal(s.trams.runtime.passengers.on,on);
     assert.equal(s.trams.runtime.passengers.off,off);
     checkLoad();
     if(deskOnly){
       await click('Release');
       assert(manual().locked && run().demand && run().released===0);
       const halt=actor().halt;
       const stationBefore=actor().station;
       await drag('cruise');
       assert(!manual().locked && !run().demand,'request power with an unused release');
       assert(actor().station>stationBefore+.5);
       assert.equal(actor().halt,halt,'alignment changed stop');
       assert.equal(run().served,1);
       assert(run().exchanged);
       break;
     }
   }
 }
 if(working&&!deskOnly){
   if(panel().sweep.mode)await click('WiperOff');
   if(clicked.has('WiperOff'))await advance({},110);
   const required=wetNight?['HeatGlass','HeatMirrors','Dipped','Slow','Open','Close','WiperOff']:['Open','Close'];
   assert(required.every(key=>clicked.has(key)));
 }else if(routeOnly && wetNight){
   assert(s.progress.weather.conditions.rain>.9);
   mirrorCheck();
   assert(panel().sweep.swept && panel().sweep.mode===2);
   await click('WiperOff');
   await advance({},110);
   assert.deepEqual([...clicked],['HeatGlass','HeatMirrors','Dipped','Slow','Open','Close','WiperOff']);
 }else if(routeOnly)assert.deepEqual([...clicked],['Open','Close']);
 else assert.deepEqual([...layout].filter(k=>!clicked.has(k)),[]);
 assert.equal(panel().sweep.phase,0);
 assert.equal(panel().sweep.washes,0);
 if(!deskOnly){
   const {drawn_kwh,returned_kwh}=checkPower();
   assert(drawn_kwh>0 && returned_kwh>0,'complete drive must include regeneration');
   trace('energy',{drawn_kwh,returned_kwh});
   if(working){
     const m=s.trams.runtime.trip.meters;
     assert(Math.abs(m.drawn_kwh-drawn_kwh)<.001 && Math.abs(m.returned_kwh-returned_kwh)<.001);
   }
 }
 if(working){
   // A desk check includes the real 5 km/h handle detent. Count its
   // short alignment before handing back on the very same platform.
   if(deskOnly)profile.observe(s,nose());
   trace('track',profile.stats);
   assert(Math.abs(profile.stats.metres-(stops[end][0]-stops[0][0]))<=9);
   if(!drill&&!deskOnly)assert.equal(checkLoad().aboard,0,'clear the saloon before returning the car');
 }
 const overspeed=run().overspeed_s;
 await capture('finished');
 s=await call({op:'tram',key:'interact'});
 for(let i=0;s.trams.runtime.active&&i<30;i++)await advance({},6);
 assert(!s.trams.runtime.active);
 const returned=s.trams.runtime.actors.filter(a=>a.id===id);
 assert.equal(returned.length,1);
 assert(!returned[0].rider);
 assert.equal(s.trams.runtime.takeovers,0);
 if(!working)await capture('handover');
 trace('handed-back',{id,controls:clicked.size,incidents,overspeed,time:s.progress.clock,traffic_holds:holds?.summary()});
 assert.deepEqual(incidents,[],'reported incident during passenger service');
 assert.equal(overspeed,0,'speeding during passenger service');
 console.log('Pilot passed, handed back',id,'controls',clicked.size,'incidents',incidents);
 if(working)return {track:profile.stats,platforms};
}
