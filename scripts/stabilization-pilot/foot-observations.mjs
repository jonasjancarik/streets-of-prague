// Offline observability only. For either role keep the two original replies
// at adjacent command indices (including holds), without advancing the game.
// Run journeyStages separately for the live pin, arrival predicate and event.
import assert from 'node:assert/strict';
import {verifySession} from '../rust-replay-checkpoint.mjs';

export function footDecisionWindow(commands,tape,previous,current){
  const last=commands.findLastIndex(x=>x.completed>0);
  const before=commands.findLastIndex((x,i)=>i<last&&x.completed>0);
  const end=commands[last],prior=commands[before];
  const report={framesAdjacent:false,adjacent:false,observable:false,commandIndex:last,endpoint:end?.frames,
    completed:end?.completed,holds:commands.filter(x=>x.completed===0).length,
    reportedEvent:current?.satnav?.last_arrival??null,
    probePresent:current?.batch?.post_tick_foot_probes!=null};
  try {
    assert(end?.cmd.op==='step'&&Number.isSafeInteger(end.completed)&&
      end.completed<=end.cmd.count&&end.frames===tape.length&&end.frames===end.tick&&
      end.frames===current.trams.time.real_frames&&end.tick===current.trams.time.world_steps&&
      end.epoch===current.pause_menu.scene_epoch&&current.batch?.requested===end.cmd.count&&
      current.batch.completed===end.completed,'detached endpoint');
    assert.deepEqual(current.batch.controls_draws_state,tape.slice(-end.completed),'detached endpoint trace');
    // These are frame indices only. A picked event could have occurred
    // anywhere inside this batch. The trace has no interior satnav state.
    report.firstFrame=end.frames-end.completed+1;
    if(end.completed>1)return {...report,reason:'penultimate frame inside final batch'};
    // Inspect completed frames across retries for diagnosis only. Keep the
    // strict last-1 command requirement below, even for read-only status.
    const between=commands.slice(before+1,last);
    assert(prior?.cmd.op==='step'&&prior.completed===1,'missing adjacent step command');
    assert(previous,'missing previous live foot step');
    for(const [cmd,s,n] of [[prior,previous,end.frames-1],[end,current,end.frames]]){
      const t=s.trams.time,b=s.batch,r=s.random_streams.session;
      assert(n>0&&cmd.cmd.count===1&&cmd.cmd.dt===1/60&&cmd.frames===n&&cmd.tick===n&&
        cmd.epoch===end.epoch&&s.pause_menu.scene_epoch===end.epoch&&
        s.physics.scene.epoch===end.epoch&&s.physics.scene.steps===n&&
        t.real_frames===n&&t.world_steps===n&&t.pending===null&&
        b?.requested===1&&b.completed===1&&b.dt===1/60&&b.reason==='complete'&&!s.error,
        'not adjacent settled single steps');
      verifySession(r);
      const controls=tape[n-1]?.[0];
      assert(controls&&typeof controls==='object'&&!Array.isArray(controls),'missing step controls');
      assert.deepEqual(b.controls_draws_state,[tape[n-1]],'detached step controls');
      assert.deepEqual(tape[n-1].slice(1),[r.draws,r.state],'detached step RNG');
    }
    const xy=s=>[s.game.walker.x,s.game.walker.y];
    const probe=current.batch.post_tick_foot_probes;
    assert(Math.abs(current.progress.clock-previous.progress.clock-1/60)<1e-8&&
      current.random_streams.session.draws>=previous.random_streams.session.draws,'discontinuous step clock or RNG');
    assert.deepEqual(probe?.from,xy(previous),'missing or detached probe origin');
    assert.deepEqual(probe?.to,xy(current),'missing or detached probe destination');
    report.priorFrame=prior.frames;
    for(const x of between)assert(x.frames===prior.frames&&x.epoch===end.epoch&&
      x.tick===prior.tick&&(x.completed===0||x.completed==null),'detached intervening command');
    report.framesAdjacent=true;
    if(before!==last-1){
      report.intervening=between.map(x=>x.cmd.op);
      return {...report,reason:between.some(x=>x.completed===0)?'intervening hold':'intervening command'};
    }
    report.adjacent=true;
    const n=previous.satnav;
    assert(typeof n.nearest_path==='boolean','missing live nearest_path');
    assert(n.goal&&n.target&&n.revision===previous.navigation.revision&&Number.isSafeInteger(n.plans)&&
      typeof n.reached==='boolean'&&Number.isFinite(n.station)&&
      Number.isFinite(n.length)&&n.length>=n.station&&n.station>=0,'missing previous live line');
    return {...report,observable:true};
  }catch(error){
    return {...report,reason:error.message.split('\n')[0]};
  }
}
