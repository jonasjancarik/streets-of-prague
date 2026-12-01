// Real native traffic integration; no full density, collision transfer, source
// global RNG, audio, visual-quality or performance qualification is implied.
// Build current release first; --facade-cache=PATH must name the directed cache.
// --noon seeds only clock through an isolated native manual save/resume.
// --seconds=10..60 controls ordinary idle simulation (default30), not wall time.
// --signals-check requires the actual map table and an exercised logical provider;
// it does not claim an observed red stop or rendered signal heads.
import {spawn} from 'node:child_process';
import {mkdirSync, readFileSync, writeFileSync, existsSync, statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {resolve, join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {seedNoonSave,assertNoonResume} from './rust-smoke-noon.mjs';
import {encounter} from './rust-smoke-impact.mjs';
import {checkMenu} from './rust-smoke-menu.mjs';
import {perch} from './rust-smoke-person.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {checkCycles,validateCycles,cyclePoses,allVehicles,cycleOwnership} from './rust-smoke-cycles.mjs';

const root = resolve(import.meta.dirname, '..');
const option = name => process.argv.slice(2).find(v => v.startsWith(`--${name}=`))?.slice(name.length + 3);
const noon=process.argv.includes('--noon');
const audio=process.argv.includes('--audio');
const cycles=process.argv.includes('--cycles');
const fast=process.argv.includes('--fast')||(cycles&&!process.argv.includes('--realtime'));
assert(!(cycles&&audio),'cycle correctness is silent; exercise source audio separately');
assert(!(fast&&audio),'fast correctness is silent; run audio timing separately');
const impact=process.argv.includes('--impact');
const honk=process.argv.includes('--honk');
const lane=honk||process.argv.includes('--lane-check');
const displays=process.argv.includes('--display-check');
const atlas=process.argv.includes('--atlas-check');
const signalsCheck=process.argv.includes('--signals-check');
const menu=process.argv.includes('--menu-check');
const near=option('near-traffic-cache');
const nearCache=near?resolve(root,near):null;
if(nearCache)assert(statSync(nearCache).isFile(),'near traffic cache must be an existing file');
const crowd=cycles||process.argv.includes('--crowd');
const person=process.argv.includes('--person-check');
assert(!(cycles&&(person||impact||honk||lane||menu)),'cycle encounter is a separate ordinary-controls scenario');
assert(!person||crowd,'--person-check requires --crowd and the actual person pass');
assert(!(person&&(impact||honk||menu)),'parked-person route is a separate scenario');
assert(!(menu&&impact),'menu foot/car loop and impact/process resume are separate scenarios');
assert(!honk||audio,'--honk requires --audio for the actual producer/output');
assert(!(lane&&(impact||menu)),'lane waiting and impact/menu routes are separate scenarios');
const seconds=Number(option('seconds')??30);
assert(Number.isInteger(seconds)&&seconds>=10&&seconds<=60,'--seconds must be an integer from10 to60');
assert(option('facade-cache'), 'pass --facade-cache=PATH for the existing directed local cache');
const facadeCache = resolve(root, option('facade-cache'));
assert(statSync(facadeCache).isDirectory(), 'facade cache must be an existing directory');
const binary = resolve(root, option('binary') ?? `rust/target/release/sop-native${process.platform === 'win32' ? '.exe' : ''}`);
const binaryHash = createHash('sha256').update(readFileSync(binary)).digest('hex');
const signalsHash=signalsCheck?[...createHash('sha256').update(readFileSync(join(root,'public/data/ujezd_now/signals.json'))).digest()]:null;
const out = join(root, 'docs/evidence/rust-traffic-smoke', `${Date.now()}-${process.pid}`);
assert(!existsSync(out)); mkdirSync(out, {recursive: true});
const profile = join(out, 'profile'), sleep = ms => new Promise(r => setTimeout(r, ms));
const trace = [], captures = [], positions = new Map(), moved = new Set();
const classes = ['hatch', 'sedan', 'suv', 'van', 'coupe', 'estate', 'taxi', 'pickup'];
let child, done, port, hardTimer, confirmed = false, exited = false, log = '', last;
let logName=noon?'native-initial.log':'native.log',noonSeed=null,runNumber=-1;
let approaches = 0, stoppedNearPlayer = 0, nearest = Infinity;
let impactReceipt=null;
let personReceipt=null;
let cycleReceipt=null;
let honkCaptured=false;
let nearCaptured=false;
const slot = await checkIn('bench', 'Exclusive native moving/drawn traffic correctness (no timing)'); await slot.take();
async function within(promise, ms, label) {
  let timer;
  try { return await Promise.race([promise, new Promise((_, reject) => { timer = setTimeout(() => reject(Error(label)), ms); })]); }
  finally { clearTimeout(timer); }
}
const key = p => `${p.id.slot}:${p.id.generation}`;
const transforms = s => (cycles?allVehicles(s):[...s.traffic.poses,...(s.motion?.poses??[])]).map(p => ({...p}));
const crowdCpu = s => s.crowd ? {state:s.crowd.state,visual:s.crowd.visual,sequence:s.crowd.sequence,
  contacts:s.crowd.person_contacts,crashes:s.crowd.person_crashes,shake:s.crowd.camera_shake} : null;
async function call(command) {
  assert(confirmed && !exited, 'only the confirmed owned native child may receive commands');
  last = await send(command, port); return last;
}
function valid(s, population = false) {
  assert.equal(s.handling, 'physical'); assert(s.ground_ready && Number.isFinite(s.ground) && !s.blocked, 'invalid player ground');
  assert.equal(s.follow_camera.error, null); assert(!s.camera_blocked);
  assert.equal(s.presentation_error,null,'foreground presentation lost ready source support');
  if(!impact&&!cycles)assert.equal(s.game.collisions, 0, 'unexpected foreground collision');
  if(s.motion)assert.equal(s.motion.fault,null,'native loose/contact fault');
  assert(s.traffic?.requested, 'build must expose requested live traffic status');
  if (s.traffic.state) {
    assert.equal(s.traffic.state.fault, null, 'native traffic fault');
    assert.equal(s.traffic.state.active, s.traffic.poses.length+(cycles?(s.traffic.cycle_poses?.length??0):0));
    const ids = transforms(s).map(key); assert.equal(new Set(ids).size, ids.length, 'duplicate city lifetime');
    assert(s.traffic.available_ids >= 0 && s.traffic.available_ids + ids.length <= 1024);
    for (const p of [...s.traffic.poses,...(cycles?s.traffic.cycle_poses??[]:[])]) {
      if(!cycles||p.class)assert(classes.includes(p.class), `unready traffic class ${p.class}`);
      assert(Number.isInteger(p.id.slot) && p.id.slot >= 0 && p.id.slot < 1024 && p.id.generation > 0);
      assert([p.x,p.y,p.h,p.height,p.vx,p.vy,...p.paint].every(Number.isFinite), 'nonfinite current traffic pose');
      assert(p.paint.slice(0,3).every(v => v >= 0 && v <= 1) && p.paint[3] === 1);
      const k = key(p), before = positions.get(k);
      if (before && Math.hypot(p.x-before[0], p.y-before[1]) > 1) moved.add(k);
      if (!before) positions.set(k, [p.x,p.y]);
      const distance = Math.hypot(p.x-s.game.walker.x, p.y-s.game.walker.y), speed = Math.hypot(p.vx,p.vy);
      nearest = Math.min(nearest, distance);
      if (distance < 15 && speed > .5) approaches++;
      if (distance < 12 && speed < .3) stoppedNearPlayer++;
    }
    const r = s.traffic.render;
    assert(r, 'prepared traffic renderer missing');
    // Status describes the previous actual draw; newly stepped CPU poses may
    // not be packed until Redraw. Exact pose agreement belongs to shot().
    assert(Number.isInteger(r.candidates)&&r.candidates>=0&&r.candidates<=1024);
    assert(Number.isInteger(r.visible)&&r.visible>=0&&Number.isInteger(r.culled)&&r.culled>=0);
    assert.equal(r.visible+r.culled, r.candidates);
    assert.equal(r.class_counts.length, 8); assert.equal(r.class_counts.reduce((a,b) => a+b, 0), r.visible);
    assert(r.class_counts.every(n=>Number.isInteger(n)&&n>=0&&n<=1024));
    if (population) assert(ids.length > 0, `no admitted traffic; pending=${JSON.stringify(s.traffic.state.pending)}`);
  } else if (population) assert.fail('traffic coordinator did not initialize');
  if(signalsCheck&&(population||s.traffic.state?.active>0)){
    const source=s.traffic_signals,provider=s.traffic.state.signals;
    assert(source?.requested&&source.ready&&!source.pending&&source.error===null,'actual signal source unavailable');
    assert(provider?.requested&&provider.ready,'native traffic did not install its required signal provider');
    assert.deepEqual(source.source_hash,signalsHash,'signal source differs from the actual map input');
    assert.deepEqual(provider.source_hash,signalsHash,'traffic provider substituted another signal table');
    assert.deepEqual(provider.counts,source.counts);
    assert(source.cpu_bytes>0&&provider.source_cpu_bytes>0&&provider.adapter_bytes>0);
  }
  if(displays&&s.graphics?.ready&&!s.graphics.initializing){
    assert(s.display_material?.ready&&s.display_material.chunks>0,'prepared native display material missing');
    assert(s.display_material.cpu_bytes>0&&s.display_material.gpu_bytes>0,'display material ownership is unaccounted');
  }
  if(atlas&&s.graphics?.ready&&!s.graphics.initializing){
    assert(s.window_material?.ready&&s.window_material.chunks>0,'prepared atlas windows/joinery material missing');
    assert(s.window_material.cpu_bytes>0&&s.window_material.gpu_bytes>0,'atlas ownership is unaccounted');
  }
  if(near&&s.graphics?.ready&&!s.graphics.initializing){
    const n=s.near_traffic;
    assert(n?.ready,`near traffic not ready: ${JSON.stringify(n)}`);
    assert.equal(n.cache_error,null);assert.equal(n.gpu_error,null);
    assert(n.prepared_cpu_bytes>0&&n.gpu_buffer_bytes>0,'unaccounted near traffic owner');
    assert(n.drivers?.ready,`actual traffic driver bank not ready: ${JSON.stringify(n.drivers)}`);
    assert.equal(n.drivers.cache_error,null);assert.equal(n.drivers.gpu_error,null);
    if(n.render){
      assert.equal(n.render.near+n.render.far,n.render.candidates);
      assert.equal(n.render.far,s.traffic.render.candidates);
      assert.equal(n.render.class_counts.reduce((a,b)=>a+b,0),n.render.near);
    }
  }
  if(crowd&&s.crowd?.state){
    assert.equal(s.crowd.state.fault,null,'actual native civilian controller fault');
    assert(s.crowd.state.active<=(cycles?8:1),'actual civilian/ejection capacity exceeded');
    const ids=[...transforms(s),...s.crowd.state.poses].map(key);
    assert.equal(new Set(ids).size,ids.length,'civilian and car lifetimes alias');
  }
  if(cycles&&s.cycles?.contacts)validateCycles(s);
  return s;
}
function mark(label, s = last) {
  assert(trace.length < (cycles?96:48), 'bounded traffic trace exhausted');
  trace.push({label, process_run:runNumber, frame:s.frames, game:{elapsed:s.game.elapsed,walker:[s.game.walker.x,s.game.walker.y],paused:s.game.paused,driving:s.game.driving,car:{x:s.game.car.x,y:s.game.car.y,h:s.game.car.h,damage:s.game.car.damage}},
    progress:s.progress,vehicle_damage:s.vehicle_damage,traffic:s.traffic,traffic_signals:s.traffic_signals,near_traffic:s.near_traffic,motion:s.motion,crowd:s.crowd,cycles:s.cycles,traffic_audio:s.traffic_audio,contact_audio:s.contact_audio,audio_context:s.audio_context,graphics:s.graphics});
}
async function ready(label, afterGeneration = -1) {
  const until = Date.now()+90000;
  while (Date.now()<until) {
    assert(!exited, log); const s = await call({op:'status'});
    if (s.ready && s.graphics.ready && !s.graphics.initializing && s.graphics.generation > afterGeneration
      && !s.restoring && s.ground_ready && !s.streaming.pending_jobs && s.streaming.coarse_ready === s.streaming.wanted
      && s.navigation?.pending_tiles === 0 && s.navigation.ready_tiles > 0 && !s.save.busy) {
      valid(s); mark(label,s); return s;
    }
    await sleep(50);
  }
  throw Error(`native traffic readiness timeout: ${label}`);
}
const fixed=fixedStepper({call,validate:valid,fast});
const step=fixed.step;
async function shot(name, view, yaw = 0, pitch = 0) {
  await call({op:'view',view}); await call({op:'orbit',yaw,pitch});
  // Source camera settles through ordinary frames; actors remain genuine.
  await step({},30);
  await call({op:'capture',path:join(out,`${name}.png`)});
  const metadata = JSON.parse(readFileSync(join(out,`${name}.json`)));
  if(crowd&&last.crowd?.state?.active){
    assert(metadata.crowd.state.active>=1&&metadata.crowd.state.active<=(cycles?8:1));
    if(!cycles)assert.equal(metadata.crowd.render.visible,1,'real civilian packet not submitted beside foreground');
    assert.equal(metadata.crowd.visual.actor.appearance.choice,9,'civilian substituted foreground model');
    assert.equal(metadata.crowd.visual.model,'male-adult-07');
    assert(metadata.crowd.gpu_texture_bytes>0&&metadata.crowd.gpu_buffer_bytes>0);
  }
  assert(metadata.traffic && metadata.traffic.render, 'capture must include actual traffic render metadata');
  const r = metadata.traffic.render;
  const poses=[...metadata.traffic.poses,...(metadata.motion?.poses??[])];
  assert.equal(r.candidates+(near?metadata.near_traffic.render.near:0),poses.length); assert.equal(r.visible+r.culled,r.candidates);
  assert.equal(r.class_counts.reduce((a,b)=>a+b,0),r.visible);
  for(const [i,cls]of classes.entries())assert(r.class_counts[i]<=poses.filter(p=>p.class===cls).length);
  assert.equal(metadata.capture_draw.city_car_instances,r.visible,'capture did not draw its retained visible instances');
  assert.equal(metadata.capture_draw.city_car_draws,r.class_counts.filter(n=>n>0).length);
  if(near){
    const n=metadata.near_traffic.render;
    assert.equal(n.candidates,poses.length);assert.equal(n.far,r.candidates);
    assert.equal(metadata.capture_draw.near_city_car_instances,n.near);
    const drivers=metadata.near_traffic.drivers.render;
    assert.equal(drivers.candidates,n.near?metadata.traffic.poses.length:0,'driver roles differ from the current near publication');
    assert.equal(drivers.donor_counts.reduce((a,b)=>a+b,0),drivers.visible);
    assert.equal(drivers.donor_counts[2],0,'ordinary traffic acquired an invented officer');
    assert.equal(metadata.capture_draw.near_city_driver_instances,drivers.visible);
    assert(drivers.visible<=n.near);
    if(view==='overhead')assert.equal(n.near,0,'near pages leaked into overhead');
  }
  assert(metadata.traffic_bodies_cpu_bytes > 0, 'ordinary body CPU owner absent');
  if(displays){
    assert(metadata.display_material.ready);
    assert.equal(metadata.capture_draw.world_display_fallback_draws,0,'display panes unexpectedly used flat fallback');
    if(view==='overhead')assert.equal(metadata.capture_draw.world_display_draws,0,'fine display panes leaked into overhead');
  }
  if(atlas){
    assert(metadata.window_material.ready);
    assert.equal(metadata.capture_draw.world_atlas_fallback_draws,0,'atlas windows/joinery unexpectedly used flat fallback');
    if(view==='overhead')assert.equal(metadata.capture_draw.world_atlas_draws,0,'fine atlas windows leaked into overhead');
  }
  if(cycles){
    const c=metadata.cycles;assert(c?.requested&&c.assets_ready&&c.ready,'real cycle assets/renderer not ready');
    assert.equal(c.contacts.fault,null);assert(c.render,'actual retained cycle render stats absent');
    assert.equal(c.render.frames,c.render.key_counts.reduce((a,b)=>a+b,0));
    assert.equal(metadata.capture_draw.city_cycle_instances,c.render.frames);
    assert.equal(metadata.capture_draw.cycle_crank_instances,c.render.crank_parts);
    assert.equal(metadata.capture_draw.ground_bag_instances,c.ground_bags.visible);
    assert.equal(metadata.capture_draw.simple_person_instances,c.simple_people.visible);
    assert(c.render.frames<=cyclePoses(metadata).length);
  }
  captures.push({name, view, yaw, pitch, render:r, near_traffic:metadata.near_traffic, crowd:metadata.crowd, cycles:metadata.cycles, draw:metadata.capture_draw, body_cpu_bytes:metadata.traffic_bodies_cpu_bytes});
  return metadata;
}
async function launch(extra=[]) {
  assert(!child||exited,'old owned child must retire before noon resume');
  assert.equal(createHash('sha256').update(readFileSync(binary)).digest('hex'),binaryHash,'executable changed before launch');
  confirmed=false;exited=false;log='';clearTimeout(hardTimer);
  runNumber++;
  const reservation = createServer();
  await new Promise((r,j)=>{reservation.once('error',j);reservation.listen(0,'127.0.0.1',r);});
  port = reservation.address().port; await new Promise((r,j)=>reservation.close(e=>e?j(e):r()));
  const args = ['--stream','--source-atmosphere','--traffic',...(crowd?['--crowd']:[]),...(cycles?['--cycles']:[]),...(near?['--near-traffic-cache',nearCache]:[]),'--scripted',...(!audio?['--mute']:[]),...(fast?['--test-render-hz','5']:[]),'--diagnostics','basic',
    '--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--facade-cache',facadeCache,
    '--save-dir',profile,'--test-port',String(port),'--width','960','--height','640',...extra];
  child = spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
  // Close follows exit AND pipe drainage: no old child can append to the next log.
  let launchError;
  done = new Promise(r=>{child.on('error',error=>{exited=true;launchError=String(error);});child.on('exit',()=>{exited=true;});child.on('close',(code,signal)=>r(launchError?{error:launchError}:{code,signal}));});
  child.stdout.on('data',b=>log+=b); child.stderr.on('data',b=>log+=b); hardTimer=setTimeout(()=>child.kill(),300000);
  const listenUntil=Date.now()+20000;
  while(Date.now()<listenUntil){assert(!exited,log);const plain=log.replace(/\x1b\[[0-9;]*m/g,'');if(plain.split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){confirmed=true;break;}await sleep(30);}
  assert(confirmed,'owned child did not confirm its dynamic API port');
  return ready(extra.length?'noon-resume-ready':'cold-ready');
}
async function stopOwned() {
  await call({op:'shutdown'});const result=await within(done,20000,'native traffic final save/exit timed out');assert.equal(result.code,0,log);
  assert(!/panicked|uncaptured GPU error/i.test(log),log);clearTimeout(hardTimer);writeFileSync(join(out,logName),log);
}
try {
  let s=await launch();
  if(noon){
    noonSeed=await seedNoonSave({out,profile,call,stop:stopOwned});
    // City lifetimes are process-local and are not part of SaveData. Never
    // compare a fresh process's reused ID bits with the retired seed cohort.
    positions.clear();moved.clear();approaches=0;stoppedNearPlayer=0;nearest=Infinity;
    logName='native.log';s=await launch(['--resume','hand:1']);assertNoonResume(s,noonSeed);
  }
  if(audio){
    s=await call({op:'audio_start'});
    assert(s.audio.device&&s.audio_context.present&&s.audio_context.running,`actual audio output unavailable: ${s.audio_context.error}`);
  }
  for(let i=0;i<600;i++){s=await step();if(s.traffic.state?.active>0&&!s.traffic.waiting_graph)break;if(i%30===0)await sleep(25);}
  valid(s,true); mark('admitted',s);
  let firstCivilian=null;
  if(crowd){
    for(let i=0;i<360&&!s.crowd?.state?.active;i++){s=await step();if(i%30===0)await sleep(30);}
    assert.equal(s.crowd?.state?.active,1,`first civilian did not admit: ${JSON.stringify(s.crowd)}`);
    firstCivilian=structuredClone(s.crowd.state.poses[0]);
    mark('civilian-admitted',s);
    for(const view of ['third','eye','overhead'])await shot(`civilian-initial-${view}`,view);
    // Look at the actual walker using ordinary orbit, without relocating either
    // actor. Draw submission alone does not establish street-level appearance.
    for(const view of ['third','eye']){
      s=await call({op:'status'});const p=s.crowd.state.poses[0],w=s.game.walker;
      const yaw=Math.atan2(p.y-w.y,p.x-w.x)-w.h;
      await shot(`civilian-facing-${view}`,view,yaw);
    }
    await call({op:'view',view:'third'});
    s=await call({op:'status'});
    await call({op:'orbit',yaw:Math.PI/2-s.game.walker.h,pitch:0});s=await step();
  }
  if(person){const result=await perch({call,step,mark,shot});s=result.state;personReceipt=result.receipt;}
  if(cycles){const result=await checkCycles({call,step,mark,shot,onReceipt:receipt=>{cycleReceipt=receipt;}});s=result.state;cycleReceipt=result.receipt;}
  // Small real player approach; never place, reset or teleport a traffic actor.
  if(!cycles){
    s=await step({throttle:1},45);
    assert(s.game.distance_walked>1,'ordinary near-player walking did not occur'); mark('player-approach',s);
  }
  if(lane){
    for(let i=0;i<150&&s.game.walker.x> -1.05;i++)s=await step({steer:1,strafe:true});
    for(let i=0;i<30;i++)s=await step();
    assert(s.game.walker.x> -2&&s.game.walker.x< -.7,'ordinary strafe missed the actual traffic lane');
    for(let i=0;i<480&&s.game.walker.y< -160;i++)s=await step({throttle:1});
    for(let i=0;i<30;i++)s=await step();
    assert(s.game.walker.y>= -160&&s.game.walker.y< -158,'ordinary north walk missed the lane waiting point');
    mark('standing-in-lane',s);
  }
  if(impact){const result=await encounter({call,step,mark});s=result.state;impactReceipt=result.receipt;}
  const loopAt=performance.now(),loopElapsed=s.game.elapsed;
  for(let i=0;i<seconds*60;){
    const n=fast?Math.min(120,seconds*60-i):1;
    s=await step({},n);i+=n;if(i%120===0)mark(`traffic-${i/60}s`,s);
    if(near&&!nearCaptured&&s.traffic.poses.some(p=>Math.hypot(p.x-s.camera.eye[0],p.y+s.camera.eye[2])<20)){
      nearCaptured=true;
      for(const view of ['third','eye']){
        s=await call({op:'status'});const w=s.game.walker;
        const p=[...s.traffic.poses].sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y))[0];
        await shot(`near-encounter-${view}`,view,Math.atan2(p.y-w.y,p.x-w.x)-w.h);
      }
      await call({op:'view',view:'third'});s=await call({op:'status'});
      await call({op:'orbit',yaw:Math.PI/2-s.game.walker.h,pitch:0});s=await step();
    }
    if(honk&&!honkCaptured&&s.traffic_audio.honks.total.observed>0){
      honkCaptured=true;mark('actual-controller-honk',s);
      await shot('honking-third','third');await shot('honking-eye','eye');
      await call({op:'view',view:'third'});s=await step();
    }
    if(i%600===0)console.log(`traffic ${i/60}/${seconds} simulation seconds: ${s.traffic.state.active} admitted, ${s.traffic.state.held_count??0} ground held, nearest ${nearest.toFixed(1)}m`);
  }
  const testThroughput={simulation_seconds:s.game.elapsed-loopElapsed,wall_seconds:(performance.now()-loopAt)/1000};
  testThroughput.simulation_to_wall_ratio=testThroughput.simulation_seconds/testThroughput.wall_seconds;
  assert(moved.size>0,`no city ID changed its current map transform over ${seconds} simulation seconds`);
  valid(s,true);
  if(crowd){
    const p=s.crowd.state.poses.find(p=>key(p)===key(firstCivilian));assert(p,'original ambient civilian lifetime disappeared');assert.equal(key(p),key(firstCivilian),'first civilian lifetime was replaced');
    assert(Math.hypot(p.x-firstCivilian.x,p.y-firstCivilian.y)>1,'real civilian did not walk');
    if(!cycles)assert(s.crowd.visual.actor.speed>.05,'independent civilian skeletal controller did not advance');
    mark('civilian-walked',s);
  }
  if(audio){
    assert(s.traffic_audio.submitted>0&&s.traffic_audio.max_heard>0,'actual nearby traffic was not submitted to passing output');
    assert.equal(s.traffic_audio.invalid,0,'invalid actual passing source/listener');
    assert(s.audio_context.clock_frames>0,'shared output clock did not run');
    if(honk){assert(s.traffic_audio.honks.total.observed>0&&s.traffic_audio.honks.total.queued>0,'natural controller wait emitted no actual horn to output');}
    mark('passing-output',s);
    s=await call({op:'audio_volume',bus:'traffic',value:0});await step();
    assert.equal(last.audio_preferences.volumes[2],0);
    s=await call({op:'audio_volume',bus:'traffic',value:1});await step();
    s=await call({op:'audio',on:false});await step();
    assert(!last.audio_on&&last.audio_context.running,'mute should retain the running source context');
    s=await call({op:'audio',on:true});await step();
    assert(last.audio_on&&last.audio_context.running);
    mark('passing-gain-mute-restored',last);
    s=await call({op:'audio_settings',action:'toggle'});
    assert(s.audio_settings.open&&s.game.paused&&!s.audio_context.running);
    for(let i=0;i<5;i++)await call({op:'audio_settings',action:'down'});
    s=await call({op:'audio_settings',action:'left'});
    assert(Math.abs(s.audio_preferences.volumes[2]-.95)<1e-12);
    assert.equal(s.audio_preferences.last.persistence,'Stored');
    await shot('traffic-audio-settings','third');
    s=await call({op:'audio_settings',action:'right'});
    assert.equal(s.audio_preferences.volumes[2],1);
    s=await call({op:'audio_settings',action:'close'});
    assert(!s.audio_settings.open&&!s.game.paused&&s.audio_context.running);
    mark('passing-settings-restored',s);
  }
  for(const view of ['third','eye','overhead'])await shot(`traffic-${view}`,view);
  for(const [i,yaw]of [Math.PI/2,Math.PI,-Math.PI/2].entries()){
    if(captures.some(c=>c.draw.city_car_instances>0||c.draw.near_city_car_instances>0))break;
    await shot(`traffic-orbit-${i}`,'third',yaw);
  }
  assert(captures.some(c=>c.draw.city_car_instances>0||c.draw.near_city_car_instances>0),'no actual city instance was drawn from any inspected view');
  if(near)assert(captures.some(c=>c.draw.near_city_car_instances>0),'no actual near traffic was submitted in any inspected view');
  if(near)assert(captures.some(c=>c.draw.near_city_driver_instances>0),'no actual occupied near traffic driver was submitted');
  if(displays)assert(captures.some(c=>c.draw.world_display_draws>0),'no actual display pane draw was submitted');
  if(atlas)assert(captures.some(c=>c.draw.world_atlas_draws>0),'no actual atlas window/joinery draw was submitted');

  s=await call({op:'pause',value:true});
  const cycleBeforePause=cycles?cycleOwnership(s):null;
  const frozen={poses:transforms(s),state:s.traffic.state,progress:s.progress,crowd:crowdCpu(s)};
  s=await step({throttle:1},30);
  assert.deepEqual({poses:transforms(s),state:s.traffic.state,progress:s.progress,crowd:crowdCpu(s)},frozen,'paused step advanced traffic/progress/civilian');
  if(audio){assert(!s.audio_context.running);assert.equal(s.traffic_audio.last.passing,'Held');}
  if(cycles)assert.deepEqual(cycleOwnership(s),cycleBeforePause,'paused cycle/Down/bag owners advanced');
  mark('paused-frozen',s);
  const generation=s.graphics.generation, stable={poses:transforms(s),state:s.traffic.state,available_ids:s.traffic.available_ids,crowd:crowdCpu(s)};
  const bodyBefore=captures[0].body_cpu_bytes;
  const request=await call({op:'gpu_destroy'});assert(request.destroy_requested);assert.equal(request.generation,generation);
  s=await ready('device-recovered',generation); assert.equal(s.graphics.generation,generation+1);
  assert.deepEqual({poses:transforms(s),state:s.traffic.state,available_ids:s.traffic.available_ids,crowd:crowdCpu(s)},stable,'device recreation changed actual city lifetimes/core state');
  if(cycles)assert.deepEqual(cycleOwnership(s),cycleBeforePause,'device recovery changed actual cycle/person/bag ownership');
  const meta=await shot('traffic-recovered','third');assert.equal(meta.traffic_bodies_cpu_bytes,bodyBefore,'device loss replaced/dropped retained body CPU owner');
  s=await call({op:'pause',value:false});s=await step({},30);valid(s,true);mark('resumed',s);
  const menuReceipts=menu?await checkMenu({call,step,shot,mark,profile,audio}):null;
  let damagedSave=null;
  if(impact){
    const damage=d=>({damage:d.damage,broken:d.broken??0,ram:!!d.ram,blows:(d.blows??[]).map(b=>({
      x:b.x,y:b.y??.5,z:b.z,dx:b.dx,dy:b.dy??0,dz:b.dz,depth:b.depth,r:b.r,landed:!!b.landed}))});
    assert(s.vehicle_damage.blows.length>0,'actual impact did not retain its owned dent state');
    if(audio){
      assert(s.contact_audio.total.queued>0,'actual impact produced no shared crash output');
      assert.equal(s.contact_audio.total.invalid,0);
      assert(s.contact_audio.recordings?.common_car_complete,'qualified common car recording bank was not attached');
      assert(s.contact_audio.total.recorded>0,'actual impact did not select a qualified recorded crash');
    }
    const expected=damage(s.vehicle_damage),pose=[s.game.car.x,s.game.car.y,s.game.car.h];
    await call({op:'save',slot:'hand:2'});
    const until=Date.now()+15000;
    while(Date.now()<until){s=await call({op:'status'});if(!s.save.busy)break;await sleep(30);}
    assert(!s.save.busy&&s.save.last_slot==='hand:2','damaged manual save did not finish');
    const file=join(profile,`kv-${Buffer.from('save:hand:2').toString('hex')}.json`),raw=readFileSync(file,'utf8'),saved=JSON.parse(raw);
    assert.equal(saved.v,2);assert(saved.car);assert.deepEqual(damage(saved.car),expected,'source save lost actual damaged-car fields');
    damagedSave={slot:'hand:2',sha256:createHash('sha256').update(raw).digest('hex'),damage:expected,pose};
    mark('damaged-manual-saved',s);await stopOwned();
    logName='native-damaged-resume.log';positions.clear();
    s=await launch(['--resume','hand:2']);
    if(audio){s=await call({op:'audio_start'});assert(s.audio.device&&s.audio_context.running,'resumed source output unavailable');}
    assert.deepEqual(damage(s.vehicle_damage),expected,'real resume lost source-normalized dent/lamp state');
    for(let i=0;i<360&&(s.game.boarding.play||!s.game.driving);i++)s=await step();
    assert(s.game.driving&&!s.game.boarding.play,'real damaged-car resume timed entry failed');
    assert(Math.hypot(s.game.car.x-pose[0],s.game.car.y-pose[1])<.001,'resume changed the saved car position');
    assert.deepEqual(damage(s.vehicle_damage),expected);mark('damaged-car-resumed',s);
    await shot('damaged-car-resumed','third');
  }
  const signalsReceipt=signalsCheck?{
    source:s.traffic_signals,provider:s.traffic.state.signals,
    advancing_samples:trace.filter(row=>row.traffic?.state?.signals?.queries.queried>0).length,
    sampled_non_green:trace.some(row=>row.traffic?.state?.signals?.queries.held>0),
    sampled_stopping_distance:trace.some(row=>row.traffic?.state?.signals?.queries.stopping>0),
    red_stop_green_resume_qualified:false,heads_rendered_qualified:false,
  }:null;
  if(signalsCheck)assert(signalsReceipt.advancing_samples>0,'no actual controller signal query was observed');
  await stopOwned();
  assert.equal(createHash('sha256').update(readFileSync(binary)).digest('hex'),binaryHash,'executable changed');
  writeFileSync(join(out,'result.json'),JSON.stringify({correctness_only:true,full_density_qualified:false,collision_transfer_qualified:!!impactReceipt,impact:impactReceipt,damaged_save_reload:damagedSave,global_source_parity:false,
    visual_review_required:true,signals:signalsReceipt,cycles:cycleReceipt,fast_correctness:fast,fixed_steps:fixed.stats,test_throughput:testThroughput,near_traffic_cache:nearCache,civilian_checked:crowd,person:personReceipt,menu:menuReceipts,audio_output_checked:audio,lane_wait_checked:lane,natural_honk_checked:honk,display_material_checked:displays,atlas_material_checked:atlas,binary,binary_sha256:binaryHash,facade_cache:facadeCache,simulation_seconds:seconds,moving_ids:[...moved],noon_source_save_seed:noonSeed,
    natural_encounter:{nearest_m:nearest,approach_observations:approaches,stopped_near_player_observations:stoppedNearPlayer,forced_encounter:false},trace,captures},null,2));
  console.log(`Passed actual moving/drawn traffic, pause freeze and device recreation: ${out}`);
}catch(error){
  writeFileSync(join(out,'failure.json'),JSON.stringify({error:String(error),stack:error.stack,binary_sha256:binaryHash,cycles:cycleReceipt,trace,captures,last},null,2));
  throw error;
}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}try{await within(done,3000,'cleanup wait');}catch{}if(!exited){child.kill();try{await within(done,3000,'cleanup kill');}catch{}}}
  clearTimeout(hardTimer);writeFileSync(join(out,logName),log);writeFileSync(join(out,'last.json'),JSON.stringify({noon_source_save_seed:noonSeed,impact:impactReceipt,cycles:cycleReceipt,trace,captures,last},null,2));slot.out();
}
