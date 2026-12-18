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

// R1180A pilottram. The zero-row retry and completion below are synthetic.
const tramBefore={epoch:1,rng:rng(118025,2014354599),worldSteps:234,realFrames:234};
function patrol() {
  const s=receipt();
  s.trams.time.world_steps=s.trams.time.real_frames=242;
  s.physics.scene.steps=243;
  s.physics.r2={active:true};
  s.physics.r2_consumer_wait='actual_police_air_source_surface_or_picture';
  s.refuse.pending_source_prefix=s.refuse.navigation_scope=null;
  s.police={requested:true,initialized:true,runtime:{fault:null,stamp:243,
    hold:'Invalid("Police actual sealed birth geometry pending")',
    r2_motion:{owner:1,sequence:243},r2_contacts:{witness:{stamp:[1,243]}}}};
  s.batch.completed=8;
  s.batch.controls_draws_state=[[118384,1997711928],[118743,1745644857],[119102,477111963],
    [119464,484500761],[119827,444594709],[120189,1680773197],[120552,469027906],
    [120915,1658047450]].map(pair=>[{throttle:0,steer:0},...pair]);
  s.random_streams.session=rng(120933,36546224);
  return s;
}

test('patrol pending after 242 requires the actual owner, witness and both RNG boundaries',()=>{
  for(const mutate of [
    s=>s.police.runtime.stamp--,s=>s.police.runtime.r2_motion.owner++,
    s=>s.police.runtime.r2_motion.sequence++,s=>s.police.runtime.r2_contacts.witness.stamp[0]++,
    s=>delete s.police.runtime.r2_contacts,s=>s.police.runtime.hold=null,
    s=>s.police.runtime.fault='fault',s=>s.physics.r2.active=false,
    s=>s.physics.r2_consumer_wait='police',s=>s.refuse.navigation_scope=[1,243],
    s=>s.fire.pending_source_prefix=243,s=>s.physics.epoch++,s=>s.physics.scene.steps--,
    s=>s.random_streams.session.state++,s=>s.batch.controls_draws_state[7][2]++,
    s=>{s.physics.held_source_prefix=true;s.physics.scene.steps--},
    s=>{s.trams.time.pending=null;s.random_streams.session=rng(120915,1658047450)},
  ]) {
    const s=patrol();
    mutate(s);
    assert.throws(()=>inspectBatch(s,tramBefore));
  }
});

test('same-input patrol retry preserves L2 evidence until a complete frame arrives',()=>{
  const cursor=new TraceCursor(),s=patrol();
  const {record}=cursor.accept(s,command(12),tramBefore);
  assert.equal(record.prefix,'police-patrol');
  assert.deepEqual(record.lastCompleted,{worldSteps:242,realFrames:242,rng:rng(120915,1658047450)});
  assert.deepEqual(record.rng,rng(120933,36546224));
  assert.throws(()=>cursor.settled());
  assert.throws(()=>cursor.before({...command(1),input:{steer:1}}));
  const held=structuredClone(s);
  Object.assign(held.batch,{requested:1,completed:0,controls_draws_state:[]});
  const drift=structuredClone(held);
  drift.random_streams.session=rng(121321,793316452);
  assert.throws(()=>cursor.accept(drift,command(1),traceSnapshot(s)),/patrol retry consumed/);
  const retry=cursor.accept(held,command(1),traceSnapshot(s));
  assert.equal(retry.record.lastCompleted,null);
  const replay=JSON.parse(JSON.stringify(retry.record));
  compareBatch(retry.record,replay,1);
  replay.police.owner++;
  assert.throws(()=>compareBatch(retry.record,replay,1));
  const done=finish();
  done.trams.time.world_steps=done.trams.time.real_frames=done.physics.scene.steps=243;
  done.random_streams.session=rng(121321,793316452);
  done.batch.controls_draws_state=[[{steer:0,throttle:0},121321,793316452]];
  assert.equal(cursor.accept(done,command(1),traceSnapshot(held)).record.prefix,null);
  cursor.settled();
});

const crowdBefore={epoch:1,rng:rng(3017902,747226470),worldSteps:9763,realFrames:9763};
function population() {
  const s=receipt();
  s.trams.time.world_steps=s.trams.time.real_frames=9765;
  s.physics.scene.steps=9766;
  s.physics.r2={active:true};
  s.physics.r2_consumer_wait='actual_source_crowd_place';
  s.physics.r2_people={stamp:[1,9766]};
  s.navigation={city_hold:[1,9766]};
  s.refuse.pending_source_prefix=s.refuse.navigation_scope=null;
  s.crowd={requested:true,sequence:9766,source:{field_ready:true,error:null},
    person_contacts:{sequence:9766,receipt:{updated:true},fault:null},
    state:{steps:9766,fault:null,source:{initialized:true,scatter_pending:true,
      scatter_passes:316,support_region:[[-5274.87,1629.78],[-5020.77,1725.33]]}}};
  s.batch.completed=2;
  s.batch.controls_draws_state=[[{},3018134,437146348],[{},3018366,957645375]];
  s.random_streams.session=rng(3018617,1462648667);
  return s;
}

test('population requires pending scatter and same solved navigation and contact scope',()=>{
  for(const change of [
    s=>s.navigation.city_hold[0]++,s=>s.physics.r2_people.stamp[1]--,
    s=>delete s.navigation,s=>s.physics.scene.steps--,s=>s.crowd.sequence--,
    s=>s.crowd.state.steps--,s=>s.crowd.person_contacts.sequence--,
    s=>s.crowd.person_contacts.receipt.updated=false,s=>s.crowd.state.source.initialized=false,
    s=>s.crowd.state.source.scatter_pending=false,s=>s.crowd.state.source.support_region=null,
    s=>s.crowd.state.fault='fault',s=>s.crowd.source.error='error',
    s=>s.physics.r2_consumer_wait='actual_source_loose_original_retirement',
    s=>s.medical.pending_source_prefix=9766,s=>s.physics.held_source_prefix=true,
    s=>s.random_streams.session.state++,s=>s.batch.controls_draws_state[1][2]++,
    s=>{s.trams.time.pending=null;s.random_streams.session=rng(3018366,957645375)},
  ]) {
    const s=population();change(s);
    assert.throws(()=>inspectBatch(s,crowdBefore));
  }
});

test('R1180A population boundary at 9766 and synthetic same-input continuation',()=>{
  const cursor=new TraceCursor(),s=population();
  const {record}=cursor.accept(s,command(12),crowdBefore);
  assert.equal(record.prefix,'crowd-place');
  assert.deepEqual(record.lastCompleted,{realFrames:9765,worldSteps:9765,rng:rng(3018366,957645375)});
  assert.deepEqual(record.rng,rng(3018617,1462648667));
  const other=structuredClone(record);
  other.population.passes++;
  assert.throws(()=>compareBatch(record,other,0));
  assert.throws(()=>cursor.settled());
  assert.throws(()=>cursor.before({...command(1),input:{throttle:1}}));
  const retry=population();
  Object.assign(retry.batch,{requested:1,completed:0,controls_draws_state:[]});
  assert.equal(cursor.accept(retry,command(1),traceSnapshot(s)).rows.length,0);
  const done=finish(),state=record.rng.state*16807%2147483647;
  done.trams.time.world_steps=done.trams.time.real_frames=done.physics.scene.steps=9766;
  done.random_streams.session=rng(3018618,state);
  done.batch.controls_draws_state=[[{},3018618,state]];
  cursor.accept(done,command(1),traceSnapshot(retry));
  cursor.settled();
});

function responder(owner='fire',step=21212,epoch=1) {
  const s=held();
  s.random_streams.session=rng(3689476,1634484590);
  s.trams.time.world_steps=s.trams.time.real_frames=step-1;
  s.trams.epoch=s.physics.epoch=s.physics.scene.epoch=epoch;
  s.physics.scene.steps=step;
  s.physics.r2={active:true};
  s.physics.r2_people={stamp:[epoch,step]};
  s.navigation={city_hold:null};
  s.physics.r2_consumer_wait='actual_'+owner+'_source_prefix';
  s.refuse.pending_source_prefix=s.refuse.navigation_scope=null;
  for(const k of ['fire','medical']) {
    const fire=k==='fire',credit=k===owner?step:null;
    s[k]={requested:true,initialized:true,assets_ready:true,error:null,pending_source_prefix:credit,
      runtime:{fault:null,held_prefix:credit,stamp:fire&&owner==='medical'?step:step-1,
        profile:fire?'source_fire_brigade':'source_ambulance',
        hold:credit?(fire?'fire_actual_dispatch_choice_support':'medical_policy_source'):null}};
  }
  return s;
}

test('zero-row R2 to brigade transition preserves the same command and RNG through retry',()=>{
  const cursor=new TraceCursor(),s=responder(),pre=structuredClone(s);
  pre.physics.held_source_prefix=true;
  pre.physics.scene.steps--;
  pre.physics.r2_consumer_wait='actual_source_tile_parking';
  pre.fire.pending_source_prefix=pre.fire.runtime.held_prefix=pre.fire.runtime.hold=null;
  const before=traceSnapshot(pre);
  before.pending=null;
  before.held=false;
  before.wait=null;
  const cmd=command(1);
  assert.equal(cursor.accept(pre,cmd,before).record.prefix,'r2');
  const {record}=cursor.accept(s,cmd,traceSnapshot(pre));
  assert.equal(record.prefix,'fire');
  assert.equal(record.lastCompleted,null);
  assert.deepEqual(record.rng,before.rng);
  assert.throws(()=>cursor.settled());
  assert.throws(()=>cursor.before({...cmd,input:{steer:1}}));
  const other=structuredClone(record);
  other.responders.fire.hold='fire_actual_signal_gathering';
  assert.throws(()=>compareBatch(record,other,1));
  assert.equal(cursor.accept(s,cmd,traceSnapshot(s)).rows.length,0);
  const medical=responder('medical');
  assert.equal(cursor.accept(medical,cmd,traceSnapshot(s)).record.prefix,'medical');
  assert.throws(()=>cursor.accept(s,cmd,traceSnapshot(medical)),/regressed/);
  const done=finish(),state=record.rng.state*16807%2147483647;
  done.trams.time.world_steps=done.trams.time.real_frames=done.physics.scene.steps=21212;
  done.random_streams.session=rng(3689477,state);
  done.batch.controls_draws_state=[[{},3689477,state]];
  cursor.accept(done,cmd,traceSnapshot(medical));
  cursor.settled();
});

test('responder proof depends on scope, dual credits and ordering across service boundaries',()=>{
  for(const k of ['fire','medical']) {
    const other=k==='fire'?'medical':'fire';
    const sample=()=>responder(k,817,4);
    assert.equal(inspectBatch(sample()).prefix,k);
    for(const mutate of [
      s=>delete s[k].runtime.held_prefix,s=>s[k].runtime.held_prefix--,
      s=>s[k].pending_source_prefix++,s=>s[k].runtime.stamp++,
      s=>s[other].runtime.stamp--,s=>s[other].runtime.held_prefix=817,
      s=>s[other].pending_source_prefix=817,s=>s[other].runtime.hold='busy',
      s=>s[k].runtime.hold=null,s=>s[k].runtime.hold=other+'_policy_source',
      s=>s[k].runtime.fault='fault',s=>s[k].initialized=false,
      s=>s.physics.r2_people.stamp[0]--,s=>s.physics.r2_people.stamp[1]++,
      s=>s.navigation.city_hold=[4,817],s=>s.refuse.pending_source_prefix=817,
      s=>s.physics.r2_consumer_wait=null,s=>s.physics.r2_consumer_wait='actual_other_source_prefix',
      s=>s.trams.time.pending=null,s=>s.physics.held_source_prefix=true,
      s=>s.random_streams.session.state++,s=>s.trams.epoch++,
    ]) {
      const s=sample();mutate(s);
      assert.throws(()=>inspectBatch(s),String(mutate));
    }
  }
});

test('a later refuse hold cannot roll back to brigade within one solve',()=>{
  const cursor=new TraceCursor(),s=held(),cmd=command(1);
  cursor.accept(s,cmd,{...prior,worldSteps:363,realFrames:363,rng:completed});
  assert.throws(()=>cursor.accept(responder('fire',364),cmd,traceSnapshot(s)),/regressed/);
});

const towBefore={epoch:1,rng:rng(3981757,951845601),worldSteps:15313,realFrames:15313};
function retirement(distance=465) {
  const s=population(),step=15315;
  s.trams.time.world_steps=s.trams.time.real_frames=step-1;
  s.physics.scene.steps=step;
  s.physics.r2_consumer_wait='actual_source_loose_original_retirement';
  s.physics.r2_people.stamp=[1,step];
  Object.assign(s.physics.r2,{original_present:false,body_handle:null});
  s.navigation.city_hold=[1,step];
  s.crowd.sequence=s.crowd.state.steps=s.crowd.person_contacts.sequence=step;
  Object.assign(s.crowd.state.source,{scatter_pending:false,support_region:null});
  s.player_vehicle={original_present:false};
  const standing=distance>600?0:60.5;
  s.motion={fault:null,loose_life:{sequence:step,original_waited:standing}};
  s.traffic={requested:true,state:{initialized:true,fault:null,steps:step,
    original_removal:{cause:distance>600?'far':'towed',distance,original:[distance,0],player:[0,0],
      epoch:1,scene_step:step,life:step,standing_seconds:standing,offscreen:true,
      driving_original:false,speed:0}}};
  s.batch.completed=1;
  s.batch.controls_draws_state=[[{throttle:0},3981912,1541505995]];
  s.random_streams.session=rng(3982065,157079304);
  return s;
}

test('retirement requires authenticated removal, eligibility and both body releases',()=>{
  for(const mutate of [
    (s,r)=>r.epoch++,(s,r)=>r.scene_step--,(s,r)=>r.life++,
    s=>s.motion.loose_life.sequence--,s=>s.traffic.state.steps--,
    s=>s.player_vehicle.original_present=true,s=>s.physics.r2.original_present=true,
    s=>s.physics.r2.body_handle=[8,0],s=>delete s.traffic.state.original_removal,
    (s,r)=>r.driving_original=true,(s,r)=>r.speed=0.51,(s,r)=>r.offscreen=false,
    (s,r)=>r.distance++,(s,r)=>r.cause='far',(s,r)=>r.original[0]=r.distance=39.99,
    (s,r)=>r.standing_seconds=s.motion.loose_life.original_waited=60,
    (s,r)=>r.standing_seconds=s.motion.loose_life.original_waited=61,
    s=>s.crowd.state.source.scatter_pending=true,s=>s.crowd.person_contacts.receipt.updated=false,
    s=>s.navigation.city_hold[0]++,s=>s.physics.r2_people.stamp[1]--,
    s=>s.batch.controls_draws_state[0][2]++,s=>s.random_streams.session.state++,
    s=>s.physics.r2_consumer_wait='actual_source_crowd_place',
  ]) {
    const s=retirement();mutate(s,s.traffic.state.original_removal);
    assert.throws(()=>inspectBatch(s,towBefore),String(mutate));
  }
  for(const d of [40,600,601]) {
    const s=retirement(d),r=s.traffic.state.original_removal;
    r.speed=d>600?2:0.5;
    r.offscreen=d<=600;
    r.life=s.motion.loose_life.sequence=s.traffic.state.steps=18000;
    assert.equal(inspectBatch(s,towBefore).prefix,'original-retirement');
    r.cause=d>600?'towed':'far';
    assert.throws(()=>inspectBatch(s,towBefore));
  }
});

test('one completed row before retirement, then synthetic scatter on same scope',()=>{
  const cursor=new TraceCursor(),s=retirement(),cmd={...command(12),input:{throttle:0}};
  const {record}=cursor.accept(s,cmd,towBefore);
  assert.deepEqual(record.lastCompleted,{realFrames:15314,worldSteps:15314,rng:rng(3981912,1541505995)});
  assert.deepEqual(record.rng,rng(3982065,157079304));
  assert.throws(()=>cursor.settled());
  assert.throws(()=>cursor.before(command(1)));
  const other=structuredClone(record);
  other.retirement.removal.life++;
  assert.throws(()=>compareBatch(record,other,1));
  const held=retirement();
  Object.assign(held.batch,{completed:0,controls_draws_state:[]});
  const scatter=structuredClone(held);
  scatter.physics.r2_consumer_wait='actual_source_crowd_place';
  Object.assign(scatter.crowd.state.source,{scatter_pending:true,support_region:[[1,2],[3,4]]});
  const drift=structuredClone(scatter);
  drift.motion.loose_life.original_waited++;
  assert.throws(()=>cursor.accept(drift,cmd,traceSnapshot(s)),/life round repeated/);
  assert.equal(cursor.accept(scatter,cmd,traceSnapshot(s)).record.prefix,'crowd-place');
  assert.throws(()=>cursor.accept(held,cmd,traceSnapshot(scatter)),/regressed/);
});

function populationAfterRefuse() {
  const s=population();
  Object.assign(s.batch,{requested:1,completed:0,controls_draws_state:[]});
  Object.assign(s.refuse,{requested:true,initialized:true,assets_ready:true,error:null,
    navigation_scope:[1,9766],driver_pending:false,runtime:{
      scope:'actual_source_refuse_shared_primary_union',hold:null,pending:null,birth:null}});
  s.fire.runtime={held_prefix:null};
  s.medical.runtime={held_prefix:null};
  const prior=structuredClone(traceSnapshot(s));
  delete prior.population;
  delete prior.releasedRefuse;
  prior.rng=rng(3018366,957645375);
  prior.wait='actual_refuse_source_prefix';
  prior.stamps.refuse=9766;
  return {s,prior};
}

test('population can inherit only a released same-solve refuse navigation scope',()=>{
  const {s,prior}=populationAfterRefuse(),cursor=new TraceCursor();
  const {record}=cursor.accept(s,command(1),prior);
  assert.equal(record.prefix,'crowd-place');
  assert.equal(record.lastCompleted,null);
  assert.deepEqual(record.refuseScope,record.population.scope);
  assert.equal(record.releasedRefuse.pending,null);
  assert.throws(()=>cursor.settled());
  assert.throws(()=>cursor.before({...command(1),input:{throttle:1}}));
  const other=structuredClone(record);
  other.releasedRefuse.pending=[1,9766];
  assert.throws(()=>compareBatch(record,other,1));
  assert.equal(cursor.accept(s,command(1),traceSnapshot(s)).rows.length,0);
  const completed=finish(),state=record.rng.state*16807%2147483647;
  completed.trams.time.world_steps=completed.trams.time.real_frames=completed.physics.scene.steps=9766;
  completed.random_streams.session=rng(3018618,state);
  completed.batch.controls_draws_state=[[{},3018618,state]];
  assert.equal(cursor.accept(completed,command(1),traceSnapshot(s)).record.prefix,null);
  cursor.settled();
});

test('missing history, stale scope, wrong phase, conflicting service or RNG drift fails closed',()=>{
  assert.throws(()=>inspectBatch(populationAfterRefuse().s));
  for(const change of [
    (s,p)=>p.wait='actual_medical_source_prefix',(s,p)=>p.stamps.refuse=null,
    (s,p)=>p.stamps.fire=9766,(s,p)=>p.refuseScope[1]--,(s,p)=>p.epoch++,
    (s,p)=>p.sceneSteps--,(s,p)=>p.worldSteps--,(s,p)=>p.pending.steps++,
    (s,p)=>p.held=true,(s,p)=>p.rng.state++,
    s=>s.refuse.navigation_scope=null,s=>s.refuse.navigation_scope[0]++,
    s=>s.refuse.navigation_scope[1]++,s=>s.refuse.pending_source_prefix=9766,
    s=>s.refuse.runtime.pending=[1,9766],s=>s.refuse.runtime.hold='busy',
    s=>s.refuse.driver_pending=true,s=>s.refuse.runtime.birth={slot:4},
    s=>delete s.refuse.runtime,s=>s.refuse.error='fault',
    s=>s.medical.runtime.held_prefix=9766,s=>delete s.fire.runtime,
    s=>s.physics.r2_consumer_wait='actual_fire_source_prefix',
    s=>s.navigation.city_hold[0]++,s=>s.physics.r2_people.stamp[1]--,
    s=>s.crowd.state.source.scatter_pending=false,s=>s.random_streams.session.state++,
    s=>s.random_streams.session=crowdBefore.rng,
  ]) {
    const {s,prior}=populationAfterRefuse();
    change(s,prior);
    assert.throws(()=>inspectBatch(s,prior),String(change));
  }
});

test('R1187A manual fifth approach preserves both owners and four credited closures',
  {skip:!process.env.SOP_SCOPE_TRAM},async()=>{
    const {audit}=await import('./audit.mjs');
    const a=audit('scopetram',process.env.SOP_SCOPE_TRAM);
    assert.deepEqual(a.scope,[1,26863]);
    assert.equal(a.refuseObservations,13);
    assert.deepEqual(a.completed.rng,rng(7342078,438021219));
    assert.deepEqual(a.refuse,rng(7342100,1383153071));
    assert.deepEqual(a.population,rng(7342292,1099116694));
    assert.equal(a.accrued,366);
    assert.equal(a.qualification,false);
  });
