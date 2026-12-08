// Real native/GPU execution is owned by Root. --self-test launches nothing.
import assert from 'node:assert/strict';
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
import {observeBoats,selfTest,BOAT_START,bankCheckpoint} from './rust-boat-check.mjs';
import {checkStock,sourceRestoreData} from './rust-ferry-check.mjs';
import {riverPicture} from './rust-post-check.mjs';
import {acceptedRenderSamples,sourceGpuProfile} from './rust-first-person-check.mjs';
import {authoredRouteTrees} from './rust-rapier-underpass-tree-walk.mjs';
import {linkedNewStart,linkedStartArguments,startupStockPlan,checkStartupInputs,validateNewFoot} from './rust-startup-stock-check.mjs';
const heldBody=car=>{const {door,...body}=car;return body;};
const root=resolve(import.meta.dirname,'..'),hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const savePath=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,value){const raw=JSON.stringify(value,null,2);assert(Buffer.byteLength(raw)<=16*1024*1024,'evidence bound');writeFileSync(p,raw);}
export function boatPictureHold(s){
 const p=s.physics;assert(!s.error&&!s.failure&&!p?.error&&!p?.scene?.fault&&!s.tile_errors?.length,'boat picture owner fault');
 assert(!s.boat?.error&&!s.boat?.gpu_error&&!s.motion?.fault&&!s.traffic?.state?.fault&&!s.crowd?.state?.fault&&!s.police?.error&&!s.police?.gpu_error&&!s.police?.runtime?.fault&&!s.police?.arrest?.fault,'boat picture Source fault');
 if(p?.r2_requested)assert(p.requested&&p.compiled&&p.r2?.active&&p.scene?.epoch===p.epoch&&!p.r2.pending_contacts,'current boat R2 Scene/contact owner');
 return{game:s.game,progress:s.progress,camera:s.camera,device:s.graphics?.generation,epoch:p?.epoch,scene:p?.scene?{epoch:p.scene.epoch,steps:p.scene.steps}:null,body:p?.r2?.body_handle,
  boat:{epoch:s.boat?.epoch,active:s.boat?.active,rider:s.boat?.rider,boats:s.boat?.boats,rng:s.boat?.rng}};
}
export function boatViewSupportReady(s){
 return Boolean(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&!s.restoring&&s.ground_ready&&(s.boat?.active||!s.blocked)&&Number.isFinite(s.ground)&&s.streaming?.required_missing===0&&s.physics?.ready&&(!s.physics.r2_requested||s.physics.r2_ready&&s.physics.r2?.active&&!s.physics.held_source_prefix)&&s.presentation_frame_ready);
}
export function boatCapture(s,draw,label){
  assert.deepEqual(draw.game,s.game);for(const key of ['eye','target','fov','near'])assert.deepEqual(draw.camera?.[key],s.camera?.[key],'drawn boat camera differs: '+key);assert.equal(draw.physics?.epoch,s.physics?.epoch,'drawn boat epoch differs');assert.deepEqual(draw.physics?.scene&&[draw.physics.scene.epoch,draw.physics.scene.steps],s.physics?.scene&&[s.physics.scene.epoch,s.physics.scene.steps],'drawn boat Scene differs');assert.equal(draw.boat?.epoch,s.boat.epoch);assert.equal(draw.boat?.active,s.boat.active);assert.equal(draw.boat?.rng,s.boat.rng);assert(draw.capture_draw,'actual main capture draw receipt required');if(draw.boat?.active)assert(draw.capture_draw.boat_draws>0,'actual occupied boat hulls must reach the main capture');
  const samples=acceptedRenderSamples(draw),memory=sourceGpuProfile(draw.physics?.io?.cpu_admission);
  assert.equal(draw.capture_samples,samples,'capture must use the current accepted Source AA owner');assert.equal(acceptedRenderSamples(s),samples);assert.deepEqual(sourceGpuProfile(s.physics?.io?.cpu_admission),memory);
  assert.equal(draw.boat?.rider,s.boat.rider);assert.deepEqual(draw.boat.boats,s.boat.boats,'capture changed actual boat clock poses');assert(draw.boat.render);
  const r=draw.shared_lighting?.river_mirror,eye=draw.camera?.eye?.[1];assert(r&&Number.isFinite(eye)&&typeof r.water_drawn==='boolean'&&Object.hasOwn(r,'level')&&(r.level===null||Number.isFinite(r.level)),'actual Source river activation inputs required');
  assert(['none','lights','mirror'].includes(r.reflections));assert.equal(r.reflections,draw.settings.graphics.stored.reflections);
  const active=r.reflections!=='none'&&draw.game.view!=='overhead'&&r.owner_ready&&r.renderer_ready&&r.water_drawn&&r.level!==null&&Number.isFinite(r.level)&&eye>=r.level+.08;
  const river=riverPicture(draw,label,{expect:active});return{samples,memory,river,river_active:active};
}
export function boatSeedFoot(s,seed,point){
  assert(!s.restoring&&!s.game.driving&&!s.game.boarding.play&&!s.game.walker.flight&&!s.boat.active,'Source Foot continuation must not restore a passenger association');
  assert(s.ground_ready&&!s.blocked&&s.physics?.ready&&s.physics.r2_ready&&s.physics.scene.steps===0&&s.game.elapsed===0,'cold Source Foot support/Scene required');
  assert.equal(s.progress.clock,seed.clock);assert.equal(s.progress.money,seed.money);assert.equal(s.progress.health,seed.health);if(seed.ticket===null)assert.equal(s.progress.ticket,null);
  checkStock(s);assert.equal(s.startup_stock.context,'saved_foot');assert(Math.hypot(...s.startup_stock.target.map((v,i)=>v-point[i]))<.003,'Source startup target differs from unchanged save');
  const restored=[s.game.walker.x,s.game.walker.y],gap=Math.hypot(...restored.map((v,i)=>v-point[i]));assert(gap<=150.01,'Source water resume exceeds genuine nearestWalkable150m');return{source:point,restored,gap,epoch:s.physics.epoch};
}
export function acceptedSwanSourceTail(receipt,seed,seedHash,indexHash,modelsHash){
 assert(receipt.rapier_r2&&receipt.swan_only&&receipt.saved?.sha256===seedHash,'actual accepted Swan midride Source save required');
 assert.deepEqual(receipt.saved.data,seed,'Source save differs from accepted midride document');
 assert.equal(receipt.data_inputs?.['index.json']?.sha256,indexHash,'accepted Swan map changed');assert.equal(receipt.boat_cache_sha256,modelsHash,'accepted Swan models changed');
 const labels=receipt.trace.map(t=>t.label),exit=receipt.trace.find(t=>t.label==='boat-swan-source-bank-exit');
 for(const label of ['boat-swan-ordinary-departure','boat-pause-gpu-same-owner','boat-swan-ordinary-return'])assert(labels.includes(label),'accepted ordinary Swan prefix absent: '+label);
 assert(exit&&!exit.boat.active&&!exit.game.driving&&!exit.game.walker.flight,'actual accepted Source bank exit required');
 assert.equal(exit.progress.money,seed.money);assert.equal(exit.progress.health,seed.health);assert(exit.progress.clock>=seed.clock);
 assert(seed.car===null&&seed.ticket===null&&!Object.hasOwn(seed,'boat'),'Source document must not persist boat association');
 return{completed:true,scope:'Remaining Source water-save/menu/fresh only; ordinary ride/bank exit accepted separately',expected_money:seed.money,reused_ride:true,live_boating_exercised:false,water_source_save_sha256:seedHash,source_restore_uses_nearest_walkable_150m:true,accepted_exit:{elapsed:exit.game.elapsed,point:[exit.game.walker.x,exit.game.walker.y],clock:exit.progress.clock},performance_qualified:false,audio_output_checked:false};
}
export function stepBudgetArguments(argv){
  const options=argv.filter(a=>a.startsWith('--test-step-budget-ms='));assert(options.length<=1,'one explicit scripted batch budget');
  if(!options.length)return[];const value=Number(options[0].split('=')[1]);
  assert(Number.isInteger(value)&&value>=25&&value<=250,'scripted batch budget25..250ms');
  return['--test-step-budget-ms',String(value)];
}
export async function main(argv){
  assert(argv.every(a=>a==='--rapier-r2'||a==='--swan-only'||a==='--restore-only'||/^--(?:binary|data|near-traffic-cache|boat-model-cache|ferry-model-cache|new-at|seed-profile|seed-slot|restore-proof|test-step-budget-ms)=.+$/.test(a)),'unsupported boat passenger option; this is silent fixed1/60 correctness');
  const budgetArguments=stepBudgetArguments(argv);
  const rapierR2=argv.includes('--rapier-r2'),rapierR1=rapierR2,swanOnly=argv.includes('--swan-only'),restoreOnly=argv.includes('--restore-only');
  const option=k=>argv.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);
  assert(option('near-traffic-cache'),'--near-traffic-cache=FILE required');
  const data=resolve(root,option('data')??'public/data/praha_now'),indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
  const newStart=linkedNewStart(argv,index);assert(!restoreOnly||rapierR2&&swanOnly&&!newStart&&option('seed-profile')&&option('seed-slot')&&option('restore-proof'),'Source restore-only requires genuine accepted midride slot/proof');assert(!option('restore-proof')||restoreOnly,'restore proof belongs only to Source lifecycle tail');assert(!newStart||rapierR2&&swanOnly,'linked new game requires the complete R2 Swan lifecycle');
  const seedProfile=newStart?null:resolve(root,option('seed-profile')??'docs/evidence/rust-map-seed/1796120036036-47364/profile'),sourceSeedSlot=newStart?null:option('seed-slot')??'hand:1796120040582';assert(newStart||/^hand:\d+$/.test(sourceSeedSlot)||(swanOnly&&sourceSeedSlot==='auto'));
  // Saved continuations retain their immutable accepted Source document. A
  // linked New Game starts with an empty profile and the ordinary --at loader.
  const seedSlot=newStart?null:swanOnly&&!restoreOnly?'hand:1796363069926':sourceSeedSlot;
  const sourceSeedRaw=newStart?null:read(savePath(seedProfile,sourceSeedSlot),1024*1024),sourceSeedHash=newStart?null:hash(sourceSeedRaw),validator=await sourceValidator();let seed=newStart?null:validator.upgrade(JSON.parse(sourceSeedRaw));if(!newStart){assert(seed&&seed.car===null);checkSeed(seed,index);}
  const [lon,lat]=proj4(projection(index),'EPSG:4326',BOAT_START);
  if(!newStart&&!swanOnly)seed={...seed,lon,lat,clock:43200,season:338};const seedRaw=newStart?null:swanOnly?sourceSeedRaw:Buffer.from(JSON.stringify(seed)),seedHash=newStart?null:hash(seedRaw),initial=newStart?newStart.point:checkSeed(seed,index);if(seed)assert(validator.upgrade(seed));
  const startupPlan=newStart?await startupStockPlan(data,index,initial):null;let linkedConstructor=null;
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024)),near=resolve(root,option('near-traffic-cache')),nearHash=hash(read(near,32*1024*1024));
  assert(option('boat-model-cache'),'--boat-model-cache=FILE required');const modelCache=resolve(root,option('boat-model-cache')),modelHash=hash(read(modelCache,4*1024*1024));
  assert.equal(read(modelCache,4*1024*1024).subarray(0,8).toString(),'SOPBOAT1');
  assert(option('ferry-model-cache'),'--ferry-model-cache=FILE shared river owner required');const ferryCache=resolve(root,option('ferry-model-cache')),ferryHash=hash(read(ferryCache,4*1024*1024));
  const inputs=Object.fromEntries(['index.json','signals.json','river.json','tiles/53_61.json'].map(n=>{const b=read(join(data,n),4*1024*1024);return[n,{bytes:b.length,sha256:hash(b)}];}));
  const tailProofBytes=restoreOnly?read(resolve(root,option('restore-proof')),16*1024*1024):null,tailReceipt=tailProofBytes?JSON.parse(tailProofBytes):null,tailProof=tailReceipt?acceptedSwanSourceTail(tailReceipt,seed,seedHash,hash(indexRaw),modelHash):null;
  if(tailReceipt){assert.equal(tailReceipt.saved.slot,sourceSeedSlot,'accepted Source slot differs');for(const [path,input]of Object.entries(inputs))assert.equal(tailReceipt.data_inputs?.[path]?.sha256,input.sha256,'accepted Source input changed: '+path);assert.equal(tailReceipt.near_sha256,nearHash);assert.equal(tailReceipt.shared_ferry_sha256,ferryHash);}
  const routeTrees=way=>authoredRouteTrees(index,way,(i,j)=>{const name=`tiles/${i}_${j}.json`,raw=read(join(data,name),512*1024),sha256=hash(raw);if(inputs[name])assert.equal(inputs[name].sha256,sha256,'route tree input changed');else inputs[name]={bytes:raw.length,sha256};return JSON.parse(raw);});
  const sourceHashes=Object.fromEntries(['src/streetQuality.ts','scripts/rust-source-detail-reach.mjs','src/ferries.ts','src/boats.ts','src/people.ts','src/river.ts','rust/crates/sop-core/src/boats.rs','rust/crates/sop-world/src/water_surface.rs','src/save.ts','src/main.ts','scripts/rust-boat-smoke.mjs','scripts/rust-startup-stock-check.mjs','scripts/rust-boat-check.mjs','scripts/rust-first-person-check.mjs','scripts/rust-post-check.mjs','scripts/rust-bus-traffic-walk.mjs','scripts/rust-rapier-underpass-tree-walk.mjs','scripts/rust-courier-walk.mjs','scripts/rust-fixed-steps.mjs','scripts/rust-control.mjs','scripts/game-lock.mjs'].map(p=>[p,hash(read(join(root,p),1024*1024))]));
  const out=join(root,'docs/evidence/rust-boat-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);if(seedRaw)writeFileSync(savePath(profile,seedSlot),seedRaw,{flag:'wx'});
  const runs=[],trace=[],captures=[],directions=[],walks=[];let child,last,error,deadline,interrupted=false,passed=false,evidence,saved,bankSaved,seedRestore=null;
  const signals=['SIGINT','SIGTERM','SIGHUP'],prior=new Map(signals.map(s=>[s,process.listeners(s)]));const lease=await checkIn('bench','Exclusive native ordinary Source pedal/swan boat correctness');
  for(const s of signals)for(const l of process.listeners(s))if(!prior.get(s).includes(l))process.removeListener(s,l);
  const interrupt=()=>{interrupted=true;child?.process.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive game lock; no game started'});lease.out();process.exit(130);}};for(const s of signals)process.on(s,interrupt);
  function bound(){assert(!interrupted&&Date.now()<deadline,'whole boat observer deadline/interruption');assert(!child?.overflow,'bounded native log exceeded');}
  async function call(command){bound();assert(child?.confirmed&&!child.exited,'only confirmed owned child may receive commands');const s=await send(command,child.port);if(s.game&&!s.brief_wait)last=s;return s;}
  function valid(s){bound();assert.equal(s.handling,'physical');assert(s.ground_ready&&(s.boat?.active||!s.blocked)&&Number.isFinite(s.ground),'actual player support unavailable');assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.presentation_error,null);assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(s.motion)assert.equal(s.motion.fault,null);if(s.traffic?.state)assert.equal(s.traffic.state.fault,null);if(s.crowd?.state)assert.equal(s.crowd.state.fault,null);assert(s.police?.requested);if(s.police.runtime)assert.equal(s.police.runtime.fault,null);if(s.police.arrest)assert.equal(s.police.arrest.fault,null);return s;}
  function mark(label,s=last){assert(trace.length<96,'bounded boat trace');trace.push({label,run:child?.number,game:s.game,progress:s.progress,player_vehicle:s.player_vehicle,police:s.police,boat:s.boat,courier_walk:s.courier_walk,boat_quay_refusal:s.boat_quay_refusal,boat_approach:s.boat_approach,graphics:s.graphics});}
  const fixed=fixedStepper({call,validate:valid,fast:true,briefWhenWaiting:true}),step=fixed.step;
  async function ready(label,generation=-1,picture=null){const until=Date.now()+90000;while(Date.now()<until){assert(!child.exited,child.log);const s=await call({op:'status'});assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));assert(!s.police?.error&&!s.police?.gpu_error,JSON.stringify(s.police));if(picture)try{assert.deepEqual(boatPictureHold(s),picture,'read-only boat view support changed Game/boat/Clock/Scene/camera/device');}catch(error){json(join(out,label+'-rejected-status.json'),s);throw error;}
    // Resources prepare on render/event turns. Optional distant scenery is
    // allowed to remain budget-refused; actual support/readiness is mandatory.
    assert(!s.boat?.error&&!s.boat?.gpu_error ,JSON.stringify(s.boat));
    if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&s.police?.assets_ready&&s.police.gpu_ready&&s.graphics.generation>generation&&!s.restoring&&s.ground_ready&&(picture||!s.streaming.pending_jobs)&&s.streaming.required_missing===0&&(!picture||boatViewSupportReady(s))&&(!newStart||s.physics?.r2_ready)&&!s.save.busy){valid(s);if(s.boat?.ready&&s.boat.render){assert.equal(s.boat.profile,'actual_source_boats');if(picture)json(join(out,label+'-status.json'),s);mark(label,s);return s;}}await sleep(30);
  }throw Error(`owned readiness timeout: ${label}`);}
  async function start(slot,label){bound();assert(!child);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=[...(rapierR1?['--rapier-r1']:[]),...(rapierR2?['--rapier-r2']:[]),'--stream','--traffic','--crowd','--cycles','--police','--boats','--ferries','--ferry-model-cache',ferryCache,'--boat-model-cache',modelCache,'--near-traffic-cache',near,'--source-atmosphere','--scripted','--mute','--test-render-hz','5',...budgetArguments,'--diagnostics','basic','--data',data,'--assets',join(root,'public'),'--save-dir',profile,...linkedStartArguments(slot,newStart),'--test-port',String(port),'--width','960','--height','640'];
    const process=spawn(binary,args,{cwd:root,windowsHide:true,env:{...globalThis.process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}}),a=child={process,args,port,number:runs.length,exited:false,confirmed:false,log:''};runs.push(a);
    a.done=new Promise(r=>{process.once('error',e=>{a.exited=true;r({error:String(e)});});process.once('exit',(code,signal)=>{a.exited=true;a.exit={code,signal};r(a.exit);});});
    for(const stream of [process.stdout,process.stderr])stream.on('data',b=>{if(Buffer.byteLength(a.log)+b.length>4*1024*1024){a.overflow=true;process.kill();}else a.log+=b;});a.timer=setTimeout(()=>{a.timeout=true;process.kill();},480000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(confirmsPort(a.log,port)){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned JSON port not confirmed');return ready(label);
  }
  async function retire(){const a=child;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'ordinary quit/final-save timeout');assert.equal((await a.done).code,0,a.log);assert(!a.timeout&&!/panicked|uncaptured GPU error/i.test(a.log));clearTimeout(a.timer);a.cleanup={exited:true,exit:a.exit};child=null;}
  async function shot(label,view,{yaw=0,pitch=0,run=false}={}){await call({op:'view',view});await call({op:'orbit',yaw,pitch});await step({handbrake:last.game.driving,run},24);
    const before=await call({op:'status'});json(join(out,label+'-pre-view-status.json'),before);const held=boatPictureHold(before);
    await ready(label+'-current-view-support',-1,held);
    const captured=await call({op:'capture',path:join(out,label+'.png')});json(join(out,label+'-capture-reply.json'),captured);
    const draw=JSON.parse(read(join(out,label+'.json'),4*1024*1024));assert.deepEqual(boatPictureHold(captured),held,'Capture changed the actual boat/view owner');
    const picture=boatCapture(captured,draw,label),publicationPending=!boatViewSupportReady(captured);
    const s=publicationPending?await ready(label+'-post-capture-support',-1,held):captured;valid(s);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);
    captures.push({label,view,camera:captured.camera,draw:draw.capture_draw,...picture,view_support:{pre_capture_ready:true,capture_reply_ready:!publicationPending,post_capture_publication_join:publicationPending,capture_reply:label+'-capture-reply.json',ready_status:publicationPending?label+'-post-capture-support-status.json':label+'-capture-reply.json',held}});mark(label,s);return s;}

  function record(list,prefix,reply){assert(list.length<256);const raw=JSON.stringify(reply);assert(Buffer.byteLength(raw)<=2*1024*1024);const file=`${prefix}-${list.length}.json`;writeFileSync(join(out,file),raw,{flag:'wx'});const r={file,bytes:Buffer.byteLength(raw),sha256:hash(raw),...routeSummary(reply)};list.push(r);return r;}
  async function recover(s){const state=s=>({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,ride:s.boat.rider,boats:s.boat.boats,rng:s.boat.rng});const held=structuredClone(state(s));s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const check=s=>assert.deepEqual(state(s),held,'pause/recovery changed actual boat/deck/Clock/Wallet');s=await step({},120);check(s);const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('boat-paused-device-recreated',generation);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');check(s);await shot('boat-paused-recovered','overhead');check(last);s=await call({op:'pause_menu',action:'close'});mark('boat-pause-gpu-same-owner',s);return s;}
  async function save(expectedMoney,{land=null}={}){let s=await call({op:'status'});assert(!s.game.driving);const until=Date.now()+15000;while(s.save.busy&&Date.now()<until){await sleep(30);s=await call({op:'status'});}const before=s.save.completed;await call({op:'save'});
    do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>before)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>before&&/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!==seedSlot);
    const raw=read(savePath(profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data&&data.car===null);assert.equal(data.money,expectedMoney);assert.equal(data.clock,s.progress.clock);
    const xy=proj4('EPSG:4326',projection(index),[data.lon,data.lat]);assert(Math.hypot(xy[0]-s.game.walker.x,xy[1]-s.game.walker.y)<.003,'source foot save changed geography');assert.equal(data.heat,0);assert(!Object.hasOwn(data,'boat')&&!Object.hasOwn(data,'ferries'),'Source saves do not persist a passenger association');const surface=await call({op:'surface',x:s.game.walker.x,y:s.game.walker.y});if(land){assert(!s.boat.active&&s.boat.near===land.id,'land checkpoint must precede E');assert.deepEqual([s.game.walker.x,s.game.walker.y],land.point);assert.equal(s.physics.epoch,land.epoch);assert.equal(s.physics.scene.steps,land.scene_step);assert.equal(s.progress.health,land.health);assert.equal(s.progress.clock,land.clock);assert(surface.ready&&surface.water===false&&surface.cell!==255,'saved genuine land geography');}else{assert(s.boat.active,'save during actual crossing');assert(surface.ready&&surface.water===true,'saved actual water geography');}assert(!Object.hasOwn(data,'confiscated'),'transient absence leaked into Source schema');return{slot:s.save.last_slot,data,sha256:hash(raw)};
  }
  async function saveBank({money,id,bank}){
    assert(!bankSaved);const s=await step({},1),w=s.game.walker,probes=[];
    for(const a of [[0,0],[1,0],[-1,0],[0,1],[0,-1]]){const point=[w.x+a[0],w.y+a[1]],surface=await call({op:'surface',x:point[0],y:point[1],level:0});probes.push({point,surface});}
    const proof=bankCheckpoint(s,id,bank,probes),document=await save(money,{land:proof});
    bankSaved={...document,...proof,continuation_fit:proof.source_nearest_walkable_ring0?'same-point Source ring0 authenticated; cold/device continuation still pending':'unfit for assumed same-bank continuation; Source nearestWalkable may relocate'};
    json(join(out,'bank-checkpoint.json'),{profile,...bankSaved});mark('boat-swan-genuine-land-save-before-E',await call({op:'status'}));
  }
  async function fresh(s){assert(!s.game.driving&&!s.game.boarding.play&&!s.boat.active);assert.equal(s.progress.money,evidence.expected_money);assert.equal(s.progress.clock,saved.data.clock);assert.equal(s.police.arrest?.active??false,false);assert.equal(s.police.runtime?.heat??0,0);checkStock(s);const xy=proj4('EPSG:4326',projection(index),[saved.data.lon,saved.data.lat]);assert(Math.hypot(s.game.walker.x-xy[0],s.game.walker.y-xy[1])<=150.01,'Source water resume must use genuine150m nearestWalkable');const ground=await call({op:'surface',x:s.game.walker.x,y:s.game.walker.y});assert(ground.ready&&ground.water===false&&!s.blocked,'Source restore must land on real bank');return s;}
  async function menuLoad(){let s=await call({op:'pause_menu',action:'toggle'});for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');
    for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;n++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);const epoch=s.pause_menu.scene_epoch;
    await call({op:'saved_games',action:'activate'});s=await call({op:'status'});assert(s.saved_games.state.confirming&&!s.restoring);await call({op:'saved_games',action:'activate'});s=await fresh(await ready('boat-menu-reloaded'));assert.equal(s.pause_menu.scene_epoch,epoch+1);const auto=validator.upgrade(JSON.parse(read(savePath(profile,'auto'),1024*1024)));sourceRestoreData(auto,saved.data);return s;
  }
  try{await lease.take();deadline=Date.now()+600000;let s=await start(seedSlot,'genuine-cold-foot');if(newStart){checkStartupInputs(startupPlan,data);linkedConstructor=validateNewFoot(s,startupPlan);}else if(swanOnly){seedRestore=boatSeedFoot(s,seed,initial);const floor=await call({op:'surface',x:s.game.walker.x,y:s.game.walker.y});assert(floor.ready&&floor.water===false&&floor.cell!==255&&Number.isFinite(floor.height),'Source water resume must choose genuine dry support');}else{assert.equal(s.progress.clock,seed.clock);assert(Math.hypot(s.game.walker.x-initial[0],s.game.walker.y-initial[1])<.003);}
    if(restoreOnly){saved={slot:seedSlot,data:seed,sha256:seedHash};evidence=tailProof;mark('actual-Source-water-save-dry-Foot-restore',s);}
    else evidence=await observeBoats({call,step,mark,shot,pauseResume:recover,saveBankCheckpoint:saveBank,saveMidRide:async money=>{assert(!saved);saved=await save(money);},recordWalkRoute:r=>record(walks,'walk',r),routeTrees,kinds:swanOnly?['swan']:['pedal','swan']});
    assert(saved);await menuLoad();await shot('boat-source-menu-third','third');await retire();s=await fresh(await start(saved.slot,'boat-fresh-source-resume'));await shot('boat-fresh-eye','eye');await shot('boat-fresh-top','overhead');await retire();
    // Each capture proves its actual Source river activation and draw agreement;
    // Auto may legitimately accept water=false and leave the plane inactive.
    evidence.river_reflection_qualified=captures.some(c=>c.river.passes===1&&c.river.boats>0);passed=true;
  }catch(e){error=e;if(child?.confirmed&&!child.exited)try{await call({op:'status'});}catch{/* Keep the original error and last full owner picture. */}}finally{try{
    for(const a of runs)clearTimeout(a.timer);if(child&&!child.exited){if(child.confirmed)try{await send({op:'shutdown'},child.port);}catch{}await Promise.race([child.done,sleep(3000)]);if(!child.exited){child.process.kill();await Promise.race([child.done,sleep(3000)]);}}
    for(const a of runs)if(a.exited)a.cleanup??={exited:true,exit:a.exit??null};
    try{if(tailProofBytes)assert.equal(hash(read(resolve(root,option('restore-proof')),16*1024*1024)),hash(tailProofBytes),'accepted prefix receipt changed');if(startupPlan)checkStartupInputs(startupPlan,data);if(seedRaw){assert.equal(hash(read(savePath(seedProfile,sourceSeedSlot),1024*1024)),sourceSeedHash);assert.equal(hash(read(savePath(profile,seedSlot),1024*1024)),seedHash);}assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);assert.equal(hash(read(modelCache,4*1024*1024)),modelHash);assert.equal(hash(read(ferryCache,4*1024*1024)),ferryHash);
      if(bankSaved)assert.equal(hash(read(savePath(profile,bankSaved.slot),1024*1024)),bankSaved.sha256);if(saved)assert.equal(hash(read(savePath(profile,saved.slot),1024*1024)),saved.sha256);for(const [p,h]of Object.entries(sourceHashes))assert.equal(hash(read(join(root,p),1024*1024)),h);for(const [p,b]of Object.entries(inputs))assert.equal(hash(read(join(data,p),4*1024*1024)),b.sha256);
    }catch(e){error??=e;passed=false;}passed=passed&&!error&&!interrupted&&runs.length===2&&runs.every(a=>a.exited);for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace});
    json(join(out,'result.json'),{passed,completed:!!evidence?.completed,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,seed_profile:seedProfile,source_seed_slot:sourceSeedSlot,seed_slot:seedSlot,swan_only:swanOnly,restore_only:restoreOnly,accepted_ride_prefix:tailProofBytes?{path:resolve(root,option('restore-proof')),bytes:tailProofBytes.length,sha256:hash(tailProofBytes),scope:'Accepted R223 ordinary ride/bankexit reused; this run exercises only Source-save/menu/fresh'}:null,seed_sha256:seedHash,source_seed_sha256:sourceSeedHash,patched_seed_fields:newStart||swanOnly?[]:['lon','lat','clock','season'],new_game:!!newStart,new_at:newStart?.point??null,linked_constructor:linkedConstructor,startup_plan:startupPlan,seed_restore:seedRestore,binary,binary_sha256:binaryHash,data,data_inputs:inputs,source_hashes:sourceHashes,save_source_sha256:validator.sha256,initial_local:initial,near_cache:near,near_sha256:nearHash,boat:evidence,rapier_r1:rapierR1,rapier_r2:rapierR2,boat_cache:modelCache,boat_cache_sha256:modelHash,shared_ferry_cache:ferryCache,shared_ferry_sha256:ferryHash,bank_checkpoint:bankSaved,saved,directions,walk_directions:walks,fixed_steps:fixed.stats,captures,trace,runs:runs.map(a=>({number:a.number,pid:a.process.pid,args:a.args,cleanup:a.cleanup??null,timeout:!!a.timeout})),error:error?.stack??null});
  }finally{for(const s of signals)process.removeListener(s,interrupt);lease.out();}}
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`Passed ordinary Source boat passenger lifecycle: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){assert.equal(process.argv.length,3);selfTest();console.log('Boat actual-source/bank observer contracts passed (no game/device).');}else await main(process.argv.slice(2));}
