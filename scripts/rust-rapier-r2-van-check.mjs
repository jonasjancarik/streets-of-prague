import {sceneBudget} from './rust-physics-scene-budget.mjs';
// Genuine keyed dual-body receipts; this helper does not move/spawn anything.
import assert from'node:assert/strict';
import {roadState,sourceRoadProfile} from './rust-rapier-r2-sedans.mjs';
import {heavyRoad,heavyProfile} from './rust-heavy-road-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
export function validateVanR2(s){return validateOwnedCarR2(s,'van');}
// One external-observer identity, learned from the actual occupied Source lease.
// Reset by the carrier for a new process; a new Scene learns its restored lease.
export function ownedRoadIdentity(s,previous=null){
 const epoch=s.physics.epoch,p=s.player_vehicle;
 if(s.game.driving&&p?.controlled&&p.id){if(previous?.epoch===epoch)assert(same(p.id,previous.id),'same Scene replaced the actual owned road-car lease');return previous?.epoch===epoch?previous:{epoch,id:structuredClone(p.id)};}
 assert(previous?.epoch===epoch,'on-foot road-car observation lacks its actual current-Scene owner');return previous;
}
export function validateOwnedCarR2(s,vehicle='van',expectedId=null){
 const p=s.physics;
 assert(p?.requested&&p.compiled&&p.r2_requested&&p.ready&&!p.error,'actual opt-in R2 owner unavailable');
 assert(p.r2_ready&&!p.r2_consumer_wait&&!p.r2_unsupported_trunk,'actual R2 consumer/support hold');
 sceneBudget(p);
 // Cold whole-load is allowed before the ordinary first tick admits controllers.
 if(!p.r2){assert.equal(p.scene.steps,0);return null;}
 const r=p.r2;let v=r.owned_four_wheel,nearby=false;
 if(v){assert.equal(v.class,vehicle);assert(!r.nearby_four_wheel?.some(n=>same(n.id,v.id)),'same owned road car also has a nearby finite controller');}
 else if(r.owned_van){assert.equal(vehicle,'van');v=r.owned_van;}
 else{
  // Ordinary left/rise/entry/cancel changes the same chassis' host role. Modern
  // Source cars remain finite nearby bodies while the original is foreground.
  // Absence of the occupied slot is never evidence for a historical base Van.
  const id=expectedId??(vehicle==='hatch'?s.source_hatch?.id:null);
  assert(id,'actual returned road-car full ID was not observed before transfer');
  const node=r.nearby_four_wheel?.find(n=>same(n.id,id));assert(node,'same returned road-car finite controller absent');
  const car=same(s.player_vehicle.id,id)?s.game.car:s.player_vehicle.loose_cabins?.find(c=>same(c.id,id))?.car;assert(car&&car.class===vehicle,'same returned Source car/lease absent');assert.equal(car.body_style,'default');
  const profile=sourceRoadProfile({...car,variant:car.variant??null});
  if(profile)roadState(s,node,profile);
  else{assert(heavyRoad(vehicle),'actual returned road-car canonical profile absent');const profile=heavyProfile(vehicle);assert.equal(car.variant??null,null);assert.equal(car.physical_spec.mass,profile.spec.mass);assert.equal(node.readback.mass,profile.spec.mass);}
  assert.equal(node.class,vehicle);assert.equal(node.readback.kind,vehicle);nearby=true;
  v={id:node.id,class:node.class,body_handle:node.body_handle,readback:{model:node.readback.model,motion:node.readback,position:[node.readback.model[3][0],-node.readback.model[3][2]]}};
 }
 assert(v?.id,'actual owned road-car controller absent');if(expectedId)assert(same(v.id,expectedId),'physical road-car owner differs from the observed same-Scene lease');
 // sceneBudget/checkLocalR2 has checked the exact historical/full envelope,
 // including the separately funded funicular and scheduled-rail slots.
 if(r.local_envelope)assert.equal(r.proxy_slots,r.local_envelope.actors+4+(r.local_envelope.scheduled_tram_parts??0)+(r.local_envelope.player_air_query_slots??0));
 else assert.equal(r.proxy_slots,41,'immutable historical roster');
 assert(!r.proxies.some(a=>a.key?.Car&&same(a.key.Car,v.id)),'Van also admitted as a kinematic peer');
 if(!r.readback||!v.readback){assert.equal(p.scene.steps,0);return null;}
 for(const b of[r.readback,v.readback]){
  if(b.motion.wheel_count!==undefined)assert.equal(b.motion.wheel_count,4);
  assert.equal(b.motion.owner,p.epoch);assert.equal(b.motion.sequence,p.scene.steps);
  assert(b.model.length===4&&b.model.flat().every(Number.isFinite));
  for(const name of['wheel_rotation','wheel_steering','suspension_length'])assert(b.motion[name].length===4&&b.motion[name].every(Number.isFinite));
  assert(b.motion.wheel_contact.length===4&&b.motion.wheel_contact.every(x=>typeof x==='boolean'));
 }
 assert(Math.abs(p.scene.steps/60-s.game.elapsed)<1e-6,'two real bodies used another gameplay/Scene clock');
 // Source left starts on-foot animation before the same Car/lease leaves its
 // occupied slot. During rise, driving:false alone does not mean Motion owns it.
 const hosted=same(s.player_vehicle.id,v.id);
 const car=hosted?s.game.car:s.player_vehicle.loose_cabins?.find(c=>same(c.id,v.id))?.car??s.motion?.loose?.find?.(c=>same(c.id,v.id))?.car;
 if(hosted){
  assert.equal(car.class,vehicle);assert.equal(car.body_style,'default');
  if(vehicle==='van'){assert(car.variant==null);assert.equal(car.physical_spec.mass,2200);assert.equal(car.physical_spec.weather,1.1);}
  assert(Math.hypot(car.x-v.readback.position[0],car.y-v.readback.position[1])<1e-8);
  const original=s.player_vehicle.parked?.car;assert.equal(original?.class,'hatch');
  assert(Math.hypot(original.x-r.readback.position[0],original.y-r.readback.position[1])<1e-8);
 }else{
  assert.equal(s.game.car.class,'hatch');
  assert(Math.hypot(s.game.car.x-r.readback.position[0],s.game.car.y-r.readback.position[1])<1e-8);
  if(nearby){assert(car&&car.class===vehicle);assert(Math.hypot(car.x-v.readback.position[0],car.y-v.readback.position[1])<1e-8,'same returned road-car physical pose differs from its canonical Car');const pose=s.motion.poses.find(c=>same(c.id,v.id));assert(pose?.wheel_picture?.external?.owner===p.epoch&&pose.wheel_picture.external.sequence===p.scene.steps,'returned Source wheel picture owner is stale');for(const name of['wheel_rotation','wheel_steering','suspension_length','wheel_contact'])assert.deepEqual(pose.wheel_picture.external[name],v.readback.motion[name]);}
  // The actual Source-returned lease is visible through the existing motion DTO.
  assert((s.motion?.poses??[]).some(c=>same(c.id,v.id)),'same returned Van lease/picture absent');
 }
 return{epoch:p.epoch,sequence:p.scene.steps,id:v.id,role:nearby?(hosted?'controlled_nearby':'nearby_source'):'occupied',original:r.readback,four_wheel:v.readback,van:v.readback};
}
export function selfTest(){
 const m={owner:2,sequence:4,wheel_rotation:[1,2,3,4],wheel_steering:[.1,.2,0,0],suspension_length:[.2,.2,.3,.3],wheel_contact:[true,true,true,true]};
 const b=point=>({model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[...point,0,1]],motion:m,position:point});
 const id={slot:3,generation:1};
 const s={physics:{reservation_bytes:64*1024*1024,requested:true,compiled:true,r2_requested:true,ready:true,r2_ready:true,error:null,r2_consumer_wait:null,r2_unsupported_trunk:null,epoch:2,scene:{steps:4,owned_bytes:400000,shape_reservation_bytes:33000000},r2:{proxy_slots:41,proxies:[],readback:b([1,2]),owned_van:{id,readback:b([3,4])}}},game:{elapsed:4/60,car:{class:'van',body_style:'default',physical_spec:{mass:2200,weather:1.1},x:3,y:4}},player_vehicle:{id,parked:{car:{class:'hatch',x:1,y:2}}}};
 validateVanR2(s);
 const local=structuredClone(s);Object.assign(local.physics,{reservation_bytes:96*1024*1024,owner_record_reservation_bytes:2*1024*1024,shape_reservation_limit_bytes:94*1024*1024,aggregate_owner_record_reservation_bytes:2067756});Object.assign(local.physics.r2,{active:true,proxy_slots:70,known_record_capacity_bytes:1856553,primitive_shape_capacity_bytes:9216,local_envelope:{scope:'local_road_police_inspector',road_peers:32,chase_peers:16,people:17,actors:66,car_bodies:50,pair_records:1225,host_record_bytes:128,footprint_inputs:107,global_city_union:'required_open'}});validateVanR2(local);local.physics.r2.local_envelope.actors=65;assert.throws(()=>validateVanR2(local));
 const modern=structuredClone(s);modern.physics.r2.owned_four_wheel={...modern.physics.r2.owned_van,class:'van'};validateOwnedCarR2(modern,'van');modern.physics.r2.owned_four_wheel.class='sedan';assert.throws(()=>validateOwnedCarR2(modern,'van'));
 const rise=structuredClone(s);rise.game.driving=false;rise.player_vehicle.phase='Exiting';rise.player_vehicle.controlled=false;validateOwnedCarR2(rise,'van',id);
 const returned=structuredClone(s),profile=sourceRoadProfile({class:'van',variant:null}),flat={...m,kind:'van',wheel_count:4,mass:profile.spec.mass,linear_velocity:[0,0,0],angular_velocity:[0,0,0],model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[3,0,-4,1]]};
 returned.physics.r2.owned_van=null;returned.physics.r2.owned_four_wheel=null;returned.physics.r2.nearby_four_wheel=[{id,class:'van',body_handle:[4,1],readback:flat}];
 returned.game.car={class:'hatch',x:1,y:2};returned.game.driving=false;returned.player_vehicle={id:null,phase:null,controlled:false,loose_cabins:[{id,empty:true,car:{class:'van',body_style:'default',x:3,y:4,physical_spec:profile.spec}}]};
 returned.motion={poses:[{id,class:'van',x:3,y:4,wheel_picture:{physical:false,external:flat}}]};
 assert.equal(validateOwnedCarR2(returned,'van',id).role,'nearby_source');
 const entering=structuredClone(returned);entering.player_vehicle.id=id;entering.player_vehicle.phase='Entering';assert.throws(()=>validateOwnedCarR2(entering,'van',id),'phase flags alone must not invent the Game Car or its actual controlled picture');
 const hosted=structuredClone(returned);hosted.physics.scene.epoch=2;
 hosted.game.car={...hosted.player_vehicle.loose_cabins[0].car,origin:[3,4,0],axes:[[1,0,0],[0,1,0],[0,0,1]]};hosted.game.boarding={play:{kind:'in'}};
 hosted.player_vehicle={id,phase:'Entering',kind:'van',appearance_ready:true,legacy_solver:false,parked:{car:{class:'hatch',x:1,y:2}},presentation:{id,epoch:2,role:'entering',packet_ready:true,pending_return:false,external_wheels:Array.from({length:4},()=>[0,0,0,0])}};hosted.motion.poses=[];
 assert.equal(validateOwnedCarR2(hosted,'van',id).role,'controlled_nearby','GetIn hosts the actual Car before the finite controller moves from nearby');
 for(const change of[s=>s.player_vehicle.presentation.epoch++,s=>s.player_vehicle.presentation.id.generation++,s=>s.player_vehicle.presentation.packet_ready=false,s=>s.game.car.axes[2][0]+=.01,s=>s.motion.poses.push(returned.motion.poses[0])]){const bad=structuredClone(hosted);change(bad);assert.throws(()=>validateOwnedCarR2(bad,'van',id));}
 for(const change of[s=>s.physics.r2.nearby_four_wheel[0].id={slot:id.slot,generation:2},s=>s.player_vehicle.loose_cabins=[],s=>s.physics.r2.nearby_four_wheel[0].readback.sequence--,s=>s.physics.r2.proxies.push({key:{Car:id}})]){const bad=structuredClone(returned);change(bad);assert.throws(()=>validateOwnedCarR2(bad,'van',id));}
 assert.throws(()=>validateOwnedCarR2(returned,'hatch',id));assert.throws(()=>validateOwnedCarR2(returned,'van'),'a missing full-ID witness must not guess another base Van');
 for(const mutate of[s=>s.physics.r2.owned_van.readback.motion={...m,sequence:3},s=>s.game.car.class='sedan',s=>s.physics.scene.steps++,s=>s.physics.r2.proxies=[{key:{Car:id}}]]){const bad=structuredClone(s);mutate(bad);assert.throws(()=>validateVanR2(bad));}
}
