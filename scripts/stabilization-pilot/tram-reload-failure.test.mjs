import test from 'node:test';
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {firstBlocked,focusTransition,reloadFailure} from './tram-reload-failure.mjs';

const status=()=>({
  native_build:{commit:'49d987a06c0634683d9c0983f314b4ded3ef8ef3'},
  replay_startup:{target:10,published:10,workers_busy:false,ready:false},
  physics:{ready:true},presentation_frame_ready:true,pointer_ui:{focused:false}
});

test('first unmet native predicate takes precedence over earlier focus loss',()=>{
  const s=status();
  assert.equal(firstBlocked(s,10),'input_focused');
  s.presentation_frame_ready=false;
  assert.equal(firstBlocked(s,10),'presentation_frame_ready');
  s.physics.ready=false;
  assert.equal(firstBlocked(s,10),'physics.ready()');
  s.replay_startup.workers_busy=true;
  assert.equal(firstBlocked(s,10),'!busy');
  s.replay_startup.published=0;
  assert.equal(firstBlocked(s,10),'count == target');
  const focused=status();
  focused.pointer_ui.focused=true;
  assert.equal(firstBlocked(focused,10),null);
});

test('missing earlier predicates or a different contract cannot implicate focus',()=>{
  for(const change of [
    s=>delete s.physics.ready,s=>delete s.presentation_frame_ready,s=>delete s.pointer_ui.focused,
    s=>s.replay_startup.workers_busy=null,s=>s.replay_startup.target++,s=>s.replay_startup.ready=true,
    s=>s.native_build.commit='different'
  ]){
    const s=status();change(s);
    assert.throws(()=>firstBlocked(s,10));
  }
});

test('adjacent step observations bound the first loss without presuming continuous loss',()=>{
  const a={label:'step',tick:5,focused:true,sec:1,clock:30};
  const b={label:'step',tick:6,focused:false,sec:2,clock:31};
  assert(focusTransition([a,b,{focused:true}]).laterFocusObserved);
  for(const rows of [[b],[a,{...b,tick:7}],[a,{...b,sec:0}],[a,{...b,label:'status'}]])
    assert.throws(()=>focusTransition(rows));
});

const root=process.env.SOP_R1209A;
test('R1209A failed control retains raw observations only, with distinct focus and reload evidence',
  {skip:!root},()=>{
    const r=reloadFailure(join(root,'tramreloadcontrol-1797666841587'));
    assert.equal(r.failure,'reload publication deadline');
    assert.equal(r.sessionTick,26197);
    assert.deepEqual([r.focus.lastFocused.tick,r.focus.firstUnfocused.tick],[10914,10915]);
    assert.equal(r.focus.cause,'unresolved');
    assert.equal(r.focus.laterFocusObserved,false);
    assert.equal(r.initialGate.firstBlocked,'count == target');
    assert.equal(r.initialGate.publication.published,0);
    assert.equal(r.finalGate.firstBlocked,'input_focused');
    assert.deepEqual(r.finalGate.publication,{published:1024,target:1024,ready:false,workers_busy:false});
    assert.deepEqual(r.observedDoorMarks.map(x=>[x.name,x.tick,x.batches,Math.round(x.wall_ms)]),[
      ['before-fourth-doors',19798,20020,930194],['before-fifth-doors',24685,25041,1219566]]);
    assert.equal(r.pairedTimings,null);
    assert.equal(r.replayVerified,false);
    assert.equal(r.continuationVerified,false);
    assert.equal(r.qualification,false);
  });
