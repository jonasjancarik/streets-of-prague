// Root-owned real176 continuation. Ordinary F/E/X/input only; no actors or poses injected.
import assert from 'node:assert/strict';
import {serviceDents} from './rust-service-dents-check.mjs';
import {passenger,bus,scheduledBusR2} from './rust-bus-passenger-check.mjs';
import {validateOwnedCarR2} from './rust-rapier-r2-van-check.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {pursuit} from './rust-driving-controls.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
export function ownedBus(s,id){
 bus(s);assert(!s.buses.active);assert(same(s.player_vehicle.id,id),'actual scheduled lease was replaced');
 assert(['bus','minibus'].includes(s.game.car.class));assert(s.game.car.variant==null&&s.game.car.body_style==='default');
 assert(!s.buses.runtime.actors.some(a=>same(a.id,id)),'scheduled BusRun retained a second movement authority');
 const r=validateOwnedCarR2(s,s.game.car.class);if(r)assert(same(r.id,id));
 assert(s.game.car.physical==null,'legacy and Rapier cannot both own the bus');return s.game.car;
}
export function busDriverEye(s,id=s.player_vehicle.id){
 assert.equal(s.cockpit?.refusal,null);assert.equal(s.cockpit?.profile,'NativeCockpit');assert(same(s.cockpit.body?.bus,id));
 const geometry=s.game.car.interaction_geometry,cab=s.game.car.class==='minibus'?[1.05,1.85]:[1.1,1.95];
 assert.deepEqual(s.cockpit.local_eye,[geometry.length/2-cab[0],cab[1],-(geometry.width/2-.6)]);
 assert(s.cockpit.hide_self&&s.cockpit.hide_own_glazing);assert.equal(s.buses.render.cockpit,id.generation*4294967296+id.slot+3,'actual body kit did not publish its owned cab mask');
 serviceDents(s,s.buses.owned_dents);
 assert.equal(s.cockpit.render.bus,s.buses.render.cockpit);assert(s.cockpit.render.self_hidden);
}
export async function observeBusDriving({call,step,mark,shot,recordRoute,onOwnedSave},{id,actor,money}){
 let s=await call({op:'status'});passenger(s,id);assert(actor.driving_goal?.length===2&&actor.driving_goal.every(Number.isFinite),'actual route lookahead missing');
 const scheduledBody=scheduledBusR2(s,id)?.body_handle;
 const expected=money-46;assert.equal(s.progress.money,expected);
 s=await call({op:'bus',key:'takeover'});assert(!s.buses.active&&same(s.player_vehicle.id,id));assert.equal(s.player_vehicle.phase,'Entering');assert(s.game.boarding.play?.driver&&s.buses.driver_pending);mark('actual-bus176-F-same-owner',s);
 for(let ticks=0;!s.game.driving||s.game.boarding.play;ticks+=6){assert(ticks<420,'Source timed bus entry did not complete');s=await step({handbrake:true},6);assert.equal(s.progress.money,expected);}
 ownedBus(s,id);if(scheduledBody)assert.deepEqual(s.physics.r2.owned_four_wheel.body_handle,scheduledBody,'passenger F replaced the actual finite service body');assert.equal(s.player_vehicle.phase,'Seated');assert(!s.buses.driver_pending);assert(s.buses.last_driver,'actual shared driver was not published');assert(!same(s.buses.last_driver,id));assert(s.crowd.state.poses.some(p=>same(p.id,s.buses.last_driver)),'driver missing from shared pedestrian provider');mark('actual-bus176-driver-released-seated',s);
 await shot('bus-driving-third','third');const eye=await shot('bus-driving-eye','eye');
 busDriverEye(eye,id);
 await shot('bus-driving-top','overhead');
 s=await call({op:'bus',key:'doors'});assert(s.stop_waiting.player_bus,'Source X must open only by actual stop queue');const at=[s.game.car.x,s.game.car.y];
 s=await step({throttle:1},24);ownedBus(s,id);assert(Math.hypot(s.game.car.x-at[0],s.game.car.y-at[1])<.25,'bus moved off while passenger doors were open');assert.equal(s.progress.money,expected);
 s=await call({op:'bus',key:'doors'});for(let n=0;s.game.car.door&&s.game.car.door[2]+s.game.car.door[3]>.02;n+=6){assert(n<180,'actual paired bus leaves failed to shut');s=await step({handbrake:true},6);}
 const goal=actor.driving_goal;let way,segment=1,queries=0,ticks=0;
 while(!way){assert(queries++<120,'actual bus driving route preparation bound');const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});recordRoute(s.drive_route);assert.equal(s.progress.clock,clock);
   if(s.drive_route?.state==='ready')way=usableWay(s,goal,10);else{assert(['missing','unready'].includes(s.drive_route?.state));s=await step({handbrake:true},6);}}
 const start=[s.game.car.x,s.game.car.y],distance=s.game.distance_driven;
 while(segment<way.points.length){assert(ticks<5400,'bounded ordinary bus drive exhausted');ownedBus(s,id);assert.equal(s.progress.money,expected);
   const ctl=pursuit(s,segment,start,way.points,{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,radius:s.game.car.physical_spec.radius,cruise:4,turnSpeed:1.2,arrival:3,earlyCornerBrake:true});
   if(ctl.reached){segment++;continue;}s=await step(ctl.input,3);ticks+=3;}
 for(let n=0;Math.hypot(s.game.car.vx,s.game.car.vy)>.1;n+=6){assert(n<300,'actual bus stopping bound');s=await step({handbrake:true},6);}
 assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])>20&&s.game.distance_driven>distance+20,'ordinary controls did not drive the authentic bus');ownedBus(s,id);mark('actual-bus176-ordinary-R2-drive',s);
 await onOwnedSave(s);s=await call({op:'interact'});assert.equal(s.player_vehicle.phase,'Exiting');
 for(let n=0;s.game.boarding.play||s.player_vehicle.id;n+=6){assert(n<240,'actual bus exit/return did not complete');s=await step({},6);}
 const loose=s.player_vehicle.loose_cabins.find(c=>same(c.id,id));assert(loose?.empty&&loose.car.class===actor.kind,'Source return lost the same vacant bus');assert(!s.buses.runtime.actors.some(a=>same(a.id,id)),'return invented a new scheduled BusRun');assert(s.motion.poses.some(p=>same(p.id,id)));assert(s.ground_ready&&!s.blocked&&!s.game.driving);mark('actual-bus176-same-loose-return',s);await shot('bus-driving-return-eye','eye');await shot('bus-driving-return-top','overhead');
 return{completed:true,driving:true,id,route:actor.route,reference:'176',expected_money:expected,arrival:[s.game.walker.x,s.game.walker.y],driven_ticks:ticks,driver:s.buses.last_driver,driving_goal:goal,all_map_services_qualified:false,audio_output_qualified:false};
}
