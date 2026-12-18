import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {diagnoseAttempt,classifyAttempt} from './taxi-attempt.mjs';

const root=process.env.SOP_R1191A;
const dir=name=>root&&join(root,name);
const control=dir('platprefcontrol-1797633840085'),replay=dir('platprefreplay-1797634102722');
const ultra=dir('platultracontrol-1797634308770');

test('Auto control completes, replay holds the same input without consuming an effective row',{skip:!root},()=>{
  const r=diagnoseAttempt(replay,control);
  assert.equal(r.diagnosticOnly,true);
  assert.equal(r.classification,'retained-r2');
  assert.equal(r.batch,1696);
  assert.equal(r.paired.matchedBatches,1696);
  assert.equal(r.paired.matchedEffective,1683);
  assert.equal(r.observed.wait,'actual_source_tile_parking');
  assert.deepEqual(r.observed.rng,r.lastAccepted.rng);
  assert.equal(r.observed.pending.steps,4);
  assert.equal(r.sync.pending_input,true);
  assert.equal(r.observed.completed,0);
  assert.equal(r.paired.expected.completed,1);
  assert.deepEqual(r.paired.firstDifference,{field:'worldSteps',expected:1744,actual:1740});
  assert.equal(r.rideRetryTotals.zeroCompleted,1);
  assert.equal(r.contacts.pending,false);
  assert.throws(()=>diagnoseAttempt(replay),/control/);
});

test('Ultra standalone rejection retains completed RNG row and contradictory service wait',{skip:!root},()=>{
  const r=diagnoseAttempt(ultra);
  assert.equal(r.diagnosticOnly,true);
  assert.equal(r.paired,null);
  assert.equal(r.classification,'completed-with-contradictory-retirement-wait');
  assert.equal(r.batch,5151);
  assert.equal(r.lastAccepted.realFrames,5115);
  assert.equal(r.lastAccepted.rng.draws,6338431);
  assert.equal(r.prior.rng.draws,6339446);
  assert.equal(r.priorSync.pending_input,true);
  assert.equal(r.sync.pending_input,false);
  assert.equal(r.observed.worldSteps,6111);
  assert.equal(r.observed.completed,1);
  assert.equal(r.observed.wait,r.prior.wait);
  assert.equal(r.observed.rng.draws,6339450);
  assert.equal(r.trace[0][2],r.observed.rng.state);
  assert.deepEqual(r.priorPopulationScope,[1,6111]);
  assert.equal(r.consumerScope,null);
  assert.equal(r.rideRetryTotals.zeroCompleted,21);
});

test('missing owner, contacts, wait or contradictory RNG never establish a hold or stale wait',{skip:!root},()=>{
  for(const path of [replay,ultra]) {
    const read=n=>JSON.parse(readFileSync(join(path,'trial',n+'.json'),'utf8'));
    const prior=read('result').firstDivergence.prior;
    for(const mutate of [
      s=>delete s.replay_checkpoint.input_owner,
      s=>s.replay_checkpoint.pending_input=!s.replay_checkpoint.pending_input,
      s=>delete s.physics.r2.pending_contacts,
      s=>delete s.physics.r2_consumer_wait,
      s=>s.random_streams.session.state++,
      s=>s.physics.scene.steps++
    ]) {
      const s=read('failed-state');
      mutate(s);
      assert.throws(()=>classifyAttempt(s,prior));
    }
  }
});
