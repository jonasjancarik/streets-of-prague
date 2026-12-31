// Compare the native game through its test port. Never feed city
// snapshots back to the program. Only controller actions are replayed.
import assert from 'node:assert/strict';
import {appendFileSync,readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import {join} from 'node:path';
import {isDeepStrictEqual} from 'node:util';
import {checkpoint,replayState} from './rust-replay-checkpoint.mjs';

export const sync = {
  seed:11, placeEntropy:17, batch:12, startMs:Date.parse('2026-12-29T07:04:30Z'), publications:96
};

export function nativeTestArgs({headless=false,parity=false,city=false}){
  const flags=['--scripted','--diagnostics','basic'];
  if(headless)flags.push('--headless');
  if(!headless||parity)flags.push('--test-render-hz',parity?'60':'5');
  if(city)flags.push('--test-step-budget-ms','250');
  if(parity)flags.push('--test-replay-trace','--test-initial-time-ms',String(sync.startMs),
    '--test-place-entropy',String(sync.placeEntropy),
    '--test-session-seed',String(sync.seed),'--test-startup-publications',String(sync.publications));
  return flags;
}

// Separate the full public game state from transient display and IO
// metadata. A difference in the latter is also recorded and identified.
export function serviceState(s) {
  const base=replayState(s,sync.seed);
  const {streaming,pointer,tram,...state}=base;
  const {pictures,real_frames,...fleet}=tram;
  const record=s.replay_checkpoint;
  assert.equal(record?.start_synchronized,true,'missing native publication gate');
  assert.equal(record.session_draws,state.random.session.draws);
  assert.match(record.draw_order_sha256,/^[a-f0-9]{64}$/);
  const physics=s.physics;
  // NativeTraffic::retired_mask is a HashSet. Its iteration order is
  // private to each process. Keep every identity and generation. Never
  // reorder the live drivers, contacts, passengers or any ordered list.
  if(Array.isArray(state.trafficState.retired_source_ids)){
    state.trafficState={...state.trafficState,
      retired_source_ids:state.trafficState.retired_source_ids.toSorted(
        (a,b)=>a.slot-b.slot||a.generation-b.generation)};
  }
  return {
    ...state,
    tram:fleet,
    stops:s.stop_waiting,
    cycles:s.traffic.cycle_poses,
    bikeContacts:s.cycles?.contacts,
    bikeStands:s.shared_bikes?.runtime,
    parking:s.parking?.live,
    streetSignals:s.traffic_signals,
    drivers:s.pickup_traffic,
    damage:s.vehicle_damage,
    ambulance:s.medical?.runtime,
    refuse:s.refuse?.runtime,
    collisions:s.tram_detachments,
    rail:physics.r2?.tram_readbacks,
    impacts:physics.r2?.prop_impacts,
    props:physics.scene.detached,
    wheels:physics.r2?.ridden_bikes,
    stream:[streaming.collision_ready,streaming.required_missing,streaming.failed],
    input:[record.input_owner,record.pending_input],
    randomOrder:record.draw_order_sha256,
    worldSteps:record.world_steps,
    // These are observables too. Keep them out of the elapsed-time and
    // motion groups so an async upload reports its own first difference.
    view:{pointer,pictures,real_frames},
    residency:streaming,
  };
}

export function firstChange(before,after){
  if(!before)return ['extra command'];
  const result=[];
  for(const key of ['command','name','tick','inputs','effective','samples']){
    if(!isDeepStrictEqual(before[key],after[key]))result.push(key);
  }
  for(const key of new Set([...Object.keys(before.groups),...Object.keys(after.groups)])){
    if(before.groups[key]!==after.groups[key])result.push(key);
  }
  return result;
}

// Bound the extra diagnostic memory even for a whole working. Avoid
// writing an entire city to disk at every request. Capture the reference
// at a failing checkpoint if it fits. The hash comparison always runs.
export function observationCache(limit=80*1024*1024){
  const rows=new Map();
  let bytes=0,full=false;
  return {
    add(index,state){
      if(full)return;
      const blob=gzipSync(JSON.stringify(state),{level:1});
      if(bytes+blob.length>limit){full=true;return;}
      rows.set(index,blob);
      bytes+=blob.length;
    },
    take(index){
      const blob=rows.get(index);
      rows.delete(index);
      return blob;
    }
  };
}

// The interval starts in the cab and ends before the debrief, walking
// or a second dispatch. Keep accepted credits even if the driver stops
// with an obstruction. The caller labels such a record as incomplete.
export function drivingClock({headless,processAt,stats,counters,now=()=>performance.now()}){
  const before=counters(),start=now();
  assert.equal(stats.completed,0,'fixed stepper already in use before driving');
  let sample;
  return ()=>{
    if(sample)return sample;
    const elapsed=now()-start,{frames,requests}=counters();
    const {completed,simulated_seconds,readiness_yields,readiness_sleep_wall_ms,by_reason}=stats;
    const rows=Object.values(by_reason);
    const phases=Object.fromEntries(['phase_timed_replies','tick_wall_ms','refresh_wall_ms','audio_wall_ms',
      'status_wall_ms','outer_status_wall_ms'].map(k=>[k,rows.reduce((sum,row)=>sum+row[k],0)]));
    sample={headless,driving_ms:elapsed,startup_ms:start-processAt,
      frames:frames-before.frames,requests:requests-before.requests,completed,simulated_seconds,
      realtime_ratio:elapsed>0?simulated_seconds*1000/elapsed:null,
      phases:{...phases,readiness_yields,readiness_sleep_wall_ms}};
    return sample;
  };
}

export function comparison(display,hidden){
  assert(!display.headless&&hidden.headless);
  assert(display.frames>0&&hidden.frames===0);
  assert.equal(display.completed,hidden.completed);
  assert.equal(display.verification.completed,hidden.completed);
  assert.equal(hidden.verification.completed,display.completed);
  assert.equal(display.verification.checkpoints,hidden.verification.checkpoints);
  assert(Math.abs(display.simulated_seconds-hidden.simulated_seconds)<.00001);
  // Report both the raw elapsed times and a conservative ratio
  // excluding the extra reference compression on the display run.
  const baseline=display.driving_ms-display.verification.observation_cache_ms;
  assert(baseline>0&&hidden.driving_ms>0);
  return {display,hidden,raw_speedup:display.driving_ms/hidden.driving_ms,
    speedup:baseline/hidden.driving_ms};
}

const stepGroups=['inputs_random','world','road','people','trams','parked'];

export function auditRun({out,from=null,scenario,witness=null,observations=null}){
  assert(witness===null||Number.isSafeInteger(witness)&&witness>=0,'invalid command number');
  if(from)assert.match(from,/^\d{13}-\d+$/,'expected an existing local run id');
  const log='controls.jsonl';
  const file=join(out,log);
  const manifest={version:5,sync,scenario};
  const expected=from?readFileSync(join(out,'..',from,log),'utf8').trim().split('\n').map(s=>JSON.parse(s)):null;
  if(expected)assert.deepEqual(expected.shift(),manifest,'replay must use the recorded scenario');
  writeFileSync(file,JSON.stringify(manifest)+'\n',{flag:'wx'});
  let active=false,number=0,first=null,completed=0,cacheMs=0;
  // A logical step can be split by a CPU budget or real support holds.
  // Compare the actual controls and random stream after every accepted
  // fixed tick independently of where these receipts happened to split.
  let samples=null,receipts=[],witnessAt=300;
  const note=(command,s)=>{
    const state=serviceState(s);
    // Preserve one starting witness so different initial conditions can
    // be traced to individual fields without recording the city every tick.
    if(!number)writeFileSync(join(out,'initial.json.gz'),gzipSync(JSON.stringify(state)));
    // A small logarithmic series allows a field-level comparison during
    // motion without writing full native replies at every observation.
    if(state.tick>=witnessAt){
      writeFileSync(join(out,`step-${state.tick}.json.gz`),gzipSync(JSON.stringify(state)));
      while(witnessAt<=state.tick)witnessAt*=2;
    }
    // Optional before and after pair for an observed divergent command.
    // Witnesses are write-only. They never influence inputs or state.
    if(witness!==null&&(number===witness||number===witness-1)){
      writeFileSync(join(out,`command-${number}.json.gz`),gzipSync(JSON.stringify(state)));
    }
    if(command.op==='step'){
      assert.equal(samples.length,command.count,'incomplete control trace');
    }
    const current={command,samples,receipts,...checkpoint(String(number),state,command,s.game.paused)};
    appendFileSync(file,JSON.stringify(current)+'\n');
    if(!expected&&observations){
      const at=performance.now();
      observations.add(number,state);
      cacheMs+=performance.now()-at;
    }
    if(expected){
      const reference=observations?.take(number);
      const changed=firstChange(expected[number],current);
      if(changed.length){
        const diff={number,tick:current.tick,command,changed};
        if(samples&&!isDeepStrictEqual(receipts,expected[number]?.receipts)){
          diff.receipts={before:expected[number]?.receipts,after:receipts};
        }
        if(changed.includes('samples')&&samples){
          const prior=expected[number]?.samples;
          const offset=samples.findIndex((value,i)=>!isDeepStrictEqual(value,prior?.[i]));
          if(offset>=0){
            diff.firstDifferentStep=completed+offset+1;
            diff.stepGroups=stepGroups.filter((_,k)=>samples[offset][k]!==prior?.[offset]?.[k]);
          }
        }
        first??=diff;
        const gameplay=changed.filter(k=>k!=='residency'&&k!=='view');
        if(number===first.number||gameplay.length){
          writeFileSync(join(out,'first-difference.json'),JSON.stringify({first,simulation:gameplay.length?diff:null},null,2)+'\n');
          if(number)writeFileSync(join(out,'difference.json.gz'),gzipSync(JSON.stringify(state)));
          if(gameplay.length&&reference)writeFileSync(join(out,'reference.json.gz'),reference);
          console.log('Replay mismatch',JSON.stringify(diff));
        }
        assert.equal(gameplay.length,0,'first simulation mismatch at command '+number+': '+gameplay.join(', '));
      }
    }
    number++;
    completed+=samples?.length??0;
    samples=null;
    receipts=[];
  };
  return {
    start(s){
      assert(!active);
      active=true;
      note({op:'initial'},s);
    },
    receipt({batch}){
      if(!active)return;
      assert(samples,'unexpected fixed-step receipt');
      receipts.push([batch.completed,batch.reason]);
      if(!batch.completed)return;
      assert.equal(batch.controls_draws_state?.length,batch.completed,'omitted control trace');
      assert.equal(batch.motion_trace?.length,batch.completed,'omitted motion trace');
      for(const [i,row] of batch.controls_draws_state.entries()){
        const motion=batch.motion_trace[i];
        assert(Array.isArray(motion) && motion.length===stepGroups.length-1 &&
          motion.every(s=>typeof s==='string' && /^[a-f0-9]{16}$/.test(s)),'invalid motion trace');
        samples.push([createHash('sha256').update(JSON.stringify(row)).digest('base64url'),...motion]);
      }
    },
    async next(command,execute){
      if(!active)return execute(command);
      const input=JSON.parse(JSON.stringify(command));
      // Require the independent driver to agree before sending the
      // stored action. No unrequested command can come from the file.
      if(expected){
        const recorded=expected[number]?.command;
        if(!isDeepStrictEqual(recorded,input)){
          writeFileSync(join(out,'first-input-difference.json'),JSON.stringify({number,recorded,input},null,2)+'\n');
          assert.deepEqual(input,recorded,'different pilot decision at command '+number);
        }
      }
      const accepted=expected?expected[number].command:input;
      if(input.op==='step')samples=[];
      const s=await execute(accepted);
      note(accepted,s);
      return s;
    },
    finish(){
      active=false;
      if(expected)assert.equal(number,expected.length,'missing recorded commands');
      return {from,checkpoints:number,completed,first,observation_cache_ms:cacheMs};
    }
  };
}
