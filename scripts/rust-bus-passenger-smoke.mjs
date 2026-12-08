import {checkLocalR2,localR2Evidence} from './rust-rapier-r2-local.mjs';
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
import {observeBus,selfTest} from './rust-bus-passenger-check.mjs';
import {observeBusDriving,ownedBus,busDriverEye} from './rust-bus-driving-check.mjs';
import {observeStopWaitingAt176,selfTest as stopWaitingSelfTest} from './rust-stop-waiting-check.mjs';
import {observeStopBankAt176,assertStopBankRetired,stopBankSnapshot,selfTest as stopBankSelfTest} from './rust-stop-bank-check.mjs';
const heldBody=car=>{const {door,...body}=car;return body;};
const root=resolve(import.meta.dirname,'..'),hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const savePath=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,value){const raw=JSON.stringify(value,null,2);assert(Buffer.byteLength(raw)<=16*1024*1024,'evidence bound');writeFileSync(p,raw);}
export async function main(argv){
  assert(argv.every(a=>(a==='--rapier-r2'||a==='--driving')||/^--(?:binary|data|near-traffic-cache|bus-model-cache|stop-bank-cache|stop-waiting|seed-profile|seed-slot)=.+$/.test(a)),'unsupported bus passenger option; this is silent fixed1/60 correctness');
  const rapier=argv.includes('--rapier-r2'),driving=argv.includes('--driving');assert(!driving||rapier,'--driving requires the actual Rapier R2 authority');
  const option=k=>argv.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);
  const waitingOn=option('stop-waiting')==='true';assert(!option('stop-waiting')||waitingOn,'--stop-waiting=true expected');let waitingReceipt=null;
  assert(option('near-traffic-cache'),'--near-traffic-cache=FILE required');
  const data=resolve(root,option('data')??'public/data/praha_now'),indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
  const seedProfile=resolve(root,option('seed-profile')??'docs/evidence/rust-map-seed/1796120036036-47364/profile'),seedSlot=option('seed-slot')??'hand:1796120040582';assert(/^hand:\d+$/.test(seedSlot));
  const seedRaw=read(savePath(seedProfile,seedSlot),1024*1024),seed=JSON.parse(seedRaw),initial=checkSeed(seed,index),seedHash=hash(seedRaw),validator=await sourceValidator();assert(validator.upgrade(seed));
  assert.equal(seedHash,'8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd','this ordinary demo uses the unchanged genuine Praha foot seed');
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024)),near=resolve(root,option('near-traffic-cache')),nearHash=hash(read(near,32*1024*1024));
  assert(option('bus-model-cache'),'--bus-model-cache=FILE required');const busCache=resolve(root,option('bus-model-cache')),busHash=hash(read(busCache,64*1024*1024));
  assert.equal(read(busCache,16*1024*1024).subarray(0,8).toString(),'SOPBUS01');
  const stopCache=option('stop-bank-cache')?resolve(root,option('stop-bank-cache')):null;let stopReceipt=null;
  assert(!driving||waitingOn,'--driving requires --stop-waiting=true');assert(!waitingOn||stopCache,'shared wait observer requires the real stop-bank signs');
  const stopInput=stopCache?{directory:stopCache,metadata_sha256:hash(read(join(stopCache,'stop-bank-v2.json'),8*1024*1024)),compressed_bytes:statSync(join(stopCache,'stop-images-v2.bin')).size}:null;assert(!stopInput||stopInput.compressed_bytes<=256*1024*1024);
  const inputs=Object.fromEntries(['index.json','buses.json','signals.json','tiles/52_61.json'].map(n=>{const b=read(join(data,n),4*1024*1024);return[n,{bytes:b.length,sha256:hash(b)}];}));
  const sourceHashes=Object.fromEntries(['rust/crates/sop-core/src/traffic/controller.rs','rust/crates/sop-core/src/traffic/controller/external_motion.rs','rust/crates/sop-native/src/native_physics/ridden.rs','rust/crates/sop-native/src/native_bus_main.rs','scripts/rust-bus-driving-check.mjs','src/stopWaiting.ts','src/people.ts','scripts/rust-stop-waiting-check.mjs','src/buses.ts','src/busStops.ts','src/traffic.ts','src/main.ts','scripts/rust-bus-passenger-smoke.mjs','scripts/rust-bus-passenger-check.mjs','scripts/rust-metro-check.mjs','scripts/rust-stop-bank-check.mjs','scripts/rust-fixed-steps.mjs','scripts/rust-control.mjs','scripts/rust-rapier-r2-local.mjs','scripts/game-lock.mjs'].map(p=>[p,hash(read(join(root,p),1024*1024))]));
  const out=join(root,'docs/evidence/rust-bus-passenger-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);writeFileSync(savePath(profile,seedSlot),seedRaw,{flag:'wx'});
  const runs=[],trace=[],captures=[],directions=[],walks=[];let child,last,error,deadline,interrupted=false,passed=false,evidence,saved;
  const signals=['SIGINT','SIGTERM','SIGHUP'],prior=new Map(signals.map(s=>[s,process.listeners(s)]));const lease=await checkIn('bench','Exclusive native ordinary Source bus passenger correctness');
  for(const s of signals)for(const l of process.listeners(s))if(!prior.get(s).includes(l))process.removeListener(s,l);
  const interrupt=()=>{interrupted=true;child?.process.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive game lock; no game started'});lease.out();process.exit(130);}};for(const s of signals)process.on(s,interrupt);
  function bound(){assert(!interrupted&&Date.now()<deadline,'whole bus observer deadline/interruption');assert(!child?.overflow,'bounded native log exceeded');}
  async function call(command){bound();assert(child?.confirmed&&!child.exited,'only confirmed owned child may receive commands');const s=await send(command,child.port);if(s.game)last=s;return s;}
  function valid(s){bound();if(rapier)checkLocalR2(s);assert.equal(s.handling,'physical');assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'actual player support unavailable');assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.presentation_error,null);assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(s.motion)assert.equal(s.motion.fault,null);if(s.traffic?.state)assert.equal(s.traffic.state.fault,null);if(s.crowd?.state)assert.equal(s.crowd.state.fault,null);assert(s.police?.requested);if(s.police.runtime)assert.equal(s.police.runtime.fault,null);if(s.police.arrest)assert.equal(s.police.arrest.fault,null);return s;}
  function mark(label,s=last){assert(trace.length<96,'bounded bus trace');trace.push({label,run:child?.number,game:s.game,progress:s.progress,player_vehicle:s.player_vehicle,police:s.police,buses:s.buses,stop_waiting:s.stop_waiting,departures:s.departures,courier_walk:s.courier_walk,graphics:s.graphics,physics:localR2Evidence(s)});}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  async function ready(label,generation=-1){const until=Date.now()+90000;while(Date.now()<until){assert(!child.exited,child.log);const s=await call({op:'status'});assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));assert(!s.police?.error&&!s.police?.gpu_error,JSON.stringify(s.police));
    // Resources prepare on render/event turns. Optional distant scenery is
    // allowed to remain budget-refused; actual support/readiness is mandatory.
    assert(!s.buses?.error&&!s.buses?.gpu_error&&!s.buses?.runtime?.fault,JSON.stringify(s.buses));
    // R2 installs at the first real neutral tick, after authenticating the
    // unchanged cold save. Captures retain their separate strict R2 proof.
    if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&s.police?.assets_ready&&s.police.gpu_ready&&s.graphics.generation>generation&&!s.restoring&&s.ground_ready&&(!rapier||s.physics?.ready)&&!s.streaming.pending_jobs&&s.streaming.required_missing===0&&!s.save.busy){valid(s);if(s.buses?.ready&&s.buses.render){assert.equal(s.buses.profile,'native_known_actual_complete_bus_feed');mark(label,s);return s;}}await sleep(30);
  }throw Error(`owned readiness timeout: ${label}`);}
  async function start(slot,label){bound();assert(!child);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=[...(rapier?['--rapier-r1','--rapier-r2']:[]),'--stream','--traffic','--crowd','--cycles','--police','--buses','--bus-model-cache',busCache,'--departures',data,'--near-traffic-cache',near,'--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--data',data,'--assets',join(root,'public'),'--save-dir',profile,'--resume',slot,'--test-port',String(port),'--width','960','--height','640'];if(stopCache)args.push('--stop-bank-cache',stopCache);if(waitingOn)args.push('--stop-waiting');
    const process=spawn(binary,args,{cwd:root,windowsHide:true,env:{...globalThis.process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}}),a=child={process,args,port,number:runs.length,exited:false,confirmed:false,log:''};runs.push(a);
    a.done=new Promise(r=>{process.once('error',e=>{a.exited=true;r({error:String(e)});});process.once('exit',(code,signal)=>{a.exited=true;a.exit={code,signal};r(a.exit);});});
    for(const stream of [process.stdout,process.stderr])stream.on('data',b=>{if(Buffer.byteLength(a.log)+b.length>4*1024*1024){a.overflow=true;process.kill();}else a.log+=b;});a.timer=setTimeout(()=>{a.timeout=true;process.kill();},480000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(confirmsPort(a.log,port)){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned JSON port not confirmed');return ready(label);
  }
  async function retire(){const a=child;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'ordinary quit/final-save timeout');assert.equal((await a.done).code,0,a.log);assert(!a.timeout&&!/panicked|uncaptured GPU error/i.test(a.log));clearTimeout(a.timer);a.cleanup={exited:true,exit:a.exit};child=null;}
  async function shot(label,view,{yaw=0,pitch=0,run=false}={}){await call({op:'view',view});await call({op:'orbit',yaw,pitch});await step({handbrake:last.game.driving,run},24);
    let s,draw,captureLabel;
    for(let attempt=0;attempt<(rapier?3:1);attempt++){
      if(rapier)await ready(label+'-source-ready-'+attempt);
      captureLabel=attempt?label+'-ready-'+attempt:label;
      s=await call({op:'capture',path:join(out,captureLabel+'.png')});draw=JSON.parse(read(join(out,captureLabel+'.json'),4*1024*1024));valid(s);
      if(!rapier||(s.physics.ready&&s.physics.r2_ready)||attempt===2)break;
      mark(captureLabel+'-preserved-preparing',s);await sleep(30);
    }
    if(rapier)checkLocalR2(s,{ready:true});assert.deepEqual(draw.game,s.game);assert.equal(draw.capture_samples,acceptedRenderSamples(draw));assert.equal(acceptedRenderSamples(s),draw.capture_samples);assert(draw.capture_draw);assert(read(join(out,captureLabel+'.png'),8*1024*1024).length>1000);
    assert.deepEqual(draw.buses?.runtime?.vehicle,s.buses.runtime.vehicle);assert.deepEqual(draw.buses.runtime.actors,s.buses.runtime.actors,'capture changed actual scheduled actors');assert(draw.buses.render);captures.push({label,captureLabel,view,camera:s.camera,police:s.police,draw:draw.capture_draw});mark(label,s);return s;}
  function record(list,prefix,reply){assert(list.length<256);const raw=JSON.stringify(reply);assert(Buffer.byteLength(raw)<=2*1024*1024);const file=`${prefix}-${list.length}.json`;writeFileSync(join(out,file),raw,{flag:'wx'});const r={file,bytes:Buffer.byteLength(raw),sha256:hash(raw),...routeSummary(reply)};list.push(r);return r;}
  async function recover(s){const held=structuredClone({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,ride:s.buses.runtime.vehicle,destination:s.buses.runtime.destination,actors:s.buses.runtime.actors.map(a=>({id:a.id,along:a.along,dwell:a.dwell,speed:a.speed})),pid:s.buses.pid,grace:s.buses.grace,...(waitingOn?{waiting:s.stop_waiting}: {})});s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);
    const check=s=>assert.deepEqual({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,ride:s.buses.runtime.vehicle,destination:s.buses.runtime.destination,actors:s.buses.runtime.actors.map(a=>({id:a.id,along:a.along,dwell:a.dwell,speed:a.speed})),pid:s.buses.pid,grace:s.buses.grace},held,'pause/recovery changed actual bus owners/Clock/Wallet');
    s=await step({},120);check(s);const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('bus-paused-device-recreated',generation);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');check(s);await shot('bus-paused-recovered','overhead');check(last);s=await call({op:'pause_menu',action:'close'});mark('bus-pause-gpu-same-owner',s);return s;
  }
  async function save({owned=false,expectedMoney=evidence?.expected_money}={}){let s=await call({op:'status'});assert.equal(s.game.driving,owned);const until=Date.now()+15000;while(s.save.busy&&Date.now()<until){await sleep(30);s=await call({op:'status'});}const before=s.save.completed;await call({op:'save'});
    do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>before)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>before&&/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!==seedSlot);
    const raw=read(savePath(profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data&&(owned?['bus','minibus'].includes(data.car?.type):data.car===null));if(owned){assert.equal(data.car.type,s.game.car.class);assert.equal(data.car.variant,null);assert.equal(data.car.damage,s.game.car.damage);for(const field of ['line','id','vx','physical','bus'])assert(!Object.hasOwn(data.car,field));}assert.equal(data.money,expectedMoney);assert.equal(data.clock,s.progress.clock);
    const xy=proj4('EPSG:4326',projection(index),[data.lon,data.lat]),actor=owned?s.game.car:s.game.walker;assert(Math.hypot(xy[0]-actor.x,xy[1]-actor.y)<.003,'source actor save changed geography');assert(owned?data.heat>=0&&data.heat<4:data.heat===0);assert(!Object.hasOwn(data,'bus'),'Source saves do not persist a passenger association');assert(!Object.hasOwn(data,'confiscated'),'transient absence leaked into Source schema');return{slot:s.save.last_slot,data,sha256:hash(raw)};
  }
  async function fresh(s){if(saved.data.car){assert(s.game.driving&&!s.game.boarding.play);assert.equal(s.game.car.class,saved.data.car.type);assert(s.player_vehicle.controlled&&s.player_vehicle.id);assert.equal(s.progress.money,saved.data.money);assert.equal(s.progress.clock,saved.data.clock);assert.equal(s.game.car.damage,saved.data.car.damage);assert.equal(s.vehicle_damage.broken,saved.data.car.broken??0);assert.deepEqual(s.vehicle_damage.blows,saved.data.car.blows??[]);assert(!s.buses.active&&s.buses.runtime.boardings===0);const xy=proj4('EPSG:4326',projection(index),[saved.data.lon,saved.data.lat]);assert(Math.hypot(s.game.car.x-xy[0],s.game.car.y-xy[1])<.003);return s;}assert(!s.game.driving&&!s.game.boarding.play);assert.equal(s.progress.money,evidence.expected_money);assert.equal(s.progress.clock,saved.data.clock);assert.equal(s.police.arrest?.active??false,false);assert.equal(s.police.runtime?.heat??0,0);assert.equal(s.police.body_presence.original,true,'whole-scene Source startup stock must be newly constructed');assert(!s.buses.active&&s.buses.runtime.boardings===0);const xy=proj4('EPSG:4326',projection(index),[saved.data.lon,saved.data.lat]);assert(Math.hypot(s.game.walker.x-xy[0],s.game.walker.y-xy[1])<.003);return s;}
  async function menuLoad(){let s=await call({op:'pause_menu',action:'toggle'});for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');
    for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;n++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);const epoch=s.pause_menu.scene_epoch;
    await call({op:'saved_games',action:'activate'});s=await call({op:'status'});assert(s.saved_games.state.confirming&&!s.restoring);await call({op:'saved_games',action:'activate'});s=await fresh(await ready('bus-menu-reloaded'));assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(hash(read(savePath(profile,'auto'),1024*1024)),saved.sha256);return s;
  }
  try{await lease.take();deadline=Date.now()+600000;let s=await start(seedSlot,'genuine-cold-foot');assert.equal(s.progress.clock,seed.clock);assert(Math.hypot(s.game.walker.x-initial[0],s.game.walker.y-initial[1])<.003);
    evidence=await observeBus({call,step,mark,shot,pauseResume:recover,onPlatform:async()=>{if(stopCache)stopReceipt=await observeStopBankAt176({call,step,mark,shot});if(waitingOn)waitingReceipt=await observeStopWaitingAt176({call,step,mark,shot});},recordWalkRoute:r=>record(walks,'walk',r),onBoarded:driving?context=>observeBusDriving({call,step,mark,shot,recordRoute:r=>record(directions,'drive',r),onOwnedSave:async s=>{saved=await save({owned:true,expectedMoney:s.progress.money});}},context):null});
    if(stopReceipt){
      // Takeover uses the next genuine road lookahead, only74m from this
      // platform in the actual176 route. Its same-key stop images legitimately
      // remain resident. The passenger ride owns the separate far-retirement check.
      if(driving){const bank=stopBankSnapshot(last);assert(bank?.runtime.ready);assert(bank.runtime.status.uploads>=stopReceipt.uploads);}
      else assertStopBankRetired(last,stopReceipt);
    }
    if(!driving)saved=await save();assert(saved);await menuLoad();await shot('bus-source-menu-third','third');await retire();s=await fresh(await start(saved.slot,'bus-fresh-source-resume'));const eye=await shot('bus-fresh-eye','eye');if(driving)busDriverEye(eye);await shot('bus-fresh-top','overhead');await retire();passed=true;
  }catch(e){error=e;}finally{try{
    for(const a of runs)clearTimeout(a.timer);if(child&&!child.exited){if(child.confirmed)try{await send({op:'shutdown'},child.port);}catch{}await Promise.race([child.done,sleep(3000)]);if(!child.exited){child.process.kill();await Promise.race([child.done,sleep(3000)]);}}
    for(const a of runs)if(a.exited)a.cleanup??={exited:true,exit:a.exit??null};
    try{assert.equal(hash(read(savePath(seedProfile,seedSlot),1024*1024)),seedHash);assert.equal(hash(read(savePath(profile,seedSlot),1024*1024)),seedHash);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);assert.equal(hash(read(busCache,64*1024*1024)),busHash);
      if(stopInput){assert.equal(hash(read(join(stopCache,'stop-bank-v2.json'),8*1024*1024)),stopInput.metadata_sha256);assert.equal(statSync(join(stopCache,'stop-images-v2.bin')).size,stopInput.compressed_bytes);}
      if(saved)assert.equal(hash(read(savePath(profile,saved.slot),1024*1024)),saved.sha256);for(const [p,h]of Object.entries(sourceHashes))assert.equal(hash(read(join(root,p),1024*1024)),h);for(const [p,b]of Object.entries(inputs))assert.equal(hash(read(join(data,p),4*1024*1024)),b.sha256);
    }catch(e){error??=e;passed=false;}passed=passed&&!error&&!interrupted&&runs.length===2&&runs.every(a=>a.exited);for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace});
    json(join(out,'result.json'),{rapier_r2_local:rapier,bus_driving:driving,passed,completed:!!evidence?.completed,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,patched_seed_fields:[],binary,binary_sha256:binaryHash,data,data_inputs:inputs,source_hashes:sourceHashes,save_source_sha256:validator.sha256,initial_local:initial,near_cache:near,near_sha256:nearHash,bus:evidence,bus_cache:busCache,bus_cache_sha256:busHash,stop_bank:stopInput,stop_receipt:stopReceipt,stop_waiting:waitingReceipt,saved,directions,walk_directions:walks,fixed_steps:fixed.stats,captures,trace,runs:runs.map(a=>({number:a.number,pid:a.process.pid,args:a.args,cleanup:a.cleanup??null,timeout:!!a.timeout})),error:error?.stack??null});
  }finally{for(const s of signals)process.removeListener(s,interrupt);lease.out();}}
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`Passed ordinary Source bus passenger lifecycle: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){assert.equal(process.argv.length,3);selfTest();stopBankSelfTest();stopWaitingSelfTest();console.log('Bus actual-service/ride observer contracts passed (no game/device).');}else await main(process.argv.slice(2));}
