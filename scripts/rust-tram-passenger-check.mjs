// Ordinary Source tram service/ride observer. No actor, schedule or clock injection.
import assert from 'node:assert/strict';
import {sourceDetailPolicy,detailShots} from './rust-source-detail-reach.mjs';
import {manualTarget,observeTramDriving} from './rust-tram-driving-check.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
export const STOP=[-4364.306406795208,2322.3117727721074];
export const NEXT=[-4380.737711616551,2728.916337569068];
export function rigidTrams(s,id){
 if(!s.physics?.r2_requested)return;
 const r=s.trams.runtime,p=r.physics,scene=s.physics.r2;
 assert(s.physics.r2_ready&&scene?.active&&Number.isFinite(p?.clock),'actual sealed R2 tram frame must be ready');
 // Motion::prepare_tram_events reserves MAX_TRAMS times HOST_CAR_BODIES
 // plus the ordinary motion events, even for the single-line observer.
 assert.equal(s.motion?.tram_event_graph_bytes,(442*(1024+2)+4096)*112,'complete pre-RNG local/full-bank tram event credit');
 assert.equal(s.physics.aggregate_owner_record_reservation_bytes<=s.physics.owner_record_reservation_bytes,true);
 const rows=(scene.proxies??[]).filter(row=>row.key.Tram),bodies=scene.tram_readbacks??[],frozen=p.frozen.flatMap(t=>t.parts);
 assert.equal(rows.length,frozen.length);assert.equal(bodies.length,frozen.length);assert.equal(frozen.length%3,0);
 for(const row of frozen){const key=row.key.Tram;assert(key&&key.epoch===r.epoch&&Number.isSafeInteger(key.id)&&key.part>=0&&key.part<3);
  const actual=bodies.find(b=>b.key.epoch===key.epoch&&b.key.id===key.id&&b.key.part===key.part);assert(actual,'every selected logical part must retain its same-epoch actual body');
  assert(actual.matrix.flat().every((value,i)=>Number.isFinite(value)&&Math.abs(value-row.matrix.flat()[i])<1e-6),'actual collision proxy must retain sealed Source pre-Traffic pose');
 }
 assert.equal(frozen.filter(row=>row.key.Tram.id===id).length,3,'occupied tram must own all three actual logical parts');
}
export function tram(s){const t=s.trams;assert(t?.requested&&t.ready&&t.runtime,'actual scheduled service unavailable');assert(['native_known_praha_line_14_ref_15','native_known_all_source_tram_services'].includes(t.profile));assert(!t.error&&!t.gpu_error&&!t.runtime.fault);assert.equal(t.runtime.epoch,s.pause_menu.scene_epoch);assert(t.runtime.actors.length>0&&t.runtime.actors.length<=(t.profile==='native_known_all_source_tram_services'?442:12));assert.equal(new Set(t.runtime.actors.map(a=>a.id)).size,t.runtime.actors.length);if(t.profile==='native_known_all_source_tram_services'){assert(t.runtime.lines.length>0&&t.runtime.lines.length<=64);assert(t.runtime.actors.every(a=>Number.isInteger(a.line)&&a.line>=0&&a.line<t.runtime.lines.length));}return t;}
export function passenger(s,id){const t=tram(s),r=t.runtime;assert(r.active&&r.vehicle===id);const a=r.actors.find(a=>a.id===id);assert(a?.rider&&a.parts.length===3&&a.parts.every(p=>[p.x,p.y,p.angle].every(Number.isFinite)));assert(!s.game.driving&&!s.game.boarding.play);assert(Math.hypot(s.game.walker.x-a.parts[1].x,s.game.walker.y-a.parts[1].y)<1e-6,'seat must use SAME actual middle rail part');rigidTrams(s,id);return a;}
export function boardingPoint(a,point){assert(a.parts.length===3&&a.parts.every(p=>[p.x,p.y,p.angle].every(Number.isFinite)));return a.parts.map((p,part)=>({part,goal:[p.x+Math.sin(p.angle)*2.5,p.y-Math.cos(p.angle)*2.5]})).sort((a,b)=>Math.hypot(a.goal[0]-point[0],a.goal[1]-point[1])-Math.hypot(b.goal[0]-point[0],b.goal[1]-point[1]))[0];}
export function doorInterrupted(s,id){const a=s.trams.runtime.actors.find(a=>a.id===id);return !a?'retired':a.dwell<=0?'departed':!a.pictured?'picture_preparing':null;}
// Landing is an event receipt; the returned Walker is after the whole ordinary
// batch. Bound its actual movement by that measured world-time interval and the
// real endpoint velocities, rather than compare two instants bit-for-bit.
export function landingTimeProof(before,s,landing){
 const dt=s.trams.time.world_time-before.trams.time.world_time;
 assert(dt>0&&dt<=36/60+1e-8,'bounded actual landing observation interval');
 const speed=Math.max(Math.hypot(before.game.walker.vx,before.game.walker.vy),Math.hypot(s.game.walker.vx,s.game.walker.vy));
 const drift=Math.hypot(s.game.walker.x-landing.point[0],s.game.walker.y-landing.point[1]);
 assert(drift<=speed*dt+1e-8,'post-alight displacement exceeds the actual neutral-step motion bound');
 return{world_dt:dt,real_frames:s.trams.time.real_frames-before.trams.time.real_frames,world_steps:s.trams.time.world_steps-before.trams.time.world_steps,endpoint_speed_bound:speed,post_landing_displacement:drift};
}
export function rideSample(s,goal){return goal?.point?.every(Number.isFinite)&&Math.hypot(s.game.walker.x-goal.point[0],s.game.walker.y-goal.point[1])<100?{input:{},count:1}:{input:{run:true},count:6};}
export async function observeTram({call,step,mark,shot,recover,recordWalkRoute,allServices=false,manualDriving=false,tramShift=false,shiftCardCheck=false,manualKind='t15',saveWhileDriving,relief,platform}){
 assert(manualKind==='t15'||(manualKind==='t3'&&manualDriving&&allServices&&(tramShift||shiftCardCheck)),'T3 selection requires the full-service shift observer');
 const point=platform?.point??STOP;
 const atPlatform=r=>r.board?.name===(platform?.name??'Újezd')&&r.board.platform===(platform?.letter??'B');
 const target=(runtime,actor)=>manualTarget(runtime,actor,manualKind)&&(!relief||runtime.lines[actor.line].ref==='9')&&(!platform||Math.abs(actor.station+15.55-platform.station)<10);
 shot=detailShots(shot,'trams',57,68);
 let s=await call({op:'status'});tram(s);sourceDetailPolicy(s,'trams',57,68);if(allServices){assert.equal(s.trams.profile,'native_known_all_source_tram_services');assert.equal(s.trams.runtime.lines.length,37);assert.equal(s.trams.runtime.population_capacity,442);assert.equal(s.trams.runtime.constructor_draws,37+2*s.trams.runtime.constructor_population);}const initial={clock:s.progress.clock,money:s.progress.money,original:s.police.body_presence.original};assert(!s.game.driving&&(relief||initial.original));
 let bypasses=0;
 const onObstruction=relief?async({advance,call})=>{
   if(++bypasses>4)return false;
   await call({op:'orbit',yaw:bypasses%2?1.5:-1.5,pitch:0});
   await advance({throttle:1,run:true},18);
   return true;
 }:undefined;
 await walkSourceRoute({call,step,mark,recordWalkRoute,onObstruction},{goal:point,label:'tram-platform',endpointGap:10,pace:'run',arrived:s=>Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<10,guard:s=>{tram(s);assert(!s.trams.runtime.active);}});
 s=await call({op:'status'});let ticks=0;const waiting=[],encounters=new Map(),doorAttempts=[];
 // Multi-route passenger acceptance is reused by the manual scenario. Its
 // setup needs one genuine supported arrival, not a second timetable demo.
 const encountered=()=>manualDriving||encounters.size>=2;
 // R36 actual all-service manual target is still19 Source seconds away after
 // the old7200 fixed input steps. Allow180 commanded seconds, retaining the
 // actual Source timetable/boardability and every per-step readiness guard.
 while(s.trams.boardable===null||(allServices&&(!encountered()||(manualDriving?!target(s.trams.runtime,s.trams.runtime.actors.find(a=>a.id===s.trams.boardable)):s.trams.runtime.lines[s.trams.runtime.actors.find(a=>a.id===s.trams.boardable)?.line]?.ref==='15')))){assert(ticks<(platform?54000:relief?27000:10800),'genuine scheduled tram did not become boardable');const r=tram(s).runtime;
   if(allServices&&atPlatform(r))for(const q of r.board.rows.filter(q=>q.mine&&q.here)){const a=r.actors.find(a=>a.id===q.tram);if(a?.pictured&&a.dwell>0){const line=r.lines[a.line];encounters.set(line.ref,{id:a.id,route:a.line,reference:line.ref,from:line.from,to:line.to,kind:a.kind,clock:s.progress.clock});}}
   if(allServices&&encountered()&&s.trams.boardable!==null&&(manualDriving?target(r,r.actors.find(a=>a.id===s.trams.boardable)):r.lines[r.actors.find(a=>a.id===s.trams.boardable).line].ref!=='15'))break;
   const row=atPlatform(r)&&(!allServices||encountered())?r.board.rows.find(q=>q.mine&&q.here&&(!allServices||(manualDriving?target(r,r.actors.find(a=>a.id===q.tram)):r.lines[q.route].ref!=='15'))):null;
   const a=row&&r.actors.find(a=>a.id===row.tram);
   if(a?.pictured&&a.dwell>0){
     assert(doorAttempts.length<6,'bounded genuine arrival attempts exhausted');
     const spot=boardingPoint(a,[s.game.walker.x,s.game.walker.y]),attempt={id:a.id,route:a.line,kind:a.kind,start_clock:s.progress.clock,dwell:a.dwell,from:[s.game.walker.x,s.game.walker.y],...spot};doorAttempts.push(attempt);
     const walked=await walkSourceRoute({call,step,mark,recordWalkRoute},{onObstruction,goal:spot.goal,label:'tram-door',endpointGap:3,pace:'run',arrived:s=>s.trams.boardable!==null,interrupted:s=>doorInterrupted(s,a.id),guard:s=>{tram(s);assert(!s.trams.runtime.active);}});ticks+=walked.steps;
     s=await step({},1);ticks++;Object.assign(attempt,{outcome:walked.interrupted??'source_boardable',end_clock:s.progress.clock,at:[s.game.walker.x,s.game.walker.y],boardable:s.trams.boardable,actual_dwell:s.trams.runtime.actors.find(v=>v.id===a.id)?.dwell??null});
     mark('actual-tram-door-attempt',{...s,tram_wait:{attempt}});
     if(walked.interrupted&&Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])>=10){const back=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:point,label:'tram-platform-return',endpointGap:10,pace:'run',arrived:s=>Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<10,guard:s=>{tram(s);assert(!s.trams.runtime.active);}});ticks+=back.steps;s=await call({op:'status'});}
   }else if(platform && relief && manualDriving && !r.actors.some(v=>
     manualTarget(r,v,manualKind) && r.lines[v.line].ref==='9' && Math.abs(v.station+15.55-platform.station)<85)){
     // No eligible train can reach the sign in two seconds. Still execute
     // every traffic, crowd and rail tick, with one full status per batch.
     s=await step({handbrake:true},120);
     ticks+=120;
     continue;
   }else{const batch=relief?54:6;s=await step({handbrake:true},batch);ticks+=batch;}
   if(allServices){s=await step({handbrake:true},6);ticks+=6;}
   if(waiting.length<64&&ticks%120===0)waiting.push({ticks,clock:s.progress.clock,board:s.trams.runtime.board,time:s.trams.time});
 }
 if(manualDriving){const a=s.trams.runtime.actors.find(a=>a.id===s.trams.boardable);assert(target(s.trams.runtime,a));const line=s.trams.runtime.lines[a.line];encounters.set(line.ref,{id:a.id,route:a.line,reference:line.ref,from:line.from,to:line.to,kind:a.kind,clock:s.progress.clock});}
 if(allServices){assert(encounters.size>=(manualDriving?1:2));mark(manualDriving?'actual-manual-service-encounter':'actual-second-service-encounters',{...s,tram_wait:{encounters:[...encounters.values()]}});s=await shot('tram-second-service-platform','eye');}
 const id=s.trams.boardable,actor=s.trams.runtime.actors.find(a=>a.id===id);assert(actor&&actor.pictured&&actor.dwell>0);mark('actual-scheduled-tram-pinned',{...s,tram_wait:{ticks,waiting,doorAttempts,id,kind:actor.kind}});
 const before=s.progress.money;s=await call({op:'tram',key:'interact'});assert(tram(s).runtime.active,'new boarding requires genuine inspector/person capacity');s=await step({},1);passenger(s,id);
 if(relief)return relief({call,step,mark,shot,id,before,initial});
 s=await call({op:'tram',key:'ticket'});assert.equal(s.progress.money,before-46);assert.equal(s.trams.runtime.pid,null);assert(s.trams.runtime.active);await shot('tram-boarded-third','third');await shot('tram-seated-eye','eye');
 if(manualDriving){s=await recover(s);return observeTramDriving({call,step,mark,shot,id,before,initial,saveWhileDriving,tramShift,shiftCardCheck,manualKind});}
 s=await call({op:'tram',key:'next'});const destination=s.trams.runtime.destination,selectedGoal=s.trams.runtime.destination_at;assert(Number.isInteger(destination));const picked=s.trams.runtime.actors.find(a=>a.id===id);assert(destination!==picked.halt,'ordinary next must skip the boarding platform');
 s=await recover(s);let rideTicks=0,worldStart=s.trams.time.world_steps,realStart=s.trams.time.real_frames;const ride=[];let beforeLanding=null,landingObservation=null;
 while(s.trams.runtime.active){assert(rideTicks<7200,'real scheduled ride did not reach selected next stop');const a=passenger(s,id);assert.equal(s.trams.runtime.destination,destination);assert(s.progress.money===before-46);assert(!s.police.active);const sample=rideSample(s,selectedGoal);beforeLanding=s;s=await step(sample.input,sample.count);rideTicks+=sample.count;if(ride.length<64&&rideTicks%120===0)ride.push({ticks:rideTicks,clock:s.progress.clock,station:a.station,speed:a.speed,halt:a.halt,time:s.trams.time,hold:s.trams.hold});}
 assert(s.trams.time.world_steps-worldStart>s.trams.time.real_frames-realStart,'ordinary Shift must advance all genuine fixed world substeps');assert(!s.game.driving&&!s.game.boarding.play&&s.ground_ready&&!s.blocked);assert.equal(s.trams.runtime.alightings,1);assert.equal(s.trams.runtime.boardings,1);assert.equal(s.progress.money,before-46);assert(s.trams.runtime.actors.some(a=>a.id===id&&!a.rider));if(allServices){const l=s.trams.runtime.last_landing;assert(l&&l.tram===id&&l.route===actor.line&&l.halt===destination);assert(beforeLanding);landingObservation=landingTimeProof(beforeLanding,s,l);assert(selectedGoal?.point.every(Number.isFinite));assert(Math.hypot(l.exit[0]-l.point[0],l.exit[1]-l.point[1])<=60+1e-8,'actual nearestWalkable landing exceeded Source radius');}else assert(Math.hypot(s.game.walker.x-NEXT[0],s.game.walker.y-NEXT[1])<45,'alight must use the actual next platform district');
 mark('real-tram-supported-arrival',{...s,tram_ride:{id,kind:actor.kind,destination,rideTicks,ride,waiting,landing_observation:landingObservation??null}});await shot('tram-arrival-eye','eye');await shot('tram-arrival-top','overhead');return{completed:true,id,kind:actor.kind,destination,door_attempts:doorAttempts,landing_observation:landingObservation??null,waiting_real_ticks:ticks,ride_real_ticks:rideTicks,expected_money:before-46,initial,arrival:[s.game.walker.x,s.game.walker.y],encounters:[...encounters.values()],all_services_owner:allServices,second_service_qualified:allServices,all_lines_individually_qualified:false,audio_output_qualified:false};
}
export async function selfTest(){const s={pause_menu:{scene_epoch:3},game:{driving:false,boarding:{play:null},walker:{x:1,y:2}},trams:{requested:true,ready:true,profile:'native_known_praha_line_14_ref_15',error:null,gpu_error:null,runtime:{epoch:3,fault:null,active:true,vehicle:17,actors:[{id:17,rider:true,parts:[{x:0,y:0,angle:0},{x:1,y:2,angle:0},{x:3,y:4,angle:0}]}]}}};assert.equal(passenger(s,17).id,17);assert.throws(()=>passenger(s,18));const foreign=structuredClone(s);foreign.trams.runtime.epoch++;assert.throws(()=>tram(foreign));const all=structuredClone(s);all.trams.profile='native_known_all_source_tram_services';all.trams.runtime.lines=[{ref:'15'},{ref:'20'}];all.trams.runtime.actors[0].line=1;assert.equal(passenger(all,17).line,1);all.trams.runtime.actors[0].line=2;assert.throws(()=>tram(all));
 const routes={lines:[{ref:'15'}]},classic={line:0,kind:'t3'},modern={line:0,kind:'t15'};
 assert(manualTarget(routes,modern)&&!manualTarget(routes,classic));
 assert(manualTarget(routes,classic,'t3')&&!manualTarget(routes,modern,'t3'));
 assert(!manualTarget(routes,{...classic,line:1},'t3')&&!manualTarget(routes,undefined,'t3'));
 // Actual failed738 receipt: rear goal21.8266m away; front logical part5.63287m.
 const actual={id:384,dwell:7.716666666666668,pictured:true,parts:[{angle:1.6852689240971972,x:-4361.284825485201,y:2296.03149614685},{angle:1.6852689240971899,x:-4362.47845325792,y:2306.413102609249},{angle:1.6852689240971899,x:-4363.672081030639,y:2316.794709071649}]};
 const near=boardingPoint(actual,[-4355.617048067446,2317.9101806588114]);assert.equal(near.part,2);assert(Math.hypot(near.goal[0]+4355.617048067446,near.goal[1]-2317.9101806588114)<5.633);const state={trams:{runtime:{actors:[actual]}}};assert.equal(doorInterrupted(state,384),null);actual.dwell=0;assert.equal(doorInterrupted(state,384),'departed');actual.dwell=1;actual.pictured=false;assert.equal(doorInterrupted(state,384),'picture_preparing');state.trams.runtime.actors=[];assert.equal(doorInterrupted(state,384),'retired');
 const marks=[],calls=[],foot={game:{driving:false,boarding:{play:null},paused:false,walker:{x:1,y:2,h:0,flight:null}},progress:{clock:43200}};
 const ended=await walkSourceRoute({call:async c=>{calls.push(c.op);assert(['status','view'].includes(c.op));return foot;},step:async()=>{throw Error('departed tram must not continue steering');},mark:l=>marks.push(l),recordWalkRoute:()=>{throw Error('departed tram must not query a stale goal');}},{goal:[3,4],label:'departed-tram',arrived:()=>false,interrupted:()=>'departed',guard:()=>{}});
 const point=[-4376.4709530963255,2713.195678237697],after={game:{walker:{x:-4376.4709644784825,y:2713.1958205680453,vx:-0.0003104224602588932,vy:0.0038817367685228914}},trams:{time:{world_time:10.1,world_steps:606,real_frames:106}}},before={game:{walker:{vx:0,vy:0}},trams:{time:{world_time:10,world_steps:600,real_frames:100}}};
 const proof=landingTimeProof(before,after,{point});assert(proof.post_landing_displacement>0.00014&&proof.post_landing_displacement<0.00015);
 const wrong=structuredClone(after);wrong.game.walker.x+=0.01;assert.throws(()=>landingTimeProof(before,wrong,{point}));
 assert.deepEqual(rideSample(after,{point}),{input:{},count:1});assert.deepEqual(rideSample(after,{point:[0,0]}),{input:{run:true},count:6});
 assert.equal(ended.interrupted,'departed');assert.equal(ended.steps,0);assert.deepEqual(calls,['status','view']);assert(!marks.some(l=>l.endsWith('ordinary-foot-arrival')));
}
