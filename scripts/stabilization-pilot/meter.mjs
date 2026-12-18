import assert from 'node:assert/strict';
import { isDeepStrictEqual as same } from 'node:util';
import { setTimeout as sleep } from 'node:timers/promises';
import { verifySession } from '../rust-replay-checkpoint.mjs';
import { normal, unresolved } from './oracle.mjs';

export const crashNote = 'The taxi crashed. You got out. The ride was free';

export function clocks(s) {
  const {world_steps,real_frames}=s.trams.time;
  assert([world_steps,real_frames].every(n=>Number.isSafeInteger(n)&&n>=0));
  return {worldSteps:world_steps,realFrames:real_frames};
}

// A held input may already have changed menus or started the order. The same
// sample has to finish before sending its release or another button edge.
export async function padSample(call,buttons,wait=sleep) {
  const cmd={op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],
    buttons,triggers:[0,0],count:1};
  const until=performance.now()+60000;
  for(let attempt=0;attempt<600 && performance.now()<until;attempt++) {
    const s=await call(cmd);
    if(s.batch.completed===1) return;
    assert.equal(s.batch.completed,0,'invalid single pad completion');
    assert(['preparing','ground'].includes(s.batch.reason),'unexpected pad hold '+s.batch.reason);
    await wait(100);
  }
  throw Error('pad step held for buttons '+buttons);
}

function actorEvidence(s,id) {
  const actor=p=>same(p.id,id);
  const traffic=s.traffic?.poses;
  return {
    ...clocks(s), clock:s.progress?.clock??null, money:s.progress?.money??null,
    rng:s.random_streams?.session, taxi:s.taxi,
    controlled:traffic?.find(actor)??null, trafficObserved:Array.isArray(traffic),
    loose:s.motion?.poses?.find(p=>actor(p)&&p.loose)??null,
    contacts:s.physics?.r2?.contacts?.filter(c=>same(c.source,id))??null,
  };
}

// ce295e034 taxi.ts calls leave(false) on agent loss while riding.
// A matching contact at the end of the observation interval is not proof
// that this contact caused removal.
export function crashEvidence(previous,exit,wallet) {
  assert.equal(previous.taxi.state,'Riding');
  const id=previous.taxi.agent?.id;
  assert(Number.isInteger(id?.slot)&&Number.isInteger(id.generation));
  assert.equal(exit.taxi.state,'Off');
  assert.equal(exit.taxi.note,crashNote);
  const before=actorEvidence(previous,id),after=actorEvidence(exit,id);
  const freeExit=Number.isFinite(wallet) && (before.money===null || before.money===wallet)
    && after.money===wallet && exit.taxi.agent===null && exit.game.driving===false
    && exit.game.boarding.play===null;
  const lost=after.trafficObserved && !after.controlled;
  return {id,before,after,wallet,freeExit,lost,paidJourney:false,
    outcome:freeExit && lost ? normal : unresolved,cause:unresolved,
    nextCheck:'Capture each effective frame, contact impulse and Traffic removal reason through agent loss'};
}

export class RideObserver {
  #prior;
  #wallet;
  #booked;
  loss(s) {
    const report=ownershipLoss(this.#prior,s,this.#wallet);
    assert.deepEqual(report.id,this.#booked,'cab differs from waiting actor');
    return report;
  }
  observe(s) {
    if(s.taxi.state==='Waiting' && s.taxi.agent) {
      this.#wallet=s.progress.money;
      this.#booked=s.taxi.agent.id;
    }
    if(s.taxi.state==='Riding' && s.taxi.agent) this.#prior=s;
    if(s.taxi.state!=='Off' || s.taxi.note!==crashNote) return;
    if(!this.#prior) throw Error('crash without prior riding observation');
    return crashEvidence(this.#prior,s,this.#wallet);
  }
}


// The last controlled cab and the instant Traffic releases it can be in
// different external frames. The taxi UI reads the loss on its next update.
function identity(s) {
  verifySession(s.random_streams.session);
  assert(s.native_build.commit && Number.isInteger(s.physics.epoch));
  return {build:s.native_build.commit,epoch:s.physics.epoch,entropy:s.random_streams.place_entropy};
}

export function ownershipLoss(previous,s,wallet) {
  assert(s.taxi.state==='Riding' && s.taxi.agent===null);
  const id=previous?.taxi.agent?.id;
  assert(previous?.taxi.state==='Riding' && Number.isInteger(id?.slot) &&
    Number.isInteger(id.generation),'missing prior controlled cab identity');
  const origin=identity(s);
  assert.deepEqual(identity(previous),origin,'changed scene before cab loss');
  const before=actorEvidence(previous,id),loss=actorEvidence(s,id);
  assert(before.realFrames<=loss.realFrames && before.worldSteps<=loss.worldSteps);
  assert(before.rng.draws<=loss.rng.draws,'RNG rewound at loss');
  return {id,before,loss,wallet,origin,following:[],outcome:unresolved,
    cause:unresolved,paidJourney:false,freeExit:false,
    nextCheck:'Observe the next completed taxi update and trace Traffic ownership release'};
}

export function lossSample(report,s) {
  assert.deepEqual(identity(s),report.origin,'changed scene after cab loss');
  const prior=report.following.at(-1)??report.loss;
  const sample=actorEvidence(s,report.id);
  assert(sample.rng.draws>=prior.rng.draws,'RNG rewound after loss');
  const delta=sample.realFrames-prior.realFrames;
  assert(sample.worldSteps>=prior.worldSteps && (delta===0||delta===1),'noncontiguous loss sample');
  if(s.batch) assert.equal(delta,s.batch.completed,'loss frame completion mismatch');
  sample.held=s.trams.time.pending!=null;
  sample.onFoot=s.game.driving===false && s.game.boarding.play===null;
  report.following.push(sample);
  if(!delta || sample.held) return;
  const unchanged=[report.before,report.loss,...report.following].every(v=>v.money===report.wallet);
  const lost=[report.loss,...report.following].every(v=>v.trafficObserved && !v.controlled &&
    v.taxi.agent===null);
  if(sample.taxi.state==='Off' && sample.taxi.note===crashNote && sample.onFoot &&
    report.following.every(v=>v.taxi.state==='Riding'||(v.taxi.state==='Off'&&v.taxi.note===crashNote)) &&
    report.before.controlled && Number.isFinite(report.wallet) && unchanged && lost) {
    report.freeExit=true;
    report.outcome=normal;
    report.nextCheck='Trace Traffic removal and preceding contacts independently of the free exit';
  }
}

// Only ordinary controls through the same traced adapter. Resume a held
// input first, then use neutral steps. No interact, billing or restore.
export async function followLoss(report,loss,cmd,send,retain,wait=sleep) {
  const neutral={op:'step',dt:1/60,input:{},count:1};
  let next=neutral;
  if(loss.trams.time.pending) {
    assert(['step','pad_step'].includes(cmd.op),'unknown held command on loss');
    next={...cmd,count:1};
  }
  const deadline=performance.now()+6000;
  let frames=0;
  for(let n=0;n<60 && frames<3 && performance.now()<deadline;n++) {
    const s=await send(next);
    retain(n,s);
    lossSample(report,s);
    if(!s.batch.completed) {
      assert(['preparing','ground'].includes(s.batch.reason),'unexpected hold on cab loss');
      await wait(100);
      continue;
    }
    frames++;
    if(s.taxi.state!=='Riding' || s.taxi.agent!==null) break;
    next=neutral;
  }
  return report;
}
