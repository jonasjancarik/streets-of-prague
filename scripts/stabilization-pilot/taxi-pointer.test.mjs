import test from 'node:test';
import assert from 'node:assert/strict';
import {basename,join} from 'node:path';
import {readAttempt} from './benchmark.mjs';
import {readFileSync} from 'node:fs';
import {pointerHistory,verifyStartLeave,compareStartLeave,startLeaveEvidence,leaveProtocol} from './taxi-pointer.mjs';

function run(edit=()=>{}) {
  return pointerHistory('control','replay',path=>{
    const replay=path.startsWith('replay'),revision=replay?23:20;
    const rect=[1,2,3,4],time={world_steps:0,real_frames:0};
    const s={trams:{time},hud:{state:{rebuilds:revision}},gamepad:{using:true},
      replay_checkpoint:{...time,input_owner:'pad',pending_input:false},
      pointer_ui:{panel:'taxi',focused:true,pressed:false,position:null,
        layout:{revision,width:960,height:640,columns:[2],rows:1},
        rows:[{rect,shortcuts:[{key:'Digit1',rect:[...rect]}]}]}};
    if(replay) edit(s,basename(path,'.json'));
    return s;
  });
}
test('constant offset remains an exact mismatch and a new rebuild changes the delta',()=>{
  const r=run();
  assert.equal(r.firstPointer,'start');
  assert.equal(r.firstUIBeyondRevision,null);
  assert.deepEqual(r.changedDeltas,[]);
  assert.equal(r.observations.at(-1).change,'constant-offset');
  assert.equal(r.observations.at(-1).exact.field,'pointer_ui.layout.revision');
  const changed=run((s,p)=>{
    if(p==='4-seated') {s.pointer_ui.layout.revision++;s.hud.state.rebuilds++;}
  });
  assert.deepEqual(changed.changedDeltas,['trial/4-seated']);
  assert.deepEqual(changed.observations.at(-1).deltas,[0,1]);
});

test('same offset cannot conceal remapped shortcuts, pointer activity or input ownership',()=>{
  const r=run((s,p)=>{
    if(p==='bench-seated') s.pointer_ui.rows[0].shortcuts[0].rect[2]++;
    if(p==='4-seated') s.pointer_ui.pressed=true;
    if(p==='3-before-boarding') s.replay_checkpoint.input_owner='scripted';
  });
  assert.equal(r.firstUIBeyondRevision,'bench-seated');
  assert.equal(r.firstOwnerDifference,'trial/3-before-boarding');
  assert.equal(r.observations.find(o=>o.phase==='bench-seated').ui.field,'pointer.rows[0].shortcuts[0].rect[2]');
  assert.equal(r.observations.at(-1).ui.field,'pointer.pressed');
});

test('missing snapshot, stale revision, absent owner and incomplete hits interrupt the delta chain',()=>{
  for(const change of [()=>{throw Error('missing snapshot')},s=>delete s.replay_checkpoint,
    s=>delete s.pointer_ui.rows[0].shortcuts[0].rect,s=>s.hud.state.rebuilds++,s=>delete s.pointer_ui.layout]) {
    const r=run((s,p)=>{if(p==='bench-seated') change(s);});
    assert.equal(r.gaps.length,1);
    assert.equal(r.gaps[0].phase,'bench-seated');
    assert.equal(r.observations.find(o=>o.phase==='seated-state').deltas,null);
  }
});

const root=process.env.SOP_R1191A;
test('R1191A offsets are visible before the taxi layout reappears',{skip:!root},()=>{
  for(const [suffix,offset,chosen] of [['1797633517657',3,2],['1797633674813',1,1]]) {
    const r=pointerHistory(join(root,'platcharcontrol-1797633186595'),join(root,'platcharreplay-'+suffix));
    assert.deepEqual(r.gaps,[]);
    assert.equal(r.firstDifference,'chosen');
    assert.equal(r.firstUIBeyondRevision,null);
    assert.equal(r.firstOwnerDifference,null);
    assert(r.ownerUnavailable.includes('setup'));
    assert.deepEqual(r.changedDeltas,chosen===offset?['chosen']:['chosen','setup']);
    const at=p=>r.observations.find(o=>o.phase===p);
    assert.equal(at('chosen').offset,chosen);
    assert(r.observations.slice(2).every(o=>o.offset===offset&&!o.timing));
    const before=at('trial/3-before-boarding'),seat=at('bench-seated'),end=at('trial/4-seated');
    assert.equal(before.control.tick,1613);
    assert.equal(before.control.rebuilds,354);
    assert.equal(before.control.revision,null);
    assert.equal(before.exact,null);
    assert.equal(seat.control.tick,1614);
    assert.deepEqual(seat.deltas,[1,1]);
    assert.equal(seat.exact.field,'pointer_ui.layout.revision');
    assert.equal(end.control.tick,1649);
    assert.equal(end.control.revision,355);
    assert.equal(end.replay.revision,355+offset);
    assert.equal(end.control.owner.input,'pad');
    assert.equal(end.control.hits,5);
  }
});

const walletRoot=process.env.SOP_R1220A;
test('R1220A coordinate mismatch precedes synchronized scripted input and remains fatal',
  {skip:!walletRoot},()=>{
    const control=join(walletRoot,'platwallet-1797691298501');
    const replay=join(walletRoot,'platwalletreplay-1797702462173');
    const h=pointerHistory(control,replay),r=h.rejection;
    assert.deepEqual(h.gaps,[]);
    assert.deepEqual(h.ownerUnavailable,['start','setup']);
    assert.equal(h.firstPointer,'start');
    assert.equal(h.firstOwnerDifference,null);
    assert.deepEqual(r.changedGroups,['pointer']);
    assert.deepEqual(r.changedPointerFields,['position']);
    assert.deepEqual(r.control.owner,r.replay.owner);
    assert.equal(r.replay.owner.input_owner,'scripted');
    assert.equal(r.replay.owner.pending_input,false);
    assert.deepEqual(r.control.rng,r.replay.rng);
    assert.equal(r.replay.rng.draws,33295);
    assert.equal(r.qualification,false);
    assert.deepEqual(h.observations.map(x=>x.phase),
      ['start','setup','bench-ready','boundary','common-ready','live','trial/0-initial']);
    for(const o of h.observations){
      assert.equal(o.exact.field,'pointer_ui.position');
      assert.equal(o.control.position,null);
      assert.deepEqual(o.replay.position,[328,533]);
      assert.equal(o.offset,o.phase==='bench-ready'?6:0);
    }
    assert.deepEqual(h.changedDeltas,['bench-ready','boundary']);
    assert(r.changedRawSections.includes('pointer_ui'));
    const pubs=phase=>{const o=h.observations.find(x=>x.phase===phase);return [o.control.publication.published,o.replay.publication.published];};
    assert.deepEqual(pubs('bench-ready'),[29,51]);
    assert.deepEqual(pubs('trial/0-initial'),[1024,1024]);
    const altered=pointerHistory(control,replay,path=>{
      const s=JSON.parse(readFileSync(path,'utf8'));
      if(path===join(replay,'trial','0-initial.json'))s.pointer_ui.position=null;
      return s;
    });
    assert.equal(altered.rejection,undefined);
    assert(altered.gaps.some(x=>x.reason==='unbound initial checkpoint'));
  });

function prepFixture(position=null){
  const menu={trams:{time:{world_steps:0,real_frames:0,pending:null}},
    start_screen:{open:true,phase:'choosing',selected:'go'},gamepad:{using:false},
    pause_menu:{scene_epoch:1},pointer_ui:{position:null,panel:'start',focused:true,pressed:false},
    replay_checkpoint:{input_owner:'start',pending_input:false,world_steps:0,real_frames:0,
      epoch:1,start_synchronized:false}};
  const before=structuredClone(menu),after=structuredClone(menu);
  before.pointer_ui.position=position;
  after.pointer_consumed=true;
  const ready=structuredClone(menu);
  ready.start_screen.open=false;
  ready.pointer_ui.panel='none';
  ready.replay_checkpoint.input_owner='scripted';
  const initial=structuredClone(ready);
  initial.replay_checkpoint.start_synchronized=true;
  initial.replay_startup={ready:true};
  initial.hud={state:{rebuilds:27}};
  return {started:100,readyMs:30,ready,initial,start:structuredClone(menu),setup:structuredClone(menu),
    prep:{ownerStarted:100,before,after,inputs:[{at:10,cmd:{op:'pointer',kind:'leave'}},
      {at:15,cmd:{op:'start_screen',action:'activate'}},{at:20,cmd:{op:'start_screen',action:'activate'}}]},
    labels:['status','pointer','capture','start_screen','status','capture','start_screen','status','view'],
    doneMs:60,commandCount:1,trial:[{tick:0,cmd:{op:'view',view:'eye'}}],
    commands:[{at:40,tick:0,frames:0,epoch:1,cmd:{op:'view',view:'eye'}}]};
}

test('Start monitor requires typed session commands from the same frame-zero epoch',()=>{
  for(const mutate of [
    x=>x.commands[0].cmd.view='other',
    x=>{x.commands=[];x.labels.pop();},
    x=>x.trial=[],
    x=>x.trial[0].tick++,
    x=>x.commands[0].epoch++,
    x=>x.commands[0].frames++,
    x=>x.commands[0].at=x.doneMs+1,
    x=>x.ready.pause_menu.scene_epoch=x.ready.replay_checkpoint.epoch=2
  ]){
    const x=prepFixture();
    mutate(x);
    assert.throws(()=>verifyStartLeave(x),undefined,String(mutate));
  }
  // An initial rejection may genuinely precede all gameplay commands.
  const x=prepFixture();
  x.commands=[];x.labels.pop();x.trial=[];x.commandCount=0;
  assert(verifyStartLeave(x));
});

test('one declared Start leave precedes the gameplay tape and preserves both incoming positions',()=>{
  const a=verifyStartLeave(prepFixture()),b=verifyStartLeave(prepFixture([328,533]));
  const proof=compareStartLeave(a,b);
  assert.deepEqual(proof.replayBefore.position,[328,533]);
  assert.equal(proof.controlBefore.position,null);
  assert.equal(proof.firstIncomingDifference.field,'pointer_ui.position');
  assert.throws(()=>compareStartLeave(a,null),/one-sided/);
  b.after.layout={revision:99};
  assert.throws(()=>compareStartLeave(a,b),/different pointer/);
});

test('missing, selective, reordered, unowned and post-lock preparation stay excluded',()=>{
  for(const change of [
    x=>x.prep.inputs.shift(),
    x=>x.prep.inputs.unshift(x.prep.inputs[0]),
    x=>x.prep.inputs[0].cmd.kind='move',
    x=>x.prep.inputs[2].cmd.action='back',
    x=>x.prep.inputs[2].at=x.readyMs,
    x=>x.labels.splice(1,0,'pointer'),
    x=>x.labels.splice(1,1),
    x=>x.prep.ownerStarted++,
    x=>x.prep.before.replay_checkpoint.start_synchronized=true,
    x=>x.prep.after.replay_checkpoint.input_owner='scripted',
    x=>x.prep.after.pointer_consumed=false,
    x=>x.prep.after.pointer_ui.position=[328,533],
    x=>x.ready.replay_checkpoint.pending_input=true,
    x=>x.initial.pointer_ui.pressed=true,
    x=>{x.commands.push({at:50,cmd:{op:'pointer',kind:'leave'}});x.labels.push('pointer');}
  ]){
    const x=prepFixture();
    change(x);
    assert.throws(()=>verifyStartLeave(x),undefined,String(change));
  }
});

test('R1220A monitor has no evidence of a declared leave on either side',{skip:!walletRoot},()=>{
  for(const name of ['platwallet-1797691298501','platwalletreplay-1797702462173']){
    const dir=join(walletRoot,name),owner=JSON.parse(readFileSync(join(dir,'owner.json'),'utf8'));
    assert.equal(startLeaveEvidence(dir,{},owner),null);
    assert.throws(()=>startLeaveEvidence(dir,{pointerPreparation:leaveProtocol},owner),/missing or undeclared/);
  }
});

test('equal prepared pointer states cannot hide a synchronized HUD discrepancy',()=>{
  const a=prepFixture(),b=prepFixture();
  b.initial.hud.state.rebuilds--;
  assert.throws(()=>compareStartLeave(verifyStartLeave(a),verifyStartLeave(b)),/initial HUD/);
  delete b.initial.hud;
  assert.throws(()=>verifyStartLeave(b),/missing synchronized initial HUD/);
});

const root22=process.env.SOP_R1222A;
test('R1222A synchronized HUD differs before the first visible layout and seated rejection',
  {skip:!root22},()=>{
    const control=join(root22,'platleave-1797703649542');
    const replay=join(root22,'platleavereplay-1797704127100');
    const h=pointerHistory(control,replay);
    const hud={field:'hud.state.rebuilds',expected:27,actual:26};
    assert.deepEqual(h.gaps,[]);
    assert.deepEqual(h.leave.hud,hud);
    assert.equal(h.firstDifference,'bench-ready');
    assert.equal(h.firstPointer,'firm-state');
    const at=name=>h.observations.find(x=>x.phase===name);
    assert.equal(at('trial/0-initial').exact,null);
    assert.equal(at('firm-state').control.tick,193);
    assert.equal(at('trial/4-seated').replay.tick,1589);
    assert.equal(at('trial/4-seated').exact.field,'pointer_ui.layout.revision');
    assert.equal(h.firstOwnerDifference,null);
    const attempt=readAttempt({dir:replay,controlDir:control,pair:'leave',retry:0});
    assert.deepEqual(attempt.replayProof.initialHud,hud);
    assert.match(attempt.replayProof.issue,/undeclared pointer input/);
    assert.equal(attempt.replayProof.prefixVerified,false);
    assert.equal(attempt.replayProof.continuationVerified,false);
    assert.equal(attempt.wallMs,141145);
    const strict=pointerHistory(control,join(root22,'platstrict-1797704331546'));
    assert.equal(strict.leave.strict,true);
    assert.deepEqual(strict.leave.hud,hud);
    assert.equal(strict.observations.at(-1).phase,'live');
    for(const side of [h.leave.control,h.leave.replay,strict.leave.replay]){
      assert.deepEqual(side.after,{position:null,owner:'start',tick:0,consumed:null});
      assert.equal(side.declared,null);
      assert.equal(side.sidecar,false);
    }
  });
