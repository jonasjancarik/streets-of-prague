// Bounded ordinary-input R1 observer, hosted by rust-route-smoke's owned child.
// It does not launch a game, mutate physics or generate placements by itself.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
import {pursuit} from './rust-driving-controls.mjs';
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function audit(root) {
  const paths=['rust/Cargo.lock','rust/Cargo.toml','rust/crates/sop-native/Cargo.toml',
    'rust/crates/sop-native/src/native_physics/mod.rs','rust/crates/sop-native/src/native_physics/backend.rs',
    'rust/crates/sop-native/src/native_physics/cook.rs','rust/crates/sop-native/src/native_physics/bins.rs',
    'rust/crates/sop-native/src/native_physics_main/enabled.rs','rust/crates/sop-native/src/native_physics_main/clock.rs',
    'rust/crates/sop-native/src/native_physics_host.rs','rust/crates/sop-native/src/native_physics_io.rs',
    'rust/crates/sop-world/src/bounded/physics.rs','rust/crates/sop-world/src/tile_job/physics_budget.rs',
    'rust/crates/sop-world/src/physics_source.rs','rust/crates/sop-world/src/physics_source/kerbs.rs',
    'public/data/ujezd_now/tiles/2_1.ipr.bin.gz','scripts/rust-rapier-r1-check.mjs'];
  return Object.fromEntries(paths.map(path=>{
    const file=join(root,path);assert(statSync(file).size<=4*1024*1024,'bounded R1 provenance input');
    const bytes=readFileSync(file);
    if(path==='rust/Cargo.lock')assert(/name = "rapier3d-f64"\r?\nversion = "0\.36\.1"/.test(bytes.toString()));
    return [path,{bytes:bytes.length,sha256:createHash('sha256').update(bytes).digest('hex')}];
  }));
}
export function check(s) {
  const p=s.physics;
  assert(p?.requested&&p.compiled&&p.profile==='rapier_r1_mapped_bins_legacy_hatch_proxy','actual R1 owner missing');
  assert.equal(p.error,null);assert(p.ready&&!p.scene?.fault,'required real Source colliders unavailable');
  assert(p.scene.props===2&&p.scene.chunks>0&&p.reservation_bytes===64*1024*1024);
  assert.deepEqual(p.poses.map(x=>x.row),[905,906]);
  assert(p.required.some(t=>t[0]===2&&t[1]===1),'standing/sleeping support pin missing');
  assert(p.poses.every(x=>x.model.flat().every(Number.isFinite)));
  assert(p.poses.every(x=>x.linear_velocity?.length===3&&x.angular_velocity?.length===3
    &&[...x.linear_velocity,...x.angular_velocity].every(Number.isFinite)&&typeof x.proxy_contact==='boolean'),
  'actual bounded rigid velocity/contact diagnostics missing');
  assert(s.bins?.gpu?.ready&&!s.bins.source_error&&!s.bins.view_error,'real retained source bin bank unavailable');
  return p;
}
function retained(s){const p=check(s);return {epoch:p.epoch,steps:p.scene.steps,knocks:p.knocks,poses:p.poses,reservation:p.reservation_bytes};}
export function retreatInput(s,start,target) {
  // Only the external driver's travel heading changes. Actual source car pose,
  // geometry, controls/physics and the already traversed street stay genuine.
  const c=s.game.car;
  const travel={...s,game:{...s.game,car:{...c,h:c.h+Math.PI}}};
  const control=pursuit(travel,0,start,[target],{cruise:1,turnSpeed:.6,arrival:.5});
  assert(!control.reached,'retreat reached old street anchor before clearing detached prop');
  return {throttle:-control.input.throttle,steer:-control.input.steer};
}
function separated(s) {
  const c=s.game.car,g=c.interaction_geometry;
  assert(g&&[g.length,g.width].every(x=>Number.isFinite(x)&&x>0));
  const distance=Math.hypot(g.length,g.width)/2+1.25;
  const detached=check(s).poses.filter(p=>p.detached);
  return detached.length>0&&detached.every(p=>!p.proxy_contact
    &&Math.hypot(c.x-p.model[3][0],c.y+p.model[3][2])>distance);
}
export async function observe({call,step,shot,mark,ready,parkingTurn,inspectBins,walkTo,turnTo,saved,menuReload,source}) {
  let s=await call({op:'status'});check(s);
  const start={elapsed:s.game.elapsed,steps:s.physics.scene.steps};
  s=await parkingTurn(s);
  // The already qualified genuine directed street polyline, up to Petrinska.
  const points=[[.06,-209.74],[.34,-217.46],[10.62,-216.71],[70.15,-212.37]];
  const from=[s.game.car.x,s.game.car.y];let segment=0;
  for(let i=0;i<12000&&segment<points.length;i++) {
    const c=pursuit(s,segment,from,points,{cruise:3.5,turnSpeed:2});
    if(c.reached){segment++;continue;}
    s=await step(c.input);check(s);
  }
  assert.equal(segment,points.length,'ordinary street approach did not complete');
  s=await inspectBins(s); // Genuine E exit, audited road walk/Eye, original E remount.
  check(s);assert.equal(s.physics.knocks,0,'unexpected contact before the mapped-bin approach');
  const target=source.rows.find(r=>r.row===906).point;
  const contactStart=[s.game.car.x,s.game.car.y];let accepted;
  for(let i=0;i<1200;i++) {
    const control=pursuit(s,0,contactStart,[target],{cruise:3.8,turnSpeed:2.8,arrival:.1});
    assert(!control.reached,'actual mapped target reached without an accepted bin contact');
    s=await step(control.input);const p=check(s);
    if(p.knocks){accepted=structuredClone(p.last_knocks);break;}
  }
  assert(accepted?.length,'ordinary Physical input produced no accepted Rapier prop contact');
  assert(accepted.every(k=>[905,906].includes(k.row)&&k.speed>2.5&&k.point.every(Number.isFinite)&&k.normal.every(Number.isFinite)));
  assert(s.physics.poses.some(p=>p.detached),'accepted Source knock did not transition the same prop');
  mark('r1-actual-knock',s);
  for(let i=0;i<360&&speed(s)>.15;i++)s=await step({handbrake:true});
  assert(speed(s)<.15,'ordinary brake did not stop');
  mark('r1-braked-contact',s);
  await shot('r1-contact-braked-third','third');
  const retreatStart=[s.game.car.x,s.game.car.y],collisions=s.game.collisions;
  let retreatSteps=0,retreatDistance=0,best=Infinity,stalled=0;
  while(!separated(s)&&retreatSteps<720) {
    const before=s.game.car;
    s=await step(retreatInput(s,retreatStart,contactStart));retreatSteps++;
    retreatDistance+=Math.hypot(s.game.car.x-before.x,s.game.car.y-before.y);
    const left=Math.hypot(s.game.car.x-contactStart[0],s.game.car.y-contactStart[1]);
    if(left<best-.03){best=left;stalled=0;}else stalled++;
    assert(stalled<180,'ordinary retreat along just-driven street is obstructed');
    assert.equal(s.game.collisions,collisions,'ordinary retreat contacted a real legacy collider');
  }
  assert(separated(s),'ordinary retreat did not clear the real detached-prop contact');
  for(let i=0;i<360&&speed(s)>.15;i++)s=await step({handbrake:true});
  assert(speed(s)<.15&&separated(s),'ordinary brake did not preserve prop separation');
  mark('r1-retreated-clear',s);
  await shot('r1-retreated-clear-third','third');
  s=await step({handbrake:true},600);check(s);
  assert(s.physics.poses.filter(p=>p.detached).every(p=>p.sleeping&&!p.proxy_contact),
    `bounded separated Source support did not settle/sleep: ${JSON.stringify(s.physics.poses)}`);
  const dt=s.game.elapsed-start.elapsed,steps=s.physics.scene.steps-start.steps;
  assert(Math.abs(dt-steps/60)<1e-7,'Game and Rapier fixed boundaries diverged');
  await shot('r1-rest-third','third');await shot('r1-rest-top','overhead');
  await call({op:'pause',value:true});s=await call({op:'status'});
  const frozen={game:s.game,progress:s.progress,physics:retained(s)};
  s=await step({throttle:1},120);
  assert.deepEqual({game:s.game,progress:s.progress,physics:retained(s)},frozen,'pause advanced/replayed physics');
  const generation=s.graphics.generation;await call({op:'gpu_destroy'});
  s=await ready('r1-retained-device-recreation');
  assert.equal(s.graphics.generation,generation+1);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');
  assert.deepEqual({game:s.game,progress:s.progress,physics:retained(s)},frozen,'GPU loss replaced the CPU owner');
  await shot('r1-retained-recreated-third','third');await call({op:'pause',value:false});
  s=await call({op:'interact'});assert.equal(s.game.boarding.play?.kind,'out');
  for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await step({handbrake:true});
  assert(!s.game.driving&&!s.game.boarding.play);
  await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});
  s=await walkTo(source.walking_point,'r1-actual-supported-pedestrian');
  const pose=check(s).poses.find(p=>p.row===906).model;
  await turnTo([pose[3][0],-pose[3][2]]);await call({op:'orbit',yaw:0,pitch:-.28});
  const eye=await shot('r1-rest-pedestrian-eye','eye');
  assert(!eye.game.driving&&eye.camera.eye[1]-eye.ground>=1.5&&eye.camera.eye[1]-eye.ground<=1.95);
  assert(eye.bins.gpu.frame.rigid_visible>0&&eye.capture_draw.furniture_bin_draws>0,'actual rigid source draw absent');
  s=await saved('hand:1');const beforeLoad=retained(s),clock=s.progress.clock;
  s=await menuReload('r1-new-source-scene-after-real-save');
  const loaded=check(s);assert.notEqual(loaded.epoch,beforeLoad.epoch);
  assert.equal(loaded.scene.steps,0);assert(loaded.poses.every(p=>!p.detached),'Source load must reconstruct props, not invent saved Rapier state');
  assert.equal(s.progress.clock,clock);
  await shot('r1-loaded-standing-third','third');mark('r1-source-load-reset',s);
  return {accepted,retreat:{steps:retreatSteps,distance:retreatDistance,direction:'ordinary reverse along just-driven street',
    clear_of_proxy:true},after_contact:beforeLoad,after_load:retained(s),fixed_boundaries:steps,
    source_save_scope:'logical Source save; Rapier internals/prop poses are not serialized',
    legacy_hatch_authority:'temporary kinematic proxy; Rapier exclusively moves detached props',
    visual_review_required:true,performance_qualified:false,audio_contact_qualified:false};
}
export function selfTest(){
  const s={physics:{requested:true,compiled:true,profile:'rapier_r1_mapped_bins_legacy_hatch_proxy',error:null,ready:true,
    scene:{props:2,chunks:7,fault:false},reservation_bytes:64*1024*1024,required:[[2,1]],poses:[905,906].map(row=>({row,model:Array.from({length:4},()=>[0,0,0,1]),linear_velocity:[0,0,0],angular_velocity:[0,0,0],proxy_contact:false}))},
    bins:{gpu:{ready:true},source_error:null,view_error:null}};
  check(s);for(const mutate of [s=>s.physics.error='missing source',s=>s.physics.scene.fault=true,s=>s.physics.poses[1].row=826,s=>s.physics.required=[]]) {
    const bad=structuredClone(s);mutate(bad);assert.throws(()=>check(bad));
  }
  const reverse=retreatInput({game:{car:{x:5,y:0,h:0,vx:0,vy:0}}},[5,0],[0,0]);
  assert(reverse.throttle<0&&Math.abs(reverse.steer)<1e-12);
  assert(separated({...s,game:{car:{x:5,y:0,interaction_geometry:{length:3.9,width:1.75}}},
    physics:{...s.physics,poses:s.physics.poses.map(p=>({...p,detached:true}))}}));
  console.log('Passed bounded R1 observer contract checks; no game/device.');
}
