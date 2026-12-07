// Extends the ordinary browser runner at the existing genuine Praha176 stop.
// Every actor/destination comes from the shared Run/Board. No placement or clock writes.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {SOURCE_STOP,scheduledBusR2} from './rust-bus-passenger-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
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
export async function observeBus(page,out,record,{backend}){
 const deadline=Date.now()+240000;let x=await read(page);
 const check=()=>{assert(Date.now()<deadline,'bounded actual scheduled Bus journey');assert(!x.s.streaming.scheduled_buses?.error,'actual bus preparation failed');};
 const step=async(count,input={})=>{check();await page.evaluate(({count,input})=>__rust.step(count,input),{count,input});x=await read(page);assert(await page.locator('#graphics').isHidden(),await page.locator('#message').textContent());return x;};
 const toward=async(goal)=>{const w=x.s.game.walker,heading=Math.atan2(goal[1]-w.y,goal[0]-w.x);await page.evaluate(turn=>__rust.orbit(turn,0),Math.atan2(Math.sin(heading-w.h),Math.cos(heading-w.h)));await step(5,{throttle:.65});};
 // Same pavement-side approach as the accepted Native practical journey.
 const goal=[-4364.590744043468,2114.220962140086];let stalled=0,last=[x.s.game.walker.x,x.s.game.walker.y];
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
 await page.evaluate(()=>__rust.loadSlot('hand:1700000000600'));await step(1);assert(!x.b.active&&!x.s.game.driving);assert.equal(x.s.progress.money,money-46);assert.deepEqual(x.s.progress.ticket,JSON.parse(raw).ticket);record('Bus-Source-fresh-on-foot',x.s);
 return{route:SOURCE_STOP.route,reference:'176',id,wait_frames:wait,ride_frames:ticks,destination,same_scene:true,source_on_foot_save:true,failed_load_preserved:true,recovery_kept_passenger:true};
}
