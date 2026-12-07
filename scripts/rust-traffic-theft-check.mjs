// Ordinary controls over the existing Praha runner and real Source Traffic.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {walkSourceRoute,usableWalk} from './rust-courier-walk.mjs';
import {sourceRoadProfile,roadState} from './rust-rapier-r2-sedans.mjs';
import {medicalDriveTargets} from './rust-medical-check.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
export const CONTROLLED_RESET_REFUSAL='exit the controlled city vehicle before replacing the scene';
// rust-control.command rejects native {error}; this precise guard is expected.
export async function expectControlledResetRefusal(call){
 await assert.rejects(()=>call({op:'reset'}),{message:CONTROLLED_RESET_REFUSAL},'controlled-city reset must refuse before mutation');
}
// picture() may run while the game/Scene is held. Only its successful-packet
// diagnostic count is presentation bookkeeping; keep all other ownership data.
export function ownershipSnapshot(s){
 const result=structuredClone({game:s.game,progress:s.progress,owner:s.player_vehicle,
  body:s.physics.r2.owned_four_wheel,epoch:s.physics.epoch,scene:s.physics.scene,
  traffic_take:s.traffic_take,notice:s.police.runtime?.last_notice,outcomes:s.player_outcomes});
 if(result.owner.presentation)delete result.owner.presentation.prepares;
 return result;
}
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const same=(a,b)=>a&&b&&key(a)===key(b);
export function check(s){
 checkLocalR2(s);
 assert(!s.traffic?.state?.fault&&!s.motion?.fault&&!s.crowd?.state?.fault,'actual vehicle/person owner fault');
 assert(!s.police?.error&&!s.police?.gpu_error&&!s.police?.runtime?.fault,'actual Police prerequisite fault');
 return s.physics;
}
function descriptor(s,id){return s.traffic.state.profiles.find(p=>same(p.id,id));}
function pose(s,id){return s.traffic.poses.find(p=>same(p.id,id));}
function beside(p,g){const d=g.doors.find(d=>d.n===1);assert(d,'actual driver door absent');const a=(d.front+d.back)/2-.25,b=d.side*(g.width/2+.55);return[p.x+Math.cos(p.h)*a-Math.sin(p.h)*b,p.y+Math.sin(p.h)*a+Math.cos(p.h)*b];}
export function candidates(s){
 const w=s.game.walker;
 return s.traffic.poses.flatMap(p=>{
  const d=descriptor(s,p.id),profile=d&&sourceRoadProfile(d),node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,p.id));
  if(!profile||!node||Math.hypot(p.vx,p.vy)>.2||p.level!==s.game.walker_support.level||!d.entry_geometry)return[];
  const goal=beside(p,d.entry_geometry),distance=Math.hypot(goal[0]-w.x,goal[1]-w.y);
  return distance<=35?[{id:p.id,profile,goal,distance,node:roadState(s,node,profile),position:[p.x,p.y]}]:[];
 }).sort((a,b)=>a.distance-b.distance||key(a.id).localeCompare(key(b.id))).slice(0,4);
}
export function selfTest(){
 const profile=JSON.parse(readFileSync(new URL('../rust/tests/fixtures/vehicles.json',import.meta.url))).profiles.find(p=>p.class==='sedan'&&p.variant?.id==='diesel');
 const id={slot:4,generation:1},m={kind:profile.class,owner:7,sequence:9,wheel_count:4,mass:profile.spec.mass,linear_velocity:[0,0,0],angular_velocity:[0,0,0],wheel_rotation:[1,2,3,4],wheel_steering:[0,0,0,0],suspension_length:[.2,.2,.2,.2],wheel_contact:[true,true,true,true],model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1]]};
 const s={game:{walker:{x:0,y:3},walker_support:{level:0}},physics:{epoch:7,scene:{steps:9},r2:{nearby_four_wheel:[{id,body_handle:[4,1],readback:m}],proxies:[]}},traffic:{state:{profiles:[{id,class:profile.class,variant:profile.variant,entry_geometry:profile.geometry}]},poses:[{id,class:profile.class,x:0,y:0,h:0,vx:0,vy:0,level:0,wheel_picture:{physical:false,external:m}}]}};
 const result=candidates(s);assert.equal(result.length,1);assert.deepEqual(result[0].id,id);
 const door=profile.geometry.doors[0];assert.deepEqual(result[0].goal,[(door.front+door.back)/2-.25,door.side*(profile.geometry.width/2+.55)]);
 const moving=structuredClone(s);moving.traffic.poses[0].vx=.3;assert.equal(candidates(moving).length,0);
 const stale=structuredClone(s);stale.physics.r2.nearby_four_wheel[0].id={...id,generation:2};assert.equal(candidates(stale).length,0);
 const foreign=structuredClone(s);foreign.physics.r2.nearby_four_wheel[0].readback.owner++;assert.throws(()=>candidates(foreign));
 const unknown=structuredClone(s);unknown.traffic.state.profiles[0].variant={id:'invented',name:'invented'};assert.equal(candidates(unknown).length,0);
 const held={game:{driving:true},progress:{money:10000},player_vehicle:{id:{slot:4,generation:1},presentation:{prepares:517,handoffs:1,registration:442909}},physics:{epoch:2,scene:{epoch:2,steps:720},r2:{owned_four_wheel:{body_handle:[4,1]}}},traffic_take:{evictions:0},police:{runtime:{last_notice:null}}};
 const prepared=structuredClone(held);prepared.player_vehicle.presentation.prepares=522;
 assert.deepEqual(ownershipSnapshot(prepared),ownershipSnapshot(held));assert.equal(held.player_vehicle.presentation.prepares,517);
 for(const change of [s=>s.game.driving=false,s=>s.progress.money--,s=>s.player_vehicle.id.generation++,s=>s.player_vehicle.presentation.handoffs++,s=>s.player_vehicle.presentation.registration++,s=>s.physics.epoch++,s=>s.physics.scene.steps++,s=>s.physics.r2.owned_four_wheel.body_handle[1]++,s=>s.traffic_take.evictions++,s=>s.police.runtime.last_notice='changed']){
  const changed=structuredClone(held);change(changed);assert.notDeepEqual(ownershipSnapshot(changed),ownershipSnapshot(held));
 }
 console.log('Actual Source geometry/profile, ordinary-target and exact ownership snapshot checks passed; no game/device.');
}
function owned(s,id,body){
 check(s);assert(s.game.driving&&!s.game.boarding.play&&s.player_vehicle.controlled&&s.player_vehicle.phase==='Seated');
 assert(same(s.player_vehicle.id,id));const v=s.physics.r2.owned_four_wheel;
 assert(v&&same(v.id,id)&&v.body_handle,'actual owned finite body absent');assert.deepEqual(v.body_handle,body,'theft replaced the same finite body');
 for(const p of[...s.traffic.poses,...s.motion.poses])assert(!same(p.id,id),'second car movement/draw owner survived transfer');
 assert.equal(s.player_vehicle.legacy_solver,false);return s;
}
export async function observe(c,validator){
 const{call,step,mark,shot,ready,profile}=c;let s=await call({op:'status'});check(s);
 assert(s.police?.initialized&&s.police.gpu_ready&&s.police.runtime,'actual Police report owner/assets not ready');
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.game.boarding.play);const money=s.progress.money,seen=new Set(),queries=[];let selected;
 // Only current stopped, finite, reachable actual cars qualify. A moving or
 // retired candidate is abandoned before E, with no actor/clock intervention.
 for(let attempt=0;attempt<2&&!selected;attempt++){
  let choice;for(const candidate of candidates(s).filter(v=>!seen.has(key(v.id)))){
   seen.add(key(candidate.id));const q=await call({op:'walk_route',x:candidate.goal[0],y:candidate.goal[1]});
   queries.push({id:candidate.id,goal:candidate.goal,state:q.walk_route?.state,length:q.walk_route?.length,gap:q.walk_route?.gap});
   if(q.walk_route?.state==='ready'&&q.walk_route.gap<=1.5&&q.walk_route.length<=65){usableWalk(q,candidate.goal,1.5);choice=candidate;break;}
  }
  assert(choice,'no actual local stopped ordinary Traffic car has a ready walking route: '+JSON.stringify(queries));
  let interrupted=false;
  await walkSourceRoute(c,{goal:choice.goal,label:'ordinary-occupied-traffic-door',endpointGap:1.5,
   arrived:s=>Math.hypot(s.game.walker.x-choice.goal[0],s.game.walker.y-choice.goal[1])<.3,
   guard:check,interrupted:s=>{const p=pose(s,choice.id);if(!p||Math.hypot(p.vx,p.vy)>.5||Math.hypot(p.x-choice.position[0],p.y-choice.position[1])>.5){interrupted=true;return'actual chosen Traffic owner moved';}return null;}});
  s=await call({op:'status'});if(!interrupted)selected=choice;
 }
 assert(selected,'both bounded actual Traffic approaches moved; no synthetic parked target');
 const{id,profile:sourceProfile}=selected,p=pose(s,id),d=descriptor(s,id),node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,id));
 assert(p&&d&&node);roadState(s,node,sourceProfile);const body=structuredClone(node.body_handle),counts=structuredClone(s.traffic_take);
 const anchor=[p.x,p.y],clock=s.progress.clock;s=await call({op:'interact'});
 assert(same(s.traffic_take.pending?.car,id)&&same(s.player_vehicle.id,id)&&s.game.boarding.play?.phase==='walk');
 assert(!s.traffic.state.profiles.some(p=>same(p.id,id)),'Traffic retained detached driver authority');assert.equal(s.progress.clock,clock);
 // Cancel the real walking phase: Source still evicts this actual driver once.
 s=await call({op:'interact'});
 for(let n=0;n<600&&s.traffic_take.pending;n++)s=await step({},1);
 assert(!s.traffic_take.pending&&!s.player_vehicle.id&&!s.game.boarding.play&&!s.game.driving);
 assert.equal(s.traffic_take.evictions,counts.evictions+1);assert.equal(s.traffic_take.cancellations,counts.cancellations+1);
 const person=s.traffic_take.last_driver;assert(person,'actual Source driver birth absent');
 assert(s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty));
 const notice=structuredClone(s.police.runtime.last_notice);mark('traffic-carjack-cancel-same-lease-driver',s);
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id));assert.equal(s.traffic_take.evictions,counts.evictions+1);
 assert.deepEqual(s.police.runtime.last_notice,notice,'vacant remount repeated carjack report');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);owned(s,id,body);
 const routes=medicalDriveTargets(c.data,c.index,s);let way;for(const target of routes.targets){
  let q;for(let n=0;n<120;n++){q=await call({op:'drive_route',x:target.point[0],y:target.point[1]});if(['ready','no_route'].includes(q.drive_route.state))break;s=await step({handbrake:true},1);}
  if(q.drive_route.state==='ready'&&q.drive_route.reached&&q.drive_route.gap<=3&&q.drive_route.length>=20&&q.drive_route.length<=180){way=usableWay(q,target.point,3);routes.selected=target;break;}
 }assert(way,'no real local Source road route for stolen car');let segment=1,driven=0;const start=[s.game.car.x,s.game.car.y];
 while(segment<way.points.length&&driven<3600){const control=pursuit(s,segment,start,way.points,{wheelbase:sourceProfile.axles.front-sourceProfile.axles.rear,radius:sourceProfile.spec.radius,cruise:4,turnSpeed:1.2,arrival:2.5,earlyCornerBrake:true});if(control.reached){segment++;continue;}s=await step(control.input,1);owned(s,id,body);driven++;}
 assert(segment===way.points.length&&Math.hypot(s.game.car.x-anchor[0],s.game.car.y-anchor[1])>10,'ordinary stolen-car route did not progress');
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);
 for(const view of['third','eye','overhead']){s=await shot('traffic-owned-'+view,view);owned(s,id,body);if(view==='eye')assert.equal(s.cockpit.refusal,null);}
 await call({op:'pause',value:true});s=await call({op:'status'});const held=ownershipSnapshot(s);
 await call({op:'gpu_destroy'});s=await ready('traffic-theft-device-recovery');assert.deepEqual(ownershipSnapshot(s),held);await call({op:'pause',value:false});
 const slot='hand:2',completed=s.save.completed;s=await call({op:'save',slot});const until=Date.now()+15000;
 while(s.save.busy||s.save.completed===completed){assert(Date.now()<until,'actual owned Source save did not finish');await new Promise(r=>setTimeout(r,20));s=await call({op:'status'});}
 const data=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:'+slot).toString('hex')+'.json'))));
 assert(data&&data.car?.type===sourceProfile.class);assert.equal(data.car.damage,s.game.car.damage);assert.equal(data.car.paint,s.player_vehicle.paint);
 assert(!('id'in data.car)&&!('driver'in data.car)&&!('cabin'in data.car),'runtime capability leaked into Source record');mark('traffic-owned-source-save',s);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.player_vehicle.id&&s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty));
 assert.equal(s.traffic_take.evictions,counts.evictions+1);assert.equal(s.progress.money,money);
 await c.saved('hand:1');await c.menuReload('traffic-theft-foot-menu-reload');
 return{completed:true,vehicle:id,driver:person,body_handle:body,source_owned_slot:slot,queries,routes,driven_steps:driven,cancelled_entry:true,remount_no_second_driver:true,source_notice:notice,scope:'actual local Traffic, ordinary E/cancel/remount/road drive/cab/recovery/owned Source save/Foot menu and fresh restore; all-map and owned-slot fresh restore remain separate',audio_output_measured:false,performance_qualified:false};
}
// The empty Source tile-car branch is deliberately separate from occupied theft.
// Every target is a real accepted car; E uses the ordinary shared nearest selector.
export async function observeParked(c,validator){
 const{call,step,mark,shot,ready,profile}=c;let s=await call({op:'status'});check(s);
 assert(s.parking?.live?.accepted>0&&!s.parking.error,'actual accepted Source parked cohort absent');
 const census=structuredClone(s.parking.live);mark('source-parked-accepted-census',s);
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);
 assert(speed(s)<.1);s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.game.boarding.play);const queries=[];let selected;
 for(const row of(s.parking.live.nearby??[]).slice(0,4)){
  const source=sourceRoadProfile(row),node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,row.id));
  if(!source||!node||row.logical||row.stopped_import||!row.entry_geometry||row.level!==s.game.walker_support.level||Math.hypot(row.vx,row.vy)>.1)continue;
  const goal=beside(row,row.entry_geometry),q=await call({op:'walk_route',x:goal[0],y:goal[1]});
  queries.push({id:row.id,goal,state:q.walk_route?.state,length:q.walk_route?.length,gap:q.walk_route?.gap});
  if(q.walk_route?.state==='ready'&&q.walk_route.gap<=1.5&&q.walk_route.length<=65){usableWalk(q,goal,1.5);selected={row,source,goal};break;}
 }
 assert(selected,'no real local accepted parked car has a finite body and ordinary walking route: '+JSON.stringify(queries));
 const{id}=selected.row;await walkSourceRoute(c,{goal:selected.goal,label:'ordinary-empty-source-tile-car',endpointGap:1.5,arrived:s=>Math.hypot(s.game.walker.x-selected.goal[0],s.game.walker.y-selected.goal[1])<.3,guard:check});
 s=await call({op:'status'});const node=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,id));assert(node,'actual chosen parked body disappeared');
 const body=structuredClone(node.body_handle),evictions=s.traffic_take.evictions,notice=structuredClone(s.police.runtime?.last_notice),money=s.progress.money;
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id)&&s.game.boarding.play?.phase==='walk','ordinary nearest E did not select the actual empty parked car');
 s=await call({op:'interact'});for(let n=0;n<600&&s.game.boarding.play;n++)s=await step({},1);
 assert(!s.game.driving&&!s.player_vehicle.id&&!s.game.boarding.play);assert.equal(s.traffic_take.evictions,evictions);assert.deepEqual(s.police.runtime?.last_notice,notice);
 assert(s.parking.live.nearby.some(p=>same(p.id,id)&&!p.logical),'cancelled approach lost actual tile association');
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id));for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);owned(s,id,body);
 assert(!s.parking.live.nearby.some(p=>same(p.id,id)),'actual takeSeat retained tile-owned car');assert.equal(s.traffic_take.evictions,evictions);assert.deepEqual(s.police.runtime?.last_notice,notice);
 const beforeReset=ownershipSnapshot(s);await expectControlledResetRefusal(call);s=await call({op:'status'});assert.deepEqual(ownershipSnapshot(s),beforeReset);
 const routes=medicalDriveTargets(c.data,c.index,s);let way;for(const target of routes.targets){let q;for(let n=0;n<120;n++){q=await call({op:'drive_route',x:target.point[0],y:target.point[1]});if(['ready','no_route'].includes(q.drive_route.state))break;s=await step({handbrake:true},1);}if(q.drive_route.state==='ready'&&q.drive_route.reached&&q.drive_route.gap<=3&&q.drive_route.length>=20&&q.drive_route.length<=180){way=usableWay(q,target.point,3);routes.selected=target;break;}}
 assert(way,'no actual local Source road for empty parked car');let segment=1,driven=0;const anchor=[s.game.car.x,s.game.car.y];
 while(segment<way.points.length&&driven<3600){const control=pursuit(s,segment,anchor,way.points,{wheelbase:selected.source.axles.front-selected.source.axles.rear,radius:selected.source.spec.radius,cruise:4,turnSpeed:1.2,arrival:2.5,earlyCornerBrake:true});if(control.reached){segment++;continue;}s=await step(control.input,1);owned(s,id,body);driven++;}
 assert(segment===way.points.length&&Math.hypot(s.game.car.x-anchor[0],s.game.car.y-anchor[1])>10);for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);assert(speed(s)<.1);
 for(const view of['third','eye','overhead']){s=await shot('source-parked-owned-'+view,view);owned(s,id,body);if(view==='eye')assert.equal(s.cockpit.refusal,null);}
 await call({op:'pause',value:true});s=await call({op:'status'});const held=ownershipSnapshot(s);await call({op:'gpu_destroy'});s=await ready('source-parked-device-recovery');assert.deepEqual(ownershipSnapshot(s),held);await call({op:'pause',value:false});
 const slot='hand:2',completed=s.save.completed;s=await call({op:'save',slot});const until=Date.now()+15000;while(s.save.busy||s.save.completed===completed){assert(Date.now()<until,'actual parked Source save did not finish');await new Promise(r=>setTimeout(r,20));s=await call({op:'status'});}
 const data=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:'+slot).toString('hex')+'.json'))));assert(data&&data.car?.type===selected.source.class);assert.equal(data.car.damage,s.game.car.damage);assert.equal(data.car.paint,s.player_vehicle.paint);for(const field of['id','driver','cabin','external_stop','stopped_import'])assert(!(field in data.car),'runtime authority leaked into Source record');
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);assert(!s.game.driving&&!s.player_vehicle.id&&s.player_vehicle.loose_cabins.some(v=>same(v.id,id)&&v.empty));
 const resetEpoch=s.physics.epoch,probe=s.parking.live.nearby.find(p=>!p.logical&&!p.stopped_import),probeId=probe?.id;s=await call({op:'reset'});assert(!s.error,'ordinary R reset refused a safe owner boundary');
 for(let n=0;n<1800&&(s.stopped_scene?.pending_reset||s.stopped_scene?.picture||s.physics.epoch!==resetEpoch+1||!s.physics.r2_ready);n++)s=await step({handbrake:true},1);
 check(s);assert.equal(s.physics.epoch,resetEpoch+1);assert(!s.stopped_scene?.pending_reset&&!s.stopped_scene?.picture&&s.physics.r2_ready);assert(s.motion.poses.some(p=>same(p.id,id)),'R reset lost the taken same-ID car');assert(!s.parking.live.nearby.some(p=>same(p.id,id)),'R reset returned a genuinely taken car to its tile');
 if(probeId){const row=s.parking.live.nearby.find(p=>same(p.id,probeId));assert(row,'R reset lost the untaken actual parked identity');assert.equal(row.damage,probe.damage);}
 assert.equal(s.traffic_take.evictions,evictions);assert.equal(s.progress.money,money);mark('source-parked-same-id-reset-and-save',s);
 await c.saved('hand:1');await c.menuReload('source-parked-foot-menu-reload');
 return{completed:true,branch:'ordinary_empty_source_tile_car',census,vehicle:id,body_handle:body,source_owned_slot:slot,queries,routes,driven_steps:driven,cancelled_entry:true,empty_car_no_crime:true,scene_reset:resetEpoch+1,untaken_reset_probe:probeId??null,scope:'actual accepted parked four-wheel E/cancel/remount/road/cab/GPU/Source-save/ordinary reset/menu/fresh; occupied theft remains separate; natural pavement departures and parked Moto device interaction remain pending',performance_qualified:false};
}
// Optional ordinary extension of the same city runner. It observes actual Source
// cadence and current actors; no placement, timer edit, heat or NPC controls.
export async function observePavement(c){
 const{call,step,mark,shot}=c;let s=await call({op:'status'});check(s);
 assert(s.parking?.live?.departures,'actual pavement scheduler absent');
 for(let n=0;speed(s)>.1&&n<360;n++)s=await step({handbrake:true},1);
 if(s.game.driving){s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);}
 assert(!s.game.driving&&!s.game.boarding.play);const before=s.parking.live.departures.departed,started=s.game.elapsed;mark('source-pavement-wait',s);
 for(let n=0;n<180&&s.parking.live.departures.departed===before;n++){s=await step({},30);check(s);}
 assert(s.parking.live.departures.departed===before+1,'no genuine eligible pavement car departed during bounded ordinary observation: '+JSON.stringify({elapsed:s.game.elapsed-started,pavement:s.parking.live.pavement,scheduler:s.parking.live.departures,wait:s.parking.live.wait}));
 const id=structuredClone(s.parking.live.departures.last),profile=s.traffic.state.profiles.find(p=>same(p.id,id));assert(profile?.pavement_driver&&profile.on_pavement,'same parked ID did not become the real occupied pavement Traffic owner');assert(!s.parking.live.nearby.some(p=>same(p.id,id)),'departed car retained a logical parked picture');
 let row=pose(s,id);assert(row,'actual departing Traffic picture absent');const start=[row.x,row.y];let handle;
 for(let n=0;n<600;n++){s=await step({},1);check(s);const p=pose(s,id);assert(p,'departure lost its actual Traffic owner');const body=s.physics.r2.nearby_four_wheel.find(b=>same(b.id,id));assert(body?.body_handle,'natural departure must use finite Rapier authority');if(handle)assert.deepEqual(body.body_handle,handle,'departure replaced its finite chassis');else handle=structuredClone(body.body_handle);row=p;}
 const distance=Math.hypot(row.x-start[0],row.y-start[1]);assert(distance>1,'Source departure did not progress under its real finite controller');assert.equal(s.parking.live.departures.departed,before+1,'one cadence produced more than one departure');mark('source-pavement-same-body-progress',s);for(const view of['third','eye','overhead'])await shot('source-pavement-'+view,view);
 return{completed:true,vehicle:id,body_handle:handle,distance,ordinary_elapsed:s.game.elapsed-started,scope:'actual Source pavement cadence and same-ID finite Traffic movement; no forced actor, pose, timer, heat or control',performance_qualified:false};
}
