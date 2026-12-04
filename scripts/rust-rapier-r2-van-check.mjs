import {sceneBudget} from './rust-physics-scene-budget.mjs';
// Genuine keyed dual-body receipts; this helper does not move/spawn anything.
import assert from'node:assert/strict';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
export function validateVanR2(s){return validateOwnedCarR2(s,'van');}
export function validateOwnedCarR2(s,vehicle='van'){
 const p=s.physics;
 assert(p?.requested&&p.compiled&&p.r2_requested&&p.ready&&!p.error,'actual opt-in R2 owner unavailable');
 assert(p.r2_ready&&!p.r2_consumer_wait&&!p.r2_unsupported_trunk,'actual R2 consumer/support hold');
 sceneBudget(p);
 // Cold whole-load is allowed before the ordinary first tick admits controllers.
 if(!p.r2){assert.equal(p.scene.steps,0);return null;}
 const r=p.r2,v=r.owned_four_wheel??r.owned_van;
 if(r.owned_four_wheel)assert.equal(v.class,vehicle);else assert.equal(vehicle,'van');
 assert(v?.id,'actual owned Van controller absent');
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
 const hosted=s.player_vehicle.id&&same(s.player_vehicle.id,v.id);
 const car=hosted?s.game.car:s.motion?.loose?.find?.(c=>same(c.id,v.id))?.car;
 if(hosted){
  assert.equal(car.class,vehicle);assert.equal(car.body_style,'default');
  if(vehicle==='van'){assert(car.variant==null);assert.equal(car.physical_spec.mass,2200);assert.equal(car.physical_spec.weather,1.1);}
  assert(Math.hypot(car.x-v.readback.position[0],car.y-v.readback.position[1])<1e-8);
  const original=s.player_vehicle.parked?.car;assert.equal(original?.class,'hatch');
  assert(Math.hypot(original.x-r.readback.position[0],original.y-r.readback.position[1])<1e-8);
 }else{
  assert.equal(s.game.car.class,'hatch');
  assert(Math.hypot(s.game.car.x-r.readback.position[0],s.game.car.y-r.readback.position[1])<1e-8);
  // The actual Source-returned lease is visible through the existing motion DTO.
  assert((s.motion?.poses??[]).some(c=>same(c.id,v.id)),'same returned Van lease/picture absent');
 }
 return{epoch:p.epoch,sequence:p.scene.steps,id:v.id,original:r.readback,van:v.readback};
}
export function selfTest(){
 const m={owner:2,sequence:4,wheel_rotation:[1,2,3,4],wheel_steering:[.1,.2,0,0],suspension_length:[.2,.2,.3,.3],wheel_contact:[true,true,true,true]};
 const b=point=>({model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[...point,0,1]],motion:m,position:point});
 const id={slot:3,generation:1};
 const s={physics:{reservation_bytes:64*1024*1024,requested:true,compiled:true,r2_requested:true,ready:true,r2_ready:true,error:null,r2_consumer_wait:null,r2_unsupported_trunk:null,epoch:2,scene:{steps:4,owned_bytes:400000,shape_reservation_bytes:33000000},r2:{proxy_slots:41,proxies:[],readback:b([1,2]),owned_van:{id,readback:b([3,4])}}},game:{elapsed:4/60,car:{class:'van',body_style:'default',physical_spec:{mass:2200,weather:1.1},x:3,y:4}},player_vehicle:{id,parked:{car:{class:'hatch',x:1,y:2}}}};
 validateVanR2(s);
 const local=structuredClone(s);Object.assign(local.physics,{reservation_bytes:96*1024*1024,owner_record_reservation_bytes:2*1024*1024,shape_reservation_limit_bytes:94*1024*1024,aggregate_owner_record_reservation_bytes:2067756});Object.assign(local.physics.r2,{active:true,proxy_slots:70,known_record_capacity_bytes:1856553,primitive_shape_capacity_bytes:9216,local_envelope:{scope:'local_road_police_inspector',road_peers:32,chase_peers:16,people:17,actors:66,car_bodies:50,pair_records:1225,host_record_bytes:128,footprint_inputs:107,global_city_union:'required_open'}});validateVanR2(local);local.physics.r2.local_envelope.actors=65;assert.throws(()=>validateVanR2(local));
 const modern=structuredClone(s);modern.physics.r2.owned_four_wheel={...modern.physics.r2.owned_van,class:'van'};validateOwnedCarR2(modern,'van');modern.physics.r2.owned_four_wheel.class='sedan';assert.throws(()=>validateOwnedCarR2(modern,'van'));
 for(const mutate of[s=>s.physics.r2.owned_van.readback.motion={...m,sequence:3},s=>s.game.car.class='sedan',s=>s.physics.scene.steps++,s=>s.physics.r2.proxies=[{key:{Car:id}}]]){const bad=structuredClone(s);mutate(bad);assert.throws(()=>validateVanR2(bad));}
}
