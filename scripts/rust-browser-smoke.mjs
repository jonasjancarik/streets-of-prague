// Actual browser correctness, not a frame-time benchmark or an XR receipt.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,writeFileSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve,join} from 'node:path';
import {checkIn} from './game-lock.mjs';
import {saveOccupied,observeSourceSaves} from './rust-browser-source-save-check.mjs';
import {observeTouch} from './rust-browser-touch-check.mjs';
import {observeZoom} from './rust-browser-zoom-check.mjs';
import {observeSettings} from './rust-browser-settings-check.mjs';
import {beginSavedVan,observeVanReturn,beginSavedRoad,observeRoadReturn} from './rust-browser-saved-van-check.mjs';
import {observeSourceWorld} from './rust-browser-source-world-check.mjs';
import {installXRProbe,observeXR} from './rust-browser-xr-check.mjs';
const root=resolve(import.meta.dirname,'..'),args=process.argv.slice(2);
assert(args.every(a=>a==='--owned-van'||a==='--rapier'||a==='--detailed'||a==='--materials'||a==='--source-world'||a==='--xr'||a==='--webgl2'||a==='--source-saves'||a==='--recovery'||a==='--audio'||a==='--context-loss'||a==='--gamepad'||a==='--touch'||a==='--zoom'||a==='--haptics'||a==='--settings'||/^--(?:assets|port|owned)=.+$/.test(a)));

assert(!args.includes('--owned-van')||!['--gamepad','--touch','--xr','--haptics'].some(a=>args.includes(a)),'saved Van observer uses the bounded ordinary keyboard route; device combinations remain their separate existing checks');
assert(!args.includes('--owned-van')||['--source-world','--materials','--detailed','--rapier'].every(a=>args.includes(a)),'saved Van requires actual joint Source profile');
assert(!args.includes('--rapier')||args.includes('--source-world'),'Rapier authority requires actual streamed Source support');
assert(!args.includes('--detailed')||args.includes('--materials'),'detailed actors require the connected Source material consumer');
assert(!args.includes('--materials')||args.includes('--source-world'),'Source materials require the actual streamed Source profile');
assert(!args.includes('--materials')||!args.includes('--xr'),'off-axis Source material XR remains a required separate consumer');
assert(!args.includes('--context-loss')||args.includes('--webgl2'),'real context-loss check requires WebGL2');
const opt=k=>args.find(a=>a.startsWith('--'+k+'='))?.slice(k.length+3);
const ordinary=opt('owned');assert(!ordinary||['hatch','suv','estate','pickup','taxi','sedan','coupe','bus','minibus'].includes(ordinary),'class requires actual additional prepared model/lifecycle');
assert(!ordinary||!args.includes('--owned-van'),'select one saved road scenario');
assert(!ordinary||['--source-world','--materials','--detailed','--rapier'].every(a=>args.includes(a)),'ordinary road bodies require joint Source profile');
assert(!ordinary||!['--gamepad','--touch','--xr','--haptics'].some(a=>args.includes(a)),'selected road observer uses bounded ordinary keyboard flow');
const assets=resolve(opt('assets')||join(root,'public')),port=Number(opt('port')||8175);
assert(Number.isInteger(port)&&port>0&&port<65536);
const backend=args.includes('--webgl2')?'webgl2':'webgpu';
const out=join(root,'docs/evidence/rust-browser-smoke',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});
const result={passed:false,backend,correctness_only:true,performance_qualified:false,audio_qualified:false,source_saves_connected:false,visual_review_required:true,errors:[],trace:[]};
const pinned=['rust/browser/pkg/sop_web_bg.wasm','rust/browser/pkg/sop_web.js','rust/browser/host.mjs','rust/browser/audio.mjs','rust/browser/touch.mjs','rust/browser/xr.mjs','rust/browser/haptics.mjs','rust/browser/haptic-feedback.mjs','rust/browser/index.html','scripts/rust-browser-smoke.mjs','scripts/rust-browser-source-save-check.mjs'];
if(args.includes('--owned-van')||ordinary)pinned.push('scripts/rust-browser-saved-van-check.mjs','scripts/rust-sedan-smoke.mjs','rust/assets/near-traffic-v1.json','rust/assets/near-traffic-v1.bin.gz','rust/crates/sop-app/src/road/native_player_vehicle.rs','rust/crates/sop-app/src/road/native_player_cabin.rs','rust/crates/sop-app/src/road/native_motion.rs','rust/crates/sop-app/src/persistence/four_wheel.rs','rust/crates/sop-web/src/van.rs','rust/crates/sop-web/src/session.rs','rust/crates/sop-render/src/road_pose.rs','rust/crates/sop-render/src/capabilities.rs','rust/crates/sop-render/src/lib.rs','rust/crates/sop-render/src/city_cars/near.rs');
if(args.includes('--audio'))pinned.push('public/audio/bump-door.m4a');
if(['sedan','coupe'].includes(ordinary))pinned.push('rust/assets/formed-road-v1.json','rust/assets/formed-'+ordinary+'-v1.bin.gz','rust/crates/sop-web/src/formed.rs','rust/crates/sop-world/src/models/formed_'+ordinary+'.rs');
if(['bus','minibus'].includes(ordinary))pinned.push('rust/assets/bus-service-v1.json','rust/assets/bus-service-v1.bin.gz','public/car-drivers.glb','rust/crates/sop-web/src/owned_bus.rs','rust/crates/sop-world/src/models/bus_service.rs','rust/crates/sop-render/src/bus_service.rs','rust/crates/sop-render/src/bus_service.wgsl','rust/crates/sop-render/src/city_cars.rs','rust/crates/sop-render/src/city_cars/near.rs','rust/crates/sop-web/src/source.rs');
const hash=b=>createHash('sha256').update(b).digest('hex');
result.inputs=Object.fromEntries(pinned.map(p=>{const b=readFileSync(join(root,p));return[p,{bytes:b.length,sha256:hash(b)}];}));
const sleep=ms=>new Promise(r=>setTimeout(r,ms));let slot,server,browser;
try{
 slot=await checkIn('bench','Rust browser '+backend+' ordinary walking/driving');await slot.take();
 server=spawn(process.execPath,[join(root,'scripts/rust-browser-host.mjs'),'--assets='+assets,'--port='+port],{cwd:root,windowsHide:true,stdio:['ignore','pipe','pipe']});
 let log='';server.stdout.on('data',x=>log+=x);server.stderr.on('data',x=>log+=x);
 const owned='http://127.0.0.1:'+port+'/rust-host/index.html';
 for(let n=0;n<100&&!log.includes(owned)&&server.exitCode===null;n++)await sleep(30);
 assert(log.includes(owned)&&server.exitCode===null,'owned local asset server did not start: '+log);
 const {chromium}=createRequire(import.meta.url)('playwright');
 browser=await chromium.launch({channel:'chrome',headless:true});result.browser_version=browser.version();
 const page=await browser.newPage({viewport:{width:960,height:640}});
 result.failed_requests=[];
 page.on('response',r=>{if(r.status()>=400)result.failed_requests.push({status:r.status(),url:r.url()});});
 if(args.includes('--xr'))await installXRProbe(page);
 result.optional_asset_misses=[];result.console_404_count=0;
 page.on('pageerror',e=>result.errors.push(e.stack));page.on('console',m=>{if(m.type()==='error'){if(m.text()==='Failed to load resource: the server responded with a status of 404 (Not Found)')result.console_404_count++;else result.errors.push(m.text());}});
 const started=Date.now();await page.goto(owned+'?backend='+backend+(args.includes('--touch')?'&touch':'')+(args.includes('--source-world')?'&world=source':'')+(args.includes('--materials')?'&materials=source':'')+(args.includes('--detailed')?'&actors=detailed':'')+(args.includes('--rapier')?'&physics=rapier':'')+(args.includes('--owned-van')?'&owned=van':ordinary?'&owned='+(['sedan','coupe','bus','minibus'].includes(ordinary)?ordinary:'ordinary'):''),{waitUntil:'domcontentloaded'});
 await page.waitForFunction(()=>globalThis.__rust||(!document.querySelector('#message').hidden&&!document.querySelector('#message').textContent.includes('Loading')),null,{timeout:120000});
 assert(await page.evaluate(()=>!!globalThis.__rust),await page.locator('#message').textContent());
 await page.waitForFunction(()=>__rust.status().frames>0,null,{timeout:15000});
 result.cold_host_wall_ms=Date.now()-started;result.prepared_wasm_memory_bytes=await page.evaluate(()=>__rust.memoryBytes());
 result.adapter=await page.evaluate(async backend=>{if(backend==='webgpu'){const a=await navigator.gpu?.requestAdapter();return a?{vendor:a.info.vendor,architecture:a.info.architecture,device:a.info.device,description:a.info.description,isFallbackAdapter:a.info.isFallbackAdapter}:null;}
  const gl=document.createElement('canvas').getContext('webgl2');if(!gl)return null;const e=gl.getExtension('WEBGL_debug_renderer_info');const info={vendor:gl.getParameter(e?e.UNMASKED_VENDOR_WEBGL:gl.VENDOR),renderer:gl.getParameter(e?e.UNMASKED_RENDERER_WEBGL:gl.RENDERER)};gl.getExtension('WEBGL_lose_context')?.loseContext();return info;},backend);
 const record=(label,state)=>{result.trace.push({label,state});return state;};
 const first=record('cold',await page.evaluate(()=>__rust.step(1)));if(args.includes('--rapier')){assert(first.streaming.physics?.requested&&first.streaming.physics.r2.original_present,'actual shared Original Hatch Scene absent');assert.equal(first.streaming.physics.r2.pending_contacts,false);}if(args.includes('--materials')){assert(first.source_materials.requested&&first.source_materials.ready);assert.equal(first.source_materials.actor_contract,args.includes('--detailed')?'detailed':'portable_canonical');if(args.includes('--detailed'))assert(first.source_materials.detailed_gpu_ready&&first.source_materials.detailed.pose_ready);}assert.equal(first.handling,'physical');assert.equal(first.backend,backend);assert(first.frames>0);
 if(ordinary||args.includes('--owned-van')){assert.equal(first.source_materials.road_transport,backend==='webgl2'?'rgba32uint':'storage');assert.equal(first.source_materials.road_pose_texture_bytes>0,backend==='webgl2');}
 const pad=async(buttons=0,triggers=[0,0])=>page.evaluate(({buttons,triggers})=>{globalThis.__padProbe={connected:true,mapping:'standard',axes:[0,0,0,0],buttons:Array.from({length:17},(_,i)=>({pressed:!!(buttons&(1<<i)),value:i===6?triggers[0]:i===7?triggers[1]:Number(!!(buttons&(1<<i)))}))};},{buttons,triggers});
 if(args.includes('--gamepad')){
  // Substitute only the device's ordinary input readings, never Game/world state.
  await page.evaluate(()=>Object.defineProperty(navigator,'getGamepads',{configurable:true,value:()=>[null,globalThis.__padProbe||null]}));
  await pad();await page.evaluate(()=>__rust.step(1));
 }
 if(args.includes('--audio')){
  assert.equal((await page.evaluate(()=>__rust.audioStatus())).state,'uninitialized','sound started before trusted input');
  await page.keyboard.press('x');
  await page.waitForFunction(()=>{const a=__rust.audioStatus();return a.ready&&a.state==='running'||a.error;},null,{timeout:15000});
  const a=await page.evaluate(()=>__rust.audioStatus());assert(a.ready&&a.state==='running'&&!a.error,JSON.stringify(a));result.audio_activation=a;
 }
 const walked=record('ordinary-walk',await page.evaluate(()=>__rust.step(60,{throttle:1})));assert(walked.game.distance_walked>first.game.distance_walked+.5);
 record('approach-car',await page.evaluate(()=>{__rust.step(24,{throttle:1});return __rust.step(20);}));
 if(args.includes('--gamepad'))await pad(1<<2);else assert(await page.evaluate(()=>__rust.interact()),'ordinary E did not select the real car');
 const entered=record('entered',await page.evaluate(()=>__rust.step(180)));assert(entered.game.driving);
 if(args.includes('--gamepad')){assert(!entered.game.boarding.play,'held X repeated entry');await pad();}
 if(args.includes('--audio')){
  const a=await page.evaluate(()=>__rust.audioStatus());assert(entered.audio.door_events>0&&entered.audio.recipes>0&&a.played>0,'actual shared door-shut event did not reach Web Audio');assert(a.voices<=a.capacity&&!a.error);result.audio_entry=a;
  const held=await page.evaluate(()=>{__rust.pause(true);return __rust.status();});
  assert.equal((await page.evaluate(()=>__rust.audioStatus())).voices,0,'pause retained sounding voices');
  assert.deepEqual((await page.evaluate(()=>__rust.step(60))).game,held.game);
  await page.evaluate(()=>__rust.pause(false));
 }
 if(args.includes('--gamepad')){
  // Source activates a resumed pad on a pressed button/full trigger, then keeps
  // its analogue value as pressure eases below the device's pressed threshold.
  await pad(1<<7,[0,1]);await page.evaluate(()=>__rust.step(1));await pad(0,[0,.4]);
 }
 if(args.includes('--owned-van'))result.saved_van=await beginSavedVan(page,out,record);
 if(ordinary)result.saved_ordinary=await beginSavedRoad(page,out,record,ordinary);
 const driven=record('driven',await page.evaluate(pad=>__rust.step(120,pad?{}:{throttle:.4}),args.includes('--gamepad')));assert(driven.game.distance_driven>entered.game.distance_driven+1);
 if(args.includes('--source-world'))result.source_world=await observeSourceWorld(page,out,record);
 if(args.includes('--haptics')){
  // Substitute only optional device endpoints; shared Rust produces the real
  // driven impact. Keep one unresolved effect so pause/disable must cancel it.
  await page.evaluate(()=>{
   globalThis.__hapticProbe={effects:[],resets:0,phone:[]};
   const actuator={effects:['dual-rumble'],playEffect:(kind,params)=>{__hapticProbe.effects.push({kind,...params});return new Promise(()=>{});},reset:()=>{__hapticProbe.resets++;return Promise.resolve();}};
   const neutral={connected:true,mapping:'standard',axes:[0,0,0,0],buttons:Array.from({length:17},()=>({pressed:false,value:0}))};
   Object.defineProperty(navigator,'getGamepads',{configurable:true,value:()=>{const p=globalThis.__padProbe||neutral;p.vibrationActuator=actuator;return[p];}});
   Object.defineProperty(navigator,'vibrate',{configurable:true,value:pattern=>{__hapticProbe.phone.push(pattern);return true;}});
  });
  if(args.includes('--gamepad'))await pad();
  const baseline=await page.evaluate(()=>__rust.hapticsStatus());assert(baseline.on&&baseline.playing);
  let impact;
  for(let n=0;n<150;n++){
   impact=await page.evaluate(()=>({state:__rust.step(12,{throttle:1}),haptics:__rust.hapticsStatus(),device:__hapticProbe}));
   if(impact.haptics.events>baseline.events)break;
  }
  assert(impact.haptics.events>baseline.events&&impact.device.effects.length>0,'ordinary controlled impact did not reach browser haptics');
  assert(impact.state.game.driving&&impact.state.game.collisions>driven.game.collisions,'feedback must come from an actual controlled collision');
  assert(impact.device.effects.every(e=>e.kind==='dual-rumble'&&e.duration>0&&e.duration<=200&&e.strongMagnitude>0&&e.strongMagnitude<=1));
  await page.evaluate(()=>__rust.pause(true));const pausedFeedback=await page.evaluate(()=>({status:__rust.hapticsStatus(),resets:__hapticProbe.resets}));
  assert(!pausedFeedback.status.playing&&pausedFeedback.status.devices.pending===0&&pausedFeedback.resets>0,'pause retained actual host effect ownership');
  await page.locator('#haptics').click();assert.equal(await page.locator('#haptics').getAttribute('aria-pressed'),'false');
  assert.equal(await page.evaluate(()=>localStorage.getItem('haptics')),'off');
  await page.locator('#haptics').click();await page.evaluate(()=>{__rust.pause(false);__rust.step(1);});
  result.haptics={impact:record('actual-impact-feedback',impact.state),device:impact.device,pause:pausedFeedback,hardware_qualified:false,scope:'Real shared Rust driven collision through actual browser host; synthetic optional phone/standard-device endpoints, pause cancellation and persisted preference. Physical phone/controller/XR/legacy pulse remain unqualified.'};
 }
 if(args.includes('--gamepad'))await pad(1);
 const braked=record('braked',await page.evaluate(pad=>__rust.step(180,pad?{}:{brake:true}),args.includes('--gamepad')));assert(Math.hypot(braked.game.car.vx,braked.game.car.vy)<.5);
 const carSave=args.includes('--source-saves')?await saveOccupied(page):null;
 if(args.includes('--gamepad'))await pad(1<<2);else assert(await page.evaluate(()=>__rust.interact()));let exited=record('exited',await page.evaluate(()=>__rust.step(180)));assert(!exited.game.driving&&!exited.game.boarding.play);
 if(args.includes('--gamepad')){await pad();result.controller_scope='Synthetic standard device readings through actual browser polling and shared native/Rust input: X entry/hold/exit, RT driving, A handbrake. Hardware, haptics, touch and XR remain unqualified.';result.controller_hardware_qualified=false;}
 if(args.includes('--audio')){
  const baseline=await page.evaluate(()=>({game:__rust.status().game,audio:__rust.audioStatus()}));await page.keyboard.press('m');
  const muted=await page.evaluate(()=>({game:__rust.status().game,audio:__rust.audioStatus()}));assert(!muted.audio.on&&muted.audio.voices===0);assert.deepEqual(muted.game,baseline.game);assert.equal(await page.locator('#sound').getAttribute('aria-pressed'),'false');
  await page.keyboard.press('m');assert((await page.evaluate(()=>__rust.audioStatus())).on);result.audio_mute_controls=true;result.audio_scope='Trusted-gesture activation, actual shared door recording/recipes, pause/mute and bounded voice retirement; engine/gait/world sounds remain required.';
 }
 if(args.includes('--owned-van')){const returned=await observeVanReturn(page,out,record);result.saved_van={...result.saved_van,...returned.receipt};exited=returned.exited;}
 if(ordinary){const returned=await observeRoadReturn(page,out,record,ordinary);result.saved_ordinary={...result.saved_ordinary,...returned.receipt};exited=returned.exited;}
 if(carSave){result.source_saves=await observeSourceSaves(page,carSave,braked,exited);result.source_saves_connected=true;}
 // The Source save observer deliberately finishes on foot in a fresh scene.
 // Reload the actual occupied slot capture so road recovery qualifies a real
 // current body/model, not merely an installed empty family after that reset.
 if((ordinary||args.includes('--owned-van'))&&args.includes('--recovery')&&carSave){await page.evaluate(raw=>__rust.importSource(raw),carSave);record('saved-road-restored-before-recovery',await page.evaluate(()=>__rust.step(1)));}
 for(const view of ['eye','third','overhead']){await page.evaluate(v=>{__rust.view(v);__rust.step(1);},view);await page.screenshot({path:join(out,view+'.png')});}
 if((ordinary||args.includes('--owned-van'))&&args.includes('--recovery')){
  const live=await page.evaluate(()=>{__rust.view('third');return __rust.step(1);});
  assert(live.streaming.physics.owned?.live&&live.streaming.physics.r2.owned_four_wheel,'road recovery requires actual current owner/body');
  if(['bus','minibus'].includes(ordinary))assert(live.source_materials.bus?.actors===1&&live.source_materials.bus.instances>0,'actual bus recovery picture missing');
  if(['sedan','coupe'].includes(ordinary))assert(live.source_materials.formed[ordinary].ready&&live.source_materials.formed[ordinary].instances>0,'formed recovery must begin with the actual current picture');
 }
 if(args.includes('--gamepad')){
  await page.evaluate(()=>window.dispatchEvent(new Event('blur')));await pad(1<<2);
  await page.evaluate(()=>__rust.step(1));await page.evaluate(()=>__rust.pause(false));
  const held=await page.evaluate(()=>__rust.step(2));assert(!held.game.driving&&!held.game.boarding.play,'background-held controller X fired on resume');
  await pad();await page.evaluate(()=>__rust.step(1));await page.evaluate(()=>__rust.pause(true));result.controller_focus_latch=true;
 }
 const before=await page.evaluate(()=>{__rust.pause(true);return __rust.status();});const after=record('paused-held',await page.evaluate(()=>__rust.step(120,{throttle:1})));assert.deepEqual(after.game,before.game);
 assert.deepEqual(after.progress,before.progress,'pause changed Source clock/wallet/health');
 if(args.includes('--rapier'))assert.deepEqual(after.streaming.physics,before.streaming.physics,'pause advanced/replaced the CPU Scene');
 if(args.includes('--recovery')){
  const savedBefore=await page.evaluate(()=>__rust.exportSource(1700000000007));
  await page.evaluate(()=>__rust.destroyDevice());
  await page.waitForFunction(backend=>{const g=__rust.status().graphics;return backend==='webgpu'?g.callback_observed:g.destroyed_by_host&&g.lost;},backend,{timeout:10000});
  result.loss_observation=(await page.evaluate(()=>__rust.status())).graphics;
  await page.evaluate(async()=>await __rust.recoverGraphics());
  const recreated=record('paused-device-recreated',await page.evaluate(()=>__rust.step(1)));
  assert(recreated.graphics.ready&&!recreated.graphics.lost);assert.equal(recreated.graphics.generation,before.graphics.generation+1);
  assert.deepEqual(recreated.game,before.game);assert.deepEqual(recreated.progress,before.progress);
  if(args.includes('--rapier'))assert.deepEqual(recreated.streaming.physics,before.streaming.physics,'GPU recovery changed the actual CPU Scene/epoch/body');
  if(ordinary||args.includes('--owned-van')){assert(recreated.saved_road_gpu_ready,'same current road GPU bank absent after recovery');assert.equal(recreated.source_materials.road_transport,before.source_materials.road_transport);assert.equal(recreated.source_materials.road_pose_texture_bytes,before.source_materials.road_pose_texture_bytes);}
  if(['bus','minibus'].includes(ordinary))assert(recreated.source_materials.bus?.actors===1&&recreated.source_materials.bus.instances>0&&recreated.source_materials.bus.resident_caption_sets===0,'actual same empty bus picture absent after recovery');
  if(['sedan','coupe'].includes(ordinary))assert(recreated.source_materials.formed[ordinary].ready&&recreated.source_materials.formed[ordinary].instances>0,'same actual formed picture absent after recovery');
  assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000007)),savedBefore,'GPU recovery changed authoritative Source capture');
  await page.screenshot({path:join(out,'paused-recovered.png')});result.device_destroy_recovery=true;
 }
 if(args.includes('--context-loss')){
  const held=await page.evaluate(()=>({state:__rust.status(),save:__rust.exportSource(1700000000009),context:__rust.contextStatus()}));
  await page.evaluate(()=>{
   const gl=document.querySelector('#game').getContext('webgl2'),ext=gl?.getExtension('WEBGL_lose_context');if(!ext)throw Error('Actual canvas context-loss extension unavailable');
   globalThis.__contextProbe={ext,prevented:false};document.querySelector('#game').addEventListener('webglcontextlost',event=>{__contextProbe.prevented=event.defaultPrevented;},{once:true});ext.loseContext();
  });
  await page.waitForFunction(()=>__rust.contextStatus().lost,null,{timeout:10000});
  assert(await page.evaluate(()=>__contextProbe.prevented),'context loss did not opt into browser restoration');
  assert(await page.evaluate(()=>{try{__rust.step(1,{throttle:1});return false;}catch{return true;}}),'lost context allowed movement');
  assert.deepEqual((await page.evaluate(()=>__rust.status())).game,held.state.game);
  assert.equal((await page.evaluate(()=>__rust.audioStatus())).voices,0);
  await page.evaluate(()=>__contextProbe.ext.restoreContext());
  await page.waitForFunction(generation=>{const c=__rust.contextStatus();return !c.lost&&!c.recovering&&__rust.status().graphics.generation===generation+1;},held.state.graphics.generation,{timeout:20000});
  const restored=record('actual-context-restored',await page.evaluate(()=>__rust.step(1)));
  assert(restored.graphics.ready);assert.deepEqual(restored.game,held.state.game);assert.deepEqual(restored.progress,held.state.progress);
  assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000009)),held.save,'actual context recovery changed Source capture');
  const context=await page.evaluate(()=>__rust.contextStatus());assert.equal(context.losses,held.context.losses+1);assert.equal(context.restores,held.context.restores+1);result.actual_context_recovery=context;
  await page.screenshot({path:join(out,'actual-context-recovered.png')});
 }
 await page.setViewportSize({width:760,height:600});await page.waitForFunction(()=>!__rust.contextStatus().resizing&&!__rust.contextStatus().recovering,null,{timeout:15000});await page.waitForTimeout(100);const resized=await page.evaluate(()=>__rust.status());assert.equal(resized.width,760);assert.equal(resized.height,600);
 if(args.includes('--touch'))result.touch=await observeTouch(page,out,record);
 if(args.includes('--zoom'))result.zoom=await observeZoom(page,out,record);
 if(args.includes('--settings'))result.settings=await observeSettings(page,out,record);
 if(args.includes('--xr'))result.xr=await observeXR(page,out,record);
 for(const [p,receipt]of Object.entries(result.inputs))assert.equal(hash(readFileSync(join(root,p))),receipt.sha256,'host input changed: '+p);
 // TileSources::fetch and passages::fetch explicitly use read_optional. Missing
 // passage overlays keep coarse collision blocked; they do not supply fake cuts.
 // Authenticate only those exact local absences. Every required/other HTTP error
 // and every shader/runtime console error still fails this bounded route.
 for(const request of result.failed_requests){
  const url=new URL(request.url),optional=args.includes('--source-world')&&url.origin===new URL(owned).origin&&/^\/data\/ujezd_now\/(?:landmarks\.json|tiles\/\d+_\d+\.passages\.json\.gz)$/.test(url.pathname);
  assert(request.status===404&&optional&&!existsSync(join(assets,url.pathname.slice(1))),JSON.stringify(request));
  result.optional_asset_misses.push({...request,scope:url.pathname.endsWith('landmarks.json')?'no authored replacement catalogue':'coarse blocked; passage overlay unavailable'});
 }
 assert(result.console_404_count<=result.optional_asset_misses.length,'unattributed HTTP404 console error');
 assert(!result.errors.length,result.errors.join('\n'));result.passed=true;result.server_log=log;
}catch(error){result.error=error.stack;}
finally{await browser?.close();if(server){server.kill();await sleep(100);}slot?.out();writeFileSync(join(out,'result.json'),JSON.stringify(result,null,2));}
console.log(JSON.stringify({passed:result.passed,backend,out,error:result.error,adapter:result.adapter}));if(!result.passed)process.exitCode=1;
