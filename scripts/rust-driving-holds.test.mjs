import test from 'node:test';
import assert from 'node:assert/strict';
import {driveHolds} from './rust-driving-holds.mjs';

function trace() {
  const frame=(at_ms,held=false)=>({at_ms,physics_step:60,scene_epoch:1,
    fixed_step_held:held,consumer_wait:'parking',stream_install_ms:1,present_ms:2});
  const build=(tile,start_ms,duration_ms)=>({name:'tile_build_'+tile,start_ms,duration_ms});
  const event=(x,at_ms)=>({name:'reserved_tile_result',at_ms,
    value:{ticket:{generation:x+1,tile:[x,0]},accepted:true}});
  return {dropped_frames:0,frames:[frame(10),frame(15,true),frame(20,true),frame(30)],
    startup:[build('1_0',1,5),build('2_0',14,8),build('1_0',11,6)],
    events:[event(1,18),event(2,23)]};
}

test('overlapping work is counted once and cold builds are distinguished',()=>{
  const r=driveHolds(trace());
  assert.deepEqual(r.totals.parking,{heldMs:10,overlapMs:9});
  assert.equal(r.tileWorkerMs,11);
  assert.equal(r.builds[0].generation,2);
  assert.equal(r.builds[0].resultDelayMs,1);
  assert.equal(r.builds[0].rebuilt,true);
  assert.equal(r.builds[1].rebuilt,false);
  assert.equal(r.waits[0].installMs,2);
  assert.equal(r.waits[0].presentMs,4);
  assert.equal(r.queueMs,null);
});

test('ambiguous worker ownership and early results stay unattributed',()=>{
  const t=trace();
  t.events.push(t.events[0]);
  t.events[1].at_ms=21;
  for(const job of driveHolds(t).builds) assert.equal(job.generation,null);
  const u=trace();
  u.startup.push({...u.startup[2]});
  assert.equal(driveHolds(u).builds[0].generation,null);
});

test('truncated, mixed-scene and reversed traces fail closed',()=>{
  const t=trace();
  assert.throws(()=>driveHolds({...t,dropped_frames:1}));
  assert.throws(()=>driveHolds({...t,startup:Array(4096)}));
  t.frames[1].scene_epoch=2;
  assert.throws(()=>driveHolds(t));
  t.frames[1].scene_epoch=1;
  t.frames[1].at_ms=25;
  assert.throws(()=>driveHolds(t));
});
