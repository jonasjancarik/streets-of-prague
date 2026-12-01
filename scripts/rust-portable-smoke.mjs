// Real extracted Windows PREVIEW launcher QA; root alone runs the GPU scenario.
// node scripts/rust-portable-smoke.mjs --package=PATH [--city-life]
// node scripts/rust-portable-smoke.mjs --self-test (never launches anything)
import assert from 'node:assert/strict';
import {spawn, spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync, mkdirSync, readFileSync, statSync, writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join, resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {verify} from './rust-package-windows.mjs';
import {command as send} from './rust-control.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {checkIn} from './game-lock.mjs';

const root=resolve(import.meta.dirname,'..');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const hash=b=>createHash('sha256').update(b).digest('hex');
const MAX_LOG=8*1024*1024;
function read(path,max=MAX_LOG){assert(statSync(path).isFile()&&statSync(path).size<=max,`file bound: ${path}`);return readFileSync(path);}
const savedFile=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);

export function launcherArguments(folder,launcher,port,resume){
  assert(['play.cmd','play-city-life.cmd'].includes(launcher));
  assert(Number.isInteger(port)&&port>1024&&port<65536);
  // Match package launcher tests: one outer cmd /s quote, quoted batch path.
  // Delayed expansion is off; reject remaining cmd expansion/control characters.
  assert(!/["%\r\n!]/.test(folder),'unsupported cmd path expansion character');
  assert(resume===undefined||/^hand:\d+$/.test(resume),'resume must be genuine numeric manual slot');
  const args=['--scripted','--mute','--test-render-hz','5','--test-port',String(port),
    '--width','960','--height','640',...(resume?['--resume',resume]:[])];
  return ['/d','/s','/c',`""${join(folder,launcher)}" ${args.join(' ')}"`];
}
export function confirmsPort(text,port){
  return text.replace(/\x1b\[[0-9;]*m/g,'').split('\n').some(raw=>{
    const line=raw.trim();
    if(line.startsWith('{')){
      try{const event=JSON.parse(line);return event.target==='sop_native::test_server'
        &&event.fields?.message==='native test API listening'&&event.fields.port===port;}
      catch{return false;}
    }
    return line.includes('native test API listening')&&new RegExp(`\\bport[=:]\\s*${port}\\b`).test(line);
  });
}
function valid(s){
  assert.equal(s.handling,'physical');
  assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'active ground unavailable');
  assert(!s.camera_blocked&&s.follow_camera?.error===null,'camera support failed');
  assert.equal(s.game.collisions,0,'unexpected ordinary preview collision');
  if(s.presentation_error)assert.fail(s.presentation_error);
  if(s.tile_errors?.length)assert.fail(JSON.stringify(s.tile_errors));
  return s;
}
export function resumeNeedsBoarding(s){
  if(s.game.driving&&!s.game.boarding.play)return false;
  assert.equal(s.game.boarding.play?.kind,'in','preview resume requires occupied hatch or native entry');
  return true;
}
export function expectedInitialPositions(manifest){
  const at=manifest.data?.start?.at;
  if(at!==undefined){assert(Array.isArray(at)&&at.length===2&&at.every(Number.isFinite));return{walker:at,car:[at[0]-2,at[1]+5]};}
  return{walker:[2.7,-184],car:[1,-179]};
}
export function selfTest(){
  assert.deepEqual(expectedInitialPositions({data:{start:{at:[-4191,2248]}}}),{walker:[-4191,2248],car:[-4193,2253]});
  assert.deepEqual(expectedInitialPositions({}),{walker:[2.7,-184],car:[1,-179]});
  assert.throws(()=>expectedInitialPositions({data:{start:{at:[NaN,0]}}}));
  const p='C:\\preview & 3\\Streets of Prague (preview) & 3';
  const args=launcherArguments(p,'play.cmd',34567,'hand:1796070000000');
  assert.deepEqual(args.slice(0,3),['/d','/s','/c']);
  assert(args[3].startsWith(`""${join(p,'play.cmd')}" `)&&args[3].endsWith('--resume hand:1796070000000"'));
  for(const name of ['bad%PATH%','bad!x!','bad"x','bad\nx'])assert.throws(()=>launcherArguments(name,'play.cmd',34567));
  assert.throws(()=>launcherArguments(p,'other.cmd',34567));
  assert.throws(()=>launcherArguments(p,'play.cmd',34567,'auto & whoami'));
  assert(confirmsPort('\x1b[32mINFO\x1b[0m native test API listening port=34567\r\n',34567));
  assert(!confirmsPort('native test API listening port=345678',34567));
  assert(!confirmsPort('other native port=34567',34567));
  assert(!confirmsPort('native test API listening port=34566',34567));
  const actual={timestamp:'2026-12-01T00:10:00Z',level:'INFO',fields:{message:'native test API listening',port:52927},target:'sop_native::test_server'};
  assert(confirmsPort(JSON.stringify(actual)+'\r\n',52927));
  assert(!confirmsPort(JSON.stringify(actual),52928));
  assert(!confirmsPort(JSON.stringify({...actual,fields:{...actual.fields,message:'other native message'}}),52927));
  assert(!confirmsPort(JSON.stringify({...actual,target:'other_server'}),52927));
  assert(!confirmsPort(JSON.stringify({...actual,fields:{...actual.fields,port:'52927'}}),52927));
  assert(!confirmsPort('{"fields":"native test API listening port=52927"',52927));
  assert(!resumeNeedsBoarding({game:{driving:true,boarding:{play:null}}}));
  assert(resumeNeedsBoarding({game:{driving:false,boarding:{play:{kind:'in',phase:'walk',t:0}}}}));
  assert(resumeNeedsBoarding({game:{driving:true,boarding:{play:{kind:'in',phase:'sit'}}}}));
  assert.throws(()=>resumeNeedsBoarding({game:{driving:false,boarding:{play:null}}}));
  assert.throws(()=>resumeNeedsBoarding({game:{driving:false,boarding:{play:{kind:'out'}}}}));
  console.log('Portable smoke CPU contracts passed; no launcher/game was run.');
}

export async function main(argv){
  assert.equal(process.platform,'win32','this checks real Windows cmd launchers');
  const selected=argv.find(a=>a.startsWith('--package='))?.slice(10);
  assert(selected,'pass --package=PATH to a fresh extracted preview');
  assert(argv.every(a=>a.startsWith('--package=')||a==='--city-life'),'unknown portable smoke option');
  const folder=resolve(root,selected),profile=join(folder,'profile'),logPath=join(profile,'last-run.log');
  assert(!existsSync(profile),'fresh local profile mandatory: supply a newly extracted package; existing profiles are never deleted');
  const before=verify(folder),manifestHash=hash(read(join(folder,'package-manifest.json'),32*1024*1024));
  const manifest=JSON.parse(read(join(folder,'package-manifest.json'),32*1024*1024));
  const out=join(root,'docs/evidence/rust-portable-smoke',`${Date.now()}-${process.pid}`);
  assert(!existsSync(out));mkdirSync(out,{recursive:true});
  const receipt={correctness_only:true,performance_qualified:false,release_qualified:false,package:folder,
    package_manifest_sha256:manifestHash,before,binary_sha256:before.binarySha256,
    artifact_source_commit:manifest.binary.sourceCommit??null,
    provenance:Object.fromEntries(['rust-portable-smoke.mjs','rust-package-windows.mjs','rust-control.mjs','rust-fixed-steps.mjs','game-lock.mjs'].map(f=>[f,hash(read(join(root,'scripts',f)))])),
    runs:[],milestones:[],captures:[],passed:false};
  const windows=process.env.SystemRoot??process.env.WINDIR;
  assert(windows,'Windows system directory unavailable');
  const system32=join(windows,'System32'),cmd=join(system32,'cmd.exe');
  // Keep normal OS/user variables, remove package-irrelevant runtime overrides.
  const env={...process.env};for(const k of Object.keys(env))if(/^(PATH|RUST_LOG|RUST_BACKTRACE|SOP_.*|WGPU_.*|VK_.*|NODE_OPTIONS)$/i.test(k))delete env[k];
  env.PATH=[folder,system32,windows].join(';');env.NO_COLOR='1';
  env.RUST_LOG='sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn';
  receipt.path=env.PATH;
  let active,last,aborted,deadline,timer,slot;
  const check=()=>{assert(!aborted,aborted);assert(Date.now()<deadline,'whole portable smoke deadline');};
  function killTree(a){
    if(a?.child.pid&&!a.exited){const r=spawnSync(join(system32,'taskkill.exe'),['/PID',String(a.child.pid),'/T','/F'],{windowsHide:true,timeout:10000,encoding:'utf8'});a.tree_cleanup={status:r.status,error:r.error?.message,output:`${r.stdout??''}${r.stderr??''}`.slice(0,16384)};}
  }
  const signal=s=>{aborted=`received ${s}`;killTree(active);};
  const mark=(label,s=last)=>{assert(receipt.milestones.length<32);receipt.milestones.push({label,run:active?.number,game:s.game,progress:s.progress,save:s.save,traffic:s.traffic?.state,crowd:s.crowd?.state});};
  async function call(value){check();assert(active?.confirmed&&!active.exited,'only confirmed owned cmd child may receive API commands');last=await send(value,active.port);check();return last;}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  async function ready(label){
    const until=Date.now()+90000;
    while(Date.now()<until){check();assert(!active.exited,active.console);const s=await call({op:'status'});
      if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy){valid(s);mark(label,s);return s;}
      if(s.tile_errors?.length)assert.fail(JSON.stringify(s.tile_errors));await sleep(50);
    }throw Error(`portable readiness timeout ${label}`);
  }
  async function start(launcher,resume){
    assert(!active);assert.equal(hash(read(join(folder,'package-manifest.json'),32*1024*1024)),manifestHash);
    assert.equal(hash(read(join(folder,'sop-native.exe'),512*1024*1024)),before.binarySha256,'package binary changed');
    const reservation=createServer();await new Promise((r,j)=>{reservation.once('error',j);reservation.listen(0,'127.0.0.1',r);});
    const port=reservation.address().port;await new Promise((r,j)=>reservation.close(e=>e?j(e):r()));
    const args=launcherArguments(folder,launcher,port,resume);
    const oldLogHash=existsSync(logPath)?hash(read(logPath)):null;
    // The launcher alone chooses public/data/assets/profile. No external caches.
    const child=spawn(cmd,args,{cwd:folder,env,windowsHide:true,windowsVerbatimArguments:true,stdio:['ignore','pipe','pipe']});
    const a=active={child,port,args,launcher,resume,number:receipt.runs.length,confirmed:false,exited:false,console:''};
    receipt.runs.push({number:a.number,launcher,resume,port,args,pid:child.pid});
    a.done=new Promise(r=>{child.once('error',e=>{a.exited=true;r({error:String(e)});});child.once('exit',(code,signal)=>{a.exited=true;r({code,signal});});});
    for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(a.console)+b.length>MAX_LOG){aborted='launcher console byte budget';killTree(a);}else a.console+=b;});
    const until=Date.now()+30000;
    while(Date.now()<until){check();assert(!a.exited,`${a.console}\n${existsSync(logPath)?read(logPath):''}`);
      if(existsSync(logPath)){const bytes=read(logPath);if(hash(bytes)!==oldLogHash&&confirmsPort(bytes.toString('utf8'),port)){a.confirmed=true;break;}}await sleep(30);}
    assert(a.confirmed,'fresh launcher log did not attest owned dynamic API port');
    return ready(resume?'launcher-resumed':'launcher-cold');
  }
  async function stop(){
    const a=active;await call({op:'shutdown'});const until=Date.now()+20000;
    while(!a.exited&&Date.now()<until){check();await sleep(30);}assert(a.exited,'launcher/final-save exit timeout');
    const result=await a.done;receipt.runs[a.number].exit=result;
    receipt.runs[a.number].cleanup={exited:a.exited,method:'observed_launcher_exit'};
    assert.equal(result.code,0,a.console);
    const log=read(logPath);assert(!/panicked|uncaptured GPU error/i.test(log.toString('utf8')),log.toString('utf8'));
    writeFileSync(join(out,`launcher-${a.number}.log`),a.console);writeFileSync(join(out,`native-${a.number}.log`),log);active=null;
  }
  async function capture(label,view){
    await call({op:'view',view});await step({handbrake:true},30);
    const status=valid(await call({op:'status'}));await call({op:'capture',path:join(out,`${label}.png`)});
    const drawn=JSON.parse(read(join(out,`${label}.json`),8*1024*1024));
    assert.deepEqual(drawn.game,status.game,'capture/status pose mismatch');
    assert(drawn.capture_draw&&Number.isInteger(drawn.capture_samples),'actual draw receipt missing');
    assert(read(join(out,`${label}.png`),16*1024*1024).length>1000,'capture missing pixels');
    receipt.captures.push({label,view,game:status.game,draw:drawn.capture_draw,samples:drawn.capture_samples});
  }
  try{
    slot=await checkIn('bench','Exclusive real portable Windows launcher correctness (no timing)');await slot.take();
    for(const s of ['SIGINT','SIGTERM','SIGHUP']){process.removeAllListeners(s);process.on(s,signal);}
    deadline=Date.now()+600000;timer=setTimeout(()=>{aborted='whole portable smoke deadline';killTree(active);},600000);
    let s=await start('play.cmd');assert(!s.game.driving&&!s.game.paused);
    const expected=expectedInitialPositions(manifest);
    assert(Math.hypot(s.game.walker.x-expected.walker[0],s.game.walker.y-expected.walker[1])<.01,'package foot spawn differs from actual declared start');
    assert(Math.hypot(s.game.car.x-expected.car[0],s.game.car.y-expected.car[1])<.01,'package original hatch differs from native constructor at declared start');
    await capture('cold-third','third');s=await step({throttle:1},45);assert(s.game.distance_walked>1);mark('walked-to-hatch',s);
    s=await call({op:'interact'});assert(s.game.boarding.play,'ordinary E must use timed hatch boarding');
    for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step();
    assert(s.game.driving&&!s.game.boarding.play,'ordinary hatch E did not finish');
    const initial={x:s.game.car.x,y:s.game.car.y};
    for(let n=0;n<600&&s.game.car.y-initial.y<3.5;n+=6){s=await step({throttle:.25},6);assert(Math.abs(s.game.car.x-initial.x)<1,'north drive left street');}
    s=await step({handbrake:true},180);assert(s.game.car.y-initial.y>=3.5&&s.game.car.y-initial.y<9,'bounded north drive failed');
    assert(Math.hypot(s.game.car.vx,s.game.car.vy)<.05,'Physical hatch did not brake');mark('north-driven-braked',s);
    await capture('occupied-third','third');await capture('occupied-top','overhead');
    const completed=s.save.completed;await call({op:'save'});const until=Date.now()+15000;
    do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>completed)break;await sleep(30);}while(Date.now()<until);
    assert(!s.save.busy&&s.save.completed>completed&&/^hand:\d+$/.test(s.save.last_slot),'real F5/manual timestamp save failed');
    const saved={slot:s.save.last_slot,sha256:hash(read(savedFile(profile,s.save.last_slot),1024*1024)),game:s.game,progress:s.progress};receipt.saved=saved;
    await stop();s=await start('play.cmd',saved.slot);
    assert(Math.hypot(s.game.car.x-saved.game.car.x,s.game.car.y-saved.game.car.y)<.003,'launcher resume changed saved position');
    for(const key of ['clock','money','health','season'])assert.equal(s.progress[key],saved.progress[key],`launcher resume ${key}`);
    assert.equal(hash(read(savedFile(profile,saved.slot),1024*1024)),saved.sha256,'manual document changed');
    // Shipped Hatch restore enters through the ordinary source GetIn sequence.
    // Check restored progress before advancing it, then finish genuine boarding.
    const resumed={clock:s.progress.clock,boarding:s.game.boarding.play,driving:s.game.driving};
    const beforeSteps=fixed.stats.completed,beforeSeconds=fixed.stats.simulated_seconds;
    for(let n=0;n<360&&resumeNeedsBoarding(s);n++)s=await step();
    assert(s.game.driving&&!s.game.boarding.play,'bounded native preview resume boarding did not finish');
    const clockDelta=(s.progress.clock-resumed.clock+604800)%604800;
    const seconds=fixed.stats.simulated_seconds-beforeSeconds;
    assert(Math.abs(clockDelta-seconds)<1e-6,'resume boarding clock differs from actual fixed simulation time');
    receipt.resume_boarding={initial:resumed,completed_steps:fixed.stats.completed-beforeSteps,
      simulated_seconds:seconds,clock_after:s.progress.clock,clock_delta:clockDelta};
    mark('resumed-source-boarding-finished',s);
    await capture('resumed-third','third');await stop();
    if(argv.includes('--city-life')){
      s=await start('play-city-life.cmd');const positions=new Map();let moved=false;
      for(let n=0;n<1200;n+=30){s=await step({handbrake:true},30);
        for(const p of s.traffic?.poses??[]){const key=`${p.id.slot}:${p.id.generation}`,old=positions.get(key);if(old&&Math.hypot(p.x-old[0],p.y-old[1])>.5)moved=true;if(!old)positions.set(key,[p.x,p.y]);}
        if(moved&&s.crowd?.visual?.actor&&s.crowd?.render&&s.traffic?.render)break;
      }
      assert(s.traffic?.requested&&moved,'packaged city traffic did not genuinely move');
      assert(s.crowd?.requested&&s.crowd.state&&s.crowd.visual?.actor&&s.crowd.render,'packaged civilian readiness missing');
      if(before.preparations?.some(p=>p.name==='nearTraffic'))
        assert(s.near_traffic?.ready&&!s.near_traffic.cache_error&&!s.near_traffic.gpu_error,'packaged near-car resources unavailable');
      if(before.preparations?.some(p=>p.name==='formedSedan')) {
        const f=s.near_traffic?.formed_sedan;
        assert(f?.ready&&f.owns_source&&!f.cache_error&&!f.gpu_error,'packaged formed Sedan sibling/actual GPU resources unavailable');
        receipt.formed_sedan=f; // Readiness, not a claim that a near NPC was drawn.
      }
      mark('city-life-moving',s);await capture('city-life-third','third');await stop();
    }
    receipt.passed=true;
  }catch(error){receipt.error=error.stack??String(error);throw error;
  }finally{
    clearTimeout(timer);
    if(active){const a=active;try{if(a.confirmed&&!a.exited)await send({op:'shutdown'},a.port);}catch{}
      await Promise.race([a.done,sleep(3000)]);if(!a.exited){killTree(a);await Promise.race([a.done,sleep(3000)]);}
      receipt.runs[a.number].cleanup={exited:a.exited,tree:a.tree_cleanup};
      if(!a.exited){receipt.passed=false;receipt.cleanup_error='owned cmd process did not exit after bounded tree cleanup';}
      writeFileSync(join(out,`launcher-${a.number}.log`),a.console);if(existsSync(logPath))try{writeFileSync(join(out,`native-${a.number}.log`),read(logPath));}catch(e){receipt.log_error=String(e);}
    }
    try{receipt.after=verify(folder);assert.equal(hash(read(join(folder,'package-manifest.json'),32*1024*1024)),manifestHash);assert.equal(receipt.after.binarySha256,before.binarySha256);}catch(e){receipt.passed=false;receipt.verification_error=String(e);}
    receipt.fixed_steps=fixed.stats;receipt.last=last;
    const result=JSON.stringify(receipt,null,2);
    if(Buffer.byteLength(result)<=16*1024*1024)writeFileSync(join(out,'result.json'),result);
    else{receipt.passed=false;writeFileSync(join(out,'result.json'),JSON.stringify({passed:false,error:'result byte budget',binary_sha256:before.binarySha256,runs:receipt.runs}));}
    slot?.out();
    for(const s of ['SIGINT','SIGTERM','SIGHUP'])process.removeListener(s,signal);
  }
  assert(receipt.passed,'portable payload verification failed');console.log(`Portable launcher correctness passed: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
  if(process.argv.slice(2).includes('--self-test'))selfTest();
  else main(process.argv.slice(2)).catch(e=>{console.error(e);process.exitCode=1;});
}
