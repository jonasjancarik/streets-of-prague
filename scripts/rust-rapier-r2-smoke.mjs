import {sceneBudget,selfTest as sceneBudgetTest} from './rust-physics-scene-budget.mjs';
// Owned real Praha runner; this file never creates a solver, pose or fake route.
import assert from 'node:assert/strict';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
import {main as ownedMain,selfTest as sourceTest} from './rust-rapier-praha-smoke.mjs';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {nearestFrontDoor} from './rust-courier-smoke.mjs';
import {originalHatch} from './rust-courier-route.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {checkLocalR2,scenePropCounts} from './rust-rapier-r2-local.mjs';
import {facadeSnapshot} from './rust-rapier-r1-check.mjs';
import {observeWeather,checkTires,selfTest as tireTest} from './rust-rapier-r2-weather.mjs';
import {observeProps,selfTest as propTest} from './rust-rapier-r2-props.mjs';
import {observeRiders,naturalM013,selfTest as riderTest} from './rust-rapier-r2-riders.mjs';
import {selfTest as trunkTest} from './rust-rapier-r2-trunks.mjs';
import {sedanCollector,vanCollector,namedRoadCollector,selfTest as sedanTest} from './rust-rapier-r2-sedans.mjs';
import {npcPropCollector,selfTest as npcPropTest} from './rust-rapier-r2-npc-props.mjs';
const profile='rapier_r2_original_hatch_kinematic_legacy_proxies',wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const finite=(v,n)=>Array.isArray(v)&&v.length===n&&v.every(Number.isFinite),same=(a,b)=>a[0]===b[0]&&a[1]===b[1];
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function validate(s){
 naturalM013(s);
 assert(!s.physics?.r2_unsupported_trunk,`unsupported genuine standing-trunk contact: ${JSON.stringify(s.physics?.r2_unsupported_trunk)}`);
 // A zero-step preparation hold can wait for an actual same-epoch graph job.
 // Missing consumers without such work remain immediate semantic refusals.
 const nav=s.navigation,metadata=nav?.metadata;
 const preparing=s.physics?.r2_consumer_wait==='actual_car_graph'
  &&Number.isSafeInteger(s.physics.epoch)&&s.physics.epoch>0
  &&s.batch?.completed===0&&s.batch.reason==='preparing'
  &&!nav?.errors?.length&&!metadata?.errors?.length
  &&(nav?.pending_tiles>0||(metadata?.pending_jobs>0&&metadata.pending?.epoch===s.physics.epoch));
 const originalSplice=s.physics?.r2_consumer_wait==='actual_source_loose_original_retirement'
  &&s.physics.held_source_prefix===true&&s.batch?.reason==='preparing'
  &&s.player_vehicle?.original_present===false&&s.physics.r2?.original_present===false
  &&Number.isSafeInteger(s.motion?.loose_life?.sequence);
 assert(!s.physics?.r2_consumer_wait||preparing||originalSplice,`required legacy contact consumer unavailable: ${s.physics?.r2_consumer_wait}`);
}
export function check(s){
 validate(s);const p=s.physics;
 assert(p?.requested&&p.compiled&&p.r2_requested&&p.profile===profile&&p.ready&&p.r2_ready&&!p.error&&!p.scene?.fault,'real R2 owner/readiness unavailable');
 sceneBudget(p);
 const props=scenePropCounts(p);
 assert(p.home_rows.length+props.boards+(p.scene.furniture_pool===undefined?props.benches:0)<=32&&p.scene.props===p.home_rows.length+props.boards+props.benches+props.posts&&p.poses.length===p.home_rows.length);
 assert.deepEqual(p.poses.map(x=>x.row),p.home_rows);assert(p.required.some(t=>same(t,p.home)),'same Scene lost genuine source support');
 if(!p.scene.steps){assert(p.r2===null||p.r2.active);return p;}
 if(s.player_vehicle?.original_present===false&&!s.game.driving){
  checkLocalR2(s,{ready:true});assert.equal(p.r2.original_present,false);assert.equal(p.r2.readback,null,'retired Original retained solver readback');return p;
 }
 const r=p.r2,m=r?.readback?.motion;
 assert(r?.active&&!r.pending_contacts&&m?.owner===p.epoch&&m.sequence===p.scene.steps,'single dynamic owner/step receipt mismatch');
 for(const a of ['linear_velocity','angular_velocity'])assert(finite(m[a],3));
 for(const a of ['wheel_rotation','wheel_steering','suspension_length'])assert(finite(m[a],4));
 assert(Array.isArray(m.wheel_contact)&&m.wheel_contact.length===4&&m.wheel_contact.every(v=>typeof v==='boolean'));
 assert(finite(r.readback.travel,4)&&Number.isFinite(m.up)&&typeof m.sleeping==='boolean');
 assert(r.readback.model.length===4&&r.readback.model.every(a=>finite(a,4))&&finite(r.readback.position,2));
 assert(Math.hypot(s.game.car.x-r.readback.position[0],s.game.car.y-r.readback.position[1])<1e-8,'Core model origin differs from Rapier readback');
 assert.equal(r.legacy_proxy_friction,0);assert(r.temporary_kinematic_mass_approximation&&r.proxies.length<=r.proxy_slots);
 assert.equal(r.legacy_receipt,'accumulated_solver_normal_only');
 return p;
}
function snapshot(s){const p=check(s);return{epoch:p.epoch,steps:p.scene.steps,r2:p.r2,props:p.poses,registration:s.hatch_registration};}
function wheels(s){const p=check(s),pose=s.hatch_pose,r=p.r2.readback;
 assert(s.capture_draw?.actor_draws>0,'actual aggregate foreground draw absent');
 assert(s.hatch_active&&pose&&finite(pose.cold_phase===null?[]:[pose.cold_phase],1));
 assert(Array.isArray(pose.external_wheels)&&pose.external_wheels.length===4);
 for(let i=0;i<4;i++){const a=pose.external_wheels[i];assert(finite(a,4)&&a[3]===1);
  assert(Math.abs(wrap(a[0]-(pose.cold_phase-r.motion.wheel_rotation[i])))<2e-5,'renderer wheel rotation is not actual backend rotation plus retained source phase');
  assert(Math.abs(a[1]-r.travel[i])<1e-5&&Math.abs(a[2]-r.motion.wheel_steering[i])<1e-5,'renderer wheel travel/steer differs from actual wheel');}
 return{registration:s.hatch_registration,cold_phase:pose.cold_phase,actual:structuredClone(r.motion),upload:structuredClone(pose.external_wheels)};
}
export async function observe({call,step,shot,mark,ready,parkingTurn,walkTo,turnTo,recordWalkRoute,saved,menuReload,source,facadeProof,weatherCheck=false,sprayCheck=false,propCheck=false,riderCheck=false,trunkCheck=false,npcPropCheck=false,looseLifeCheck=false,controlBatch=1}){
 let s=await call({op:'status'});originalHatch(s);const before=snapshot(s),start={elapsed:s.game.elapsed,steps:s.physics.scene.steps,collisions:s.game.collisions,damage:s.game.car.damage},registration=s.hatch_registration;
 const npcProps=npcPropCheck?npcPropCollector():null,sedans=sedanCollector(),vans=vanCollector(),namedRoads=namedRoadCollector();
 const phases=[],contacts=[],proxies=new Set(),cruiseCounts=Array(7).fill(0);let controlSteps=0,reverseSteps=0,forwardDistance=0,reverseDistance=0,installed=false;
 function guard(v){const p=check(v);npcProps?.inspect(v);sedans.inspect(v);vans.inspect(v);namedRoads.inspect(v);assert.equal(p.epoch,before.epoch);assert.equal(v.hatch_registration,registration);
  assert.deepEqual(p.r2.body_handle,before.r2.body_handle,'dynamic body replaced across ordinary phases');
  installed ||= p.installed.some(t=>same(t.tile,source.western.tile));
  for(const proxy of p.r2.proxies)proxies.add(JSON.stringify(proxy.key));
  for(const c of p.r2.contacts)if(contacts.length<16)contacts.push({sequence:p.r2.readback.motion.sequence,...c});
  return p;}
 async function advance(input={},count=1,direction=0){const old=s;s=await step(input,count);guard(s);controlSteps+=count;if(direction<0)reverseSteps+=count;
  const d=Math.hypot(s.game.car.x-old.game.car.x,s.game.car.y-old.game.car.y);if(direction<0)reverseDistance+=d;else if(direction>0)forwardDistance+=d;return s;}
 async function drive(points,direction,label,onStep=()=>{},cruise=3.5){s=await call({op:'status'});guard(s);let segment=0,best=Infinity,stalled=0,n=0;const at=[s.game.car.x,s.game.car.y],until=Date.now()+120000;
  while(n<24000&&segment<points.length&&Date.now()<until){
   const car=s.game.car,travel=direction<0?{...s,game:{...s.game,car:{...car,h:car.h+Math.PI}}}:s;
   const c=pursuit(travel,segment,at,points,{wheelbase:car.axles.front-car.axles.rear,radius:car.physical_spec.radius,cruise,turnSpeed:2,arrival:1.2,earlyCornerBrake:true});
   if(c.reached){segment++;best=Infinity;stalled=0;continue;}
   const count=Math.min(cruiseStepCount(travel,points[segment],c.input,controlBatch),24000-n);
   cruiseCounts[count]++;n+=count;
   await advance(direction<0?{throttle:-c.input.throttle,steer:-c.input.steer}:c.input,count,direction);await onStep(s);
   const left=Math.hypot(s.game.car.x-points[segment][0],s.game.car.y-points[segment][1]);if(left<best-.03){best=left;stalled=0;}else stalled+=count;
   assert(stalled<600,`${label}: actual ordinary control is obstructed`);
  }
  assert.equal(segment,points.length,`${label}: real route bounds exhausted`);
  for(let n=0;n<600&&speed(s)>.1;n++)await advance({handbrake:true});assert(speed(s)<.1,'ordinary brake did not stop');
  phases.push({label,position:[s.game.car.x,s.game.car.y],elapsed:s.game.elapsed,steps:s.physics.scene.steps,shape_bytes:s.physics.scene.shape_reservation_bytes,collisions:s.game.collisions,damage:s.game.car.damage});mark(label,s);
 }
 let riders=null;
 if(!riderCheck){
 s=await parkingTurn(s);guard(s);
 await drive(source.approach_points.slice(0,3),1,'r2-real-south-east-street');
 const east=source.approach_points[2],west=source.western.west.slice(2); // exact mapped Petřínská points, reversed in source.western.
 await drive(west,-1,'r2-westward-reverse-against-mapped-oneway');
 assert(installed&&s.physics.installed.some(t=>same(t.tile,source.western.tile)),'real western whole-source collider not installed');
 const third=await shot('r2-west-third','third');wheels(third);await shot('r2-west-top','overhead');s=await call({op:'status'});guard(s);
 await drive([...west.slice().reverse().slice(1),east],1,'r2-forward-return-on-same-street');
 // Actual source support pins remain while the car leaves; retirement is only
 // accepted after the real owner is no longer required and the coordinator drops it.
 for(let n=0;n<300&&s.physics.installed.some(t=>same(t.tile,source.western.tile));n++)await advance({handbrake:true});
 assert(!s.physics.installed.some(t=>same(t.tile,source.western.tile)),'unused western collider was not retired');
 assert(forwardDistance>10&&reverseDistance>50&&reverseSteps>0,'real ordinary movement evidence absent');
 }else{
  // --cycles enables genuine mixed city population. The established road-clear
  // reverse against this one-way is not an ordinary live-traffic route: a real
  // oncoming car may correctly stop it. Keep all actors and qualify the new
  // receiver with a genuine local encounter; reuse separate western evidence.
  mark('r2-local-live-traffic-encounter-scope',s);
  const result=await observeRiders({call,step:advance,shot,mark,guard,turnTo,parkingTurn});s=result.status;riders=result.receipt;
 }
 const wheelCapture=wheels(await shot('r2-return-third','third'));
 assert(wheelCapture.actual.wheel_rotation.some((v,i)=>Math.abs(v-before.r2.readback.motion.wheel_rotation[i])>.1),'actual wheel rotation did not advance');
 let weather=null;
 if(weatherCheck){const result=await observeWeather({call,step:advance,shot,mark,guard,drive,source,ready,sprayCheck});s=result.status;weather=result.receipt;}
 let props=null;
 if(propCheck){const result=await observeProps({call,step:advance,shot,mark,guard,drive,source,trunkCheck});s=result.status;props=result.receipt;}
 s=await call({op:'status'});const body=s.physics.r2.body_handle,exitStart=s.physics.r2.readback.motion.sequence;
 s=await call({op:'interact'});assert.equal(s.game.boarding.play?.kind,'out');
 for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)await advance({handbrake:true});assert(!s.game.driving&&!s.game.boarding.play);
 if(weatherCheck){const tires=checkTires(s);assert(!tires.conditions.driven&&tires.multiplier===1,'parked Original lost Source weather policy');}
 const exit=[s.game.walker.x,s.game.walker.y];assert(s.physics.r2.readback.motion.sequence>exitStart);assert.deepEqual(s.physics.r2.body_handle,body);
 await turnTo([s.game.car.x,s.game.car.y]);
 if(weatherCheck){const {waitWeather}=await import('./rust-weather-check.mjs');await waitWeather({call},weather.phases.at(-1).kind);}
 const eye=await shot('r2-parked-pedestrian-eye','eye');wheels(eye);assert(!eye.game.driving&&eye.camera.eye[1]-eye.ground>=1.5&&eye.camera.eye[1]-eye.ground<=1.95);
 if(weatherCheck){const {weatherCapture}=await import('./rust-weather-check.mjs');weather.phases.at(-1).pictures.push(weatherCapture(eye,weather.phases.at(-1).kind,'eye'));}
 if(props){s=await call({op:'status'});const bin=s.physics.poses.find(p=>p.row===props.row);await turnTo([bin.model[3][0],-bin.model[3][2]]);await call({op:'orbit',yaw:0,pitch:-.28});const p=await shot('r2-bin-rest-pedestrian-eye','eye');assert(p.bins.gpu.frame.rigid_visible>0&&p.capture_draw.furniture_bin_draws>0);}
 s=await call({op:'status'});guard(s);await call({op:'pause',value:true});s=await call({op:'status'});
 const held={game:s.game,progress:s.progress,physics:snapshot(s)},weatherTime=weatherCheck?s.weather_fx.time:null,fine=facadeSnapshot(s,facadeProof),generation=s.graphics.generation;
 s=await step({throttle:1},120);assert.deepEqual({game:s.game,progress:s.progress,physics:snapshot(s)},held,'pause advanced dynamic ownership');
 await call({op:'gpu_destroy'});s=await ready('r2-retained-device-recovery');assert.equal(s.graphics.generation,generation+1);assert.equal(s.graphics.last_fault.callback?.reason,'Destroyed');
 assert.deepEqual({game:s.game,progress:s.progress,physics:snapshot(s)},held,'GPU recovery changed the actual CPU body/wheels');assert.deepEqual(facadeSnapshot(s,facadeProof),fine);
 if(weatherCheck)assert.equal(s.weather_fx.time,weatherTime,'paused GPU recovery changed the retained cosmetic weather phase');
 wheels(await shot('r2-recovered-parked-third','third'));await call({op:'pause',value:false});s=await call({op:'status'});
 await walkTo(nearestFrontDoor(s),'r2-actual-remount-approach');s=await call({op:'interact'});assert.equal(s.game.boarding.play?.kind,'in');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)await advance({handbrake:true});originalHatch(s);assert.deepEqual(s.physics.r2.body_handle,body);
 await shot('r2-remounted-third','third');s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)await advance({handbrake:true});assert(!s.game.driving&&!s.game.boarding.play);
 // Both doors/parked state remain ordinary Source state. Save on foot; no
 // backend pose, wheel angle, sleep bit or handles enter the logical save.
 let looseLife=null;
 if(looseLifeCheck){
  assert(!riderCheck,'loose maintenance reuses the established western route');
  const original=[s.game.car.x,s.game.car.y],epoch=s.physics.epoch;
  const goal=source.western.west.at(-1),first=s.motion.loose_life.sequence;
  const foot=v=>{checkLocalR2(v);assert.equal(v.physics.epoch,epoch);assert(!v.game.driving&&!v.game.boarding.play);};
  const way=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:'source-loose-minute',guard:foot,endpointGap:10,arrived:v=>Math.hypot(v.game.walker.x-goal[0],v.game.walker.y-goal[1])<10});
  s=await call({op:'status'});foot(s);
  assert(Math.hypot(s.game.walker.x-original[0],s.game.walker.y-original[1])>40,'real footway did not leave the Source loose exclusion radius');
  let eligible=false,rounds=0,last=s.motion.loose_life.sequence;
  for(let n=0;n<6400&&s.player_vehicle.original_present;n+=6){
   s=await step({},6);foot(s);
   const life=s.motion.loose_life;assert(life.sequence>=last,'Source life receipt rewound');rounds+=life.sequence-last;last=life.sequence;
   eligible ||= life.original_waited>0;
   assert(eligible||rounds<3,'actual endpoint does not satisfy Source offscreen/stationary eligibility');
  }
  assert(eligible&&!s.player_vehicle.original_present,'actual Source loose minute did not retire Original');
  assert.equal(s.physics.r2.original_present,false,'retired Original still has a physical chassis');
  looseLife={original,goal,way,first_life:first,last_life:last,rounds,original_present:false,scope:'actual WalkingWay and admitted .5s life rounds; unchanged Source camera-radius rule'};
  mark('source-loose-original-retired',s);await shot('source-loose-retired-eye','eye');await shot('source-loose-retired-third','third');await shot('source-loose-retired-top','overhead');
  await call({op:'pause',value:true});s=await call({op:'status'});
  const retained={game:s.game,progress:s.progress,steps:s.physics.scene.steps},generation=s.graphics.generation;
  await call({op:'gpu_recover'});s=await ready('source-loose-absent-recovery');
  assert(s.graphics.generation>generation&&!s.player_vehicle.original_present&&!s.physics.r2.original_present);
  assert.deepEqual({game:s.game,progress:s.progress,steps:s.physics.scene.steps},retained,'absent Original recovery changed logical/physical state');
  await shot('source-loose-absent-recovered-third','third');await call({op:'pause',value:false});
 }
 s=await saved('hand:1');const prior=looseLife?{epoch:s.physics.epoch}:snapshot(s),clock=s.progress.clock,total=s.game.elapsed-start.elapsed,sceneSteps=s.physics.scene.steps-start.steps;
 assert(Math.abs(total-sceneSteps/60)<1e-6,'Game and SAME Scene were not advanced at one fixed boundary');
 s=await menuReload('r2-new-logical-source-scene');check(s);assert.notEqual(s.physics.epoch,prior.epoch);assert.equal(s.physics.scene.steps,0);assert.equal(s.progress.clock,clock);
 assert(s.physics.r2===null&&!s.game.driving,'logical Source load retained transient backend ownership');await shot('r2-loaded-third','third');
 return{phases,weather,props,riders,loose_life:looseLife,nearby_sedans:sedans.summary(),nearby_vans:vans.summary(),nearby_named_road_families:namedRoads.summary(),npc_props:npcProps?.summary()??null,cruise_control:{limit:controlBatch,requested_counts:cruiseCounts,sampling:controlBatch>1?'held cruise input up to0.1s; sharp turns, approaches and interactions keep single-step feedback; trajectory equivalence not claimed':'per-step pursuit feedback',normal_contact_sampling:'last fixed step per command; unobserved legacy impacts are not qualified'},forward_distance:forwardDistance,reverse_distance:reverseDistance,reverse_steps:reverseSteps,control_steps:controlSteps,scene_steps:sceneSteps,simulation_seconds:total,
  western_stream_crossing_qualified:!riderCheck,reverse_scope:riderCheck?null:'ordinary reverse along actual mapped Petřínská opposite its one-way; not a legal DriveWay',route_scope:riderCheck?'ordinary local Source-road approach and genuine live-population rider encounter; separate western evidence reused':'established road-clear western crossing/return',wheel_capture:wheelCapture,observed_proxy_keys:[...proxies],normal_contacts:contacts,
  legacy_contact_observed:contacts.length>0,source_save_scope:'logical Source only; new Scene reconstructs actual startup stock',
  approximation:'temporary finite kinematic legacy actors, one-dt snapshots, frictionless normal-only receipt; no tangent/momentum parity',
  standing_trunk_contacts:trunkCheck?'selected actual canonical mature lower-stem Wall contact; no falling/upper-wood claim':'canonical mature lower stems; remaining unsupported kinds/upper wood hold; no live contact claim',mapped_bin_detachment_notices_observed:Boolean(props),prop_impact_notifications_scope:props?'selected actual mapped bin; no live moving-prop dent/other-family claim':null,police_contacts_qualified:false,performance_qualified:false,visual_review_required:true};
}
const source_paths=['rust/crates/sop-app/src/road/native_motion_loose_life.rs','rust/crates/sop-native/src/native_loose_life.rs','rust/crates/sop-native/src/native_shared_bikes.rs','rust/crates/sop-native/src/native_parking_registry.rs','scripts/rust-courier-walk.mjs','scripts/rust-rapier-r2-sedans.mjs','rust/tests/fixtures/vehicles.json','scripts/rust-rapier-r2-smoke.mjs','rust/assets/cycle-wheels-v3.bin.gz','rust/assets/cycle-wheels-v3.json','rust/crates/sop-world/src/models/cycles_ridden_wheels_v3_descriptor.rs','rust/crates/sop-native/src/native_r2_host.rs','rust/crates/sop-physics/src/engine/r2.rs','rust/crates/sop-physics/src/engine/hatch.rs','rust/crates/sop-physics/src/engine/actors.rs','rust/crates/sop-physics/src/engine/raycast_vehicle.rs','rust/crates/sop-native/src/native_crowd/rigid_contacts.rs','rust/crates/sop-native/src/native_motion.rs','rust/crates/sop-app/src/road/native_motion.rs','rust/crates/sop-app/src/road/native_motion_reservations.rs','rust/crates/sop-app/src/road/native_motion_retirement.rs','rust/crates/sop-app/src/road/native_player_vehicle.rs','rust/crates/sop-app/src/road/native_player_cabin.rs','rust/crates/sop-app/src/road/native_player_seat.rs','rust/crates/sop-app/src/road_people.rs','rust/crates/sop-app/src/persistence/four_wheel.rs','rust/crates/sop-native/src/native_player_vehicle.rs','rust/crates/sop-native/src/native_person_contacts.rs','rust/crates/sop-core/src/play.rs','rust/crates/sop-core/src/driving.rs','rust/crates/sop-render/src/hatch.rs','rust/shaders/hatch.wgsl','rust/crates/sop-native/src/native_motion_bridge.rs','rust/crates/sop-native/src/native_traffic.rs','rust/crates/sop-app/src/road/native_player_bodies.rs','rust/crates/sop-native/src/native_physics_main.rs','rust/crates/sop-native/src/native_crowd.rs','rust/crates/sop-native/src/presentation.rs','rust/crates/sop-core/src/native_car.rs','rust/crates/sop-core/src/presentation.rs','rust/crates/sop-render/src/source_scene.rs'];
function cruiseLimit(argv){const choices=argv.filter(a=>a.startsWith('--fast-control-batch='));assert(choices.length<=1&&!argv.includes('--fast-control-batch'),'one explicit --fast-control-batch=1..6');if(!choices.length)return 1;const raw=choices[0].slice('--fast-control-batch='.length);assert(/^[1-6]$/.test(raw),'--fast-control-batch must be an integer1..6');return Number(raw);}
export async function main(argv){
 const looseLifeCheck=argv.includes('--loose-life-check'),sprayCheck=argv.includes('--spray'),weatherCheck=argv.includes('--weather-check')||sprayCheck,propCheck=argv.includes('--prop-impact-check'),riderCheck=argv.includes('--rider-contact-check'),trunkCheck=argv.includes('--trunk-contact-check'),npcPropCheck=argv.includes('--npc-prop-check'),controlBatch=cruiseLimit(argv);
 assert(!npcPropCheck||riderCheck,'--npc-prop-check uses the same genuine --rider-contact-check population/route');
 assert(!trunkCheck||propCheck,'--trunk-contact-check requires the same genuine --prop-impact-check encounter');
 assert(!(riderCheck&&(weatherCheck||propCheck)),'rider profile uses a local live-traffic encounter; run road-clear weather/props separately on the same binary');
 return ownedMain(argv.filter(a=>!['--loose-life-check','--spray','--weather-check','--prop-impact-check','--rider-contact-check','--trunk-contact-check','--npc-prop-check'].includes(a)&&!a.startsWith('--fast-control-batch=')),{profile:'r2',sourceDefaultR2:true,weatherCheck,trunkCheck,flags:['--traffic','--crowd',...(riderCheck?['--cycles']:[])],source_paths:[...source_paths,'src/spray.ts','src/webgpu/glows.ts','rust/crates/sop-world/src/spray.rs','rust/crates/sop-native/src/native_spray.rs','rust/crates/sop-render/src/spray.rs','rust/crates/sop-render/src/spray.wgsl','scripts/rust-rapier-r2-local.mjs','scripts/rust-rapier-r2-npc-props.mjs','scripts/rust-physics-scene-budget.mjs','rust/crates/sop-physics/src/engine/npc_prop_impacts.rs','scripts/rust-rapier-r2-trunks.mjs','rust/crates/sop-physics/src/engine/trunks.rs','rust/crates/sop-world/src/models/standing_trees.rs','rust/assets/standing-trees-v1.bin.gz','rust/shaders/standing_trees.wgsl','src/map/streetTree.ts','src/treeFalls.ts','src/posts.ts','src/car.ts','scripts/rust-rapier-r2-riders.mjs','scripts/rust-rapier-r2-ridden-check.mjs','rust/crates/sop-native/src/native_ridden_host.rs','rust/crates/sop-physics/src/engine/ridden.rs','rust/crates/sop-core/src/traffic/controller/external_motion.rs','rust/assets/bike-wheels-v2.bin.gz','rust/assets/bike-wheels-v2.json','rust/crates/sop-world/src/models/cycles_ridden_wheels.rs','rust/crates/sop-world/src/models/cycles_ridden_wheels_descriptor.rs','scripts/rust-reference-bike-wheels.mjs','rust/crates/sop-native/src/native_crowd/rider_reservation.rs','rust/crates/sop-native/src/native_rider_capacity.rs','rust/crates/sop-core/src/crowd/rider_preflight.rs','rust/crates/sop-core/src/city_identity.rs','rust/crates/sop-core/src/cycle_ejection.rs','rust/crates/sop-native/src/native_cycle_contacts.rs','rust/crates/sop-native/src/native_cycle_view.rs','rust/crates/sop-native/src/native_crowd/mission.rs','rust/crates/sop-render/src/simple_people.rs','rust/crates/sop-core/src/crowd.rs','rust/crates/sop-core/src/crowd/ejection.rs','rust/crates/sop-core/src/crowd/paths.rs','rust/crates/sop-core/src/cycle_bags.rs','scripts/rust-driving-controls.mjs','scripts/rust-rapier-r2-weather.mjs','rust/crates/sop-physics/src/engine/tires.rs','scripts/rust-rapier-r2-props.mjs','rust/crates/sop-physics/src/engine/prop_impacts.rs','rust/crates/sop-native/src/native_audio.rs','src/looseFurniture.ts','src/impacts.ts',...(weatherCheck?['scripts/rust-weather-check.mjs']:[])],check,validate,observe:context=>observe({...context,weatherCheck,sprayCheck,propCheck,riderCheck,trunkCheck,npcPropCheck,looseLifeCheck,controlBatch})});
}
export async function selfTest(){validate({});sceneBudgetTest();await sourceTest();tireTest();propTest();riderTest();trunkTest();npcPropTest();sedanTest();await assert.rejects(main(['--trunk-contact-check']),/requires the same genuine/);assert.equal(cruiseLimit([]),1);assert.equal(cruiseLimit(['--fast-control-batch=6']),6);for(const args of [['--fast-control-batch'],['--fast-control-batch=0'],['--fast-control-batch=7'],['--fast-control-batch=1.5'],['--fast-control-batch=2','--fast-control-batch=6']])assert.throws(()=>cruiseLimit(args));assert.throws(()=>validate({physics:{r2_unsupported_trunk:[[52,61],1]}}));assert.throws(()=>validate({physics:{r2_consumer_wait:'missing actual owner'}}));assert.throws(()=>check({physics:{requested:true,compiled:true,profile}}));console.log('R2 observer refusal/source/tire/prop/cruise checks passed; no game/device.');}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))await selfTest();else await main(process.argv.slice(2));}
