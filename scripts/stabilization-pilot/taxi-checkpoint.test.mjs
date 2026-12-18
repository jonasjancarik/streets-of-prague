import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import fs from 'node:fs';
import { syncBuiltinESMExports } from 'node:module';
import { execute } from './session.mjs';
import { boundary } from './oracle.mjs';
import { taxiProof, startupMismatch, boundaryDifference, differentField } from './taxi-checkpoint.mjs';
import { receipt } from './pilot.mjs';
import { compareCheckpoint } from '../rust-replay-checkpoint.mjs';

// A synthetic observer model for negative controls only.
function fixture() {
  const tile={tile:[1,2],generation:2};
  return {
    physics:{epoch:1,r2:null,r2_ready:true,r2_requested:true,ready:true,world_ready:true,
      error:null,preparing:false,held_source_prefix:false,r2_consumer_wait:null,
      pending_conversion_pin_bytes:0,pending_cook_construction_reservation_bytes:0,
      pending_prior_scene_reservation_bytes:0,pending_source_pin_bytes:0,io:{upgrade:{pending:null}},
      scene:{epoch:1,static_colliders:3,chunks:1,steps:0,shape_reservation_bytes:64,fault:false},
      required:[[1,2]],installed:[structuredClone(tile)]},
    pause_menu:{scene_epoch:1},ground_ready:true,start_screen:{open:false},restoring:false,save:{busy:false},
    progress:{clock:133200},taxi:{state:'Off',agent:null},taxi_mission:{runtime:{id:null}},
    game:{driving:false,boarding:{play:null},walker:{x:0,y:0},paused:false},
    pointer_ui:{focused:true,pressed:false,panel:'none'},
    gamepad:{using:false,connected:null,controls:{throttle:0},error:null,event_backpressure:false},
    traffic:{poses:[{id:1}],state:{}},crowd:{state:{poses:[]}},buses:{runtime:{}},
    police:{runtime:{}},fire:{runtime:{}},satnav:{},
    navigation:{pending_tiles:0,failed_tiles:0,errors:[],city_hold:null,revision:1,tiles:[tile],ready_tiles:1},
    streaming:{pending_jobs:0,required_missing:0,failed:0,cpu_bytes:10,gpu_bytes:11,external_gpu_bytes:2},
    trams:{epoch:1,hold:null,runtime:{actors:[],pictures:{published:2,missing:null}},
      time:{world_steps:0,real_frames:0,pending:null,world_time:0,fixed_remainder_s:0}},
    random_streams:{session:{seed:11,draws:0,state:11},place_entropy:'123',
      transit:{fare_draws:0,last_fare_draw:null,line_waits:0}},
    replay_startup:{target:2,published:2,workers_busy:false,ready:true},presentation_frame_ready:true,
    replay_checkpoint:{version:1,start_synchronized:true,epoch:1,world_steps:0,real_frames:0,
      session_draws:0,draw_order_sha256:'a'.repeat(64),input_owner:'scripted',pending_input:false},
  };
}

function checked(s) {
  const cp=boundary('initial',s,[],[]),proof=taxiProof('initial',s);
  assert.deepEqual(proof.issues,[]);
  Object.assign(cp.groups,proof.groups);
  return cp;
}

test('absent or unsettled physical, navigation, input or consumer evidence blocks a prefix',()=>{
  for(const change of [
    s=>delete s.replay_startup,s=>s.replay_startup.workers_busy=true,s=>s.replay_startup.target++,
    s=>s.replay_checkpoint.input_owner='pad',s=>delete s.replay_checkpoint,s=>s.replay_checkpoint.start_synchronized=false,
    s=>s.replay_checkpoint.session_draws++,s=>s.replay_checkpoint.pending_input=true,
    s=>delete s.replay_checkpoint.input_owner,s=>delete s.replay_checkpoint.draw_order_sha256,
    s=>delete s.random_streams.transit,s=>s.random_streams.session.state++,
    s=>delete s.physics.scene.static_colliders,s=>s.physics.preparing=true,
    s=>delete s.physics.pending_prior_scene_reservation_bytes,s=>s.physics.pending_source_pin_bytes++,
    s=>s.physics.pending_cook_construction_reservation_bytes++,s=>s.physics.pending_conversion_pin_bytes++,
    s=>s.physics.io.upgrade.pending={},s=>s.streaming.pending_jobs++,
    s=>delete s.navigation.tiles[0].generation,s=>s.navigation.pending_tiles++,
    s=>s.physics.installed[0].generation++,s=>s.trams.time.pending={},
    s=>s.gamepad.event_backpressure=true,s=>s.pointer_ui.pressed=true,
    s=>delete s.trams.runtime.pictures.published,s=>delete s.traffic.poses,
  ]) {
    const s=fixture();change(s);
    assert.throws(()=>checked(s),String(change));
  }
});

test('same RNG state cannot mask consumer order, controller, publication or scene changes',()=>{
  const reference=checked(fixture());
  compareCheckpoint(checked(fixture()),reference);
  for(const change of [
    s=>s.replay_checkpoint.draw_order_sha256='b'.repeat(64),s=>{s.gamepad.using=true;s.gamepad.connected=0;s.replay_checkpoint.input_owner='pad'},
    s=>s.physics.scene.static_colliders++,s=>s.physics.scene.shape_reservation_bytes++,
    s=>{s.trams.runtime.pictures.published++;s.replay_startup.published++;s.replay_startup.target++},s=>s.streaming.cpu_bytes++,
    s=>{s.navigation.tiles.push({tile:[2,3],generation:8});s.navigation.ready_tiles++},
    s=>s.taxi_mission.runtime.id='courier',s=>s.traffic.poses[0].id++,
    s=>s.progress.clock++,s=>s.gamepad.controls.throttle=1,
  ]) {
    const s=fixture();change(s);
    const changed=checked(s);
    assert.throws(()=>compareCheckpoint(changed,reference),/replay mismatch/);
  }
});

const root=process.env.SOP_R1187A;
test('R1187A old receipts remain readable, the replay has a pending cook before input',
  {skip:!root},()=>{
    const control=join(root,'platprefixcontrol-1797629200924','trial');
    const replay=join(root,'platprefixreplay-1797629469245','trial');
    const read=(dir,file)=>JSON.parse(readFileSync(join(dir,file+'.json'),'utf8'));
    const baseline=receipt(control,'before-boarding');
    assert.equal(baseline.marks.at(-1).worldTick,1613);
    assert.equal(baseline.taxiCheckpointVersion,undefined);
    const a=read(control,'0-initial'),b=read(replay,'0-initial');
    const missing=['native synchronized boundary','native RNG consumer order','native input owner'];
    assert.deepEqual(taxiProof('initial',a).issues,['replay_startup.target',...missing]);
    assert.deepEqual(taxiProof('before-boarding',read(control,'3-before-boarding')).issues,missing);
    assert.deepEqual(taxiProof('initial',b).issues,['replay_startup.target','physics.preparing','pending_conversion_pin_bytes',
      'pending_cook_construction_reservation_bytes','pending_source_pin_bytes',...missing]);
    assert.deepEqual([a,b].map(x=>x.physics.scene.static_colliders),[31,36]);
    assert.deepEqual([a,b].map(x=>x.navigation.tiles.find(t=>t.tile.join(',')==='55,67').generation),[74,73]);
    const old=boundary('initial',a,[],[]);
    assert.deepEqual(old.groups,baseline.marks[0].groups);
    assert.throws(()=>compareCheckpoint(boundary('initial',b,[],[]),old),/tram, streaming/);
    const proofs=[a,b].map(s=>taxiProof('initial',s).groups);
    for(const k of ['taxiPhysics','taxiNavigation']) assert.notEqual(proofs[0][k],proofs[1][k]);
    assert.equal(read(replay,'result').metrics.commands,0);
  });

test('field diagnostics preserve absence, nested indices and zero',()=>{
  const a=fixture(),b=fixture();
  b.navigation.tiles[0].generation++;
  assert.deepEqual(boundaryDifference(a,b),{field:'navigation.tiles[0].generation',expected:2,actual:3});
  assert.deepEqual(differentField({pending:null},{}),{field:'pending',expected:null,actual:{missing:true}});
  assert.deepEqual(differentField({clock:1},{clock:0}),{field:'clock',expected:1,actual:0});
});

const stopped=process.env.SOP_PLAT_GATE;
test('R1189 timed out before pilot entry with a real joined replacement and no input',
  {skip:!stopped},()=>{
    const read=n=>JSON.parse(readFileSync(join(stopped,n+'.json'),'utf8'));
    for(const n of ['bench-ready','last']) {
      const s=read(n);
      assert.deepEqual(startupMismatch(s),{field:'replay_startup.published',expected:1024,actual:3});
      assert.deepEqual(taxiProof('initial',s).issues,['replay_startup.published','physics replacement',
        'streaming readiness','native synchronized boundary']);
      assert.equal(s.physics.io.upgrade.pending.cpu_ready,true);
      assert.equal(s.physics.io.upgrade.pending.uploaded,0);
      assert.equal(s.replay_checkpoint.session_draws,33295);
    }
    assert.equal(read('measurement').completedFrames,0);
    assert.equal(read('result').elapsed,201040);
  });

// Exercise the real session and serialized receipt reader using only in-memory
// files in this isolated node:test process. A change at tick 4 disappears at
// tick 5, so all marks and the final fare would match without suffix checks.
test('known-start replay rejects transient drift even when the paid receipt is identical',async t=>{
  const files=new Map();
  const dir=name=>resolve('scripts/stabilization-pilot',name);
  t.mock.method(fs,'mkdirSync',()=>{});
  t.mock.method(fs,'writeFileSync',(path,data)=>files.set(path,data));
  t.mock.method(fs,'appendFileSync',(path,data)=>files.set(path,(files.get(path)??'')+data));
  t.mock.method(fs,'readFileSync',path=>{assert(files.has(path),basename(path));return files.get(path);});
  syncBuiltinESMExports();
  try {
    const config={pilot:'taxi',level:'L2',runner:'pilot',build:'fixture',start:'test',profile:'fresh',
      environment:'synthetic',scenario:'negative control',actors:'fixture',clock:133200,seed:11,
      map:'beta-1fc762a18d6a',source:'ce295e034',ordinaryStart:true,isolatedProfile:true,
      suppressed:[],replay:false};
    const driver=(mutate,changeAt=4)=>{
      let tick=0;
      return {async call(cmd){
        if(cmd.op==='step') tick++;
        const s=fixture(),id={slot:13,generation:1};
        s.native_build={commit:config.build};
        s.traffic.poses=[{id,class:'car',h:0,loose:false,transform:{origin:[0,0,0]}}];
        s.progress.money=tick>=5?9950:10000;
        s.progress.clock+=tick/60;
        s.game.view='eye';
        s.game.walker.h=0;
        s.trams.runtime.passengers={doors:false};
        s.refuse={pending_source_prefix:null,navigation_scope:null};
        s.medical={pending_source_prefix:null};
        s.fire.pending_source_prefix=null;
        Object.assign(s.taxi,{state:tick===1?'Waiting':tick>=2&&tick<=4?'Riding':'Off',
          wait:90,metres:tick===4?210:0,scale:1,note:tick>=5?'Zipp   50 Kč   Arrived':'',
          destination:tick===3||tick===4?0:null});
        if(tick>0&&tick<5) {
          s.taxi.agent={id:{...id},firm:'Zipp',x:1,y:0,speed:0,fare:tick===4?50:45,
            heading:0,route_edge:'edge',station:0,stop_edge:'edge',stop_station:1,left:1,final:true};
          s.pickup_traffic=[{id}];
        }
        if(tick) {
          delete s.replay_startup;
          s.gamepad.connected=0;
          s.trams.time.world_steps=s.trams.time.real_frames=tick;
          s.replay_checkpoint.world_steps=s.replay_checkpoint.real_frames=tick;
          s.physics.scene.steps=tick;
          s.physics.r2={active:true,pending_contacts:false,pending_knock_confirmation:0};
          s.batch={requested:1,completed:1,reason:'complete',controls_draws_state:[[{throttle:0},0,11]]};
        }
        if(tick===changeAt) mutate?.(s);
        return s;
      }};
    };
    const journey=async({step,mark,stage})=>{
      for(const name of ['before-boarding','seated','destination','ride','exit','end']) {
        stage(name);
        const s=await step({},1);
        if(name!=='ride'&&name!=='end') mark(name,s);
      }
      return {paid:50,destination:0};
    };
    const reference=dir('memory-control'),repeat=dir('memory-repeat');
    await execute(config,driver(),reference,journey);
    const baseline=receipt(reference,'before-boarding');
    const replay={...config,replay:true,through:'before-boarding'};
    const success=await execute(replay,driver(),repeat,journey,baseline);
    assert.equal(success.prefixCheckedThrough,'before-boarding');
    assert.equal(success.continuationCheckedThrough,'end');
    assert.equal(success.metrics.effectiveFrames,6);
    await assert.rejects(execute(replay,driver(),repeat,journey,
      {...baseline,marks:baseline.marks.slice(0,2)}),/missing taxi continuation/);
    for(const [at,field,change] of [
      [0,'replay_startup.published',s=>s.replay_startup.published--],
      [1,'physics.scene.static_colliders',s=>s.physics.scene.static_colliders++],
    ]) {
      await assert.rejects(execute(replay,driver(change,at),repeat,journey,baseline));
      const {firstDivergence:first}=JSON.parse(files.get(join(repeat,'result.json')));
      assert.equal(first.difference.field,field);
      assert(first.observed_ms>=0);
      assert.equal(first.realFrames,at);
    }
    const stalled=driver(s=>{
      Object.assign(s.batch,{completed:0,controls_draws_state:[],reason:'ground'});
      s.trams.time.world_steps=s.trams.time.real_frames=s.physics.scene.steps=3;
      s.replay_checkpoint.world_steps=s.replay_checkpoint.real_frames=3;
    });
    await assert.rejects(execute(replay,stalled,repeat,journey,baseline));
    const retry=JSON.parse(files.get(join(repeat,'result.json'))).metrics.retryCosts.ride;
    assert.equal(retry.zeroCompleted,1);
    assert(retry.wall_ms>=0);
    for(const [field,change] of [
      ['taxiFrame.clock',s=>s.progress.clock++],
      ['taxiFrame.sync.draw_order_sha256',s=>s.replay_checkpoint.draw_order_sha256='e'.repeat(64)],
      ['taxiFrame.actor.id.slot',s=>s.taxi.agent.id.slot++],
      ['taxiFrame.actor.stopStation',s=>s.taxi.agent.stop_station++],
      ['taxiFrame.wallet',s=>s.progress.money-=50],
      ['taxiFrame.actor.fare',s=>s.taxi.agent.fare+=5],
      ['taxiFrame.state',s=>s.taxi.state='Off'],
      ['controls.throttle',s=>s.batch.controls_draws_state[0][0].throttle=1],
    ]) {
      await assert.rejects(execute(replay,driver(change),repeat,journey,baseline));
      const failed=JSON.parse(files.get(join(repeat,'result.json')));
      assert.equal(failed.completed,false);
      assert.equal(failed.firstDivergence.difference.field,field);
      assert.equal(failed.firstDivergence.stage,'ride');
      assert(failed.metrics.continuation_ms>=0);
    }
  } finally {
    t.mock.restoreAll();
    syncBuiltinESMExports();
  }
});
