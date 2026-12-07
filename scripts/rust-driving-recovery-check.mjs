import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {retreatTarget,recoverDriving,rememberDrivePose} from './rust-driving-recovery.mjs';
import {sourceWorldStart,SOURCE_WORLD_START,tileOf} from './rust-browser-source-world-check.mjs';
{
 const ordinary=['--source-world','--traffic'];
 assert.equal(sourceWorldStart(ordinary,'ujezd'),SOURCE_WORLD_START);
 for(const extra of ['--start=14.40455,50.08105','--bus','--metro','--owned=sedan','--owned-van'])assert.equal(sourceWorldStart([...ordinary,extra],'ujezd'),undefined);
 assert.equal(sourceWorldStart(ordinary,'praha'),undefined);
 assert.equal(sourceWorldStart(['--source-world'],'ujezd'),undefined);
}
const fixture=()=>({fixed_steps:10,game:{driving:true,paused:false,car:{x:0,y:0,h:0,vx:0,vy:0}},streaming:{physics:{r2:{readback:{motion:{wheel_contact:[true,true,true,true]}},nearby_four_wheel:[]}},traffic:{actors:[],crowd:{poses:[]}}}});
const okay=()=>true,notWaiting=()=>false;
const setup=fn=>assert.throws(fn,e=>e.classification==='observer-setup');
{
 const s=fixture(),trail=[];for(let i=0;i<100;i++){s.game.car.x=i*.3;rememberDrivePose(trail,s);}assert.equal(trail.length,64);const n=trail.length;rememberDrivePose(trail,s);assert.equal(trail.length,n);
}
{
 const s=fixture();s.streaming.traffic.actors=[{id:30,x:2,y:0,class:'suv'}];
 assert.deepEqual(retreatTarget(s,[[-4,0]],okay),[-4,0],'front contact permits backing away');
 assert.deepEqual(retreatTarget(s,[[-5,0],[-3.1,0]],okay),[-3.1,0],'short bounded reverse chooses the nearest actually traversed eligible pose');
 setup(()=>retreatTarget(s,[],okay));setup(()=>retreatTarget(s,[[-4,0]],()=>false));
 s.streaming.physics.r2.nearby_four_wheel=[{id:31,class:'hatch',readback:{model:[[],[],[],[-3,0,0]]}}];
 setup(()=>retreatTarget(s,[[-4,0]],okay));s.streaming.physics.r2.nearby_four_wheel=[];
 s.streaming.traffic.crowd.poses=[{id:1,x:-3,y:0}];setup(()=>retreatTarget(s,[[-4,0]],okay));
 s.streaming.traffic.crowd.poses=[];s.streaming.physics.r2.readback.motion.wheel_contact[0]=false;setup(()=>retreatTarget(s,[[-4,0]],okay));
}
{
 const s=fixture(),inputs=[],before=structuredClone(s.streaming),initial=structuredClone(s.game.car);let audits=0;
 const result=await recoverDriving({state:s,trail:[[-4,0]],playable:okay,waiting:notWaiting,geometry:{wheelbase:2.42,radius:5.28},audit:()=>audits++,step:async input=>{
  inputs.push(input);s.fixed_steps+=10;if(input.brake)s.game.car.vx=0;else{assert(input.throttle<0);s.game.car.x-=.4;s.game.car.vx=-1;}return s;
 }});
 assert.equal(result.receipt.outcome,'retreated');assert.deepEqual(result.receipt.phases,['brake','reverse','settle']);assert(result.receipt.moved>=3);assert(audits===inputs.length&&s.fixed_steps-10<=480);
 assert.deepEqual(s.streaming,before,'helper does not alter actors or physics');assert.equal(initial.x,0);assert(inputs[0].brake&&inputs.at(-1).brake);
}
{
 const s=fixture();let calls=0;
 await assert.rejects(recoverDriving({state:s,trail:[[-4,0]],playable:okay,waiting:notWaiting,geometry:{wheelbase:2.42,radius:5.28},audit:()=>{},step:async()=>{calls++;s.fixed_steps+=10;return s;}}),e=>{assert.equal(e.classification,'observer-recovery-blocked');assert.deepEqual(e.recovery.target,[-4,0]);assert.equal(e.recovery.reverse_calls,30);assert.equal(e.recovery.moved,0);assert.equal(e.recovery.remaining,4);assert(e.recovery.last_input.throttle<0);return true;});assert(calls<=40,'no blind timeout or repeated long jam');
}
{
 const s=fixture();let reverse=0;
 const result=await recoverDriving({state:s,trail:[[-4,0]],playable:okay,waiting:notWaiting,geometry:{wheelbase:2.42,radius:5.28},audit:()=>{},step:async input=>{
  s.fixed_steps+=10;if(input.brake)s.game.car.vx=0;else{reverse++;s.game.car.x-=.112;s.game.car.vx=-.672;}return s;
 }});
 assert.equal(reverse,30,'arrival uses the last permitted actual result, not an extra call');assert.equal(result.receipt.outcome,'retreated');assert(result.receipt.moved>3.3);assert(s.fixed_steps-10<=480);
}
{
 const s=fixture();const result=await recoverDriving({state:s,trail:[[-4,0]],playable:okay,waiting:t=>!!t.sourceWait,geometry:{wheelbase:2.42,radius:5.28},audit:()=>{},step:async()=>{s.fixed_steps+=10;s.sourceWait=true;return s;}});assert.equal(result.receipt.outcome,'source-wait');
}
{
 const s=fixture();let calls=0;
 await assert.rejects(recoverDriving({state:s,trail:[[-4,0]],playable:okay,waiting:notWaiting,withinBudget:()=>false,geometry:{wheelbase:2.42,radius:5.28},audit:()=>{},step:async()=>{calls++;return s;}}),e=>e.classification==='observer-recovery-blocked');assert.equal(calls,0,'outer deadline cannot be extended by recovery');
}
{
 const s=fixture(),inputs=[];
 await assert.rejects(recoverDriving({state:s,trail:[[-4,0]],playable:okay,waiting:notWaiting,geometry:{wheelbase:2.42,radius:5.28},audit:()=>{},step:async input=>{inputs.push(input);s.fixed_steps+=10;if(inputs.length===1)s.streaming.traffic.crowd.poses=[{id:2,x:-3,y:0}];return s;}}),e=>e.classification==='observer-setup');assert(inputs.at(-1).brake,'changed rear clearance first receives ordinary brake');
}
if(process.argv[2]){
 const frozen=JSON.parse(readFileSync(process.argv[2]));
 const captured=frozen.trace?.findLast(t=>t.state?.observer_recovery?.actual_trail)?.state;
 if(captured){
  const before=JSON.stringify(captured),trail=captured.observer_recovery.actual_trail;
  const playable=p=>captured.streaming.resident_tickets.some(r=>r.ticket.tile.join('_')===tileOf(p)&&['coarse','fine'].includes(r.readiness));
  const target=retreatTarget(captured,trail,playable),c=captured.game.car,d=Math.hypot(target[0]-c.x,target[1]-c.y);
  assert(trail.includes(target),'target is an actual retained traversed pose');assert(d>=3&&d<=5);assert(playable(target));
  assert.equal(trail.indexOf(target),44,'actual R182 current-state nearest clear target');
  assert.deepEqual(captured.streaming.physics.r2.readback.motion.wheel_contact,[true,true,true,true]);
  assert.equal(JSON.stringify(captured),before,'selection cannot alter actual bodies/pose/page/readiness');
  console.log(JSON.stringify({receipt:process.argv[2],actual_final_step:captured.fixed_steps,target,trail_index:trail.indexOf(target),distance:d,tile:tileOf(target),scope:'actual final snapshot/trail current selection only; original pre-reverse target was not captured; no runtime replay or synthetic trail'}));
 }else{
 const s=frozen.failure_host.state;
 // The old receipt contains no recent actual local pose history. Refuse to
 // invent one from its authored polyline or hide the preserved failed result.
 setup(()=>retreatTarget(s,[],okay));
 assert.deepEqual(s.streaming.physics.r2.readback.motion.wheel_contact,[true,true,true,true]);
 assert(s.streaming.physics.r2.contacts.some(c=>c.key.Car?.slot===30));
 for(const row of [...s.streaming.physics.r2.nearby_four_wheel,...s.streaming.physics.r2.ridden_bikes])assert.deepEqual(row.readback.model.map(v=>v.length),[4,4,4,4]);
 for(const row of s.streaming.physics.r2.proxies)assert.deepEqual(row.matrix.map(v=>v.length),[4,4,4,4]);
 // This synthetic history exercises REAL serialized geometry/readback shapes;
 // it is deliberately not evidence of an actual traversed/clear runtime pose.
 const c=s.game.car,synthetic=[c.x-4*Math.cos(c.h),c.y-4*Math.sin(c.h)];
 try{assert.deepEqual(retreatTarget(s,[synthetic],okay),synthetic);}catch(e){assert.equal(e.classification,'observer-setup');}
 console.log('Frozen R177 preflight: supported Original Hatch, real contact30, absent actual trail correctly refuses setup.');
 }
}
console.log('PASS: bounded ordinary recovery helper checks; CPU control/readback stubs only, no live gameplay qualification.');
