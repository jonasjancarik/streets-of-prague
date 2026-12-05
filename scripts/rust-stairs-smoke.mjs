// Native surveyed-stair visual checkpoint. Screenshots require eye/TPV/top review;
// finite support and a drawn world alone do not prove individual treads rendered.
// Root owns the device run. Optional --surface-sheen --binary=PATH --facade-cache=PATH --noon.
import {spawn} from 'node:child_process';
import {mkdirSync, readFileSync, writeFileSync, existsSync, statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {resolve, join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {seedNoonSave,assertNoonResume} from './rust-smoke-noon.mjs';
import {pointer} from './rust-ui-pointer-check.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';

const root=resolve(import.meta.dirname,'..');
const option=name=>process.argv.slice(2).find(v=>v.startsWith(`--${name}=`))?.slice(name.length+3);
const noon=process.argv.includes('--noon'),surfaceSheen=process.argv.includes('--surface-sheen');
const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`);
const binaryHash=createHash('sha256').update(readFileSync(binary)).digest('hex');
const facadeCache=option('facade-cache')?resolve(root,option('facade-cache')):null;
if(facadeCache)assert(statSync(facadeCache).isDirectory(),'facade cache must be an existing directory');
const out=join(root,'docs/evidence/rust-stairs-smoke',`${Date.now()}-${process.pid}`);
assert(!existsSync(out));mkdirSync(out,{recursive:true});
const profile=join(out,'profile');
const rawTile=readFileSync(join(root,'public/data/ujezd_now/tiles/2_2.json'));
const tile=JSON.parse(rawTile),flight=tile.flights[0];
assert.equal(flight.t.length,13,'expected the actual thirteen-tread source flight');
assert.equal(flight.n.length,12);
const points=flight.t.flatMap(row=>Array.from({length:(row.length-1)/2},(_,i)=>[row[1+i*2],row[2+i*2]]));
const bounds=[Math.min(...points.map(p=>p[0])),Math.min(...points.map(p=>p[1])),Math.max(...points.map(p=>p[0])),Math.max(...points.map(p=>p[1]))];
assert(bounds[0]<-.5&&bounds[2]>-.5&&bounds[1]>37&&bounds[3]<43,'source stair footprint changed');
const source={tile:[2,2],flight_index:0,treads:flight.t.length,noses:flight.n.length,bounds,
  tile_sha256:createHash('sha256').update(rawTile).digest('hex'),flight};
const trace=[],captures=[],sleep=ms=>new Promise(r=>setTimeout(r,ms));
let child,done,port,hardTimer,confirmed=false,exited=false,log='',last;
let logName=noon?'native-initial.log':'native.log',noonSeed=null,materialReceipt=null;
const slot=await checkIn('bench','Exclusive native surveyed stair walking/visual correctness (no timing)');await slot.take();
async function within(promise,ms,label){let timer;try{return await Promise.race([promise,new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error(label)),ms);})]);}finally{clearTimeout(timer);}}
async function call(command){assert(confirmed&&!exited,'only the confirmed owned child may receive commands');last=await send(command,port);return last;}
function valid(s){
  assert.equal(s.handling,'physical');assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'invalid active stair support');
  assert(Number.isFinite(s.game.walker_support.gz),'walker lost actual tracked support');
  assert.equal(s.game.collisions,0,'ordinary stair path caused an unintended collision');
  assert.equal(s.follow_camera.error,null);assert.equal(s.eye_camera.error,null);assert(!s.camera_blocked);
  assert.equal(s.presentation_error,null,'foreground presentation lost ready source support');
  assert(s.detailed_avatar.gpu_ready);assert(!s.game.driving&&!s.game.walker.flight);
  return s;
}
function mark(label,s=last){assert(trace.length<40);trace.push({label,frame:s.frames,walker:s.game.walker,support:s.game.walker_support,
  terrain:s.terrain,ground:s.ground,level:s.level,camera:s.camera,eye:s.eye_camera,stairs:s.stairs??null});}
const fixed=fixedStepper({call,validate:valid,fast:true});
async function step(input={},count=1){return fixed.step(input,count);}
async function shot(name,view,pitch=0,yaw=0){
  await call({op:'view',view});await call({op:'orbit',yaw,pitch});
  await step({},30);
  await call({op:'capture',path:join(out,`${name}.png`)});
  const m=JSON.parse(readFileSync(join(out,`${name}.json`)));
  assert(m.capture_draw.world_draws>0,'captured scene omitted the world');
  if(surfaceSheen){assert(m.world_material_chunks?.[28]>0,'actual prepared granite tread pages absent');assert(m.capture_draw.granite_tread_draws>0&&m.capture_draw.granite_tread_triangles>0,'actual granite material not drawn');assert(m.world_material_chunks?.[29]>0,"actual same-page base-city kerb absent");if(name==='base-kerb-eye')assert(m.capture_draw.kerb_stone_draws>0&&m.capture_draw.kerb_stone_triangles>0,"actual nearest Source kerb not drawn at pedestrian eye");assert.equal(m.capture_draw.kerb_stone_fallback_draws,0,"Source kerb used generic fallback");assert.equal(m.capture_draw.granite_tread_fallback_draws,0,'granite material used generic fallback');assert(m.settings.graphics.material_controls.surveyed_granite_material_ready,'actual granite material kit unready');}
  if(view==='eye'){
    const s=valid(await call({op:'status'})),height=m.camera.eye[1]-s.ground;
    assert(height>.8&&height<2.4,`eye capture was not at pedestrian height (${height})`);
  }
  captures.push({name,view,camera:m.camera,draw:m.capture_draw,stairs:m.stairs??null});
}
async function walkTo(y,label){
  let s=valid(await call({op:'status'}));
  // The preceding pedestrian kerb look turns the actual walker. Restore the
  // ordinary northward heading before following this authored stair corridor.
  await call({op:'view',view:'eye'});
  await call({op:'orbit',yaw:Math.atan2(Math.sin(Math.PI/2-s.game.walker.h),Math.cos(Math.PI/2-s.game.walker.h)),pitch:0});
  s=await step();
  for(let i=0;i<480&&s.game.walker.y<y;i++)s=await step({throttle:1});
  assert(s.game.walker.y>=y,`ordinary walking did not reach ${label}`);
  assert(Math.abs(s.game.walker.x+.5)<.35,'stair walk drifted away from its real corridor');
  await step();mark(label,s);return s;
}
async function launch(extra=[]){
  assert(!child||exited,'old owned child must retire before noon resume');
  assert.equal(createHash('sha256').update(readFileSync(binary)).digest('hex'),binaryHash,'executable changed before launch');
  confirmed=false;exited=false;log='';clearTimeout(hardTimer);
  const reservation=createServer();await new Promise((r,j)=>{reservation.once('error',j);reservation.listen(0,'127.0.0.1',r);});
  port=reservation.address().port;await new Promise((r,j)=>reservation.close(e=>e?j(e):r()));
  const args=['--stream','--source-atmosphere',...(surfaceSheen?['--rapier-r1','--rapier-r2']:[]),'--scripted','--mute','--test-render-hz','5','--diagnostics','basic',...(!extra.includes('--resume')?['--at=-0.5,34']:[]),
    '--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,
    '--test-port',String(port),'--width','960','--height','640',...(facadeCache?['--facade-cache',facadeCache]:[]),...extra];
  child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
  let launchError;
  done=new Promise(r=>{child.on('error',error=>{exited=true;launchError=String(error);});child.on('exit',()=>{exited=true;});child.on('close',(code,signal)=>r(launchError?{error:launchError}:{code,signal}));});
  child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);hardTimer=setTimeout(()=>child.kill(),240000);
  const listenUntil=Date.now()+20000;
  while(Date.now()<listenUntil){assert(!exited,log);const plain=log.replace(/\x1b\[[0-9;]*m/g,'');if(plain.split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){confirmed=true;break;}await sleep(30);}
  assert(confirmed,'owned child did not confirm its dynamic API port');
  const until=Date.now()+90000;let s;
  while(Date.now()<until){assert(!exited,log);s=await call({op:'status'});if(s.ready&&s.graphics.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy)return valid(s);await sleep(50);}
  throw Error('native stair scene did not become GPU/coarse/resume ready');
}
async function materialSettingsAndRecovery(){
  const ui=pointer(call),before=await call({op:'status'}),start=before.settings.graphics.material_controls.close_relief;
  const frozen=s=>({clock:s.progress.clock,walker:s.game.walker,car:s.game.car,elapsed:s.game.elapsed,steps:s.physics.scene.steps});
  const held=frozen(before),generation=before.graphics.generation;
  const customFile=join(profile,'kv-'+Buffer.from('graphicsCustom').toString('hex')+'.json');
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();
  let s=await ui.ready('settings',(_,s)=>s.settings.page==='Materials');
  assert(s.settings.graphics.material_controls.ready,'actual material controls unavailable');
  const original=structuredClone(s.settings.graphics.source_inputs);
  for(const on of [!start,start]){
    await ui.item('settings',1);s=await call({op:'status'});
    assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);
    assert.equal(s.settings.graphics.material_controls.close_relief,on);
    assert.equal(JSON.parse(readFileSync(customFile,'utf8')).closeRelief,on,'Source closeRelief not persisted');
    const inputs=structuredClone(s.settings.graphics.source_inputs);inputs.tier=original.tier;inputs.close_relief=original.close_relief;
    assert.deepEqual(inputs,original,'close relief changed another quality consumer');assert.deepEqual(frozen(s),held,'surface settings moved body or Source clock');
    await shot('granite-relief-'+(on?'on':'off')+'-eye','eye',-.6);
  }
  await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');
  s=await call({op:'status'});assert(s.pause_menu.state.open&&s.game.paused);
  await call({op:'gpu_destroy'});const until=Date.now()+90000;
  for(;;){s=await call({op:'status'});if(s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.ground_ready&&s.physics.ready)break;assert(Date.now()<until,'bounded same-source granite recovery');await sleep(30);}
  assert(s.game.paused);assert.deepEqual(frozen(s),held,'GPU recovery changed paused stair body or clock');
  assert.equal(s.settings.graphics.material_controls.close_relief,start);assert.equal(JSON.parse(readFileSync(customFile,'utf8')).closeRelief,start);
  await shot('granite-paused-recovered-eye','eye',-.6);await ui.item('pause',0);
  materialReceipt={source_close_relief:start,persisted:JSON.parse(readFileSync(customFile,'utf8')),same_paused_body_clock:true,whole_presets_qualified:false,base_kerb_coordinate_qualified:true};
}
async function stopOwned(){
  await call({op:'shutdown'});const result=await within(done,20000,'native stair final save/exit timed out');assert.equal(result.code,0,log);
  assert(!/panicked|uncaptured GPU error/i.test(log),log);clearTimeout(hardTimer);writeFileSync(join(out,logName),log);
}
try{
  let s=await launch();
  if(noon){
    noonSeed=await seedNoonSave({out,profile,call,stop:stopOwned});
    logName='native.log';s=await launch(['--resume','hand:1']);assertNoonResume(s,noonSeed);
  }
  // Source chooses a supported foot spawn near --at; it is not an exact pose
  // setter. Walk the short actual approach and turn with ordinary controls.
  assert(Math.hypot(s.game.walker.x+.5,s.game.walker.y-34)<4,'cold stair spawn is outside the actual approach');
  const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
  for(let n=0;n<480;n++){
    const w=s.game.walker,d=Math.hypot(w.x+.5,w.y-34);
    if(d<.12)break;
    await call({op:'view',view:'eye'});
    await call({op:'orbit',yaw:wrap(Math.atan2(34-w.y,-.5-w.x)-w.h),pitch:0});
    s=await step({throttle:d<.5?.25:.55});
    assert(n<479,'ordinary stair approach is obstructed');
  }
  await call({op:'orbit',yaw:wrap(Math.PI/2-s.game.walker.h),pitch:0});
  for(let n=0;n<30;n++)s=await step({});
  assert(Math.abs(wrap(s.game.walker.h-Math.PI/2))<.01,'ordinary stair turn did not face north');mark('cold-start',s);
  for(const view of ['third','eye','overhead'])await shot(`before-${view}`,view);
  await shot('before-eye-down','eye',-.6);
  if(surfaceSheen){
    // Same cold foot, actual nearest sett boundary(0.2316824,34.0298728),
    // 0.732292m east: ordinary look input, never a body/geometry placement.
    const near=[0.23168243352018453,34.02987282763062];const s=await call({op:'status'});const d=[near[0]-s.game.walker.x,near[1]-s.game.walker.y];
    const yaw=Math.atan2(d[1],d[0])-s.game.walker.h;const pitch=-Math.atan2(s.camera.eye[1]-s.ground,Math.hypot(...d));
    await shot('base-kerb-eye','eye',pitch,yaw);
  }
  await call({op:'view',view:'third'});
  s=await walkTo(39,'during-stairs');
  for(const view of ['eye','third','overhead'])await shot(`during-${view}`,view);
  await shot('during-eye-down','eye',-.6);
  if(surfaceSheen)await materialSettingsAndRecovery();
  await call({op:'view',view:'third'});
  s=await walkTo(42.5,'after-stairs');
  assert(s.game.distance_walked>8&&s.game.distance_walked<12,'ordinary stair traversal distance was unexpected');
  for(const view of ['eye','third','overhead'])await shot(`after-${view}`,view);
  s=valid(await call({op:'status'}));mark('finished',s);
  await stopOwned();
  assert.equal(createHash('sha256').update(readFileSync(binary)).digest('hex'),binaryHash,'executable changed');
  writeFileSync(join(out,'result.json'),JSON.stringify({correctness_only:true,visual_review_required:true,
    individual_tread_draw_count_qualified:surfaceSheen,material_check:materialReceipt,scope:'actual source thirteen-tread flight input; ordinary north walking and finite support; inspect pedestrian, TPV and overhead captures for rendered geometry',
    binary,binary_sha256:binaryHash,facade_cache:facadeCache,noon_source_save_seed:noonSeed,source,trace,captures},null,2));
  console.log(`Passed ordinary stair-corridor walking/support; inspect ${captures.length} captured views: ${out}`);
}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}try{await within(done,3000,'cleanup wait');}catch{}if(!exited){child.kill();try{await within(done,3000,'cleanup kill');}catch{}}}
  clearTimeout(hardTimer);writeFileSync(join(out,logName),log);writeFileSync(join(out,'last.json'),JSON.stringify({noon_source_save_seed:noonSeed,source,trace,captures,material_check:materialReceipt,last},null,2));slot.out();
}
