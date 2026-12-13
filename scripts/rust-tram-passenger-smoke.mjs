// Real native/GPU execution is owned by Root. --self-test launches nothing.
import assert from 'node:assert/strict';
import {acceptedRenderSamples} from './rust-first-person-check.mjs';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,statSync,writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import proj4 from 'proj4';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {projection,checkSeed} from './rust-courier-smoke.mjs';
import {routeSummary} from './rust-courier-route.mjs';
import {tramServiceIdentity} from './rust-package-windows.mjs';
import {observeTram,selfTest} from './rust-tram-passenger-check.mjs';
import {observeTramNight,selfTestNight} from './rust-tram-night-check.mjs';
import {selfTestShift} from './rust-tram-shift-check.mjs';
import {startupStockPlan,checkStartupInputs} from './rust-startup-stock-check.mjs';
const heldBody=car=>{const {door,...body}=car;return body;};
const root=resolve(import.meta.dirname,'..'),hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const savePath=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,value){const raw=JSON.stringify(value,null,2);assert(Buffer.byteLength(raw)<=16*1024*1024,'evidence bound');writeFileSync(p,raw);}
export function tramSeedIdentity(hash,slot,shift){
  return /^hand:\d+$/.test(slot)&&hash==='8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd'
    || shift&&slot==='auto'&&hash==='d6f088af5f9fd0885debeebe3c3b66403ad91691c34a15aa3b95f6de6ece9fd6';
}
export function tramPlatformStartup(s,plan){
  const a=s.startup_stock,p=s.physics;assert(a?.profile==='source_stand_at_start'&&a.committed&&a.hold===null&&a.context==='saved_foot','actual saved-Foot startup constructor required');
  assert.equal(a.epoch,s.pause_menu.scene_epoch);assert.equal(a.omitted,null,'this platform fixture requires the genuine Original; SavedFoot does not use owned-overlap cleanup');
  assert.equal(a.metadata_tiles,plan.tiles.length);assert.equal(a.selected.edge,plan.edge);assert.equal(a.selected.station,plan.station);assert.equal(a.selected.samples,plan.samples);
  for(let k=0;k<2;k++)assert(Math.abs(a.target[k]-plan.point[k])<.003);for(let k=0;k<3;k++)assert(Math.abs(a.selected.pose[k]-plan.pose[k])<1e-8);
  assert(s.police.body_presence.original&&!s.player_vehicle.controlled&&s.player_vehicle.id===null&&!s.game.driving&&!s.game.boarding.play&&!s.game.walker.flight,'same Source Foot/Original namespace required');
  assert(p.ready&&p.r2_ready&&!p.error&&p.epoch===a.epoch&&p.scene.steps===0&&!p.scene.fault&&s.game.elapsed===0&&s.streaming.required_missing===0,'cold actual Scene/support must precede the first ordinary input');
  return{context:a.context,epoch:a.epoch,original:true,selected:a.selected,target:a.target,omitted:a.omitted};
}
export async function main(argv){
  const manualKind=argv.includes('--shift-t3')?'t3':'t15';
  assert(argv.filter(a=>a==='--shift-t3').length<=1,'duplicate shift kind');
  argv=argv.filter(a=>a!=='--shift-t3');
  const shiftCardCheck=argv.includes('--shift-card-check'),tramShift=argv.includes('--shift'),tramJob=tramShift||shiftCardCheck,manualDriving=argv.includes('--drive')||tramJob,rapier=argv.includes('--rapier-r2'),nightLights=argv.includes('--night-lights'),allServices=argv.includes('--all-services')||nightLights||manualDriving;argv=argv.filter(a=>a!=='--shift-card-check'&&a!=='--shift'&&a!=='--drive'&&a!=='--all-services'&&a!=='--night-lights'&&a!=='--rapier-r2');assert(!manualDriving||rapier&&!nightLights,'manual driver observer requires the actual full R2 service profile');
  assert(manualKind==='t15'||(tramJob&&!argv.some(a=>a.startsWith('--finished-checkpoint='))),'--shift-t3 requires a new shift or card check');
  assert(!(shiftCardCheck&&tramShift),'choose bounded card check or full five-stop shift');
  assert(argv.every(a=>/^--(?:binary|data|near-traffic-cache|tram-model-cache|seed-profile|seed-slot|finished-checkpoint|test-step-budget-ms)=.+$/.test(a)),'unsupported tram passenger option; this is silent fixed1/60 correctness');
  const budgets=argv.filter(a=>a.startsWith('--test-step-budget-ms='));assert(budgets.length<=1,'one explicit scripted batch budget');const stepBudget=budgets.length?Number(budgets[0].split('=')[1]):null;assert(stepBudget===null||Number.isInteger(stepBudget)&&stepBudget>=25&&stepBudget<=250,'scripted batch budget25..250ms');
  const option=k=>argv.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);
  const checkpoint=option('finished-checkpoint')?resolve(root,option('finished-checkpoint')):null;
  assert(!shiftCardCheck||!checkpoint,'card check cannot consume a completed-route checkpoint');
  const previous=checkpoint?JSON.parse(read(join(checkpoint,'result.json'),16*1024*1024)):null;
  if(previous){
    assert(rapier&&allServices&&!nightLights,'finished checkpoint uses actual full R2 service');assert(!option('seed-profile')&&!option('seed-slot'),'checkpoint owns its unchanged Source slot');
    assert(previous.completed&&previous.tram?.completed&&previous.saved,'only an actual completed ride may continue');
    assert(previous.trace.some(t=>t.label==='tram-menu-reloaded'));assert(previous.runs.every(r=>r.cleanup?.exited&&r.cleanup.exit.code===0));
    if(tramShift)assert(previous.tram?.tram_shift?.completed,'checkpoint must contain the actual completed shift');
    if(manualDriving){
      assert(previous.manual_driving&&previous.tram.manual_driving&&previous.tram.drive_ticks>0&&previous.tram.alighters>0);
      assert(previous.error?.includes('at fresh')&&previous.error.includes('0 !== 1.5'),'only the captured premature-runtime heat diagnostic may continue');
      const restored=previous.trace.findLast(t=>t.label==='tram-menu-reloaded');
      assert.equal(previous.saved.data.heat,1.5);assert.equal(restored.police.heat,previous.saved.data.heat);assert.equal(restored.police.runtime,null);
    }else assert(previous.error?.includes('assert(!s.trams.runtime.active&&s.trams.runtime.boardings===0)'),'reuse only the genuine finished scheduled ride diagnostic');
  }
  assert(option('near-traffic-cache'),'--near-traffic-cache=FILE required');
  const data=resolve(root,option('data')??'public/data/praha_now'),indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
  const seedProfile=checkpoint?join(checkpoint,'profile'):resolve(root,option('seed-profile')??'docs/evidence/rust-map-seed/1796120036036-47364/profile'),sourceSeedSlot=previous?.saved.slot??option('seed-slot')??'hand:1796120040582';assert(/^hand:\d+$/.test(sourceSeedSlot)||tramJob&&sourceSeedSlot==='auto');
  // The accepted pre-boarding platform auto remains immutable input. Run from
  // an ordinary hand copy so actual later autosaves retain their normal owner.
  const seedSlot=sourceSeedSlot==='auto'?'hand:1796224448049':sourceSeedSlot;
  const seedRaw=read(savePath(seedProfile,sourceSeedSlot),1024*1024),seed=JSON.parse(seedRaw),initial=checkpoint?proj4('EPSG:4326',projection(index),[seed.lon,seed.lat]):checkSeed(seed,index),seedHash=hash(seedRaw),validator=await sourceValidator();assert(validator.upgrade(seed));
  if(previous){assert.equal(seedHash,previous.saved.sha256);assert(seed.car===null&&seed.area===index.area);}else assert(tramSeedIdentity(seedHash,sourceSeedSlot,tramJob),'this ordinary demo uses an unchanged genuine accepted Praha Foot seed');
  const platformPlan=sourceSeedSlot==='auto'?await startupStockPlan(data,index,initial):null;let platformConstructor=null;
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024)),near=resolve(root,option('near-traffic-cache')),nearHash=hash(read(near,32*1024*1024));
  assert(option('tram-model-cache'),'--tram-model-cache=FILE required');const tramCache=resolve(root,option('tram-model-cache')),tramHash=hash(read(tramCache,64*1024*1024));
  const tramIdentity=tramServiceIdentity(read(tramCache,64*1024*1024),read(join(data,'lines.json'),1024*1024),read(join(root,'public/trams.glb'),4*1024*1024),read(join(root,'public/car-drivers.glb'),1024*1024));
  if(allServices){assert.equal(tramIdentity.format,'sop-tram-service-v2');assert.equal(tramIdentity.routes,37);assert.equal(tramIdentity.label_layers,184);}
  const inputs=Object.fromEntries(['index.json','lines.json','signals.json','tiles/52_61.json'].map(n=>{const b=read(join(data,n),4*1024*1024);return[n,{bytes:b.length,sha256:hash(b)}];}));
  const sourceHashes=Object.fromEntries(['src/trams.ts','src/ride.ts','src/tramdrive.ts','src/tracks.ts','src/passengers.ts','scripts/rust-tram-driving-check.mjs','scripts/rust-tram-shift-check.mjs','src/tramStreet.ts','src/main.ts','scripts/rust-tram-passenger-smoke.mjs','scripts/rust-tram-passenger-check.mjs','scripts/rust-tram-driving-check.mjs','scripts/rust-tram-shift-check.mjs','scripts/rust-tram-night-check.mjs','src/lamps.ts','scripts/rust-metro-check.mjs','scripts/rust-fixed-steps.mjs','scripts/rust-control.mjs','scripts/game-lock.mjs'].map(p=>[p,hash(read(join(root,p),1024*1024))]));
  if(previous){assert.equal(binaryHash,previous.binary_sha256);assert.equal(nearHash,previous.near_sha256);assert.equal(tramHash,previous.tram_cache_sha256);assert.deepEqual(inputs,previous.data_inputs);}
  const imported=nightLights?{...seed,clock:79200}:seed;assert(validator.upgrade(imported),'Source rejects clock-only night copy');const importedRaw=nightLights?Buffer.from(JSON.stringify(imported)):seedRaw,importedHash=hash(importedRaw);
  const out=join(root,'docs/evidence/rust-tram-passenger-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);writeFileSync(savePath(profile,seedSlot),importedRaw,{flag:'wx'});
  const runs=[],trace=[],captures=[],directions=[],walks=[];let child,last,error,deadline,interrupted=false,passed=false,evidence,saved;
  if(previous){evidence=previous.tram;saved=previous.saved;}
  const signals=['SIGINT','SIGTERM','SIGHUP'],prior=new Map(signals.map(s=>[s,process.listeners(s)]));const lease=await checkIn('bench','Exclusive native ordinary Source tram passenger correctness');
  for(const s of signals)for(const l of process.listeners(s))if(!prior.get(s).includes(l))process.removeListener(s,l);
  const interrupt=()=>{interrupted=true;child?.process.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive game lock; no game started'});lease.out();process.exit(130);}};for(const s of signals)process.on(s,interrupt);
  function bound(){assert(!interrupted&&Date.now()<deadline,'whole tram observer deadline/interruption');assert(!child?.overflow,'bounded native log exceeded');}
  async function call(command){bound();assert(child?.confirmed&&!child.exited,'only confirmed owned child may receive commands');const s=await send(command,child.port);if(s.game)last=s;return s;}
  function valid(s){bound();assert.equal(s.handling,'physical');assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'actual player support unavailable');assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.overhead_zoom?.error,null,'actual overhead camera refused');assert.equal(s.presentation_error,null);assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(s.motion)assert.equal(s.motion.fault,null);if(s.traffic?.state)assert.equal(s.traffic.state.fault,null);if(s.crowd?.state)assert.equal(s.crowd.state.fault,null);assert(s.police?.requested);if(s.police.runtime)assert.equal(s.police.runtime.fault,null);if(s.police.arrest)assert.equal(s.police.arrest.fault,null);return s;}
  function mark(label,s=last){assert(trace.length<96,'bounded tram trace');const trams=structuredClone(s.trams);if(allServices&&trams?.runtime){const r=trams.runtime;r.actor_count=r.actors.length;r.actors=r.actors.filter(a=>a.rider||Math.hypot(a.parts[1].x-s.game.walker.x,a.parts[1].y-s.game.walker.y)<430);}trace.push({label,run:child?.number,game:s.game,progress:s.progress,player_vehicle:s.player_vehicle,police:s.police,trams,tram_wait:s.tram_wait,tram_ride:s.tram_ride,courier_walk:s.courier_walk,taxi_mission:s.taxi_mission,hud:s.hud,graphics:s.graphics});}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  async function ready(label,generation=-1){const until=Date.now()+90000;while(Date.now()<until){assert(!child.exited,child.log);const s=await call({op:'status'});assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));assert(!s.police?.error&&!s.police?.gpu_error,JSON.stringify(s.police));
    // Resources prepare on render/event turns. Optional distant scenery is
    // allowed to remain budget-refused; actual support/readiness is mandatory.
    assert(!s.trams?.error&&!s.trams?.gpu_error&&!s.trams?.runtime?.fault,JSON.stringify(s.trams));
    if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&s.police?.assets_ready&&s.police.gpu_ready&&s.graphics.generation>generation&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.required_missing===0&&!s.save.busy){valid(s);if(s.trams?.ready&&s.trams.render){assert.equal(s.trams.profile,allServices?'native_known_all_source_tram_services':'native_known_praha_line_14_ref_15');mark(label,s);return s;}}await sleep(30);
  }throw Error(`owned readiness timeout: ${label}`);}
  async function start(slot,label){bound();if(platformPlan)checkStartupInputs(platformPlan,data);assert(!child);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=['--stream','--traffic','--crowd','--cycles','--police','--trams','--tram-model-cache',tramCache,'--near-traffic-cache',near,'--source-atmosphere','--scripted','--mute','--test-render-hz','5',...(stepBudget===null?[]:['--test-step-budget-ms',String(stepBudget)]),'--diagnostics','basic','--data',data,'--assets',join(root,'public'),'--save-dir',profile,'--resume',slot,'--test-port',String(port),'--width','960','--height','640'];
    if(rapier)args.push('--rapier-r1','--rapier-r2');
    const process=spawn(binary,args,{cwd:root,windowsHide:true,env:{...globalThis.process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}}),a=child={process,args,port,number:runs.length,exited:false,confirmed:false,log:''};runs.push(a);
    a.done=new Promise(r=>{process.once('error',e=>{a.exited=true;r({error:String(e)});});process.once('exit',(code,signal)=>{a.exited=true;a.exit={code,signal};r(a.exit);});});
    for(const stream of [process.stdout,process.stderr])stream.on('data',b=>{if(Buffer.byteLength(a.log)+b.length>4*1024*1024){a.overflow=true;process.kill();}else a.log+=b;});a.timer=setTimeout(()=>{a.timeout=true;process.kill();},480000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(confirmsPort(a.log,port)){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned JSON port not confirmed');return ready(label);
  }
  async function retire(){const a=child;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'ordinary quit/final-save timeout');assert.equal((await a.done).code,0,a.log);assert(!a.timeout&&!/panicked|uncaptured GPU error/i.test(a.log));clearTimeout(a.timer);a.cleanup={exited:true,exit:a.exit};child=null;}
  async function shot(label,view,{yaw=0,pitch=0,run=false}={}){await call({op:'view',view});await call({op:'orbit',yaw,pitch});await step({handbrake:last.game.driving,run},24);
    const s=await call({op:'capture',path:join(out,label+'.png')}),draw=JSON.parse(read(join(out,label+'.json'),4*1024*1024));valid(s);assert.deepEqual(draw.game,s.game);assert.equal(draw.capture_samples,acceptedRenderSamples(draw));assert.equal(acceptedRenderSamples(s),draw.capture_samples);assert(draw.capture_draw);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);
    assert.equal(draw.trams?.runtime?.vehicle,s.trams.runtime.vehicle);assert.deepEqual(draw.trams.runtime.actors,s.trams.runtime.actors,'capture changed actual scheduled actors');assert(draw.trams.render);captures.push({label,view,camera:s.camera,police:s.police,lamps:draw.street_lamps,draw:draw.capture_draw});mark(label,s);return {...s,street_lamps:draw.street_lamps,capture_draw:draw.capture_draw,capture_samples:draw.capture_samples};}
  function record(list,prefix,reply){assert(list.length<256);const raw=JSON.stringify(reply);assert(Buffer.byteLength(raw)<=2*1024*1024);const file=`${prefix}-${list.length}.json`;writeFileSync(join(out,file),raw,{flag:'wx'});const r={file,bytes:Buffer.byteLength(raw),sha256:hash(raw),...routeSummary(reply)};list.push(r);return r;}
  async function recover(s){s=await call({op:'status'});const held=structuredClone({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,ride:s.trams.runtime.vehicle,destination:s.trams.runtime.destination,actors:s.trams.runtime.actors.map(a=>({id:a.id,station:a.station,dwell:a.dwell,speed:a.speed})),pid:s.trams.runtime.pid,grace:s.trams.runtime.grace});s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);
    const check=s=>assert.deepEqual({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,ride:s.trams.runtime.vehicle,destination:s.trams.runtime.destination,actors:s.trams.runtime.actors.map(a=>({id:a.id,station:a.station,dwell:a.dwell,speed:a.speed})),pid:s.trams.runtime.pid,grace:s.trams.runtime.grace},held,'pause/recovery changed actual tram owners/Clock/Wallet');
    s=await step({},120);check(s);const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('tram-paused-device-recreated',generation);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');check(s);await shot('tram-paused-recovered','overhead');check(last);s=await call({op:'pause_menu',action:'close'});mark('tram-pause-gpu-same-owner',s);return s;
  }
  async function save(expected=evidence.expected_money){let s=await call({op:'status'});assert(!s.game.driving);const until=Date.now()+15000;while(s.save.busy&&Date.now()<until){await sleep(30);s=await call({op:'status'});}const before=s.save.completed;await call({op:'save'});
    do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>before)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>before&&/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!==seedSlot);
    const raw=read(savePath(profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data&&data.car===null);assert.equal(data.money,expected);assert.equal(data.clock,s.progress.clock);
    const xy=proj4('EPSG:4326',projection(index),[data.lon,data.lat]);assert(Math.hypot(xy[0]-s.game.walker.x,xy[1]-s.game.walker.y)<.003,'source foot save changed geography');assert.equal(data.heat,manualDriving?s.police.runtime?.heat??0:0);assert(!Object.hasOwn(data,'tram'),'Source saves do not persist a passenger association');assert(!Object.hasOwn(data,'confiscated'),'transient absence leaked into Source schema');return{slot:s.save.last_slot,data,sha256:hash(raw)};
  }
  async function fresh(s,newProcess=false){if(tramShift){assert.equal(s.taxi_mission.runtime.progress.tram_done,saved.data.jobs.done.tram);assert.equal(s.taxi_mission.runtime.state,'idle');}assert(!s.game.driving&&!s.game.boarding.play);assert.equal(s.progress.money,evidence.expected_money);assert.equal(s.progress.clock,saved.data.clock);assert.equal(s.police.arrest?.active??false,false);assert.equal(s.police.heat,manualDriving?saved.data.heat:0,'actual current-or-retained Source heat must survive cold/menu restore');if(s.police.runtime)assert.equal(s.police.runtime.heat,s.police.heat);if(s.startup_stock){assert(s.startup_stock.committed&&s.startup_stock.foot);assert.equal(s.startup_stock.epoch,s.pause_menu.scene_epoch);assert.equal(s.police.body_presence.original,!s.startup_stock.omitted,'whole-scene stock follows its actual Source constructor/omission outcome');}else assert.equal(s.police.body_presence.original,true,'legacy whole-scene Source startup stock');assert(!s.trams.runtime.active);assert.equal(s.trams.runtime.vehicle,null);assert.equal(s.trams.runtime.destination,null);if(newProcess)assert.equal(s.trams.runtime.boardings,0);const xy=proj4('EPSG:4326',projection(index),[saved.data.lon,saved.data.lat]);assert(Math.hypot(s.game.walker.x-xy[0],s.game.walker.y-xy[1])<.003);return s;}
  async function menuLoad(){let s=await call({op:'pause_menu',action:'toggle'});for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');
    for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;n++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);const epoch=s.pause_menu.scene_epoch;
    await call({op:'saved_games',action:'activate'});s=await call({op:'status'});assert(s.saved_games.state.confirming&&!s.restoring);await call({op:'saved_games',action:'activate'});s=await fresh(await ready('tram-menu-reloaded'));assert.equal(s.pause_menu.scene_epoch,epoch+1);const auto=validator.upgrade(JSON.parse(read(savePath(profile,'auto'),1024*1024)));assert(auto&&Number.isFinite(auto.at)&&auto.at>=saved.data.at);const{at:autoAt,...actual}=auto,{at:savedAt,...expected}=saved.data;assert.deepEqual(actual,expected,'menu autosave changed Source data beyond its new capture timestamp');return s;
  }
  try{await lease.take();deadline=Date.now()+600000;if(previous){let s=await fresh(await start(seedSlot,'tram-genuine-finished-ride-fresh'),true);await menuLoad();await shot('tram-finished-source-eye','eye');await shot('tram-finished-source-top','overhead');await retire();passed=true;}else{let s=await start(seedSlot,'genuine-cold-foot');assert.equal(s.progress.clock,imported.clock);assert(Math.hypot(s.game.walker.x-initial[0],s.game.walker.y-initial[1])<.003);if(platformPlan){platformConstructor=tramPlatformStartup(s,platformPlan);mark('tram-platform-source-constructor',s);}
    if(nightLights){evidence=await observeTramNight({call,step,mark,shot,recordWalkRoute:r=>record(walks,'walk',r)});await retire();passed=true;}else{
    evidence=await observeTram({call,step,mark,shot,recover,recordWalkRoute:r=>record(walks,'walk',r),allServices,manualDriving,tramShift,shiftCardCheck,manualKind,saveWhileDriving:save});
    if(shiftCardCheck){assert(evidence.card_check_completed&&!evidence.completed&&!evidence.route_completed,'bounded card proof cannot qualify the route');await retire();passed=true;}else{
    saved=await save();await menuLoad();await shot('tram-source-menu-third','third');await retire();s=await fresh(await start(saved.slot,'tram-fresh-source-resume'),true);await shot('tram-fresh-eye','eye');await shot('tram-fresh-top','overhead');await retire();passed=true;}}}
  }catch(e){error=e;}finally{try{
    for(const a of runs)clearTimeout(a.timer);if(child&&!child.exited){if(child.confirmed)try{await send({op:'shutdown'},child.port);}catch{}await Promise.race([child.done,sleep(3000)]);if(!child.exited){child.process.kill();await Promise.race([child.done,sleep(3000)]);}}
    for(const a of runs)if(a.exited)a.cleanup??={exited:true,exit:a.exit??null};
    try{assert.equal(hash(read(savePath(seedProfile,sourceSeedSlot),1024*1024)),seedHash);assert.equal(hash(read(savePath(profile,seedSlot),1024*1024)),importedHash);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);assert.equal(hash(read(tramCache,64*1024*1024)),tramHash);
      if(saved)assert.equal(hash(read(savePath(profile,saved.slot),1024*1024)),saved.sha256);for(const [p,h]of Object.entries(sourceHashes))assert.equal(hash(read(join(root,p),1024*1024)),h);for(const [p,b]of Object.entries(inputs))assert.equal(hash(read(join(data,p),4*1024*1024)),b.sha256);
    }catch(e){error??=e;passed=false;}passed=passed&&!error&&!interrupted&&runs.length===(nightLights||checkpoint||shiftCardCheck?1:2)&&runs.every(a=>a.exited);for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace});
    json(join(out,'result.json'),{passed,manual_kind:manualDriving?(previous?.manual_kind??manualKind):null,reused_receipt:checkpoint,whole_lifecycle_in_single_run:!checkpoint&&!shiftCardCheck,card_check_completed:shiftCardCheck&&!!evidence?.card_check_completed,completed:!!evidence?.completed,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,platform_constructor:platformConstructor,seed_profile:seedProfile,seed_slot:seedSlot,source_seed_slot:sourceSeedSlot,seed_sha256:seedHash,patched_seed_fields:nightLights?['clock']:[],imported_seed_sha256:importedHash,night_lights:nightLights,binary,binary_sha256:binaryHash,data,data_inputs:inputs,source_hashes:sourceHashes,save_source_sha256:validator.sha256,initial_local:initial,near_cache:near,near_sha256:nearHash,all_services:allServices,manual_driving:manualDriving,tram_shift_requested:tramShift,tram_shift_card_check:shiftCardCheck,tram:evidence,tram_cache:tramCache,tram_cache_sha256:tramHash,tram_identity:tramIdentity,saved,directions,walk_directions:walks,fixed_steps:fixed.stats,captures,trace,runs:runs.map(a=>({number:a.number,pid:a.process.pid,args:a.args,cleanup:a.cleanup??null,timeout:!!a.timeout})),error:error?.stack??null});
  }finally{for(const s of signals)process.removeListener(s,interrupt);lease.out();}}
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`${shiftCardCheck?'Passed bounded Source Tram shift card check (five-stop route incomplete)':'Passed ordinary Source tram passenger lifecycle'}: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){assert.equal(process.argv.length,3);await selfTest();selfTestNight();selfTestShift();console.log('Tram actual-service/ride/shift observer contracts passed (no game/device).');}else await main(process.argv.slice(2));}
