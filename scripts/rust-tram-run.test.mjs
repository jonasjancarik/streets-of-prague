import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,readFileSync,rmSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {nativeTestArgs,auditRun,serviceState,firstChange,sync,comparison,observationCache,drivingClock} from './rust-tram-run.mjs';
import {publishedStreet} from './rust-tram-line9.mjs';

test('a late street publication only reads the same sealed tram step',async()=>{
  const state=(ready,steps=77)=>({
    physics:{r2_requested:true,ready,r2_ready:ready,epoch:1},
    progress:{clock:116619.66},trams:{runtime:{world_steps:steps}},
  });
  const commands=[];
  const ready=state(true);
  assert.equal(await publishedStreet(state(false),async cmd=>{
    commands.push(cmd);
    return ready;
  }),ready);
  assert.deepEqual(commands,[{op:'status'}]);
  assert.equal(await publishedStreet(ready,assert.fail),ready);
  await assert.rejects(publishedStreet(state(false),async()=>state(true,78)),/advanced the tram/);
  const broken=state(false);
  broken.physics.error='support failure';
  await assert.rejects(publishedStreet(broken,assert.fail),/support failure/);
});

test('time accepted driving credits up to a blocked run and freeze before relief',()=>{
  let t=2600,frames=22,requests=17;
  const stats={completed:0,simulated_seconds:0,by_reason:{},readiness_yields:2};
  const read=drivingClock({headless:false,processAt:600,stats,counters:()=>({frames,requests}),now:()=>t});
  t+=1500;
  Object.assign(stats,{completed:180,simulated_seconds:3});
  frames+=9;requests+=12;
  const run=read();
  assert.equal(run.realtime_ratio,2);
  assert.equal(run.startup_ms,2000);
  assert.equal(run.requests,12);
  assert.equal(run.frames,9);
  assert.equal(run.phases.readiness_yields,2);
  stats.completed+=60;frames+=3;t+=5000;
  assert.equal(read().completed,180);
  assert.equal(read().driving_ms,1500);
});

const reply=(tick=0)=>({
  random_streams:{session:{seed:11,state:11,draws:0}},
  replay_checkpoint:{start_synchronized:true,session_draws:0,world_steps:tick,draw_order_sha256:'a'.repeat(64)},
  game:{paused:false},progress:{clock:tick/60},taxi:{},motion:{poses:[]},
  physics:{scene:{steps:tick},r2:{contacts:[],tram_readbacks:[]}},
  traffic:{state:{},poses:[{x:2+tick}]},crowd:{state:{poses:[]}},
  buses:{runtime:{}},trams:{runtime:{pictures:{published:1},trip:{served:1}}},
  fire:{},police:{},streaming:{collision_ready:12,required_missing:0,failed:0,pending_jobs:0},
  stop_waiting:{queues:[]}, parking:{live:{pool_active:21}},
  medical:{runtime:{calls:2}},refuse:{runtime:{vehicles:3}},vehicle_damage:{impacts:0}
});

test('parity fixes time and session identically and only removes output',()=>{
  const flags=nativeTestArgs({city:true,parity:true});
  const hidden=nativeTestArgs({headless:true,city:true,parity:true});
  assert.deepEqual(hidden.filter(f=>f!=='--headless'),flags);
  assert.equal(flags[flags.indexOf('--test-session-seed')+1],String(sync.seed));
  assert.equal(flags[flags.indexOf('--test-initial-time-ms')+1],String(sync.startMs));
  assert.equal(flags[flags.indexOf('--test-place-entropy')+1],String(sync.placeEntropy));
  const service=nativeTestArgs({headless:true,city:true});
  assert(service.includes('--headless')&&!service.includes('--test-render-hz'));
  assert(service.includes('--test-step-budget-ms'));
});

test('input, physical steps and motion form part of every comparison',()=>{
  const a=serviceState(reply());
  assert.equal(a.tick,0);
  assert.deepEqual(a.contacts,[]);
  assert.deepEqual(a.rail,[]);
  assert.equal(a.traffic[0].x,2);
  assert.deepEqual(a.stops.queues,[]);
  assert.equal(a.parking.pool_active,21);
  assert.equal(a.ambulance.calls,2);
  assert.equal(a.refuse.vehicles,3);
  assert.equal(a.damage.impacts,0);
  assert.deepEqual(a.crowd.poses,[]);
  const ref={tick:0,groups:{motion:'abcd',view:'abc'}};
  assert.deepEqual(firstChange(ref,{tick:1,groups:{motion:'abce',view:'abc'}}),['tick','motion']);
  const bad=reply();
  bad.random_streams.session.draws++;
  assert.throws(()=>serviceState(bad),/session state diverges/);
  const unready=reply();
  unready.replay_checkpoint.start_synchronized=false;
  assert.throws(()=>serviceState(unready),/publication gate/);
});

test('only unordered retirement identities compare independently of their enumeration',()=>{
  const s=reply(),a={slot:33,generation:3},b={slot:14,generation:3};
  s.traffic.state.retired_source_ids=[a,b];
  s.traffic.state.profiles=[a,b];
  const before=serviceState(s);
  s.traffic.state.retired_source_ids=[b,a];
  assert.deepEqual(serviceState(s),before);
  s.traffic.state.retired_source_ids=[b,{...a,generation:4}];
  assert.notDeepEqual(serviceState(s),before);
  s.traffic.state.retired_source_ids=[b,a];
  s.traffic.state.profiles=[b,a];
  assert.notDeepEqual(serviceState(s),before);
});

test('paired evidence has a byte cap and separates reference capture time',()=>{
  const small=observationCache(1);
  small.add(0,reply());
  assert.equal(small.take(0),undefined);
  const cache=observationCache();
  cache.add(0,reply());
  assert.deepEqual(JSON.parse(gunzipSync(cache.take(0))),reply());
  assert.equal(cache.take(0),undefined);
  const a={frames:11,headless:false,simulated_seconds:1,completed:60,
    verification:{completed:60,checkpoints:9,observation_cache_ms:10},driving_ms:110};
  const b={...a,headless:true,frames:0,driving_ms:50};
  assert.equal(comparison(a,b).speedup,2);
  assert.throws(()=>comparison(a,{...b,completed:50}));
  assert.throws(()=>comparison(a,{...b,frames:1}));
});

test('compare actual responses and refuse a different action before sending it',async t=>{
  const dir=mkdtempSync(join(tmpdir(),'sop-tram-replay-'));
  t.after(()=>rmSync(dir,{recursive:true,force:true}));
  const from='1798537125189-32372';
  const create=(name,baseline=from)=>{
    const out=join(dir,name);
    mkdirSync(out);
    return auditRun({out,from:baseline,scenario:{direction:'out'},witness:1});
  };
  const action={op:'step',count:6,input:{throttle:1}};
  const receipt=(...frames)=>({batch:{
    completed:frames.length,
    controls_draws_state:frames.map(n=>[{throttle:1},n,n*123]),
    motion_trace:frames.map(()=>Array(5).fill('a'.repeat(16)))
  }});
  for(const [name,source] of [[from,null],['copy',from]]){
    const a=create(name,source);
    a.start(reply());
    await a.next(action,async c=>{
      assert.deepEqual(c,action);
      if(!source)a.receipt(receipt(1,2,3,4,5,6));
      else {
        a.receipt(receipt(1,2));
        a.receipt(receipt());
        a.receipt(receipt(3,4,5,6));
      }
      return reply(6);
    });
    const check=a.finish();
    assert.equal(check.checkpoints,2);
    assert.equal(check.completed,6);
    const observe=n=>JSON.parse(gunzipSync(readFileSync(join(dir,name,`command-${n}.json.gz`))));
    assert.equal(observe(0).tick,0);
    assert.deepEqual(observe(1).traffic,[{x:8}]);
  }
  const input=create('different');
  input.start(reply());
  let sent=false;
  await assert.rejects(input.next({...action,count:7},()=>{sent=true;}),/different pilot decision/);
  assert.equal(sent,false);
  const sim=create('motion');
  sim.start(reply());
  const result=reply(6);
  result.traffic.poses[0].x+=.001;
  await assert.rejects(sim.next(action,()=>{
    sim.receipt(receipt(1,2,3,4,5,6));
    return result;
  }),/traffic/);
  const mid=create('between');
  mid.start(reply());
  await assert.rejects(mid.next(action,()=>{
    mid.receipt(receipt(1,2,30,4,5,6));
    return reply(6);
  }),/samples/);
  const wrong=JSON.parse(readFileSync(join(dir,'between','first-difference.json')));
  assert.equal(wrong.simulation.firstDifferentStep,3);
  assert.deepEqual(wrong.simulation.stepGroups,['inputs_random']);
  const transient=create('walker');
  transient.start(reply());
  await assert.rejects(transient.next(action,()=>{
    const r=receipt(1,2,3,4,5,6);
    r.batch.motion_trace[3][2]='f'.repeat(16);
    transient.receipt(r);
    return reply(6);
  }),/samples/);
  const walker=JSON.parse(readFileSync(join(dir,'walker','first-difference.json')));
  assert.equal(walker.simulation.firstDifferentStep,4);
  assert.deepEqual(walker.simulation.stepGroups,['people']);
  const evidence=JSON.parse(readFileSync(join(dir,'motion','first-difference.json')));
  assert.equal(evidence.simulation.tick,6);
  assert.deepEqual(evidence.simulation.changed,['traffic']);
  assert.throws(()=>auditRun({out:dir,from:'../other'}));
});
