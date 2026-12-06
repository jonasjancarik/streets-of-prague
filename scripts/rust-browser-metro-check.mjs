import assert from 'node:assert/strict';
import {join} from 'node:path';
// Extends the ordinary browser runner. Every position comes from the actual
// Source start, accepted entrance, tracked ride or existing save publication.
const state=page=>page.evaluate(()=>({s:__rust.status(),m:__rust.metro()}));
const owner=x=>x.s.streaming.metro?.owner;
const economy=p=>({clock:p.clock,money:p.money,health:p.health,season:p.season,ticket:p.ticket});
async function wait(page,predicate,label,ms=120000){
 const end=Date.now()+ms;let x;
 do{x=await state(page);assert(await page.locator('#graphics').isHidden(),await page.locator('#message').textContent());assert(!x.s.streaming.metro?.error&&!owner(x)?.error,JSON.stringify(x.s.streaming.metro));if(predicate(x))return x;await page.waitForTimeout(30);}while(Date.now()<end);
 assert.fail(label+': '+JSON.stringify({modal:x.m,trip:owner(x)?.trip,traffic:x.s.streaming.traffic?.wait,ground:x.s.streaming.traffic_ground?.wait}));
}
async function approach(page){
 let x=await wait(page,x=>x.m.entrance,'actual Metro marker readiness');
 let previous=[x.s.game.walker.x,x.s.game.walker.y],stalled=0;
 for(let n=0;n<900;n+=5){
  const goal=x.m.entrance,walker=x.s.game.walker;assert(goal&&goal.distance<80,'choose a genuine reachable Metro start; no artificial entry');
  if(goal.distance<2.8)return x;
  const heading=Math.atan2(goal.point[1]-walker.y,goal.point[0]-walker.x);
  await page.evaluate(turn=>__rust.orbit(turn,0),Math.atan2(Math.sin(heading-walker.h),Math.cos(heading-walker.h)));
  await page.evaluate(()=>__rust.step(5,{throttle:.65}));x=await state(page);
  const moved=Math.hypot(x.s.game.walker.x-previous[0],x.s.game.walker.y-previous[1]);stalled=moved<.005?stalled+5:0;previous=[x.s.game.walker.x,x.s.game.walker.y];
  assert(stalled<180,'actual Metro entrance approach obstructed '+JSON.stringify({entrance:goal,walker:x.s.game.walker}));
 }assert.fail('ordinary approach did not reach actual Metro entry');
}
async function open(page){
 let x=await approach(page);
 for(let n=0;n<240&&!x.m.active;n++){
  await page.keyboard.press('KeyE');await page.waitForTimeout(250);x=await state(page);
  assert(!owner(x)?.trip?.fault&&!owner(x)?.trip?.error,JSON.stringify(owner(x)?.trip));
 }
 assert(x.m.active,'ordinary E did not open the authenticated Metro catalogue');return x;
}
async function journey(page,out,record,without,views=false){
 let x=await open(page);
 if(x.m.phase==='ticket'){await page.keyboard.press(without?'Digit5':'Digit1');x=await wait(page,x=>x.m.phase==='pick','actual ticket/Inspector admission');}
 assert.equal(x.m.phase,'pick');const picked=x;const before=x.s.streaming.physics.scene.steps,epoch=x.s.streaming.physics.epoch;
 // The adjacent actual stop on the selected Source line, never a made-up point.
 await page.keyboard.press('ArrowDown');
 for(let n=0;n<240;n++){
  await page.keyboard.press('KeyE');await page.waitForTimeout(250);x=await state(page);
  if(x.m.phase==='ride')break;
  assert(x.m.phase==='pick','unexpected Metro phase '+JSON.stringify(x.m));
 }
 assert.equal(x.m.phase,'ride','actual tracked ride never admitted');assert(owner(x).trip.destination!==owner(x).trip.from);
 assert.equal(x.s.streaming.physics.scene.steps,before,'trip started an extra street solve');assert.equal(x.s.streaming.physics.epoch,epoch);
 x=await wait(page,x=>x.s.source_materials?.draws?.metro_ride_draws>0,'actual ride geometry draw');
 if(views)for(const view of ['eye','third','overhead']){await page.evaluate(view=>__rust.view(view),view);await page.waitForTimeout(120);await page.screenshot({path:join(out,'metro-'+view+'.png')});}
 record('Metro-actual-track-same-Scene',x.s);
 await page.keyboard.press('KeyE');x=await wait(page,x=>!x.m.active&&owner(x)?.trip?.arrivals>owner(picked).trip.arrivals,'same-Scene actual station arrival');
 assert.equal(x.s.streaming.physics.epoch,epoch,'Metro replaced the actual street Scene');assert(!x.s.game.driving);assert(owner(x).trip.last_arrival?.placed&&owner(x).trip.last_arrival?.crowd,'actual on-foot arrival/Crowd did not finish');
 return x;
}
export async function observeMetro(page,out,record,{backend,inspector=false}){
 let x=await approach(page);record('Metro-real-Praha-entrance',x.s);
 const start={entry:x.m.entrance,epoch:x.s.streaming.physics.epoch};
 const opened=await open(page),before=opened.s.progress;
 await page.keyboard.press('Escape');x=await wait(page,x=>!x.m.active,'ordinary Metro cancellation');
 assert.deepEqual(economy(x.s.progress),economy(before),'cancel charged a ticket or advanced the clock');
 x=await open(page);
 const capture=await page.evaluate(()=>__rust.exportSource(1700000000100));assert.equal(JSON.parse(capture).car,null,'Source modal save must remain ordinary on-foot format');
 await page.evaluate(()=>__rust.pause(true));const held=await state(page);
 assert(await page.evaluate(async()=>{try{await __rust.importSource('{}');return false;}catch{return true;}}),'invalid load was accepted');
 x=await state(page);assert.equal(x.m.phase,held.m.phase);assert.deepEqual(x.s.progress,held.s.progress,'failed load changed modal fare/clock');
 await page.evaluate(()=>__rust.pause(false));await page.keyboard.press('Escape');
 let checked;
 if(inspector){
  // Source's real 15% arrival roll is never forced. A bounded repeated trip is
  // inconclusive unless a genuine check occurs; do not report a made-up actor.
  for(let n=0;n<24;n++){x=await journey(page,out,record,true,n===0);if(x.m.inspector?.phase==='decide'){checked={attempt:n+1,before:x.m.inspector};break;}}
  assert(checked,'no genuine Inspector check in bounded ordinary trips; inspection remains unqualified');
  const wallet=x.s.progress;await page.keyboard.press('KeyB');x=await wait(page,x=>x.m.inspector?.phase!=='decide','ordinary B pays real fine');
  assert(x.m.inspector.fines>checked.before.fines,'fine did not reach shared Inspector/Wallet');checked.after=x.m.inspector;checked.wallet_before=wallet;checked.wallet_after=x.s.progress;
 }
 x=await journey(page,out,record,false,!inspector);
 const paid=x.s.progress;const saved=await page.evaluate(()=>__rust.saveSlot('hand:1700000000101',1700000000101));
 assert.equal(JSON.parse(saved).car,null);assert.equal(JSON.parse(saved).area,'praha');
 await page.evaluate(()=>__rust.pause(true));const paused=await state(page),raw=await page.evaluate(()=>__rust.exportSource(1700000000102));
 await page.evaluate(()=>__rust.destroyDevice());
 await page.waitForFunction(backend=>{const g=__rust.status().graphics;return backend==='webgpu'?g.callback_observed:g.destroyed_by_host&&g.lost;},backend,{timeout:10000});
 await page.evaluate(()=>__rust.recoverGraphics());
 x=await wait(page,x=>x.s.graphics.ready&&x.s.source_materials.ready&&owner(x)?.marker_gpu!=null&&owner(x)?.ride_gpu!=null,'actual Metro bank recovery');
 assert.equal(x.s.streaming.physics.epoch,start.epoch);assert.deepEqual(x.s.progress,paused.s.progress);assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000102)),raw);
 await page.evaluate(()=>__rust.loadSlot('hand:1700000000101'));x=await wait(page,x=>!x.m.active&&!x.s.streaming.arrival_candidate.pending,'genuine Source fresh arrival');
 assert(!x.s.game.driving);assert.equal(x.s.progress.money,paid.money);assert.deepEqual(x.s.progress.ticket,paid.ticket);assert.equal(x.m.inspector?.phase??'off','off');record('Metro-Source-fresh-on-foot',x.s);
 return{start,inspector:checked??{requested:false},same_scene_trip:true,modal_save_format:'Source v2 on-foot; no transit schema',failed_load_preserved:true,ordinary_cancel:true,paid_trip:true,gpu_recovery_kept_cpu:true,fresh_source_arrival:true};
}
