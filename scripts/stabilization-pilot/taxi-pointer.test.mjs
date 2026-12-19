import test from 'node:test';
import assert from 'node:assert/strict';
import {basename,join} from 'node:path';
import {readFileSync} from 'node:fs';
import {pointerHistory} from './taxi-pointer.mjs';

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
