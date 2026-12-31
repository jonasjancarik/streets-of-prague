// Accelerated correctness uses identical dt and controls for every source step.
// Rendering/IO get bounded event turns; an unready step is never counted/skipped.
import assert from 'node:assert/strict';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
export function validateReadinessFaults(reply){
  const s=reply.brief_wait?reply.validation:reply;
  assert(s&&typeof s==='object','actual readiness validation absent');
  const fail=(path,value)=>assert(!value,`native readiness failure ${path}: ${String(value)}`);
  for(const [path,value]of [['error',reply.error],['failure',reply.failure],['presentation_error',s.presentation_error],['physics.error',s.physics?.error],['physics.scene.fault',s.physics?.scene?.fault],['physics.io.upgrade.error',s.physics?.io?.upgrade?.error],['motion.fault',s.motion?.fault],['traffic.state.fault',s.traffic?.state?.fault],['crowd.state.fault',s.crowd?.state?.fault]])fail(path,value);
  for(const name of ['police','fire','medical','refuse','boat','ferry','funicular','buses','trams','player_air']){const f=s[name];fail(name+'.error',f?.error);fail(name+'.gpu_error',f?.gpu_error);fail(name+'.runtime.fault',f?.runtime?.fault);}
  for(const [path,value]of [['tile_errors',s.tile_errors],['navigation.errors',s.navigation?.errors],['navigation.metadata.errors',s.navigation?.metadata?.errors]])if(value!==undefined){assert(Array.isArray(value),`invalid ${path}`);assert.equal(value.length,0,`native readiness failure ${path}: ${JSON.stringify(value)}`);}
  return reply;
}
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
  validateReadinessFaults(s);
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
export function fixedStepper({call,validate,fast=false,briefWhenWaiting=false,maxBatch=120}) {
  assert(Number.isInteger(maxBatch)&&maxBatch>0&&maxBatch<=120,'native batch limit must be 1..120');
  const stats={requests:0,completed:0,simulated_seconds:0,command_wall_ms:0,step_wall_ms:0,readiness_sleep_ms:0,readiness_sleep_wall_ms:0,readiness_yields:0,brief_wait_replies:0,wait_reasons:[],wait_reason_overflow:0,by_reason:Object.fromEntries(["complete","yield","ground","preparing","lifecycle","other"].map(k=>[k,{requests:0,requested:0,completed:0,client_wall_ms:0,timed_replies:0,work_wall_ms:0,status_wall_ms:0,outer_status_timed_replies:0,outer_status_wall_ms:0,phase_timed_replies:0,tick_wall_ms:0,refresh_wall_ms:0,audio_wall_ms:0,status_phase_timed_replies:0,status_refresh_wall_ms:0,status_projection_wall_ms:0}]))};
  async function step(input={},count=1,{briefOwnedDrive=false,briefTramDrive=false,onReply=null}={}){
    assert(onReply===null||typeof onReply==='function','optional fixed-step reply observer');
    assert(Number.isInteger(count)&&count>0&&count<=100000,'bounded fixed-step count');
    let remaining=count,last,waitStreak=0,lastCompletedAt=Date.now(),lastReadinessWait=null;const until=lastCompletedAt+90000,stepAt=performance.now();
    try{
    while(remaining){
      assert(Date.now()<until,'fixed steps timed out waiting for actual world readiness');
      assert(Date.now()-lastCompletedAt<15000,'fixed steps idle-readiness/no-completion for 15s: '+JSON.stringify(lastReadinessWait));
      const requested=fast?Math.min(remaining,maxBatch):1;
      const at=performance.now();
      last=await call({op:'step',dt:1/60,input,...(fast?{count:requested}:{}),...(briefWhenWaiting?{brief_when_waiting:true}:{}),...(briefOwnedDrive?{brief_owned_drive:true}:{}),...(briefTramDrive?{brief_tram_drive:true}:{})});
      if(last.brief_tram_drive)assert(briefTramDrive,'unexpected compact tram drive');
      if(last.brief_owned_drive){assert(briefOwnedDrive,'unexpected compact owned drive');validateBriefOwnedDrive(last);stats.brief_owned_drive_replies=(stats.brief_owned_drive_replies??0)+1;}
      if(last.brief_wait){assert(briefWhenWaiting,'unexpected compact wait');validateBriefWait(last);stats.brief_wait_replies++;}
      else if(['ground','preparing'].includes(last.batch?.reason))validateReadinessFaults(last);
      // Observes genuine intermediate readiness receipts without changing any step.
      onReply?.(last.brief_wait?last.validation:last);
      const clientWall=performance.now()-at;stats.command_wall_ms+=clientWall;stats.requests++;
      const completed=last.batch?.completed??1;
      assert(Number.isInteger(completed)&&completed>=0&&completed<=requested,'invalid native batch receipt');
      const row=stats.by_reason[Object.hasOwn(stats.by_reason,last.batch?.reason)?last.batch.reason:'other'];
      row.requests++;row.requested+=requested;row.completed+=completed;row.client_wall_ms+=clientWall;
      if(Number.isFinite(last.batch?.work_wall_ms)&&Number.isFinite(last.batch?.status_wall_ms)){row.timed_replies++;row.work_wall_ms+=last.batch.work_wall_ms;row.status_wall_ms+=last.batch.status_wall_ms;}
      if(Number.isFinite(last.batch?.outer_status_wall_ms)&&last.batch.outer_status_wall_ms>=0){row.outer_status_timed_replies++;row.outer_status_wall_ms+=last.batch.outer_status_wall_ms;}
      const statusPhases=['status_refresh_wall_ms','status_projection_wall_ms'];
      if(statusPhases.every(k=>Number.isFinite(last.batch?.[k])&&last.batch[k]>=0)){row.status_phase_timed_replies++;for(const k of statusPhases)row[k]+=last.batch[k];}
      const phases=['tick_wall_ms','refresh_wall_ms','audio_wall_ms'];
      if(phases.every(k=>Number.isFinite(last.batch?.[k])&&last.batch[k]>=0)){row.phase_timed_replies++;for(const k of phases)row[k]+=last.batch[k];}
      remaining-=completed;stats.completed+=completed;
      if(completed>0)lastCompletedAt=Date.now();
      stats.simulated_seconds+=last.batch?.simulation_seconds??(last.game.paused?0:1/60);
      const waiting=['ground','preparing'].includes(last.batch?.reason);
      if(waiting){
        stats.readiness_yields++;
        const p=(last.brief_wait?last.validation:last).physics??{},epoch=Number.isSafeInteger(p.epoch)?p.epoch:null;
        const entry=[['r2_consumer_wait',p.r2_consumer_wait],['r2_unsupported_trunk',p.r2_unsupported_trunk],['upgrade.wait',p.io?.upgrade?.wait]].find(([,v])=>typeof v==='string'&&v.length<=96),label=entry?entry.join(':'):last.batch.reason;
        lastReadinessWait={epoch,label};
        let tally=stats.wait_reasons.find(r=>r.epoch===epoch&&r.label===label);
        if(!tally&&stats.wait_reasons.length<16){tally={epoch,label,requests:0};stats.wait_reasons.push(tally);}
        if(tally)tally.requests++;else stats.wait_reason_overflow++;
        if(completed)waitStreak=0;
        const delay=Math.min(25,8*2**Math.min(waitStreak++,2));stats.readiness_sleep_ms+=delay;const sleepAt=performance.now();await sleep(delay);stats.readiness_sleep_wall_ms+=performance.now()-sleepAt;continue;
      }
      waitStreak=0;
      assert(completed>0,'native batch made no progress without a readiness hold');
      validate(last);
    }
    return validate(last);
    }finally{stats.step_wall_ms+=performance.now()-stepAt;stats.simulation_to_step_wall_ratio=stats.step_wall_ms?stats.simulated_seconds*1000/stats.step_wall_ms:null;}
  }
  return {step,stats};
}
export async function selfTest(){
  const validation={handling:'physical',presentation_error:null,tile_errors:[],physics:{error:null,scene:{fault:false}},traffic:{state:{retired_source_ids:[{slot:3488,generation:1}]}}};
  const full=count=>({...validation,game:{paused:false},batch:{requested:count,completed:count,reason:'complete',dt:1/60,simulation_seconds:count/60}});
  // A smaller transport may not change inputs, split points or credits.
  {
    const input={throttle:-.34,handbrake:false},log=[],observed=[];
    const tram=fixedStepper({fast:true,maxBatch:12,call:async c=>{
      log.push(c);
      return {...full(c.count),brief_tram_drive:true};
    },validate:validateReadinessFaults});
    await tram.step(input,30,{briefTramDrive:true,onReply:s=>observed.push(s.batch.completed)});
    assert.deepEqual(observed,[12,12,6]);
    assert.deepEqual(log,observed.map(count=>({op:'step',dt:1/60,input,count,brief_tram_drive:true})));
    assert.equal(tram.stats.completed,30);
    await assert.rejects(tram.step(input,1),/unexpected compact tram drive/);
  }
  let calls=0,validated=0;
  const fixed=fixedStepper({fast:true,briefWhenWaiting:true,call:async c=>{calls++;assert.equal(c.brief_when_waiting,true);return calls===1?{brief_wait:true,validation_scope:'praha_r1_r2_v1',game:{paused:false},validation,batch:{requested:c.count,completed:0,reason:'ground',dt:1/60,simulation_seconds:0,outer_status_wall_ms:2.25}}:full(c.count);},validate:s=>{assert(!s.brief_wait);validated++;return s;}});
  const seen=[];assert.equal((await fixed.step({throttle:.25},3,{onReply:s=>seen.push(s)})).batch.completed,3);
  assert.equal(seen.length,2,'Source observer must see held replies before completion');assert.equal(seen[0],validation);assert.deepEqual(seen[0].traffic.state.retired_source_ids,[{slot:3488,generation:1}],'held fullID retirement witness must reach observer');assert.equal(seen[1].batch.completed,3);
  assert.equal(fixed.stats.by_reason.ground.outer_status_timed_replies,1);assert.equal(fixed.stats.by_reason.ground.outer_status_wall_ms,2.25);
  assert.equal(fixed.stats.requests,2);assert.equal(fixed.stats.completed,3);assert.equal(fixed.stats.readiness_yields,1);assert.equal(fixed.stats.brief_wait_replies,1);assert.equal(fixed.stats.simulated_seconds,3/60);assert.equal(validated,2);
  // An old frozen server ignores the optional JSON member and returns FULL.
  const old=fixedStepper({fast:true,briefWhenWaiting:true,call:async c=>full(c.count),validate:s=>s});
  assert.equal((await old.step({},2)).batch.completed,2);
  const sizes=[];
  const capped=fixedStepper({fast:true,maxBatch:12,call:async c=>{sizes.push(c.count);return full(c.count);},validate:s=>s});
  assert.equal((await capped.step({},27)).batch.completed,3);
  assert.deepEqual(sizes,[12,12,3]);
  assert.equal(capped.stats.completed,27);
  assert.throws(()=>fixedStepper({maxBatch:0}),/batch limit/);
  assert.throws(()=>fixedStepper({maxBatch:121}),/batch limit/);
  const baseline=fixedStepper({fast:true,call:async c=>{assert(!('brief_when_waiting'in c));return full(c.count);},validate:s=>s});
  await baseline.step({},1);
  assert.throws(()=>validateBriefWait({...full(1),brief_wait:true,validation_scope:'praha_r1_r2_v1',validation}));
  assert.throws(()=>validateBriefWait({brief_wait:true,validation_scope:'other'}));
  for(const patch of [{physics:{error:'actual support refusal'}},{physics:{scene:{fault:true}}},{presentation_error:'actual picture fault'},{tile_errors:['actual required tile']},{police:{gpu_error:'actual GPU failure'}},{boat:{error:'actual bank input failure'}}]){
    const bad={...validation,...patch};assert.throws(()=>validateReadinessFaults(bad),/native readiness failure/);
    assert.throws(()=>validateBriefWait({brief_wait:true,validation_scope:'praha_r1_r2_v1',game:{paused:false},validation:bad,batch:{requested:1,completed:0,reason:'preparing',dt:1/60,simulation_seconds:0}}),/native readiness failure/);
  }
  let partialCalls=0;const sameInput={throttle:.4},partial=fixedStepper({fast:true,call:async c=>{partialCalls++;assert.deepEqual(c.input,sameInput);return partialCalls===1?{...full(6),physics:{epoch:3,r2_consumer_wait:'actual_source_tile_parking'},batch:{...full(6).batch,completed:2,reason:'preparing',simulation_seconds:2/60}}:full(c.count);},validate:s=>s});
  await partial.step(sameInput,6);assert.equal(partial.stats.completed,6);assert.equal(partial.stats.simulated_seconds,6/60);assert.deepEqual(partial.stats.wait_reasons,[{epoch:3,label:'r2_consumer_wait:actual_source_tile_parking',requests:1}]);assert.equal(partial.stats.readiness_sleep_ms,8);assert(Number.isFinite(partial.stats.readiness_sleep_wall_ms)&&partial.stats.readiness_sleep_wall_ms>0,'actual wait wall time must be measured separately from requested delay');
  const timed=fixedStepper({fast:true,call:async c=>({...full(c.count),batch:{...full(c.count).batch,work_wall_ms:12,status_wall_ms:7,outer_status_wall_ms:5.5,tick_wall_ms:8,refresh_wall_ms:3,audio_wall_ms:1,status_refresh_wall_ms:4,status_projection_wall_ms:2}}),validate:s=>s});
  await timed.step({},3);assert.equal(timed.stats.by_reason.complete.completed,3);assert.equal(timed.stats.by_reason.complete.timed_replies,1);assert.equal(timed.stats.by_reason.complete.work_wall_ms,12);assert.equal(timed.stats.by_reason.complete.status_wall_ms,7);assert.equal(old.stats.by_reason.complete.timed_replies,0);assert.equal(timed.stats.by_reason.complete.phase_timed_replies,1);assert.deepEqual(['tick_wall_ms','refresh_wall_ms','audio_wall_ms'].map(k=>timed.stats.by_reason.complete[k]),[8,3,1]);assert.equal(old.stats.by_reason.complete.phase_timed_replies,0);assert.equal(timed.stats.by_reason.complete.outer_status_timed_replies,1);assert.equal(timed.stats.by_reason.complete.outer_status_wall_ms,5.5);assert.equal(old.stats.by_reason.complete.outer_status_timed_replies,0);
  for(const outer of [-1,NaN,null]){const invalid=fixedStepper({fast:true,call:async c=>({...full(c.count),batch:{...full(c.count).batch,outer_status_wall_ms:outer}}),validate:s=>s});await invalid.step({},1);assert.equal(invalid.stats.by_reason.complete.outer_status_timed_replies,0,'missing/invalid timing must not pretend to be a measurement');}
  assert.equal(timed.stats.by_reason.complete.status_phase_timed_replies,1);assert.equal(timed.stats.by_reason.complete.status_refresh_wall_ms,4);assert.equal(timed.stats.by_reason.complete.status_projection_wall_ms,2);
  assert.equal(old.stats.by_reason.complete.status_phase_timed_replies,0);
  for(const missing of [null,-1,NaN]){const invalid=fixedStepper({fast:true,call:async c=>({...full(c.count),batch:{...full(c.count).batch,status_refresh_wall_ms:missing,status_projection_wall_ms:2}}),validate:s=>s});await invalid.step({},1);assert.equal(invalid.stats.by_reason.complete.status_phase_timed_replies,0,'unexecuted or invalid Status phases are not zero-cost measurements');}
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
