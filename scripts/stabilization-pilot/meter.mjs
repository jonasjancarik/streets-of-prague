import assert from 'node:assert/strict';
import { isDeepStrictEqual as same } from 'node:util';
import { setTimeout as sleep } from 'node:timers/promises';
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
  observe(s) {
    if(s.taxi.state==='Waiting') this.#wallet=s.progress.money;
    if(s.taxi.state==='Riding' && s.taxi.agent) this.#prior=s;
    if(s.taxi.state!=='Off' || s.taxi.note!==crashNote) return;
    if(!this.#prior) throw Error('crash without prior riding observation');
    return crashEvidence(this.#prior,s,this.#wallet);
  }
}
