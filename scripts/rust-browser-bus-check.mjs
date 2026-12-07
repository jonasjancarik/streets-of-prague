// Extends the ordinary browser runner at the existing genuine Praha176 stop.
// Every actor/destination comes from the shared Run/Board. No placement or clock writes.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {SOURCE_STOP,scheduledBusR2} from './rust-bus-passenger-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
// Exact canonical Praha Source projection inverse of the existing authentic
// Native176 pavement approach. Ordinary linked startup still chooses its real
// nearest street/foot position; this never writes a runtime pose.
export const SOURCE_BUS_PLATFORM=[-4364.590744043468,2114.220962140086];
export const SOURCE_BUS_START='14.404623917047145,50.07864156945004';
const read=page=>page.evaluate(()=>({s:__rust.status(),b:__rust.bus()}));
export function passenger(x,id){
 const r=x.b.runtime,a=r.actors.find(a=>same(a.id,id));
 assert(x.b.active&&same(r.vehicle,id)&&a?.hired,'same actual scheduled passenger/Traffic lease');
 assert(!x.s.game.driving&&!x.s.game.boarding.play);
 if(x.s.first_person)assert(!x.s.first_person.gait_active,'a seated passenger cannot emit walking gait contacts');
 assert(Math.hypot(x.s.game.walker.x-a.x,x.s.game.walker.y-a.y)<1e-6,'seat follows actual sole-step readback');
 const physics=x.s.streaming.physics;
 scheduledBusR2({...x.s,physics:{...physics,r2_requested:true},pause_menu:{scene_epoch:physics.epoch},buses:{requested:true,ready:true,active:true,profile:'native_known_actual_complete_bus_feed',runtime:r}},id);
 return a;
}
export function driver(x,id){
 const p=x.s.streaming.physics,o=p.owned,r=p.r2.owned_four_wheel;
 assert(!x.b.active&&same(o?.controlled,id)&&same(o.id,id),'same linear Bus player owner');
 assert(!x.b.runtime.actors.some(a=>same(a.id,id)),'BusRun retained a second body/mover');
 assert(o.live&&o.return_reserved&&same(r?.id,id)&&['bus','minibus'].includes(r.class));
 assert.equal(r.readback.motion.owner,p.epoch);assert.equal(r.readback.motion.sequence,p.scene.steps);assert.equal(r.readback.motion.wheel_count,4);
 assert(!p.r2.proxies.some(a=>same(a.key?.Car,id)),'owned Bus is also a proxy');
 return r;
}
export async function observeBus(page,out,record,{backend}){
 const deadline=Date.now()+240000;let x=await read(page);
 const check=()=>{assert(Date.now()<deadline,'bounded actual scheduled Bus journey');assert(!x.s.streaming.scheduled_buses?.error,'actual bus preparation failed');};
 const step=async(count,input={})=>{check();await page.evaluate(({count,input})=>__rust.step(count,input),{count,input});x=await read(page);assert(await page.locator('#graphics').isHidden(),await page.locator('#message').textContent());return x;};
 const toward=async(goal)=>{const w=x.s.game.walker,heading=Math.atan2(goal[1]-w.y,goal[0]-w.x);await page.evaluate(turn=>__rust.orbit(turn,0),Math.atan2(Math.sin(heading-w.h),Math.cos(heading-w.h)));await step(5,{throttle:.65});};
 // Same pavement-side approach as the accepted Native practical journey.
 const goal=SOURCE_BUS_PLATFORM;let stalled=0,last=[x.s.game.walker.x,x.s.game.walker.y];
 for(let n=0;n<900&&x.b.runtime.stop?.name!==SOURCE_STOP.name;n+=5){
  assert(Math.hypot(goal[0]-x.s.game.walker.x,goal[1]-x.s.game.walker.y)<80,'use the genuine linked bus start');
  await toward(goal);const p=[x.s.game.walker.x,x.s.game.walker.y];stalled=Math.hypot(p[0]-last[0],p[1]-last[1])<.005?stalled+5:0;last=p;assert(stalled<180,'actual platform approach is obstructed');
 }
 assert.equal(x.b.runtime.stop?.name,SOURCE_STOP.name);assert(x.b.runtime.stop.placed);record('Bus176-real-platform',x.s);
 let actor,wait=0;
 while(wait<10800){
  actor=x.b.runtime.actors.find(a=>same(a.id,x.b.boardable));
  if(actor?.route===SOURCE_STOP.route&&actor.dwell>.5)break;
  const here=x.b.runtime.due.find(d=>d.route===SOURCE_STOP.route&&d.here),a=here&&x.b.runtime.actors.find(a=>same(a.id,here.id));
  if(a){await toward([a.x+Math.cos(a.h)*4.8+Math.sin(a.h)*3.2,a.y+Math.sin(a.h)*4.8-Math.cos(a.h)*3.2]);wait+=5;}
  else{await step(6,{brake:true});wait+=6;}
 }
 assert(actor?.route===SOURCE_STOP.route,'real176 never became boardable');const id=actor.id,money=x.s.progress.money,epoch=x.s.streaming.physics.epoch;
 for(let n=0;n<240&&!x.b.active;n++){
  if(same(x.b.boardable,id))await page.keyboard.press('KeyE');
  await step(1);await page.waitForTimeout(30);
 }
 passenger(x,id);
 await page.keyboard.press('Digit2');x=await read(page);assert.equal(x.s.progress.money,money-46,'actual shared PID fare');
 const raw=await page.evaluate(()=>__rust.saveSlot('hand:1700000000600',1700000000600));assert.equal(JSON.parse(raw).car,null,'Source passenger save is ordinary on-foot, no invented transit schema');
 await page.evaluate(()=>__rust.pause(true));const held=await read(page),draws=await page.evaluate(()=>__rust.randomDraws());
 assert(await page.evaluate(async()=>{try{await __rust.importSource('{}');return false;}catch{return true;}}));
 x=await read(page);assert.deepEqual(x.s.progress,held.s.progress);assert.deepEqual(x.b.runtime,held.b.runtime);assert.equal(await page.evaluate(()=>__rust.randomDraws()),draws);
 await page.evaluate(()=>__rust.destroyDevice());await page.waitForFunction(backend=>{const g=__rust.status().graphics;return backend==='webgpu'?g.callback_observed:g.destroyed_by_host&&g.lost;},backend,{timeout:10000});
 await page.evaluate(()=>__rust.recoverGraphics());await page.waitForFunction(()=>__rust.status().graphics.ready&&__rust.status().source_materials.ready,null,{timeout:120000});
 x=await read(page);assert.deepEqual(x.s.progress,held.s.progress);assert.equal(x.s.streaming.physics.epoch,epoch);passenger(x,id);await page.evaluate(()=>__rust.pause(false));
 await page.keyboard.press('KeyS');x=await read(page);const destination=x.b.runtime.destination;assert.equal(destination,actor.stop+1);
 for(const view of ['third','eye','overhead']){await page.evaluate(async view=>{__rust.view(view);await __rust.step(1);},view);await page.screenshot({path:join(out,'bus176-'+view+'.png')});}
 let ticks=0;while(x.b.active&&ticks<10800){passenger(x,id);await step(6,{run:true});ticks+=6;}
 assert(!x.b.active,'actual selected stop not reached');const landing=x.b.runtime.last_landing;
 assert(landing&&same(landing.id,id)&&landing.route===SOURCE_STOP.route&&landing.halt===destination);assert.equal(x.s.streaming.physics.epoch,epoch);assert.equal(x.s.progress.money,money-46);record('Bus176-supported-alighting',x.s);
 // The SAME real stop/Run, not a second spawned fixture. F leaves the ride,
 // the existing GetIn hook releases its driver, and E cancels that same phase.
 for(let n=0;n<180&&!x.b.active;n++){
  if(same(x.b.boardable,id))await page.keyboard.press('KeyE');
  else{const a=x.b.runtime.actors.find(a=>same(a.id,id));assert(a&&a.dwell>0,'actual bus left before ordinary reboarding');await toward([a.x+Math.cos(a.h)*4.8+Math.sin(a.h)*3.2,a.y+Math.sin(a.h)*4.8-Math.cos(a.h)*3.2]);}
  await step(1);await page.waitForTimeout(20);
 }
 const body=passenger(x,id),before=x.s.streaming.traffic.take;
 const handle=x.s.streaming.physics.r2.nearby_four_wheel.find(r=>same(r.id,id)).body_handle;
 await page.keyboard.press('KeyF');x=await read(page);assert(!x.b.active&&same(x.s.streaming.physics.owned.controlled,id));assert(x.s.streaming.traffic.take.pending);
 await page.keyboard.press('KeyE');
 for(let n=0;x.s.streaming.traffic.take.pending||x.s.game.boarding.play;n++){
  assert(n<240,'bounded actual bus driver cancellation');await step(1,{brake:true});
 }
 x=await read(page);assert.equal(x.s.streaming.traffic.take.cancellations,before.cancellations+1);assert(!x.s.streaming.physics.owned.controlled);assert(same(x.s.streaming.physics.owned.parked_pose?.id,id));
 await page.keyboard.press('KeyE');
 for(let n=0;!x.s.game.driving||x.s.game.boarding.play;n++){
  assert(n<420,'bounded ordinary same-bus reentry');await step(1,{brake:true});
 }
 const actual=driver(x,id);assert.deepEqual(actual.body_handle,handle,'F/return replaced the actual R2 body');assert.equal(x.s.streaming.physics.epoch,epoch);
 assert(x.s.streaming.traffic.take.last_driver&&!same(x.s.streaming.traffic.take.last_driver,id));record('Bus176-F-cancel-same-lease-driver',x.s);
 for(const view of ['third','eye','overhead']){await page.evaluate(async view=>{__rust.view(view);await __rust.step(1,{brake:true});},view);await page.screenshot({path:join(out,'bus176-driven-'+view+'.png')});}
 await page.keyboard.press('KeyX');x=await read(page);assert(same(x.b.runtime.stop_waiting.player_bus?.[0],id),'X must use the actual nearby stop queue');
 const parked=[x.s.game.car.x,x.s.game.car.y];await step(24,{throttle:1});driver(x,id);assert(Math.hypot(x.s.game.car.x-parked[0],x.s.game.car.y-parked[1])<.25,'open passenger doors failed to hold the driven body');
 if(x.b.runtime.stop_waiting.player_bus)await page.keyboard.press('KeyX');
 for(let n=0;x.s.game.car.door&&x.s.game.car.door[2]+x.s.game.car.door[3]>.02;n++){
  assert(n<180,'bounded actual passenger door closure');await step(1,{brake:true});
 }
 const drivenRaw=await page.evaluate(()=>__rust.saveSlot('hand:1700000000601',1700000000601));assert.equal(JSON.parse(drivenRaw).car.type,body.kind);
 await page.keyboard.press('KeyE');
 for(let n=0;x.s.game.driving||x.s.game.boarding.play;n++){assert(n<240,'actual driven bus return');await step(1,{brake:true});}
 assert(!x.s.streaming.physics.owned.controlled&&same(x.s.streaming.physics.owned.parked_pose?.id,id));record('Bus176-X-and-same-body-return',x.s);
 await page.evaluate(()=>__rust.loadSlot('hand:1700000000601'));await step(1,{brake:true});
 const restored=x.s.streaming.physics.owned.id;driver(x,restored);assert.equal(x.s.streaming.physics.epoch,epoch+1);assert.equal(x.s.streaming.physics.owned.kind,body.kind);assert(x.s.streaming.physics.owned.source_bus_picture);record('Bus176-Source-driver-fresh-restore',x.s);
 await page.evaluate(()=>__rust.loadSlot('hand:1700000000600'));await step(1);assert(!x.b.active&&!x.s.game.driving);assert.equal(x.s.progress.money,money-46);assert.deepEqual(x.s.progress.ticket,JSON.parse(raw).ticket);record('Bus-Source-fresh-on-foot',x.s);
 return{route:SOURCE_STOP.route,reference:'176',id,wait_frames:wait,ride_frames:ticks,destination,same_scene:true,source_on_foot_save:true,failed_load_preserved:true,recovery_kept_passenger:true,takeover_cancel:true,passenger_doors:true,same_body_return:true,source_bus_restore:true};
}
