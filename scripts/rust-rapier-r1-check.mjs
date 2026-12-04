import {sceneBudget} from './rust-physics-scene-budget.mjs';
// Bounded ordinary-input R1 observer, hosted by rust-route-smoke's owned child.
// It does not launch a game, mutate physics or generate placements by itself.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
import {pursuit} from './rust-driving-controls.mjs';
import {authenticateInitialFacadeCache} from './rust-facade-cache-auth.mjs';
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function audit(root,facadeDirectory=null) {
  const paths=['rust/Cargo.lock','rust/Cargo.toml','rust/crates/sop-native/Cargo.toml',
    'rust/crates/sop-native/src/native_physics/mod.rs','rust/crates/sop-physics/src/engine/mod.rs','rust/crates/sop-physics/src/engine/backend.rs',
    'rust/crates/sop-physics/src/engine/cook.rs','rust/crates/sop-physics/src/engine/bins.rs',
    'rust/crates/sop-native/src/native_physics_main/enabled.rs','rust/crates/sop-native/src/native_physics_main/clock.rs',
    'rust/crates/sop-native/src/native_physics_host.rs','rust/crates/sop-native/src/native_physics_io.rs',
    'rust/crates/sop-world/src/bounded/physics.rs','rust/crates/sop-world/src/tile_job/physics_budget.rs',
    'rust/crates/sop-world/src/physics_source.rs','rust/crates/sop-world/src/physics_source/kerbs.rs',
    'public/data/ujezd_now/tiles/2_1.ipr.bin.gz','scripts/rust-rapier-r1-check.mjs'];
  const inputs=Object.fromEntries(paths.map(path=>{
    const file=join(root,path);assert(statSync(file).size<=4*1024*1024,'bounded R1 provenance input');
    const bytes=readFileSync(file);
    if(path==='rust/Cargo.lock')assert(/name = "rapier3d-f64"\r?\nversion = "0\.36\.1"/.test(bytes.toString()));
    return [path,{bytes:bytes.length,sha256:createHash('sha256').update(bytes).digest('hex')}];
  }));
  if(facadeDirectory)inputs.facades=authenticateInitialFacadeCache({directory:facadeDirectory,
    data:join(root,'public/data/ujezd_now'),indexRaw:readFileSync(join(root,'public/data/ujezd_now/index.json')),point:[2.7,-184]});
  return inputs;
}
const families=['stone','display','atlas','shop_sign','paint','metal','finish','masonry'];
export function facadeSnapshot(s,proof) {
  if(!proof)return null;
  assert(s.facades?.requested&&s.facades.errors.length===0,'R1 fine cache rejected');
  assert(typeof proof.tile==='string'&&/^\d+_\d+$/.test(proof.tile),'actual authenticated facade tile required');
  const tile=proof.tile.split('_').map(Number);
  const home=s.facades.tiles.find(t=>t.ticket.tile[0]===tile[0]&&t.ticket.tile[1]===tile[1]);
  assert(home&&['coarse','fine'].includes(home.readiness),'captured Home fine buffers not atomically published');
  assert.equal(home.groups,proof.groups);assert(home.primary_triangles>0&&home.parents>0&&home.facade_chunks>0);
  assert(home.tile_cpu_bytes<=96*1024*1024&&home.tile_cpu_bytes>=home.prepared_cpu_bytes,'actual captured fine tile retained bound');
  const {readiness,...owned}=home;return owned;
}
export function checkFacadeCapture(s,view,name,proof) {
  if(!proof)return;
  facadeSnapshot(s,proof);
  if(view==='overhead')for(const family of families)
    assert.equal(s.capture_draw[`world_${family}_draws`],0,'fine source family leaked into normal overhead');
  if(['cold-third','r1-facade-walking-eye'].includes(name)) {
    assert(s.capture_draw.world_stone_draws>0,'fine source stone absent from the actual street capture');
    for(const family of families)assert.equal(s.capture_draw[`world_${family}_fallback_draws`],0,'source family unexpectedly used FlatLit');
  }
}
export function check(s) {
  const p=s.physics;
  assert(p?.requested&&p.compiled&&p.profile==='rapier_r1_mapped_bins_legacy_hatch_proxy','actual R1 owner missing');
  assert.equal(p.error,null);assert(p.ready&&!p.scene?.fault,'required real Source colliders unavailable');
  const rows=p.home_rows??[905,906],home=p.home??[2,1];
  const managed=(p.boards?.active?.length??0)+(p.benches?.active?.length??0);
  assert(rows.length+managed<=32&&new Set(rows).size===rows.length&&p.scene.props===rows.length+managed&&p.scene.chunks>0);sceneBudget(p);
  assert.deepEqual(p.poses.map(x=>x.row),rows);
  assert(p.required.some(t=>t[0]===home[0]&&t[1]===home[1]),'standing/sleeping support pin missing');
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
const sameTile=(ticket,tile)=>ticket?.tile?.[0]===tile[0]&&ticket?.tile?.[1]===tile[1];
export function neighborStatus(s) {
  const p=s.physics,u=p?.io?.upgrade;
  assert(p?.requested&&p.compiled&&p.epoch>0&&!p.error&&!p.scene?.fault,'neighbor CPU scene failed');
  assert(u&&u.error===null,`captured neighbor refused: ${JSON.stringify(u)}`);
  sceneBudget(p);
  const cpuLimit=p.io.cpu_admission?.limit_bytes??768*1024*1024;
  assert.equal(cpuLimit,(p.io.cpu_admission?.limit_bytes!==undefined&&p.r2_requested&&p.owner_record_reservation_bytes===19*1024*1024?800:768)*1024*1024,'declared neighbor mode budget');
  assert(p.io.cache_cpu_bytes_including_temporary<=cpuLimit,'inclusive captured-neighbor CPU bound');
  assert(Array.isArray(p.installed)&&p.installed.some(t=>sameTile(t,p.home??[2,1])),'Home collider/pin was lost');
  assert(p.poses.filter(x=>x.detached).every(x=>x.sleeping&&!x.proxy_contact),'sleeping Home prop changed while crossing');
  assert(!u.pending||u.pending.worker_reservation_bytes===384*1024*1024,'wrong upgrade worker reservation');
  if(u.wait==='failed_source_or_preflight')assert.fail(`required neighbor source failed: ${u.error}`);
  return {p,u};
}
async function observeNeighbor({call,step,shot,mark}) {
  let s=await call({op:'status'});check(s);
  const start=[s.game.car.x,s.game.car.y],epoch=s.physics.epoch,
    sleeping=structuredClone(s.physics.poses),collisions=s.game.collisions,
    initial=s.physics.io.upgrade.published;
  // The same mapped Petrinska -> Janackovo street centre points used by the
  // ordinary route. 2_1/2_2 boundary is north=-56.12, not an invented connector.
  const north=[[75.16,-212.19],[71.71,-115.05],[68.18,-47.98],[67.31,-35.66]];
  // Keep the actual post-contact heading. Start in the existing Source gear
  // direction that faces the first street segment; no forced U-turn/pose patch.
  const outboundReverse=(north[0][0]-start[0])*Math.cos(s.game.car.h)
    +(north[0][1]-start[1])*Math.sin(s.game.car.h)<0;
  const samples=[];let held=0,reverseSteps=0,reverseDistance=0,wasInstalled=false;
  async function drive(points,reverse,label) {
    const from=[s.game.car.x,s.game.car.y],until=Date.now()+120000;
    let segment=0,best=Infinity,stalled=0;
    for(let i=0;i<18000&&segment<points.length&&Date.now()<until;i++) {
      const {p,u}=neighborStatus(s);
      assert.equal(p.epoch,epoch);assert.equal(s.game.collisions,collisions,'crossing hit an actual legacy collider');
      if(!p.ready) {
        assert(u.wait!=='required_gameplay_or_camera_cpu_pins'&&u.wait!=='other_retained_worker_cpu',
          `required crossing is held by real retained owners: ${JSON.stringify(u)}`);
        const before={elapsed:s.game.elapsed,steps:p.scene.steps};
        s=await step({handbrake:true});held++;
        // fixedStepper waits through zero-completion readiness receipts; it
        // returns exactly ONE actual step after the real owner becomes ready.
        assert(s.physics.ready&&s.physics.scene.steps===before.steps+1
          &&Math.abs(s.game.elapsed-before.elapsed-1/60)<1e-8,
          'preparation did not resume at one coherent Game/Rapier boundary');
        await new Promise(resolve=>setTimeout(resolve,16));
        continue;
      }
      const car=s.game.car;
      const travel=reverse?{...s,game:{...s.game,car:{...car,h:car.h+Math.PI}}}:s;
      const c=pursuit(travel,segment,from,points,{cruise:3.5,turnSpeed:2,arrival:1.5});
      if(c.reached){segment++;best=Infinity;stalled=0;continue;}
      const input=reverse?{throttle:-c.input.throttle,steer:-c.input.steer}:c.input;
      s=await step(input);
      if(reverse){reverseSteps++;reverseDistance+=Math.hypot(s.game.car.x-car.x,s.game.car.y-car.y);}
      const left=Math.hypot(s.game.car.x-points[segment][0],s.game.car.y-points[segment][1]);
      if(left<best-.03){best=left;stalled=0;}else stalled++;
      assert(stalled<600,`${label}: ordinary street controls are obstructed`);
      wasInstalled||=s.physics.installed.some(t=>sameTile(t,[2,2]));
    }
    assert.equal(segment,points.length,`${label}: actual fixed-step/wall bounds exhausted`);
    for(let i=0;i<360&&speed(s)>.15;i++)s=await step({handbrake:true});
    assert(speed(s)<.15,`${label}: ordinary stop failed`);
    const {p,u}=neighborStatus(s);
    samples.push({label,car:{x:s.game.car.x,y:s.game.car.y},installed:p.installed,
      required:p.required,shapes:p.scene.shape_reservation_bytes,upgrade:structuredClone(u)});
    mark(label,s);
  }
  await drive(north,outboundReverse,'r1-neighbor-crossed-2_2');
  assert(wasInstalled&&s.physics.installed.some(t=>sameTile(t,[2,2])),'genuine neighboring colliders absent across boundary');
  assert(s.physics.io.upgrade.published>initial,'ordinary resident was not transactionally upgraded');
  await shot('r1-neighbor-third','third');await shot('r1-neighbor-top','overhead');
  await drive([...north.slice(0,-1).reverse(),start],!outboundReverse,'r1-neighbor-returned-home');
  // Give the ordinary frame boundary a chance to retire unneeded colliders;
  // no cache eviction command, terrain mutation or forced prop sleep.
  for(let i=0;i<120&&s.physics.installed.some(t=>sameTile(t,[2,2]));i++) {
    s=await step({handbrake:true});await new Promise(resolve=>setTimeout(resolve,16));
  }
  assert(!s.physics.required.some(t=>t[0]===2&&t[1]===2));
  assert(!s.physics.installed.some(t=>sameTile(t,[2,2])),'unneeded collider did not retire independently');
  assert.deepEqual(s.physics.poses,sleeping,'crossing changed sleeping Home prop owner/pose');
  await shot('r1-neighbor-returned-third','third');
  return {samples,preparation_observed_step_requests:held,reverse_steps:reverseSteps,reverse_distance:reverseDistance,
    combined_shape_limit:sceneBudget(s.physics),neighbor_retired:true,
    optional_residency_scope:'distant optional tiles may retire for bounded cooking; camera/gameplay/support remain protected',
    movement:{outbound:outboundReverse?'reverse':'forward',return:outboundReverse?'forward':'reverse',
      path:'mapped street, same traversed street on return; actual post-contact heading retained'}};
}
export async function observe({call,step,shot,mark,ready,parkingTurn,inspectBins,walkTo,turnTo,saved,menuReload,source,facadeProof=null,neighborCheck=false,neighborObserver=null}) {
  let s=await call({op:'status'});check(s);
  assert.deepEqual(s.physics.home_rows??[905,906],source.rows.map(r=>r.row),'actual admitted rows differ from source audit');
  if(source.home)assert.deepEqual(s.physics.home,source.home);
  const contactRow=source.contact_row??906;
  const start={elapsed:s.game.elapsed,steps:s.physics.scene.steps};
  s=await parkingTurn(s);
  // The already qualified genuine directed street polyline, up to Petrinska.
  const points=source.approach_points??[[.06,-209.74],[.34,-217.46],[10.62,-216.71],[70.15,-212.37]];
  const from=[s.game.car.x,s.game.car.y];let segment=0;
  for(let i=0;i<12000&&segment<points.length;i++) {
    const c=pursuit(s,segment,from,points,{cruise:3.5,turnSpeed:2});
    if(c.reached){segment++;continue;}
    s=await step(c.input);check(s);
  }
  assert.equal(segment,points.length,'ordinary street approach did not complete');
  s=await inspectBins(s); // Genuine E exit, audited road walk/Eye, original E remount.
  check(s);assert.equal(s.physics.knocks,0,'unexpected contact before the mapped-bin approach');
  let approachReposition=null;
  if(source.contact_reverse_point) {
    const from=[s.game.car.x,s.game.car.y],target=source.contact_reverse_point,
      collisions=s.game.collisions;let count=0,distance=0,best=Infinity,stalled=0,reached=false;
    assert(Math.hypot(target[0]-from[0],target[1]-from[1])<30,'bounded just-driven street reposition');
    for(;count<2400;count++) {
      const c=s.game.car,travel={...s,game:{...s.game,car:{...c,h:c.h+Math.PI}}},
        ctl=pursuit(travel,0,from,[target],{cruise:1.4,turnSpeed:1,arrival:.5});
      if(ctl.reached){reached=true;break;}
      s=await step({throttle:-ctl.input.throttle,steer:-ctl.input.steer});check(s);
      distance+=Math.hypot(s.game.car.x-c.x,s.game.car.y-c.y);
      assert.equal(s.game.collisions,collisions,'ordinary reverse contacted a genuine collider');
      assert.equal(s.physics.knocks,0,'unexpected prop contact while reversing along the street');
      const left=Math.hypot(s.game.car.x-target[0],s.game.car.y-target[1]);
      if(left<best-.03){best=left;stalled=0;}else stalled++;
      assert(stalled<240,'ordinary reverse reposition is obstructed');
    }
    assert(reached,'ordinary reverse did not reach the just-driven source segment');
    s=await step({handbrake:true},180);check(s);
    assert.equal(s.game.collisions,collisions);assert.equal(s.physics.knocks,0);
    approachReposition={from,target,steps:count,distance,direction:'ordinary reverse',source:source.contact_reverse_source};
    mark('r1-ordinary-contact-reposition',s);
  }
  const target=source.rows.find(r=>r.row===contactRow).point;
  const contactStart=[s.game.car.x,s.game.car.y],contactCollisions=s.game.collisions;let accepted;
  for(let i=0;i<1200;i++) {
    const control=pursuit(s,0,contactStart,[target],{cruise:3.8,turnSpeed:2.8,arrival:.1});
    assert(!control.reached,'actual mapped target reached without an accepted bin contact');
    s=await step(control.input);const p=check(s);
    if(approachReposition)assert.equal(s.game.collisions,contactCollisions,'mapped-bin approach hit a genuine legacy collider');
    if(p.knocks){accepted=structuredClone(p.last_knocks);break;}
  }
  assert(accepted?.length,'ordinary Physical input produced no accepted Rapier prop contact');
  if(approachReposition)assert(accepted.some(k=>k.row===contactRow),'selected genuine bin contact absent');
  assert(accepted.every(k=>source.rows.some(r=>r.row===k.row)&&k.speed>2.5&&k.point.every(Number.isFinite)&&k.normal.every(Number.isFinite)));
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
  const frozenFacades=facadeSnapshot(s,facadeProof);
  s=await step({throttle:1},120);
  assert.deepEqual({game:s.game,progress:s.progress,physics:retained(s)},frozen,'pause advanced/replayed physics');
  const generation=s.graphics.generation;await call({op:'gpu_destroy'});
  s=await ready('r1-retained-device-recreation');
  assert.equal(s.graphics.generation,generation+1);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');
  assert.deepEqual({game:s.game,progress:s.progress,physics:retained(s)},frozen,'GPU loss replaced the CPU owner');
  assert.deepEqual(facadeSnapshot(s,facadeProof),frozenFacades,'GPU loss replaced fine tile/whole-parent owner');
  await shot('r1-retained-recreated-third','third');await call({op:'pause',value:false});
  let neighbor=null;
  if(neighborCheck||neighborObserver) {
    neighbor=await (neighborObserver??observeNeighbor)({call,step,shot,mark});
    s=await call({op:'status'});check(s);
  }
  s=await call({op:'interact'});assert.equal(s.game.boarding.play?.kind,'out');
  for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await step({handbrake:true});
  assert(!s.game.driving&&!s.game.boarding.play);
  await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});
  s=await walkTo(source.walking_point,'r1-actual-supported-pedestrian');
  const pose=check(s).poses.find(p=>p.row===contactRow).model;
  await turnTo([pose[3][0],-pose[3][2]]);await call({op:'orbit',yaw:0,pitch:-.28});
  const eye=await shot('r1-rest-pedestrian-eye','eye');
  assert(!eye.game.driving&&eye.camera.eye[1]-eye.ground>=1.5&&eye.camera.eye[1]-eye.ground<=1.95);
  assert(eye.bins.gpu.frame.rigid_visible>0&&eye.capture_draw.furniture_bin_draws>0,'actual rigid source draw absent');
  s=await saved('hand:1');const beforeLoad=retained(s),clock=s.progress.clock;
  s=await menuReload('r1-new-source-scene-after-real-save');
  const loaded=check(s);assert.notEqual(loaded.epoch,beforeLoad.epoch);
  assert.equal(loaded.scene.steps,0);assert(loaded.poses.every(p=>!p.detached),'Source load must reconstruct props, not invent saved Rapier state');
  assert.equal(s.progress.clock,clock);
  assert.deepEqual(facadeSnapshot(s,facadeProof),frozenFacades,'same-map Source load lost authenticated fine tile ownership');
  await shot('r1-loaded-standing-third','third');mark('r1-source-load-reset',s);
  return {accepted,neighbor,approach_reposition:approachReposition,retreat:{steps:retreatSteps,distance:retreatDistance,direction:'ordinary reverse along just-driven street',
    clear_of_proxy:true},after_contact:beforeLoad,after_load:retained(s),fixed_boundaries:steps,
    fine_facades:facadeProof?{authentication:facadeProof,owner:facadeSnapshot(s,facadeProof),
      scope:'complete selected parent groups only; other coarse buildings retained; source colliders/support unchanged'}:null,
    source_save_scope:'logical Source save; Rapier internals/prop poses are not serialized',
    legacy_hatch_authority:'temporary kinematic proxy; Rapier exclusively moves detached props',
    visual_review_required:true,performance_qualified:false,audio_contact_qualified:false};
}
export function selfTest(){
  const s={physics:{requested:true,compiled:true,profile:'rapier_r1_mapped_bins_legacy_hatch_proxy',error:null,ready:true,
    scene:{props:2,chunks:7,fault:false,owned_bytes:40000,shape_reservation_bytes:10000000},reservation_bytes:64*1024*1024,required:[[2,1]],poses:[905,906].map(row=>({row,model:Array.from({length:4},()=>[0,0,0,1]),linear_velocity:[0,0,0],angular_velocity:[0,0,0],proxy_contact:false}))},
    bins:{gpu:{ready:true},source_error:null,view_error:null}};
  check(s);for(const mutate of [s=>s.physics.error='missing source',s=>s.physics.scene.fault=true,s=>s.physics.poses[1].row=826,s=>s.physics.required=[]]) {
    const bad=structuredClone(s);mutate(bad);assert.throws(()=>check(bad));
  }
  const reverse=retreatInput({game:{car:{x:5,y:0,h:0,vx:0,vy:0}}},[5,0],[0,0]);
  assert(reverse.throttle<0&&Math.abs(reverse.steer)<1e-12);
  assert(separated({...s,game:{car:{x:5,y:0,interaction_geometry:{length:3.9,width:1.75}}},
    physics:{...s.physics,poses:s.physics.poses.map(p=>({...p,detached:true}))}}));
  const proof={tile:'2_1',groups:15},fine={facades:{requested:true,errors:[],tiles:[{ticket:{tile:[2,1],generation:1},readiness:'coarse',groups:15,
    parents:4,primary_triangles:10,facade_chunks:2,tile_cpu_bytes:64*1024*1024,prepared_cpu_bytes:22*1024*1024}]},
    capture_draw:Object.fromEntries(families.flatMap(f=>[[`world_${f}_draws`,0],[`world_${f}_fallback_draws`,0]]))};
  checkFacadeCapture(fine,'overhead','normal-top',proof);
  const restored={...fine,physics:{home:[2,0]}};
  assert.equal(facadeSnapshot(restored,proof).groups,15,'restored Scene home cannot retarget an authenticated cache proof');
  assert.throws(()=>facadeSnapshot(restored,{...proof,tile:'2_0'}));
  fine.capture_draw.world_stone_draws=1;checkFacadeCapture(fine,'eye','r1-facade-walking-eye',proof);
  const bad=structuredClone(fine);bad.facades.tiles[0].tile_cpu_bytes=97*1024*1024;
  assert.throws(()=>facadeSnapshot(bad,proof));
  assert.throws(()=>checkFacadeCapture(fine,'overhead','normal-top',proof));
  const neighbor={physics:{...s.physics,epoch:1,installed:[{tile:[2,1],generation:1}],
    scene:{...s.physics.scene,shape_reservation_bytes:55_004_480},
    io:{cache_cpu_bytes_including_temporary:700*1024*1024,upgrade:{error:null,pending:{worker_reservation_bytes:384*1024*1024}}}}};
  neighborStatus(neighbor);
  const praha=structuredClone(neighbor);praha.physics.home=[52,61];praha.physics.installed=[{tile:[52,61],generation:1}];neighborStatus(praha);
  praha.physics.installed=[{tile:[2,1],generation:1}];assert.throws(()=>neighborStatus(praha));
  for(const mutate of [s=>s.physics.installed=[],s=>s.physics.io.upgrade.error='MissingTerrain',
    s=>s.physics.io.cache_cpu_bytes_including_temporary=769*1024*1024,
    s=>s.physics.scene.shape_reservation_bytes=64*1024*1024]) {
    const bad=structuredClone(neighbor);mutate(bad);assert.throws(()=>neighborStatus(bad));
  }
  console.log('Passed bounded R1 observer contract checks; no game/device.');
}
