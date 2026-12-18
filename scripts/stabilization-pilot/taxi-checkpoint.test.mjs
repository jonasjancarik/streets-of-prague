import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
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
