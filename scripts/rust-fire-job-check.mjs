// Source Fire call on the same genuinely stolen engine and existing runner.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {fire} from './rust-fire-check.mjs';
import {driveApproach} from './rust-taxi-route-check.mjs';
import {pursuit} from './rust-driving-controls.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function fireJob(s){
 fire(s);const p=s.taxi_mission,m=p?.runtime;
 assert(p?.requested&&p.available&&p.ready&&m&&!m.fault,'actual Fire mission owner unavailable');
 assert(Number.isFinite(m.progress.fire_done)&&m.progress.fire_done>=0,'actual scoped Fire counter unavailable');
 assert.equal(p.progress.fire_done,m.progress.fire_done);assert(m.fire_job.record_credit&&m.fire_job.record_bytes===1024,'actual Fire target record credit absent');return m;
}
function targetCar(s,mark){
 const car=mark==='Foreground'?s.player_vehicle.parked?.car:s.player_vehicle.loose_cabins?.find(v=>same(v.id,mark?.City))?.car;
 assert(car&&Number.isFinite(car.damage)&&Number.isFinite(car.x)&&Number.isFinite(car.y),'actual full-ID marked Fire car disappeared');return car;
}
function hoseHit(s,target){
 const c=s.game.car,cs=Math.cos(c.h),sn=Math.sin(c.h),dx=target.x-c.x,dy=target.y-c.y,radius=2+target.interaction_geometry.length/2;
 const along=dx*cs+dy*sn,side=Math.abs(-dx*sn+dy*cs);
 return{hit:along>=0&&along<=17+radius&&side<=radius,along,side,radius};
}
export async function observeFireJob(c,validator){
 const{call,step,shot,mark,profile}=c;let s=await call({op:'status'}),m=fireJob(s);const id=structuredClone(s.player_vehicle.id);
 assert(id&&s.game.driving&&!s.game.boarding.play&&s.game.car.class==='fire','genuine occupied fire engine required');assert.equal(m.progress.fire_done,0,'use actual first Fire call progress');
 const baseline={money:s.progress.money,progress:structuredClone(m.progress),standing:structuredClone(s.taxi_mission.progress)};
 async function command(action){s=await call({op:'mission',action});assert(s.mission_consumed,'ordinary mission '+action+' refused');m=fireJob(s);}
 if(m.state==='offer'&&m.id!=='fire')await command('another');
 if(m.state==='idle')await command('job');
 assert.equal(m.id,'fire');assert.equal(m.state,'offer');const plan=structuredClone(m.plan),me=m.me;
 assert.equal(plan.pay,400);assert.equal(plan.bonus,300);assert.equal(plan.pickup_limit,Math.floor(40+Math.hypot(plan.from.x-me[0],plan.from.y-me[1])*1.3/6+.5));
 mark('fire-call-source-offer',s);await shot('fire-call-offer','third');await command('job');assert(m.dialog.active&&m.current_line.who==='foreman');
 await shot('fire-call-foreman','third');await command('next');await command('next');s=await step({handbrake:true},1);m=fireJob(s);assert(m.state==='on'&&m.step===1);const run=m.run;
 let target=null,arrived=null,ratio=null,completed=null;
 function boundary(before,after){const a=fireJob(before),b=fireJob(after);assert(same(after.player_vehicle.id,id)&&after.game.driving,'Fire call changed actual engine ownership');
  if(!a.fire_job.mark&&b.fire_job.mark){target=structuredClone(b.fire_job.mark);arrived=structuredClone(after);assert.equal(b.left,null);assert(Number.isFinite(a.left));ratio=Math.max(0,(a.left-1/60)/plan.pickup_limit);const car=targetCar(after,target);assert(car.damage>=95&&!car.burnt);mark('fire-call-actual-car-ignited',after);}
  if(b.progress.fire_done===1&&completed===null){assert.equal(a.run,run);completed=structuredClone(after);}
 }
 async function advance(input={},count=1){let current=await call({op:'status'});for(let n=0;n<count;n++){const before=current;current=await step(input,1);boundary(before,current);}s=current;return current;}
 const driver={...c,step:advance,mission:fireJob,recordRoute:()=>{}};
 const approach=await driveApproach(driver,{goal:[plan.from.x,plan.from.y],stage:1,stopDistance:100,maxEndpointGap:90,arrivalRange:110,cruise:8,turnSpeed:3,batchLimit:1,label:'fire-call',completed:q=>!!fireJob(q).fire_job.mark||fireJob(q).progress.fire_done===1});
 s=await call({op:'status'});assert(target&&arrived,'Source call was a false alarm; no real target is fabricated for this scenario');
 const car=targetCar(s,target),near=await driveApproach(driver,{goal:[car.x,car.y],stage:1,stopDistance:12,maxEndpointGap:10,arrivalRange:17,cruise:5,turnSpeed:2,batchLimit:1,label:'fire-call-hose'});
 s=await call({op:'status'});const alignStart=[s.game.car.x,s.game.car.y];let align=0,probes=0;
 while(!hoseHit(s,targetCar(s,target)).hit){
  assert(align++<300&&Math.hypot(s.game.car.x-alignStart[0],s.game.car.y-alignStart[1])<12,'bounded ordinary cannon alignment left its current approach');
  assert(fireJob(s).state==='on'&&fireJob(s).run===run,'Source fire call ended before ordinary hose alignment');
  if(align%30===1){const v=s.game.car,h=v.h,len=v.interaction_geometry.length/2,width=v.interaction_geometry.width/2;for(const x of[-len,len])for(const y of[-width,width]){const p=await call({op:'surface',x:v.x+Math.cos(h)*x-Math.sin(h)*y,y:v.y+Math.sin(h)*x+Math.cos(h)*y,level:s.game.car_support.level??0});probes++;assert(p.ready&&p.cell===0&&p.water===false&&Number.isFinite(p.height),'real cannon alignment body support unavailable');}}
  const t=targetCar(s,target),point=[s.game.car.x,s.game.car.y],input=pursuit(s,1,point,[point,[t.x,t.y]],{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,radius:s.game.car.physical_spec.radius,cruise:1.5,turnSpeed:1.2,arrival:7});
  assert(!input.reached,'actual cannon target remained outside its hit strip at the ordinary arrival');await advance(input.input,1);
 }
 await advance({handbrake:true},30);assert(hoseHit(s,targetCar(s,target)).hit,'actual stopping changed cannon alignment');await shot('fire-call-real-burning-target','third');
 const tank=s.fire.cannon.tank,blazeKey=target==='Foreground'?'Original':target;let spraying=0;
 for(;spraying<900&&completed===null;spraying++){
  const before=s;s=await call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons:1<<5,triggers:[0,0],count:1});boundary(before,s);
  assert(same(s.player_vehicle.id,id)&&s.game.driving);
  if(completed===null){const t=targetCar(s,target);assert(!t.burnt&&fireJob(s).state==='on'&&fireJob(s).left===null);assert(s.fire.fires.blazes.some(b=>JSON.stringify(b.key)===JSON.stringify(blazeKey)),'same Source blaze disappeared before douse completion');}
 }
 const beforeRelease=s;s=await call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons:0,triggers:[0,0],count:1});boundary(beforeRelease,s);
 assert(completed&&ratio!==null&&spraying>0&&s.fire.cannon.tank<tank,'ordinary F did not extinguish the real job car');
 assert(targetCar(completed,target).damage<90&&!targetCar(completed,target).burnt);m=fireJob(completed);const paid=Math.floor(400+300*ratio+.5);
 assert.equal(m.progress.fire_done,1);assert.equal(m.progress.earned,baseline.progress.earned+paid);assert.equal(completed.progress.money,baseline.money+paid);assert.equal(m.progress.done,baseline.progress.done);assert.equal(m.progress.failed,baseline.progress.failed);
 for(const field of['taxis','couriers','pubs'])assert.equal(completed.taxi_mission.progress[field],baseline.standing[field]);
 mark('fire-call-complete-once',completed);await shot('fire-call-complete','overhead');
 const saved=s.save.completed;await call({op:'save',slot:'hand:2'});const until=Date.now()+15000;do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>saved)break;await new Promise(r=>setTimeout(r,25));}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>saved);
 const source=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:hand:2').toString('hex')+'.json'))));assert(source.car.type==='fire'&&source.jobs.done.fire===1&&source.jobs.earned===baseline.progress.earned+paid);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);assert(!s.game.driving&&s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty));
 await c.saved('hand:1');await c.menuReload('fire-call-source-menu');s=await call({op:'status'});assert.equal(fireJob(s).progress.fire_done,1);
 return{engine:id,target,plan,approach,near,ordinary_alignment:{steps:align,probes},spraying_steps:spraying,arrival_bonus_ratio:ratio,paid,expectedCounter:1,ordinary_controls_only:true,device_visual_review_required:true};
}
