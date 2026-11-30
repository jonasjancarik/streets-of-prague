// Accelerated correctness uses identical dt and controls for every source step.
// Rendering/IO get bounded event turns; an unready step is never counted/skipped.
import assert from 'node:assert/strict';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
export function fixedStepper({call,validate,fast=false}) {
  const stats={requests:0,completed:0,simulated_seconds:0,command_wall_ms:0,readiness_yields:0};
  async function step(input={},count=1){
    assert(Number.isInteger(count)&&count>0&&count<=100000,'bounded fixed-step count');
    let remaining=count,last;const until=Date.now()+90000;
    while(remaining){
      assert(Date.now()<until,'fixed steps timed out waiting for actual world readiness');
      const requested=fast?Math.min(remaining,120):1;
      const at=performance.now();
      last=await call({op:'step',dt:1/60,input,...(fast?{count:requested}:{})});
      stats.command_wall_ms+=performance.now()-at;stats.requests++;
      const completed=last.batch?.completed??1;
      assert(Number.isInteger(completed)&&completed>=0&&completed<=requested,'invalid native batch receipt');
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
