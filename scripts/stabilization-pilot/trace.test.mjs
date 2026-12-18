import test from 'node:test';
import assert from 'node:assert/strict';
import { inspectBatch, traceRows, traceSnapshot, TraceCursor, sourceActions, compareBatch } from './trace.mjs';
import { compareCheckpoint, checkpoint } from '../rust-replay-checkpoint.mjs';

// Minimal numeric observations from R1177A pilottaxi-1797617594462.
// No live state or recorded actor is injected into the game.
const values=[[119287,1157509045],[119528,1668859070],[119769,2126474079],
  [120015,175396398],[120257,1719495577],[120498,1020154209],[120739,212047481],
  [120980,1919650711],[121222,49010122],[121464,1015623569]];
const rng=(draws,state)=>({seed:11,draws,state});
const retained=rng(121481,1693678659), completed=rng(...values.at(-1));
const prior={epoch:1,rng:rng(119047,1657016936),worldSteps:353,realFrames:353};
const command=count=>({op:'step',dt:1/60,input:{},count});

function receipt() {
  return {
    random_streams:{session:{...retained}},
    batch:{dt:1/60,requested:12,completed:10,reason:'preparing',
      controls_draws_state:values.map(([n,v])=>[{steer:0,throttle:0},n,v])},
    trams:{epoch:1,hold:'world_preparing',time:{real_frames:363,world_steps:363,
      pending:{completed:0,steps:1,dt:1/60,real_dt:1/60,scale:1}}},
    physics:{r2_requested:true,epoch:1,scene:{epoch:1,steps:364},
      held_source_prefix:false,r2_consumer_wait:'actual_refuse_source_prefix'},
    refuse:{pending_source_prefix:364,navigation_scope:[1,364]},
    fire:{pending_source_prefix:null},medical:{pending_source_prefix:null},
  };
}

function held() {
  const s=receipt();
  Object.assign(s.batch,{completed:0,requested:1,controls_draws_state:[]});
  return s;
}

function finish() {
  const s=held();
  s.trams.time={real_frames:364,world_steps:364,pending:null};
  s.physics.r2_consumer_wait=s.trams.hold=s.refuse.pending_source_prefix=s.refuse.navigation_scope=null;
  const n=retained.draws+1,state=retained.state*16807%2147483647;
  s.random_streams.session=rng(n,state);
  Object.assign(s.batch,{completed:1,reason:'complete',controls_draws_state:[[{steer:0,throttle:0},n,state]]});
  return s;
}

test('ten actual samples at 363 remain distinct from the pending status at 364',()=>{
  const s=receipt(), cursor=new TraceCursor();
  const {rows,record}=cursor.accept(s,command(12),prior);
  assert.equal(rows.length,10);
  assert.equal(record.prefix,'refuse');
  assert.deepEqual(record.lastCompleted,{realFrames:363,worldSteps:363,rng:completed});
  assert.deepEqual(record.rng,retained);
  assert.equal(record.sceneSteps,364);
  assert.deepEqual(traceRows(s),rows);
  assert.throws(()=>cursor.settled(),/pending/);
});

test('both actual streams, each intermediate row and owner proof are required',()=>{
  for(const change of [
    s=>s.batch.controls_draws_state[3][2]++,
    s=>s.batch.controls_draws_state[9][2]++,
    s=>s.random_streams.session.state++,
    s=>delete s.random_streams.session,
    s=>delete s.trams.time.pending,
    s=>s.trams.time.pending.completed++,
    s=>s.trams.time.pending.steps=0,
    s=>s.physics.scene.steps--,
    s=>s.physics.epoch++,
    s=>s.trams.hold=null,
    s=>s.refuse.navigation_scope[1]++,
    s=>delete s.refuse.pending_source_prefix,
    s=>s.fire.pending_source_prefix=364,
    s=>s.physics.r2_consumer_wait='actual_fire_source_prefix',
    s=>s.batch.requested=10,
    s=>s.batch.reason='yield',
    s=>s.batch.controls_draws_state.reverse(),
    s=>s.random_streams.session=prior.rng,
  ]) {
    const s=receipt();change(s);
    assert.throws(()=>inspectBatch(s,prior),String(change));
  }
});

test('a completed or ordinary yielded batch still needs exact equality',()=>{
  for(const reason of ['complete','yield','preparing']) {
    const s=finish();
    s.batch.reason=reason;
    if(reason!=='complete') s.batch.requested=2;
    traceRows(s);
    s.random_streams.session=retained;
    assert.throws(()=>traceRows(s),/completed boundary/);
  }
  const empty=held();
  empty.random_streams.session.state++;
  assert.throws(()=>inspectBatch(empty,traceSnapshot(held())));
});

test('zero-completion R2 prefix can advance the stream only with matching phase',()=>{
  const s=held();
  s.physics.held_source_prefix=true;
  s.physics.scene.steps=363;
  s.physics.r2_consumer_wait=s.refuse.pending_source_prefix=s.refuse.navigation_scope=null;
  const before={...prior,realFrames:363,worldSteps:363,rng:completed};
  const trace=inspectBatch(s,before);
  assert.deepEqual(trace.rows,[]);
  assert.equal(trace.prefix,'r2');
  s.physics.held_source_prefix=false;
  assert.throws(()=>inspectBatch(s,before),/R2/);
});

test('L2 held retries do not duplicate a completed frame or let an input change',()=>{
  const cursor=new TraceCursor(), h=held(), pre={...prior,realFrames:363,worldSteps:363,rng:completed};
  const first=cursor.accept(h,command(1),pre);
  assert.equal(first.rows.length,0);
  assert.equal(first.record.lastCompleted,null);
  assert.throws(()=>cursor.before({...command(1),input:{throttle:1}}),/changed held/);
  const retry=cursor.accept(h,command(1),traceSnapshot(h));
  assert.deepEqual(retry.record,first.record);
  const resumed=cursor.accept(finish(),command(1),traceSnapshot(h));
  assert.equal(resumed.rows.length,1);
  assert.equal(resumed.record.prefix,null);
  assert.equal(resumed.record.realFrames,364);
  cursor.settled();
  const cp=checkpoint('resumed',{tick:364},[first.record,retry.record],resumed.rows);
  const changed=structuredClone(first.record);
  changed.rng=completed;
  assert.throws(()=>compareCheckpoint(checkpoint('resumed',{tick:364},[changed,retry.record],resumed.rows),cp));
});

test('resume cannot rewind draws, skip the outstanding solve or lose its owner',()=>{
  const cursor=new TraceCursor(), first=receipt();
  cursor.accept(first,command(12),prior);
  const previous=traceSnapshot(first);
  assert.throws(()=>cursor.accept(finish(),command(1),{...previous,rng:completed}),/retained status/);
  const rewound=finish();
  rewound.batch.controls_draws_state[0]=[{},completed.draws,completed.state];
  rewound.random_streams.session=completed;
  assert.throws(()=>cursor.accept(rewound,command(1),previous),/regression/);
  const early=finish();
  early.trams.time.world_steps=363;
  assert.throws(()=>cursor.accept(early,command(1),previous),/did not finish/);
  const gone=held();
  gone.trams.time.pending=null;
  gone.physics.r2_consumer_wait=null;
  assert.throws(()=>cursor.accept(gone,command(1),previous),/disappeared/);
});

test('scaled partial substeps do not move the observed completed-frame boundary',()=>{
  const s=receipt();
  s.trams.time.world_steps=365;
  s.physics.scene.steps=s.refuse.pending_source_prefix=s.refuse.navigation_scope[1]=366;
  s.trams.time.pending={...s.trams.time.pending,scale:4,steps:4,completed:2};
  const cursor=new TraceCursor();
  const {record}=cursor.accept(s,command(12),prior);
  assert.equal(record.lastCompleted.worldSteps,363);
  assert.equal(record.lastCompleted.realFrames,363);
  const short=finish();
  short.trams.time.world_steps=short.physics.scene.steps=366;
  assert.throws(()=>cursor.accept(short,command(1),traceSnapshot(s)),/did not finish/);
});

test('L2 compares every attempt but retains only the original semantic input edge',()=>{
  const action={tick:363,cmd:{op:'pad_step',buttons:1,count:1}};
  const pre={tick:363,cmd:{op:'view',view:'eye'}};
  const retry={...action,tick:365};
  assert.deepEqual(sourceActions([pre,action,retry,retry]),[pre,action]);
  assert.throws(()=>sourceActions([action,{...retry,cmd:{...action.cmd,buttons:0}}]));
  assert.throws(()=>sourceActions([{cmd:command(2)}]));
  const cursor=new TraceCursor();
  const {record}=cursor.accept(held(),action.cmd,{...prior,realFrames:363,worldSteps:363,rng:completed});
  compareBatch(record,JSON.parse(JSON.stringify(record)),0);
  assert.throws(()=>compareBatch(record,undefined,0),/missing batch/);
  assert.throws(()=>compareBatch(record,{...record,rng:completed},0),/replay batch/);
  assert.throws(()=>compareBatch(record,{...record,sceneSteps:363},0),/replay batch/);
});

test('first malformed row reports its exact index and live zero-step status is mandatory',()=>{
  const s=receipt();
  s.batch.controls_draws_state[3][2]++;
  s.batch.controls_draws_state[4][1]++;
  assert.throws(()=>inspectBatch(s,prior),e=>e.traceIndex===3);
  assert.throws(()=>inspectBatch({batch:held().batch},prior));
});
