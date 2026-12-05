// Thin actual traffic extension to the existing browser correctness route.
// Reads genuine Rust actors and sends ordinary controls; never creates/moves one.
import assert from 'node:assert/strict';
import {join} from 'node:path';
const city=s=>s.streaming?.traffic;
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
const wait=ms=>new Promise(r=>setTimeout(r,ms));
async function advance(page,n,input={}){const s=await page.evaluate(({n,input})=>__rust.step(n,input),{n,input});await wait(12);return s;}
export async function observeTraffic(page,out,record){
 let s=await page.evaluate(()=>__rust.status());assert(city(s)?.runtime.initial_complete,'actual Source traffic scatter incomplete');
 const count=city(s).runtime.active;assert(count>0&&city(s).actors.length===count,'real logical traffic missing');
 assert(city(s).actors.some(a=>a.two_wheel),'Source Bike/Moto presence must not be hidden');
 const before=new Map(city(s).actors.map(a=>[JSON.stringify(a.id),[a.x,a.y]]));
 s=await advance(page,120);record('traffic-same-actors-moved',s);
 assert(city(s).actors.some(a=>{const p=before.get(JSON.stringify(a.id));return p&&Math.hypot(a.x-p[0],a.y-p[1])>.1;}),'actual same-ID traffic did not move');
 assert(s.cpu_ledger.used<=s.cpu_ledger.limit&&s.cpu_ledger.unattributed_cpu===0,'traffic loans must close actual Source CPU ledger');
 assert(city(s).cycles&&city(s).cycles.frames>=0,'real cycle picture coordinator absent');
 if(s.game.driving){assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);}
 assert(!s.game.driving&&!s.game.boarding.play,'ordinary traffic approach requires genuine Foot');
 await page.evaluate(()=>__rust.view('third'));
 let target,approached=false,stalled=0,last=[s.game.walker.x,s.game.walker.y];
 for(let tick=0;tick<1800;tick+=5){
  const w=s.game.walker;
  if(!target){const near=city(s).actors.filter(a=>a.takeable&&a.speed<1.5&&Math.hypot(a.x-w.x,a.y-w.y)<40).sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y));target=near[0]?.id;}
  const a=city(s).actors.find(a=>same(a.id,target));
  if(!a){s=await advance(page,5);target=null;continue;}
  const goal=[a.x+Math.sin(a.h)*1.8,a.y-Math.cos(a.h)*1.8],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
  if(d<.45&&await page.evaluate(()=>__rust.interact())){approached=true;break;}
  const wanted=Math.atan2(goal[1]-w.y,goal[0]-w.x),turn=Math.atan2(Math.sin(wanted-w.h),Math.cos(wanted-w.h));
  await page.evaluate(turn=>__rust.orbit(turn,0),turn);
  s=await advance(page,5,{throttle:d<1?.3:.8});
  const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005?stalled+5:0;last=[s.game.walker.x,s.game.walker.y];
  assert(stalled<180,'actual ordinary traffic approach is obstructed: '+JSON.stringify({target,walker:s.game.walker,actor:a,wait:city(s).wait}));
 }
 assert(approached,'no genuinely reachable ordinary Traffic door on the bounded live route');
 let entered=record('traffic-real-E-approach',await page.evaluate(()=>__rust.status()));
 assert(city(entered).take.pending,'E did not retain the genuine Traffic driver');
 const id=entered.streaming.physics.owned.id,epoch=entered.streaming.physics.epoch;
 // Cancel through the actual existing GetIn host, then re-enter the SAME car.
 assert(await page.evaluate(()=>__rust.interact()),'ordinary E cancel refused');
 for(let i=0;i<240;i++){s=await advance(page,1);if(!city(s).take.pending&&!s.game.boarding.play)break;}
 record('traffic-actual-canceled-driver-published',s);assert(!city(s).take.pending&&!s.game.driving);assert(city(s).take.evictions===1&&city(s).take.cancellations===1);
 assert(same(s.streaming.physics.owned.id,id)&&s.streaming.physics.owned.parked,'cancellation lost the same body/lease');
 assert(await page.evaluate(()=>__rust.interact()),'same real vacant car re-entry refused');
 for(let i=0;i<300;i++){s=await advance(page,1);if(s.game.driving&&!s.game.boarding.play)break;}
 record('traffic-same-car-seated',s);assert(s.game.driving&&!s.game.boarding.play&&same(s.streaming.physics.owned.id,id));assert.equal(s.streaming.physics.epoch,epoch);
 const distance=s.game.distance_driven;s=await advance(page,120,{throttle:.3});assert(s.game.distance_driven>distance+.5,'taken actual car did not drive');s=await advance(page,120,{brake:true});
 const raw=await page.evaluate(()=>__rust.saveSlot('hand:browser-traffic',1700000000500)),saved=JSON.parse(raw);assert(saved.car&&typeof saved.heat==='number');
 for(const v of ['third','eye','overhead']){await page.evaluate(v=>{__rust.view(v);__rust.step(1);},v);await page.screenshot({path:join(out,'traffic-owned-'+v+'.png')});}
 assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);assert(!s.game.driving&&s.streaming.physics.owned.parked&&same(s.streaming.physics.owned.id,id));
 await page.evaluate(raw=>__rust.importSource(raw),raw);
 await page.evaluate(()=>__rust.resume());await page.waitForFunction(()=>__rust.status().streaming?.traffic?.runtime.initial_complete,null,{timeout:120000});
 s=record('traffic-source-menu-fresh-namespace',await page.evaluate(()=>__rust.step(1)));assert(s.game.driving&&s.streaming.physics.owned.live);assert(s.streaming.physics.epoch>epoch);assert.equal(s.game.car.damage,saved.car.damage);assert.equal(city(s).wanted.heat,saved.heat);
 const loadedType=saved.car.type;
 await page.reload({waitUntil:'domcontentloaded'});
 await page.waitForFunction(()=>globalThis.__rust,null,{timeout:120000});await page.waitForFunction(()=>__rust.status().frames>0,null,{timeout:15000});
 const fresh=record('traffic-fresh-browser-before-Source-load',await page.evaluate(()=>__rust.status()));assert(fresh.streaming.traffic.runtime.initial_complete);
 await page.evaluate(raw=>__rust.importSource(raw),raw);await page.evaluate(()=>__rust.resume());
 await page.waitForFunction(()=>__rust.status().streaming?.traffic?.runtime.initial_complete,null,{timeout:120000});
 s=record('traffic-fresh-browser-Source-owned-restored',await page.evaluate(()=>__rust.step(1)));assert(s.game.driving&&s.streaming.physics.owned.live);assert.equal(s.streaming.physics.r2.owned_four_wheel.class,loadedType);assert.equal(s.game.car.damage,saved.car.damage);
 assert.equal(s.traffic_picture?.avatars.capacity,48,'actual same-bank Source rider capacity');assert(s.traffic_picture.avatars.visible<=48);
 return {logical_traffic:count,same_ID_motion:true,actual_E_driver_cancel_return:true,Source_capture_restore:true,fresh_browser_reload:true,owned_cycle_E_restore:'required immediate follow-on',full_browser_parity:false};
}
