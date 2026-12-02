import {sceneBudget} from './rust-physics-scene-budget.mjs';
// Read-only receipts for the actual owned Default Bike and Original Scene pair.
import assert from 'node:assert/strict';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
export function validateBikePreparation(s){
 const p=s.physics;assert(!p?.error&&!p?.scene?.fault&&!p?.r2_unsupported_trunk,'actual R2 fault/unsupported source');
 if(!p?.r2_consumer_wait)return s;
 const n=s.navigation,m=n?.metadata;
 assert(p.r2_consumer_wait==='actual_car_graph'&&Number.isSafeInteger(p.epoch)&&p.epoch>0&&s.batch?.completed===0&&s.batch.reason==='preparing'&&!n?.errors?.length&&!m?.errors?.length&&(n?.pending_tiles>0||(m?.pending_jobs>0&&m.pending?.epoch===p.epoch)),
 'actual R2 consumer hold lacks same-epoch pending graph work: '+p.r2_consumer_wait);return s;
}
export function validateBikeR2(s,options={}){return validateCycleR2(s,'bike',options);}
export function validateMotoR2(s,options={}){return validateCycleR2(s,'moto',options);}
function validateCycleR2(s,kind,{requireLoose=false}={}){
 const p=s.physics;
 assert(p?.requested&&p.compiled&&p.r2_requested&&p.ready&&!p.error,'actual opt-in Bike R2 owner unavailable');
 assert(p.r2_ready&&!p.r2_consumer_wait&&!p.r2_unsupported_trunk,'actual R2 support/consumer hold');
 sceneBudget(p);
 if(!p.r2){assert.equal(p.scene.steps,0);return null;}
 const r=p.r2,b=kind==='moto'?r.owned_moto:r.owned_bike;assert(b?.id&&!r.owned_van,'actual prepared two-wheel controller absent');if(kind==='moto')assert(b.state.kind==='moto'&&b.state.spec.mass===260&&b.state.spec.weather===1.5);
 assert(!r.proxies.some(a=>a.key?.Car&&same(a.key.Car,b.id)),'Bike also admitted as a kinematic peer');
 if(!r.readback||!b.readback){assert.equal(p.scene.steps,0);return null;}
 for(const [body,count] of [[r.readback,4],[b.readback,2]]){
  const m=body.motion;assert.equal(m.owner,p.epoch);assert.equal(m.sequence,p.scene.steps);assert.equal(m.wheel_count,count);
  assert(body.model.length===4&&body.model.flat().every(Number.isFinite));
  for(const name of ['wheel_rotation','wheel_steering','suspension_length'])assert(m[name].length===4&&m[name].every(Number.isFinite));
  assert(m.wheel_contact.length===4&&m.wheel_contact.every(v=>typeof v==='boolean'));
  for(let i=count;i<4;i++){for(const n of ['wheel_rotation','wheel_steering','suspension_length'])assert.equal(m[n][i],0);assert.equal(m.wheel_contact[i],false);if(body.travel)assert.equal(body.travel[i],0);}
 }
 assert(Math.abs(p.scene.steps/60-s.game.elapsed)<1e-6,'Bike/Original used another gameplay/Scene clock');
 const hosted=s.player_vehicle.id&&same(s.player_vehicle.id,b.id);
 if(hosted){
  assert.equal(s.game.car.two,kind);assert(!s.game.car.two_state?.wheels,'legacy TwoWheel controller also active');
  assert(Math.hypot(s.game.car.x-b.readback.position[0],s.game.car.y-b.readback.position[1])<1e-8);
  const original=s.player_vehicle.parked?.car;assert.equal(original?.class,'hatch');
  assert(Math.hypot(original.x-r.readback.position[0],original.y-r.readback.position[1])<1e-8);
 }else{
  assert.equal(s.game.car.class,'hatch');assert(Math.hypot(s.game.car.x-r.readback.position[0],s.game.car.y-r.readback.position[1])<1e-8);
  const loose=(s.motion?.cycle_poses??[]).find(c=>same(c.id,b.id));
  if(requireLoose)assert(loose?.wheels,'same returned Bike lease/wheel picture absent');
 }
 return{epoch:p.epoch,sequence:p.scene.steps,id:b.id,kind,bike:b.readback,original:r.readback};
}
export function selfTest(){
 const id={slot:3,generation:1},m=count=>({owner:2,sequence:4,wheel_count:count,wheel_rotation:count===2?[1,2,0,0]:[1,2,3,4],wheel_steering:[.1,0,0,0],suspension_length:count===2?[.04,.04,0,0]:[.2,.2,.3,.3],wheel_contact:count===2?[true,true,false,false]:[true,true,true,true]});
 const body=(point,count)=>({model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[...point,0,1]],motion:m(count),position:point});
 const s={physics:{reservation_bytes:64*1024*1024,requested:true,compiled:true,r2_requested:true,ready:true,r2_ready:true,error:null,r2_consumer_wait:null,r2_unsupported_trunk:null,epoch:2,scene:{steps:4,owned_bytes:400000,shape_reservation_bytes:33000000},r2:{proxies:[],readback:body([1,2],4),owned_bike:{id,readback:body([3,4],2)}}},game:{elapsed:4/60,car:{two:'bike',x:3,y:4}},player_vehicle:{id,parked:{car:{class:'hatch',x:1,y:2}}}};
 validateBikeR2(s);
 const moto=structuredClone(s);moto.game.car.two='moto';moto.physics.r2.owned_moto={...moto.physics.r2.owned_bike,state:{kind:'moto',spec:{mass:260,weather:1.5}}};delete moto.physics.r2.owned_bike;validateMotoR2(moto);
 assert.throws(()=>validateBikeR2(moto));
 const wait={physics:{epoch:2,r2_consumer_wait:'actual_car_graph'},batch:{completed:0,reason:'preparing'},navigation:{metadata:{pending_jobs:1,pending:{epoch:2}}}};
 validateBikePreparation(wait);assert.throws(()=>validateBikePreparation({...wait,navigation:{}}));
 for(const mutate of [s=>s.physics.r2.owned_bike.readback.motion.wheel_contact[2]=true,s=>s.physics.r2.owned_bike.readback.motion.wheel_rotation[3]=1,s=>s.physics.r2.owned_bike.readback.motion.wheel_count=4,s=>s.physics.r2.proxies=[{key:{Car:id}}]]){const bad=structuredClone(s);mutate(bad);assert.throws(()=>validateBikeR2(bad));}
}
