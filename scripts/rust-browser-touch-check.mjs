// Reuses the ordinary browser MVP, real DOM handlers and fixed Rust steps.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {frontDoorPoint} from './rust-courier-smoke.mjs';
export async function observeTouch(page,out,record){
 await page.setViewportSize({width:390,height:844});
 await page.evaluate(async ()=>{__rust.view('third');__rust.pause(false);await __rust.step(1);});
 assert(await page.locator('#touch').isVisible());
 const step=n=>page.evaluate(n=>__rust.step(n),n),state=()=>page.evaluate(()=>__rust.status());
 const hold=async(selector,n)=>{const b=await page.locator(selector).boundingBox();assert(b);await page.mouse.move(b.x+b.width/2,b.y+b.height/2);await page.mouse.down();const s=await step(n);await page.mouse.up();return s;};
 // Source-save checks reconstruct the actual starter car; approach its current
 // genuine model door, rather than assuming it stayed at the former parked pose.
 let current=await state(),door=frontDoorPoint(current.game.car,current.game.walker),ticks=0;
 const thumb=await page.locator('#thumb-ring').boundingBox();await page.mouse.move(thumb.x+thumb.width/2,thumb.y+thumb.height/2);await page.mouse.down();await page.mouse.move(thumb.x+thumb.width/2,thumb.y+thumb.height/2-31);
 while(Math.hypot(current.game.walker.x-door[0],current.game.walker.y-door[1])>.35){assert(ticks<600,'actual starter door approach exhausted');const w=current.game.walker;await page.evaluate(yaw=>__rust.orbit(yaw,0),Math.atan2(door[1]-w.y,door[0]-w.x)-w.h);current=await step(12);ticks+=12;}
 await page.mouse.up();await step(20);record('touch-actual-door-approached',await state());
 await page.locator('[data-tap="interact"]').click();let s=await step(180);assert(s.game.driving&&!s.game.boarding.play,'touch action did not enter actual Hatch');
 record('touch-entered',s);
 const before=s.game.distance_driven;s=await hold('[data-pedal="1"]',90);assert(s.game.distance_driven>before+.5,'touch gas did not drive');
 s=await hold('#touch-hand',180);assert(Math.hypot(s.game.car.vx,s.game.car.vy)<.5,'touch handbrake did not stop');
 record('touch-pedals-braked',s);
 await page.screenshot({path:join(out,'touch-driving-390.png')});
 const gas=await page.locator('[data-pedal="1"]').boundingBox();await page.mouse.move(gas.x+gas.width/2,gas.y+gas.height/2);await page.mouse.down();await step(1);
 await page.evaluate(()=>window.dispatchEvent(new Event('blur')));
 const paused=await state(),held=await step(60);assert(paused.game.paused);assert.deepEqual(held.game,paused.game);assert.deepEqual(held.progress,paused.progress);
 assert.equal((await page.evaluate(()=>__rust.touchStatus())).pedals,0,'background retained touch pressure');await page.mouse.up();
 await page.locator('[data-tap="pause"]').click();await step(1);
 await page.locator('#touch-mode').click();assert((await page.evaluate(()=>__rust.touchStatus())).stick_only,'one-hand preference not selected');
 s=await state();const h=s.game.car.h,ring=await page.locator('#thumb-ring').boundingBox(),cx=ring.x+ring.width/2,cy=ring.y+ring.height/2;
 await page.mouse.move(cx,cy);await page.mouse.down();await page.mouse.move(cx+48*Math.cos(h),cy-48*Math.sin(h));
 const driven=await step(60);await page.mouse.up();assert(driven.game.distance_driven>s.game.distance_driven+.1,'Source one-hand stick did not drive');
 await hold('#touch-hand',180);await page.locator('[data-tap="interact"]').click();s=await step(180);assert(!s.game.driving&&!s.game.boarding.play);
 record('touch-stick-driven-and-exited',s);
 const foot=s.game.distance_walked,b=await page.locator('#thumb-ring').boundingBox();await page.mouse.move(b.x+b.width/2,b.y+b.height/2);await page.mouse.down();await page.mouse.move(b.x+b.width/2,b.y+b.height/2-24);s=await step(60);await page.mouse.up();assert(s.game.distance_walked>foot+.3,'touch thumb did not walk');
 await page.screenshot({path:join(out,'touch-walking-390.png')});
 const bounds=await page.locator('#touch button:visible').evaluateAll(bs=>bs.map(b=>{const r=b.getBoundingClientRect();return {text:b.textContent,left:r.left,right:r.right,top:r.top,bottom:r.bottom,width:r.width,height:r.height};}));
 assert(bounds.every(b=>b.left>=0&&b.right<=390&&b.top>=0&&b.bottom<=844&&b.width>=44&&b.height>=44),'mobile controls clipped or too small');
 await page.setViewportSize({width:760,height:390});await page.waitForTimeout(100);await step(1);await page.screenshot({path:join(out,'touch-landscape-760.png')});
 await page.evaluate(()=>__rust.pause(true));return {passed:true,scope:'Browser-automated real pointer controls through shared Rust: enter, pedals, brake, focus release, one-hand driving, exit and thumb walking; physical mobile/touch hardware, full input/content and accessibility gates remain open',physical_device_qualified:false,bounds};
}
