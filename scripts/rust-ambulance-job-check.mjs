// Ordinary Source JOBS.ambulance over the existing medical/Praha runner.
// This accepts only a genuine owned ambulance checkpoint; it creates no injury.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {medical} from './rust-medical-check.mjs';
import {driveApproach} from './rust-taxi-route-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function patientJob(s){
 medical(s);const p=s.taxi_mission,m=p?.runtime;
 assert(p?.requested&&p.available&&p.ready&&m&&!m.fault,'actual mission owner unavailable');
 assert(Number.isFinite(m.progress.ambulance_done)&&m.progress.ambulance_done>=0,'actual Ambulance counter unavailable');
 assert.equal(p.progress.ambulance_done,m.progress.ambulance_done,'actual scoped Ambulance receipt not projected');
 return m;
}
export function sourcePatientTerms(me,plan){
 const d=Math.hypot(plan.to.x-plan.from.x,plan.to.y-plan.from.y),approach=Math.hypot(plan.from.x-me[0],plan.from.y-me[1]);
 const tens=v=>Math.floor(v/10+.5)*10,pay=tens(250+d*1.3/1000*120);
 assert.equal(plan.pay,pay);assert.equal(plan.bonus,tens(pay*.5));
 assert.equal(plan.pickup_limit,Math.floor(60+approach*1.3/7+.5));assert.equal(plan.dropoff_limit,Math.floor(40+d*1.3/7+.5));
 assert.equal(plan.dropoff_radius,30);
 return{pay,bonus:plan.bonus,pickup_limit:plan.pickup_limit,dropoff_limit:plan.dropoff_limit};
}
export async function observePatientRun(context,validator){
 const{call,step,shot,mark,profile}=context;let s=await call({op:'status'}),m=patientJob(s);
 const id=structuredClone(s.player_vehicle.id);assert(id&&s.game.driving&&!s.game.boarding.play&&s.game.car.class==='ambulance','genuine occupied ambulance checkpoint required');
 assert.equal(m.progress.ambulance_done,0,'use a genuine first Patient run checkpoint, not a patched counter');
 const baseline={money:s.progress.money,progress:structuredClone(m.progress),standing:structuredClone(s.taxi_mission.progress)};
 async function command(action){const q=await call({op:'mission',action});assert(q.mission_consumed,'ordinary mission '+action+' refused');s=q;return q;}
 for(let n=0;n<360&&m.state==='idle';n++){s=await step({handbrake:true},1);m=patientJob(s);}
 assert.equal(m.state,'offer');assert.equal(m.id,'ambulance');
 const plan=structuredClone(m.plan),terms=sourcePatientTerms(m.me,plan);
 assert(m.ambulance_hospitals.count===8&&m.ambulance_hospitals.reserved===4096,'actual ordered Praha hospital owner absent');
 const from=[plan.from.x,plan.from.y],to=[plan.to.x,plan.to.y];mark('ambulance-patient-run-source-offer',s);await shot('patient-run-offer','third');
 await command('job');m=patientJob(s);assert(m.dialog.active&&m.current_line.who==='paramedic-f');
 await shot('patient-run-paramedic-briefing','third');await command('next');await command('next');s=await step({handbrake:true},1);m=patientJob(s);
 assert.equal(m.state,'on');assert.equal(m.step,1);const run=m.run,ratios=[];let patient=null,completed=null;
 function boundary(a,b,count){
  const old=patientJob(a),now=patientJob(b);
  assert(same(b.player_vehicle.id,id)&&b.game.driving,'Patient run lost actual ambulance ownership');
  if(now.passenger.pickup_person){patient??=structuredClone(now.passenger.pickup_person);assert(same(now.passenger.pickup_person,patient));}
  if(!old.cargo&&now.cargo){assert.equal(count,1);assert(same(now.cargo.City,id),'patient cargo is a different actual car');assert(patient,'actual waiting patient was not observed');ratios.push(Math.max(0,(old.left-1/60)/plan.pickup_limit));mark('ambulance-patient-on-same-car',b);}
  if(now.progress.ambulance_done===1&&completed===null){assert.equal(count,1);assert.equal(old.run,run);assert(same(old.cargo.City,id));ratios.push(Math.max(0,(old.left-1/60)/plan.dropoff_limit));completed=structuredClone(b);}
 }
 // Keep the existing driver's batched readiness calls, observing each real
 // fixed credit so the Source bonus uses the actual completion boundary.
 const drive={...context,mission:patientJob,step:async(input,count)=>{
  let current=await call({op:'status'});
  let remaining=count;
  while(remaining>0){
   const state=patientJob(current),person=state.passenger.pickup_person;
   const actual=current.crowd.state.poses.find(p=>same(p.id,person));
   const target=state.cargo?to:actual?[actual.x,actual.y]:from;
   const n=Math.hypot(current.game.car.x-target[0],current.game.car.y-target[1])<64?1:remaining;
   const before=current;current=await step(input,n);boundary(before,current,n);remaining-=n;
  }
  return current;
 }};
 const spawn=await driveApproach(drive,{goal:from,stage:1,stopDistance:100,maxEndpointGap:90,arrivalRange:110,cruise:8,turnSpeed:3,batchLimit:6,label:'patient-spawn'});
 s=await call({op:'status'});m=patientJob(s);
 for(let n=0;n<600&&!m.passenger.pickup_person;n++){const old=s;s=await step({handbrake:true},1);boundary(old,s,1);m=patientJob(s);assert.equal(m.state,'on','Source pickup ended before actual patient');}
 assert(m.passenger.pickup_person,'actual patient constructor did not publish');patient=structuredClone(m.passenger.pickup_person);
 const p=s.crowd.state.poses.find(p=>same(p.id,patient));assert(p&&p.state!=='down','job passenger was fabricated as an injured service patient');
 const pickup=await driveApproach(drive,{goal:[p.x,p.y],stage:1,stopDistance:5,maxEndpointGap:3,arrivalRange:10,cruise:5,turnSpeed:2,batchLimit:6,label:'patient-pickup',completed:q=>!!patientJob(q).cargo});
 s=await call({op:'status'});m=patientJob(s);
 for(let n=0;n<600&&!m.cargo;n++){const old=s;s=await step({handbrake:true},1);boundary(old,s,1);m=patientJob(s);assert.equal(m.state,'on');}
 assert(same(m.cargo.City,id));assert(!s.crowd.state.poses.some(p=>same(p.id,patient)),'boarded patient was not retired exactly once');
 const delivery=await driveApproach(drive,{goal:to,stage:2,stopDistance:25,maxEndpointGap:24,arrivalRange:30,cruise:8,turnSpeed:3,batchLimit:6,label:'patient-hospital',completed:q=>patientJob(q).progress.ambulance_done===1});
 s=await call({op:'status'});
 for(let n=0;n<600&&completed===null;n++){const old=s;s=await step({handbrake:true},1);boundary(old,s,1);assert(patientJob(s).state==='on'||completed);}
 assert(completed&&ratios.length===2,'same-car Source hospital dropoff did not complete');m=patientJob(completed);
 const paid=Math.floor(plan.pay+plan.bonus*(ratios[0]+ratios[1])/2+.5);
 assert.equal(m.progress.earned,baseline.progress.earned+paid);assert.equal(completed.progress.money,baseline.money+paid);assert.equal(m.progress.ambulance_done,1);assert.equal(m.progress.done,baseline.progress.done);assert.equal(m.progress.failed,baseline.progress.failed);
 for(const field of['taxis','couriers','pubs'])assert.equal(completed.taxi_mission.progress[field],baseline.standing[field],'Patient run changed unrelated faction standing');
 assert.equal(m.cargo,null);assert(!m.passenger.reserved&&!completed.crowd.state.mission.reserved);assert(Math.hypot(completed.game.car.x-to[0],completed.game.car.y-to[1])<=30&&speed(completed)<=1.2);
 mark('ambulance-patient-run-complete',completed);await shot('patient-run-complete','overhead');
 // Source again=true offers this SAME family; it does not advance the no-needs turn.
 s=await call({op:'status'});for(let n=0;n<360&&patientJob(s).state==='idle';n++)s=await step({handbrake:true},1);
 assert.equal(patientJob(s).id,'ambulance');assert.equal(patientJob(s).state,'offer');assert.equal(patientJob(s).progress.ambulance_done,1);
 const beforeSave=s.save.completed;await call({op:'save',slot:'hand:2'});const until=Date.now()+15000;
 do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>beforeSave)break;await new Promise(r=>setTimeout(r,25));}while(Date.now()<until);
 assert(!s.save.busy&&s.save.completed>beforeSave,'actual owned Patient run save did not finish');
 const data=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:hand:2').toString('hex')+'.json'))));
 assert(data&&data.car?.type==='ambulance'&&data.jobs.done.ambulance===1&&data.jobs.earned===baseline.progress.earned+paid&&data.money===baseline.money+paid);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty),'same ambulance ordinary return failed');
 await context.saved('hand:1');await context.menuReload('patient-run-foot-menu');s=await call({op:'status'});assert.equal(patientJob(s).progress.ambulance_done,1);
 return{vehicle:id,patient,plan,terms,spawn,pickup,delivery,source_bonus_ratios:ratios,paid,expectedCounter:1,source_checkpoint_unchanged:true,ordinary_controls_only:true,device_visual_review_required:true};
}
