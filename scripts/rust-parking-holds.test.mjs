import test from 'node:test';
import assert from 'node:assert/strict';
import {breakdown} from './rust-parking-holds.mjs';

function fixture() {
  const request = (at_ms,owner) => ({name:'placement_request', at_ms, value:{epoch:2,owner}});
  const frames = [0,1,2,3,4].map(frame => ({frame, at_ms:10*(frame+1), interval_ms:10,
    physics_step:1, phase:'interactive', scene_epoch:2, fixed_step_held:frame !== 3}));
  const trace = {frames,dropped_frames:0,events:[request(4,'people'),request(13,null)]};
  const credit = 'Some(("live.next_candidate","actual parking cold worker credit"))';
  const worker = 'Some(("live.worker"))';
  const transitions = [[1,'None',credit],[2,credit,worker],[3,worker,'None']]
    .map(([frame,before,after],i) => ({epoch:2,ordinal:i+1,frame,before,after,capped:false}));
  return [trace,transitions,2];
}

test('split people events at profiler time and count parking once per frame', () => {
  const {held,totals,waits} = breakdown(...fixture());
  assert.equal(held,40);
  assert.deepEqual(totals,{people:6,credit:7,worker:10,parkingOther:0,both:3,other:14});
  assert.deepEqual(waits.map(w=>w.ms),[30,10]);
});

test('reject incomplete frame, transition and placement histories', () => {
  for (const change of [
    t=>t.frames.splice(1,1), t=>t.dropped_frames++, t=>t.events.length=4096,
    (_,p)=>p.splice(0,1), (_,p)=>p[1].capped=true, (_,p)=>p[1].before='None'
  ]) {
    const args=fixture();
    change(...args);
    assert.throws(()=>breakdown(...args));
  }
});

test('count redraws between holds on one step separately from held time', () => {
  const args = fixture();
  const frames = args[0].frames;
  frames[4].at_ms = 80;
  const {held, waits, stalledSteps} = breakdown(...args);
  assert.equal(held, 40);
  assert.equal(waits.length, 2);
  assert.deepEqual(stalledSteps, [
    {step:1, first:0, last:4, observedMs:70, heldFrames:4, spans:2}
  ]);
  frames[3].physics_step = 2;
  assert.deepEqual(breakdown(...args).stalledSteps.map(x=>x.observedMs), [20, 0]);
});
