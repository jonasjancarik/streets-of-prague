// Root owns execution/device review. --self-test is CPU-only.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {readFileSync,writeFileSync,mkdirSync,statSync,existsSync,renameSync,readdirSync} from 'node:fs';
import {createServer} from 'node:net';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import proj4 from 'proj4';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {onPolygons} from '../src/map/geo.ts';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper,validateBriefWait,validateBriefOwnedDrive,selfTest as fixedStepTest} from './rust-fixed-steps.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {projection,checkSeed,nearestFrontDoor} from './rust-courier-smoke.mjs';
import {originalHatch} from './rust-courier-route.mjs';
import {observe,check as checkR1,checkFacadeCapture,selfTest as oldTest} from './rust-rapier-r1-check.mjs';
import {authenticateInitialFacadeCache} from './rust-facade-cache-auth.mjs';
import {westernPlan,observeWestern,westernWalkingAllowance} from './rust-rapier-underpass-check.mjs';
import {selfTest as treeWalkTest} from './rust-rapier-underpass-tree-walk.mjs';
import {waitWeather,weatherCapture} from './rust-weather-check.mjs';
import {sourceGpuProfile,acceptedRenderSamples,checkGroundSpacing,checkGlobalLook,checkRoofQuality,checkCanopyQuality,checkManualQuality,manualQualityProbeStation,selfTestManualQualityPublication} from './rust-first-person-check.mjs';
import {checkControlsHelp} from './rust-controls-help-check.mjs';
import {checkStartScreen,selfTestStartPlaces} from './rust-start-screen-check.mjs';
import {padStepper} from './rust-gamepad-check.mjs';
import {requireFullStopMetadata,validateSpec,launcherPrepared,launcherArguments,launchStart,fileIdentity} from './rust-package-windows.mjs';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
import {sceneBudget} from './rust-physics-scene-budget.mjs';
import {linkedNewStart,linkedStartArguments,startupStockPlan,checkStartupInputs,validateNewFoot} from './rust-startup-stock-check.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms));
// App::fail emits precisely an ERROR sop_native record with only message;
// recoverable records carrying an error field are not fatal declarations.
export function nativeFatal(line){
  line=line.replace(/\x1b\[[0-9;]*m/g,'').trim();
  try{const r=JSON.parse(line);if(r.level==='ERROR'&&r.target==='sop_native'&&typeof r.fields?.message==='string'&&Object.keys(r.fields).length===1)return r.fields.message.slice(0,2048);}catch{}
  if(/^Error: |^thread .+ panicked at |\bERROR\s+sop_native:\s+message=/.test(line))return line.slice(0,2048);
  return null;
}
function ownedChildFailure(a,kind){
  const info={pid:a.child.pid??null,kind,phase:a.confirmed?'running':'startup',
    classification:kind==='launch'||kind==='log_bound'?'setup':kind==='fatal'||a.confirmed?'game':'setup',last_fatal:a.last_fatal??null,exit:a.exit??null};
  const error=Error(`owned native child ${info.pid??'unstarted'} ${kind}: ${info.last_fatal??JSON.stringify(info.exit)}`);
  error.native_child=info;return error;
}
export function observeOwnedChild(a){
  a.commands=new AbortController();
  const fail=kind=>{if(!a.commands.signal.aborted)a.commands.abort(ownedChildFailure(a,kind));};
  a.done=new Promise(resolve=>{
    a.child.once('error',e=>{a.exited=true;a.exit={error:String(e)};fail('launch');resolve(a.exit);});
    a.child.once('exit',(code,signal)=>{a.exited=true;a.exit={code,signal};fail('exit');});
    a.child.once('close',()=>resolve(a.exit)); // Drain the real final stderr too.
  });
  for(const stream of [a.child.stdout,a.child.stderr]){
    let tail='';stream.setEncoding('utf8');
    stream.on('data',text=>{
      if(Buffer.byteLength(a.log)+Buffer.byteLength(text)>4*1024*1024){a.overflow=true;fail('log_bound');a.child.kill();return;}
      a.log+=text;const lines=(tail+text).split('\n');tail=lines.pop().slice(-4096);
      for(const line of lines){const fatal=nativeFatal(line);if(fatal){a.last_fatal=fatal;fail('fatal');}}
    });
    stream.on('end',()=>{const fatal=nativeFatal(tail);if(fatal){a.last_fatal=fatal;fail('fatal');}});
  }
}
export async function ownedCommand(a,command,{onTiming}={}){
  a.commands.signal.throwIfAborted();
  try{return await send(command,a.port,{signal:a.commands.signal,onTiming});}catch(error){
    // Windows can deliver the pipe/socket close just before the actual child
    // exit event. Allow only that failed connection a bounded event-drain turn;
    // a still-live child retains the original transport failure, without retry.
    if(['ECONNRESET','ECONNREFUSED','EPIPE'].includes(error.code)||error.message==='native command connection closed without a response')
      await Promise.race([a.done,sleep(100)]);
    a.commands.signal.throwIfAborted();throw error;
  }
}
export async function selfTestOwnedChild(){
  const {getEventListeners}=await import('node:events');
  const fatal={level:'ERROR',fields:{message:'city render extraction: unsupported city car class'},target:'sop_native'};
  const refusal={error:'actual packet refusal',static_tram:{projection:{rails:{errors:[{ticket:'54_62',error:'Uncovered',point:[-3745.73820106975,-2624.442678087261]}]}}}};
  const preparing='native presentation is preparing; retained packets do not yet share the current camera';
  const captureFault={error:preparing,scripted_first_producer_error:refusal.error};
  assert.equal(nativeFatal(JSON.stringify(fatal)),fatal.fields.message);
  assert.equal(nativeFatal(JSON.stringify({...fatal,fields:{message:'recoverable',error:'ordinary diagnostic'}})),null);
  assert.equal(nativeFatal(JSON.stringify({...fatal,level:'WARN'})),null);
  const program=`const net=require('node:net'),kind=process.argv[1];let calls=0;
    if(kind==='setup')process.exit(7);
    net.createServer(c=>c.once('data',()=>{
      calls++;
      if(kind==='fatal'){process.stderr.write(JSON.stringify(${JSON.stringify(fatal)})+'\\n');setTimeout(()=>process.exit(1),20);}
      else if(kind==='exit')process.exit(7);
      else if(kind==='reply'){c.end(JSON.stringify(${JSON.stringify(refusal)})+'\\n');setTimeout(()=>process.exit(0),20);}
      else if(kind==='capture_fault'){c.end(JSON.stringify(${JSON.stringify(captureFault)})+'\\n');setTimeout(()=>process.exit(0),20);}
      else if(kind==='capture_wait'&&calls===1)c.end(JSON.stringify({error:${JSON.stringify(preparing)}})+'\\n');
      else{c.end(JSON.stringify({ok:true,place:'Újezd'})+'\\n');setTimeout(()=>process.exit(0),20);}
    })).listen(0,'127.0.0.1',function(){console.log('owned-test-port='+this.address().port)});`;
  const records=[];
  for(const kind of ['setup','fatal','exit','success','reply','capture_fault','capture_wait']){
    const child=spawn(process.execPath,['-e',program,kind],{windowsHide:true,stdio:['ignore','pipe','pipe']}),a={child,log:'',confirmed:false,exited:false};
    observeOwnedChild(a);
    try{
      if(kind==='setup'){
        await a.done;
        a.port=1;await assert.rejects(ownedCommand(a,{op:'status'}),e=>e.native_child?.classification==='setup'&&e.native_child.pid===child.pid);
      }else{
        const until=Date.now()+3000;while(!a.log.includes('owned-test-port=')&&!a.exited&&Date.now()<until)await sleep(5);
        const port=Number(/owned-test-port=(\d+)/.exec(a.log)?.[1]);assert(port>0,a.log);a.confirmed=true;a.port=port;
        const started=Date.now();let timer;
        try{
          const timings=[];
          const request=Promise.race([ownedCommand(a,{op:kind.startsWith('capture_')?'capture':'status'},{onTiming:t=>timings.push(t)}),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('owned-child fail-fast CPU deadline')),3000);})]);
          if(kind==='success'||kind==='capture_wait')assert.deepEqual(await request,{ok:true,place:'Újezd'});
          else if(kind==='reply'||kind==='capture_fault')await assert.rejects(request,e=>{
            const expected=kind==='reply'?refusal:captureFault;
            assert.equal(e.message,expected.error);assert.deepEqual(e.native_reply,expected);
            assert.equal(Object.getOwnPropertyDescriptor(e,'native_reply').enumerable,false);
            assert.equal(e.native_child,undefined);return true;
          });
          else await assert.rejects(request,e=>e.native_child?.classification==='game'&&e.native_child.pid===child.pid
            &&(kind==='fatal'?e.native_child.last_fatal===fatal.fields.message:e.native_child.exit?.code===7));
          assert.equal(timings.length,kind==='capture_wait'?2:1,'only preparation without a producer fault may retry');
          records.push({kind,rpc_wall_ms:Date.now()-started});
        }finally{clearTimeout(timer);}
        assert.equal(getEventListeners(a.commands.signal,'abort').length,0,'settled command retained an abort listener');
        await a.done;
      }
      assert(a.exited);assert.equal(a.last_fatal??null,kind==='fatal'?fatal.fields.message:null);
    }finally{if(!a.exited){child.kill();await a.done;}}
  }
  console.log(JSON.stringify({passed:true,owned_child_cases:7,records,game_or_gpu_launched:false}));
}
export function validatePrahaReply(s,scenarioValidate,briefWhenWaiting=false,briefOwnedDrive=false,command=null){
  if(s.brief_wait){assert(briefWhenWaiting&&(!command||command.op==='step'&&command.brief_when_waiting===true),'compact wait was not requested');validateBriefWait(s);validatePrahaReply(s.validation,scenarioValidate);return s;}
  if(s.brief_owned_drive){assert(briefOwnedDrive&&(!command||command.op==='step'&&command.brief_owned_drive===true),'compact owned drive was not requested');validateBriefOwnedDrive(s);}
  assert.equal(s.handling,'physical');assert(!s.physics?.error&&!s.physics?.scene?.fault&&!s.physics?.io?.upgrade?.error,JSON.stringify(s.physics));assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));assert.equal(s.presentation_error,null);scenarioValidate?.(s);return s;
}
const hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
// Observer-only ordinary foot controls around the ACTUAL parked Hatch. These
// corners are not a WalkingWay, placement change or a world/body collision fix.
function parkedReviewCandidates(s,goal){
  const c=s.game.car,w=s.game.walker,g=c.interaction_geometry;
  assert(g&&[c.x,c.y,c.h,g.length,g.width].every(Number.isFinite)&&g.length>0&&g.width>0);
  const co=Math.cos(c.h),si=Math.sin(c.h),local=p=>{const x=p[0]-c.x,y=p[1]-c.y;return[x*co+y*si,-x*si+y*co];};
  const a=local([w.x,w.y]),b=local(goal);
  if(a[1]*b[1]>=0||Math.abs(a[0])>g.length/2+.8)return[];
  assert(Math.hypot(c.vx,c.vy)<.1,'review bypass requires actual parked body');
  const door=Math.max(0,...g.doors.map(d=>Math.abs(d.front-d.back))),width=g.width/2+door+.6,length=g.length/2+.8,side=Math.sign(a[1]);
  const world=([x,y])=>[c.x+x*co-y*si,c.y+x*si+y*co];
  const candidates=[-length,length].map(x=>[[a[0],side*width],[x,side*width],[x,-side*width]].map(world));
  const cost=points=>{let p=[w.x,w.y],sum=0;for(const q of [...points,goal]){sum+=Math.hypot(q[0]-p[0],q[1]-p[1]);p=q;}return sum;};
  return candidates.sort((a,b)=>cost(a)-cost(b));
}
const slotPath=(p,s)=>join(p,'kv-'+Buffer.from('save:'+s).toString('hex')+'.json');
export function initializingStatus(s){
  assert(s&&typeof s==='object','actual native status required');
  assert(!s.error&&!s.failure&&!s.physics?.error&&!s.physics?.scene?.fault&&!s.physics?.io?.upgrade?.error,
    `native initialization failure: ${JSON.stringify(s)}`);
  if(s.game)return false;
  assert.equal(s.ready,false,'unexpected pre-game status; initializing native replies ready:false');
  return true;
}
async function readinessSelfTest(){
  assert(initializingStatus({ready:false}));
  assert(!initializingStatus({ready:false,game:{elapsed:0}}));
  for(const s of [{},{ready:true},{ready:false,error:'real IO error'},{ready:false,failure:'real initialization failure'},
    {ready:false,physics:{error:'actual source refusal'}}])assert.throws(()=>initializingStatus(s));
  const validation={handling:'physical',presentation_error:null,tile_errors:[],physics:{scene:{fault:false}}};
  const batch={requested:1,completed:0,reason:'ground',dt:1/60,simulation_seconds:0};
  const brief={brief_wait:true,validation_scope:'praha_r1_r2_v1',batch,game:{paused:false},validation};
  let observed=0;assert.equal(validatePrahaReply(brief,s=>{assert.equal(s,validation);observed++;},true),brief);assert.equal(observed,1);
  assert.throws(()=>validatePrahaReply(brief,null),/compact wait was not requested/);
  const request={op:'step',dt:1/60,input:{},count:1,brief_when_waiting:true};
  assert.equal(validatePrahaReply(brief,null,true,false,request),brief);
  for(const command of [{op:'status'},{...request,brief_when_waiting:false}])assert.throws(()=>validatePrahaReply(brief,null,true,false,command),/compact wait was not requested/);
  // Product Start's actual call wrapper has no scenario; preserve its explicit
  // request opt-in through the SAME fixedStepper zero-completed retry pipeline.
  let requests=0;const complete={...validation,game:{paused:false},batch:{...batch,completed:1,reason:'complete',simulation_seconds:1/60}};
  const product=fixedStepper({fast:true,briefWhenWaiting:true,call:async command=>validatePrahaReply(requests++===0?brief:complete,null,true,false,command),validate:s=>validatePrahaReply(s,null,true)});
  assert.equal(await product.step({},1),complete);assert.equal(requests,2);assert.equal(product.stats.brief_wait_replies,1);assert.equal(product.stats.completed,1);

  for(const bad of [{...validation,presentation_error:'actual renderer refusal'},{...validation,tile_errors:['actual tile refusal']},{...validation,physics:{error:'actual physics refusal'}}]){
    assert.throws(()=>validatePrahaReply(bad));assert.throws(()=>validatePrahaReply({...brief,validation:bad},null,true));
  }
}
function read(p,limit){assert(statSync(p).size<=limit,'bounded input: '+p);return readFileSync(p);}
// The authenticated Source vehicle trajectory fixture is 5.6MiB. Its evidence
// hash has a separate input allowance; ordinary source files keep their 4MiB cap.
const evidenceInputLimit=p=>p==='rust/tests/fixtures/vehicles.json'?8*1024*1024:4*1024*1024;
// Native capture/status JSON and this observer's JSON writer share one envelope.
// Asset/source inputs retain their separate, smaller authenticated read limits.
export const STATUS_JSON_LIMIT=16*1024*1024;
export function readCaptureStatus(p){return JSON.parse(read(p,STATUS_JSON_LIMIT));}
// The capture owns its accepted HDR/AA/target receipt, including Source0 ->1.
export function validateCaptureSamples(s){
  assert.equal(s.capture_samples,acceptedRenderSamples(s));
  assert(s.capture_draw,'actual Source capture draw report missing');
  return s.capture_samples;
}
// Retain the exact supplied physics record without duplicating growing rosters
// inside last.json. A scoped validation projection is explicitly partial.
export function storeTracePhysics(out,index,physics,validationScope=null){
  assert(Number.isInteger(index)&&index>=0&&index<64,'bounded trace mark index');
  if(physics===undefined)return undefined;
  const file='trace-physics-'+String(index).padStart(2,'0')+'.json',raw=JSON.stringify(physics,null,2),bytes=Buffer.byteLength(raw);
  assert(bytes<=STATUS_JSON_LIMIT,'bounded trace physics record');
  writeFileSync(join(out,file),raw,{flag:'wx'});
  return{file,bytes,sha256:hash(raw),complete:validationScope===null,validation_scope:validationScope};
}
function json(p,v){const b=JSON.stringify(v,null,2);assert(Buffer.byteLength(b)<=STATUS_JSON_LIMIT);writeFileSync(p,b);}
export function sourceSceneHome(index,mapped,car,tile,landmarks=[]){
  assert([car.x,car.y,...index.origin,index.tile].every(Number.isFinite)&&index.tile>0);
  const home=[car.x,car.y].map((v,i)=>Math.floor((v+index.origin[i])/index.tile));
  assert.deepEqual([tile.i,tile.j],home,'actual fresh Original tile/source mismatch');
  const [x0,y0,x1,y1]=tile.box;
  // Source mappedSpots excludes mapped bins inside the actual effective
  // building solids or road+sett+dirt carriageway, after Source f32 decode.
  const ipr=tile.ipr!=null;
  const buildings=[...tile.buildings.filter(b=>(b.minh??0)<3&&(!ipr||b.noIpr===true)).map(b=>b.rings),
    ...(ipr?tile.solid??[]:[]),...landmarks.filter(l=>l.solid===true&&l.tiles.includes(home.join('_'))).flatMap(l=>l.polygons)];
  const inside=onPolygons(buildings),onRoad=onPolygons(['road','sett','dirt'].flatMap(k=>tile.roads[k]??[]));
  const rows=mapped.points.flatMap((p,row)=>mapped.kinds[p[2]]==='bin'
    &&Math.fround(p[0])>=x0&&Math.fround(p[0])<x1&&Math.fround(p[1])>=y0&&Math.fround(p[1])<y1
    &&!inside(Math.fround(p[0]),Math.fround(p[1]))&&!onRoad(Math.fround(p[0]),Math.fround(p[1]))?[row]:[]);
  assert(rows.length<=32,'fresh home exceeds the actual Scene prop profile');
  return{home,rows};
}
export function sourcePlan(index,reference,mapped,tile){
  assert.equal(index.area,'praha');
  const project=p=>proj4(projection(reference),projection(index),p);
  const rows=[16071,16072].map(row=>{const p=mapped.points[row];assert(p&&mapped.kinds[p[2]]==='bin');return {row,point:p.slice(0,2).map(Math.fround)};});
  // Back along the genuine, already-driven Petřínská segment before the
  // shallow forward curb approach. The shorter old row16072 approach now meets
  // admitted standing-tree cells; neither those cells nor source rows change.
  const edge=tile.drive.find(e=>e.id==='25674684>25674694>0');
  assert(edge?.name==='Petřínská'&&edge.pts.length===4,'actual Petřínská source edge required');
  const a=edge.pts[1],b=edge.pts[2],length=Math.hypot(b[0]-a[0],b[1]-a[1]),end=project([70.15,-212.37]);
  assert(length>22&&Math.hypot(...b.map((v,i)=>v-end[i]))<.01);
  const reverse=b.map((v,i)=>v+(a[i]-v)*22/length);
  const north=tile.drive.find(e=>e.id==='25674694>7874933580>0');
  const tree=tile.trees?.find(p=>Math.abs(p[0]+4113.3)<.001&&Math.abs(p[1]-2235.1)<.001);
  const trunk_approach=north&&tree?{tile:[52,61],tree:tree.slice(0,2).map(Math.fround),
    road:{id:north.id,name:north.name,points:north.pts.map(p=>p.slice(0,2)),level:0},
    scope:'actual authored Janackovo road and mapped tree; local ordinary controls, not a DriveWay/access certificate'}:null;
  if(trunk_approach)assert(north.name==='Janáčkovo nábřeží'&&north.pts.length===2&&!north.bridge,'actual level0 north road required');
  return {home:[52,61],contact_row:16071,rows,trunk_approach,
    contact_reverse_point:reverse,
    contact_reverse_source:{edge:edge.id,segment:[a,b],distance:22,
      scope:'ordinary reverse along the already-driven mapped one-way segment; not a legal DriveWay claim'},
    approach_points:[[.06,-209.74],[.34,-217.46],[10.62,-216.71],[70.15,-212.37]].map(project),
    walking_point:project([78,-211]),
    route_scope:'existing qualified Zborovska/Petrinska geographic review waypoints reprojected to actual Praha; ordinary collision/support remain authoritative'};
}
// Native Pause retains the last row, including Weather (4). Follow the
// shorter direction in the nine-item menu without extending the input guard.
export async function selectSavedGames(call){
  const rows=9, target=2;
  let s=await call({op:'pause_menu',action:'toggle'});
  for(let n=0;n<5;n++){
    const {open,selected}=s.pause_menu.state;
    assert(open&&Number.isInteger(selected)&&selected>=0&&selected<rows);
    if(selected===target)return s;
    const down=(target-selected+rows)%rows;
    s=await call({op:'pause_menu',action:down<rows-down?'down':'up'});
  }
  assert(s.pause_menu.state.open);
  assert.equal(s.pause_menu.state.selected,target);
  return s;
}

export async function selfTest(projectRoot=root){
  for(let selected=0;selected<9;selected++){
    const state={open:false,selected};
    const actions=[];
    await selectSavedGames(async ({action})=>{
      actions.push(action);
      if(action==='toggle')state.open=!state.open;
      else state.selected=(state.selected+(action==='down'?1:8))%9;
      return {pause_menu:{state}};
    });
    assert.equal(state.selected,2);
    assert(actions.length<=5);
    if(selected===4)assert.deepEqual(actions,['toggle','up','up']);
  }
  const root=resolve(projectRoot);selfTestProductFootGuard();selfTestManualQualityPublication();assert.equal(graphicsInput([]),null);for(const tier of ['auto','ultra','high','medium','low','lowest'])assert.equal(graphicsInput(['--graphics='+tier]),tier);for(const args of [['--graphics=custom'],['--graphics=high','--graphics=low']])assert.throws(()=>graphicsInput(args));oldTest();selfTestStartPlaces();await readinessSelfTest();await fixedStepTest();await treeWalkTest();const index=JSON.parse(read(join(root,'public/data/praha_now/index.json'),2*1024*1024)),reference=JSON.parse(read(join(root,'public/data/ujezd_now/index.json'),2*1024*1024));
  const p=sourcePlan(index,reference,JSON.parse(read(join(root,'public/data/praha_now/street-furniture.json'),2*1024*1024)),JSON.parse(read(join(root,'public/data/praha_now/tiles/52_61.json'),2*1024*1024)));
  for(const q of [...p.rows.map(r=>r.point),...p.approach_points,p.walking_point,p.contact_reverse_point])assert.deepEqual(q.map((v,a)=>Math.floor((v+index.origin[a])/index.tile)),p.home,'first contact path escaped real Home');
  assert.throws(()=>sourcePlan(index,reference,JSON.parse(read(join(root,'public/data/praha_now/street-furniture.json'),2*1024*1024)),{drive:[]}));
  assert.equal(p.trunk_approach.road.id,'25674694>7874933580>0');assert.deepEqual(p.trunk_approach.tree,[-4113.2998046875,2235.10009765625]);
  assert.equal(p.contact_row,16071);assert.deepEqual(p.rows[0].point,[-4113.7998046875,2225.89990234375]);
  assert(Math.abs(Math.hypot(...p.contact_reverse_point.map((v,i)=>v-p.contact_reverse_source.segment[1][i]))-22)<1e-9);
  // The genuine rider route saved Foot south of the original Home boundary.
  const mapped=JSON.parse(read(join(root,'public/data/praha_now/street-furniture.json'),2*1024*1024));
  const south=JSON.parse(read(join(root,'public/data/praha_now/tiles/52_60.json'),2*1024*1024));
  const savedCar={x:-4195.946455907172,y:2175.427868640142};
  assert.deepEqual(sourceSceneHome(index,mapped,savedCar,south),{home:[52,60],rows:[16060]});
  assert.throws(()=>sourceSceneHome(index,mapped,savedCar,{...south,j:61}));
  const newHome=JSON.parse(read(join(root,'public/data/praha_now/tiles/52_63.json'),2*1024*1024)),landmarks=JSON.parse(read(join(root,'public/data/praha_now/landmarks.json'),4*1024*1024));
  const newCar={x:-4244.633762503136,y:2781.068822139243},placed=[15484,15549,15612,16143,16210];
  assert.deepEqual(sourceSceneHome(index,mapped,newCar,newHome,landmarks),{home:[52,63],rows:placed});
  for(const [row,solid] of [[15256,5],[16036,21]]){
    const [x,y]=mapped.points[row].map(Math.fround);assert(onPolygons([newHome.solid[solid]])(x,y),'actual IPR solid excludes mapped row');
  }
  assert.deepEqual(sourceSceneHome(index,mapped,newCar,{...newHome,solid:[]},landmarks).rows,[15256,15484,15549,15612,16036,16143,16210]);
  assert.deepEqual(sourceSceneHome(index,mapped,{x:-4193,y:2281},JSON.parse(read(join(root,'public/data/praha_now/tiles/52_61.json'),2*1024*1024)),landmarks).rows,p.rows.map(r=>r.row));
  assert.throws(()=>assert.deepEqual(sourceSceneHome(index,mapped,newCar,newHome,landmarks).rows,placed.slice(1)),'still requires EVERY placed row');
  assert.throws(()=>sourceSceneHome(index,mapped,newCar,south,landmarks));
  assert(Math.hypot(p.rows[1].point[0]+4113.1,p.rows[1].point[1]-2217.7)<.001);console.log('Praha R1 source/projection observer checks passed; no game/device.');
  const tile=JSON.parse(read(join(root,'public/data/praha_now/tiles/51_61.json'),2*1024*1024)),west=westernPlan(tile,p);
  const allowance=westernWalkingAllowance({length:521.8677697983118,start_gap:10.159359615312598,points:Array(67)});
  assert.equal(allowance.max_steps,33712);assert.equal(allowance.first_way_length,521.8677697983118);
  assert.equal(westernWalkingAllowance({length:1,start_gap:0,points:[[0,0],[1,0]]}).max_steps,7200);
  assert.throws(()=>westernWalkingAllowance({length:1000,start_gap:0,points:[[0,0],[1000,0]]}));
  assert.equal(west.tunnel_id,'300107604>300107605>0');assert(west.movement_scope.includes('against mapped direction'));
  assert.deepEqual(west.entry,[-4494.36,2335.49]);assert.deepEqual(west.exit,[-4483.53,2356.51]);
  for(const q of [...west.west,west.entry,west.exit,...west.tunnel])assert([51,52].includes(Math.floor((q[0]+index.origin[0])/index.tile))&&Math.floor((q[1]+index.origin[1])/index.tile)===61,'declared review point escaped two-tile source scope');
  const bad=structuredClone(tile);bad.walk.find(e=>e.id===west.tunnel_id).level=0;assert.throws(()=>westernPlan(bad,p));
}
// Existing isolated Source preference store only; never modify the seed/game.
export function graphicsInput(argv){const values=argv.filter(a=>a.startsWith('--graphics='));assert(values.length<=1,'one canonical graphics preference input');const value=values[0]?.slice(11)??null;assert(value===null||['auto','ultra','high','medium','low','lowest'].includes(value),'ordinary fixed Source tier or Auto required');return value;}
// Native FileStorage stores localStorage's exact string, despite its .json
// filename. Quoting it would make Choice::parse reject High and load Auto.
export function writeGraphicsInput(profile,value){
 if(value===null)return null;graphicsInput(['--graphics='+value]);
 const path=join(profile,'kv-'+Buffer.from('graphics').toString('hex')+'.json');
 writeFileSync(path,value,{flag:'wx'});const raw=readFileSync(path,'utf8');assert.equal(raw,value);
 return{choice:value,bytes:Buffer.byteLength(raw),sha256:hash(raw),encoding:'raw Source localStorage string'};
}
export function verifyGraphicsInput(state,wanted){
 if(wanted===null)return;
 assert.equal(state.settings?.graphics?.stored?.choice,wanted,'observer-setup: actual initial graphics choice differs from canonical profile input');
 if(wanted!=='auto')assert.equal(state.settings.graphics.source_inputs.tier,wanted,'observer-setup: actual initial drawn tier differs from fixed input');
}
export function sourceFootOrigin(seed,index,reference,allowSavedGeography=false){
  const initial=checkSeed(seed,index);
  if(!allowSavedGeography){const original=proj4('EPSG:4326',projection(reference),[seed.lon,seed.lat]);assert(Math.hypot(original[0]-2.7,original[1]+184)<.003,'genuine same-geography foot seed required');}
  return initial;
}

// The existing full-city product contract supplies its own18flags and model
// inputs. This is path binding for the owned correctness child, not a preset.
export function fullProductLaunch({project,index,point,profile,option,data=join(project,'public/data/praha_now')}){
  const spec=validateSpec(JSON.parse(read(join(project,'scripts/rust-windows-full-runtime-assets.json'),256*1024))),launcher=spec.launchers.find(l=>l.file==='play.cmd');
  assert(launcher&&launcher.args.length===18);const included=new Set(spec.requiredPreparations),prepared=launcherPrepared(spec,launcher,included),paths=new Map(),inputs=[];
  for(const p of prepared)assert(option(p.flag.slice(2)),'full product requires '+p.flag);const stop=option('stop-bank-cache');assert(stop,'full Praha product requires --stop-bank-cache');
  const note=(path,expected)=>{const value=fileIdentity(path);if(expected){assert.equal(value.bytes,expected.bytes);assert.equal(value.sha256,expected.sha256);}inputs.push({path,...value});return path;};
  for(const p of prepared){const input=option(p.flag.slice(2));assert(input,'full product requires '+p.flag);paths.set(p.target,note(resolve(project,input)));}
  const near=paths.get(spec.preparations.nearTraffic.target);assert(near);
  for(const name of ['formedSedan','formedCoupe']){const p=spec.preparations[name],file=p.target.split('/').at(-1);paths.set(p.target,note(join(near,'..',file)));}
  for(const [rel,identity]of Object.entries(spec.assetIdentity))note(join(project,'public',rel),identity);
  const stopPath=resolve(project,stop);
  note(join(stopPath,'stop-bank-v2.json'));
  requireFullStopMetadata(inputs.at(-1).sha256);
  note(join(stopPath,'stop-images-v2.bin'));
  for(const file of spec.dataRequired.files)note(join(data,file));
  paths.set('assets/native/stop-bank-v2',stopPath);paths.set('public',join(project,'public'));paths.set('public/data/'+index.area,data);paths.set('profile',profile);
  const start=launchStart(index,point),canonical=launcherArguments(launcher,index.area,prepared,start.at,{departures:'public/data/'+index.area,stopBank:'assets/native/stop-bank-v2'});
  const args=canonical.map(a=>{const key=a.replace(/^"|"$/g,'').replaceAll('\\','/');return paths.get(key)??key;});
  assert.deepEqual(args.slice(0,18),launcher.args);assert(!args.includes('--resume')&&!args.includes('--mute'));
  return{args,inputs,start,manifest_sha256:hash(read(join(project,'scripts/rust-windows-full-runtime-assets.json'),256*1024)),flags:launcher.args,required_banks:spec.requiredPreparations};
}
export function throughputStep(mode,step,record=()=>{}){
  assert(['single','batched'].includes(mode));
  return async(input={},count=1)=>{assert(Number.isInteger(count)&&count>=1&&count<=120,'existing guarded logical step count');record(input,count);let last;
    if(mode==='batched')return step(input,count);
    for(let n=0;n<count;n++)last=await step(input,1);return last;
  };
}
const THROUGHPUT_CENSUS_VERSION=2;
export const PRODUCT_STEP_SCOPE='praha_full_product_foot_step_v1';
export const PRODUCT_FOOT_SCOPE='praha_full_product_foot_ticks_v1';
export function productFootGuard(initial){
  const expected={epoch:initial.physics?.epoch,money:initial.progress?.money,health:initial.progress?.health,collisions:initial.game?.collisions,body:initial.detailed_avatar?.body};
  assert(Number.isSafeInteger(expected.epoch)&&expected.epoch>0,'Foot guard requires actual Scene epoch');
  assert(Number.isFinite(expected.money)&&Number.isFinite(expected.health),'Foot guard requires actual finite progress');
  assert(Number.isSafeInteger(expected.collisions)&&expected.collisions>=0,'Foot guard requires actual collision baseline');
  assert(typeof expected.body==='string'&&expected.body.length>0&&expected.body.length<=64&&/^[\x00-\x7f]+$/.test(expected.body),'Foot guard requires actual Character');
  assert(!initial.game.driving&&!initial.game.paused&&!initial.game.boarding?.play&&!initial.game.walker?.flight,'Foot guard requires ordinary Foot');
  return Object.freeze({scope:PRODUCT_FOOT_SCOPE,expected:Object.freeze(expected)});
}
export function productFootCommand(command,guard){
  if(!guard||command.op!=='step')return command;
  assert(command.dt===1/60&&Number.isInteger(command.count)&&command.count>=1&&command.count<=120,'Foot guard only observes existing fixed bounded steps');
  return{...command,product_foot_guard:guard};
}
export function validateProductFootReply(reply,command){
  const guard=command.product_foot_guard,record=reply.batch?.product_foot_guard;
  if(!guard){assert(record===undefined,'unrequested Foot guard receipt');return reply;}
  assert(record&&typeof record==='object','requested every-inner-tick Foot observation missing');
  assert.equal(record.scope,PRODUCT_FOOT_SCOPE,'unknown Foot observation scope');
  assert.deepEqual(record.expected,guard.expected,'Foot baseline changed between requests');
  assert.equal(record.passed,true,'Native Foot observation failed');assert.equal(record.failure,null,'Native Foot first-failure witness');
  const batch=reply.batch;
  assert.equal(batch.requested,command.count);assert.equal(batch.dt,1/60);
  assert(batch.reason==='complete'?batch.completed===command.count:batch.completed<command.count,'Foot batch completion reason differs from actual count');
  for(const key of ['attempts','before_attempt_checks','after_tick_checks','completed','after_refresh_checks'])assert(Number.isSafeInteger(record[key])&&record[key]>=0,'invalid Foot observation count: '+key);
  assert(Number.isInteger(batch.completed)&&batch.completed>=0&&batch.completed<=command.count,'invalid guarded completed count');
  assert.equal(record.completed,batch.completed);assert(record.attempts>=record.completed&&record.attempts<=command.count&&record.attempts<=record.completed+1,'Foot attempted/completed observation mismatch');
  assert(record.before_attempt_checks>=record.attempts&&record.before_attempt_checks<=record.attempts+1,'Foot pre-readiness observation missing');
  assert.equal(record.after_tick_checks,record.attempts,'Foot attempted return observation missing');
  assert.equal(record.after_refresh_checks,record.completed,'Foot completed tick observation missing');
  if(['complete','yield'].includes(batch.reason)){assert(record.completed>0&&record.attempts===record.completed&&record.before_attempt_checks===record.attempts,'successful Foot batch observation gap');}
  else if(batch.reason==='ground'){assert(record.attempts===record.completed&&record.before_attempt_checks===record.attempts+1,'Foot ground boundary observation gap');}
  else if(batch.reason==='preparing'){assert(record.attempts===record.completed+1&&record.before_attempt_checks===record.attempts,'Foot retained tail observation gap');}
  else assert.fail('guarded Foot workload lost ordinary step lifecycle');
  assert.equal(record.final_status_checked,true,'Foot final Status observation missing');
  assert(Number.isSafeInteger(record.first_sequence)&&record.first_sequence>=0&&Number.isSafeInteger(record.last_sequence)&&record.last_sequence>=record.first_sequence,'actual Foot Scene sequence absent');
  assert(Number.isFinite(record.wall_ms)&&record.wall_ms>=0,'Foot observation timing absent');
  return reply;
}
// Each observed dependency needs an actual publication. A later retirement
// cannot undo a witnessed completion, and disappearance alone never clears it.
export function observePassages(pending,tiles,upgrade){
  // Only an exact committed replacement can discharge a missing dependency.
  for(const proof of upgrade?.published_openings??[]){
    if(!proof)continue;
    const {old,next}=proof,id=old.tile.join('_'),wait=pending.get(id);
    if(wait&&Number.isSafeInteger(wait.epoch)&&wait.epoch===upgrade.epoch&&wait.generation===old.generation
      &&Number.isSafeInteger(old.generation)&&Number.isSafeInteger(next.generation)&&next.generation>old.generation
      &&next.tile.join('_')===id&&!tiles.some(t=>t.ticket.tile.join('_')===id))pending.delete(id);
  }
  for(const row of tiles){
    const q=row.source,id=row.ticket.tile.join('_');
    if(q?.scope==='coarse_blocked'&&q.ready===false&&q.needed_ground_tiles?.length
      &&q.error==='actual compatible neighboring ground coverage pending')pending.set(id,{generation:row.ticket.generation,epoch:upgrade?.epoch});
    else if(pending.has(id)&&row.source_ground&&q?.ready&&!q.error&&q.needed_ground_tiles.length===0)
      pending.delete(id);
  }
}
export function selfTestPassages(){
  const pending=new Map(),a=[54,63],b=[54,65];
  const waiting=tile=>({ticket:{tile,generation:277},source_ground:true,source:{scope:'coarse_blocked',ready:false,
    needed_ground_tiles:[[55,65]],error:'actual compatible neighboring ground coverage pending'}});
  const ready=tile=>({ticket:{tile},source_ground:true,source:{ready:true,error:null,needed_ground_tiles:[]}});
  observePassages(pending,[waiting(a),waiting(b)]);
  observePassages(pending,[]);
  assert.equal(pending.size,2);
  observePassages(pending,[ready(a),{...ready(b),source_ground:false}]);
  assert.deepEqual([...pending.keys()],['54_65']);
  observePassages(pending,[ready(b)]);
  assert.equal(pending.size,0);
  observePassages(pending,[waiting(a)]);
  assert.deepEqual([...pending.keys()],['54_63']);
  observePassages(pending,[waiting(a)],{epoch:2});
  const proof=(epoch,old,next,tile=a)=>({epoch,published_openings:[null,{old:{tile:a,generation:old},next:{tile,generation:next}}]});
  for(const stale of [proof(1,277,286),proof(2,276,286),proof(2,277,277),proof(2,277,286,b)]){
    observePassages(pending,[],stale);
    assert.equal(pending.size,1);
  }
  const exact=proof(2,277,286);
  observePassages(pending,[waiting(a)],exact);
  assert.equal(pending.size,1);
  observePassages(pending,[],exact);
  assert.equal(pending.size,0);
}
export function selfTestProductFootGuard(){
  selfTestPassages();
  const initial={physics:{epoch:1},progress:{money:10000,health:100},game:{collisions:0,driving:false,paused:false,boarding:{play:null},walker:{flight:null}},detailed_avatar:{body:'male-adult-04'}};
  const guard=productFootGuard(initial),command=productFootCommand({op:'step',dt:1/60,count:120,input:{}},guard);
  const receipt={scope:PRODUCT_FOOT_SCOPE,expected:{...guard.expected},attempts:12,before_attempt_checks:12,after_tick_checks:12,completed:12,after_refresh_checks:12,final_status_checked:true,first_sequence:121,last_sequence:133,passed:true,failure:null,wall_ms:0.25};
  const reply={batch:{requested:120,completed:12,dt:1/60,reason:'yield',product_foot_guard:receipt}};
  assert.equal(validateProductFootReply(reply,command),reply);
  const held=structuredClone(reply);Object.assign(held.batch,{completed:0,reason:'preparing'});Object.assign(held.batch.product_foot_guard,{attempts:1,before_attempt_checks:1,after_tick_checks:1,completed:0,after_refresh_checks:0,last_sequence:122});
  assert.equal(validateProductFootReply(held,command),held,'actual retained Source tail may advance Scene without completing world tick');
  const ground=structuredClone(held);ground.batch.reason='ground';Object.assign(ground.batch.product_foot_guard,{attempts:0,before_attempt_checks:1,after_tick_checks:0,last_sequence:121});
  assert.equal(validateProductFootReply(ground,command),ground);
  for(const [key,value]of [['scope','unknown'],['attempts',13],['before_attempt_checks',11],['after_tick_checks',11],['completed',11],['after_refresh_checks',11],['final_status_checked',false],['first_sequence',null],['last_sequence',120],['wall_ms',NaN],['passed',false],['failure',{phase:'after_tick',field:'money'}]]){const bad=structuredClone(reply);bad.batch.product_foot_guard[key]=value;assert.throws(()=>validateProductFootReply(bad,command),'refuse missing/failed inner observation '+key);}
  for(const key of ['epoch','money','health','collisions','body']){const bad=structuredClone(reply);bad.batch.product_foot_guard.expected[key]=key==='body'?'other':-1;assert.throws(()=>validateProductFootReply(bad,command),'refuse rebased '+key);}
  assert.throws(()=>validateProductFootReply({batch:{...reply.batch,product_foot_guard:undefined}},command));
  assert.throws(()=>validateProductFootReply(reply,{op:'step',dt:1/60,count:120}));
  const status={op:'status'};assert.equal(productFootCommand(status,guard),status);assert.equal(productFootCommand(command,null),command);
  assert(Object.isFrozen(guard)&&Object.isFrozen(guard.expected));initial.progress.money=123;assert.equal(guard.expected.money,10000,'one baseline survives later snapshots');
  for(const bad of [{...initial,physics:{epoch:0}},{...initial,progress:{money:Infinity,health:100}},{...initial,game:{...initial.game,driving:true}},{...initial,detailed_avatar:{body:''}}])assert.throws(()=>productFootGuard(bad));
  const checkpoint={content_census_version:THROUGHPUT_CENSUS_VERSION,...Object.fromEntries(['state_sha256','population_sha256','prepared_content_sha256','resource_envelope_sha256','prepared_work_sha256'].map(k=>[k,'a'.repeat(64)]))};
  const observed={requests:1,attempts:12,before_attempt_checks:12,after_tick_checks:12,completed:12,after_refresh_checks:12,final_status_checks:1,wall_ms:0.25};
  const sample={complete:true,identity:{binary:'synthetic protocol fixture'},product_foot_guard:guard,initial:checkpoint,measured_start:checkpoint,final:checkpoint,logical_control_sha256:'b'.repeat(64),measured_wall_ms:10,phases:['warm','neutral','run'].map(label=>({label,end:checkpoint,stats:{requests:1,completed:12},product_foot_observations:{...observed}}))};
  assert(compareThroughput(sample,structuredClone(sample)).comparable);
  for(const key of ['state_sha256','population_sha256','prepared_content_sha256','resource_envelope_sha256','prepared_work_sha256']){const bad=structuredClone(sample);bad.phases[1].end={...checkpoint,[key]:'c'.repeat(64)};assert.equal(compareThroughput(sample,bad).wall_ratio_a_over_b,null,'intermediate real census remains mandatory: '+key);}
  const missing=structuredClone(sample);delete missing.product_foot_guard;assert.equal(compareThroughput(sample,missing).checks.observations,false);
  const skipped=structuredClone(sample);skipped.phases[1].product_foot_observations.after_refresh_checks--;assert.equal(compareThroughput(sample,skipped).checks.observations,false);
}
export function productStepCommand(command,enabled){
  return enabled&&command.op==='step'&&command.count===1?{...command,brief_product_step:true}:command;
}
export function validateProductStepReply(reply,enabled,command){
  if(!Object.hasOwn(reply,'brief_product_step'))return reply;
  assert.equal(reply.brief_product_step,true,'malformed product Step projection marker');
  assert(enabled&&command?.op==='step'&&command.count===1&&command.brief_product_step===true,'unexpected product Step projection');
  assert.equal(reply.validation_scope,PRODUCT_STEP_SCOPE,'unknown product Step validation scope');
  assert(reply.batch?.requested===1&&reply.batch.completed===1&&reply.batch.reason==='complete'&&reply.batch.dt===1/60,'product Step projection is not a complete fixed tick');
  const elapsed=reply.game?.elapsed,simulated=reply.batch.simulation_seconds;
  assert(Number.isFinite(elapsed)&&elapsed>=0&&Number.isFinite(simulated)&&simulated>0&&Math.abs(simulated-1/60)<=8*Number.EPSILON*Math.max(1,Math.abs(elapsed)),'product Step projection simulation progress is not one real tick');
  return reply;
}
export function compareThroughput(a,b){
  const digest=(x,y)=>typeof x==='string'&&/^[a-f0-9]{64}$/.test(x)&&x===y;
  const sameCheckpoint=(x,y)=>x?.content_census_version===THROUGHPUT_CENSUS_VERSION&&y?.content_census_version===THROUGHPUT_CENSUS_VERSION&&['state_sha256','population_sha256','prepared_content_sha256','resource_envelope_sha256','prepared_work_sha256'].every(k=>digest(x[k],y[k]));
  const observed=r=>r.product_foot_guard?.scope===PRODUCT_FOOT_SCOPE&&Array.isArray(r.phases)&&r.phases.length===3&&r.phases.every(p=>{const o=p.product_foot_observations;return o&&['requests','attempts','before_attempt_checks','after_tick_checks','completed','after_refresh_checks','final_status_checks'].every(k=>Number.isSafeInteger(o[k])&&o[k]>=0)&&o.requests>0&&o.requests===p.stats?.requests&&o.final_status_checks===o.requests&&o.completed===p.stats.completed&&o.after_refresh_checks===o.completed&&o.after_tick_checks===o.attempts&&o.attempts>=o.completed&&o.attempts<=o.completed+o.requests&&o.before_attempt_checks>=o.attempts&&o.before_attempt_checks<=o.attempts+o.requests;});
  const checks={identity:!!a.identity&&JSON.stringify(a.identity)===JSON.stringify(b.identity),observations:observed(a)&&observed(b)&&JSON.stringify(a.product_foot_guard.expected)===JSON.stringify(b.product_foot_guard.expected),start:sameCheckpoint(a.initial,b.initial),warm:sameCheckpoint(a.measured_start,b.measured_start),controls:digest(a.logical_control_sha256,b.logical_control_sha256),phases:Array.isArray(a.phases)&&a.phases.length===3&&a.phases.length===b.phases?.length&&a.phases.every((p,i)=>p.label===['warm','neutral','run'][i]&&p.label===b.phases[i].label&&sameCheckpoint(p.end,b.phases[i].end)),end:sameCheckpoint(a.final,b.final),wall:Number.isFinite(a.measured_wall_ms)&&a.measured_wall_ms>0&&Number.isFinite(b.measured_wall_ms)&&b.measured_wall_ms>0};
  const comparable=Object.values(checks).every(Boolean)&&a.complete===true&&b.complete===true;
  return{comparable,checks,wall_ratio_a_over_b:comparable?a.measured_wall_ms/b.measured_wall_ms:null,reason:comparable?'same recorded state, inputs, per-tick observations and checkpoint content census; intermediate preparation may still differ':'missing census/observations, state/input/content drift or incomplete run; no matched speedup claim'};
}
// Conservative checkpoint census, not an extra readiness wait. Keep complete
// current producer rows (including ticket generations and packet ownership).
// Explicit timing/frame counters stay outside these hashes. Complete producer
// descriptors can conservatively reject otherwise equivalent samples.
// A mismatch rejects comparison; it never prunes content to manufacture a match.
export function throughputContentCensus(s){
  const at=path=>path.split('.').reduce((value,key)=>value?.[key],s);
  const canonical=value=>Array.isArray(value)?value.map(canonical):value&&typeof value==='object'?Object.fromEntries(Object.keys(value).sort().map(key=>[key,canonical(value[key])])):value;
  const rows=path=>{const values=at(path);assert(Array.isArray(values),'prepared content roster absent: '+path);
    // Individual facade/page records legitimately share a tile ticket.
    if(['close_facades.rows','close_facades.boards','landmark_pages.pages'].includes(path))return values;
    const identities=new Set();
    const roster=values.map(value=>{const tile=value?.ticket?.tile??value?.tile;if(!tile)return{value};const identity=JSON.stringify([tile,value.ticket?.generation??value.generation??null]);assert(!identities.has(identity),'duplicate prepared content ticket: '+path+' '+identity);identities.add(identity);return{identity,value};});
    // Non-tile arrays retain authored order. Only tile sets are canonical sets.
    if(roster.every(row=>row.identity!==undefined))roster.sort((a,b)=>a.identity.localeCompare(b.identity));
    return roster.map(row=>row.value);};
  const content={};
  for(const path of ['navigation.tiles','facades.tiles','road_markings','road_paint.tiles','sheds','sports_ground','utility_covers','pavement_material.layers','paved_material.layers','land_use_material.layers','mapped_fences.layers','standing_trees.layers','static_tram.layers','static_tram.projection.rails.tiles','static_tram.projection.trambed.tiles','mapped_water.cpu.tiles','wires.cpu.rows','bins.cpu.tiles','benches.published_tiles','traffic_signs.tiles','passages.tiles','close_facades.rows','close_facades.boards','landmarks.tiles','landmark_pages.pages','asphalt_material.ground_relief.published','foot_shade.cpu.tiles'])content[path]=rows(path);
  for(const path of ['detailed_avatar','source_hatch']){assert(at(path)&&typeof at(path)==='object','actual appearance absent: '+path);content[path]=at(path);}
  content.view={camera:at('camera'),eye:at('eye_camera'),follow:at('follow_camera'),zoom:at('overhead_zoom'),view:at('settings.view'),tunnel_view:at('settings.tunnel_view'),motion_blur_applied:at('settings.motion_blur_applied'),motion_blur_stored:at('settings.motion_blur_stored')};
  content.navigation_metadata=at('navigation.metadata');
  content.physics_installed=rows('physics.installed');content.physics_required=at('physics.required');assert(Array.isArray(content.physics_required),'required physics roster absent');
  // Full material descriptors retain their own current layer/geometry details.
  // Conservative extra differences are preferable to an incomplete match.
  content.materials=Object.fromEntries(Object.entries(s).filter(([key])=>key.endsWith('_material')));
  for(const path of ['trams','buses','funicular','ferry','boat','medical','fire','refuse','player_air','police','near_traffic','heavy_roads','traffic.render','mapped_fences','standing_trees']){assert(at(path)&&typeof at(path)==='object','product family census absent: '+path);content[path]=structuredClone(at(path));}
  // This is a successful presentation-refresh count, including Status dt=0;
  // it is not Source world_steps/body_sequence/real_frames. Keep its explicit
  // checkpoint observation outside all hashes, like presentation_frames.
  const tramPictures=content.trams.runtime?.pictures;
  assert(Number.isSafeInteger(tramPictures?.published)&&tramPictures.published>=0,'tram picture publication counter absent');
  delete tramPictures.published;
  // Renderer sequence is an upload/update counter, unlike runtime Source/body
  // sequences, which remain in the census. Keep every current draw/owner field.
  const rendererDescriptor=value=>{if(!value||typeof value!=='object')return;delete value.sequence;for(const nested of Object.values(value))rendererDescriptor(nested);};
  for(const path of ['trams','buses','funicular','ferry','boat','medical','fire','refuse','police','near_traffic','heavy_roads','standing_trees'])rendererDescriptor(content[path].render);
  rendererDescriptor(content.police.air_render);
  if(content.standing_trees.render)delete content.standing_trees.render.rebuilds;
  const graphics=at('settings.graphics');assert(graphics,'effective graphics absent');
  assert(graphics.source_inputs&&typeof graphics.source_inputs==='object','effective Source graphics inputs absent');
  content.graphics=Object.fromEntries(Object.entries(graphics).filter(([key])=>!['auto_frame_timing','refusals'].includes(key)));
  const envelopes={},work={};
  const select=(path,keys,required=[])=>{const value=at(path);assert(value&&typeof value==='object','prepared envelope absent: '+path);for(const key of required)assert(Object.hasOwn(value,key)&&value[key]!==undefined,'mandatory prepared field absent: '+path+'.'+key);return Object.fromEntries(keys.filter(key=>Object.hasOwn(value,key)).map(key=>[key,value[key]]));};
  const limits=['limit_bytes','gpu_limit_bytes','source_gpu_profile','source_gpu_profile_bytes'];envelopes.cache=select('physics.io.cpu_admission',limits,limits);
  const sceneLimits=['memory_profile','chunk_limit','shape_limit_bytes','static_collider_limit'];envelopes.scene=select('physics.scene',sceneLimits,sceneLimits);
  envelopes.navigation=select('navigation',['memory_profile','budget','byte_limit'],['memory_profile','budget','byte_limit']);
  envelopes.render=select('shared_lighting',['active','requested','ready','hdr_extent','hdr_samples','hdr_target_bytes','profile','stone_samples'],['hdr_extent','hdr_samples','hdr_target_bytes','profile']);
  envelopes.resolution=at('shared_lighting.resolution');
  content.post=at('shared_lighting.post');
  content.mirror=select('shared_lighting.mirror',['ground_hook','mirror_on','plane','reflections','renderer_ready','state','target_bytes','target_extent','target_ready','wet','wet_gate','drawn']);
  const mirrorRenderer=at('shared_lighting.mirror.renderer');content.mirror_renderer=mirrorRenderer?Object.fromEntries(Object.entries(mirrorRenderer).filter(([key])=>key!=='family_binds_made')):null;
  content.river_mirror=select('shared_lighting.river_mirror',['bank','cadence_ms','complete_family','extent','families','ready','requested','target_bytes','target_ready']);
  content.shadows=select('sun_shadows.gpu',['active','coverage_ready','cpu_allowance_bytes','gpu_allowance_bytes','gpu_bytes','interest','lamplight_shadows','owner_epoch','people_simple','refresh_ms','size','ultra_filter']);
  // These are current occupancy/ownership, not accumulated publish/cancel totals.
  work.streaming=select('streaming',['coarse_ready','collision_ready','fine_ready','cpu_bytes','gpu_bytes','external_gpu_bytes','wanted','pending_jobs','required_missing','failed']);
  work.io=select('physics.io',['cache_cpu_bytes_including_temporary','captured_jobs','captured_worker_reservation_bytes','direct_cook_worker_reservation_bytes','idle_cook_reservation_bytes','optional_source_worker_reservation_bytes','source_retirement_ready']);
  work.admission=select('physics.io.cpu_admission',['metadata_reserved_bytes','coarse_pending','receiver_only','constructor_tickets','pending_tiles','required_actor_gpu_wait_bytes','required_render_gpu','required_sign_gpu_wait_bytes','source_support','tiles']);
  work.upgrade=select('physics.io.upgrade',['pending','preparing','render_fallbacks','required_credit_wait','wait']);
  work.scene=select('physics.scene',['chunks','detached','owned_bytes','props','shape_reservation_bytes','sleeping']);
  return{content_census_version:THROUGHPUT_CENSUS_VERSION,prepared_content_sha256:hash(JSON.stringify(canonical(content))),resource_envelope_sha256:hash(JSON.stringify(canonical(envelopes))),prepared_work_sha256:hash(JSON.stringify(canonical(work)))};
}
export function productSourceReady(s){
  const p=s.physics;return p?.ready===true&&p.r2_ready===true&&!p.held_source_prefix&&p.r2_consumer_wait==null&&p.r2_unsupported_trunk==null;
}
export function productLoadIdle(s){
  const at=path=>path.split('.').reduce((value,key)=>value?.[key],s);
  const counters=['streaming.pending_jobs','streaming.collision_ready','streaming.wanted','physics.io.captured_jobs','navigation.metadata.pending_jobs','route_navigation.metadata.pending_jobs','close_facades.pending_jobs','wires.cpu.pending_jobs','foot_shade.cpu.pending_jobs','mapped_water.cpu.pending_jobs','static_tram.projection.rails.pending_jobs','static_tram.projection.trambed.pending_jobs'];
  for(const path of counters)assert(Number.isSafeInteger(at(path))&&at(path)>=0,'full-product load counter absent: '+path);
  const admission=s.physics.io.cpu_admission;assert(Array.isArray(admission.pending_tiles)&&Array.isArray(admission.coarse_pending),'full-product pending rosters absent');
  for(const row of admission.coarse_pending)assert.equal(typeof row.gpu_requested,'boolean','coarse requested-GPU flag absent');
  const ticketKey=ticket=>JSON.stringify([ticket?.tile,ticket?.generation]);
  const cpuOnly=new Set(admission.coarse_pending.filter(row=>!row.gpu_requested).map(row=>ticketKey(row.ticket)));
  // Only the stream's accepted, current dependency-only tickets are durable
  // CPU receivers. Ordinary CPU-only source homes retain their old semantics;
  // no producer rows/errors or census content are removed by this marker.
  const receiverOnly=Object.hasOwn(admission,'receiver_only')?admission.receiver_only:[];
  assert(Array.isArray(receiverOnly)&&receiverOnly.length<=49,'receiver-only current ticket roster absent or unbounded');
  const receiverKeys=new Set(),receiverTiles=new Set();
  for(const row of receiverOnly){
    const ticket=row?.ticket;
    assert(Array.isArray(ticket?.tile)&&ticket.tile.length===2&&ticket.tile.every(Number.isSafeInteger)&&Number.isSafeInteger(ticket.generation)&&ticket.generation>0,'receiver-only ticket malformed');
    assert(row.cpu_required===true&&row.gpu_requested===false&&row.gpu_reserved_bytes===0,'receiver-only ticket has non-CPU ownership');
    const key=ticketKey(ticket),tile=JSON.stringify(ticket.tile);assert(!receiverKeys.has(key)&&!receiverTiles.has(tile),'duplicate receiver-only current tile/ticket');receiverKeys.add(key);receiverTiles.add(tile);cpuOnly.add(key);
  }
  for(const [path,picture] of [['mapped_water.cpu.tiles','uploaded'],['static_tram.layers','picture_ready'],['static_tram.projection.rails.tiles','uploaded'],['static_tram.projection.trambed.tiles','uploaded']]){
    const rows=at(path);assert(Array.isArray(rows),'full-product packet roster absent: '+path);
    if(rows.some(row=>!cpuOnly.has(ticketKey(row.ticket))&&(row.ready!==true||row[picture]!==true)))return false;
  }
  return s.ready===true&&s.graphics?.ready===true&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&!s.restoring&&s.ground_ready===true&&!s.save?.busy
    &&productSourceReady(s)&&s.streaming.required_missing===0&&admission.required_render_gpu.ready===true&&admission.required_render_gpu.current_packets_ready===true&&!admission.required_render_gpu.scene_cpu_pending&&!admission.required_render_gpu.unknown_packets
    &&s.physics.preparing===false&&s.physics.io.upgrade.preparing===false&&s.physics.io.upgrade.pending===null
    &&s.streaming.collision_ready===s.streaming.wanted&&admission.pending_tiles.length===0&&!admission.coarse_pending.some(row=>row.gpu_requested)
    &&counters.filter(path=>!['streaming.collision_ready','streaming.wanted'].includes(path)).every(path=>at(path)===0);
}
// Full product checkpoints must expose real tile failures, including late
// render producers outside the compact readiness projection. Do not equate
// global material readiness with successful preparation of every tile.
export function civilianCatalogueReady(s){
  const donors=s.crowd?.visual?.donors;
  if(donors?.loaded!==14||s.crowd.avatar_donor_warm!==null)return false;
  assert(Number.isSafeInteger(donors.retained_cpu)&&donors.retained_cpu>0,'complete civilian catalogue missing retained models');
  return true;
}
export function validateProductPackets(s){
  const water=s.mapped_water?.cpu?.tiles,tram=s.static_tram?.layers,rails=s.static_tram?.projection?.rails?.errors,bed=s.static_tram?.projection?.trambed?.errors;
  assert(Array.isArray(water)&&Array.isArray(tram)&&Array.isArray(rails)&&Array.isArray(bed),'full product packet diagnostics absent');
  for(const [name,rows] of [['mapped water',water],['static tram',tram]])for(const row of rows)assert(!row.error,`${name} tile failure: ${JSON.stringify({ticket:row.ticket,error:row.error})}`);
  assert.equal(rails.length,0,`static tram rail projection failures: ${JSON.stringify(rails)}`);
  assert.equal(bed.length,0,`static tram bed projection failures: ${JSON.stringify(bed)}`);
  assert(!s.street_lamps?.view_error,`street lamp view failure: ${JSON.stringify(s.street_lamps?.view_error)}`);
  for(const name of ['signal_heads','standing_trees'])assert(!s[name]?.view_error,`${name} view failure: ${JSON.stringify(s[name]?.view_error)}`);
  // This runs only at full product checkpoints, outside inner tick loops.
  // Preserve visibility of current producer faults beyond the named families;
  // historical last_* diagnostics retain their separate meaning.
  const pending=[[s,'']];
  while(pending.length){const [value,path]=pending.pop();for(const [key,item] of Object.entries(value)){
    const at=path?path+'.'+key:key;
    if(/^(error|errors|fault|failure|gpu_error|load_error|input_error)$/.test(key)&&item!==null&&item!==false&&item!==0&&item!==''&&(!Array.isArray(item)||item.length))assert.fail(`full product producer failure ${at}: ${JSON.stringify(item).slice(0,2000)}`);
    if(item&&typeof item==='object')pending.push([item,at]);
  }}
  return s;
}
function productFamilies(s,{ready=true}={}){
  validateProductPackets(s);
  for(const name of ['trams','buses','funicular','ferry','boat','medical','fire','refuse','player_air']){const row=s[name];assert.equal(row?.requested,true,'full product family not requested: '+name);assert(!row.error&&!row.gpu_error,'full product family fault: '+name+' '+JSON.stringify({error:row.error,gpu_error:row.gpu_error}));}
  checkLocalR2(s,{ready});assert(!s.physics.r2_unsupported_trunk,'full product unsupported R2 trunk');sceneBudget(s.physics);const c=s.streaming,a=s.physics.io.cpu_admission;sourceGpuProfile(a);assert(c.cpu_bytes<=a.limit_bytes&&c.gpu_bytes<=a.gpu_limit_bytes&&c.gpu_bytes+c.external_gpu_bytes<=a.source_gpu_profile_bytes,'actual full product Cache credit exceeded');assert(c.wanted<=49&&c.pending_jobs<=2&&Number.isSafeInteger(c.required_missing)&&c.required_missing>=0&&(!ready||c.required_missing===0),'full product required Cache closure');return s;
}
// Cold Status observations still validate every fault, family and resource
// invariant. Readiness is an admission condition, never a successful tick.
export function validateProductLoading(s){return productFamilies(s,{ready:false});}
export async function main(argv,scenario=null){
  assert(scenario===null||scenario.profile==='r2'&&typeof scenario.check==='function'&&typeof scenario.observe==='function','invalid owned observer extension');
  assert(!scenario?.initialFoot||scenario.profile==='r2'&&!scenario.ownedSeed,'initial Foot scenario must retain the authentic on-foot seed');
  const renderHz=scenario?.renderHz??5;assert(Number.isInteger(renderHz)&&renderHz>=1&&renderHz<=60,'bounded correctness redraw cadence');
  const throughputOptions=argv.filter(a=>a.startsWith('--product-throughput='));assert(throughputOptions.length<=1);const throughputMode=throughputOptions[0]?.split('=')[1]??null;assert(throughputMode===null||['single','batched'].includes(throughputMode));
  const throughputCharacter=throughputMode?'male-adult-04':null;
  const productStartCheck=argv.includes('--product-start-check');assert(!productStartCheck||scenario===null,'full product reuses this ordinary carrier directly');
  const fullProductProfile=productStartCheck||scenario?.fullProduct===true;
  const productPlayCheck=argv.includes('--product-play-check');assert(!productPlayCheck||productStartCheck&&!throughputMode,'ordinary play requires complete product startup');
  const productFeatureCheck=argv.includes('--product-feature-check');assert(!productFeatureCheck||productStartCheck&&!throughputMode,'product feature check requires ordinary complete Start/Continue/New, no throughput');
  const productToursCheck=argv.includes('--product-tours-check');assert(!productToursCheck||productFeatureCheck,'natural Tours tail requires the complete product feature check');
  const productReturnMenuCheck=argv.includes('--product-return-menu-check');assert(!productReturnMenuCheck||productFeatureCheck||productPlayCheck,'Return Menu requires the complete product feature check');
  const productReturnMenuFirstStart=argv.includes('--product-return-menu-first-start');assert(!productReturnMenuFirstStart||productReturnMenuCheck,'early Return timing requires --product-return-menu-check');
  const briefProductStep=argv.includes('--brief-product-step');assert(!briefProductStep||productStartCheck&&throughputMode==='single','product Step projection requires the complete single-tick throughput workload');
  const productStepReplies={requested:0,projected:0,waiting:0,full:0};let lastProductStep=null;
  const throughputVisuals=argv.includes('--product-throughput-visuals');assert(!throughputVisuals||throughputMode,'post-workload visual checkpoints require short throughput mode');
  const throughputRecovery=argv.includes('--product-throughput-recovery');assert(!throughputRecovery||throughputMode&&throughputVisuals,'post-workload recovery requires short throughput and affected visual checkpoints');
  let activeProductFootGuard=null,activeProductFootSequence=null;
  const productFootObservations={requests:0,attempts:0,before_attempt_checks:0,after_tick_checks:0,completed:0,after_refresh_checks:0,final_status_checks:0,wall_ms:0};
  const queueRedrawBaseline=argv.includes('--product-throughput-queue-redraw');assert(!queueRedrawBaseline||throughputMode,'queue redraw baseline requires short throughput mode');
  assert(!throughputMode||productStartCheck&&argv.includes('--graphics=high')&&argv.includes('--brief-when-waiting')&&argv.includes('--test-step-budget-ms=250'),'short throughput uses complete product/manual High and existing brief/250ms batch contract');
  const observerProfile=productStartCheck?(throughputMode?'full_product_throughput_'+throughputMode:'full_product_start'):scenario?.profile??'r1',checkPhysics=productStartCheck?checkLocalR2:scenario?.check??checkR1;
  const helpCheck=argv.includes('--controls-help-check');
  const groundSpacingCheck=argv.includes('--ground-spacing-check'),lookCheck=argv.includes('--look-check'),roofCheck=argv.includes('--roof-quality-check'),canopyCheck=argv.includes('--canopy-check');
  const manualQualityCheck=argv.includes('--manual-quality-check');
  assert(!manualQualityCheck||scenario?.sourceDefaultR2&&scenario.initialFoot&&!scenario.ownedSeed,'manual F11 check requires the existing full Source saved-Foot R2 route');
  const resumeCheck=argv.includes('--resume-check')||groundSpacingCheck||lookCheck||roofCheck||manualQualityCheck;
  // Tours validates packet diagnostics and full Crowd identities on every
  // reply. Compact waiting projections omit both, even during a valid hold.
  const briefWhenWaiting=argv.includes('--brief-when-waiting')&&!productToursCheck;
  const briefOwnedDrive=argv.includes('--brief-owned-drive');assert(!briefOwnedDrive||scenario?.ownedDriveProjection===true,'compact owned drive requires the ordinary parked observer');
  const fixedGraphics=graphicsInput(argv);
  assert(!(productFeatureCheck||productPlayCheck)||fixedGraphics==='auto','product feature check preserves canonical Source Auto; no manual preset tour');
  const budgetOptions=argv.filter(a=>a.startsWith('--test-step-budget-ms='));assert(budgetOptions.length<=1,'one explicit scripted batch budget');
  const stepBudget=budgetOptions.length?Number(budgetOptions[0].split('=')[1]):null;
  assert(stepBudget===null||Number.isInteger(stepBudget)&&stepBudget>=25&&stepBudget<=250,'scripted batch budget25..250ms');
  assert(argv.every(a=>a==='--product-start-check'||a==='--product-play-check'||a==='--product-feature-check'||a==='--product-tours-check'||a==='--product-return-menu-check'||a==='--product-return-menu-first-start'||a==='--brief-owned-drive'||a==='--brief-when-waiting'||a==='--brief-product-step'||a==='--product-throughput-visuals'||a==='--product-throughput-recovery'||a==='--western-check'||a==='--controls-help-check'||a==='--resume-check'||a==='--ground-spacing-check'||a==='--look-check'||a==='--roof-quality-check'||a==='--canopy-check'||a==='--manual-quality-check'||a==='--product-throughput-queue-redraw'||/^--(binary|new-at|seed-profile|seed-slot|facade-cache|test-step-budget-ms|present|graphics|near-traffic-cache|tram-model-cache|bus-model-cache|boat-model-cache|funicular-model-cache|ferry-model-cache|stop-bank-cache|product-throughput|product-throughput-baseline|product-throughput-start-ms|product-continue-character)=.+$/.test(a)),'unsupported R1 observer option');
  const option=k=>argv.find(a=>a.startsWith('--'+k+'='))?.slice(k.length+3);assert(!option('product-throughput-baseline')||throughputMode,'comparison input requires short throughput mode');
  const presentationOptions=argv.filter(a=>a.startsWith('--present='));
  assert(presentationOptions.length<=1,'one explicit presentation mode');
  const presentation=option('present')??'fifo';
  assert(['fifo','immediate'].includes(presentation),'native presentation fifo|immediate');
  const continueCharacter=option('product-continue-character')??null;assert(continueCharacter===null||(productFeatureCheck||productPlayCheck)&&continueCharacter==='female-adult-08','optional product Continue character uses the existing female-adult-08 UI picker');
  const initialTime=option('product-throughput-start-ms');assert(!initialTime||throughputMode&&/^\d+$/.test(initialTime)&&Number.isSafeInteger(Number(initialTime)),'recorded initial instant requires short throughput mode');
  if(!fullProductProfile)assert(!argv.some(a=>/^--(?:near-traffic-cache|tram-model-cache|bus-model-cache|boat-model-cache|funicular-model-cache|ferry-model-cache|stop-bank-cache)=/.test(a)),'complete product bank options require the full product profile');
  const original=join(root,'public/data/praha_now');
  const data=scenario?.surveyData?resolve(root,scenario.surveyData):original;
  const indexRaw=read(join(data,'index.json'),2*1024*1024),index=JSON.parse(indexRaw),reference=JSON.parse(read(join(root,'public/data/ujezd_now/index.json'),2*1024*1024));
  if(data!==original){
    assert(fullProductProfile,'survey requires the full native profile');
    assert(indexRaw.equals(read(join(original,'index.json'),2*1024*1024)),'survey changed map identity');
  }
  const district=scenario?.districtPlan?.(data,index)??null,scenarioAllowance=600000+(district?.wall_allowance_ms??0);
  const mapped=JSON.parse(read(join(data,'street-furniture.json'),2*1024*1024));
  const source=sourcePlan(index,reference,mapped,JSON.parse(read(join(data,'tiles/52_61.json'),2*1024*1024)));
  if(scenario?.trunkCheck)assert(source.trunk_approach,'actual road27 source data unavailable');
  if(scenario||argv.includes('--western-check'))source.western=westernPlan(JSON.parse(read(join(data,'tiles/51_61.json'),2*1024*1024)),source);
  const newStart=linkedNewStart(argv,index);assert(!newStart||scenario?.linkedNewFoot===true&&scenario.initialFoot&&!scenario.ownedSeed&&!resumeCheck,'linked new game requires the complete ordinary Foot scenario');
  const seedProfile=newStart?null:resolve(root,option('seed-profile')??'docs/evidence/rust-map-seed/1796120036036-47364/profile'),seedSlot=newStart?null:option('seed-slot')??'hand:1796120040582';assert(newStart||/^hand:\d+$/.test(seedSlot)||(scenario?.ownedSeed&&seedSlot==='auto'));
  assert(!scenario?.savedFootStart||scenario.initialFoot&&!scenario.ownedSeed,'saved geography requires an actual Foot scenario');
  const seedRaw=newStart?null:read(slotPath(seedProfile,seedSlot),1024*1024),seed=newStart?null:JSON.parse(seedRaw),initial=newStart?newStart.point:scenario?.ownedSeed?proj4('EPSG:4326',projection(index),[seed.lon,seed.lat]):sourceFootOrigin(seed,index,reference,resumeCheck||scenario?.savedFootStart===true),seedHash=newStart?null:hash(seedRaw),validator=await sourceValidator();if(seed)assert(validator.upgrade(seed));
  if(scenario?.ownedSeed)assert.equal(seed.car?.type,scenario.ownedSeed,'genuine owned Source type');
  const startupPlan=newStart?await startupStockPlan(data,index,initial):null;let linkedConstructor=null;
  const manualProbeStation=manualQualityCheck?manualQualityProbeStation(index,initial):null;
  const facade=option('facade-cache')?resolve(root,option('facade-cache')):null;
  const facadeProof=facade?authenticateInitialFacadeCache({directory:facade,data,indexRaw,point:initial}):null;
  const binary=resolve(root,option('binary')??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
  const inputs=Object.fromEntries(['index.json','street-furniture.json','lamps.bin.gz','landmarks.json','tiles/52_61.json','tiles/52_61.height.bin.gz','tiles/52_61.tin.bin.gz','tiles/52_61.levels.bin.gz','tiles/52_61.ipr.bin.gz',...(source.western?['tiles/51_61.json','tiles/51_61.height.bin.gz','tiles/51_61.tin.bin.gz','tiles/51_61.levels.bin.gz','tiles/51_61.ipr.bin.gz']:[])].map(p=>{const b=read(join(data,p),2*1024*1024);return[p,{bytes:b.length,sha256:hash(b)}];}));
  for(const p of district?.inputs??[])inputs['tiles/'+p.key+'.json']={bytes:p.bytes,sha256:p.sha256};
  const sourceHashes=Object.fromEntries(['rust/Cargo.lock','rust/crates/sop-native/src/main.rs','rust/crates/sop-native/src/native_physics/mod.rs','rust/crates/sop-physics/src/engine/mod.rs','rust/crates/sop-physics/src/engine/backend.rs','rust/crates/sop-native/src/native_physics_main/enabled.rs','rust/crates/sop-native/src/native_physics_main/map_scope.rs','rust/crates/sop-native/src/native_physics_host.rs','rust/crates/sop-native/src/streaming.rs','rust/crates/sop-world/src/native_bins.rs','rust/crates/sop-world/src/tin.rs','rust/crates/sop-world/src/tin/capture.rs','rust/crates/sop-world/src/tin/delaunay.rs','rust/crates/sop-world/src/bounded/tunnels.rs','rust/crates/sop-world/src/tunnel_interior.rs','rust/crates/sop-world/src/tunnel_earth.rs','rust/crates/sop-physics/src/engine/cook.rs','rust/crates/sop-world/src/tile_job.rs','src/looseFurniture.ts','src/map/furniture.ts','src/map/geo.ts','src/graphics.ts','scripts/rust-first-person-check.mjs','scripts/rust-rapier-praha-smoke.mjs','scripts/rust-rapier-r1-check.mjs','scripts/rust-rapier-r2-local.mjs','scripts/rust-rapier-underpass-check.mjs','scripts/rust-courier-walk.mjs','scripts/rust-rapier-underpass-tree-walk.mjs','scripts/rust-driving-controls.mjs','scripts/rust-control.mjs','scripts/rust-fixed-steps.mjs','scripts/game-lock.mjs','public/data/ujezd_now/index.json',...(scenario?.source_paths??[])].map(p=>[p,hash(read(join(root,p),evidenceInputLimit(p)))]));
  if(newStart)for(const p of ['scripts/rust-startup-stock-check.mjs','rust/crates/sop-native/src/native_startup_stock.rs','rust/crates/sop-native/src/native_startup_stock_main.rs','rust/crates/sop-native/src/native_start_place_main.rs'])sourceHashes[p]=hash(read(join(root,p),evidenceInputLimit(p)));
  if(briefOwnedDrive)for(const p of ['rust/crates/sop-native/src/native_scripted_wait.rs','rust/crates/sop-app/src/mvp.rs'])sourceHashes[p]=hash(read(join(root,p),evidenceInputLimit(p)));
  const out=join(root,scenario?'docs/evidence/rust-rapier-r2-smoke':'docs/evidence/rust-rapier-praha-smoke',Date.now()+'-'+process.pid);assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);if(seedRaw)writeFileSync(slotPath(profile,seedSlot),seedRaw,{flag:'wx'});
  const graphicsInputProof=writeGraphicsInput(profile,fixedGraphics);
  let characterInputProof=null;
  if(throughputCharacter){const file=join(profile,'kv-'+Buffer.from('character').toString('hex')+'.json');writeFileSync(file,throughputCharacter,{flag:'wx'});characterInputProof={choice:throughputCharacter,bytes:Buffer.byteLength(throughputCharacter),sha256:hash(throughputCharacter),encoding:'raw Source Character preference in isolated test profile'};}
  const productRuntime=fullProductProfile?fullProductLaunch({project:root,index,point:initial,profile,option,data}):null;
  if(productRuntime)for(const p of ['scripts/rust-start-screen-check.mjs','scripts/rust-package-windows.mjs','scripts/rust-windows-full-runtime-assets.json'])sourceHashes[p]=hash(read(join(root,p),evidenceInputLimit(p)));
  if(canopyCheck)for(const p of ['src/graphics.ts','src/settings.ts','src/trees.ts','src/webgpu/trees.ts','rust/crates/sop-world/src/models/standing_trees.rs','rust/crates/sop-render/src/standing_trees.rs','rust/crates/sop-render/src/standing_trees/frame.rs','rust/crates/sop-render/src/standing_trees/fine_leaves.rs','rust/shaders/standing_trees.wgsl','rust/crates/sop-native/src/native_standing_trees.rs','rust/crates/sop-native/src/native_graphics_settings.rs','rust/crates/sop-app/src/settings.rs','scripts/rust-first-person-check.mjs','scripts/rust-ui-pointer-check.mjs'])sourceHashes[p]=hash(read(join(root,p),4*1024*1024));
  if(roofCheck)for(const p of ['src/shading.ts','src/map/roofClutter.ts','rust/crates/sop-world/src/building_shell/roof_surface.rs','rust/crates/sop-native/src/native_graphics_settings.rs','src/webgpu/buildings.ts','rust/shaders/roof_tiles.wgsl','rust/shaders/native_roof_clutter.wgsl','rust/shaders/native_landmarks.wgsl'])sourceHashes[p]=hash(read(join(root,p),4*1024*1024));
  if(groundSpacingCheck)for(const p of ['scripts/rust-first-person-check.mjs','scripts/rust-ui-pointer-check.mjs','rust/crates/sop-native/src/streaming/ground_spacing.rs','rust/crates/sop-native/src/streaming/r1_upgrade/enabled.rs','rust/crates/sop-native/src/native_graphics_settings.rs','rust/crates/sop-world/src/bounded/physics/ground_render.rs','src/graphics.ts','src/tileWorker.ts'])sourceHashes[p]=hash(read(join(root,p),4*1024*1024));
  if(lookCheck||productFeatureCheck)for(const p of ['scripts/rust-first-person-check.mjs','scripts/rust-ui-pointer-check.mjs','rust/crates/sop-native/src/native_graphics_settings.rs','rust/crates/sop-native/src/native_vehicle_lights.rs','rust/crates/sop-native/src/native_car_shade.rs','rust/crates/sop-core/src/presentation.rs','rust/crates/sop-render/src/source_wear.rs','rust/crates/sop-render/src/source_wear.wgsl','rust/crates/sop-render/src/car_shade.rs','rust/crates/sop-render/src/car_shade.wgsl','rust/crates/sop-render/src/standing_trees/fine_leaves.wgsl','src/graphics.ts','src/car.ts','src/webgpu/wear.ts','src/webgpu/trees.ts'])sourceHashes[p]=hash(read(join(root,p),4*1024*1024));
  if(productFeatureCheck)for(const p of ['scripts/rust-gamepad-check.mjs','scripts/rust-start-screen-check.mjs','rust/crates/sop-native/src/native_saved_games.rs','rust/crates/sop-native/src/native_gamepad.rs','rust/crates/sop-app/src/gamepad.rs','rust/crates/sop-render/src/stop_signs/shader.rs','rust/shaders/stop_signs.wgsl'])sourceHashes[p]=hash(read(join(root,p),evidenceInputLimit(p)));
  if(productToursCheck)for(const p of ['rust/crates/sop-native/src/native_live_new_game.rs','rust/crates/sop-native/src/native_live_new_game_main.rs','rust/crates/sop-native/src/native_character.rs','rust/crates/sop-native/src/native_crowd/tours.rs','rust/crates/sop-native/src/native_crowd/tours_snapshot.rs','rust/crates/sop-native/src/native_umbrellas.rs','rust/crates/sop-native/src/native_umbrella_picture.rs','rust/crates/sop-world/src/models/umbrellas.rs','rust/crates/sop-core/src/crowd/tours/mod.rs','rust/crates/sop-core/src/crowd/tours/grouping.rs'])sourceHashes[p]=hash(read(join(root,p),evidenceInputLimit(p)));
  if(productReturnMenuCheck)for(const p of ['rust/crates/sop-native/src/native_live_new_game.rs','rust/crates/sop-native/src/native_live_new_game_main.rs','rust/crates/sop-native/src/native_pause_menu.rs','rust/crates/sop-native/src/saves.rs','src/main.ts','src/settings.ts'])sourceHashes[p]=hash(read(join(root,p),evidenceInputLimit(p)));
  if(manualQualityCheck)for(const p of ['src/graphics.ts','scripts/rust-first-person-check.mjs','scripts/rust-ui-pointer-check.mjs','rust/crates/sop-native/src/native_graphics_settings/automatic.rs','rust/crates/sop-native/src/native_car_probe.rs','rust/crates/sop-native/src/streaming/probe_interest.rs'])sourceHashes[p]=hash(read(join(root,p),evidenceInputLimit(p)));
  if(helpCheck)for(const p of ['scripts/rust-controls-help-check.mjs','rust/crates/sop-native/src/native_controls_help.rs','rust/crates/sop-native/src/native_game_hud.rs','rust/crates/sop-app/src/mvp.rs'])sourceHashes[p]=hash(read(join(root,p),4*1024*1024));
  const trace=[],runs=[],walkDirections=[],preparingCaptures=[],nativeErrors=[],sceneHomes=new Map();let active,last,error,result,passed=false,savedRaw,deadline,transportTiming;
  const signals=['SIGINT','SIGTERM','SIGHUP'],prior=new Map(signals.map(s=>[s,process.listeners(s)]));let interrupted=false;
  const lease=await checkIn('bench','Exclusive real Praha R1 contact correctness, no timing claim');
  for(const signal of signals)for(const listener of process.listeners(signal))if(!prior.get(signal).includes(listener))process.removeListener(signal,listener);
  const interrupt=()=>{interrupted=true;active?.child.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive lock; no child launched'});lease.out();process.exit(130);}};
  for(const signal of signals)process.on(signal,interrupt);
  const bound=()=>assert(!interrupted&&Date.now()<deadline&&!active?.overflow,'bounded owned R1 scenario');
  async function call(command){active?.commands.signal.throwIfAborted();bound();assert(active?.confirmed&&!active.exited,'only confirmed owned child');let s;
    command=productFootCommand(productStepCommand(command,briefProductStep),activeProductFootGuard);
    try{s=await ownedCommand(active,command,{onTiming:transportTiming});}catch(error){
      // The server forces a full reply on a sticky fault. Preserve that actual
      // response before rethrowing the original refusal; cleanup may fail too.
      if(error.native_reply){if(error.native_reply.game)last=error.native_reply;if(nativeErrors.length<3){
        const file='native-error-'+nativeErrors.length+'.json',record={file,command,error:error.message};nativeErrors.push(record);
        try{json(join(out,file),{command,reply:error.native_reply});}catch(artifactError){record.artifact_error=String(artifactError);console.error('Native error artifact failed: '+record.artifact_error);}
      }}
      throw error;
    }
    if(Object.hasOwn(s,'brief_product_step'))lastProductStep=s;
    validateProductStepReply(s,briefProductStep,command);
    validateProductFootReply(s,command);
    if(command.product_foot_guard){const record=s.batch.product_foot_guard;assert(record.first_sequence>=activeProductFootSequence,'Foot Scene regressed between commands');activeProductFootSequence=record.last_sequence;productFootObservations.requests++;productFootObservations.final_status_checks++;for(const key of ['attempts','before_attempt_checks','after_tick_checks','completed','after_refresh_checks','wall_ms'])productFootObservations[key]+=record[key];}
    if(command.op==='step'&&command.brief_product_step===true){productStepReplies.requested++;if(s.brief_product_step){productStepReplies.projected++;lastProductStep=s;}else if(s.brief_wait)productStepReplies.waiting++;else productStepReplies.full++;}
    if(fullProductProfile&&s.game){
      try{validatePrahaReply(s,null,briefWhenWaiting,briefOwnedDrive,command);}
      catch(error){
        // A later capture can already belong to a different startup owner.
        const path=join(out,'first-invalid-reply.json');
        try{if(!existsSync(path))json(path,{command,reply:s});}
        catch(saveError){console.error('Could not retain rejected reply:',saveError);}
        throw error;
      }
    }
    if(s.brief_owned_drive)assert(command.op==='step'&&command.brief_owned_drive===true,'unexpected owned-drive projection');if(!s.brief_wait&&!s.brief_owned_drive&&!s.brief_product_step&&(command.op==='status'||s.game))last=s;return s;}
  function valid(s){return validatePrahaReply(s,scenario?.validate,briefWhenWaiting,briefOwnedDrive);}
  // Main owns desktop UI automation. Retain one authenticated child identity,
  // notifying each blocked admission while actual WindowEvent focus is awaited.
  async function focusWindow(){
    bound();const a=active;assert(a?.confirmed&&!a.exited&&Number.isInteger(a.child.pid)&&a.child.pid>0,'only the confirmed owned native window may request focus');
    assert.equal(hash(read(binary,512*1024*1024)),binaryHash,'owned native executable changed');
    if(!a.focus_request){a.focus_request={pid:a.child.pid,executable:binary,sha256:binaryHash,port:a.port,reason:productStartCheck?'ordinary Source start map requires actual native window focus':'ordinary district map requires actual native window focus'};json(join(out,'window-focus-request-'+runs.indexOf(a)+'.json'),a.focus_request);}
    const request={...a.focus_request,attempt:a.focus_attempts=(a.focus_attempts??0)+1};console.log('SOP_NATIVE_WINDOW_FOCUS '+JSON.stringify(request));return request;
  }
  // Semantic refusals are not pending IO: surface them on a held step too.
  // Keep the generic fixed stepper's real ground/preparation retry policy.
  const fixed=fixedStepper({call:async command=>valid(await call(command)),validate:valid,fast:true,briefWhenWaiting}),step=fixed.step;
  const ownedDriveStep=briefOwnedDrive?(input,count=1)=>fixed.step(input,count,{briefOwnedDrive:true}):step;
  function mark(label,s=last){assert(trace.length<64);trace.push({label,game:s.game,progress:s.progress,crowd:s.crowd?{source:s.crowd.state?.source,active:s.crowd.state?.active,held:s.crowd.state?.held,contact_mutations:s.crowd.contact_mutations}:null,medical:s.medical,refuse:s.refuse,player_air:s.player_air,traffic_take:s.traffic_take,physics_record:storeTracePhysics(out,trace.length,s.physics,(s.brief_product_step||s.brief_owned_drive||s.brief_wait)?s.validation_scope:null),bins:s.bins,graphics:s.graphics,courier_walk:s.courier_walk,review_walk:s.review_walk,police_approach:s.police_approach,police_pit:s.police_pit,metro_approach:s.metro_approach,parked_egress:s.parked_egress,parked_drive:s.parked_drive,parked_approach:s.parked_approach,parked_setup:s.parked_setup});}
  let latestReadyUntil=0;
  async function ready(label){const pendingPassages=new Map();const until=latestReadyUntil=Date.now()+120000;while(Date.now()<until){active.commands.signal.throwIfAborted();assert(!active.exited,active.log);const raw=await call({op:'status'});if(initializingStatus(raw)){await sleep(30);continue;}const s=valid(raw);
    if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&!s.restoring&&s.ground_ready&&s.physics?.ready&&(fullProductProfile?productSourceReady(s):!newStart||s.physics.r2_ready)&&!s.save.busy&&(!(fullProductProfile||newStart)||s.streaming?.required_missing===0&&s.physics.io?.cpu_admission?.required_render_gpu?.ready===true&&s.physics.io.cpu_admission.required_render_gpu.current_packets_ready===true&&!s.physics.io.cpu_admission.required_render_gpu.scene_cpu_pending&&!s.physics.io.cpu_admission.required_render_gpu.unknown_packets)){
      if(fullProductProfile){
        // A ground page can be current before its neighbor-backed opening
        // replacement. Require every observed dependency to finish within
        // the original deadline, even if its old ticket has since retired.
        observePassages(pendingPassages,s.passages?.tiles??[],s.passages?.neighbor_upgrade);
        if(pendingPassages.size&&!s.physics.io?.upgrade?.error){await sleep(100);continue;}
        validateProductPackets(s);
        // Check the fresh catalogue on every start and device restoration,
        // including the last process. Keep observing passage dependencies
        // while it warms, under the same deadline and before the first tick.
        if(scenario?.requireCivilianCatalogue){
          if(!civilianCatalogueReady(s)){await sleep(30);continue;}
          console.log(JSON.stringify({label,run:runs.length,civilian_catalogue:s.crowd.visual.donors}));
        }
      }
      checkPhysics(s);
      let expected=sceneHomes.get(s.physics.epoch);
      if(!expected){
        assert.equal(s.physics.scene.steps,0,'new Scene home must be checked before its first step');
        const home=[s.game.car.x,s.game.car.y].map((v,i)=>Math.floor((v+index.origin[i])/index.tile));
        const stem='tiles/'+home.join('_');
        const tile=JSON.parse(read(join(data,stem+'.json'),2*1024*1024));
        expected=sourceSceneHome(index,mapped,s.game.car,tile,JSON.parse(read(join(data,'landmarks.json'),4*1024*1024)));
        for(const suffix of ['.json','.height.bin.gz','.tin.bin.gz','.levels.bin.gz','.ipr.bin.gz']){
          const path=stem+suffix;if(existsSync(join(data,path))){const b=read(join(data,path),16*1024*1024);inputs[path]={bytes:b.length,sha256:hash(b)};}
        }
        sceneHomes.set(s.physics.epoch,expected);
      }
      assert.deepEqual(s.physics.home,expected.home);assert.deepEqual(s.physics.home_rows,expected.rows);mark(label,s);return s;}await sleep(30);
  }throw Error('real source readiness timeout: '+label+' '+JSON.stringify({
    observedPassageDependencies:[...pendingPassages.keys()],
    civilianCatalogue:scenario?.requireCivilianCatalogue?last?.crowd?.visual?.donors:undefined,
    ready:last?.ready,restoring:last?.restoring,ground:last?.ground_ready,
    graphics:last?.graphics?.ready,save_busy:last?.save?.busy,
    physics:last?.physics?.ready,lamp_posts_wait:last?.physics?.lamp_posts_wait,
    lamp_posts_error:last?.street_lamps?.posts?.error,
    lamp_posts_bytes:last?.street_lamps?.posts?.whole_cpu_bytes,
    wire_poles_wait:last?.physics?.wire_poles_wait,
    r2_consumer_wait:last?.physics?.r2_consumer_wait,
    crowd_error:last?.crowd?.source?.error,crowd_wait:last?.crowd?.source?.wait,
  }));}
  async function start(slot,extra=[]){if(Array.isArray(slot)){extra=slot;slot=null;}assert(!active);sceneHomes.clear();assert.equal(hash(read(binary,512*1024*1024)),binaryHash);const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise(r=>server.close(r));
    const args=[...(productRuntime?productRuntime.args:['--stream',...(scenario?.sourceDefaultR2?[]:['--rapier-r1']),...(scenario?.flags??[]),'--source-atmosphere','--mute','--data',data,'--assets',join(root,'public'),'--save-dir',profile]),'--scripted',...(productRuntime?['--mute']:[]),'--test-render-hz',String(renderHz),...(queueRedrawBaseline?['--test-queue-redraw']:[]),...(stepBudget===null?[]:['--test-step-budget-ms',String(stepBudget)]),...(initialTime?['--test-initial-time-ms',initialTime]:[]),'--present',presentation,'--diagnostics',throughputMode?'cpu':'basic',...linkedStartArguments(slot,newStart,productRuntime?.args),'--test-port',String(port),'--width','960','--height','640',...(facade?['--facade-cache',facade]:[]),...extra];
    const child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_app=error,sop_render=info,sop_physics=error,wgpu_core=warn,wgpu_hal=warn'+(scenario?.cycleContactTrace?',sop_physics::cycle_contact=debug':'')}}),a=active={child,args,port,log:'',confirmed:false,exited:false};runs.push(a);
    observeOwnedChild(a);a.timer=setTimeout(()=>child.kill(),scenarioAllowance);
    const until=Date.now()+20000;while(Date.now()<until&&!a.confirmed){a.commands.signal.throwIfAborted();assert(!a.exited,a.log);a.confirmed=confirmsPort(a.log,port);if(!a.confirmed)await sleep(30);}assert(a.confirmed,'owned JSON port not confirmed');if(extra.includes('--start-screen'))return call({op:'status'});return ready('source-ready');
  }
  function recordWalkRoute(way,kind='walk'){assert(['walk','drive'].includes(kind));const raw=JSON.stringify(way),i=walkDirections.length,bytes=Buffer.byteLength(raw);assert(i<4096&&bytes<=2*1024*1024);
    const file=i<4?'western-'+kind+'-directions-'+i+'.json':null;if(file)writeFileSync(join(out,file),raw,{flag:'wx'});
    const r={index:i,kind,file,stored:file!==null,bytes,sha256:hash(raw),state:way.state,revision:way.revision,gap:way.gap,length:way.length,start_access:way.start_access,start_gap:way.start_gap};walkDirections.push(r);return r;}
  async function stop(){const a=active;try{await call({op:'shutdown'});}catch(e){if(e.native_child?.kind!=='exit'||a.exit?.code!==0||a.last_fatal)throw e;}await Promise.race([a.done,sleep(15000)]);assert(a.exited&&a.exit?.code===0,a.log);assert(!/panicked|uncaptured GPU error/i.test(a.log));a.cleanup={exited:true,exit:a.exit};clearTimeout(a.timer);active=null;}
  async function shot(label,view,{aim}={}){if(last.controls_help?.open)assert.equal(last.game.view,view,'help capture must retain its actual view');else{await call({op:'view',view});if(aim||district)await call({op:'orbit',yaw:aim?.yaw??0,pitch:aim?.pitch??0});}await step({handbrake:last.game.driving},24);
    // Streaming may retire an optional page after the last fixed step and
    // conservatively invalidate readiness until the next source synchronization.
    // Wait for genuine required sources; keep the final capture checks strict.
    if(scenario?.profile==='r2')await ready(label+'-physics-ready');
    let weatherKind=null,resume=false;
    if(scenario?.weatherCheck){const s=await call({op:'status'});weatherKind=s.weather_fx.kind;if(view!=='overhead'&&!s.game.paused){await call({op:'pause',value:true});resume=true;}}
    try{for(let attempt=0;attempt<4;attempt++){
      if(weatherKind!==null&&view!=='overhead')await waitWeather({call},weatherKind);
      const status=await call({op:'capture',path:join(out,label+'.png')}),draw=readCaptureStatus(join(out,label+'.json'));assert.deepEqual(draw.game,status.game);validateCaptureSamples(draw);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);const captured=valid({...status,...draw});
      if(scenario?.profile==='r2'&&!captured.physics.ready){
        assert(attempt<3&&preparingCaptures.length<32,'actual capture physics readiness did not converge');
        const name=label+'-physics-preparing-'+attempt;
        for(const extension of['.png','.json']){const target=join(out,name+extension);assert(!existsSync(target));renameSync(join(out,label+extension),target);}
        preparingCaptures.push({label,attempt,picture:name+'.png',status:name+'.json',reason:'physics_source_preparing',epoch:captured.physics.epoch,required:captured.physics.required,installed:captured.physics.installed});
        await ready(label+'-physics-retry-ready');continue;
      }
      const w=captured.weather_fx,particles=w&&(w.conditions.rain>.01||w.conditions.snow>.01);
      if(weatherKind!==null&&view!=='overhead'&&particles&&(w.pending||w.cover[3]!==1)){
        // Capture resolves the actual camera; a previous status can still name
        // its old exposure window. Retain the preparing frame, then wait for
        // this real frozen camera instead of accepting a stale roof mask.
        assert(attempt<3&&preparingCaptures.length<32,'actual capture exposure did not converge');
        const name=label+'-preparing-'+attempt;
        for(const extension of['.png','.json']){const target=join(out,name+extension);assert(!existsSync(target));renameSync(join(out,label+extension),target);}
        preparingCaptures.push({label,attempt,picture:name+'.png',status:name+'.json',camera:captured.camera,cover:w.cover,generation:w.cover_generation});
        continue;
      }
      checkFacadeCapture(captured,view,label==='r1-cold-third'?'cold-third':label,facadeProof);
      if(weatherKind!==null)weatherCapture(captured,weatherKind,view);
      return captured;
    }}finally{if(resume)await call({op:'pause',value:false});}
  }
  async function walkTo(point,label){let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play);
    if(label==='r1-actual-supported-pedestrian'){
      const candidates=parkedReviewCandidates(s,point),level=s.game.walker_support.level,car=structuredClone(s.game.car);let queries=0,chosen=null;
      for(const path of candidates){let from=[s.game.walker.x,s.game.walker.y],clear=true;
        for(const to of [...path,point]){const n=Math.max(1,Math.ceil(Math.hypot(to[0]-from[0],to[1]-from[1])/.25));
          for(let i=1;i<=n&&clear;i++)for(const [dx,dy] of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){
            assert(++queries<=1200,'bounded parked-body surface preflight');
            const p=await call({op:'surface',x:from[0]+(to[0]-from[0])*i/n+dx,y:from[1]+(to[1]-from[1])*i/n+dy,level});
            if(!(p.ready&&p.level===level&&p.cell===0&&Number.isFinite(p.height))){clear=false;break;}
          }if(!clear)break;from=to;
        }if(clear){chosen=path;break;}
      }
      if(candidates.length){assert(chosen,'neither actual parked-body bypass has clear ready support');originalHatch(s,{occupied:false});
        for(let i=0;i<chosen.length;i++){s=await walkTo(chosen[i],label+'-around-parked-'+i);assert(Math.hypot(s.game.car.x-car.x,s.game.car.y-car.y)<.2,'review bypass moved parked body');}
        mark('r1-actual-parked-body-bypass',{...s,review_walk:{car:{position:[car.x,car.y],heading:car.h,geometry:car.interaction_geometry},goal:point,corners:chosen,surface_queries:queries,level,scope:'ordinary local controls around actual parked body; not a WalkingWay'}});
      }
    }
    await call({op:'view',view:'eye'});let best=Infinity,stalled=0;
    for(let n=0;n<1500;n++){const w=s.game.walker,d=Math.hypot(w.x-point[0],w.y-point[1]);if(d<.3){mark(label,s);return s;}assert(d<25,'ordinary bounded review walk');await call({op:'orbit',yaw:wrap(Math.atan2(point[1]-w.y,point[0]-w.x)-w.h),pitch:0});s=await step({throttle:d<1?.4:.7});if(d<best-.03){best=d;stalled=0;}else stalled++;assert(stalled<240,'ordinary review walking is obstructed');}throw Error('bounded real walk did not arrive');}
  async function turnTo(point){
    // Overhead orbit rotates its camera, not the walking body. The caller may
    // have just captured a top view; select the real Eye controls explicitly.
    await call({op:'view',view:'eye'});
    // Let ordinary walking coast settle, then consume the queued body turn on
    // a real tick before a later pitch command can replace its pending yaw.
    let s=await step({handbrake:true},30);const w=s.game.walker,at=[w.x,w.y];
    await call({op:'orbit',yaw:wrap(Math.atan2(point[1]-w.y,point[0]-w.x)-w.h),pitch:0});
    s=await step({handbrake:true},1);
    assert(Math.hypot(s.game.walker.x-at[0],s.game.walker.y-at[1])<.03,'stationary review turn moved the walker');
    assert(Math.abs(wrap(Math.atan2(point[1]-s.game.walker.y,point[0]-s.game.walker.x)-s.game.walker.h))<.02,'ordinary review turn did not face the genuine prop');
  }
  async function board(){let s=await call({op:'interact'});assert(s.game.boarding.play?.kind==='in'||s.game.driving);for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({});originalHatch(s);await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});return s;}
  async function parkingTurn(s,move=step){let turned=0,lastHeading=s.game.car.h;const initial=lastHeading;for(const [target,direction,steer]of [[1.2,1,1],[2.5,-1,-1],[Math.PI,1,1]]){for(let n=0;n<2400&&turned<target;n++){const c=s.game.car,v=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);s=await move({throttle:Math.max(-.5,Math.min(.5,(direction*.75-v)*1.2)),steer});turned+=wrap(s.game.car.h-lastHeading);lastHeading=s.game.car.h;assert(turned>-.2);}assert(turned>=target,'ordinary three-point turn obstructed');s=await move({handbrake:true},180);turned+=wrap(s.game.car.h-lastHeading);lastHeading=s.game.car.h;}assert(Math.abs(wrap(s.game.car.h-initial-Math.PI))<.15);return s;}
  async function inspectBins(s){await step({handbrake:true},180);s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({});assert(!s.game.driving&&!s.game.boarding.play);const exit=[s.game.walker.x,s.game.walker.y];await walkTo(source.walking_point,'source-standing-bins');await turnTo(source.rows.find(r=>r.row===source.contact_row).point);await call({op:'orbit',yaw:0,pitch:-.28});const eye=await shot('r1-standing-pedestrian-eye','eye');assert(eye.capture_draw.furniture_bin_draws>0);await shot('r1-standing-top','overhead');await walkTo(exit,'actual-return-door');return board();}
  async function saved(slot){let s=await call({op:'status'});while(s.save.busy){await sleep(30);s=await call({op:'status'});}const count=s.save.completed;await call({op:'save',slot});const until=Date.now()+15000;do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>count)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>count&&s.save.last_slot===slot);savedRaw=read(slotPath(profile,slot),1024*1024);const saved=validator.upgrade(JSON.parse(savedRaw));assert(saved&&saved.car===null&&saved.clock===s.progress.clock);mark('source-f5',s);return s;}
  async function menuReload(label){let s=await selectSavedGames(call);await call({op:'pause_menu',action:'activate'});const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games.state.open);for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!=='hand:1';n++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,'hand:1');const epoch=s.pause_menu.scene_epoch;await call({op:'saved_games',action:'activate'});await call({op:'saved_games',action:'activate'});s=await ready(label);assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(hash(read(slotPath(profile,'auto'),1024*1024)),hash(savedRaw));return s;}
  async function shortProductThroughput(initial){
    assert.equal(initial.detailed_avatar.body,throughputCharacter,'ordinary stored Character did not reach actual first Start');
    const receipt={mode:throughputMode,product_step_projection:{requested:briefProductStep,scope:briefProductStep?PRODUCT_STEP_SCOPE:null,replies:productStepReplies},queue_redraw_baseline:queueRedrawBaseline,complete:false,correctness_only:true,performance_qualified:false,identity:{binary_sha256:binaryHash,graphics:fixedGraphics,character:characterInputProof,seed_sha256:seedHash,runtime_manifest:productRuntime.manifest_sha256,runtime_inputs_sha256:hash(JSON.stringify(productRuntime.inputs)),initial_time_ms:initialTime,load_policy:'status-only-before-and-after-warm-existing-ready-deadlines-census-v2'},phases:[],logical_controls:[],measured_wall_ms:0};
    if(initialTime){const fields=Object.fromEntries(new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Prague',weekday:'short',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).formatToParts(new Date(Number(initialTime))).map(p=>[p.type,p.value]));const day=['Mon','Tue','Wed','Thu','Fri','Sat','Sun'].indexOf(fields.weekday);assert(day>=0);const expected=day*86400+Number(fields.hour)*3600+Number(fields.minute)*60+Number(fields.second);assert(Math.abs(initial.progress.clock-(expected+initial.game.elapsed))<1e-5,'recorded instant did not reach actual first Start');}
    const epoch=initial.physics.epoch,money=initial.progress.money,health=initial.progress.health,collisions=initial.game.collisions,body=initial.detailed_avatar.body;
    assert.equal(activeProductFootGuard,null,'one active immutable Foot workload baseline');
    assert(Number.isSafeInteger(initial.physics.scene.steps)&&initial.physics.scene.steps>=0,'actual initial Foot Scene sequence required');
    activeProductFootSequence=initial.physics.scene.steps;
    activeProductFootGuard=productFootGuard(initial);
    receipt.product_foot_guard={...activeProductFootGuard,observations:productFootObservations};
    let total=0;
    function guard(reply){valid(reply);const v=reply.brief_wait?reply.validation:reply;assert.equal(v.physics.epoch,epoch,'short workload Scene changed');if(reply.brief_wait)return reply;
      assert(!v.game.driving&&!v.game.paused&&!v.game.boarding.play&&!v.game.walker.flight,'short workload lost ordinary Foot');assert.equal(v.progress.money,money);assert.equal(v.progress.health,health);assert.equal(v.game.collisions,collisions,'short workload real contact');assert.equal(v.detailed_avatar.body,body);return reply;}
    function checkpoint(label,v){guard(v);productFamilies(v);const population={traffic:v.traffic?.poses,motion:v.motion?.poses,cycles:v.traffic?.cycle_poses,motion_cycles:v.motion?.cycle_poses,crowd:v.crowd?.state?.poses};
      const census=throughputContentCensus(v),population_sha256=hash(JSON.stringify(population)),state={game:v.game,progress:v.progress,epoch:v.physics.epoch,step:v.physics.scene.steps,player_vehicle:v.player_vehicle,population_sha256,...census};
      const scene=v.physics.scene;assert.equal(scene.solve_timing_enabled,true,'short throughput requires the opt-in actual pipeline counter');assert(Number.isSafeInteger(scene.solve_count)&&scene.solve_count>=0&&Number.isFinite(scene.solve_ms)&&scene.solve_ms>=0);
      const record={label,file:'throughput-'+label+'.json',point:[v.game.walker.x,v.game.walker.y],epoch:v.physics.epoch,sequence:scene.steps,solve_timing_enabled:scene.solve_timing_enabled,solve_count:scene.solve_count,solve_ms:scene.solve_ms,elapsed:v.game.elapsed,clock:v.progress.clock,presentation_frames:v.frames,tram_picture_publications:v.trams.runtime.pictures.published,queue_poll:v.scripted_queue_poll,...census,population_sha256,state_sha256:hash(JSON.stringify(state)),traffic:v.traffic?.state?.active,crowd:v.crowd?.state?.active};json(join(out,record.file),v);return record;}
    let previousCheckpoint;
    async function settleLoad(start,label){
      const row=(receipt.load_settle??={})[label]={status_requests:0,sleep_requested_ms:0,sleep_wall_ms:0,completed_steps:0,settled:false},began=performance.now(),until=Math.min(latestReadyUntil,deadline);
      const before={elapsed:start.game.elapsed,clock:start.progress.clock,steps:start.physics.scene.steps};let current=start,stable=null;
      try{while(Date.now()<until){bound();guard(current);validateProductLoading(current);assert.deepEqual({elapsed:current.game.elapsed,clock:current.progress.clock,steps:current.physics.scene.steps},before,'Status-only load settling advanced real simulation');
          if(productLoadIdle(current)){const census=throughputContentCensus(current),key=JSON.stringify(census);if(stable?.key===key&&current.frames>stable.frame){row.settled=true;row.census=census;return current;}if(stable?.key!==key)stable={key,frame:current.frames};}else stable=null;
          const sleepAt=performance.now();await sleep(30);row.sleep_requested_ms+=30;row.sleep_wall_ms+=performance.now()-sleepAt;row.status_requests++;current=await call({op:'status'});
        }throw Error('settled full workload unavailable within existing readiness deadline');
      }finally{row.wall_ms=performance.now()-began;row.last_streaming=current.streaming;row.last_io=current.physics?.io;json(join(out,'throughput-load-'+label+'-last.json'),last??current);}
    }
    async function phase(label,work){
      const io={requests:0,request_bytes:0,response_bytes:0,connect_wall_ms:0,first_byte_wall_ms:0,first_byte_samples:0,decode_parse_wall_ms:0,client_wall_ms:0,by_op:{}};
      transportTiming=row=>{const key=row.op==='step'?'step':row.op==='status'?'status':'controller',r=io.by_op[key]??={requests:0,request_bytes:0,response_bytes:0,connect_wall_ms:0,first_byte_wall_ms:0,first_byte_samples:0,decode_parse_wall_ms:0,client_wall_ms:0};for(const target of[io,r]){target.requests++;for(const k of['request_bytes','response_bytes','connect_wall_ms','first_byte_wall_ms','decode_parse_wall_ms','client_wall_ms'])if(Number.isFinite(row[k]))target[k]+=row[k];if(Number.isFinite(row.first_byte_wall_ms))target.first_byte_samples++;}};
      const steps=fixedStepper({call,validate:guard,fast:true,briefWhenWaiting:true});
      const logical=throughputStep(throughputMode,(input,count)=>steps.step(input,count), (input,count)=>{assert(total+count<=600,'short workload completed-step envelope');total+=count;assert(receipt.logical_controls.length<600);receipt.logical_controls.push({phase:label,input:{...input},count});});
      const projectionBefore={...productStepReplies},footBefore={...productFootObservations},row={label,stats:steps.stats,transport:io};receipt.phases.push(row);const began=performance.now();
      try{await work(logical);row.controller_wall_ms=performance.now()-began;const readyAt=performance.now(),current=await ready('throughput-'+label);row.post_ready_wall_ms=performance.now()-readyAt;row.total_wall_ms=performance.now()-began;transportTiming=undefined;row.end=checkpoint(label,current);if(Number.isSafeInteger(previousCheckpoint.presentation_frames)&&Number.isSafeInteger(row.end.presentation_frames)){row.presentation_frames=row.end.presentation_frames-previousCheckpoint.presentation_frames;assert(row.presentation_frames>=0);row.presentation_cadence_hz=row.presentation_frames/(row.total_wall_ms/1000);}previousCheckpoint=row.end;if(label!=='warm')receipt.measured_wall_ms+=row.total_wall_ms;return current;}
      finally{transportTiming=undefined;row.controller_wall_ms??=performance.now()-began;row.product_step_replies=Object.fromEntries(Object.keys(productStepReplies).map(k=>[k,productStepReplies[k]-projectionBefore[k]]));row.product_foot_observations=Object.fromEntries(Object.keys(productFootObservations).map(k=>[k,productFootObservations[k]-footBefore[k]]));}
    }
    try{
      receipt.before_load=checkpoint('before-load',initial);
      initial=await settleLoad(initial,'before-warm');receipt.initial=checkpoint('initial',initial);previousCheckpoint=receipt.initial;
      const warmed=await phase('warm',step=>step({},120));
      if(briefProductStep)assert(receipt.phases[0].product_step_replies.projected>0,'requested product Step projection was never applied during warm-up');
      const settled=await settleLoad(warmed,'after-warm');receipt.measured_start=checkpoint('measured-start',settled);previousCheckpoint=receipt.measured_start;
      await phase('neutral',step=>step({},120));
      const tile=JSON.parse(read(join(data,'tiles/52_61.json'),2*1024*1024)),edge=tile.walk.find(e=>e.id==='8916155336>8916155339>0');assert(edge&&!edge.bridge&&!edge.tunnel&&(edge.level??0)===0);const goal=edge.pts.at(-1);assert.deepEqual(goal,[-4202.32,2267.69]);receipt.authored={tile:[52,61],edge:edge.id,goal};
      await phase('run',step=>walkSourceRoute({call,step,mark,recordWalkRoute},{goal,goalLevel:0,label:'short-full-product-run',pace:'run',endpointGap:.25,arrived:v=>Math.hypot(v.game.walker.x-goal[0],v.game.walker.y-goal[1])<.25,guard}));
      receipt.final=receipt.phases.at(-1).end;if(briefProductStep)assert(productStepReplies.projected>0,'requested product Step projection was never applied');
      assert.equal(productFootObservations.completed,receipt.phases.reduce((sum,p)=>sum+p.stats.completed,0),'Native Foot observation missed a real workload tick');
      if(throughputVisuals){
        // Affected Source-selection visuals share this real short route. They
        // follow ALL sealed timing/census checkpoints and add no fixed tick.
        receipt.visual_checkpoints=[];
        const fixedState={elapsed:receipt.final.elapsed,clock:receipt.final.clock,steps:receipt.final.sequence};
        for(const view of ['eye','overhead']){
          const label='throughput-final-'+view;
          // shot() deliberately coasts24 ticks for route reviews. Here use
          // the SAME capture/status validators with no additional Step.
          await call({op:'view',view});
          const status=await call({op:'capture',path:join(out,label+'.png')}),draw=readCaptureStatus(join(out,label+'.json'));
          assert.deepEqual(draw.game,status.game);validateCaptureSamples(draw);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);
          const captured=valid({...status,...draw});
          assert.deepEqual({elapsed:captured.game.elapsed,clock:captured.progress.clock,steps:captured.physics.scene.steps},fixedState,'post-workload capture advanced simulation');
          receipt.visual_checkpoints.push({view,image:label+'.png',status:label+'.json',sequence:captured.physics.scene.steps,overhead_zoom:captured.overhead_zoom});
        }
        const afterVisual=guard(await call({op:'status'}));
        if(throughputRecovery){
          const before=afterVisual.graphics.generation,epoch=afterVisual.physics.epoch;
          await call({op:'gpu_destroy'});
          const recovered=guard(productFamilies(await ready('throughput-post-workload-recovery')));
          assert.equal(recovered.graphics.generation,before+1,'post-workload GPU destruction did not recreate exactly one device');assert.equal(recovered.graphics.last_fault.callback?.reason,'Destroyed','actual device destruction callback missing');assert.equal(recovered.physics.epoch,epoch,'device recovery changed actual Scene');
          assert.deepEqual({elapsed:recovered.game.elapsed,clock:recovered.progress.clock,steps:recovered.physics.scene.steps},fixedState,'post-workload recovery advanced simulation');
          const label='throughput-recovered-overhead',status=await call({op:'capture',path:join(out,label+'.png')}),draw=readCaptureStatus(join(out,label+'.json'));
          assert.deepEqual(draw.game,status.game);validateCaptureSamples(draw);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);
          const captured=guard(valid({...status,...draw}));assert.deepEqual({elapsed:captured.game.elapsed,clock:captured.progress.clock,steps:captured.physics.scene.steps},fixedState,'recovery capture advanced simulation');
          receipt.post_workload_recovery={complete:true,before_generation:before,after_generation:captured.graphics.generation,epoch,sequence:captured.physics.scene.steps,image:label+'.png',status:label+'.json'};
        }
      }
      receipt.complete=true;
    }catch(error){receipt.error=error.stack;throw error;}
    finally{activeProductFootGuard=null;activeProductFootSequence=null;transportTiming=undefined;receipt.logical_control_sha256=hash(JSON.stringify(receipt.logical_controls));try{receipt.comparison=option('product-throughput-baseline')?compareThroughput(JSON.parse(read(resolve(root,option('product-throughput-baseline')),STATUS_JSON_LIMIT)),receipt):{comparable:false,reason:'baseline not supplied; pair only after recorded state/input checks'};json(join(out,'throughput.json'),receipt);}catch(artifactError){if(!receipt.error)throw artifactError;console.error('secondary throughput artifact error: '+artifactError.message);}}
    return receipt;
  }
  // Short ordinary controls on the unchanged complete product launch.
  async function productPlay(initial){
    const receipt={complete:false,scope:'All18-family ordinary startup; short walk, original Hatch timed entry, Physical throttle/steer/brake/exit, manual Source save. Long traversal, audio and performance unqualified.'};
    const path=join(out,'product-play.json'),speed=v=>Math.hypot(v.game.car.vx,v.game.car.vy);
    let s=initial;const foot=[s.game.walker.x,s.game.walker.y],walked=s.game.distance_walked;
    try{
      originalHatch(s,{occupied:false});
      s=await walkTo(nearestFrontDoor(s),'product-real-door-walk');
      receipt.walk={from:foot,to:[s.game.walker.x,s.game.walker.y],distance:s.game.distance_walked-walked};
      assert(receipt.walk.distance>.25,'ordinary walk produced no travel');
      await shot('product-play-pedestrian-eye','eye');
      s=await board();const key=originalHatch(s),origin=[s.game.car.x,s.game.car.y];
      receipt.entry={key,sequence:s.physics.scene.steps,body:s.player_vehicle};mark('product-play-entered',s);
      for(let n=0;n<240&&Math.hypot(s.game.car.x-origin[0],s.game.car.y-origin[1])<3;n+=4){s=await step({throttle:.25},4);assert.equal(originalHatch(s),key);}
      assert(speed(s)>.2&&Math.hypot(s.game.car.x-origin[0],s.game.car.y-origin[1])>=3,'Physical throttle produced no motion');
      const heading=s.game.car.h;s=await step({throttle:.1,steer:.12},12);assert.equal(originalHatch(s),key);
      assert(Math.abs(wrap(s.game.car.h-heading))>1e-5,'Physical steering produced no yaw');
      const before=speed(s);let braking=false;
      for(let n=0;n<120&&speed(s)>.15;n++){s=await step({throttle:-.5,handbrake:true},1);assert.equal(originalHatch(s),key);braking ||= s.game.car.braking;}
      assert(braking&&speed(s)<before&&speed(s)<=.15,'actual braking did not stop the body');
      receipt.drive={origin,to:[s.game.car.x,s.game.car.y],distance:Math.hypot(s.game.car.x-origin[0],s.game.car.y-origin[1]),speed_before_braking:before,stopped_speed:speed(s),heading_change:wrap(s.game.car.h-heading)};
      mark('product-play-braked',s);await shot('product-play-driven-third','third');await shot('product-play-driven-overhead','overhead');
      s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
      assert(!s.game.driving&&!s.game.boarding.play,'ordinary timed exit failed');
      s=await saved('hand:1');const snapshot=validator.upgrade(JSON.parse(savedRaw));assert(snapshot,'Source validator rejected manual save');
      receipt.save={slot:'hand:1',sha256:hash(savedRaw),walker:[s.game.walker.x,s.game.walker.y],progress:s.progress,source:snapshot};
      await shot('product-play-saved-third','third');receipt.complete=true;return receipt;
    }catch(error){receipt.error=error.stack;throw error;}
    finally{json(path,receipt);}
  }
  async function productFeatures({controllerOnly=false}={}){
    assert(fullProductProfile && fixedGraphics==='auto');
    const evidence = join(out,controllerOnly?'saved-controller.json':'product-features.json');
    let s=valid(await call({op:'status'}));assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused);
    const receipt={complete:false,hardware_qualified:false,captures:[],observations:[]};json(evidence,receipt);
    const originalLanguage=s.pause_menu.state.language;
    const stable=v=>({epoch:v.physics.epoch,sequence:v.physics.scene.steps,body:v.detailed_avatar.body,clock:v.progress.clock,money:v.progress.money,health:v.progress.health,elapsed:v.game.elapsed,walker:v.game.walker,car:v.game.car});
    const initial=stable(s),manualPrefix='kv-'+Buffer.from('save:hand:').toString('hex');
    const manualFiles=()=>Object.fromEntries(readdirSync(profile).filter(n=>n.startsWith(manualPrefix)).sort().map(n=>[n,hash(read(join(profile,n),16*1024*1024))]));
    async function waitFor(predicate,label){const until=Date.now()+15000;for(;;){s=valid(await call({op:'status'}));if(predicate(s))return s;assert(Date.now()<until,label);await sleep(30);}}
    // Ordinary writer, never patched Source data. Keep this real save for the
    // later Continue/New lifecycle; all following controls only arm/cancel.
    const completed=s.save.completed;await call({op:'save'});
    s=await waitFor(v=>!v.save.busy&&v.save.completed>completed,'feature manual save');
    assert.deepEqual(stable(s),initial,'manual save advanced the current Scene/body/clock');
    const slot=s.save.last_slot;assert(/^hand:\d+$/.test(slot));const files=manualFiles();
    function unchanged(v){validateProductPackets(v);assert.deepEqual(stable(v),initial,'feature UI changed Scene/body/clock/money/health');assert.deepEqual(manualFiles(),files,'arm/cancel/Refresh changed manual saves');assert(!v.restoring&&!v.pause_menu.loading&&!v.save.busy);return v;}
    function observe(label,v){unchanged(v);receipt.observations.push({label,state:v.saved_games,epoch:v.physics.epoch,sequence:v.physics.scene.steps,body:v.detailed_avatar.body,clock:v.progress.clock,money:v.progress.money,health:v.progress.health});}
    const pad=padStepper({call:async command=>valid(await call(command)),validate:valid});
    async function tap(button){unchanged(await pad.step({buttons:0},1));s=unchanged(await pad.step({buttons:1<<button},1));return s;}
    async function openSaved(){
      s=await call({op:'status'});if(!s.pause_menu.state.open)s=await call({op:'pause_menu',action:'toggle'});
      for(let n=0;n<7&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});
      assert.equal(s.pause_menu.state.selected,2);
      if(controllerOnly){
        await pad.step({buttons:0},1);
        await pad.step({buttons:1},1);
        await pad.step({buttons:0},1);
      }else await call({op:'pause_menu',action:'activate'});
      s=await waitFor(v=>v.saved_games.state.open&&v.saved_games.operation==='Idle','feature Saved Games catalog');
      for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==slot;n++)s=await call({op:'saved_games',action:'down'});
      assert.equal(s.saved_games.state.selected_slot,slot);assert(s.game.paused);unchanged(s);return s;
    }
    async function featurePicture(label){
      const state=valid(await call({op:'capture',path:join(out,label+'.png')})),draw=readCaptureStatus(join(out,label+'.json'));
      assert.deepEqual(draw.game,state.game);validateCaptureSamples(draw);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);
      checkFacadeCapture({...state,...draw},state.game.view,label,facadeProof);unchanged(state);
      receipt.captures.push({label,image:label+'.png',status:label+'.json',language:state.saved_games.state.language,control:state.saved_games.state.controller_control});return state;
    }
    async function checkArmed(name){
      assert(s.saved_games.state.confirming);
      observe('controller-'+name+'-armed',s);
      if(controllerOnly){
        const captured=await featurePicture('saved-controller-'+name+'-armed');
        assert(captured.saved_games.state.confirming);
        assert.equal(captured.saved_games.state.controller_control,s.saved_games.state.controller_control);
      }
    }
    try{
      await call({op:'pause_menu',action:'toggle'});if(originalLanguage!=='en')await call({op:'pause_menu',action:'language'});
      await openSaved();
      if(controllerOnly){
        await featurePicture('saved-controller-initial');
        s=await waitFor(v=>v.saved_games.state.controller_control==='Load','controller initial focus');
        assert(!s.saved_games.state.confirming);
      }
      await tap(0);assert.equal(s.saved_games.state.controller_control,'Load');await checkArmed('load');
      await tap(1);assert(!s.saved_games.state.open&&!s.saved_games.state.confirming&&s.pause_menu.state.open&&s.game.paused);
      await openSaved();await tap(15);assert.equal(s.saved_games.state.controller_control,'Delete');await tap(0);await checkArmed('delete');
      await tap(1);assert(!s.saved_games.state.open&&!s.saved_games.state.confirming&&s.pause_menu.state.open&&s.game.paused);
      await openSaved();await tap(15);await tap(15);assert.equal(s.saved_games.state.controller_control,'Export');assert(!s.saved_games.state.confirming);observe('controller-export-focus-only',s);
      await tap(15);assert.equal(s.saved_games.state.controller_control,'Refresh');await tap(0);
      await waitFor(v=>v.saved_games.operation==='Idle','controller actual Refresh');assert.equal(s.saved_games.state.selected_slot,slot);assert.equal(s.saved_games.state.controller_control,'Refresh');observe('controller-refreshed',s);
      s=await featurePicture('product-controller-en-refresh');assert.equal(s.saved_games.state.language,'en');
      await tap(1);await call({op:'pause_menu',action:'language'});await openSaved();await tap(15);
      assert.equal(s.saved_games.state.language,'cs');assert.equal(s.saved_games.state.controller_control,'Delete');await featurePicture('product-controller-cs-delete');
      await tap(0);await checkArmed('cs-delete');await tap(1);
      if(controllerOnly && scenario?.controllerSettings){
        receipt.settings=await scenario.controllerSettings({
          tap, capture:featurePicture, status:async()=>unchanged(await call({op:'status'})),
          pointerCall:async command=>unchanged(valid(await call(command))),
          language:async()=>unchanged(await call({op:'pause_menu',action:'language'})),
        });
        assert(receipt.settings.complete);
      }
      s=await call({op:'status'});if(s.pause_menu.state.language!==originalLanguage)await call({op:'pause_menu',action:'language'});
      unchanged(await pad.step({buttons:0},1));s=unchanged(await call({op:'pause_menu',action:'close'}));assert(!s.pause_menu.state.open&&!s.game.paused);receipt.controller={complete:true,slot,manual_sha256:files,pad:pad.stats,destructive_actions:0};
      if(controllerOnly){
        receipt.scope='Saved Games controls only, software pad, no physical device or material qualification';
        receipt.complete=true;
        return receipt;
      }
      receipt.material_look=await checkGlobalLook({call:async command=>validateProductPackets(valid(await call(command))),shot:async(...args)=>validateProductPackets(await shot(...args)),profile,residentStopOnly:true});
      assert.deepEqual(manualFiles(),files,'MaterialLook changed manual saves');
      receipt.complete=true;return receipt;
    }catch(error){receipt.error=error.stack;throw error;}
    finally{
      let cleanupError;try{s=await call({op:'status'});if(s.saved_games.state.open)s=await call({op:'saved_games',action:'back'});if(s.pause_menu.state.open&&!s.settings.open){if(s.pause_menu.state.language!==originalLanguage)await call({op:'pause_menu',action:'language'});await call({op:'pause_menu',action:'close'});}}catch(error){receipt.cleanup_error=error.stack;cleanupError=error;}
      json(evidence,receipt);if(cleanupError&&!receipt.error)throw cleanupError;
    }
  }
  async function productTours(initial){
    const receipt={complete:false,scope:'Natural first Tours formation/current identity and umbrella bank ONLY; full movement/route and close visual qualification remain required',visual_qualified:false,movement_qualified:false,observations:[]};
    const file=join(out,'product-tours.json');json(file,receipt);
    assert.equal(activeProductFootGuard,null);activeProductFootGuard=productFootGuard(initial);activeProductFootSequence=initial.physics.scene.steps;
    const baseline=activeProductFootGuard.expected,elapsed=initial.game.elapsed,sequence=initial.physics.scene.steps;
    const idKey=id=>{assert(Number.isSafeInteger(id?.slot)&&id.slot>=0&&Number.isSafeInteger(id?.generation)&&id.generation>0,'actual full City actor ID absent');return JSON.stringify([id.slot,id.generation]);};
    function guard(reply){
      valid(reply);const s=reply.brief_wait?reply.validation:reply;assert.equal(s.physics.epoch,baseline.epoch);
      if(reply.brief_wait)return reply;
      validateProductLoading(s);
      assert(!s.game.paused&&!s.game.driving&&!s.game.boarding.play&&!s.game.walker.flight);
      for(const field of ['money','health'])assert.equal(s.progress[field],baseline[field]);assert.equal(s.game.collisions,baseline.collisions);assert.equal(s.detailed_avatar.body,baseline.body);
      const t=s.crowd?.state?.tours;assert(t&&Number.isSafeInteger(t.started)&&t.started>=0&&Array.isArray(t.groups)&&t.groups.length===23,'actual Source Tours family unavailable');
      receipt.observations.push({sequence:s.physics.scene.steps,elapsed:s.game.elapsed,clock:t.clock,started:t.started,pending:t.pending,ended:t.ended});return reply;
    }
    let s=initial;
    try{
      guard(s);assert.equal(s.crowd.state.tours.started,0,'fresh first tick already lost the first formation boundary');assert(elapsed<.05);
      json(join(out,'product-tours-initial.json'),s);
      // Batch only before the actual Source2s spawn boundary, then observe
      // every real tick and stop at the first start, including a failed/end
      // in that same tick; never select a later convenient surviving group.
      const beforeSpawn=Math.max(0,Math.floor((1.9-s.game.elapsed)*60));
      if(beforeSpawn)s=await step({},beforeSpawn,{onReply:guard});
      while(s.crowd.state.tours.started===0&&s.game.elapsed<10)s=await step({},1,{onReply:guard});
      s=guard(productFamilies(await ready('product-tours-first-group')));
      const tours=s.crowd.state.tours;json(join(out,'product-tours-first-group.json'),s);
      assert(tours.started>0,'no natural Tours start in the bounded unchanged Day New setup');
      const groups=tours.groups.filter(Boolean);assert(groups.length>0,'the first natural group ended before its first observable sample');
      const poses=s.crowd.state.poses,owners=new Set();
      receipt.groups=groups.map(group=>{
        const key=idKey(group.guide);assert(!owners.has(key));owners.add(key);
        assert(Number.isSafeInteger(group.serial)&&group.serial>=0&&Number.isSafeInteger(group.umbrella)&&group.umbrella>=0);
        assert(Array.isArray(group.members)&&group.members.length===16);const members=group.members.filter(Boolean).map(idKey);assert.equal(new Set(members).size,members.length);assert(!members.includes(key));
        const pose=poses.find(p=>idKey(p.id)===key);assert(pose,'first guide has no current full-ID Crowd pose');assert(['walk','rejoin','hold'].includes(pose.state));
        return {...group,pose,person_serial_directly_exposed:false,kept_directly_exposed:false};
      });
      const bank=s.weather_fx.umbrellas,gpu=s.weather_fx.umbrella_gpu;
      assert(bank&&bank.current_owner&&bank.epoch===s.physics.epoch&&!bank.error&&bank.count<=bank.capacity);
      assert(gpu?.ready&&gpu.current_owner&&gpu.epoch===bank.epoch&&gpu.count===bank.count&&gpu.capacity>=bank.capacity);
      const rows=[...(bank.sample??[]),...(bank.closest?[bank.closest]:[])];
      receipt.umbrella_rows=receipt.groups.map(group=>{const row=rows.find(row=>idKey(row.id)===idKey(group.guide));if(row)assert.equal(row.serial,group.umbrella,'current guide canopy has the wrong bright Source serial');return{guide:group.guide,row:row??null,exposed:!!row};});
      receipt.umbrella_bank={count:bank.count,capacity:bank.capacity,epoch:bank.epoch,rows_hash:bank.rows_hash,gpu};
      receipt.umbrella_guide_qualified=receipt.umbrella_rows.some(row=>row.exposed);
      receipt.umbrella_observation_scope=receipt.umbrella_guide_qualified?'same-ID current canopy row/bright serial and retained bank':'current bank only; bounded status/shelter may omit guide row, positive guide canopy remains unqualified';
      receipt.epoch=s.physics.epoch;receipt.completed_ticks=s.physics.scene.steps-sequence;receipt.simulation_seconds=s.game.elapsed-elapsed;receipt.source=tours;
      const held={game:s.game,progress:s.progress,epoch:s.physics.epoch,sequence:s.physics.scene.steps,tours};receipt.captures=[];
      for(const view of ['overhead','eye']){
        await call({op:'view',view});s=guard(productFamilies(await ready('product-tours-'+view)));
        const label='product-tours-'+view,status=await call({op:'capture',path:join(out,label+'.png')}),draw=readCaptureStatus(join(out,label+'.json'));
        validateCaptureSamples(draw);assert.deepEqual(draw.game,status.game);guard(status);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);
        assert.equal(status.physics.epoch,held.epoch);assert.equal(status.physics.scene.steps,held.sequence);assert.equal(status.game.elapsed,held.game.elapsed);assert.deepEqual(status.progress,held.progress);assert.deepEqual(status.crowd.state.tours,held.tours);
        receipt.captures.push({view,image:label+'.png',status:label+'.json',close_guide_pixels_qualified:false});
      }
      receipt.complete=true;return receipt;
    }catch(error){receipt.error=error.stack;throw error;}
    finally{activeProductFootGuard=null;activeProductFootSequence=null;json(file,receipt);}
  }
  const helpPictures=[];
  try{await lease.take();deadline=Date.now()+scenarioAllowance;
    if(productStartCheck){
      const completed=[];let throughput,features,tours,play;const start_screen=await checkStartScreen({call,start,stop,out,profile,exited:null,freshFirst:true,firstStartOnly:!!throughputMode,focusWindow,linkedPoint:productRuntime.start.at,continueCharacter,liveNew:productToursCheck||productPlayCheck,returnMenu:productReturnMenuCheck,returnMenuAt:productReturnMenuFirstStart?'first-started':'continued',
        validateLive:async label=>{const state=productFamilies(await ready('full-product-'+label));verifyGraphicsInput(state,fixedGraphics);return state;},
        afterLive:async(label,initial)=>{
          const guarded=productReturnMenuCheck&&label==='returned-continued';let stepped;
          if(guarded){assert.equal(activeProductFootGuard,null);activeProductFootGuard=productFootGuard(initial);activeProductFootSequence=initial.physics.scene.steps;}
          try{stepped=await step({},1);}finally{if(guarded){activeProductFootGuard=null;activeProductFootSequence=null;}}
          const next=productFamilies(await ready('full-product-'+label+'-step-current'));mark('full-product-'+label+'-completed-step',next);
          const row={label,epoch:next.physics.epoch,sequence:next.physics.scene.steps,clock:next.progress.clock,...(guarded?{native_guard:stepped.batch.product_foot_guard}:{})};completed.push(row);
          if(productPlayCheck&&label==='first-started')play=await productPlay(next);if(throughputMode)throughput=await shortProductThroughput(next);if(productFeatureCheck&&label==='first-started')features=await productFeatures();if(productToursCheck&&label==='live-new-day')tours=await productTours(next);return row;
        }});
      result={seed_resume_used:false,scope:throughputMode?'Short ordinary first Start warm/neutral/authored-run throughput ONLY; no Continue/New/fullstartup/FPS acceptance':'Canonical all18-family ordinary first Start/Continue/New, exact Source saves and real completed fixed step in each published Scene; no full-family gameplay/performance acceptance',runtime:{manifest_sha256:productRuntime.manifest_sha256,flags:productRuntime.flags,required_banks:productRuntime.required_banks,inputs:productRuntime.inputs,start:productRuntime.start},start_screen,completed,...(throughputMode?{throughput}: {}),...(productPlayCheck?{play}: {}),...(productFeatureCheck?{features}: {}),...(productToursCheck?{tours}: {})};passed=true;
    }else{
    let s=await start(seedSlot);verifyGraphicsInput(s,fixedGraphics);if(graphicsInputProof)graphicsInputProof.observed_choice=s.settings.graphics.stored.choice;if(newStart){checkStartupInputs(startupPlan,data);linkedConstructor=validateNewFoot(s,startupPlan);}else{assert.equal(s.progress.clock,seed.clock);assert.equal(s.game.driving,!!scenario?.ownedSeed);const actual=scenario?.ownedSeed?s.game.car:s.game.walker;assert(Math.hypot(actual.x-initial[0],actual.y-initial[1])<.003);}await shot('r1-cold-third','third');await shot('r1-cold-top','overhead');
    if(helpCheck)helpPictures.push(...await checkControlsHelp({call,step,shot,mark},'foot',{languages:true}));
    // The existing short resume carrier can also qualify the same offline UI
    // and paused recovery without replaying the unrelated full driving route.
    if(!scenario?.movingAutoCheck&&!scenario?.ownedSeed&&(!resumeCheck||helpCheck)){await call({op:'pause',value:true});s=await call({op:'status'});const held={game:s.game,progress:s.progress,poses:s.physics.poses,epoch:s.physics.epoch},generation=s.graphics.generation,cityRoom=s.near_traffic.logical_capacity;await call({op:'gpu_destroy'});s=await ready('initial-device-recovery');assert(s.near_traffic.logical_capacity>=cityRoom,'GPU recovery lost paid complete logical car picture room');if(cityRoom>1024){assert(s.near_traffic.logical_cpu_reserved>0);assert(s.near_traffic.logical_gpu_buffer_and_upload_reserved>=cityRoom*80*2,'replacement complete car buffer/Queue loan absent');}assert.equal(s.graphics.generation,generation+1);assert.equal(s.graphics.last_fault.callback?.reason,'Destroyed');assert.deepEqual({game:s.game,progress:s.progress,poses:s.physics.poses,epoch:s.physics.epoch},held);await call({op:'pause',value:false});}
    if(resumeCheck){
      // Same cold saved-Foot F11 boundary: do not create an unrelated held
      // gameplay contact prefix before the ordinary paused settings actions.
      const manualQualityReceipt=manualQualityCheck?await checkManualQuality({call,shot,profile,mark,sourceGraphics:read(join(root,'src/graphics.ts'),128*1024).toString('utf8'),sourceIndex:index}):null;
      s=await step({handbrake:true},60);checkPhysics(s);
      result={resume_check_only:true,seed_slot:seedSlot,position:initial,scope:`Genuine unchanged Source saved-${scenario?.ownedSeed??'Foot'} startup, constructor/readiness, two views and60 ordinary fixed steps; prior route/menu/save evidence reused, no full lifecycle claim`};
      if(helpCheck){result.controls_help=helpPictures;result.initial_device_recovery=true;}
      if(groundSpacingCheck){result.ground_spacing=await checkGroundSpacing({call,shot,profile});s=await call({op:'status'});}
      if(lookCheck){result.global_look=await checkGlobalLook({call,shot,profile});s=await call({op:'status'});}
      if(roofCheck){result.roof_quality=await checkRoofQuality({call,shot,profile});s=await call({op:'status'});}
      if(canopyCheck){result.canopy_quality=await checkCanopyQuality({call,shot,profile});s=await call({op:'status'});}
      if(manualQualityReceipt){result.manual_quality=manualQualityReceipt;result.manual_probe_station=manualProbeStation;}
      mark('saved-foot-resume-checked',s);await stop();passed=true;
    }else{
    if(!scenario?.ownedSeed&&!scenario?.initialFoot){s=await walkTo(nearestFrontDoor(s),'walk-to-real-hatch');s=await board();}
    if(scenario?.initialFoot){assert(!s.game.driving&&!s.game.boarding.play&&s.game.walker.flight===null);mark('source-foot-scenario-start',{...s,parked_setup:{initial_foot:true,original_prelude:false,seed_unchanged:!newStart,new_game:!!newStart}});}if(helpCheck)helpPictures.push(...await checkControlsHelp({call,step,shot,mark},scenario?.initialFoot?'foot':'car'));result=await (scenario?.observe??observe)({call,step,ownedDriveStep,shot,mark,ready,focusWindow,data,index,district,initialFoot:!!scenario?.initialFoot,parkingTurn,inspectBins,walkTo,turnTo,recordWalkRoute,checkSavedController:()=>productFeatures({controllerOnly:true}),recordRoute:way=>recordWalkRoute(way,'drive'),saved,menuReload,profile,source,facadeProof,neighborObserver:source.western?context=>observeWestern({...context,source,recordWalkRoute}):null});if(helpCheck)result.controls_help=helpPictures;await stop();
    if(scenario?.movingAutoCheck){assert(result?.completed&&result?.branch==='live_unpaused_auto','moving Auto prefix did not complete');passed=true;}else{
    const savedSnapshot=validator.upgrade(JSON.parse(savedRaw));s=await start('hand:1');assert.equal(s.progress.clock,savedSnapshot.clock);assert(s.physics.poses.every(p=>!p.detached));await shot('r1-fresh-third','third');await stop();passed=true;
    }
    }
    }
  }catch(e){error=e;
    if(lastProductStep)try{json(join(out,'product-step-failure-observation.json'),lastProductStep);}catch{/* Preserve the original failure and then obtain full state. */}
    // Compact waits never replace last's complete owner picture. Obtain the
    // actual FULL status even if the existing failure capture cannot publish.
    if((briefWhenWaiting||briefOwnedDrive||briefProductStep)&&active?.confirmed&&!active.exited)try{await call({op:'status'});}catch{/* Preserve the original gameplay failure. */}
    // The existing capture records parking/upgrade owners that ordinary status
    // omits. Preserve the real held picture before shutting down a readiness failure.
    if(active?.confirmed&&!active.exited)try{await call({op:'capture',path:join(out,'failure-current.png')});}catch{/* Preserve the original gameplay failure. */}
  }finally{try{for(const a of runs)clearTimeout(a.timer);if(active&&!active.exited){if(active.confirmed&&!active.commands.signal.aborted)try{await send({op:'shutdown'},active.port,{signal:active.commands.signal});}catch{}await Promise.race([active.done,sleep(3000)]);if(!active.exited){active.child.kill();await Promise.race([active.done,sleep(3000)]);assert(active.exited,'owned child failed bounded cleanup');}}
    try{if(characterInputProof)assert.equal(hash(read(join(profile,'kv-'+Buffer.from('character').toString('hex')+'.json'),1024)),characterInputProof.sha256,'ordinary Character preference changed');if(startupPlan)checkStartupInputs(startupPlan,data);if(seedRaw){assert.equal(hash(read(slotPath(seedProfile,seedSlot),1024*1024)),seedHash);if(seedSlot!=='auto')assert.equal(hash(read(slotPath(profile,seedSlot),1024*1024)),seedHash);}assert.equal(hash(read(binary,512*1024*1024)),binaryHash);for(const [p,b]of Object.entries(inputs))assert.equal(hash(read(join(data,p),16*1024*1024)),b.sha256);for(const [p,h]of Object.entries(sourceHashes))assert.equal(hash(read(join(root,p),evidenceInputLimit(p))),h);if(productRuntime)for(const row of productRuntime.inputs){const now=fileIdentity(row.path);assert.equal(now.bytes,row.bytes);assert.equal(now.sha256,row.sha256);}}catch(e){error??=e;passed=false;}
    if(error?.native_child){const a=runs.find(a=>a.child.pid===error.native_child.pid);if(a){error.native_child.last_fatal=a.last_fatal??error.native_child.last_fatal;error.native_child.exit=a.exit??error.native_child.exit;}}
    for(const [i,a]of runs.entries())writeFileSync(join(out,'native-'+i+'.log'),a.log);json(join(out,'last.json'),{last,trace});json(join(out,'result.json'),{passed:passed&&!error,correctness_only:true,performance_qualified:false,audio_contact_qualified:false,visual_review_required:true,binary,binary_sha256:binaryHash,data,inputs,index_sha256:hash(indexRaw),source_hashes:sourceHashes,save_validator_sha256:validator.sha256,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,new_game:!!newStart,new_at:newStart?.point??null,linked_constructor:linkedConstructor,startup_plan:startupPlan,graphics_input:fixedGraphics,graphics_input_proof:graphicsInputProof,patched_seed_fields:[],source,facades:facadeProof,profile:observerProfile,[observerProfile]:result,walk_directions:walkDirections,preparing_captures:preparingCaptures,weather_capture_pauses:scenario?.weatherCheck??false,fixed_steps:fixed.stats,runs:runs.map(a=>({pid:a.child.pid,args:a.args,last_fatal:a.last_fatal??null,exit:a.exit??null,window_focus_request:a.focus_request??null,cleanup:a.cleanup??{exited:a.exited,exit:a.exit}})),...(error?.district?{district:error.district}:{}),native_error_replies:nativeErrors,failure:error?.native_child??null,error:error?.stack??null});}finally{for(const signal of signals)process.removeListener(signal,interrupt);lease.out();}}
  if(error)throw error;assert(passed);console.log('Passed real Praha '+observerProfile+' correctness: '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test-owned-child'))await selfTestOwnedChild();else if(process.argv.includes('--self-test'))await selfTest();else await main(process.argv.slice(2));}
