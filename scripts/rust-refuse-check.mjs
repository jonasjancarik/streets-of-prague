// Root-owned practical observer: actual Source sends/jobs and ordinary E/controls only.
import assert from 'node:assert/strict';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {heavyProfile,heavyEye} from './rust-heavy-road-check.mjs';
import {validateOwnedCarR2} from './rust-rapier-r2-van-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const distance=(p,q)=>Math.hypot(p[0]-q[0],p[1]-q[1]);
export function refuse(s){
 const r=s.refuse;assert(r?.requested&&r.initialized&&r.assets_ready&&!r.loading&&!r.error&&!r.gpu_error,'complete Source Refuse owner/pictures unavailable');
 assert.equal(r.runtime.scope,'actual_source_refuse_shared_primary_union');assert.deepEqual(r.runtime.draw_capacities,[16,32]);
 assert(s.physics?.compiled&&s.physics.r2_requested&&!s.physics.error&&s.physics.aggregate_owner_record_reservation_bytes<=s.physics.owner_record_reservation_bytes);
 assert.equal(new Set(r.runtime.rounds.flatMap(r=>r.crew.filter(p=>p.id).map(p=>JSON.stringify(p.id)))).size,r.runtime.rounds.flatMap(r=>r.crew.filter(p=>p.id)).length,'crew full IDs must remain unique');return r.runtime;
}
const round=(s,id)=>refuse(s).rounds.find(r=>same(r.car,id));
const active=s=>refuse(s).rounds.filter(r=>!['Taken','Gone'].includes(r.phase));
export async function observeRefuse({call,step,mark,shot,recordWalkRoute,guard=()=>{}}, {maxSteps=18000}={}){
 let s=await call({op:'status'}),steps=0,queries=0,collection=null;const start=Date.now(),routes=[];
 const check=()=>{refuse(s);guard(s);assert(steps<maxSteps&&Date.now()-start<180000,'bounded ordinary collection encounter exhausted');};
 async function advance(input,count){check();s=await step(input,count);steps+=count;const r=refuse(s);if(!collection&&r.bins.some(b=>b.lift>0)){collection={clock:s.progress.clock,bins:r.bins.map(b=>({...b})),rounds:r.rounds.map(r=>({car:r.car,phase:r.phase,crew:r.crew.map(p=>({id:p.id,logical:p.logical,job:p.job,bin:p.bin}))}))};mark('actual-house-bin-tip',s);}return s;}
 while(!active(s).length)await advance(s.game.driving?{handbrake:true}:{},6);
 let selected=active(s).sort((a,b)=>distance(a.point,[s.game.car.x,s.game.car.y])-distance(b.point,[s.game.car.x,s.game.car.y]))[0],id=selected.car;
 // Reach the current real cart neighborhood by the installed DriveWay and
 // existing Physical control helper; no route, body or service is injected.
 if(s.game.driving){let way,segment=1,lastGoal=null;
  while((selected=round(s,id))&&!['Taken','Gone'].includes(selected.phase)&&distance([s.game.car.x,s.game.car.y],selected.point)>28){
   check();if(!way||s.navigation.revision!==way.revision||distance(lastGoal,selected.point)>15){assert(queries++<64,'actual cart directions query bound');lastGoal=selected.point.slice();const clock=s.progress.clock;s=await call({op:'drive_route',x:lastGoal[0],y:lastGoal[1]});assert.equal(s.progress.clock,clock);
    if(['missing','unready'].includes(s.drive_route?.state)){await advance({handbrake:true},6);way=null;continue;}way=usableWay(s,lastGoal,12);routes.push({revision:way.revision,goal:lastGoal,length:way.length});segment=1;}
   if(segment>=way.points.length)break;const control=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:6,turnSpeed:2,arrival:2});if(control.reached){segment++;continue;}await advance(control.input,3);
  }
  for(let n=0;n<240&&(n<24||Math.hypot(s.game.car.vx,s.game.car.vy)>.1);n+=3)await advance({handbrake:true},3);
  s=await call({op:'interact'});for(let n=0;s.game.boarding.play;n++) {assert(n<360,'ordinary Original exit failed');await advance({},1);}assert(!s.game.driving);
 }
 let approached=false;const walks=[];
 for(let attempt=0;attempt<4&&!approached;attempt++){
  let current=round(s,id);
  while(!current||current.phase!=='Work'||distance([s.game.walker.x,s.game.walker.y],current.point)>60){
   await advance({},6);const candidates=active(s).filter(r=>r.phase==='Work').sort((a,b)=>distance(a.point,[s.game.walker.x,s.game.walker.y])-distance(b.point,[s.game.walker.x,s.game.walker.y]));if(candidates.length)id=candidates[0].car;current=round(s,id);
  }
  const anchor=current.point.slice(),h=current.heading,d=heavyProfile('garbage').doors[0],along=(d.front+d.back)/2,side=heavyProfile('garbage').width/2+.6;
  const goal=[anchor[0]+Math.cos(h)*along-Math.sin(h)*side,anchor[1]+Math.sin(h)*along+Math.cos(h)*side];
  const walked=await walkSourceRoute({call,step:advance,mark,recordWalkRoute},{goal,label:'actual-refuse-driver-door',endpointGap:2,arrived:q=>distance([q.game.walker.x,q.game.walker.y],goal)<.6,guard:q=>{refuse(q);guard(q);},interrupted:q=>{const r=round(q,id);return !r?'retired':r.phase!=='Work'||distance(r.point,anchor)>1?'departed':null;}});walks.push(walked);s=await call({op:'status'});approached=!walked.interrupted;
 }
 assert(approached&&collection,'ordinary approach and actual Source house/bin collection are required');
 const before=round(s,id);assert.equal(before.crew.length,2);const crew=before.crew.map(p=>({id:p.id,logical:p.logical}));
 for(const view of ['third','eye','overhead']){s=await call({op:'view',view});await shot(`refuse-working-${view}`,s);}
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id)&&s.game.boarding.play?.driver,'ordinary E must take the same real occupied Garbage');assert.equal(round(s,id).phase,'Taken');mark('refuse-E-same-body',s);
 s=await call({op:'interact'});assert(!s.game.driving&&!s.game.boarding.play,'ordinary E cancels the real walking GetIn');mark('refuse-E-cancel-loose-same-body',s);
 s=await call({op:'interact'});for(let n=0;s.game.boarding.play;n++){assert(n<900,'ordinary same-body reentry failed');await advance({},1);}assert(s.game.driving&&same(s.player_vehicle.id,id));validateOwnedCarR2(s,'garbage');
 s=await call({op:'view',view:'eye'});assert.deepEqual(s.cockpit.local_eye,heavyEye('garbage'));assert.equal(s.cockpit.refusal,null);await shot('refuse-owned-real-cab',s);
 const at=[s.game.car.x,s.game.car.y];for(let n=0;n<360&&distance(at,[s.game.car.x,s.game.car.y])<2;n++)await advance({throttle:.4},1);assert(distance(at,[s.game.car.x,s.game.car.y])>=2,'same actual Garbage must drive');
 for(let n=0;n<240&&(n<24||Math.hypot(s.game.car.vx,s.game.car.vy)>.1);n++)await advance({handbrake:true},1);
 s=await call({op:'interact'});for(let n=0;s.game.boarding.play;n++){assert(n<360,'actual Garbage exit failed');await advance({},1);}assert(!s.game.driving&&!s.player_vehicle.controlled);
 for(let n=0;n<420;n+=6)await advance({},6);assert(!round(s,id)||round(s,id).phase==='Gone','taken stopped cart must abandon its real crew after Source six seconds');
 mark('refuse-return-and-actual-crew-leave',s);
 return{ordinary_source_send:true,actual_collection:collection,car:id,crew,source_driver:s.refuse.last_driver,steps,route_queries:queries,routes,walks,source_take_cancel_return:true,unchanged_heavy_restore_evidence_reused:true,visual_review_required:true,performance_qualified:false};
}
