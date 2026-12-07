// Bounded ordinary bus slice for Root's combined candidate. No actor, timetable,
// money, clock or position injection; the caller owns launch/GPU serialization.
import assert from 'node:assert/strict';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {trafficDetours} from './rust-bus-traffic-walk.mjs';
export const SOURCE_STOP={route:152,halt:3,reference:'176',name:'Švandovo divadlo',point:[-4367.343110375505,2111.3184667353926]};
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const encoded=id=>id.generation*4294967296+id.slot+3;
export function bus(s){if(s.car_environment?.renderer?.staged)assert(s.car_environment.renderer.bus_consumer,'Bus material lost the actual shared environment owner');const b=s.buses;assert(b?.requested&&b.ready&&b.runtime,'actual complete bus service unavailable');assert.equal(b.profile,'native_known_actual_complete_bus_feed');assert(!b.error&&!b.gpu_error,JSON.stringify(b));assert.equal(b.runtime.epoch,s.pause_menu.scene_epoch);assert(b.runtime.captions.capacity===64&&b.runtime.captions.reserved.length<=64);assert(Array.isArray(b.runtime.actors)&&b.runtime.actors.length<=1024);assert(b.runtime.actors.every(a=>a.reference&&[a.x,a.y,a.h,a.speed,a.along,a.dwell].every(Number.isFinite)));assert.equal(new Set(b.runtime.actors.map(a=>encoded(a.id))).size,b.runtime.actors.length);return b;}
export function scheduledBusR2(s,id){
  if(!s.physics?.r2_requested)return null;
  const a=bus(s).runtime.actors.find(a=>same(a.id,id));assert(a,'actual scheduled full ID absent');
  const r=s.physics.r2,row=r?.nearby_four_wheel?.find(v=>same(v.id,id));
  assert(row&&row.class===a.kind,'scheduled bus must retain its same finite controller');
  assert(!r.proxies.some(p=>same(p.key?.Car,id)),'scheduled bus retained a second kinematic authority');
  assert(row.readback.owner===s.physics.epoch&&row.readback.sequence===s.physics.scene.steps&&row.readback.wheel_count===4);
  assert(Math.abs(row.readback.mass-(a.kind==='bus'?12000:5500))<1e-6,'genuine scheduled body mass');
  assert(a.external_motion?.owner===row.readback.owner&&a.external_motion.sequence===row.readback.sequence,'Traffic did not consume the same sole-step readback');
  return row;
}
export function passenger(s,id){const b=bus(s),r=b.runtime;assert(b.active&&same(r.vehicle,id));const a=r.actors.find(a=>same(a.id,id));assert(a?.hired,'the SAME actual Traffic agent must retain the passenger');assert(!s.game.driving&&!s.game.boarding.play);assert(Math.hypot(s.game.walker.x-a.x,s.game.walker.y-a.y)<1e-6,'seat must follow the actual Traffic-owned body');scheduledBusR2(s,id);return a;}
// Source BusRide.leave resets vx/vy but retains private Walker.speed. Main then
// runs ordinary foot updates; a six-frame readback can follow the landing event.
export function currentLanding(s,landing,frames=6){
  assert(Number.isInteger(frames)&&frames>0&&frames<=6);
  const w=s.game.walker;assert(landing.point.length===2&&landing.point.every(Number.isFinite));
  assert([w.x,w.y,w.vx,w.vy,w.speed].every(Number.isFinite));
  assert(Math.hypot(w.vx,w.vy)<=7.5+1e-8,'ordinary Source maximum foot speed after alighting');
  assert(Math.hypot(w.x-landing.point[0],w.y-landing.point[1])<=7.5*frames/60+1e-8,'current foot left bounded post-alighting fixed steps');
  assert(s.ground_ready&&!s.blocked&&!s.game.driving&&w.flight===null&&w.down<=0&&Math.abs(w.z)<.05,'current alighted foot lost real supported control');
}
export async function observeBus({call,step,mark,shot,recordWalkRoute,pauseResume=async s=>s,onPlatform=async()=>{},onBoarded=null}){
  let s=await call({op:'status'});bus(s);assert(!s.game.driving&&!s.buses.active);
  // The actual source path puts this stop on the westbound176 lane. Walking
  // targets its real pavement side; placed sign coordinates are then authoritative.
  const approach=[-4364.590744043468,2114.220962140086],onObstruction=trafficDetours().onObstruction;
  await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:approach,label:'bus176-platform',endpointGap:9,onObstruction,arrived:s=>s.buses.stop?.name===SOURCE_STOP.name&&s.buses.stop.lines.some(l=>l.route===SOURCE_STOP.route&&l.halt===SOURCE_STOP.halt),guard:s=>{bus(s);assert(!s.buses.active);}});
  s=await call({op:'status'});assert(s.buses.stop.placed);mark('actual-bus176-platform',s);await onPlatform(s);s=await call({op:'status'});
  let wait=0;const due=[];
  while(true){
    const b=bus(s),r=b.runtime,a=r.actors.find(a=>encoded(a.id)===b.boardable);
    if(a?.reference==='176'&&a.route===SOURCE_STOP.route&&a.dwell>.5)break;
    assert(wait<10800,'actual route176 did not arrive at the real stop');
    const here=r.due.find(d=>d.mine&&d.here&&d.route===SOURCE_STOP.route),standing=here&&r.actors.find(a=>same(a.id,here.id));
    if(standing){const goal=[standing.x+Math.cos(standing.h)*4.8+Math.sin(standing.h)*3.2,standing.y+Math.sin(standing.h)*4.8-Math.cos(standing.h)*3.2];await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:'bus176-door',endpointGap:3,arrived:s=>{const a=s.buses.runtime.actors.find(a=>encoded(a.id)===s.buses.boardable);return a?.route===SOURCE_STOP.route;},guard:s=>{bus(s);assert(!s.buses.active);}});s=await call({op:'status'});}
    else{s=await step({handbrake:true},6);wait+=6;}
    if(due.length<32&&wait%300===0)due.push({tick:wait,stop:s.buses.stop,due:s.buses.runtime.due,hold:s.buses.runtime.hold});
  }
  const actor=s.buses.runtime.actors.find(a=>encoded(a.id)===s.buses.boardable),id=actor.id,money=s.progress.money;
  s=await call({op:'bus',key:'interact'});assert(s.buses.active,'actual inspector/body admission must finish boarding');s=await step({},1);passenger(s,id);
  s=await call({op:'bus',key:'ticket'});assert.equal(s.progress.money,money-46);assert.equal(s.buses.pid,null);if(onBoarded)return onBoarded({id,actor:{...actor,kind:s.buses.runtime.actors.find(a=>same(a.id,id))?.kind??'bus'},money});s=await shot('bus176-boarded-third','third');await shot('bus176-boarded-eye','eye');await shot('bus176-boarded-top','overhead');
  s=await call({op:'bus',key:'next'});const destination=s.buses.runtime.destination;assert.equal(destination,actor.stop+1,'ordinary S selects the first stop beyond the boarding stop');
  s=await pauseResume(s);const heldClock=s.progress.clock,heldMoney=s.progress.money;
  let ticks=0;const world=s.buses.time.world_steps,real=s.buses.time.real_frames;
  while(s.buses.active){assert(ticks<10800,'actual selected bus stop was not reached');passenger(s,id);assert.equal(s.progress.money,heldMoney);assert.equal(s.buses.runtime.destination,destination);s=await step({run:true},6);ticks+=6;}
  const b=bus(s);assert(b.time.world_steps-world>b.time.real_frames-real,'ordinary Shift must advance all fixed world steps');assert(s.progress.clock>heldClock);assert.equal(s.progress.money,money-46);assert.equal(b.runtime.boardings,1);assert.equal(b.runtime.alightings,1);const l=b.runtime.last_landing;assert(l&&same(l.id,id)&&l.route===SOURCE_STOP.route&&l.halt===destination);currentLanding(s,l);assert(Math.hypot(l.exit[0]-l.point[0],l.exit[1]-l.point[1])<=60+1e-8);assert(s.ground_ready&&!s.blocked&&!s.game.driving);assert(!b.runtime.actors.find(a=>same(a.id,id))?.hired);mark('actual-bus176-supported-arrival',s);await shot('bus176-arrival-eye','eye');await shot('bus176-arrival-top','overhead');
  return {completed:true,id,route:SOURCE_STOP.route,reference:'176',destination,waiting_real_ticks:wait,ride_real_ticks:ticks,expected_money:money-46,arrival:l.point,due,audio_output_qualified:false,all_map_services_qualified:false};
}
export function selfTest(){
 const id={slot:4,generation:2};const s={pause_menu:{scene_epoch:3},game:{driving:false,boarding:{play:null},walker:{x:1,y:2}},buses:{requested:true,ready:true,active:true,profile:'native_known_actual_complete_bus_feed',error:null,gpu_error:null,runtime:{epoch:3,vehicle:id,captions:{capacity:64,reserved:[]},actors:[{id,route:152,reference:'176',x:1,y:2,h:0,speed:0,along:1733,dwell:8,hired:true}]}}};
 assert.equal(passenger(s,id).reference,'176');assert.throws(()=>passenger(s,{slot:5,generation:2}));
 const wrong=structuredClone(s);wrong.buses.runtime.epoch++;assert.throws(()=>bus(wrong));
 const unseated=structuredClone(s);unseated.game.walker.x++;assert.throws(()=>passenger(unseated,id));
 // R189 really boarded; Web omitted the actual Core Run.along field from
 // status. Keep the shared Native/browser finite-field contract strict.
 const omitted=structuredClone(s);delete omitted.buses.runtime.actors[0].along;assert.throws(()=>passenger(omitted,id));
 const invalid=structuredClone(s);invalid.buses.runtime.actors[0].along=NaN;assert.throws(()=>passenger(invalid,id));
 const union=structuredClone(s);union.buses.runtime.actors.push({...union.buses.runtime.actors[0],id:{slot:5,generation:2},hired:false});assert.equal(bus(union).runtime.actors.length,2);
 delete union.buses.runtime.actors[1].along;assert.throws(()=>bus(union),'every scheduled actor must retain its actual route progress');
}
if(process.argv[1]?.endsWith('rust-bus-passenger-check.mjs')&&process.argv.includes('--self-test')){selfTest();console.log('Bus actual-owner/ordinary observer contracts passed (no game/device).');}

export function landingSelfTest(){
 const l={point:[1,2]},s={ground_ready:true,blocked:false,game:{driving:false,walker:{x:1.07,y:2,vx:2,vy:0,speed:2,flight:null,down:0,z:0}}};
 currentLanding(s,l);const far=structuredClone(s);far.game.walker.x=1.751;assert.throws(()=>currentLanding(far,l));
 const unsupported=structuredClone(s);unsupported.ground_ready=false;assert.throws(()=>currentLanding(unsupported,l));
 const fast=structuredClone(s);fast.game.walker.vx=7.6;assert.throws(()=>currentLanding(fast,l));
}
