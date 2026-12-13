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
import {metro,heldBody} from './rust-metro-check.mjs';
import {observeInspector,inspector,selfTest} from './rust-inspector-check.mjs';
const root=resolve(import.meta.dirname,'..'),hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),key=id=>`${id?.slot}:${id?.generation}`;
const savePath=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,value){const raw=JSON.stringify(value,null,2);assert(Buffer.byteLength(raw)<=16*1024*1024,'evidence bound');writeFileSync(p,raw);}
export async function main(argv){
  assert(argv.every(a=>a==='--rapier-r2'||/^--(?:binary|data|near-traffic-cache|seed-profile|seed-slot|foot-checkpoint|inspect-action)=.+$/.test(a)),'unsupported Metro option; this is silent fixed1/60 correctness');
  const option=k=>argv.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);
  assert(['run','pay','report','escalate'].includes(option('inspect-action')??'run'),'inspect-action must be run, pay, report or escalate');
  const rapier=argv.includes('--rapier-r2');assert(!['report','escalate'].includes(option('inspect-action'))||rapier,'new escalation acceptance requires the actual R2 backend');
  assert(option('near-traffic-cache'),'--near-traffic-cache=FILE required');
  const data=resolve(root,option('data')??'public/data/praha_now'),indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
  const checkpointDir=option('foot-checkpoint')?resolve(root,option('foot-checkpoint')):null;
  assert(!checkpointDir||(!option('seed-profile')&&!option('seed-slot')),'checkpoint owns its original profile and auto slot');
  const seedProfile=checkpointDir?join(checkpointDir,'profile'):resolve(root,option('seed-profile')??'docs/evidence/rust-map-seed/1796120036036-47364/profile'),seedSlot=checkpointDir?'auto':option('seed-slot')??'hand:1796120040582';assert(seedSlot==='auto'||/^hand:\d+$/.test(seedSlot));
  const seedRaw=read(savePath(seedProfile,seedSlot),1024*1024),seed=JSON.parse(seedRaw),initial=checkSeed(seed,index),seedHash=hash(seedRaw),validator=await sourceValidator();assert(validator.upgrade(seed));
  let approachCheckpoint=null;
  if(checkpointDir){
    // Reuse a genuine save produced by the failed owned approach, never edit or
    // promote its receipt. This downstream run separately restores its own car.
    const receiptRaw=read(join(checkpointDir,'result.json'),4*1024*1024),lastRaw=read(join(checkpointDir,'last.json'),4*1024*1024),receipt=JSON.parse(receiptRaw),prior=JSON.parse(lastRaw).last;
    assert.equal(receipt.error?.split('\n')[0],'AssertionError [ERR_ASSERTION]: actual retained entrance placements absent');
    assert.equal(receipt.passed,false);assert.equal(receipt.seed_sha256,'8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd');
    assert(receipt.runs.length===1&&receipt.runs[0].cleanup?.exited&&receipt.runs[0].cleanup.exit.code===0);
    const legs=receipt.trace.filter(t=>/^metro-road-\d+$/.test(t.label));assert.equal(legs.length,14);
    for(let i=0;i<legs.length;i++){assert.equal(legs[i].label,`metro-road-${i}`);assert(legs[i].metro_approach.cursor.corridor);assert(Math.hypot(legs[i].game.car.vx,legs[i].game.car.vy)<.1);}
    assert(!prior.game.driving&&!prior.game.boarding.play&&prior.ground_ready&&!prior.blocked&&seed.car===null&&!prior.metro_trip.active);
    assert(Math.hypot(initial[0]-prior.game.walker.x,initial[1]-prior.game.walker.y)<.003,'checkpoint save is not the actual owned foot exit');
    assert(Math.hypot(initial[0]+4022,initial[1]-3466.9)<100,'checkpoint is not near the genuine entrance');
    assert.equal(seed.clock,prior.progress.clock);assert.equal(seed.money,prior.progress.money);
    for(const [name,input]of Object.entries(receipt.data_inputs))assert.equal(hash(read(join(data,name),4*1024*1024)),input.sha256);
    approachCheckpoint={directory:checkpointDir,receipt_sha256:hash(receiptRaw),last_sha256:hash(lastRaw),source_save_sha256:seedHash,source_slot:'auto',original_receipt_passed:false,actual_road_legs:legs.length,restores_new_logical_scene:true};
  }else assert.equal(seedHash,'8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd','this ordinary demo uses the unchanged genuine Praha foot seed');
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024)),near=resolve(root,option('near-traffic-cache')),nearHash=hash(read(near,32*1024*1024));
  const inputs=Object.fromEntries(['index.json','metro.json','footfall.json','footfall.png','lines.json','signals.json'].map(n=>{const b=read(join(data,n),4*1024*1024);return[n,{bytes:b.length,sha256:hash(b)}];}));
  const sourceHashes=Object.fromEntries(['src/inspector.ts','src/police.ts','src/metro.ts','src/underground.ts','src/money.ts','src/main.ts','src/satnav.ts','src/network.ts','src/roadLevels.ts','src/pathfinding.ts','src/assist.ts','scripts/rust-inspector-smoke.mjs','scripts/rust-inspector-check.mjs','scripts/rust-metro-trip-smoke.mjs','scripts/rust-metro-check.mjs','scripts/rust-courier-walk.mjs','scripts/rust-tour-check.mjs','scripts/rust-fixed-steps.mjs','scripts/rust-control.mjs','scripts/game-lock.mjs'].map(p=>[p,hash(read(join(root,p),1024*1024))]));
  const out=join(root,'docs/evidence/rust-inspector-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);writeFileSync(savePath(profile,seedSlot),seedRaw,{flag:'wx'});
  const runs=[],trace=[],captures=[],directions=[],walks=[];let child,last,error,deadline,interrupted=false,passed=false,evidence,saved;
  const signals=['SIGINT','SIGTERM','SIGHUP'],prior=new Map(signals.map(s=>[s,process.listeners(s)]));const lease=await checkIn('bench','Exclusive native natural Metro inspector correctness');
  for(const s of signals)for(const l of process.listeners(s))if(!prior.get(s).includes(l))process.removeListener(s,l);
  const interrupt=()=>{interrupted=true;child?.process.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive game lock; no game started'});lease.out();process.exit(130);}};for(const s of signals)process.on(s,interrupt);
  function bound(){assert(!interrupted&&Date.now()<deadline,'whole Metro observer deadline/interruption');assert(!child?.overflow,'bounded native log exceeded');}
  async function call(command){bound();assert(child?.confirmed&&!child.exited,'only confirmed owned child may receive commands');const s=await send(command,child.port);if(s.game)last=s;return s;}
  function valid(s){bound();assert.equal(s.handling,'physical');if(rapier){assert(s.physics?.compiled&&s.physics.requested&&s.physics.r2_requested,'actual R2 backend required');assert(!s.physics.error&&!s.physics.scene?.fault&&!s.physics.io?.upgrade?.error,'actual R2 fault');}if(!s.metro_trip?.active)assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'actual player support unavailable');assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.presentation_error,null);assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(s.police){assert.equal(s.police.error,null);assert.equal(s.police.gpu_error,null);if(s.police.runtime)assert.equal(s.police.runtime.fault,null);if(s.police.inspector)assert.equal(s.police.inspector.fault,null);}
    if(s.motion)assert.equal(s.motion.fault,null);if(s.traffic?.state)assert.equal(s.traffic.state.fault,null);if(s.crowd?.state)assert.equal(s.crowd.state.fault,null);
    if(s.metro_trip){assert.equal(s.metro_trip.fault,null);assert.equal(s.metro_trip.error,null);assert.equal(s.metro_trip.gpu_error,null);}return s;}
  function mark(label,s=last){assert(trace.length<96,'bounded Metro trace');trace.push({label,run:child?.number,game:s.game,progress:s.progress,player_vehicle:s.player_vehicle,metro_trip:s.metro_trip,police:s.police,graphics:s.graphics,metro_approach:s.metro_approach,metro_admission:s.metro_admission,courier_walk:s.courier_walk});}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  async function ready(label,generation=-1){const until=Date.now()+90000;while(Date.now()<until){assert(!child.exited,child.log);const s=await call({op:'status'});assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&s.graphics.generation>generation&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy){valid(s);mark(label,s);return s;}await sleep(30);
  }throw Error(`owned readiness timeout: ${label}`);}
  async function start(slot,label){bound();assert(!child);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
    if(runs.length===0)assert.equal(hash(read(savePath(profile,seedSlot),1024*1024)),seedHash,'initial copied seed changed before native launch');
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=[...(rapier?['--rapier-r1','--rapier-r2']:[]),'--stream','--traffic','--crowd','--cycles','--police','--near-traffic-cache',near,'--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--data',data,'--assets',join(root,'public'),'--save-dir',profile,'--resume',slot,'--test-port',String(port),'--width','960','--height','640'];
    const process=spawn(binary,args,{cwd:root,windowsHide:true,env:{...globalThis.process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}}),a=child={process,args,port,number:runs.length,exited:false,confirmed:false,log:''};runs.push(a);
    a.done=new Promise(r=>{process.once('error',e=>{a.exited=true;r({error:String(e)});});process.once('exit',(code,signal)=>{a.exited=true;a.exit={code,signal};r(a.exit);});});
    for(const stream of [process.stdout,process.stderr])stream.on('data',b=>{if(Buffer.byteLength(a.log)+b.length>4*1024*1024){a.overflow=true;process.kill();}else a.log+=b;});a.timer=setTimeout(()=>{a.timeout=true;process.kill();},480000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(confirmsPort(a.log,port)){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned JSON port not confirmed');return ready(label);
  }
  async function retire(){const a=child;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'ordinary quit/final-save timeout');assert.equal((await a.done).code,0,a.log);assert(!a.timeout&&!/panicked|uncaptured GPU error/i.test(a.log));clearTimeout(a.timer);a.cleanup={exited:true,exit:a.exit};child=null;}
  async function shot(label,view,{yaw=0,pitch=0,settle=24,retainOrbit=false}={}){if(!last.metro_trip?.active){await call({op:'view',view});if(!retainOrbit)await call({op:'orbit',yaw,pitch});}if(settle)await step({handbrake:last.game.driving},settle);
    const s=await call({op:'capture',path:join(out,`${label}.png`)}),draw=JSON.parse(read(join(out,`${label}.json`),4*1024*1024));valid(s);assert.deepEqual(draw.game,s.game);assert.equal(draw.capture_samples,acceptedRenderSamples(draw));assert.equal(acceptedRenderSamples(s),draw.capture_samples);assert(draw.capture_draw);assert(read(join(out,`${label}.png`),8*1024*1024).length>1000);
    assert.deepEqual(draw.metro_trip,s.metro_trip,'capture omitted/changed actual Metro owner');assert.deepEqual(draw.police.inspector,s.police.inspector);captures.push({label,view,camera:s.camera,metro_trip:s.metro_trip,inspector:s.police.inspector,draw:draw.capture_draw});mark(label,s);return s;}
  function record(list,prefix,reply){assert(list.length<256);const raw=JSON.stringify(reply);assert(Buffer.byteLength(raw)<=2*1024*1024);const file=`${prefix}-${list.length}.json`;writeFileSync(join(out,file),raw,{flag:'wx'});const r={file,bytes:Buffer.byteLength(raw),sha256:hash(raw),...routeSummary(reply)};list.push(r);return r;}
  async function recover(s){s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held=structuredClone({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,inspector:inspector(s)});
    const check=s=>assert.deepEqual({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,inspector:inspector(s)},held,'pause/recovery changed actual inspector/Clock/body/Wallet');
    s=await step({},120);check(s);const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('inspector-paused-device-recreated',generation);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');check(s);await shot('inspector-paused-recovered','third',{settle:0});check(last);s=await call({op:'pause_menu',action:'close'});mark('inspector-pause-gpu-same-owner',s);return s;}
  async function save(){let s=await call({op:'status'});assert(!s.game.driving);const until=Date.now()+15000;while(s.save.busy&&Date.now()<until){await sleep(30);s=await call({op:'status'});}const before=s.save.completed;await call({op:'save'});
    do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>before)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>before&&/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!==seedSlot);
    const raw=read(savePath(profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data&&data.car===null);assert.equal(data.money,evidence.expected_money);assert.equal(data.clock,s.progress.clock);
    const xy=proj4('EPSG:4326',projection(index),[data.lon,data.lat]);assert(Math.hypot(xy[0]-s.game.walker.x,xy[1]-s.game.walker.y)<.003,'source foot save changed geography');assert(data.ticket==null,'fare evasion invented a paid ticket');for(const n of ['metro','metro_trip','trip','inspector','owed'])assert(!Object.hasOwn(data,n),'transient Metro leaked into source save');return{slot:s.save.last_slot,data,sha256:hash(raw)};
  }
  async function fresh(s){assert(!s.game.driving&&!s.game.boarding.play);assert.equal(s.progress.money,evidence.expected_money);assert.equal(s.progress.clock,saved.data.clock);assert(!s.metro_trip.active&&s.metro_trip.trip===null,'transient trip leaked across Source load');if(s.police?.inspector){assert.equal(inspector(s).phase,'off');assert.equal(inspector(s).person,null);assert.equal(inspector(s).owed,0);}assert.equal(saved.data.heat,evidence.branch==='delayed-report'?evidence.report.heat:0);if(s.police.runtime)assert.equal(s.police.runtime.heat,saved.data.heat);const xy=proj4('EPSG:4326',projection(index),[saved.data.lon,saved.data.lat]);assert(Math.hypot(s.game.walker.x-xy[0],s.game.walker.y-xy[1])<.003);return s;}
  async function freshOwners(s){for(let n=0;n<600&&!(s.police?.initialized&&s.police?.gpu_ready&&s.police?.inspector);n++)s=await step({},1);const i=inspector(s);assert.equal(i.phase,'off');assert.equal(i.person,null);assert.equal(i.owed,0);assert.equal(s.police.runtime.heat,saved.data.heat);return s;}
  async function menuLoad(){let s=await call({op:'pause_menu',action:'toggle'});for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');
    for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;n++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);const epoch=s.pause_menu.scene_epoch;
    await call({op:'saved_games',action:'activate'});s=await call({op:'status'});assert(s.saved_games.state.confirming&&!s.restoring);await call({op:'saved_games',action:'activate'});s=await fresh(await ready('metro-menu-reloaded'));assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(hash(read(savePath(profile,'auto'),1024*1024)),saved.sha256);return s;
  }
  try{await lease.take();deadline=Date.now()+600000;let s=await start(seedSlot,'genuine-cold-foot');assert.equal(s.progress.clock,seed.clock);assert(Math.hypot(s.game.walker.x-initial[0],s.game.walker.y-initial[1])<.003);
    evidence=await observeInspector({call,step,mark,shot,recover,recordRoute:r=>record(directions,'drive',r),recordWalkRoute:r=>record(walks,'walk',r)},{data,index,approachCheckpoint,action:option('inspect-action')??'run'});
    saved=await save();await menuLoad();await freshOwners(await call({op:'status'}));await shot('inspector-source-menu-third','third');await retire();s=await fresh(await start(saved.slot,'metro-fresh-source-resume'));await freshOwners(s);await shot('inspector-fresh-eye','eye');await shot('inspector-fresh-top','overhead');await retire();passed=true;
  }catch(e){error=e;}finally{try{
    for(const a of runs)clearTimeout(a.timer);if(child&&!child.exited){if(child.confirmed)try{await send({op:'shutdown'},child.port);}catch{}await Promise.race([child.done,sleep(3000)]);if(!child.exited){child.process.kill();await Promise.race([child.done,sleep(3000)]);}}
    for(const a of runs)if(a.exited)a.cleanup??={exited:true,exit:a.exit??null};
    try{assert.equal(hash(read(savePath(seedProfile,seedSlot),1024*1024)),seedHash);if(seedSlot!=='auto')assert.equal(hash(read(savePath(profile,seedSlot),1024*1024)),seedHash);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
      if(saved)assert.equal(hash(read(savePath(profile,saved.slot),1024*1024)),saved.sha256);for(const [p,h]of Object.entries(sourceHashes))assert.equal(hash(read(join(root,p),1024*1024)),h);for(const [p,b]of Object.entries(inputs))assert.equal(hash(read(join(data,p),4*1024*1024)),b.sha256);
    }catch(e){error??=e;passed=false;}passed=passed&&!error&&!interrupted&&runs.length===2&&runs.every(a=>a.exited);for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace});
    json(join(out,'result.json'),{passed,completed:!!evidence?.completed,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,patched_seed_fields:[],approach_checkpoint:approachCheckpoint,original_road_approach_replayed:!approachCheckpoint,binary,binary_sha256:binaryHash,data,data_inputs:inputs,source_hashes:sourceHashes,save_source_sha256:validator.sha256,initial_local:initial,near_cache:near,near_sha256:nearHash,inspector:evidence,saved,directions,walk_directions:walks,fixed_steps:fixed.stats,captures,trace,runs:runs.map(a=>({number:a.number,pid:a.process.pid,args:a.args,cleanup:a.cleanup??null,timeout:!!a.timeout})),error:error?.stack??null});
  }finally{for(const s of signals)process.removeListener(s,interrupt);lease.out();}}
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`Passed actual natural Metro inspector/Wallet: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){assert.equal(process.argv.length,3);await selfTest();console.log('Inspector observer actual-owner/status contracts passed (no game/device).');}else await main(process.argv.slice(2));}
