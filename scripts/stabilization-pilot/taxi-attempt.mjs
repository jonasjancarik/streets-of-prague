// Frozen L2 failures only. A legitimate hold can still break replay equivalence.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {inspectBatch,traceSnapshot} from './trace.mjs';
import {differentField} from './taxi-checkpoint.mjs';

const read=(dir,file)=>readFileSync(join(dir,'trial',file),'utf8');
const json=(dir,name)=>JSON.parse(read(dir,name+'.json'));
const tape=(dir,name)=>read(dir,name+'.jsonl').trimEnd().split('\n').map(line=>JSON.parse(line));
const integer=n=>Number.isSafeInteger(n)&&n>=0;
const retirement='actual_source_loose_original_retirement';
function boundary(x) {
  const {worldSteps,realFrames,sceneSteps,epoch,rng,wait,held,pending,completed,reason}=x;
  return {worldSteps,realFrames,sceneSteps,epoch,rng,wait,held,pending,completed,reason};
}

export function classifyAttempt(s,prior) {
  const x=traceSnapshot(s),h=s.replay_checkpoint,p=s.physics;
  assert(h?.epoch===x.epoch&&integer(x.epoch)&&p.epoch===x.epoch&&h.world_steps===x.worldSteps&&
    h.real_frames===x.realFrames&&h.session_draws===x.rng?.draws&&typeof h.input_owner==='string'&&
    h.input_owner.length&&typeof h.pending_input==='boolean'&&h.pending_input===(x.pending!==null)&&
    typeof x.wait==='string'&&x.wait.length&&x.requested===1,'missing or contradictory attempt evidence');
  assert(Array.isArray(p.r2?.contacts)&&p.r2.contacts.every(c=>typeof c.already_solved==='boolean')&&
    typeof p.r2.pending_contacts==='boolean'&&integer(p.r2.pending_knock_confirmation),'missing contacts');
  let checked;
  try { checked=inspectBatch(s,prior); }
  catch(error) {
    // Identify this contradiction only after the normal RNG and frame checks ran.
    if(error.message!=='prefix without pending frame'||x.pending!==null||x.held!==false||
      x.completed!==1||x.reason!=='complete'||x.wait!==retirement||prior.wait!==x.wait||
      prior.pending?.steps!==1||prior.pending.completed!==0||prior.completed!==0||
      x.worldSteps!==prior.worldSteps+1||x.sceneSteps!==x.worldSteps||prior.sceneSteps!==x.sceneSteps||
      x.retirement?.removal?.scene_step!==x.sceneSteps||x.retirement.removal.epoch!==x.epoch) throw error;
    assert.deepEqual(x.retirement.removal,prior.retirement.removal);
    assert.deepEqual(prior.population?.scope,[x.epoch,x.sceneSteps]);
    assert.deepEqual(x.population?.people,[x.epoch,x.sceneSteps]);
    assert(x.population.scope===null&&x.population.contacts===x.sceneSteps&&
      x.population.pending===false&&x.tramHold===null&&p.r2.active===true&&
      !p.r2.pending_contacts&&p.r2.pending_knock_confirmation===0,'unresolved service evidence');
    return 'completed-with-contradictory-retirement-wait';
  }
  assert(x.wait==='actual_source_tile_parking'&&x.pending&&x.completed===0&&x.reason==='preparing'&&checked.prefix&&x.held,
    'not a proven retained attempt');
  return 'retained-'+checked.prefix;
}

export function diagnoseAttempt(failed,control) {
  const {replay,through,...manifest}=json(failed,'manifest');
  assert(manifest.level==='L2'&&manifest.pilot==='taxi'&&manifest.environment&&
    replay===Boolean(control),'need same-environment control only for replay');
  if(control) {
    assert.deepEqual(json(control,'manifest'),{...manifest,replay:false},'different control conditions');
    assert.equal(json(control,'result').completed,true);
  }
  const result=json(failed,'result'),d=result.firstDivergence,s=json(failed,'failed-state');
  assert(result.completed===false&&d?.stage==='ride'&&integer(d.batch)&&d.batch>0);
  const rows=tape(failed,'batch-trace'),commands=tape(failed,'commands'),effective=tape(failed,'effective');
  const current=traceSnapshot(s),prior=rows[d.batch-1],cmd=commands.at(-1),index=commands.length-1;
  assert.deepEqual(current,d.observed);
  assert.deepEqual(cmd,{tick:d.tick,cmd:d.command});
  assert.equal(prior.command,index-1);
  for(const [k,v] of Object.entries(d.prior)) assert.deepEqual(prior[k],v,k);
  assert.deepEqual(prior.taxiFrame.sync.pending_input,prior.pending!==null);
  assert.deepEqual(current.rng.seed,manifest.seed);
  assert.deepEqual(s.batch.controls_draws_state,d.trace);
  assert.equal(prior.realFrames,d.prior.realFrames);
  assert.equal(prior.worldSteps,d.tick);
  if(prior.pending) assert.deepEqual(commands.at(-2),cmd,'changed pending command');
  const classification=classifyAttempt(s,d.prior);
  const settled=rows.slice(0,d.batch).findLast(row=>row.completed===1);
  assert.equal(settled.realFrames,effective.length);
  assert.deepEqual(settled.lastCompleted.rng,effective.at(-1).rng);
  let paired=null;
  if(control) {
    const expected=tape(control,'batch-trace'),actual=rows[d.batch],wanted=expected[d.batch];
    assert.equal(rows.length,d.batch+1);
    assert.deepEqual(rows.slice(0,d.batch),expected.slice(0,d.batch),'earlier batch difference');
    assert.deepEqual(commands,tape(control,'commands').slice(0,commands.length),'earlier command difference');
    assert.deepEqual(effective,tape(control,'effective').slice(0,effective.length),'earlier effective difference');
    for(const [k,v] of Object.entries(current)) assert.deepEqual(actual[k],v,k);
    assert.equal(actual.command,index);
    assert.equal(wanted.command,index);
    assert.equal(wanted.completed,1);
    assert.equal(actual.completed,0);
    paired={firstDifference:differentField(wanted,actual),expected:boundary(wanted),
      matchedBatches:d.batch,matchedEffective:effective.length};
  } else {
    assert.equal(rows.length,d.batch);
    assert.equal(prior.prefix,'original-retirement');
    assert.equal(d.message,'prefix without pending frame');
  }
  const r=s.physics.r2;
  return {diagnosticOnly:true,classification,environment:manifest.environment,paired,
    batch:d.batch,commandIndex:index,command:cmd,observed_ms:d.observed_ms,
    lastAccepted:boundary(settled),prior:boundary(prior),observed:boundary(current),
    priorSync:prior.taxiFrame.sync,sync:s.replay_checkpoint,priorPopulationScope:prior.population?.scope,consumerScope:current.population?.scope,
    peopleScope:current.population?.people,
    retirement:current.retirement?.removal,trace:s.batch.controls_draws_state,
    contacts:{count:r.contacts.length,alreadySolved:r.contacts.filter(c=>c.already_solved).length,
      pending:r.pending_contacts,pendingKnock:r.pending_knock_confirmation,
      acknowledgedEpochStep:'unobserved in R1191A'},
    rideRetryTotals:result.metrics.retryCosts?.ride??null,
    failureAttemptBatchWallMs:s.batch.wall_ms??null,
    individualRetryWallMs:'not separately recorded',trialWallMs:result.metrics.wall_ms};
}

if(import.meta.main) {
  assert([3,4].includes(process.argv.length),'usage: node taxi-attempt.mjs failed-directory [same-control-directory]');
  console.log(JSON.stringify(diagnoseAttempt(...process.argv.slice(2)),null,2));
  process.exitCode=1; // Both receipts are failures.
}
