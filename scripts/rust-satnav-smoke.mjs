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
import {observeSatnav,observeMapSearch,selfTest} from './rust-satnav-check.mjs';
const heldBody=car=>{const {door,...body}=car;return body;};
const root=resolve(import.meta.dirname,'..'),hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const savePath=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,value){const raw=JSON.stringify(value,null,2);assert(Buffer.byteLength(raw)<=16*1024*1024,'evidence bound');writeFileSync(p,raw);}
export async function main(argv){
  const mapSearch=argv.includes('--map-search');
  assert(argv.every(a=>a==='--map-search'||/^--(?:binary|data|near-traffic-cache|seed-profile|seed-slot)=.+$/.test(a)),'unsupported satnav option; this is silent fixed1/60 correctness');
  const option=k=>argv.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);
  assert(option('near-traffic-cache'),'--near-traffic-cache=FILE required');
  const data=resolve(root,option('data')??'public/data/praha_now'),indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
  const seedProfile=resolve(root,option('seed-profile')??'docs/evidence/rust-map-seed/1796120036036-47364/profile'),seedSlot=option('seed-slot')??'hand:1796120040582';assert(/^hand:\d+$/.test(seedSlot));
  const seedRaw=read(savePath(seedProfile,seedSlot),1024*1024),seed=JSON.parse(seedRaw),initial=checkSeed(seed,index),seedHash=hash(seedRaw),validator=await sourceValidator();assert(validator.upgrade(seed));
  assert.equal(seedHash,'8669bda791f2321684fd23f93b99e3a5c8713a56fb8e50d11e6ed8c81cd469bd','this ordinary demo uses the unchanged genuine Praha foot seed');
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024)),near=resolve(root,option('near-traffic-cache')),nearHash=hash(read(near,32*1024*1024));
  const inputs=Object.fromEntries(['index.json','lines.json','signals.json','tiles/52_61.json',...(mapSearch?['names.json']:[])].map(n=>{const b=read(join(data,n),4*1024*1024);return[n,{bytes:b.length,sha256:hash(b)}];}));
  const sourceHashes=Object.fromEntries([...(mapSearch?['src/dev.ts','rust/crates/sop-native/src/native_map_search.rs','rust/crates/sop-native/src/native_map_search/data.rs','rust/crates/sop-native/src/native_map_search_main.rs','rust/crates/sop-native/src/native_map_search_clipboard.rs']:[]),'src/satnav.ts','src/startmap.ts','src/postermap.ts','src/prague.json','src/assist.ts','src/steerGuide.ts','src/physicalHandling.ts','src/main.ts','scripts/rust-satnav-smoke.mjs','scripts/rust-satnav-check.mjs','scripts/rust-metro-check.mjs','scripts/rust-fixed-steps.mjs','scripts/rust-control.mjs','scripts/game-lock.mjs'].map(p=>[p,hash(read(join(root,p),1024*1024))]));
  const out=join(root,'docs/evidence/rust-satnav-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);writeFileSync(savePath(profile,seedSlot),seedRaw,{flag:'wx'});
  const runs=[],trace=[],captures=[],directions=[],walks=[];let child,last,error,deadline,interrupted=false,passed=false,evidence,saved;
  const signals=['SIGINT','SIGTERM','SIGHUP'],prior=new Map(signals.map(s=>[s,process.listeners(s)]));const lease=await checkIn('bench','Exclusive native ordinary Source satnav correctness');
  for(const s of signals)for(const l of process.listeners(s))if(!prior.get(s).includes(l))process.removeListener(s,l);
  const interrupt=()=>{interrupted=true;child?.process.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive game lock; no game started'});lease.out();process.exit(130);}};for(const s of signals)process.on(s,interrupt);
  function bound(){assert(!interrupted&&Date.now()<deadline,'whole satnav observer deadline/interruption');assert(!child?.overflow,'bounded native log exceeded');}
  async function call(command){bound();assert(child?.confirmed&&!child.exited,'only confirmed owned child may receive commands');const s=await send(command,child.port);if(s.game)last=s;return s;}
  function valid(s){bound();assert.equal(s.handling,'physical');assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'actual player support unavailable');assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.presentation_error,null);assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(s.motion)assert.equal(s.motion.fault,null);if(s.traffic?.state)assert.equal(s.traffic.state.fault,null);if(s.crowd?.state)assert.equal(s.crowd.state.fault,null);assert.equal(s.satnav?.profile,'native_known_source_satnav');assert.equal(s.navigation_line?.error,null);return s;}
  function mark(label,s=last){assert(trace.length<96,'bounded Satnav trace');trace.push({label,run:child?.number,game:s.game,progress:s.progress,player_vehicle:s.player_vehicle,satnav:s.satnav,satnav_approach:s.satnav_approach,navigation_map:s.navigation_map,navigation_line:s.navigation_line,navigation_indicators:s.navigation_indicators,minimap:s.minimap,lane_assist:s.lane_assist,courier_walk:s.courier_walk,graphics:s.graphics});}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  async function ready(label,generation=-1){const until=Date.now()+90000;while(Date.now()<until){assert(!child.exited,child.log);const s=await call({op:'status'});assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&s.graphics.generation>generation&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy){valid(s);mark(label,s);return s;}await sleep(30);
  }throw Error(`owned readiness timeout: ${label}`);}
  async function start(slot,label){bound();assert(!child);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=['--stream','--traffic','--crowd','--near-traffic-cache',near,'--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--data',data,'--assets',join(root,'public'),'--save-dir',profile,'--resume',slot,'--test-port',String(port),'--width','960','--height','640'];
    const process=spawn(binary,args,{cwd:root,windowsHide:true,env:{...globalThis.process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}}),a=child={process,args,port,number:runs.length,exited:false,confirmed:false,log:''};runs.push(a);
    a.done=new Promise(r=>{process.once('error',e=>{a.exited=true;r({error:String(e)});});process.once('exit',(code,signal)=>{a.exited=true;a.exit={code,signal};r(a.exit);});});
    for(const stream of [process.stdout,process.stderr])stream.on('data',b=>{if(Buffer.byteLength(a.log)+b.length>4*1024*1024){a.overflow=true;process.kill();}else a.log+=b;});a.timer=setTimeout(()=>{a.timeout=true;process.kill();},480000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(confirmsPort(a.log,port)){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned JSON port not confirmed');return ready(label);
  }
  async function retire(){const a=child;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'ordinary quit/final-save timeout');assert.equal((await a.done).code,0,a.log);assert(!a.timeout&&!/panicked|uncaptured GPU error/i.test(a.log));clearTimeout(a.timer);a.cleanup={exited:true,exit:a.exit};child=null;}
  async function shot(label,view,{yaw=0,pitch=0,run=false}={}){if(view){await call({op:'view',view});await call({op:'orbit',yaw,pitch});}await step({handbrake:last.game.driving,run},24);
    const s=await call({op:'capture',path:join(out,label+'.png')}),draw=JSON.parse(read(join(out,label+'.json'),4*1024*1024));valid(s);assert.deepEqual(draw.game,s.game);assert.equal(draw.capture_samples,acceptedRenderSamples(draw));assert.equal(acceptedRenderSamples(s),draw.capture_samples);assert(draw.capture_draw);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);
    assert.deepEqual(draw.satnav,s.satnav,'capture omitted/changed actual Satnav owner');captures.push({label,view,camera:s.camera,satnav:s.satnav,navigation_map:s.navigation_map,navigation_line:s.navigation_line,navigation_indicators:s.navigation_indicators,minimap:s.minimap,draw:draw.capture_draw});mark(label,s);return s;}
  function record(list,prefix,reply){assert(list.length<256);const raw=JSON.stringify(reply);assert(Buffer.byteLength(raw)<=2*1024*1024);const file=`${prefix}-${list.length}.json`;writeFileSync(join(out,file),raw,{flag:'wx'});const r={file,bytes:Buffer.byteLength(raw),sha256:hash(raw),...routeSummary(reply)};list.push(r);return r;}
  async function recover(s){const held=structuredClone({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,goal:s.satnav.goal});s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);
    const blinkHeld=s.navigation_indicators?.clock;
    const check=s=>{assert.deepEqual({clock:s.progress.clock,money:s.progress.money,car:heldBody(s.game.car),walker:s.game.walker,goal:s.satnav.goal},held,'pause/recovery changed actual body/Clock/Wallet/goal');
      // Game time only: a pause holds the Source blink phase; a missing actual pose may only reset it.
      const blink=s.navigation_indicators?.clock;assert(blink===blinkHeld||blink===0,'paused steps/recovery advanced the Source indicator clock');assert.equal(s.navigation_indicators?.error??null,null);
      // Recovery re-funds and re-prewarms the kit in the cold phase.
      assert(s.navigation_indicators?.render?.prepared&&s.navigation_indicators.credit?.cold===null,'recovered GPU lacks its funded indicator kit');};
    s=await step({throttle:1,run:true,steer:-1},120);check(s);const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('satnav-paused-device-recreated',generation);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');check(s);await shot('satnav-paused-recovered','overhead');check(last);s=await call({op:'pause_menu',action:'close'});mark('satnav-pause-gpu-same-goal',s);return step({handbrake:true},1);}
  async function mapSave(){let s=await call({op:'status'});assert(s.navigation_map.active&&s.game.paused);const clock=s.progress.clock,money=s.progress.money,before=s.save.completed;await call({op:'save'});const until=Date.now()+15000;do{await sleep(20);s=await call({op:'status'});}while((s.save.busy||s.save.completed<=before)&&Date.now()<until);assert(!s.save.busy&&s.save.completed>before&&s.navigation_map.active&&s.game.paused);assert.equal(s.progress.clock,clock);assert.equal(s.progress.money,money);const data=validator.upgrade(JSON.parse(read(savePath(profile,s.save.last_slot),1024*1024)));assert(data?.car,'ordinary map F5 omitted actual occupied Hatch');assert(!Object.hasOwn(data,'satnav'));mark('satnav-map-ordinary-save',s);}
  async function save(){let s=await call({op:'status'});assert(!s.game.driving);const until=Date.now()+15000;while(s.save.busy&&Date.now()<until){await sleep(30);s=await call({op:'status'});}const before=s.save.completed;await call({op:'save'});
    do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>before)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>before&&/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!==seedSlot);
    const raw=read(savePath(profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data&&data.car===null);assert.equal(data.money,evidence.expected_money);assert.equal(data.clock,s.progress.clock);
    const xy=proj4('EPSG:4326',projection(index),[data.lon,data.lat]);assert(Math.hypot(xy[0]-s.game.walker.x,xy[1]-s.game.walker.y)<.003,'source foot save changed geography');for(const k of ['lane_assist','satnav','destination','navigation_map'])assert(!Object.hasOwn(data,k),'transient input/navigation leaked into source save');return{slot:s.save.last_slot,data,sha256:hash(raw)};
  }
  async function fresh(s,sameProcess=false){assert(!s.game.driving&&!s.game.boarding.play);assert.equal(s.progress.money,evidence.expected_money);assert.equal(s.progress.clock,saved.data.clock);assert(!s.lane_assist.active&&s.lane_assist.body===null);if(sameProcess)assert.deepEqual(s.satnav.goal,evidence.retained_goal,'same-map menu/load lost live goal');else assert.equal(s.satnav.goal,null,'fresh process invented persisted destination');const xy=proj4('EPSG:4326',projection(index),[saved.data.lon,saved.data.lat]);assert(Math.hypot(s.game.walker.x-xy[0],s.game.walker.y-xy[1])<.003);return s;}
  async function menuLoad(){let s=await call({op:'pause_menu',action:'toggle'});for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');
    for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;n++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);const epoch=s.pause_menu.scene_epoch;
    await call({op:'saved_games',action:'activate'});s=await call({op:'status'});assert(s.saved_games.state.confirming&&!s.restoring);await call({op:'saved_games',action:'activate'});s=await fresh(await ready('satnav-menu-reloaded'),true);assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(hash(read(savePath(profile,'auto'),1024*1024)),saved.sha256);return s;
  }
  try{await lease.take();deadline=Date.now()+600000;let s=await start(seedSlot,'genuine-cold-foot');assert.equal(s.progress.clock,seed.clock);assert(Math.hypot(s.game.walker.x-initial[0],s.game.walker.y-initial[1])<.003);
    evidence=await (mapSearch?observeMapSearch:observeSatnav)({call,step,mark,shot,recover,mapSave,recordRoute:r=>record(directions,'drive',r),recordWalkRoute:r=>record(walks,'walk',r)},{data,index});
    saved=await save();await menuLoad();await shot('satnav-source-menu-third','third');await retire();s=await fresh(await start(saved.slot,'satnav-fresh-source-resume'));await shot('satnav-fresh-eye','eye');await shot('satnav-fresh-top','overhead');await retire();passed=true;
  }catch(e){error=e;}finally{try{
    for(const a of runs)clearTimeout(a.timer);if(child&&!child.exited){if(child.confirmed)try{await send({op:'shutdown'},child.port);}catch{}await Promise.race([child.done,sleep(3000)]);if(!child.exited){child.process.kill();await Promise.race([child.done,sleep(3000)]);}}
    for(const a of runs)if(a.exited)a.cleanup??={exited:true,exit:a.exit??null};
    try{assert.equal(hash(read(savePath(seedProfile,seedSlot),1024*1024)),seedHash);assert.equal(hash(read(savePath(profile,seedSlot),1024*1024)),seedHash);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
      if(saved)assert.equal(hash(read(savePath(profile,saved.slot),1024*1024)),saved.sha256);for(const [p,h]of Object.entries(sourceHashes))assert.equal(hash(read(join(root,p),1024*1024)),h);for(const [p,b]of Object.entries(inputs))assert.equal(hash(read(join(data,p),4*1024*1024)),b.sha256);
    }catch(e){error??=e;passed=false;}passed=passed&&!error&&!interrupted&&runs.length===2&&runs.every(a=>a.exited);for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace});
    json(join(out,'result.json'),{passed,completed:!!evidence?.completed,map_search:mapSearch,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,patched_seed_fields:[],binary,binary_sha256:binaryHash,data,data_inputs:inputs,source_hashes:sourceHashes,save_source_sha256:validator.sha256,initial_local:initial,near_cache:near,near_sha256:nearHash,satnav:evidence,saved,directions,walk_directions:walks,fixed_steps:fixed.stats,captures,trace,runs:runs.map(a=>({number:a.number,pid:a.process.pid,args:a.args,cleanup:a.cleanup??null,timeout:!!a.timeout})),error:error?.stack??null});
  }finally{for(const s of signals)process.removeListener(s,interrupt);lease.out();}}
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`Passed ordinary Source Satnav: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){assert.equal(process.argv.length,3);selfTest(join(root,'public/data/praha_now'));console.log('Satnav actual-data/pointer contracts passed (no game/device).');}else await main(process.argv.slice(2));}
