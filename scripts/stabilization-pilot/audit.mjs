// Run independent checks on preserved evidence without promoting a partial journey.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { clocks, crashEvidence, ownershipLoss, lossSample } from './meter.mjs';
import { requireStatus } from './session.mjs';
import { TraceCursor, inspectBatch, traceSnapshot } from './trace.mjs';
import { traceRows } from './oracle.mjs';
import { verifySession } from '../rust-replay-checkpoint.mjs';
import { observeTramShift } from '../rust-tram-shift-check.mjs';
import { approach, distance, evidence, tick, normal, unresolved, source, map, version } from './oracle.mjs';

export function audit(kind,dir,paired) {
  const read=name=>JSON.parse(readFileSync(join(dir,name+'.json'),'utf8'));
  const last=read('last'), result=read('result');
  assert(read('beta-launch').map.includes(map),'receipt map does not match beta');
  assert(result.error,'expected a preserved failed receipt');
  const base={version,kind,dir,level:'L1 offline analysis of incomplete integrated attempt',
    source,map,build:last.native_build.commit,tick:tick(last),clock:last.progress.clock,
    originalWallMs:result.elapsed,setupMs:null,matchedReplay:false,qualification:false,
    actualRng:last.random_streams??null,draws:last.settings.graphics.population.random_draws,
    controlsComplete:false,receipt:result.error.split('\n')[0]};
  if(kind==='scopetram') {
    const trial=read('trial/result'),failed=read('trial/failed-state');
    const {prior,command,stage}=trial.firstDivergence;
    assert.equal(stage,'fifth-approach');
    assert.equal(trial.completed,false);
    assert.equal(failed.native_build.commit,base.build);
    assert.equal(trial.config.build,base.build);
    assert.equal(trial.config.source,source);
    assert.equal(trial.config.map,map);
    const lines=name=>readFileSync(join(dir,'trial',name+'.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const batches=lines('batch-trace'),commands=lines('commands');
    const start=batches.findIndex(x=>x.sceneSteps===prior.sceneSteps && x.epoch===prior.epoch);
    assert(start>0);
    const holds=batches.slice(start);
    const {command:index,offset,prefix,lastCompleted,...previous}=holds.at(-1);
    assert.deepEqual(previous,prior);
    assert.equal(commands.length,index+2);
    assert.deepEqual(commands.at(-1),{tick:prior.worldSteps,cmd:command});
    for(const [i,x] of holds.entries()) {
      assert.equal(x.prefix,'refuse');
      assert.equal(x.wait,'actual_refuse_source_prefix');
      assert.equal(x.command,holds[0].command+i);
      assert.equal(x.sceneSteps,prior.sceneSteps);
      assert.deepEqual(x.refuseScope,[prior.epoch,prior.sceneSteps]);
      assert.deepEqual(x.stamps,{refuse:prior.sceneSteps,medical:null,fire:null});
      assert.deepEqual(x.rng,prior.rng);
      assert.deepEqual(x.pending,prior.pending);
      assert.deepEqual(commands[x.command].cmd,{...command,count:x.completed+1});
      if(i) assert.equal(x.completed,0);
    }
    const completed=holds[0].lastCompleted,effective=lines('effective');
    assert.equal(effective.length,offset);
    assert.equal(completed.realFrames,prior.realFrames);
    assert.equal(completed.worldSteps,prior.worldSteps);
    assert.deepEqual(completed.rng,effective.at(-1).rng);
    verifySession(completed.rng);
    assert.equal(completed.rng.seed,prior.rng.seed);
    assert(completed.rng.draws<=prior.rng.draws);
    const {record}=new TraceCursor().accept(failed,command,prior);
    assert.equal(record.prefix,'crowd-place');
    assert.equal(record.lastCompleted,null);
    const offer=read('trial/4-tram-shift-source-offer'),m=offer.taxi_mission.runtime;
    const shift={before:{money:offer.progress.money,done:m.progress.tram_done,
      taxi_done:m.progress.done,earned:m.progress.earned,failed:m.progress.failed,
      standing:offer.taxi_mission.progress},stops:[],paid:0,
      run:read('trial/5-tram-shift-stop-1').taxi_mission.runtime.run};
    for(const [i,n] of [5,6,7,9].entries())
      assert.equal(observeTramShift(shift,read('trial/'+n+'-tram-shift-stop-'+(i+1))),false);
    assert(failed.trams.runtime.driving);
    assert.equal(observeTramShift(shift,failed),false);
    assert.equal(shift.stops.length,4);
    return {...base,stage,command,outcome:'test defect',cause:'test defect',
      underlyingHold:unresolved,exercised:'manual takeover and four closures',stops:shift.stops,
      accrued:shift.paid,scope:record.refuseScope,refuseObservations:holds.length,
      completed,refuse:prior.rng,population:record.rng,
      next:'repeat unchanged fifth approach through scope release, final closure, payout and reload'};
  }
  if(kind==='towtram') {
    const trial=read('trial/result'),failed=read('trial/failed-state');
    const {prior,command,stage}=trial.firstDivergence;
    assert.equal(stage,'manual-stops');
    assert.match(result.error,/unproven retained service/);
    assert.equal(trial.completed,false);
    assert.equal(failed.native_build.commit,base.build);
    assert.equal(trial.config.build,base.build);
    const batch=new TraceCursor().accept(failed,command,prior);
    const {prefix,retirement,lastCompleted,rng}=batch.record;
    assert.equal(prefix,'original-retirement');
    assert.equal(retirement.removal.cause,'towed');
    assert.equal(batch.rows.length,1);
    const offer=read('trial/4-tram-shift-source-offer'),m=offer.taxi_mission.runtime;
    const first=read('trial/5-tram-shift-stop-1'),second=read('trial/6-tram-shift-stop-2');
    const shift={before:{money:offer.progress.money,done:m.progress.tram_done,
      taxi_done:m.progress.done,earned:m.progress.earned,failed:m.progress.failed,
      standing:offer.taxi_mission.progress},stops:[],paid:0,run:first.taxi_mission.runtime.run};
    for(const v of [first,second,failed]) {
      assert.equal(v.trams.runtime.driving,true);
      assert.equal(observeTramShift(shift,v),false);
    }
    assert.equal(shift.stops.length,2);
    assert.equal(second.player_vehicle.original_present,true);
    assert.equal(second.physics.r2.original_present,true);
    assert.equal(second.traffic.state.original_removal,null);
    assert.equal(second.physics.scene.epoch,retirement.removal.epoch);
    assert(tick(second)<lastCompleted.worldSteps);
    return {...base,stage,command,outcome:'test defect',cause:'test defect',
      gameplay:normal,exercised:'manual takeover and two closures',stops:shift.stops,
      accrued:shift.paid,lastCompleted,pending:rng,retirement,
      next:'repeat unchanged input through population release, five closures, payout and reload'};
  }
  if(kind==='jiripilot') {
    const trial=read('trial/result'),failed=read('trial/failed-state'),called=read('trial/1-called');
    const {prior,command,stage}=trial.firstDivergence;
    assert.equal(stage,'pickup');
    assert.match(result.error,/unproven retained frame/);
    assert.equal(trial.completed,false);
    assert.equal(failed.native_build.commit,base.build);
    assert.equal(trial.config.build,base.build);
    const lines=name=>readFileSync(join(dir,'trial',name+'.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const {command:index,offset,prefix,lastCompleted,...previous}=lines('batch-trace').at(-1);
    const commands=lines('commands');
    assert.deepEqual(previous,prior);
    assert.equal(prefix,'r2');
    assert.equal(prior.held,true);
    assert.equal(prior.sceneSteps,prior.worldSteps);
    assert.deepEqual(lastCompleted.rng,prior.rng);
    assert.equal(offset+prior.completed,prior.realFrames);
    assert.deepEqual(commands[index].cmd,command);
    assert.deepEqual(commands[index+1],{tick:prior.worldSteps,cmd:command});
    const batch=new TraceCursor().accept(failed,command,prior);
    assert.equal(batch.record.prefix,'fire');
    assert.equal(batch.record.lastCompleted,null);
    assert.equal(batch.record.worldSteps,prior.worldSteps);
    assert.deepEqual(batch.record.pending,prior.pending);
    assert.deepEqual(batch.record.rng,prior.rng);
    assert.equal(called.taxi.state,'Coming');
    assert.equal(failed.taxi.state,'Coming');
    assert.deepEqual(failed.taxi.agent.id,called.taxi.agent.id);
    return {...base,stage,command,outcome:'test defect',cause:unresolved,
      exercised:'incoming cab before boarding',id:failed.taxi.agent.id,
      from:prior.wait,lastCompleted,owner:batch.record.responders,
      pending:batch.record.rng,next:'repeat unchanged held input through release and full paid trip'};
  }
  if(kind==='crowdtram') {
    const trial=read('trial/result'),failed=read('trial/failed-state');
    const {prior,command,stage}=trial.firstDivergence;
    assert.equal(stage,'manual-stops');
    assert.match(result.error,/unproven retained service/);
    assert.equal(trial.completed,false);
    assert.equal(failed.native_build.commit,base.build);
    assert.equal(trial.config.build,base.build);
    const {record}=new TraceCursor().accept(failed,command,prior);
    assert.equal(record.prefix,'crowd-place');
    assert.equal(failed.trams.runtime.driving,true);
    const shift=failed.taxi_mission.runtime.tram_shift;
    assert.equal(shift.served,0);
    assert.equal(shift.open,true);
    const batches=readFileSync(join(dir,'trial/batch-trace.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    assert.deepEqual(batches.at(-1).rng,prior.rng);
    assert.equal(batches.at(-1).realFrames,prior.realFrames);
    const patrolHolds=batches.filter(x=>x.prefix==='police-patrol').length;
    assert(patrolHolds>0);
    return {...base,stage,command,outcome:'test defect',cause:unresolved,
      exercised:'manual takeover before first closure',shift,patrolHolds,
      owner:record.population,lastCompleted:record.lastCompleted,pending:record.rng,
      next:'verify same-input continuation through five closures, payout and reload'};
  }
  if(kind==='pilottram') {
    // R1180A. Separate original run, never a continuation of the failed pilot.
    const trial=read('trial/result'), failed=read('trial/failed-state');
    const {prior,command,stage}=trial.firstDivergence;
    assert.match(result.error,/unproven retained service/);
    assert.equal(trial.completed,false);
    assert.equal(failed.native_build.commit,base.build);
    assert.equal(trial.config.build,base.build);
    const {rows,record}=new TraceCursor().accept(failed,command,prior);
    assert.equal(record.prefix,'police-patrol');
    const lines=file=>readFileSync(file,'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const effective=lines(join(dir,'trial/effective.jsonl'));
    assert.equal(effective.length,prior.realFrames);
    assert.deepEqual(effective.at(-1).rng,prior.rng);
    const pilot=[...effective,...rows].map(({controls,rng})=>[controls,rng.draws,rng.state]);
    assert.equal(pilot.length,242);
    const original=name=>JSON.parse(readFileSync(join(paired,name+'.json'),'utf8'));
    const comparison=original('comparison');
    assert.deepEqual(comparison.config,{...trial.config,runner:'original'});
    assert.equal(comparison.completed,true);
    const batches=lines(join(paired,'controls.jsonl'));
    const at=batches.findIndex(x=>x.tick===pilot.length);
    assert(at>=0);
    const originalRows=batches.slice(0,at+1).flatMap(x=>x.rows);
    assert.equal(originalRows.length,pilot.length);
    pilot.forEach((row,i)=>assert.deepEqual(row,originalRows[i],'first different completed frame '+(i+1)));
    const {op,...input}=command;
    assert.equal(op,'step');
    for(const batch of batches.slice(at,at+2)) {
      assert.deepEqual(batch.input,input);
      assert.deepEqual(batch.status,record.rng);
    }
    assert.equal(batches[at+1].rows.length,0);
    const resumed=batches[at+2];
    assert.deepEqual(resumed.input,input);
    assert.equal(resumed.tick,pilot.length+resumed.rows.length);
    assert(resumed.rows[0][1]>=record.rng.draws);
    const receipt=original('receipt'),before=original('before-takeover');
    assert.equal(receipt.completed,true);
    assert.equal(new Set(receipt.stops.map(s=>s.name)).size,5);
    assert.equal(receipt.paid,444);
    for(const name of ['saved','reloaded']) {
      const s=original(name);
      assert.equal(s.progress.money,before.progress.money+receipt.paid);
      assert.equal(s.taxi_mission.runtime.progress.tram_done,1);
      assert.equal(s.taxi_mission.runtime.progress.earned,receipt.paid);
      assert.equal(s.taxi_mission.runtime.run,null);
    }
    return {...base,stage,command,outcome:'test defect',cause:unresolved,
      exercised:'scheduled service before takeover',owner:record.police,
      lastCompleted:record.lastCompleted,pending:record.rng,matchedRows:pilot.length,
      originalOnly:{paired,nextRow:resumed.rows[0],paid:receipt.paid,reloaded:true},
      next:'repeat pilot uninterrupted through takeover, five closures, payout and reload'};
  }
  if(kind==='pilotloss'||kind==='lostcab') {
    // All observations must belong to this receipt. Never fill gaps from a
    // different build, even if an actor number and world step happen to agree.
    const pilot=kind==='pilotloss';
    const previous=read(pilot?'trial/5-destination':'choice-state');
    const loss=read(pilot?'trial/failed-state':'ownership-loss');
    const kerb=read(pilot?'trial/2-kerb':'kerb-state');
    const check=s=>{
      assert.equal(s.native_build.commit,last.native_build.commit);
      assert.equal(s.random_streams.place_entropy,loss.random_streams.place_entropy);
      requireStatus(s);
    };
    [previous,loss,kerb].forEach(check);
    assert.deepEqual(kerb.taxi.agent.id,previous.taxi.agent.id);
    assert.equal(previous.taxi.destination,0);
    const report=ownershipLoss(previous,loss,kerb.progress.money);
    assert(report.loss.loose && report.before.controlled && !report.loss.controlled);
    if(pilot) {
      assert.match(result.error,/null .*id/);
      assert.deepEqual(loss,last);
    } else {
      const first=read('first-off'),post=read('post-loss');
      const held=inspectBatch(first,traceSnapshot(loss));
      assert.equal(held.prefix,'r2');
      assert.equal(held.rows.length,0);
      [first,post].forEach(s=>{check(s);lossSample(report,s);});
      assert(first.trams.time.pending && !post.trams.time.pending && report.freeExit);
    }
    return {...base,level:'L1',exercised:'riding with selected destination, no payment',
      testFailure:pilot?'test defect':null,id:report.id,observedLoss:clocks(loss),
      lossRng:report.loss.rng,contacts:report.loss.contacts?.map(c=>c.key),
      following:report.following.map(s=>[s.worldSteps,s.realFrames,s.held,s.taxi.state]),
      outcome:report.outcome,cause:report.cause,freeExitObserved:report.freeExit,
      paidJourney:false,next:report.nextCheck};
  }
  if(kind==='pilottaxi') {
    const lines=file=>readFileSync(join(dir,'trial',file+'.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const failed=read('trial/failed-state'), prior=lines('events').at(-1);
    const tape=lines('effective'), command=lines('commands').at(-1);
    assert.deepEqual(failed,last);
    assert.equal(command.tick,prior.tick);
    assert.equal(command.cmd.count,last.batch.requested);
    assert.equal(prior.tick,353);
    assert.equal(tape.length,353);
    assert.deepEqual(prior.rng,tape.at(-1).rng);
    const {rows,prefix,snapshot}=inspectBatch(last);
    assert.equal(prefix,'refuse');
    assert.equal(prior.tick+rows.length,snapshot.realFrames);
    assert.equal(snapshot.worldSteps,363);
    assert.equal(snapshot.sceneSteps,364);
    assert.equal(snapshot.requested,12);
    assert.equal(rows.length,10);
    assert.equal(last.taxi.state,'Coming');
    const divergence=read('trial/result').firstDivergence;
    assert.deepEqual(divergence.actual,rows.at(-1).rng);
    assert.deepEqual(divergence.expected,snapshot.rng);
    return {...base,level:'L1',outcome:'test defect',cause:'test defect',holdCause:unresolved,
      exercised:'incoming cab only',command,prior:prior.rng,completed:rows.length,
      lastCompleted:rows.at(-1).rng,retained:snapshot,
      next:'resume the identical control, compare the next completed frame and the independent status'};
  }
  if(kind==='meterletna') {
    requireStatus(last);
    assert.match(result.error,/pad event not advanced/);
    assert.equal(last.batch.requested,1);
    assert.equal(last.batch.completed,0);
    assert.equal(last.batch.reason,'preparing');
    assert.deepEqual(traceRows(last),[]);
    assert.equal(last.taxi.state,'Coming');
    return {...base,...clocks(last),outcome:'test defect',cause:'test defect',
      holdCause:unresolved,reason:last.batch.reason,completed:last.batch.completed,
      agent:last.taxi.agent.id,exercised:'booking press only',
      next:'retry unchanged pad sample until completed before release'};
  }
  if(kind==='letnaretry') {
    requireStatus(last);
    assert.match(result.error,/null .*fare/);
    const previous=read('choice'),pre=read('replay-approach');
    assert.equal(pre.taxi.state,'Waiting');
    assert.equal(previous.taxi.destination,0);
    assert.deepEqual(previous.taxi.agent.id,pre.taxi.agent.id);
    const crash=crashEvidence(previous,last,pre.progress.money);
    assert(crash.freeExit && crash.lost);
    const holds=readFileSync(join(dir,'pad-holds.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const prior=read('preboard');
    assert.equal(prior.effective.length,clocks(read('approach')).realFrames);
    return {...base,...clocks(last),exercised:'boarded and chose destination, no paid arrival',
      testFailure:'test defect',outcome:crash.outcome,cause:crash.cause,
      id:crash.id,previous:clocks(previous),freeExit:crash.freeExit,
      loose:!!crash.after.loose,contacts:crash.after.contacts?.map(c=>c.key),
      tracedFrames:prior.effective.length,holds:holds.map(h=>[h.tick,h.fields.buttons,h.reason]),
      next:crash.nextCheck};
  }
  if(kind==='meterwait') {
    const s=read('kerb'), w=s.game.walker, agent=s.taxi.agent;
    assert.equal(s.taxi.state,'Waiting');
    assert.equal(s.game.view,'eye');
    assert.equal(agent.stop_edge,agent.route_edge);
    assert(agent.final && agent.left<2 && agent.speed<.5);
    const bearing=Math.atan2(agent.y-w.y,agent.x-w.x);
    const step=readFileSync(join(dir,'timeline.jsonl'),'utf8').trim().split(/\r?\n/)
      .map(JSON.parse).find(x=>x.label==='step' && x.tick>tick(s));
    assert(step);
    const [x,y]=step.position;
    const projected=(x-w.x)*(agent.x-w.x)+(y-w.y)*(agent.y-w.y);
    assert(projected<0,'first observed displacement was not away');
    return {...base,outcome:'test defect',cause:'test defect',exercised:'kerb only',
      edge:agent.stop_edge,station:agent.station,left:agent.left,before:tick(s),after:step.tick,
      bearing,heading:w.h,approach:approach(s),initial:distance(w,agent),
      final:distance(last.game.walker,last.taxi.agent),
      next:'ce295e034 main.ts eye-relative controls, replay approach and interact under 7 m'};
  }
  if(kind==='meterpointer') {
    const frames=readFileSync(join(dir,'queue.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
    const i=frames.findIndex(x=>!x.agent);
    assert(i>0);
    const {agent,tick:before}=frames[i-1];
    const same=x=>x?.slot===agent.id.slot && x.generation===agent.id.generation;
    assert.equal(last.taxi.state,'Off');
    assert.equal(last.taxi.note,'Your taxi had an accident on the way');
    assert(last.motion.poses.some(p=>p.loose && same(p.id)));
    assert(!last.traffic.poses.some(p=>same(p.id)));
    const contact=last.physics.r2.contacts.find(x=>same(x.source));
    return {...base,outcome:normal,cause:unresolved,before,after:frames[i].tick,
      edge:agent.stop_edge,station:agent.stop_station,id:agent.id,contact:contact?.key,
      exercised:'incoming cab lost',next:'trace per-tick impact and removal, repeat original queue separately'};
  }
  assert.equal(kind,'castlerun');
  const offer=read('tram-shift-source-offer'), m=offer.taxi_mission.runtime;
  const state={before:{money:offer.progress.money,done:m.progress.tram_done,
    taxi_done:m.progress.done,earned:m.progress.earned,failed:m.progress.failed,
    standing:offer.taxi_mission.progress},stops:[],paid:0,run:read('tram-shift-stop-1').taxi_mission.runtime.run};
  const closures=[];
  for(let i=1;i<=4;i++) {
    const s=read('tram-shift-stop-'+i);
    assert.equal(observeTramShift(state,s),false);
    assert.equal(state.stops.length,i);
    closures.push({tick:tick(s),...state.stops.at(-1),accrued:state.paid});
  }
  assert.equal(observeTramShift(state,last),false);
  assert.equal(state.stops.length,4);
  const sealed=readFileSync(join(dir,'sealed.jsonl'),'utf8').trim().split(/\r?\n/).map(JSON.parse);
  const holds=sealed.filter(x=>x.tick===tick(last));
  const missing=evidence(last).missing;
  assert(holds.length>1 && missing.length);
  assert(!last.physics.ready && last.physics.held_source_prefix);
  return {...base,outcome:'confirmed game defect',cause:unresolved,exercised:'four closures',
    closures,missing,holdSamples:holds.length,holdMs:holds.at(-1).now-holds[0].now,
    streamingMissing:last.streaming.required_missing, next:'trace first required ticket through Scene installation and prefix release'};
}

if(process.argv[1] && import.meta.url===pathToFileURL(resolve(process.argv[1])).href)
  console.log(JSON.stringify(audit(process.argv[2],process.argv[3],process.argv[4]),null,2));
