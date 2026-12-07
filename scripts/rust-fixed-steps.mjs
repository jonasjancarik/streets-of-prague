// Accelerated correctness uses identical dt and controls for every source step.
// Rendering/IO get bounded event turns; an unready step is never counted/skipped.
import assert from 'node:assert/strict';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
export function validateBriefWait(s) {
  assert.equal(s.brief_wait,true);
  assert.equal(s.validation_scope,'praha_r1_r2_v1');
  assert.equal(s.error,undefined);
  assert.equal(s.batch?.completed,0);
  assert(Number.isInteger(s.batch.requested)&&s.batch.requested>=1&&s.batch.requested<=120);
  assert(['ground','preparing'].includes(s.batch.reason));
  assert.equal(s.batch.dt,1/60);
  assert.equal(s.batch.simulation_seconds,0);
  assert.equal(typeof s.game?.paused,'boolean');
  assert(s.validation&&s.validation.brief_wait===undefined,'invalid compact validation projection');
  return s;
}
export function validateBriefOwnedDrive(s){
  assert.equal(s.brief_owned_drive,true);
  assert.equal(s.validation_scope,'praha_parked_owned_drive_v1');
  assert.equal(s.error,undefined);
  const b=s.batch;
  assert(Number.isInteger(b?.requested)&&b.requested>=1&&b.requested<=120);
  assert(Number.isInteger(b.completed)&&b.completed>0&&b.completed<=b.requested);
  assert(['complete','yield'].includes(b.reason));assert.equal(b.dt,1/60);
  assert(Number.isFinite(b.simulation_seconds)&&b.simulation_seconds>0);
  assert.equal(s.game?.paused,false);assert.equal(s.game.driving,true);assert(!s.game.boarding.play);
  assert.equal(s.player_vehicle?.controlled,true);assert.equal(s.player_vehicle.phase,'Seated');
  assert(s.player_vehicle.id&&Number.isSafeInteger(s.player_vehicle.id.slot)&&Number.isSafeInteger(s.player_vehicle.id.generation));
  assert.deepEqual(s.player_vehicle.id,s.physics?.r2?.owned_four_wheel?.id);
  assert(s.physics.ready&&s.physics.r2_ready&&!s.physics.held_source_prefix);
  return s;
}
export function fixedStepper({call,validate,fast=false,briefWhenWaiting=false}) {
  const stats={requests:0,completed:0,simulated_seconds:0,command_wall_ms:0,readiness_yields:0,brief_wait_replies:0,by_reason:Object.fromEntries(["complete","yield","ground","preparing","lifecycle","other"].map(k=>[k,{requests:0,requested:0,completed:0,client_wall_ms:0,timed_replies:0,work_wall_ms:0,status_wall_ms:0}]))};
  async function step(input={},count=1,{briefOwnedDrive=false,onReply=null}={}){
    assert(onReply===null||typeof onReply==='function','optional fixed-step reply observer');
    assert(Number.isInteger(count)&&count>0&&count<=100000,'bounded fixed-step count');
    let remaining=count,last;const until=Date.now()+90000;
    while(remaining){
      assert(Date.now()<until,'fixed steps timed out waiting for actual world readiness');
      const requested=fast?Math.min(remaining,120):1;
      const at=performance.now();
      last=await call({op:'step',dt:1/60,input,...(fast?{count:requested}:{}),...(briefWhenWaiting?{brief_when_waiting:true}:{}),...(briefOwnedDrive?{brief_owned_drive:true}:{})});
      if(last.brief_owned_drive){assert(briefOwnedDrive,'unexpected compact owned drive');validateBriefOwnedDrive(last);stats.brief_owned_drive_replies=(stats.brief_owned_drive_replies??0)+1;}
      if(last.brief_wait){assert(briefWhenWaiting,'unexpected compact wait');validateBriefWait(last);stats.brief_wait_replies++;}
      // Observes genuine intermediate readiness receipts without changing any step.
      onReply?.(last.brief_wait?last.validation:last);
      const clientWall=performance.now()-at;stats.command_wall_ms+=clientWall;stats.requests++;
      const completed=last.batch?.completed??1;
      assert(Number.isInteger(completed)&&completed>=0&&completed<=requested,'invalid native batch receipt');
      const row=stats.by_reason[Object.hasOwn(stats.by_reason,last.batch?.reason)?last.batch.reason:'other'];
      row.requests++;row.requested+=requested;row.completed+=completed;row.client_wall_ms+=clientWall;
      if(Number.isFinite(last.batch?.work_wall_ms)&&Number.isFinite(last.batch?.status_wall_ms)){row.timed_replies++;row.work_wall_ms+=last.batch.work_wall_ms;row.status_wall_ms+=last.batch.status_wall_ms;}
      remaining-=completed;stats.completed+=completed;
      stats.simulated_seconds+=last.batch?.simulation_seconds??(last.game.paused?0:1/60);
      const waiting=['ground','preparing'].includes(last.batch?.reason);
      if(waiting){stats.readiness_yields++;await sleep(2);continue;}
      assert(completed>0,'native batch made no progress without a readiness hold');
      validate(last);
    }
    return validate(last);
  }
  return {step,stats};
}
export async function selfTest(){
  const validation={handling:'physical',presentation_error:null,tile_errors:[],physics:{error:null,scene:{fault:false}},traffic:{state:{retired_source_ids:[{slot:3488,generation:1}]}}};
  const full=count=>({...validation,game:{paused:false},batch:{requested:count,completed:count,reason:'complete',dt:1/60,simulation_seconds:count/60}});
  let calls=0,validated=0;
  const fixed=fixedStepper({fast:true,briefWhenWaiting:true,call:async c=>{calls++;assert.equal(c.brief_when_waiting,true);return calls===1?{brief_wait:true,validation_scope:'praha_r1_r2_v1',game:{paused:false},validation,batch:{requested:c.count,completed:0,reason:'ground',dt:1/60,simulation_seconds:0}}:full(c.count);},validate:s=>{assert(!s.brief_wait);validated++;return s;}});
  const seen=[];assert.equal((await fixed.step({throttle:.25},3,{onReply:s=>seen.push(s)})).batch.completed,3);
  assert.equal(seen.length,2,'Source observer must see held replies before completion');assert.equal(seen[0],validation);assert.deepEqual(seen[0].traffic.state.retired_source_ids,[{slot:3488,generation:1}],'held fullID retirement witness must reach observer');assert.equal(seen[1].batch.completed,3);
  assert.equal(fixed.stats.requests,2);assert.equal(fixed.stats.completed,3);assert.equal(fixed.stats.readiness_yields,1);assert.equal(fixed.stats.brief_wait_replies,1);assert.equal(fixed.stats.simulated_seconds,3/60);assert.equal(validated,2);
  // An old frozen server ignores the optional JSON member and returns FULL.
  const old=fixedStepper({fast:true,briefWhenWaiting:true,call:async c=>full(c.count),validate:s=>s});
  assert.equal((await old.step({},2)).batch.completed,2);
  const baseline=fixedStepper({fast:true,call:async c=>{assert(!('brief_when_waiting'in c));return full(c.count);},validate:s=>s});
  await baseline.step({},1);
  assert.throws(()=>validateBriefWait({...full(1),brief_wait:true,validation_scope:'praha_r1_r2_v1',validation}));
  assert.throws(()=>validateBriefWait({brief_wait:true,validation_scope:'other'}));
  const timed=fixedStepper({fast:true,call:async c=>({...full(c.count),batch:{...full(c.count).batch,work_wall_ms:12,status_wall_ms:7}}),validate:s=>s});
  await timed.step({},3);assert.equal(timed.stats.by_reason.complete.completed,3);assert.equal(timed.stats.by_reason.complete.timed_replies,1);assert.equal(timed.stats.by_reason.complete.work_wall_ms,12);assert.equal(timed.stats.by_reason.complete.status_wall_ms,7);assert.equal(old.stats.by_reason.complete.timed_replies,0);
  const id={slot:3488,generation:1},input={throttle:.4,steer:.1};
  const drive=count=>({...full(count),brief_owned_drive:true,validation_scope:'praha_parked_owned_drive_v1',game:{paused:false,driving:true,boarding:{play:null}},player_vehicle:{controlled:true,phase:'Seated',id},physics:{ready:true,r2_ready:true,held_source_prefix:false,r2:{owned_four_wheel:{id}}}});
  const sent=[];let driveCalls=0;
  const owned=fixedStepper({fast:true,briefWhenWaiting:true,call:async c=>{sent.push(c);driveCalls++;return driveCalls===1?{brief_wait:true,validation_scope:'praha_r1_r2_v1',game:{paused:false},validation,batch:{requested:c.count,completed:0,reason:'ground',dt:1/60,simulation_seconds:0}}:drive(c.count);},validate:s=>s});
  assert.equal((await owned.step(input,6,{briefOwnedDrive:true})).batch.completed,6);
  assert.equal(owned.stats.requests,2);assert.equal(owned.stats.completed,6);assert.equal(owned.stats.brief_wait_replies,1);assert.equal(owned.stats.brief_owned_drive_replies,1);
  for(const c of sent){assert.deepEqual(c.input,input);assert.equal(c.dt,1/60);assert.equal(c.count,6);assert.equal(c.brief_owned_drive,true);assert.equal(c.brief_when_waiting,true);}
  const legacyDrive=fixedStepper({fast:true,call:async c=>{assert.equal(c.brief_owned_drive,true);return full(c.count);},validate:s=>s});await legacyDrive.step(input,2,{briefOwnedDrive:true});
  assert.throws(()=>validateBriefOwnedDrive({...drive(1),validation_scope:'other'}));
  assert.throws(()=>validateBriefOwnedDrive({...drive(1),physics:{...drive(1).physics,r2_ready:false}}));
  assert.throws(()=>validateBriefOwnedDrive({...drive(1),player_vehicle:{...drive(1).player_vehicle,id:{slot:3488,generation:2}}}));
  const unexpected=fixedStepper({fast:true,call:async c=>drive(c.count),validate:s=>s});await assert.rejects(()=>unexpected.step(input,1),/unexpected compact owned drive/);
  console.log('PASS fixed-step compact/default/legacy-full/progress/count/clock and bounded-reason timing contracts; no game/device');
}
