// Real native scheduled-only bus board/sign. Root runs this under its device lease.
// --departures=DIR --stop-sign-cache=FILE --seed-profile=DIR [--binary=FILE]
// Copies only authentic hand:1/hand:2; no clock/place/spawn/ETA test commands.
import assert from 'node:assert/strict';
import {acceptedRenderSamples} from './rust-first-person-check.mjs';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync, mkdirSync, readFileSync, statSync, writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join, resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {command as send} from './rust-control.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {checkIn} from './game-lock.mjs';

const root=resolve(import.meta.dirname,'..');
const placed=[-1099.408949361919,704.060680257653];
const start=[placed[0],placed[1]-20];
const platform='U361Z4P',name='Malostranské náměstí',signKey=70;
const DAY=86400,WEEK=7*DAY;
const hash=bytes=>createHash('sha256').update(bytes).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const file=(dir,slot)=>join(dir,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
function boundedRead(path,max){assert(statSync(path).isFile()&&statSync(path).size<=max,`file bound: ${path}`);return readFileSync(path);}

// Read the supplied authentic source tuples, not an invented headway/ETA model.
export function sourceRows(lines,clock){
  assert(Number.isFinite(clock)&&clock>=0&&clock<WEEK,'source clock outside week');
  const day=Math.floor(clock/DAY),out=[];
  for(const [reference,days] of Object.entries(lines)){
    let next;
    for(let offset=-1;offset<=7;offset++){
      const service=day+offset,start=service*DAY,k=(service+7)%7;
      const call=(days[k===5?'saturday':k===6?'sunday':'weekday']??[]).find(c=>start+c[0]>=clock);
      if(call&&(!next||start+call[0]<next.departure))next={reference,headsign:call[1],trip:call[2],departure:start+call[0]};
      if(next&&next.departure<start+DAY)break;
    }
    if(next){const minute=Math.floor((next.departure%DAY)/60),due=Math.floor(next.departure/DAY);
      out.push({...next,hour:Math.floor(minute/60),minute:minute%60,day:due===day?null:due%7});}
  }
  // JS stable sort preserves actual source Object.entries for numeric-reference ties.
  return out.sort((a,b)=>a.departure-b.departure||Number(a.reference)-Number(b.reference));
}
function checkRows(s,lines){
  const d=s.departures;
  assert.equal(d.availability,'Ready',JSON.stringify(d));
  assert.equal(d.name,name);assert.equal(d.platform,platform);
  assert.deepEqual(d.rows,sourceRows(lines,s.progress.clock),'board differs from actual scheduled source tuples');
  assert(d.rows.some(r=>r.reference==='194'&&r.headsign==='Florenc'&&r.trip.length>0),'actual194 Florenc row missing');
  assert(d.rows.every(r=>!('eta' in r)),'scheduled-only board must not claim live ETA');
  assert(d.hud_lines.some(l=>{const text=l.toUpperCase();return text.includes('194')&&text.includes('FLORENC')&&text.endsWith('SCHEDULED');}),'actual scheduled HUD text missing');
  return d;
}
function checkPlacement(s){
  const p=s.departures.sign_placements?.find(p=>p.key===signKey);
  assert(p?.placed&&[p.x,p.y,p.angle].every(Number.isFinite),'actual key70 pavement placement missing');
  assert(Math.hypot(p.x-placed[0],p.y-placed[1])<.05,'actual placement differs from qualified source pavement by more than5cm');
  return p;
}
export function selfTest(){
  const calls={'194':{weekday:[[43680,'Florenc','weekday']],saturday:[[44580,'Florenc','saturday']]}};
  assert.deepEqual(sourceRows(calls,43204),[{reference:'194',headsign:'Florenc',trip:'weekday',departure:43680,hour:12,minute:8,day:null}]);
  assert.deepEqual(sourceRows(calls,5*DAY+43204),[{reference:'194',headsign:'Florenc',trip:'saturday',departure:5*DAY+44580,hour:12,minute:23,day:null}]);
  assert.equal(sourceRows(calls,6*DAY+43200)[0].day,0);
  assert.throws(()=>sourceRows(calls,WEEK));
  const rows=sourceRows(calls,43204),s={progress:{clock:43204},departures:{availability:'Ready',name,platform,rows,hud_lines:['194 Florenc 12:08 Scheduled']}};
  checkRows(s,calls);
  assert.throws(()=>checkRows({...s,departures:{...s.departures,rows:[{...rows[0],trip:'invented'}]}},calls));
  assert.throws(()=>checkRows({...s,departures:{...s.departures,rows:[{...rows[0],eta:1}]}},calls));
}

async function main(){
  const option=n=>process.argv.slice(2).find(a=>a.startsWith(`--${n}=`))?.slice(n.length+3);
  for(const n of ['departures','stop-sign-cache','seed-profile'])assert(option(n),`--${n}=PATH is required`);
  assert(process.argv.slice(2).every(a=>/^(--(?:departures|stop-sign-cache|seed-profile|binary)=)/.test(a)),'unsupported argument; this is fixed-step fast correctness only');
  const directory=resolve(root,option('departures')),cache=resolve(root,option('stop-sign-cache')),seed=resolve(root,option('seed-profile'));
  assert(statSync(directory).isDirectory()&&statSync(seed).isDirectory());
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`);
  const binaryHash=hash(boundedRead(binary,512*1024*1024));
  const catalog=boundedRead(join(directory,'buses.json'),4*1024*1024),catalogHash=hash(catalog);
  const cacheHash=hash(boundedRead(cache,16*1024*1024));
  let shard=0;for(const c of platform)shard=(31*shard+c.charCodeAt(0))%64;
  const shardPath=join(directory,`bus-timetable-${shard}.json`),shardRaw=boundedRead(shardPath,4*1024*1024),lines=JSON.parse(shardRaw)[platform];
  assert(lines?.['194'],'actual timetable platform194 absent');
  const seeds=['hand:1','hand:2'].map(slot=>{const bytes=boundedRead(file(seed,slot),1024*1024);return{slot,bytes,sha256:hash(bytes),data:JSON.parse(bytes)};});
  for(const [i,s] of seeds.entries()){
    assert.equal(s.data.clock,(i?5:0)*DAY+43200,'seed must be actual Mon/Sat12 manual save');
    assert.equal(s.data.area,'centrum');assert.equal(s.data.car,null);assert.equal(s.data.heading,0);
    assert(s.data.weather?.fixed&&s.data.weather.kind==='clear','actual clear source seed required');
    assert.equal(s.data.lat,seeds[0].data.lat);assert.equal(s.data.lon,seeds[0].data.lon);
  }
  const out=join(root,'docs/evidence/rust-departures-smoke',`${Date.now()}-${process.pid}`);
  assert(!existsSync(out),'fresh evidence only');mkdirSync(out,{recursive:true});
  const profile=join(out,'profile');mkdirSync(profile);
  for(const s of seeds)writeFileSync(file(profile,s.slot),s.bytes,{flag:'wx'});
  const trace=[],captures=[];
  let active,last,failure,passed=false,deadline,hardTimer,log='',logOverflow=false;
  const slot=await checkIn('bench','Exclusive native authentic194 departures/sign correctness (no timing)');
  async function within(promise,ms,label){let timer;try{return await Promise.race([promise,new Promise((_,j)=>{timer=setTimeout(()=>j(Error(label)),ms);})]);}finally{clearTimeout(timer);}}
  function bounded(){assert(Date.now()<deadline,'whole departures smoke deadline');assert(!logOverflow,'owned native log exceeded4MiB');}
  async function call(command){bounded();assert(active?.confirmed&&!active.exited,'only confirmed owned child may receive commands');last=await send(command,active.port);return last;}
  function valid(s){
    bounded();assert.equal(s.handling,'physical');assert(!s.game.driving,'departures eligibility must stay on foot');
    assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'invalid active ground');
    assert(!s.camera_blocked&&s.follow_camera?.error===null,'native camera failed');
    assert.equal(s.presentation_error,null);assert.equal(s.game.collisions,0,'unexpected ordinary-walk collision');
    assert.equal(s.shared_lighting.hdr_samples,4,'actual coherent4x HDR required');
    assert(s.detailed_avatar.gpu_ready,'real foreground avatar unavailable');
    assert(s.departures?.requested);assert.equal(s.departures.error,null);
    assert(s.departures.sign_source_ready&&s.departures.sign_ready,'complete authentic sign CPU/GPU readiness required');
    assert(s.departures.sign_cpu_bytes>0&&s.departures.sign_gpu_bytes>0,'unaccounted sign owner');
    assert.deepEqual(s.departures.catalog_sha256,[...Buffer.from(catalogHash,'hex')],'installed catalog identity changed');
    if(s.tile_errors?.length)assert.fail(`streamed tile errors: ${JSON.stringify(s.tile_errors)}`);
    return s;
  }
  function mark(label,s=last){assert(trace.length<32,'bounded trace exhausted');trace.push({label,frames:s.frames,graphics:s.graphics,game:{walker:s.game.walker,elapsed:s.game.elapsed,paused:s.game.paused,walked:s.game.distance_walked},clock:s.progress.clock,departures:s.departures,pause_menu:s.pause_menu,saved_games:s.saved_games,save:s.save});}
  async function ready(label){
    const until=Date.now()+90000;
    while(Date.now()<until){assert(!active.exited,log);const s=await call({op:'status'});
      assert(s.departures?.availability!=='Failed'&&!s.departures?.error,`departures preparation failed: ${JSON.stringify(s.departures)}`);
      assert(!s.tile_errors?.length,`native tile preparation failed: ${JSON.stringify(s.tile_errors)}`);
      if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy){valid(s);mark(label,s);return s;}
      await sleep(30);
    }throw Error(`native readiness timeout: ${label}`);
  }
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  async function capture(label,view){
    await call({op:'view',view});await step({},30);
    const status=await call({op:'capture',path:join(out,`${label}.png`)});valid(status);checkRows(status,lines);
    // Capture metadata is a draw record, not a duplicate of the command status.
    // Validate its own rows/placements and bind it to the same actual game pose.
    const drawRecord=JSON.parse(boundedRead(join(out,`${label}.json`),4*1024*1024));
    assert.deepEqual(drawRecord.game,status.game,'capture/status actor pose mismatch');
    const s={...status,...drawRecord};checkRows(s,lines);
    checkPlacement(s);const r=s.departures.sign_render,draw=s.capture_draw;
    assert.equal(s.capture_samples,acceptedRenderSamples(s));assert(r?.visible>0&&r.keys.includes(signKey),'actual key70 sign not in prepared frame');
    assert(draw.stop_sign_instances>0&&draw.stop_sign_draws>0,'actual sign was not submitted');
    if(view==='overhead'){assert(!r.street&&r.printed===0);assert(draw.stop_sign_transparent_draws>0,'source overhead bus symbol missing');}
    else {assert(r.street&&r.printed>0);assert(draw.stop_sign_printed_instances>0,'real Czech print was not drawn');assert.equal(draw.stop_sign_transparent_draws,0);}
    assert(boundedRead(join(out,`${label}.png`),8*1024*1024).length>1000,'capture missing pixels');
    captures.push({label,view,clock:s.progress.clock,departures:s.departures,draw});mark(label,s);return s;
  }
  async function walkToBoard(label){
    let s=await call({op:'status'});valid(s);
    assert(Math.hypot(s.game.walker.x-start[0],s.game.walker.y-start[1])<.02,'save did not restore actual safe source foot position');
    assert(Math.abs(s.game.walker.h-Math.PI/2)<1e-8,'save did not restore ordinary north heading');
    const before=s.game.distance_walked;
    for(let frames=0;frames<360&&Math.hypot(s.game.walker.x-placed[0],s.game.walker.y-placed[1])>=8.8;frames+=6)s=await step({throttle:1},6);
    s=await step({},30);checkRows(s,lines);
    assert(Math.hypot(s.game.walker.x-placed[0],s.game.walker.y-placed[1])<9,'ordinary walking failed source9m selection');
    assert(Math.abs(s.game.walker.x-placed[0])<.2,'ordinary approach left actual pavement');
    assert(s.game.distance_walked-before>=11&&s.game.distance_walked-before<14,'approach was not the actual bounded11m walk');
    assert(s.departures.placed>0);checkPlacement(s);mark(label,s);return s;
  }
  async function menuLoadSaturday(){
    let s=await call({op:'pause_menu',action:'toggle'});assert(s.pause_menu.state.open&&s.game.paused);
    for(let i=0;i<5&&s.pause_menu.state.selected!==2;i++)s=await call({op:'pause_menu',action:'down'});
    assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;
    do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);
    assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle','real saved-games catalog not ready');
    assert(s.saved_games.state.entries<=64,'bounded copied-profile catalog');
    for(let i=0;i<s.saved_games.state.entries&&s.saved_games.state.selected_slot!=='hand:2';i++)s=await call({op:'saved_games',action:'down'});
    assert.equal(s.saved_games.state.selected_slot,'hand:2');
    const epoch=s.pause_menu.scene_epoch,serial=s.pause_menu.load_serial,generation=s.graphics.generation;
    s=await call({op:'saved_games',action:'activate'});assert(s.saved_games.state.confirming&&!s.restoring&&s.game.paused,'first press must only confirm');
    assert.equal(s.pause_menu.scene_epoch,epoch);mark('saturday-confirmed',s);
    await call({op:'saved_games',action:'activate'});s=await ready('saturday-menu-loaded');
    assert.equal(s.pause_menu.state.notice,'Loaded');assert(!s.game.paused&&!s.pause_menu.state.open);
    assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(s.pause_menu.load_serial,serial+1);
    assert.equal(s.graphics.generation,generation,'source menu load unexpectedly replaced GPU');
    assert.equal(s.progress.clock,seeds[1].data.clock,'load advanced the actual saved Saturday clock');
    assert.equal(hash(boundedRead(file(profile,'auto'),1024*1024)),seeds[1].sha256,'menu load did not retain exact source save');
    return s;
  }
  try{
    await slot.take();deadline=Date.now()+600000;
    assert.equal(hash(boundedRead(binary,512*1024*1024)),binaryHash,'binary changed before spawn');
    const reservation=createServer();await new Promise((r,j)=>{reservation.once('error',j);reservation.listen(0,'127.0.0.1',r);});
    const port=reservation.address().port;await new Promise((r,j)=>reservation.close(e=>e?j(e):r()));
    const args=['--stream','--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic',
      '--data',join(root,'public/data/centrum_now'),'--assets',join(root,'public'),'--departures',directory,'--stop-sign-cache',cache,
      '--save-dir',profile,'--resume','hand:1','--test-port',String(port),'--width','960','--height','640'];
    const child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
    active={child,port,args,confirmed:false,exited:false};
    active.done=new Promise(r=>{child.on('error',error=>{active.exited=true;r({error:String(error)});});child.on('exit',(code,signal)=>{active.exited=true;r({code,signal});});});
    const append=b=>{if(log.length+b.length>4*1024*1024){logOverflow=true;child.kill();}else log+=b;};child.stdout.on('data',append);child.stderr.on('data',append);
    hardTimer=setTimeout(()=>child.kill(),600000);
    const until=Date.now()+20000;
    while(Date.now()<until){assert(!active.exited,log);if(log.replace(/\x1b\[[0-9;]*m/g,'').split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){active.confirmed=true;break;}await sleep(30);}
    assert(active.confirmed,'owned child did not confirm dynamic API port');
    let s=await ready('monday-cold');assert.equal(s.progress.clock,seeds[0].data.clock);
    assert.notEqual(s.departures.availability,'Ready','board selected while20m away');
    s=await walkToBoard('monday-board');const mondayRows=s.departures.rows;
    await capture('monday-third','third');await capture('monday-eye','eye');await capture('monday-top','overhead');
    await call({op:'view',view:'third'});
    for(let frames=0;frames<180&&Math.hypot(last.game.walker.x-placed[0],last.game.walker.y-placed[1])>2.6;frames+=6)await step({throttle:1},6);
    await step({},30);assert(Math.hypot(last.game.walker.x-placed[0],last.game.walker.y-placed[1])<2.8,'close ordinary pavement approach failed');
    await capture('monday-close-third','third');await capture('monday-close-eye','eye');
    s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused&&s.pause_menu.state.open);
    const frozen={clock:s.progress.clock,elapsed:s.game.elapsed,walker:s.game.walker,rows:s.departures.rows,revision:s.departures.revision};
    s=await step({throttle:1},180);
    assert.deepEqual({clock:s.progress.clock,elapsed:s.game.elapsed,walker:s.game.walker,rows:s.departures.rows,revision:s.departures.revision},frozen,'pause advanced clock/board/player');
    mark('paused-clock-and-board',s);await call({op:'pause_menu',action:'close'});
    await menuLoadSaturday();s=await walkToBoard('saturday-board');
    assert.notDeepEqual(s.departures.rows,mondayRows,'source Saturday load did not change scheduled rows');
    await capture('saturday-third','third');s=await capture('saturday-eye','eye');
    const owner={catalog:s.departures.catalog_sha256,cpu:s.departures.sign_cpu_bytes,gpu:s.departures.sign_gpu_bytes,placed:s.departures.sign_placements},generation=s.graphics.generation;
    const clock=s.progress.clock;await call({op:'gpu_destroy'});s=await ready('actual-device-recreated');
    assert(s.graphics.generation>generation,'actual GPU lifetime did not change');assert.equal(s.progress.clock,clock,'device restoration advanced scripted clock');
    assert.deepEqual({catalog:s.departures.catalog_sha256,cpu:s.departures.sign_cpu_bytes,gpu:s.departures.sign_gpu_bytes,placed:s.departures.sign_placements},owner,'GPU recovery changed authentic CPU/catalog/placement or retained GPU size');
    checkRows(s,lines);await capture('recreated-eye','eye');await capture('recreated-top','overhead');
    await call({op:'shutdown'});const result=await within(active.done,20000,'final save/owned-child exit timed out');
    assert.equal(result.code,0,log);assert(!/panicked|uncaptured GPU error/i.test(log),log);
    assert.equal(hash(boundedRead(binary,512*1024*1024)),binaryHash,'binary changed during scenario');passed=true;
  }catch(error){failure=error;}
  finally{
    try{
    clearTimeout(hardTimer);
    if(active&&!active.exited){if(active.confirmed)try{await send({op:'shutdown'},active.port);}catch{}
      await Promise.race([active.done,sleep(3000)]);if(!active.exited){active.child.kill();await Promise.race([active.done,sleep(3000)]);}}
    try{
      for(const s of seeds){assert.equal(hash(boundedRead(file(seed,s.slot),1024*1024)),s.sha256,'source seed profile was modified');assert.equal(hash(boundedRead(file(profile,s.slot),1024*1024)),s.sha256,'manual source slot was overwritten');}
    }catch(error){failure??=error;passed=false;}
    passed=passed&&!failure&&!!active?.exited;
    writeFileSync(join(out,'native.log'),log);writeFileSync(join(out,'last.json'),JSON.stringify({trace,last},null,2));
    writeFileSync(join(out,'result.json'),JSON.stringify({passed,correctness_only:true,performance_qualified:false,audio_output_checked:false,fast_correctness:true,
      scope:'actual source194 scheduled board, sourceCanvas sign in TPV/eye/top, ordinary9m approach, pause/menu Saturday load and real device recreation; no live ETA/transit service claim',
      binary,binary_sha256:binaryHash,departures:directory,catalog_sha256:catalogHash,timetable_shard:shard,timetable_sha256:hash(shardRaw),stop_sign_cache:cache,stop_sign_cache_sha256:cacheHash,
      seed_profile:seed,seed_slots:seeds.map(s=>({slot:s.slot,sha256:s.sha256,clock:s.data.clock})),placed_reference:placed,args:active?.args,owned_pid:active?.child.pid,cleanup_observed:!!active?.exited,
      fixed_steps:fixed.stats,captures,trace,error:failure?.stack??null},null,2));
    }finally{slot.out();}
  }
  if(failure)throw failure;assert(passed,'owned child cleanup incomplete');console.log(`Passed authentic native194 departures/sign smoke: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
  if(process.argv.includes('--self-test')){assert.equal(process.argv.length,3);selfTest();console.log('Native departures source-row/assertion CPU self-test passed (no game/device).');}
  else await main();
}
