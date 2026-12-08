// Real source-compatible Bike/Moto resume -> ordinary E -> source saves.
// CPU --self-test is safe; actual runs belong to root's serialized GPU lease.
import assert from 'node:assert/strict';
import {acceptedRenderSamples} from './rust-first-person-check.mjs';
import {sourceRestoreData} from './rust-ferry-check.mjs';
import {startup as validateStartup,mountStarter,selfTest as starterTest} from './rust-starter-bike-check.mjs';
import {validateBikeR2,validateMotoR2,validateBikePreparation,selfTest as bikeR2SelfTest} from './rust-rapier-bike-check.mjs';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,statSync,writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import proj4 from 'proj4';
import ts from 'typescript';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
const root=resolve(import.meta.dirname,'..');
const hash=b=>createHash('sha256').update(b).digest('hex');
const option=n=>process.argv.slice(2).find(a=>a.startsWith(`--${n}=`))?.slice(n.length+3);
const minimap=process.argv.includes('--minimap');
const motoCheck=process.argv.includes('--rapier-r2-moto-check');
const occupiedCheck=process.argv.includes('--occupied-traffic');
const r2Check=motoCheck||process.argv.includes('--rapier-r2-check')||occupiedCheck;
const validateOwnedR2=motoCheck?validateMotoR2:validateBikeR2;
const starterCheck=process.argv.includes('--starter-check');
const courierColours={pink:'#d70f64',green:'#2fbf71',blue:'#0a9fdc'};
const boxColours={...courierColours,parcel:'#f2a51a'};
const courier=option('courier');
const courierColour=boxColours[courier]??null;
const populated=!process.argv.includes('--no-npc-population');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const path=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const wrap=n=>Math.atan2(Math.sin(n),Math.cos(n));
function read(file,max){assert(statSync(file).isFile()&&statSync(file).size<=max,`bounded input missing/too large: ${file}`);return readFileSync(file);}
function normalized(raw){return raw.toString('utf8').replaceAll('\r\n','\n');}
function writeJson(file,value){const text=JSON.stringify(value,null,2);assert(Buffer.byteLength(text)<=16*1024*1024,'bounded smoke evidence JSON exceeded16MiB');writeFileSync(file,text);}
export function deriveSeed(seed,fixture,box=fixture.box){
  assert.equal(seed.v,2);assert.equal(seed.area,'ujezd');assert.equal(seed.car,null,'supply the genuine on-foot seed');
  assert.equal(seed.clock,43200,'supply the genuine noon seed; no clock patch here');
  assert(['bike','moto'].includes(fixture.kind)&&(fixture.box===null||Object.values(boxColours).includes(fixture.box)),'mount scope requires an actual bare or known Source Courier/Parcel Bike/Moto');
  const car=JSON.parse(fixture.raw);assert.equal(car.type,fixture.kind);assert.equal(car.variant,null);assert.equal(car.box??null,fixture.box);
  assert(box===null||Object.values(boxColours).includes(box));if(box!==null)car.box=box;else delete car.box;
  const result={...structuredClone(seed),car,heading:180};
  const unchanged=s=>{const c=structuredClone(s);delete c.car;delete c.heading;return c;};
  assert.deepEqual(unchanged(result),unchanged(seed),'cycle test seed changed fields besides source car/saved heading');return result;
}
export async function sourceValidator(){
  const raw=read(join(root,'src/save.ts'),512*1024),source=raw.toString(),ast=ts.createSourceFile('save.ts',source,ts.ScriptTarget.Latest,true);
  const vars=['VERSION','num','object','textOrNull','optionalNumber','between','WEATHER_KINDS'],fns=['carData','ticketData','saveData','upgrade'];
  const statements=ast.statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>vars.includes(d.name.getText(ast))).map(d=>'const '+d.getText(ast)+';'):ts.isFunctionDeclaration(s)&&fns.includes(s.name?.text)?[s.getText(ast)]:[]).join('\n');
  const js=ts.transpileModule(statements+'\nexport {upgrade};',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  const {upgrade}=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);return{upgrade,sha256:hash(raw)};
}
export function validateMounted(s,kind){
  const p=s.player_vehicle;
  assert(p?.controlled&&s.game.driving,`true ${kind} control unavailable: ${JSON.stringify(p)}`);
  assert.equal(p.kind,kind,'controlled cycle silently substituted another class');assert.equal(s.game.car.two,kind);
  assert(!s.game.car.class&&!s.game.car.physical_spec,'cycle contains four-wheel fallback state');
  assert(p.id&&Number.isInteger(p.id.slot)&&p.id.generation>0&&Number.isSafeInteger(p.key)&&p.key>2,'actual controlled City lease missing');
  assert(p.appearance_ready,'actual SELF appearance not ready');assert(p.rider&&p.rider.seed===null,'SELF consumed/inherited an NPC rider seed');
  assert(p.animation?.kind===kind&&Number.isFinite(p.animation.time)&&Number.isFinite(p.animation.foot_down)&&p.animation.foot_down>=0&&p.animation.foot_down<=1,'actual source Ride clock missing');
  if(s.police?.body_presence?.original===false){
    const stock=s.startup_stock;
    assert(stock?.committed&&stock.context==='owned'&&stock.epoch===s.pause_menu.scene_epoch
      &&['source_owned_overlap','source_world_samples_blocked'].includes(stock.omitted),'missing authenticated Source Original omission');
    assert.equal(s.police.body_presence.current,true);assert.equal(p.parked,null);assert.equal(s.hatch_pose,null,'omitted Original published a pose');
  }else assert(p.parked?.car.class==='hatch'&&!p.parked.car.two,'original parked hatch was replaced by the controlled cycle');
  for(const a of [...(s.traffic?.poses??[]),...(s.traffic?.cycle_poses??[]),...(s.motion?.poses??[]),...(s.motion?.cycle_poses??[])])assert.notEqual(key(a.id),key(p.id),'controlled City lease also published as NPC/loose actor');
  return p;
}
export function selfTest(fixture){
  bikeR2SelfTest();starterTest();
  const seed={v:2,area:'ujezd',car:null,clock:43200,heading:0,lat:50.079845779217706,lon:14.407037721644969,future:{preserved:true}};
  const before=JSON.stringify(seed);
  for(const kind of ['bike','moto'])for(const box of [null,...Object.values(boxColours)]){const c=fixture.cases.find(c=>c.kind===kind&&c.box===null);const d=deriveSeed(seed,c,box);assert.equal(d.car.type,kind);assert.equal(d.car.box??null,box);assert.equal(d.heading,180);assert.deepEqual(d.future,seed.future);}
  assert.equal(JSON.stringify(seed),before);assert.throws(()=>deriveSeed({...seed,clock:0},fixture.cases[0]));
  const s={game:{driving:true,car:{two:'bike'}},player_vehicle:{controlled:true,kind:'bike',id:{slot:2,generation:1},key:4294967301,appearance_ready:true,rider:{seed:null},animation:{kind:'bike',time:.25,foot_down:1},parked:{car:{class:'hatch'}}}};
  validateMounted(s,'bike');assert.throws(()=>validateMounted({...s,player_vehicle:{...s.player_vehicle,rider:{seed:104729}}},'bike'));
  const omitted={...s,police:{body_presence:{original:false,current:true}},pause_menu:{scene_epoch:3},hatch_pose:null,
    startup_stock:{context:'owned',committed:true,epoch:3,omitted:'source_owned_overlap'},player_vehicle:{...s.player_vehicle,parked:null}};
  validateMounted(omitted,'bike');assert.throws(()=>validateMounted({...omitted,startup_stock:null},'bike'));
  assert.throws(()=>validateMounted({...s,motion:{cycle_poses:[{id:s.player_vehicle.id}]}},'bike'));
}
async function main(){
  assert(option('seed-profile'),'--seed-profile=DIR is required');
  assert(process.argv.slice(2).every(a=>a==='--minimap'||a==='--rapier-r2-check'||a==='--rapier-r2-moto-check'||a==='--starter-check'||a==='--occupied-traffic'||a==='--no-npc-population'||/^--(?:seed-profile|seed-slot|binary|near-traffic-cache|data|courier)=/.test(a)),'unsupported argument; fixed fast correctness only');
  assert(!occupiedCheck||populated&&!starterCheck&&!courier,'occupied Traffic uses real existing NPC boxes and Source Foot seed');
  assert(!motoCheck||!starterCheck&&!process.argv.includes('--rapier-r2-check'),'Moto check selects its genuine owned profile alone');
  assert(courier===undefined||courierColour&&r2Check&&!starterCheck,'--courier=pink|green|blue|parcel requires the existing owned R2 Bike/Moto profile');
  assert(populated||starterCheck,'--no-npc-population belongs to the genuine starter check');
  assert(!r2Check||option('near-traffic-cache'),'actual R2 legacy consumers require --near-traffic-cache=FILE');
  const near=option('near-traffic-cache')?resolve(root,option('near-traffic-cache')):null;const nearHash=near?hash(read(near,32*1024*1024)):null;
  const seedProfile=resolve(root,option('seed-profile')),seedSlot=option('seed-slot')??'hand:1';
  assert(/^hand:\d+$/.test(seedSlot));const seedRaw=read(path(seedProfile,seedSlot),1024*1024),seed=JSON.parse(seedRaw),seedHash=hash(seedRaw);
  const fixtureRaw=read(join(root,'rust/tests/fixtures/cycle-save.json'),256*1024),fixture=JSON.parse(fixtureRaw);selfTest(fixture);
  const sources={};for(const n of ['main','car']){const raw=read(join(root,`src/${n}.ts`),2*1024*1024),lf=normalized(raw),variants=[hash(raw),hash(lf),hash(lf.replaceAll('\n','\r\n'))];assert(variants.includes(fixture.hashes[n]),`actual ${n}.ts differs from captured cycle-save source (LF/CRLF only)`);sources[n]={raw_sha256:hash(raw),lf_sha256:hash(lf),fixture_sha256:fixture.hashes[n]};}
  const dataDir=resolve(root,option('data')??'public/data/ujezd_now');
  const indexRaw=read(join(dataDir,'index.json'),4*1024*1024),index=JSON.parse(indexRaw),[w,s,e,n]=index.bbox_wgs84;
  assert.equal(seed.area,index.area,'genuine seed belongs to another selected area');
  if(starterCheck)assert.equal(seed.car,null,'starter observer requires the genuine Foot seed');
  else assert.equal(index.area,'ujezd','derived old cycle fixture is qualified only on Ujezd');
  const projection=`+proj=tmerc +lat_0=${(s+n)/2} +lon_0=${(w+e)/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`;
  const local=data=>proj4('EPSG:4326',projection,[data.lon,data.lat]);const start=local(seed);
  if(!starterCheck)assert(Math.hypot(start[0]-2.7,start[1]+184)<.003,'unsupported seed geography: supply actual known-safe noon Újezd hand:1 at[2.7,-184]');
  else assert(start.every(Number.isFinite)&&seed.lon>w&&seed.lon<e&&seed.lat>s&&seed.lat<n,'actual Foot seed is outside selected geographic map');
  const validator=await sourceValidator();sources.save={raw_sha256:validator.sha256};
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024));
  const out=join(root,'docs/evidence/rust-cycle-mount-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});
  const trace=[],captures=[],runs=[],cases=[];let active,last,error,passed=false,deadline,hardTimer,aborted=false;
  const signals=['SIGINT','SIGTERM','SIGHUP'],beforeSignals=new Map(signals.map(s=>[s,process.listeners(s)]));
  const slot=await checkIn('bench','Exclusive native source Bike/Moto mount/save/reload correctness (no timing)');
  // game-lock's default signal exit has no child to retire; this owner does.
  // Replace only the handlers it just installed, never unrelated listeners.
  for(const signal of signals)for(const listener of process.listeners(signal))if(!beforeSignals.get(signal).includes(listener))process.removeListener(signal,listener);
  const interrupt=()=>{aborted=true;if(active&&!active.exited)active.child.kill();if(!deadline){writeJson(join(out,'result.json'),{passed:false,correctness_only:true,error:'Interrupted while waiting for exclusive device ownership; no child launched'});slot.out();process.exit(130);}};
  for(const signal of signals)process.on(signal,interrupt);
  function bounded(){assert(!aborted,'owned mount/save smoke interrupted');assert(Date.now()<deadline,'whole mount/save smoke deadline');assert(!active?.overflow,'owned native log exceeded4MiB');}
  async function call(command){bounded();assert(active?.confirmed&&!active.exited,'only confirmed owned child may receive commands');const result=await send(command,active.port);last=result;return result;}
  function valid(s){bounded();assert.equal(s.handling,'physical');assert(s.player_vehicle,'unsupported build: player_vehicle status unavailable');assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'active support unavailable');assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.presentation_error,null);assert(s.cycles?.ready&&!s.cycles.error,`cycle resources/admission unavailable: ${JSON.stringify(s.cycles)}`);assert(s.detailed_avatar.gpu_ready&&s.shared_lighting.hdr_samples===4);assert(!s.tile_errors?.length);if(s.player_vehicle.controlled){validateMounted(s,active.kind);if(courierColour){assert.equal(s.game.car.courier,courierColour);assert.equal(s.cycles.carried_bag.carried,courierColour);}}if(r2Check)validateOwnedR2(s);return s;}
  function mark(label,s=last){assert(trace.length<64);trace.push({label,run:active.number,kind:active.kind,frames:s.frames,game:s.game,clock:s.progress.clock,player_vehicle:s.player_vehicle,cycle_take:s.cycle_take,physics:r2Check?s.physics:undefined,startup_stock:r2Check||starterCheck?s.startup_stock:undefined,cycles:s.cycles,graphics:s.graphics,save:s.save});}
  async function ready(label){const until=Date.now()+90000;while(Date.now()<until){assert(!active.exited,active.log);const s=await call({op:'status'});assert(!s.cycles?.error,JSON.stringify(s.cycles));if(r2Check)assert(!s.physics?.error&&!s.physics?.scene?.fault,JSON.stringify(s.physics));if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&(!s.streaming.pending_jobs&&s.streaming.required_missing===0&&(!r2Check||s.physics?.ready&&!s.physics.error))&&!s.save.busy){valid(s);if(active.expectedMounted)validateMounted(s,active.kind);else validateStartup(s,{populated});mark(label,s);return s;}await sleep(30);}throw Error(`owned native readiness/admission timeout: ${label}`);}
  const fixed=fixedStepper({call:async c=>{const s=await call(c);if(r2Check&&s.batch?.completed===0)validateBikePreparation(s);return s;},validate:valid,fast:true}),step=fixed.step;
  async function startChild(kind,profile,load,label){
    bounded();assert(!active);assert.equal(hash(read(binary,512*1024*1024)),binaryHash,'binary changed');
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=['--stream',...(r2Check?['--rapier-r1','--rapier-r2']:[]),...(near?['--near-traffic-cache',near]:[]),...(populated?['--cycles','--traffic','--crowd']:[]),...(occupiedCheck?['--police']:[]),'--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--data',dataDir,'--assets',join(root,'public'),'--save-dir',profile,...(load?['--resume',load]:['--at='+start.join(',')]),'--test-port',String(port),'--width','960','--height','640'];
    bounded();const child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
    const a=active={child,args,port,kind,profile,expectedMounted:!(starterCheck||occupiedCheck)||Boolean(load&&load!=='hand:1'),number:runs.length,confirmed:false,exited:false,log:''};runs.push(a);
    a.done=new Promise(r=>{child.on('error',e=>{a.exited=true;r({error:String(e)});});child.on('exit',(code,signal)=>{a.exited=true;r({code,signal});});});
    const append=b=>{if(a.log.length+b.length>4*1024*1024){a.overflow=true;child.kill();}else a.log+=b;};child.stdout.on('data',append);child.stderr.on('data',append);hardTimer=setTimeout(()=>child.kill(),300000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(a.log.replace(/\x1b\[[0-9;]*m/g,'').split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned child did not confirm dynamic API port');
    return ready(label);
  }
  async function retire(){const a=active;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'final source save/owned-child exit timeout');const result=await a.done;assert.equal(result.code,0,a.log);assert(!/panicked|uncaptured GPU error/i.test(a.log),a.log);clearTimeout(hardTimer);active=null;}
  async function shot(label,view,{mounted=true,aim}={}){
    await call({op:'view',view});await call({op:'orbit',yaw:aim?.yaw??0,pitch:aim?.pitch??0});await step({},30);
    const status=await call({op:'capture',path:join(out,`${active.kind}-${label}.png`)});valid(status);
    const metadata=JSON.parse(read(join(out,`${active.kind}-${label}.json`),4*1024*1024));
    assert.deepEqual(metadata.game,status.game,'capture/status actor pose mismatch');
    assert.deepEqual(metadata.player_vehicle,status.player_vehicle,'capture/status vehicle owner mismatch');
    const s={...status,...metadata};if(r2Check){validateOwnedR2(s,{requireLoose:!mounted});if((motoCheck?s.physics.r2?.owned_moto:s.physics.r2?.owned_bike)?.readback){assert(s.cycles.render.wheel_parts>=2&&s.capture_draw.cycle_wheel_draws>=2,'actual two-wheel draw packet absent');assert.equal(s.capture_draw.cycle_wheel_instances,s.cycles.render.wheel_parts,'actual aggregate physical cycle parts omitted/duplicated');}}const v=s.cycles.view,r=s.cycles.render,d=s.capture_draw;assert.equal(s.capture_samples,acceptedRenderSamples(s));assert(d.city_cycle_draws>0);assert.equal(d.city_cycle_instances,r.frames);assert.equal(d.cycle_crank_instances,r.crank_parts);
    if(minimap){const m=s.minimap;assert(m?.requested&&m.state.ready&&m.render?.visible&&!m.error,'actual loaded-street minimap unavailable');assert(m.state.roads>0&&m.state.segments===m.render.segments);assert.equal(d.minimap_draws,1,'retained map omitted or duplicated');const actor=s.game.driving?s.game.car:s.game.walker;assert(Math.abs(wrap(m.frame.heading-actor.h))<.003,'map arrow does not follow actual active actor');}
    if(mounted){validateMounted(s,active.kind);assert.equal(r.frames,v.frames+1,'SELF body omitted/duplicated in shared bank');assert.equal(s.cycles.simple_people.visible,v.simple_riders+Number(view==='overhead'),'SELF fallback omitted/duplicated');const actualBox=occupiedCheck?s.game.car.courier??null:courierColour;const i=(actualBox==='#f2a51a'?16+(active.kind==='moto'?2:0):(active.kind==='moto'?8:0)+(actualBox?Object.values(courierColours).indexOf(actualBox)+1:0)*2)+Number(view!=='overhead');assert(r.key_counts[i]>0,'actual source SELF body/detail key missing');if(active.kind==='bike'&&view!=='overhead')assert(r.crank_parts>=4,'actual controlled Bike cranks missing');}
    else {assert(!s.game.driving&&!s.player_vehicle.controlled&&view==='eye','pedestrian Eye inspection remained mounted chase');const h=s.camera.eye[1]-s.game.walker_support.gz;assert(h>=1.45&&h<=1.95,'inspection is not at actual pedestrian eye height');}
    assert(read(join(out,`${active.kind}-${label}.png`),8*1024*1024).length>1000);captures.push({label,kind:active.kind,run:active.number,view,eye_policy:mounted&&view==='eye'?'ordinary driving chase':'actual requested view',player_vehicle:s.player_vehicle,draw:d});mark(label,s);return s;
  }
  let walkFiles=0;
  function recordWalkRoute(route){const raw=JSON.stringify(route);assert(Buffer.byteLength(raw)<=2*1024*1024);const index=walkFiles++;assert(index<64);const file=index<8?join(out,'starter-walk-'+index+'.json'):null;if(file)writeFileSync(file,raw);return{bytes:Buffer.byteLength(raw),sha256:hash(raw),file,stored:Boolean(file)};}
  async function saveFoot(){const before=(await call({op:'status'})).save.completed;await call({op:'save'});const until=Date.now()+15000;let s;do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>before)break;await sleep(30);}while(Date.now()<until);assert(s.save.completed>before&&!s.save.busy);const raw=read(path(active.profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data&&data.car===null,'fresh Foot Source save differs');mark('source-fresh-foot-saved',s);return{slot:s.save.last_slot,raw,data,sha256:hash(raw)};}
  async function mountOccupied(kind){
    let s=await call({op:'status'}),target=null,stalled=0,last=[s.game.walker.x,s.game.walker.y];
    for(let n=0;n<2400;n+=5){
      const w=s.game.walker,rows=s.traffic?.cycle_poses??[];
      if(!target)target=rows.filter(p=>p.kind===kind&&p.rider&&Math.hypot(p.vx,p.vy)<1.5&&Math.hypot(p.x-w.x,p.y-w.y)<45).sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y))[0]?.id;
      const p=rows.find(p=>key(p.id)===key(target));if(!p){target=null;s=await step({},5);continue;}
      const goal=[p.x-Math.sin(p.h)*.9,p.y+Math.cos(p.h)*.9],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
      if(d<.4){
        s=await call({op:'interact'});
        if(s.cycle_take?.pending){
          assert.equal(key(s.cycle_take.pending.car),key(target),'E replaced nearer actual selection');
          const before=structuredClone(s.cycle_take);s=await call({op:'interact'});assert(!s.cycle_take.pending&&!s.game.driving);assert.equal(s.cycle_take.cancels,before.cancels+1);assert(s.traffic.cycle_poses.some(p=>key(p.id)===key(target)&&p.rider),'cancel detached the real NPC');
          s=await call({op:'interact'});assert(s.cycle_take.pending,'same actual cycle E retry did not retain driver');
          for(let hold=0;hold<900&&!s.game.driving;hold++)s=await step({},1);
          assert(s.game.driving&&key(s.player_vehicle.id)===key(target));assert.equal(s.cycle_take.takes,1);assert(s.cycle_take.last_person,'actual driver absent');assert.equal(Boolean(s.cycle_take.last_bag),Boolean(p.courier),'actual NPC box publication mismatch');
          mark('real-occupied-cycle-driver-box-published',s);return{id:target,driver:s.cycle_take.last_person,bag:s.cycle_take.last_bag,cancel:true};
        }
      }
      const yaw=wrap(Math.atan2(goal[1]-w.y,goal[0]-w.x)-w.h);await call({op:'orbit',yaw,pitch:0});s=await step({throttle:d<1?.3:.8},5);
      const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005?stalled+5:0;last=[s.game.walker.x,s.game.walker.y];assert(stalled<180,'actual occupied cycle approach obstructed '+JSON.stringify({target,walker:s.game.walker,actor:p}));
    }
    assert.fail('no genuine reachable occupied '+kind+' on the bounded ordinary route');
  }
  async function stopBody(){let s=await step({handbrake:true},30);for(let n=0;n<300&&speed(s)>.04;n+=6)s=await step({handbrake:true},6);assert(speed(s)<.05,'actual cycle failed to stop under ordinary braking');return s;}
  async function saveF5(){const previous=(await call({op:'status'})).save.completed;await call({op:'save'});const until=Date.now()+15000;let s;do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>previous)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>previous,'source F5/manual save failed');assert(/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!=='hand:1');const raw=read(path(active.profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data,'actual source save.ts rejected native cycle capture');assert.equal(data.car.type,active.kind);assert.equal(data.car.paint,s.player_vehicle.paint);assert.equal(data.car.damage,s.game.car.damage);assert.equal(data.car.variant,null);assert.equal(data.car.broken,0);assert.deepEqual(data.car.blows,[]);assert.equal(data.car.box??null,occupiedCheck?s.game.car.courier??null:courierColour);assert(Math.hypot(...local(data).map((v,i)=>v-[s.game.car.x,s.game.car.y][i]))<.003,'source saved geography differs from actual controlled cycle');assert(Math.abs(wrap((90-data.heading)*Math.PI/180-s.game.car.h))<1e-8);mark('source-f5-saved',s);return{slot:s.save.last_slot,raw,data,sha256:hash(raw)};}
  async function menuLoad(saved){let s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused&&s.pause_menu.state.open);for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');assert(s.saved_games.state.entries<=64);for(let i=0;i<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;i++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);const epoch=s.pause_menu.scene_epoch;s=await call({op:'saved_games',action:'activate'});assert(s.saved_games.state.confirming&&!s.restoring&&s.game.paused);assert.equal(s.pause_menu.scene_epoch,epoch);await call({op:'saved_games',action:'activate'});s=await ready('source-menu-reloaded');assert.equal(s.pause_menu.state.notice,'Loaded');assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(s.progress.clock,saved.data.clock);sourceRestoreData(JSON.parse(read(path(active.profile,'auto'),1024*1024)),saved.data);return s;}
  try{
    await slot.take();deadline=Date.now()+900000;
    for(const kind of (motoCheck?['moto']:r2Check||starterCheck?['bike']:['bike','moto'])){
      const source=fixture.cases.find(c=>c.kind===kind&&c.box===null),derived=starterCheck||occupiedCheck?structuredClone(seed):deriveSeed(seed,source,courierColour);assert(validator.upgrade(derived));
      const profile=join(out,kind,'profile');mkdirSync(profile,{recursive:true});const raw=JSON.stringify(derived);writeFileSync(path(profile,'hand:1'),raw,{flag:'wx'});
      const receipt={kind,courier:courierColour,profile,derived_sha256:hash(raw),source_car_raw_sha256:starterCheck||occupiedCheck?null:hash(source.raw),patched_fields:starterCheck||occupiedCheck?[]:['car','heading'],heading:starterCheck||occupiedCheck?seed.heading:180,geography:local(derived),recorded_cycle_drive:false};cases.push(receipt);
      let s=await startChild(kind,profile,starterCheck?null:'hand:1',starterCheck?'source-fresh-foot-stock':'source-cycle-admitted');
      if(occupiedCheck){receipt.occupied=await mountOccupied(kind);active.expectedMounted=true;s=await call({op:'status'});}
      else if(starterCheck){
        assert.equal(s.game.elapsed,0,'fresh cold stock advanced Game');validateStartup(s,{context:'fresh_foot',populated});
        await shot('fresh-starter-eye','eye',{mounted:false});
        const savedFoot=await saveFoot();await menuLoad(savedFoot);s=await call({op:'status'});validateStartup(s,{context:'saved_foot',populated});
        receipt.starter=await mountStarter({call,step,mark,recordWalkRoute},{populated});active.expectedMounted=true;s=await call({op:'status'});
      }else{assert.equal(s.progress.clock,derived.clock);assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])<.003);assert(Math.abs(wrap(s.game.car.h+Math.PI/2))<1e-8);assert.equal(s.player_vehicle.paint,derived.car.paint);}
      const id=key(s.player_vehicle.id),rider=structuredClone(s.player_vehicle.rider);
      s=await stopBody();await shot('mounted-third','third');await shot('mounted-eye-chase','eye');await shot('mounted-top','overhead');await call({op:'view',view:'third'});
      const initialHeading=s.game.car.h;
      const before=[s.game.car.x,s.game.car.y],time=s.player_vehicle.animation.time;for(let n=0;n<600&&Math.hypot(s.game.car.x-before[0],s.game.car.y-before[1])<3.5;n+=4)s=await step({throttle:kind==='moto'?0.15:0.4},4);assert(speed(s)>.2&&Math.hypot(s.game.car.x-before[0],s.game.car.y-before[1])>=3.5,'actual source TwoWheel throttle produced no travel');if(!occupiedCheck)assert(s.game.car.y<before[1]-2.5,'cycle did not follow safe southbound heading');else assert((s.game.car.x-before[0])*Math.cos(initialHeading)+(s.game.car.y-before[1])*Math.sin(initialHeading)>2.,'same actual NPC cycle did not drive along its real heading');const h=s.game.car.h;s=await step({throttle:.15,steer:.3},12);assert(Math.abs(wrap(s.game.car.h-h))>1e-5,'actual source TwoWheel steering produced no yaw');s=await stopBody();assert(Math.hypot(s.game.car.x-before[0],s.game.car.y-before[1])<8,'bounded short motion left the first safe corridor');assert(s.player_vehicle.animation.time>=time);const coast=s.player_vehicle.animation.time;s=await step({},30);if(kind==='bike')assert.equal(s.player_vehicle.animation.time,coast,'source coasting Bike shoes/cranks advanced without pedaling');else assert(s.player_vehicle.animation.time>coast,'Moto source idle clock did not advance');mark('travel-steer-brake',s);
      const parked=structuredClone(s.player_vehicle.parked);s=await call({op:'interact'});valid(s);assert(!s.game.driving&&!s.game.boarding.play&&!s.player_vehicle.controlled,'ordinary cycle E did not immediately dismount');s=await step({},1);const loose=()=>last.motion?.cycle_poses?.find(p=>key(p.id)===id);assert(loose(),'E lost the same leased cycle');assert.equal(loose().courier??null,null,'Source leaveSeat must clear the actual cycle box');if(courierColour)assert.equal(s.cycles.carried_bag.carried,courierColour,'Source leaveSeat lost the carried Courier bag');assert.equal(s.player_vehicle.key,s.pause_menu.scene_epoch*2**32+2);if(!r2Check)assert(Math.hypot(s.game.car.x-parked.car.x,s.game.car.y-parked.car.y)<.01,'E replaced original parked hatch');else assert.equal(s.game.car.class,'hatch');
      await call({op:'view',view:'eye'});s=await step({},12);const p=loose(),dx=p.x-s.game.walker.x,dy=p.y-s.game.walker.y;assert(Math.hypot(dx,dy)<=1.8,'actual source dismount left cycle outside ordinary remount radius');await shot('pedestrian-eye-parked-cycle','eye',{mounted:false,aim:{yaw:wrap(Math.atan2(dy,dx)-s.game.walker.h),pitch:Math.max(-1.1,Math.min(.1,Math.atan2(p.height+.85-s.camera.eye[1],Math.max(.1,Math.hypot(dx,dy)))))}});
      s=await call({op:'interact'});if(occupiedCheck){for(let pick=0;pick<2&&!s.game.driving;pick++)s=await call({op:'interact'});}valid(s);validateMounted(s,kind);assert(!s.game.boarding.play,'cycle remount invented hatch door animation');assert.equal(key(s.player_vehicle.id),id,'ordinary E remount minted/replaced the same City lease');assert.deepEqual(s.player_vehicle.rider,rider,'mount rerolled SELF Look/seed');await shot('remounted-third','third');
      s=await call({op:'pause_menu',action:'toggle'});const frozen={clock:s.progress.clock,car:s.game.car,animation:s.player_vehicle.animation};s=await step({throttle:1},180);assert.deepEqual({clock:s.progress.clock,car:s.game.car,animation:s.player_vehicle.animation},frozen,'pause advanced source rider/body/clock');await call({op:'pause_menu',action:'close'});mark('pause-retained-source-body',s);
      const saved=await saveF5();receipt.saved={slot:saved.slot,sha256:saved.sha256,car:saved.data.car};await menuLoad(saved);await shot('menu-reloaded-third','third');
      s=await call({op:'status'});const generation=s.graphics.generation,kept={id:s.player_vehicle.id,rider:s.player_vehicle.rider,animation:s.player_vehicle.animation,car:s.game.car,clock:s.progress.clock,parked:s.player_vehicle.parked,carried:s.cycles.carried_bag};await call({op:'gpu_destroy'});s=await ready('actual-gpu-recreated');assert(s.graphics.generation>generation);assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');assert.deepEqual({id:s.player_vehicle.id,rider:s.player_vehicle.rider,animation:s.player_vehicle.animation,car:s.game.car,clock:s.progress.clock,parked:s.player_vehicle.parked,carried:s.cycles.carried_bag},kept,'GPU recreation changed actual retained gameplay/ownership');await shot('recreated-top','overhead');await retire();
      s=await startChild(kind,profile,saved.slot,'fresh-process-source-reloaded');assert.equal(s.progress.clock,saved.data.clock);assert.equal(s.player_vehicle.paint,saved.data.car.paint);assert(Math.hypot(...local(saved.data).map((v,i)=>v-[s.game.car.x,s.game.car.y][i]))<.003);await shot('fresh-process-third','third');await retire();assert.equal(hash(read(path(profile,'hand:1'),1024*1024)),receipt.derived_sha256,'manual source seed overwritten');assert.equal(hash(read(path(profile,saved.slot),1024*1024)),saved.sha256,'manual F5 source document overwritten');
    }
    passed=true;
  }catch(e){error=e;}
  finally{
    try{
      clearTimeout(hardTimer);if(active&&!active.exited){if(active.confirmed)try{await send({op:'shutdown'},active.port);}catch{}await Promise.race([active.done,sleep(3000)]);if(!active.exited){active.child.kill();await Promise.race([active.done,sleep(3000)]);}}
      if(near)assert.equal(hash(read(near,32*1024*1024)),nearHash,'actual near cache changed');
      if(hash(read(path(seedProfile,seedSlot),1024*1024))!==seedHash){error??=Error('original supplied seed profile changed');passed=false;}
      passed=passed&&!error&&!aborted&&runs.every(a=>a.exited);for(const a of runs)writeFileSync(join(out,`native-${a.number}-${a.kind}.log`),a.log);writeJson(join(out,'last.json'),{last,trace});
      writeJson(join(out,'result.json'),{passed,rapier_r2_checked:r2Check,rapier_r2_kind:r2Check?(motoCheck?'moto':'bike'):null,starter_checked:starterCheck,occupied_traffic_checked:occupiedCheck,courier:courierColour,npc_population_requested:populated,near_cache:near,near_sha256:nearHash,r2_scope:r2Check?'actual owned '+(motoCheck?'Moto':'Bike')+' + geographic Original in one Scene; two real rays/render wheels; ordinary exit/remount/short drive/pause/F5/menu/fresh/GPU; NPC encounters and fall visuals require their own genuine receipts':undefined,minimap_checked:minimap,correctness_only:true,performance_qualified:false,audio_output_checked:false,fast_correctness:true,scope:occupiedCheck?'Real occupied Traffic Bike/Moto normal E/cancel, authentic rider and actual box publication, same-lease drive/return/remount and Source menu/fresh/GPU; actual falls require collision receipt':courierColour?'Source Courier/Parcel owned cycle; actual same-ID E exit clears box and retains carried bag, remount reattaches colour; existing real body, SELF, short ride, F5/menu/fresh/GPU; NPC rider eviction remains separately required':starterCheck?'genuine fresh Foot/Source starter, Foot F5/menu, actual Core walking way and ordinary E same-ID Bike mount, short ride/steer/brake/exit/remount, pause/F5/menu/fresh/GPU; no NPC population rewrite or performance claim':'source-compatible Bike/Moto seed; actual E same-lease dismount/remount, source SELF, short TwoWheel travel/steer/brake, F5/menu/fresh reload and GPU recreation; no natural-spawn/bag/courier or mounted-cabin claim',binary,binary_sha256:binaryHash,fixture_sha256:hash(fixtureRaw),sources,data:dataDir,projection,index_sha256:hash(indexRaw),harness_sha256:hash(read(new URL(import.meta.url),128*1024)),r2_helper_sha256:r2Check?hash(read(new URL('./rust-rapier-bike-check.mjs',import.meta.url),64*1024)):undefined,r2_geometry_manifest_sha256:r2Check?hash(read(join(root,'rust/assets/cycle-wheels-v3.json'),64*1024)):undefined,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,cases,fixed_steps:fixed.stats,captures,trace,runs:runs.map(a=>({number:a.number,kind:a.kind,args:a.args,pid:a.child.pid,cleanup_observed:a.exited})),interrupted:aborted,error:error?.stack??null});
    }finally{for(const signal of signals)process.removeListener(signal,interrupt);slot.out();}
  }
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`Passed source Bike/Moto native mount/save/reload smoke: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
  if(process.argv.includes('--self-test')){const fixture=JSON.parse(read(resolve(root,option('fixture')??'rust/tests/fixtures/cycle-save.json'),256*1024));selfTest(fixture);console.log('Cycle mount source-seed/status CPU self-test passed (no game/device).');}
  else await main();
}
