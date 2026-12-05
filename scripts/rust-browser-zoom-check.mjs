// Actual wheel/two-touch handlers and shared Rust camera policy. No world edits.
import assert from 'node:assert/strict';
import {join} from 'node:path';
export async function observeZoom(page,out,record){
 await page.setViewportSize({width:760,height:600});await page.waitForTimeout(100);
 await page.evaluate(async ()=>{__rust.pause(false);__rust.view('overhead');await __rust.step(1);});
 const state=()=>page.evaluate(()=>__rust.status()),render=()=>page.evaluate(()=>__rust.step(1));
 const height=s=>s.camera.eye[1]-s.camera.target[1],near=(a,b)=>assert(Math.abs(a-b)<1e-8,`${a} != ${b}`);
 let s=await state();const initial=s.overhead_zoom;near(height(s),initial*100);
 await page.mouse.move(380,180);await page.mouse.wheel(0,100);
 await page.waitForFunction(z=>Math.abs(__rust.status().overhead_zoom-z*Math.exp(.12))<1e-10,initial);
 const wheel=await state();assert.deepEqual(wheel.game,s.game,'wheel advanced simulation');s=await render();near(height(s),100*s.overhead_zoom);
 const client=await page.context().newCDPSession(page);
 const points=(a,b)=>[{x:a,y:180,id:1},{x:b,y:180,id:2}],send=(type,touchPoints)=>client.send('Input.dispatchTouchEvent',{type,touchPoints});
 try{
  const before=await state();await send('touchStart',points(330,430));await send('touchMove',points(280,480));
  await page.waitForFunction(z=>Math.abs(__rust.status().overhead_zoom-Math.max(.5,z/2))<1e-10,before.overhead_zoom);
  const pinched=await state();assert.deepEqual(pinched.game,before.game,'pinch advanced simulation');
  await send('touchEnd',[]);s=await render();near(height(s),100*s.overhead_zoom);record('overhead-real-pinch',s);
  await page.screenshot({path:join(out,'overhead-pinch.png')});
  // A held gesture is cancelled by focus loss; stale moves cannot change zoom.
  await send('touchStart',points(330,430));await page.evaluate(()=>window.dispatchEvent(new Event('blur')));
  const paused=await state();await send('touchMove',points(280,480));await send('touchEnd',[]);
  assert.equal((await state()).overhead_zoom,paused.overhead_zoom);assert.deepEqual((await state()).game,paused.game);
 }finally{await client.detach();}
 await page.evaluate(async ()=>{__rust.pause(false);await __rust.step(1);});
 await page.mouse.wheel(0,100000);await page.waitForFunction(()=>__rust.status().overhead_zoom===4);s=await render();near(height(s),400);
 await page.screenshot({path:join(out,'overhead-wide.png')});
 await page.mouse.wheel(0,-100000);await page.waitForFunction(()=>__rust.status().overhead_zoom===.5);near(height(await render()),50);
 // Standard controller readings use the existing polling adapter and Rust policy.
 await page.evaluate(async ()=>{Object.defineProperty(navigator,'getGamepads',{configurable:true,value:()=>[globalThis.__zoomPad||null]});
  globalThis.__zoomPad={connected:true,mapping:'standard',axes:[0,0,0,0],buttons:Array.from({length:17},()=>({pressed:false,value:0}))};await __rust.step(1);
  __zoomPad.axes[3]=1;});
 const beforePad=await state();s=await page.evaluate(()=>__rust.step(60));near(s.overhead_zoom,beforePad.overhead_zoom*Math.exp(1.2));
 await page.evaluate(async ()=>{globalThis.__zoomPad=null;await __rust.step(1);});
 // Retain camera preference during graphics recovery, with simulation paused.
 const held=await page.evaluate(()=>{__rust.pause(true);return __rust.status();});
 await page.evaluate(async()=>await __rust.recoverGraphics());s=await render();
 assert.deepEqual(s.game,held.game);assert.deepEqual(s.progress,held.progress);assert.equal(s.overhead_zoom,held.overhead_zoom);near(height(s),height(held));
 await page.evaluate(async ()=>{__rust.pause(false);__rust.view('third');await __rust.step(1);});
 const street=await state();await page.mouse.wheel(0,100);await page.waitForTimeout(30);assert.equal((await state()).overhead_zoom,street.overhead_zoom,'street wheel changed overhead preference');
 record('overhead-wheel-pinch-pad-recovery',s);await page.evaluate(()=>__rust.pause(true));
 return{passed:true,scope:'Actual Chrome canvas wheel and two-touch events, shared Source clamps/controller zoom, focus cancellation and retained camera on device recovery; physical mobile/controller hardware and XR remain unqualified',physical_device_qualified:false};
}
