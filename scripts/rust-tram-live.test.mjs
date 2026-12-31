import assert from 'node:assert/strict';
import test from 'node:test';
import {frameReport,readLiveFrames} from './rust-tram-live.mjs';

const frames=[0,0,2,2,2,20,20,22].map((completed_world_steps,frame)=>({
  frame,scene_epoch:3,interval_ms:20,at_ms:20*frame,interval_valid:true,completed_world_steps,
  phase:'interactive',physics_step:completed_world_steps+(frame===4?1:0),
  required_tiles_missing:0,cpu_work_ms:8,fixed_step_held:[3,4,6].includes(frame),
  consumer_wait:frame===3?'road':null,
}));
const legs=[{first:0,end:5},{first:5,end:8}];

test('long traces split inside strings, arrays and objects retain only the timed counters',async()=>{
  const data={metadata:{frames:[0,1],note:'"frames":[\\]'},events:[],samples:[{x:['\\','],"']}],
    frames:frames.map(f=>({...f,nested:{names:['Švandovo divadlo','"\\','},\\']}})),
    gpu:[false,null,2],dropped_frames:0};
  const text=JSON.stringify(data);
  const measured=[{first:2,end:6}];
  for(const size of [1,13,text.length]){
    const chunks=Array.from({length:Math.ceil(text.length/size)},(_,i)=>text.slice(i*size,(i+1)*size));
    const selected=await readLiveFrames(chunks,measured);
    assert.deepEqual(selected,frames.slice(2,6));
    assert.deepEqual(frameReport(selected,measured),frameReport(frames,measured));
  }
  await assert.rejects(readLiveFrames([text.slice(0,-2)],measured),/truncated/);
  await assert.rejects(readLiveFrames([JSON.stringify({...data,dropped_frames:1})],measured),/incomplete/);
  await assert.rejects(readLiveFrames([JSON.stringify({...data,metadata:{failure:'lost'}})],measured),/failed/);
});

test('live measurement separates platform waits and joins consecutive holds across labels',()=>{
  const q=frameReport(frames,legs);
  assert.equal(q.intervals,6);
  assert.equal(q.world_steps,4);
  assert.equal(q.physics_steps,5);
  assert.equal(q.unchanged_physics_max_ms,20);
  assert.equal(q.fps,50);
  assert.equal(q.wall_s,.12);
  assert.equal(q.cpu_mean_ms,8);
  assert.equal(q.held_ms,60);
  assert.equal(q.longest_hold_ms,40);
  assert.equal(q.unchanged_world_max_ms,40);
  assert.deepEqual(q.wait_ms,{road:20,unlabelled:40});
  const gap=frames.map((f,i)=>({...f,at_ms:f.at_ms+(i>=2?48:0),interval_ms:i===2?68:20}));
  const r=frameReport(gap,legs);
  assert.equal(r.submit_max_ms,68);
  assert.equal(r.p50_ms,20);
  assert.equal(r.p99_ms,68);
  assert.equal(r.over_50ms,1);
});

test('missing frames, a changed scene and unknown world progress invalidate a drive',()=>{
  assert.throws(()=>frameReport(frames.slice(1),legs),/incomplete/);
  const replace=patch=>frameReport(frames.map(f=>f.frame===2?{...f,...patch}:f),legs);
  assert.throws(()=>replace({scene_epoch:4}),/discontinuity/);
  assert.throws(()=>replace({phase:'loading'}),/noninteractive/);
  assert.throws(()=>replace({completed_world_steps:null}),/readback/);
  assert.throws(()=>replace({at_ms:20}),/timing/);
  assert.throws(()=>frameReport(frames,[...legs,...legs]),/overlapping/);
});
