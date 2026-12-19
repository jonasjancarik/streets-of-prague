// Native --test-wallet-trace. Observe reads the counter, only wallet_sample drains.
// sequence is the wallet owner's cumulative count of actual balance writes,
// sampled independently of journal serialization. Never derive it from changes.
/** @typedef {{kind:string,delta:number}} Change
 * @typedef {{sequence:number,changes:Change[]}} Journal
 * @typedef {Journal & {frame:number,epoch:number,tick:number,money:number,
 *   rng:{seed:number,draws:number,state:number},phase:string,destination:number|null,
 *   metres:number,id:{slot:number,generation:number}|null}} WalletFrame
 * @typedef {{index:number,cmd:object,s:object|null}} Attempt
 */
// index is zero-based in actual-commands.jsonl. s is the actual batch reply.
// Each journal covers writes since the preceding sample, including non-step
// events. tail covers the remainder through status, even on zero completions.
import assert from 'node:assert/strict';
import {checkJourney} from './benchmark.mjs';
import {inspectBatch,traceSnapshot} from './trace.mjs';
import {verifySession} from '../rust-replay-checkpoint.mjs';

const nat=n=>Number.isSafeInteger(n)&&n>=0;

/** @param {Iterable<Attempt>} attempts All step and pad_step replies in order. */
export function walletObservations({initial,sequence=initial.wallet_sequence,commands,tape,stages,route},attempts,loadHold){
  assert(sequence===initial.wallet_sequence,'detached initial wallet sequence');
  let previous=traceSnapshot(initial),money=initial.progress.money;
  const epoch=initial.pause_menu.scene_epoch,history=[],held=[],boundaries={};
  assert(nat(sequence)&&nat(money)&&initial.taxi.state==='Off'&&nat(epoch)&&epoch>0&&
    previous.epoch===epoch&&previous.realFrames===0&&previous.worldSteps===0&&previous.pending===null,
    'missing initial wallet or settled start');
  verifySession(previous.rng);
  function writes(journal,balance){
    assert(Array.isArray(journal?.changes)&&journal.changes.length<=64&&nat(journal.sequence)&&
      journal.sequence===sequence+journal.changes.length,'missing or duplicate wallet writes');
    for(const change of journal.changes){
      const {kind,delta}=change;
      assert(typeof kind==='string'&&kind.length&&Buffer.byteLength(kind)<=64&&Number.isSafeInteger(delta)&&delta!==0,'invalid wallet write');
      money+=delta;
      assert(nat(money),'invalid balance');
      held.push({kind,delta});
    }
    assert.equal(balance,money,'unexplained wallet balance');
    sequence=journal.sequence;
  }
  const iterator=attempts[Symbol.iterator]();
  for(const [index,command] of commands.entries()){
    if(!['step','pad_step'].includes(command.cmd.op)){
      assert(command.completed==null,'unexpected completion');
      continue;
    }
    const {value:a,done}=iterator.next();
    assert(!done&&a?.index===index,'missing or reordered wallet attempt '+index);
    const {cmd}=a;
    // The passive monitor uses a null reply for a separately saved full hold.
    const s=a.s===null?loadHold?.(index):a.s;
    assert(s?.batch,'missing wallet reply '+index);
    if(a.s===null)assert(s.trams.time.pending!=null||s.physics.r2_consumer_wait||
      s.physics.held_source_prefix,'detached wallet hold '+index);
    const {wallet_frames:frames,wallet_tail:tail}=s.batch;
    assert(nat(s.wallet_sequence)&&tail?.sequence===s.wallet_sequence,'unbound wallet drain '+index);
    if(Object.hasOwn(a,'frames'))assert.deepEqual(a.frames,frames,'detached wallet frames');
    if(Object.hasOwn(a,'tail'))assert.deepEqual(a.tail,tail,'detached wallet tail');
    assert.deepEqual(cmd,command.cmd,'different wallet command '+index);
    const b=s.batch;
    assert(!s.error&&nat(cmd.count)&&cmd.count>0&&b.requested===cmd.count&&
      (cmd.dt===1/60||(cmd.op==='pad_step'&&cmd.count===1&&cmd.dt===undefined))&&b.dt===1/60&&
      b.completed<=cmd.count&&Array.isArray(frames)&&frames.length===b.completed&&
      b.completed===command.completed&&s.pause_menu.scene_epoch===epoch&&command.epoch===epoch,
      'incomplete wallet batch '+index);
    const {rows,snapshot}=inspectBatch(s,previous);
    assert(snapshot.worldSteps===command.tick&&snapshot.realFrames===command.frames,'detached wallet reply');
    for(const [i,row] of frames.entries()){
      const n=history.length+1;
      assert(row.frame===n&&row.epoch===epoch&&nat(row.tick)&&row.tick>(history.at(-1)?.tick??0)&&
        row.tick>=previous.worldSteps&&row.tick<=snapshot.worldSteps,'wrong wallet frame '+n);
      assert.deepEqual(b.controls_draws_state[i],tape[n-1],'different wallet controls '+n);
      assert.deepEqual(row.rng,rows[i].rng,'different wallet RNG '+n);
      const {frame,tick,rng,phase,destination,metres,id}=row;
      assert(typeof phase==='string'&&Number.isFinite(metres)&&metres>=0&&
        (destination===null||nat(destination))&&(id===null||(nat(id?.slot)&&nat(id?.generation))),
        'missing wallet state '+n);
      writes(row,row.money);
      history.push({frame,epoch,tick,rng:{...rng},money,phase,destination,metres,
        id:id&&{...id},changes:held.splice(0)});
    }
    writes(tail,s.progress.money);
    if(snapshot.pending===null){
      assert(!held.length,'unassigned writes at settled boundary');
      if(frames.length){
        const last=history.at(-1);
        assert.equal(last.tick,snapshot.worldSteps,'detached wallet tick');
        assert.deepEqual([last.phase,last.destination,last.metres,last.id],
          [s.taxi.state,s.taxi.destination,s.taxi.metres,s.taxi.agent?.id??null],'detached wallet taxi');
      }
    }
    // Retain the native replies, separate from the captured stage files.
    if(frames.length)for(const name of ['terminal','exit','walk']){
      if(snapshot.realFrames===stages[name].trams.time.real_frames)boundaries[name]=s;
    }
    previous=snapshot;
  }
  assert(iterator.next().done&&previous.pending===null&&!held.length,'extra or unfinished wallet attempt');
  assert.equal(stages.called.progress.money,initial.progress.money,'different starting balance');
  // Delegate fare, adjacent automatic settlement, one debit and walk stability
  // to the same paymentHistory path used by both paired adapters.
  const proof=checkJourney('taxi',{...stages,history},route,tape,commands);
  // A held tail belongs to an unfinished input. It cannot stand in for
  // the debit on the observed, uninterrupted automatic exit command.
  for(const name of ['terminal','exit','walk']){
    const s=boundaries[name];
    assert(s&&s.trams.time.pending===null&&stages[name].wallet_sequence===s.wallet_sequence,
      'detached wallet boundary '+name);
  }
  const exit=boundaries.exit;
  assert(exit.batch.reason==='complete'&&exit.batch.wallet_frames.length===1&&
    exit.batch.wallet_frames[0].changes.length===1&&exit.batch.wallet_tail.changes.length===0,
    'missing debit on exit frame');
  assert.equal(exit.taxi.note,stages.exit.taxi.note,'different observed exit note');
  return {history,proof};
}
