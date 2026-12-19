// Passive supplement to the existing driver/active/saved/reloaded monitor.
// Supply each immutable reply once, in command order. Pass any returned
// {name,state} straight to capture(name,state). No scheduling or file I/O.
import assert from 'node:assert/strict';
import {doorBatch,observeTramShift} from '../rust-tram-shift-check.mjs';

import {restoredProof,tramSample} from './tram-checkpoint.mjs';
import {checkReload} from './oracle.mjs';
export {tramSample};

const shiftNames=['boardable','passenger',...Array.from({length:5},(_,i)=>
  ['open-'+(i+1),'stop-'+(i+1)]).flat(),'confirming'];
const tick=s=>s.trams.time.world_steps;
const settled=s=>Number.isSafeInteger(tick(s))&&tick(s)>0&&s.trams.time.real_frames===tick(s)&&
  s.trams.time.pending===null&&s.trams.runtime.epoch===s.pause_menu.scene_epoch;

export function tramReloadSample(saved,reloaded){
  tramSample(reloaded);
  const gate=reloaded.replay_startup;
  if(saved.replay_checkpoint?.start_synchronized===true||gate!=null){
    assert(gate?.ready===true&&Number.isSafeInteger(gate.target)&&gate.target>0&&
      gate.published===gate.target&&gate.workers_busy===false&&
      reloaded.replay_checkpoint?.start_synchronized===true,'premature synchronized T15 reload');
  }
}

export function tramObservations({reloadTarget}={}){
  const sync=reloadTarget!==undefined;
  if(sync)assert(Number.isSafeInteger(reloadTarget)&&reloadTarget>0&&reloadTarget<=4096,'invalid reload target');
  const names=sync?[...shiftNames.slice(0,-2),'closed-5','stop-5','confirming','reloaded']:shiftNames;
  let line,doneState,saved,published;
  let candidate,id,epoch,shift,wave,saveTick,loads=0,issue=null;
  const observed=[];
  function emit(name,state){
    assert(name===names[observed.length],'unexpected or duplicate '+name);
    tramSample(state,name);
    observed.push(name);
    return {name,state};
  }
  function consume(cmd,s){
    assert(s&&!s.error,'missing or rejected '+cmd.op+' reply');
    const r=s.trams?.runtime,m=s.taxi_mission?.runtime,p=r?.passengers,q=m?.tram_shift;
    const step=cmd.op==='step';
    const completed=step&&Number.isSafeInteger(s.batch?.completed)&&s.batch.completed>0;
    if(completed&&tick(s)>0&&s.trams.time.pending===null&&saveTick===undefined){
      assert(s.batch.completed===cmd.count&&s.batch.requested===cmd.count&&s.batch.reason==='complete',
        'contradictory settled T15 step');
      if(shift)tramSample(s);
    }
    if(cmd.op==='interact'||(cmd.op==='tram'&&cmd.key==='takeover')){
      const boarding=cmd.op==='interact',name=boarding?'boardable':'passenger';
      assert(candidate&&tick(candidate)===tick(s)&&candidate.pause_menu.scene_epoch===s.pause_menu.scene_epoch,
        'missing settled '+name+' step');
      const prior=candidate;
      candidate=null;
      if(boarding){
        id=prior.trams.boardable;
        epoch=prior.pause_menu.scene_epoch;
        line=prior.trams.runtime.actors.find(a=>a.id===id).line;
      }
      return emit(name,prior);
    }
    if(observed.length<2){
      if(step){
        candidate=null;
        if(!completed||!settled(s)) return null;
        const waiting=!observed.length,vehicle=waiting?s.trams.boardable:id;
        if(Number.isSafeInteger(vehicle)&&r.driving===false&&r.manual===null&&
          r.vehicle===(waiting?null:id)&&(waiting||epoch===s.pause_menu.scene_epoch)&&
          r.actors.some(a=>a.id===vehicle&&a.kind==='t15'&&a.rider===!waiting)) candidate=s;
      }
      return null;
    }
    if(cmd.op==='save'){
      assert(cmd.slot==='hand:2'&&shift?.stops.length===5&&saveTick===undefined,'missing five closures before save');
      saveTick=tick(doneState);
      if(sync)return emit('stop-5',doneState);
      return null; // Slot acknowledgement has no simulation counters.
    }
    if(cmd.op==='saved_games'&&cmd.action==='activate'){
      assert(saveTick!==undefined&&loads<2,'unexpected load activation');
      if(sync)assert(saved,'missing committed hand:2 before activation');
      if(++loads===2){
        assert(observed.at(-1)==='confirming','missing hand:2 confirmation');
        return null;
      }
    }
    if(saveTick!==undefined){
      if(sync){
        assert(!step&&cmd.op!=='pad_step','unexpected step after T15 save');
        if(cmd.op==='status'&&!loads&&!saved&&s.save?.last_slot==='hand:2'&&s.save.busy===false){
          assert(settled(s)&&tick(s)===saveTick&&s.pause_menu.scene_epoch===epoch&&
            s.save.completed>doneState.save.completed&&s.progress.money===doneState.progress.money&&
            s.progress.clock===doneState.progress.clock,'detached T15 save');
          tramSample(s);
          assert.deepEqual(m.progress,doneState.taxi_mission.runtime.progress,'changed saved T15 totals');
          saved=s;
        }
        if(cmd.op==='status'&&loads===2&&observed.at(-1)!=='reloaded'){
          const current=s.pause_menu.scene_epoch;
          if(current===epoch&&published===undefined)return null; // load not committed yet
          assert(current===epoch+1,'unexpected T15 reload epoch');
          const gate=s.replay_startup;
          assert(gate?.target===reloadTarget&&Number.isSafeInteger(gate.published)&&
            gate.published>=(published??0)&&gate.published<=reloadTarget&&
            typeof gate.ready==='boolean','invalid T15 reload publication');
          published=gate.published;
          if(!gate.ready){
            assert(s.replay_checkpoint?.start_synchronized!==true,'contradictory T15 reload readiness');
            return null;
          }
          restoredProof(saved,s,reloadTarget);
          checkReload(s,{epoch,clock:saved.progress.clock,money:saved.progress.money,
            counters:saved.taxi_mission.runtime.progress});
          assert.deepEqual(m.progress,saved.taxi_mission.runtime.progress,'different restored T15 totals');
          return emit('reloaded',s);
        }
      }
      if(loads===1&&observed.at(-1)!=='confirming'&&s.saved_games?.state?.confirming===true){
        assert(s.saved_games.state.selected_slot==='hand:2'&&s.restoring===false&&
          s.pause_menu.scene_epoch===epoch&&tick(s)===saveTick,'detached load confirmation');
        return emit('confirming',s);
      }
      return null;
    }
    if(!shift&&m?.id==='tram'&&m.state==='on'&&q?.served===0){
      const c=m.progress;
      shift={run:m.run,paid:0,stops:[],before:{money:s.progress.money,earned:c.earned,
        done:c.tram_done,taxi_done:c.done,failed:c.failed,standing:structuredClone(s.taxi_mission.progress)}};
    }
    if(cmd.op==='tram'&&cmd.key==='doors'){
      assert(shift&&!wave&&shift.stops.length<5,'unexpected or duplicate door command');
      assert(settled(s)&&s.pause_menu.scene_epoch===epoch&&r.vehicle===id&&r.driving===true,
        'detached door command');
      tramSample(s,'command');
      assert(m.id==='tram'&&m.state==='on'&&m.run===shift.run&&q?.served===shift.stops.length,
        'different shift at door command');
      wave={tick:tick(s),number:shift.stops.length+1,at:p.at};
      return null;
    }
    if(!completed||!shift||!settled(s)) return null;
    assert(s.pause_menu.scene_epoch===epoch&&r.vehicle===id&&r.driving===true&&m.tram_vehicle===id,
      'lost manual T15');
    if(!wave){
      if(sync&&doneState){
        // The helper may finish the remaining neutral steps of doorBatch
        // after payout. Keep the actual closure and the save boundary distinct.
        const first=shift.stops[4];
        assert(cmd.count===1&&tick(s)===tick(doneState)+1&&tick(s)-first.tick<doorBatch(true,0,2400)&&
          !p.doors&&!p.pending&&p.open_capacity_wait===null&&p.at===first.name&&
          p.on===first.on&&p.off===first.off&&m.progress.tram_done===shift.before.done+1,
          'detached post-payout step');
        assert.deepEqual(cmd.input,{},'non-neutral post-payout step');
        assert.deepEqual(m.progress,doneState.taxi_mission.runtime.progress,'changed post-payout totals');
        assert.equal(observeTramShift(shift,s),true);
        doneState=s;
        return null;
      }
      assert(!p.doors&&!q?.open&&shift.stops.length===(m.progress.tram_done===shift.before.done+1?5:q?.served),
        'unobserved door command or wave');
      return null;
    }
    const n=wave.number,done=m.progress.tram_done===shift.before.done+1;
    assert(tick(s)>wave.tick,'stale door step');
    if(p.doors===true&&q?.open===true){
      assert(m.id==='tram'&&m.state==='on'&&m.run===shift.run,'different active shift');
      assert(!done&&q.served===n-1&&typeof p.at==='string'&&p.at.length&&
        !shift.stops.some(x=>x.name===p.at),'duplicate or skipped stop');
      assert(wave.at==null||wave.at===p.at,'different stop at door command');
      const actors=r.actors.filter(a=>a.id===id);
      assert(actors.length===1&&actors[0].kind==='t15'&&actors[0].rider===true&&
        Number.isSafeInteger(line)&&actors[0].line===line&&r.manual?.track_nodes>0&&
        Array.isArray(r.manual.options)&&r.fault===null,'missing manual T15 opening owner');
      if(wave.stop){
        assert(wave.stop===p.at,'different stop during opening');
        return null; // Multiple samples during one boarding wave are normal.
      }
      assert.equal(observeTramShift(shift,s),false);
      wave.stop=p.at;
      wave.openTick=tick(s);
      return emit('open-'+n,s);
    }
    if(!done&&q?.served===n-1){
      assert(!wave.stop||p.doors!==false,'closed wave without credit');
      return null;
    }
    assert(wave.stop&&p.at===wave.stop&&tick(s)>wave.openTick,'missing or mismatched open-'+n);
    assert(p.doors===false&&p.pending===false&&p.open_capacity_wait===null&&
      (done||q?.open===false),'unsettled closure');
    assert.equal(observeTramShift(shift,s),n===5);
    assert.equal(shift.stops.length,n);
    shift.stops[n-1].tick=tick(s);
    if(n===5)doneState=s;
    wave=null;
    return emit(sync&&n===5?'closed-5':'stop-'+n,s);
  }
  return {
    record(cmd,s){
      if(issue) return null;
      try { return consume(cmd,s); }
      catch(error){
        // Keep the original run going. Report the first exclusion separately.
        issue={op:cmd?.op,tick:s?.trams?.time?.world_steps,reason:error.message.split('\n')[0]};
        return null;
      }
    },
    report:()=>({observed:[...observed],missing:names.slice(observed.length),issue:issue&&{...issue}})
  };
}
