import assert from 'node:assert/strict';
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { TraceCursor, traceSnapshot, sourceActions, compareBatch, traceVersion } from './trace.mjs';
import { taxiProof, taxiVersion, startupMismatch, boundaryDifference, differentField,
  taxiFrame, assertTaxiControl } from './taxi-checkpoint.mjs';
import { clocks, RideObserver, followLoss } from './meter.mjs';
import { doorTime } from './door-times.mjs';
import { compareCheckpoint, verifySession } from '../rust-replay-checkpoint.mjs';
import { version, map, source, tick, session, ready, evidence, boundary,
  digest, unresolved, normal, firstDifference } from './oracle.mjs';

const readme = 'Diagnostic evidence only. No qualification or hidden-state restore.';
const now = () => performance.now();
// One common semantic sample per completed external tick in L2. The reference
// adapter must project its own state with the same units and actor identities.
export function sourceSample(config,s,index,inputs,effective) {
  const {walker,driving}=s.game, m=s.taxi_mission.runtime, r=s.trams.runtime;
  return {version,index,...clocks(s),tick:tick(s),clock:s.progress.clock,rng:session(s),
    transit:s.random_streams.transit,entropy:s.random_streams.place_entropy,
    environment:config.environment,world:{map:config.map,start:config.start,profile:config.profile,
      money:s.progress.money,driving,taxi:s.taxi.state,destination:s.taxi.destination,
      metres:s.taxi.metres,job:m.id,served:m.tram_shift?.served??null,pay:m.pay,
      goal:s.satnav.goal?.point??null,arrivals:s.satnav.arrivals},
    actors:{walker:[walker.x,walker.y,walker.h],tram:r.vehicle,doors:r.passengers.doors,
      cab:s.taxi.agent?.id??null,initial:config.actors,
      traffic:digest(s.traffic.poses.map(a=>[a.id,a.class,a.transform.origin,a.h,a.loose])),
      trams:digest(r.actors.map(a=>[a.id,a.kind,a.speed]))},
    inputs,effective};
}
// The same read-only projection is available to an external baseline recorder.
export function requireStatus(s) {
  assert(s.random_streams?.session,'missing status.random_streams.session; capture metadata alone cannot support replay');
  verifySession(session(s));
}
export function initialProjection(s) {
  requireStatus(s);
  const w=s.game.walker;
  return {...clocks(s),clock:s.progress.clock,tick:tick(s),seeded:s.random_streams,
    walker:[w.x,w.y,w.h],money:s.progress.money,build:s.native_build,view:s.game.view,
    physics:s.physics.r2_requested,traffic:digest(s.traffic.poses),crowd:digest(s.crowd.state),
    trams:digest(s.trams.runtime.actors),mission:digest(s.taxi_mission.runtime),
    taxi:digest(s.taxi),installed:digest(s.physics.installed)};
}
export async function send(driver,cmd) {
  const result=await driver.call(cmd);
  assert(!result.error, String(result.error));
  // Save acknowledges the request with only { save }. Polling remains mandatory.
  if(cmd.op!=='save') return result;
  assert(result.save,'missing save acknowledgement');
  const status=await driver.call({op:'status'});
  assert(!status.error,String(status.error));
  return status;
}
export function routeRecord(route) {
  const bytes=Buffer.byteLength(JSON.stringify(route));
  assert(bytes<=2*1024*1024,'oversized route');
  return {bytes,sha256:digest(route)};
}
export function validate(config) {
  assert.equal(config.map,map);
  assert.equal(config.source,source);
  assert.equal(config.seed,11,'R1176 only supports city seed 11');
  assert(['taxi','tram','foot'].includes(config.pilot));
  assert(['L1','L2','L3','L4'].includes(config.level));
  for (const k of ['build','start','environment','actors','profile','scenario','clock'])
    assert(config[k] != null && config[k] !== '', 'missing ' + k);
  assert(Number.isFinite(config.clock));
  assert(['original','pilot'].includes(config.runner));
  assert(Array.isArray(config.suppressed));
  if(config.level==='L1') assert(config.suppressed.every(x=>typeof x==='string' && x.length));
  assert.equal(config.isolatedProfile,true,'requires a disposable isolated save profile');
  assert.equal(config.ordinaryStart,true);
  if(config.through) assert(config.replay);
  if(config.level==='L2') assert(!config.through || typeof config.through==='string');
  if(config.level!=='L1') assert.equal(config.suppressed.length,0);
  assert(config.level==='L2'||!config.replay);
}

// Adapter lifecycle, port ownership, map proof and game lock stay with integration.
export async function execute(config, driver, out, journey, baseline=null) {
  validate(config);
  assert.equal(config.runner,'pilot');
  if(config.replay) assert(baseline, 'missing replay receipt');
  const taxiPrefix=config.level==='L2' && config.pilot==='taxi' && (config.variant??'journey')==='journey';
  if(baseline) {
    assert.equal(config.level,'L2');
    assert.equal(baseline.config.level,'L2','need a matched uninterrupted single-step baseline');
    if(taxiPrefix) assertTaxiControl(baseline);
    assert.equal(baseline.version,version);
    assert.equal(baseline.traceVersion,traceVersion);
    assert.deepEqual(baseline.conditions,conditions(config));
    assert(!baseline.gaps.length && baseline.marks.length>0, 'incomplete replay baseline');
  }
  mkdirSync(out); // exclusive run directory, never overwrite a failed receipt
  // Only owned tram trials have a launch receipt. Keep monotonic timing out
  // of the deterministic mark, its digest and all replay comparisons.
  const ownerFile=join(out,'..','owner.json');
  const timedDoors=config.level==='L2' && config.pilot==='tram' && existsSync(ownerFile);
  const ownerStarted=timedDoors?JSON.parse(readFileSync(ownerFile,'utf8')).started:null;
  const doorTimes=[];
  const started=now(), inputs=[], effective=[], marks=[], gaps=[], stages=[];
  const ride=config.pilot==='taxi'?new RideObserver():null;
  const trace=new TraceCursor();
  let padHolds=0, batches=0;
  let s, first=null, setup=null, stage='initial', attempt=0, sim=0, sampled=0;
  const save=(file,v)=>writeFileSync(join(out,file),JSON.stringify(v)+'\n',{flag:'wx'});
  const log=(file,v)=>appendFileSync(join(out,file),JSON.stringify(v)+'\n');
  const summary={version,traceVersion,conditions:conditions(config),config,marks,gaps,stages,
    diagnostic:readme, outcome:unresolved,cause:unresolved, completed:false,journeyExercised:false};
  let beforeBoardingAt=null,checking=null,heldSince=null;
  const retryCosts={};
  function closeHold(at) {
    if(heldSince===null) return;
    retryCosts[heldSince.stage].wall_ms+=at-heldSince.at;
    heldSince=null;
  }
  if(taxiPrefix) Object.assign(summary,{taxiCheckpointVersion:taxiVersion,
    method:baseline?'known-start input replay':'uninterrupted control'});
  save('manifest.json',config);
  function stageAt(name) {
    stage=name;
    stages.push({name,...clocks(s),tick:tick(s),wall_ms:now()-started});
  }
  const mark=(name,state)=>{
    checking=name;
    trace.settled();
    assert(/^[a-zA-Z0-9_-]+$/.test(name));
    save(String(attempt++)+'-'+name+'.json',state);
    const cp=boundary(name,state,inputs,effective);
    const proof=taxiPrefix && (name==='initial'||name==='before-boarding')?taxiProof(name,state):null;
    if(proof) Object.assign(cp.groups,proof.groups);
    const entry={...cp,...clocks(state),worldTick:tick(state), clock:state.progress.clock,
      draws:session(state).draws, commands:inputs.length, batches, samples:effective.length};
    marks.push(entry);
    log('boundaries.jsonl',entry);
    if(timedDoors && (name==='before-fourth-doors'||name==='before-fifth-doors')){
      doorTimes.push(doorTime(entry,now()-started,ownerStarted,state.taxi_mission.runtime.run));
    }
    if(proof?.issues.length) {
      const expected=baseline?.marks[marks.length-1]?.groups;
      const changedGroups=expected?Object.keys(cp.groups).filter(k=>cp.groups[k]!==expected[k]):null;
      first={stage,tick:tick(state),boundary:name,issues:proof.issues,changedGroups};
      throw Error('unverified '+name+': '+proof.issues.join(', '));
    }
    if(baseline && marks.length<=baseline.marks.length)
      compareCheckpoint(entry,baseline.marks[marks.length-1]);
    if(taxiPrefix && name==='before-boarding') beforeBoardingAt=now()-started;
    checking=null;
  };
  async function tracedCall(cmd) {
    const stepping=cmd.op==='step'||cmd.op==='pad_step';
    const sentAt=now();
    if(taxiPrefix&&stepping) closeHold(sentAt);
    const prior=stepping && traceSnapshot(s);
    try { trace.before(cmd); }
    catch(error) {
      first={stage,tick:tick(s),command:cmd,observed:traceSnapshot(s),message:error.message,
        expected:error.expected,actual:error.actual};
      log('trace-divergence.jsonl',first);
      throw error;
    }
    const previous=s?.trams?.time && clocks(s);
    const before=previous?.worldSteps;
    const mutates=!['status','walk_route','capture'].includes(cmd.op);
    if(mutates) {
      const row={tick:before,cmd};
      log('commands.jsonl',row);
      if(baseline && marks.length<baseline.marks.length) assert.deepEqual(row,baseline.inputs[inputs.length], 'command divergence at '+before);
      inputs.push(row);
    }
    s=await send(driver,cmd);
    if((stage==='initial'||stage==='reload') && cmd.op==='status' && !ready(s)) return s;
    if(!stepping) requireStatus(s);
    if(stepping) {
      const b=s.batch;
      assert(Number.isInteger(b?.completed) && b.completed>=0 && b.completed<=cmd.count);
      if(taxiPrefix && b.completed===0) {
        (retryCosts[stage]??={zeroCompleted:0,wall_ms:0}).zeroCompleted++;
        heldSince={stage,at:sentAt};
      }
      if(cmd.op==='pad_step' && b.completed===0) {
        padHolds++;
        log('pad-holds.jsonl',{stage,cmd,reason:b.reason,previous,...clocks(s),
          effectiveFrames:effective.length,session:session(s),phase:s.taxi.state});
      }
      let rows;
      try {
        const batch=trace.accept(s,cmd,prior);
        rows=batch.rows;
        const record={command:inputs.length-1,offset:effective.length,...batch.record};
        if(taxiPrefix) record.taxiFrame=taxiFrame(s,stage);
        log('batch-trace.jsonl',record);
        if(baseline && marks.length<baseline.marks.length)
          compareBatch(record,baseline.batches[batches],batches);
        batches++;
      } catch(error) {
        first={stage,tick:before,command:cmd,prior,observed:traceSnapshot(s),
          observed_ms:now()-started,batch:batches,clock:s.progress.clock,
          difference:differentField(error.expected,error.actual),
          sample:error.traceIndex==null?null:effective.length+error.traceIndex,
          trace:s.batch.controls_draws_state,message:error.message,
          expected:error.expected,actual:error.actual};
        log('trace-divergence.jsonl',first);
        throw error;
      }
      sim+=rows.length;
      if(config.level==='L2' && rows.length) {
        assert.equal(rows.length,1);
        // Zero-completion attempts remain in the native replay log. They must
        // never become additional input edges in the semantic reference tape.
        const actions=sourceActions(inputs.slice(sampled));
        log('source.jsonl',sourceSample(config,s,sim,actions,rows[0].controls));
        sampled=inputs.length;
      }
      for(const row of rows) {
        const sample={index:effective.length, ...row};
        if(baseline && marks.length<baseline.marks.length) {
          const diff=firstDifference([baseline.effective[sample.index]],[sample]);
          if(diff) {
            first={...diff,index:sample.index,stage,tick:before,observed:traceSnapshot(s),
              observed_ms:now()-started,difference:differentField(baseline.effective[sample.index],sample)};
            log('effective.jsonl',sample);
            throw Error('effective input or RNG divergence at sample '+sample.index);
          }
        }
        effective.push(sample);
      }
      if(rows.length) appendFileSync(join(out,'effective.jsonl'),effective.slice(-rows.length).map(x=>JSON.stringify(x)).join('\n')+'\n');
    } else if(before!==undefined && tick(s)>before) {
      gaps.push({stage,op:cmd.op,before,after:tick(s),reason:'no per-step control trace'});
    }
    if(mutates) log('events.jsonl',{stage,op:cmd.op,wall_ms:now()-started,
      previous,...clocks(s),effectiveFrames:effective.length,
      tick:tick(s),clock:s.progress.clock,rng:session(s),completed:s.batch?.completed,
      reason:s.batch?.reason,phase:s.taxi.state,served:s.taxi_mission.runtime.tram_shift?.served});
    return s;
  }
  async function call(cmd) {
    const observed=await tracedCall(cmd);
    if((stage==='initial'||stage==='reload') && cmd.op==='status' && !ready(observed)) return observed;
    // Inspect every returned batch, including partial advances and pad replies.
    if(ride && observed.taxi?.state==='Riding' && observed.taxi.agent===null) {
      save('ownership-loss.json',observed);
      stageAt('riding-owner-loss');
      first={stage,tick:tick(observed),...clocks(observed),command:cmd,
        message:'Riding without a controlled cab'};
      const loss=summary.ownershipLoss=ride.loss(observed);
      try {
        await followLoss(loss,observed,cmd,tracedCall,(i,state)=>{
          if(i===0) save('first-after-loss.json',state);
          log('after-loss.jsonl',{attempt:i,...clocks(state),phase:state.taxi.state,
            completed:state.batch.completed,reason:state.batch.reason,session:session(state)});
        });
      } finally {
        save('loss-observations.json',loss);
      }
      summary.outcome=loss.outcome;
      summary.cause=loss.cause;
      throw Error(loss.freeExit?'free exit after cab loss, paid journey incomplete':
        'cab ownership lost, terminal outcome unresolved');
    }
    const crash=ride?.observe(s);
    if(crash) {
      summary.crash=crash;
      summary.outcome=crash.outcome;
      summary.cause=crash.cause;
      save('riding-crash.json',crash);
      stageAt('riding-crash');
      throw Error(crash.freeExit ? 'free crash exit before paid arrival' : 'crash exit or wallet mismatch');
    }
    return s;
  }
  async function step(input,count) {
    assert(Number.isSafeInteger(count)&&count>0);
    const until=now()+60000;
    while(count>0) {
      assert(now()<until,'held at '+tick(s));
      await call({op:'step',dt:1/60,count:Math.min(count,config.level==='L2'?1:12),input});
      count-=s.batch.completed;
      if(!s.batch.completed) {
        log('holds.jsonl',evidence(s));
        await sleep(100);
      }
    }
    return s;
  }
  async function poll(test,ms=15000) {
    const deadline=now()+ms;
    do {
      if(test(await call({op:'status'}))) return s;
      await sleep(40);
    } while(now()<deadline);
    throw Error('status deadline at '+stage);
  }
  async function shot(label,view) {
    await call({op:'view',view});
    if(driver.shot) await driver.shot(label,view,out);
    return call({op:'status'});
  }
  try {
    // Integration supplies one synchronized pre-input Status. Never poll for equality.
    if(taxiPrefix) await call({op:'status'});
    else await poll(ready,100000);
    summary.initial=initialProjection(s);
    if(baseline) assert.deepEqual(summary.initial,baseline.initial,'initial world differs');
    if(config.initial) assert.deepEqual(summary.initial,config.initial,'declared world differs');
    assert.equal(s.progress.clock,config.clock,'initial clock');
    assert.equal(s.native_build.commit,config.build);
    assert(!s.game.driving&&!s.game.boarding.play&&s.trams.runtime.vehicle==null);
    assert(s.physics.r2_requested && s.physics.r2_ready,'authentic R2 dependency missing');
    if(config.level==='L2') log('source.jsonl',sourceSample(config,s,0,[],{}));
    mark('initial',s);
    setup=now()-started;
    summary.receipt=await journey({call,step,mark,shot,poll,stage:stageAt,config,
      get current(){return s;}, recordWalkRoute:r=>{
        const proof=routeRecord(r);
        log('routes.jsonl',{...proof,route:r});
        return proof;
      }});
    mark('end',s);
    if(config.level==='L2') assert.equal(gaps.length,0,'untraced control frames in L2');
    if(baseline) {
      assert(marks.length>=baseline.marks.length);
      summary.prefixCheckedThrough=config.through??baseline.marks.at(-1).name;
      if(taxiPrefix) {
        assert.equal(marks.length,baseline.marks.length,'extra taxi boundary');
        assert.equal(batches,baseline.batches.length,'incomplete taxi batches');
        assert.equal(inputs.length,baseline.inputs.length,'incomplete taxi commands');
        assert.equal(effective.length,baseline.effective.length,'incomplete taxi frames');
        assert(beforeBoardingAt!==null,'before-boarding checkpoint not reached');
        assert.deepEqual(summary.receipt,baseline.receipt,'post-checkpoint taxi outcome differs');
        summary.continuationCheckedThrough='end';
      }
      assert.equal(gaps.length,0);
    }
    summary.completed=true;
    summary.journeyExercised=!summary.receipt?.variant;
    summary.outcome=normal;
    summary.cause=summary.receipt?.variant==='accident'?unresolved:null;
  } catch(error) {
    const rejectedAt=now()-started;
    if(s) save('failed-state.json',s);
    if(taxiPrefix && s && (stage==='initial'||checking!==null)) {
      const name=checking??'initial';
      const detail={boundary:name,observed_ms:rejectedAt,clock:s.progress?.clock,
        realFrames:s.trams?.time?.real_frames,worldSteps:s.trams?.time?.world_steps};
      try {
        if(baseline) detail.difference=boundaryDifference(baseline.readBoundary(name),s);
        if(!detail.difference && name==='initial') detail.difference=startupMismatch(s);
        if(!detail.difference && error.expected!==undefined)
          detail.difference=differentField(error.expected,error.actual);
      } catch(diagnosticError) { detail.diagnosticError=diagnosticError.message; }
      first={stage,tick:s.trams?.time?.world_steps,message:error.message,...detail,...first};
    }
    summary.firstDivergence=first??{stage,tick:s&&tick(s),command:inputs.at(-1),
      observed_ms:rejectedAt,difference:differentField(error.expected,error.actual),
      message:error.message,expected:error.expected,actual:error.actual};
    if(!summary.ownershipLoss && config.pilot==='taxi' && s?.taxi?.state==='Off' && s.taxi.note==='Your taxi had an accident on the way')
      summary.outcome=normal;
    summary.failure=error.stack;
    summary.nextCheck=summary.ownershipLoss?.nextCheck??summary.crash?.nextCheck??
      ('Reproduce '+stage+' against an uninterrupted trace with matching inputs and RNG');
    throw error;
  } finally {
    const total=now()-started;
    closeHold(started+total);
    summary.metrics={padHolds,batches,effectiveFrames:effective.length,
      finalTime:s?.trams?.time?clocks(s):null,setup_ms:setup,runtime_ms:setup===null?null:total-setup,
      wall_ms:total,completedSteps:sim,commands:inputs.length,checkpoints:marks.length};
    if(taxiPrefix) Object.assign(summary.metrics,{
      retryCosts,to_before_boarding_ms:beforeBoardingAt===null?null:beforeBoardingAt-setup,
      continuation_ms:beforeBoardingAt===null?null:total-beforeBoardingAt});
    save('result.json',summary);
    if(doorTimes.length) save('door-times.json',doorTimes);
  }
  return summary;
}
export function conditions(c) {
  const {level,replay,runner,through,initial,...common}=c;
  return common;
}
