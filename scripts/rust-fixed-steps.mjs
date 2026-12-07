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
export function fixedStepper({call,validate,fast=false,briefWhenWaiting=false}) {
  const stats={requests:0,completed:0,simulated_seconds:0,command_wall_ms:0,readiness_yields:0,brief_wait_replies:0,by_reason:Object.fromEntries(["complete","yield","ground","preparing","lifecycle","other"].map(k=>[k,{requests:0,requested:0,completed:0,client_wall_ms:0,timed_replies:0,work_wall_ms:0,status_wall_ms:0}]))};
  async function step(input={},count=1){
    assert(Number.isInteger(count)&&count>0&&count<=100000,'bounded fixed-step count');
    let remaining=count,last;const until=Date.now()+90000;
    while(remaining){
      assert(Date.now()<until,'fixed steps timed out waiting for actual world readiness');
      const requested=fast?Math.min(remaining,120):1;
      const at=performance.now();
      last=await call({op:'step',dt:1/60,input,...(fast?{count:requested}:{}),...(briefWhenWaiting?{brief_when_waiting:true}:{})});
      if(last.brief_wait){assert(briefWhenWaiting,'unexpected compact wait');validateBriefWait(last);stats.brief_wait_replies++;}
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
  const validation={handling:'physical',presentation_error:null,tile_errors:[],physics:{error:null,scene:{fault:false}}};
  const full=count=>({...validation,game:{paused:false},batch:{requested:count,completed:count,reason:'complete',dt:1/60,simulation_seconds:count/60}});
  let calls=0,validated=0;
  const fixed=fixedStepper({fast:true,briefWhenWaiting:true,call:async c=>{calls++;assert.equal(c.brief_when_waiting,true);return calls===1?{brief_wait:true,validation_scope:'praha_r1_r2_v1',game:{paused:false},validation,batch:{requested:c.count,completed:0,reason:'ground',dt:1/60,simulation_seconds:0}}:full(c.count);},validate:s=>{assert(!s.brief_wait);validated++;return s;}});
  assert.equal((await fixed.step({throttle:.25},3)).batch.completed,3);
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
  console.log('PASS fixed-step compact/default/legacy-full/progress/count/clock and bounded-reason timing contracts; no game/device');
}
