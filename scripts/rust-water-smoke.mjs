import {acceptedRenderSamples} from './rust-first-person-check.mjs';
// Ordinary genuine river/pool pictures, or --weir-check short authored weir approach; reflections remain partial
// (the river model mirror lacks the Charles Bridge statues natively). From the Vltava bridge deck, each
// street river picture must meet that bridge's slab chunks (Source surface.ts l.slab, World BridgeSlab
// role), drawn or culled by the river camera; drawn counts are in the receipt for visual review.
import assert from'node:assert/strict';
import{spawn}from'node:child_process';
import{readFileSync,writeFileSync,mkdirSync,existsSync,statSync}from'node:fs';
import{createHash}from'node:crypto';
import{createServer}from'node:net';
import{join,resolve}from'node:path';
import{pathToFileURL}from'node:url';
import{command as send}from'./rust-control.mjs';
import{checkIn}from'./game-lock.mjs';
import{fixedStepper}from'./rust-fixed-steps.mjs';
import{seedNoonSave,assertNoonResume}from'./rust-smoke-noon.mjs';
import{sourceValidator}from'./rust-cycle-mount-smoke.mjs';
import{confirmsPort}from'./rust-portable-smoke.mjs';
import{walkSourceRoute}from'./rust-courier-walk.mjs';
import{selectWeather,waitWeather}from'./rust-weather-check.mjs';
import{riverPicture,RIVER_SINK_BYTES}from'./rust-post-check.mjs';
import{pointer}from'./rust-ui-pointer-check.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
function read(path,max=16*1024*1024){const s=statSync(path);assert(s.isFile()&&s.size<=max,'bounded observer input');return readFileSync(path);}
function json(path,data){const raw=JSON.stringify(data,null,2);assert(Buffer.byteLength(raw)<=16*1024*1024);writeFileSync(path,raw);}
function inside(p,ring){let result=false;for(let i=0,j=ring.length-1;i<ring.length;j=i++){const a=ring[i],b=ring[j];if((a[1]>p[1])!==(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0])result=!result;}return result;}
function nearest(ways,target){let best;for(const e of ways)if(!e.bridge&&!e.tunnel&&!e.level)for(let i=1;i<e.pts.length;i++){const a=e.pts[i-1],b=e.pts[i],dx=b[0]-a[0],dy=b[1]-a[1],den=dx*dx+dy*dy;if(!den)continue;const t=Math.max(0,Math.min(1,((target[0]-a[0])*dx+(target[1]-a[1])*dy)/den)),p=[a[0]+t*dx,a[1]+t*dy],distance=Math.hypot(p[0]-target[0],p[1]-target[1]);if(!best||distance<best.distance)best={id:e.id,point:p,distance};}return best;}
export function audit(){const files=['public/data/ujezd_now/index.json','public/data/ujezd_now/tiles/2_1.json','public/data/ujezd_now/tiles/2_2.json','src/ground.ts','src/surface.ts','src/webgpu/water.ts','src/riverReflection.ts','src/riverBankStations.json','public/vltava-banks.webp'],raw=files.map(p=>read(join(root,p))),home=JSON.parse(raw[1]),neighbor=JSON.parse(raw[2]);assert.equal(JSON.parse(raw[0]).area,'ujezd');assert.equal(JSON.parse(raw[7]).length,38);assert.equal(hash(raw[8]),'ddf3027f7b63b3b151510f25f4e591ff6f5b69ef73afb26fc1b50f6d1bdeeeef');assert(!(home.weirs?.length||neighbor.weirs?.length));
 const pool=[-76.91,-286.225],onWater=(d,p)=>(d.areas.water??[]).some(rs=>rs.reduce((b,r)=>b!==inside(p,r),false));assert(onWater(home,pool));const foot=nearest(home.walk,pool);assert.equal(foot.id,'1295555725>1295555742>0');assert(foot.distance>9&&foot.distance<12);
 const bridge=neighbor.walk.find(e=>e.id==='2570781804>2570781805>0');assert(bridge?.bridge&&bridge.level===1);const wanted=[94,-19];let best;for(let i=1;i<bridge.pts.length;i++){const a=bridge.pts[i-1],b=bridge.pts[i],dx=b[0]-a[0],dy=b[1]-a[1],t=Math.max(0,Math.min(1,((wanted[0]-a[0])*dx+(wanted[1]-a[1])*dy)/(dx*dx+dy*dy))),p=[a[0]+dx*t,a[1]+dy*t],d=Math.hypot(p[0]-wanted[0],p[1]-wanted[1]);if(!best||d<best.distance)best={point:p,distance:d};}assert(best.distance<1);const river=[110,15];assert(onWater(neighbor,river));
 return{files:Object.fromEntries(files.map((p,i)=>[p,{bytes:raw[i].length,sha256:hash(raw[i])}])),start:[2.7,-184],targets:[{label:'quiet-pool',tile:[2,1],kind:'quiet',goal:foot.point,goal_level:0,walk_edge:foot.id,target:pool},{label:'vltava',tile:[2,2],kind:'open',goal:best.point,goal_level:1,walk_edge:bridge.id,target:river}],scope:'actual non-weir open/quiet water and shores; paired Source Base, no scene/model/lamp reflections or water gameplay claim'};
}
export function weirAudit(){const base=audit(),file='public/data/ujezd_now/tiles/4_0.json',raw=read(join(root,file)),d=JSON.parse(raw),target=[504,-438.26],foot=nearest(d.walk,target);assert.equal(foot.id,'1467701353>1467701357>0');assert(d.weirs.length===2&&d.areas.water.some(rs=>rs.reduce((b,r)=>b!==inside(target,r),false)));assert(foot.distance>8&&foot.distance<11);const edge=d.walk.find(e=>e.id===foot.id),start=edge.pts[0].slice();assert.deepEqual(start,[513.42,-443.85]);return{...base,files:{...base.files,[file]:{bytes:raw.length,sha256:hash(raw)}},start,start_tile:[4,0],approach:[start,foot.point],targets:[{label:'authored-weir',tile:[4,0],kind:'weir',goal:foot.point,goal_level:0,walk_edge:foot.id,target}],scope:'short actual Source weir footway approach and paired Base; no full route, physics, or mirror qualification'};}
export function shadowResourceProfile(tier,ts){
 assert(['lowest','low','medium','high','ultra'].includes(tier));
 assert(Buffer.byteLength(ts)<=128*1024,'actual graphics source bound');
 const row=t=>{const m=ts.match(new RegExp('^  '+t+': (\\{[^\\n]+\\}),?$', 'm'));assert(m,'actual Source tier '+t);return JSON.parse(m[1].replace(/([a-zA-Z][a-zA-Z0-9]*):/g,'"$1":').replace(/'/g,'"'));};
 const high=row('high'),chosen=row(tier);
 const shadowFields={sun_size:chosen.shadowSize,sun_blur:chosen.shadowBlur,sun_every_frame:chosen.sunEveryFrame,lamp_size:chosen.lampMap,lamp_level:chosen.cars,soft:tier==='ultra'};
 const custom={...high,post:true,ao:0,probe:false,canopy:true,streetDetail:true,closeRelief:true,softShadows:shadowFields.soft,street:'high',ground:2,above:false,
  shadowSize:chosen.shadowSize,shadowBlur:chosen.shadowBlur,sunEveryFrame:chosen.sunEveryFrame,lampMap:chosen.lampMap,cars:chosen.cars};
 return{shadowFields,custom};
}
export function launchArguments({source,resume=false,profile,port}){return['--stream','--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile',(source.start_tile??[2,1]).join('_'),...(resume?['--resume','hand:1']:[`--at=${source.start.join(',')}`]),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];}
export function selfTest(){const source=audit(),weir=weirAudit(),cold=launchArguments({source,profile:'owned-test-profile',port:1}),resumed=launchArguments({source,resume:true,profile:'owned-test-profile',port:1});assert(cold.some(a=>a.startsWith('--at=')));assert(!resumed.some(a=>a.startsWith('--at=')));assert(resumed.includes('--resume'));assert(!cold.includes('--rapier-r1')&&!cold.includes('--traffic'));assert(launchArguments({source:weir,profile:'owned-test-profile',port:1}).includes('4_0'));return{source,weir};}
async function main(){
 const argv=process.argv.slice(2);assert(argv.every(a=>a.startsWith('--binary=')||a==='--weir-check'||a==='--settings-check'||a.startsWith('--shadow-tier=')),'only optional --binary=PATH/--weir-check/--settings-check/--shadow-tier=TIER');const settingsCheck=argv.includes('--settings-check');const shadowTier=argv.find(a=>a.startsWith('--shadow-tier='))?.slice(14);assert(!shadowTier||['lowest','low','medium','high','ultra'].includes(shadowTier),'actual Source shadow tier');let shadowFields;assert(!settingsCheck||!argv.includes('--weir-check'),'settings uses the existing open/quiet route');const source=argv.includes('--weir-check')?weirAudit():audit(),binary=resolve(root,argv.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024)),validator=await sourceValidator();
 const out=join(root,'docs/evidence/rust-water-smoke',Date.now()+'-'+process.pid);assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);
 if(shadowTier){
  // Actual Source saved Custom: retain High's unrelated settings, selecting only
  // the real shadow fields from the requested Source tier. This is resource
  // family qualification, not acceptance of an incomplete whole preset.
  const prepared=shadowResourceProfile(shadowTier,read(join(root,'src/graphics.ts')).toString());
  shadowFields=prepared.shadowFields;const custom=prepared.custom;
  writeFileSync(join(profile,'kv-'+Buffer.from('graphics').toString('hex')+'.json'),'custom');
  writeFileSync(join(profile,'kv-'+Buffer.from('graphicsCustom').toString('hex')+'.json'),JSON.stringify(custom));
 }
const trace=[],captures=[],runs=[],surfaceChecks=[],paths=[];
 let routeStart;
 let active,last,error,seed,passed=false,deadline,hardTimer,aborted=false,menu=false;let waterSettings;
 const signals=['SIGINT','SIGTERM','SIGHUP'],prior=new Map(signals.map(k=>[k,process.listeners(k)])),lease=await checkIn('bench','Exclusive native mapped water and ordinary river/pool picture check');
 const interrupt=()=>{aborted=true;if(active&&!active.exited)active.child.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted before owning a child'});lease.out();process.exit(130);}};
 for(const signal of signals){for(const listener of process.listeners(signal))if(!prior.get(signal).includes(listener))process.removeListener(signal,listener);process.on(signal,interrupt);}
 async function within(p,ms,label){let timer;try{return await Promise.race([p,new Promise((_,j)=>{timer=setTimeout(()=>j(Error(label)),ms);})]);}finally{clearTimeout(timer);}}
 async function call(command){assert(!aborted&&Date.now()<deadline&&!active?.overflow,'bounded owned local diagnostic');assert(active?.confirmed&&!active.exited,'only confirmed owned child');const r=await send(command,active.port);if(r.game)last=r;return r;}
 function valid(s){assert.equal(s.handling,'physical');assert(!s.game.driving&&!s.game.boarding.play&&(menu?s.game.paused:!s.game.paused)&&s.game.walker.flight==null);assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground)&&Number.isFinite(s.game.walker_support.gz));assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));assert(!s.camera_blocked&&s.follow_camera.error===null&&s.eye_camera.error===null);assert.equal(s.presentation_error,null);assert.equal(s.game.collisions,0);return s;}
 const fixed=fixedStepper({call,validate:valid,fast:true});async function step(input={},count=1){assert(fixed.stats.completed+count<=24000,'ordinary deck fixed-step cap');return fixed.step(input,count);}
 function mark(label,s=last){assert(trace.length<64);trace.push({label,run:active.number,game:s.game,clock:s.progress.clock,camera:s.camera,ground:s.ground,graphics:s.graphics,walk:s.courier_walk??null});}
 async function ready(label){const until=Date.now()+90000;while(Date.now()<until){assert(!active.exited,active.log);const s=await call({op:'status'});assert(!s.error&&!s.failure);if(!s.game){assert.equal(s.ready,false);await sleep(30);continue;}assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));if(s.ready&&s.graphics.ready&&!s.graphics.initializing&&!s.graphics.retired_callback_pending&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy){valid(s);mark(label,s);return s;}await sleep(30);}throw Error('mapped water readiness timeout '+label);}
 async function launch(resume){assert(!active);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));const args=launchArguments({source,resume,profile,port}),child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}}),a=active={child,args,port,number:runs.length,confirmed:false,exited:false,log:''};runs.push(a);a.done=new Promise(r=>{let failure;child.on('error',e=>{failure=String(e);a.exited=true;});child.on('exit',()=>a.exited=true);child.on('close',(code,signal)=>{a.exit=failure?{error:failure}:{code,signal};r(a.exit);});});const append=b=>{if(Buffer.byteLength(a.log)+b.length>4*1024*1024){a.overflow=true;child.kill();}else a.log+=b;};child.stdout.on('data',append);child.stderr.on('data',append);const until=Date.now()+20000;while(Date.now()<until&&!a.confirmed){assert(!a.exited,a.log);a.confirmed=confirmsPort(a.log,port);if(!a.confirmed)await sleep(30);}assert(a.confirmed,'owned port not confirmed');return ready(resume?'actual-noon-resume':'authored-cold-outside');}
 async function stop(){const a=active;await call({op:'shutdown'});const r=await within(a.done,20000,'clean final-save exit timed out');assert.equal(r.code,0,a.log);assert(!/panicked|uncaptured GPU error/i.test(a.log));writeFileSync(join(out,'native-'+a.number+'.log'),a.log);active=null;}
 async function probe(point,level,label){assert(surfaceChecks.length<64);const p=await call({op:'surface',x:point[0],y:point[1],level});assert(p.ready&&p.level===level&&p.cell===0&&Number.isFinite(p.height)&&Number.isFinite(p.terrain),'actual source support/cell refusal '+label);if(level===0)assert.equal(p.water,false,'cold/ground approach must not be water');else{assert(p.layers.some(l=>l.level===level&&Number.isFinite(l.height)),'real declared support missing');if(p.water===true)assert(Number.isFinite(p.water_height)&&p.height>p.water_height+1.5,'deck must remain above actual water');}surfaceChecks.push({label,point,level,receipt:p});}
 async function qualifyCold(s){assert.equal(s.game.walker_support.level,0);for(const d of[[0,0],[1,0],[-1,0],[0,1],[0,-1]])await probe(routeStart.map((v,i)=>v+d[i]),0,'source-resume-clearance');const c=s.game.car,g=c.interaction_geometry;assert(g&&[c.x,c.y,c.h,g.length,g.width].every(Number.isFinite)&&g.length>0&&g.width>0);const stock=s.startup_stock;assert(stock?.committed&&stock.hold===null&&stock.omitted===null&&stock.selected?.pose,'actual geographic Hatch recipe unavailable');const anchor=stock.selected.pose;assert(c.origin&&Math.hypot(c.origin[0]-anchor[0],c.origin[1]-anchor[1])<.001,'actual cold Hatch differs from the accepted Source street recipe');const co=Math.cos(c.h),si=Math.sin(c.h);for(const x of[-g.length/2,0,g.length/2])for(const y of[-g.width/2,0,g.width/2])await probe([c.x+x*co-y*si,c.y+x*si+y*co],s.game.car_support.level,'actual-Hatch-centre-envelope');if(source.approach){const [a,b]=[routeStart,source.approach[1]],dx=b[0]-a[0],dy=b[1]-a[1],den=dx*dx+dy*dy;assert(den>0);const radius=g.width/2+.02,n=Math.max(3,Math.ceil((g.length-2*radius)/(2*radius))+1),end=g.length/2-radius;let clearance=Infinity;for(let i=0;i<n;i++){const along=-end+2*end*i/(n-1),q=[c.x+along*co,c.y+along*si],t=Math.max(0,Math.min(1,((q[0]-a[0])*dx+(q[1]-a[1])*dy)/den));clearance=Math.min(clearance,Math.hypot(q[0]-a[0]-t*dx,q[1]-a[1]-t*dy)-radius-.3);}assert(clearance>.2,'authored approach intersects actual parked original Hatch');for(let i=0;i<=Math.ceil(Math.sqrt(den));i++){const t=i/Math.ceil(Math.sqrt(den));await probe([a[0]+t*dx,a[1]+t*dy],0,'authored-clear-footway-approach');}surfaceChecks.push({label:'actual-Hatch-authored-approach-clearance',clearance,approach:[a,b],centre:[c.x,c.y],heading:c.h,walker_radius:.3});}mark('actual-cold-foot-and-Hatch-support',s);}
 let target;
 function bank(s,t=target){const f=s.mapped_water;assert(f?.requested&&f.ready&&!f.error,'actual water kit unavailable');assert.equal(f.atlas_gpu_bytes,2048*1024*4);assert(f.weir_view_depth_ready&&f.scene_model_mirror_ready&&!f.scene_lamp_reflection_ready,'water reads the prepared river model mirror');assert.deepEqual(f.river_sink_gpu_bytes,[80,RIVER_SINK_BYTES]);const b=f.cpu?.tiles?.find(p=>p.ticket.tile[0]===t.tile[0]&&p.ticket.tile[1]===t.tile[1]);assert(b?.ready&&b.uploaded&&!b.error,'complete actual selected water tile unavailable');assert(b.cpu_bytes<=1024*1024&&b.stats.preparation_peak<=32*1024*1024&&b.stats.work<=20_000_000);assert(b.pair&&b.pair.full_base_vertices>0);if(t.kind==='weir'){assert(b.stats.weirs>0);assert(b.pair.boundary_indices>b.pair.boundary_vertices,'actual Source cut must use the lossless indexed boundary');}else assert.equal(b.stats.weirs,0);if(t.kind==='quiet')assert(b.stats.quiet>0);return b;}
 async function choose(kind){menu=true;try{return await selectWeather({call,step,shot:async label=>{assert(captures.length<10);const s=await call({op:'capture',path:join(out,label+'.png')});assert(s.game.paused&&s.weather_fx.open);assert(read(join(out,label+'.png'),8*1024*1024).length>1000);captures.push({label,role:'ordinary-weather-selector',game:s.game,weather:s.weather_fx});return s;}},kind);}finally{menu=false;}}
 async function bankReady(){for(let n=0;n<600;n++){const s=await call({op:'status'});assert(!s.mapped_water?.error);const b=s.mapped_water?.cpu?.tiles?.find(p=>p.ticket.tile[0]===target.tile[0]&&p.ticket.tile[1]===target.tile[1]);assert(!b?.error,b?.error);if(b?.uploaded){bank(s);return s;}await step({},1);await sleep(20);}assert.fail('bounded complete water readiness');}
 // Weir geometry is not a regular Water surface probe. Its ordinary camera
 // looks toward the authored XY at the real bank's foot-support elevation;
 // this is an aim reference, never a claimed water or collision height.
 let walkSerial=0,walkBytes=0;
 function recordWalkRoute(route){const raw=Buffer.from(JSON.stringify(route));walkBytes+=raw.length;assert(walkSerial<64&&raw.length<=2*1024*1024&&walkBytes<=8*1024*1024);const path='deck-walk-'+walkSerial+++'.json';writeFileSync(join(out,path),raw);return{path,bytes:raw.length,sha256:hash(raw)};}
 async function walk(goal,goalLevel,label){const path=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,goalLevel,label,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-goal[0],s.game.walker.y-goal[1])<.2&&s.game.walker_support.level===goalLevel,guard:valid});paths.push(path);return step({},20);}
 async function aim(view){await call({op:'view',view});await step({},24);const surface=target.kind==='weir'?null:await call({op:'surface',x:target.target[0],y:target.target[1],level:0});if(surface)assert(surface.ready&&surface.water===true&&Number.isFinite(surface.water_height),'actual water target height unavailable');for(let n=0;n<2;n++){const s=await call({op:'status'}),w=s.game.walker,e=s.camera.eye,d=Math.hypot(target.target[0]-e[0],-target.target[1]-e[2]);await call({op:'orbit',yaw:wrap(Math.atan2(target.target[1]-w.y,target.target[0]-w.x)-w.h),pitch:Math.atan2((surface?surface.water_height:s.game.walker_support.gz)-e[1],d)});await step({},16);}}
 async function waterSetting(on){
  const ui=pointer(call),before=await call({op:'status'}),held={clock:before.progress.clock,elapsed:before.game.elapsed,walker:before.game.walker,car:before.game.car};
  assert.equal(before.mapped_water.ready,true);assert.equal(before.mapped_water.error,null);
  const inputs=structuredClone(before.settings.graphics.source_inputs);
  assert.equal(before.settings.graphics.source_input_error,null);
  assert.equal(before.settings.graphics.whole_preset_ready,false,'remaining required preset consumers must stay explicit');
  assert(inputs && inputs.street.car_reach>0 && inputs.street.avatar_reach>0);

  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);
  let state=await ui.ready('settings');assert.equal(state.settings.page,'Graphics');
  assert.equal(state.mapped_water.effects_wanted,!on,'the actual Source preference was not the expected prior value');
  state=await ui.item('settings',4);
  assert.equal(state.mapped_water.water_preference,on);assert.equal(state.mapped_water.effects_wanted,on);
  const key=join(profile,'kv-'+Buffer.from('water').toString('hex')+'.json');assert.equal(read(key,128).toString(),on?'on':'off');
  await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
  state=await call({op:'pause',value:true});
  assert.deepEqual({clock:state.progress.clock,elapsed:state.game.elapsed,walker:state.game.walker,car:state.game.car},held,'water setting moved the actual held scene');
  const until=Date.now()+10000;for(;;){state=await call({op:'status'});if(state.mapped_water.effects_queued===on)break;assert(Date.now()<until,'actual water input did not queue');await sleep(30);}
  assert.equal(state.mapped_water.frame_bytes,80);assert.equal(state.mapped_water.quality_gpu_allowance_bytes,48);
  assert.deepEqual(state.settings.graphics.source_inputs,inputs,'Water/device recovery changed the immutable Source quality request');

  return state;
 }
 let materialSettings;
 async function materialSetting(restore=false){
  const ui=pointer(call),before=await call({op:'status'}),held={clock:before.progress.clock,elapsed:before.game.elapsed,walker:before.game.walker,car:before.game.car};
  const original=before.settings.graphics.material_controls.close_relief;
  if(!restore)materialSettings={original,steps:[]};
  const wanted=restore?materialSettings.original:!original;
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);
  await ui.item('settings',0); // opens Shadows, whose parent is Graphics
  await ui.shortcut('settings','Escape');
  await ui.surfaces(); // published Quality row, then the ordinary Right action
  let state=await ui.ready('settings',(_,s)=>s.settings.page==='Materials');
  assert(state.settings.graphics.material_controls.ready,'current material owner unavailable');
  assert.equal(state.settings.graphics.material_controls.global_look_edit_ready,false);
  const old=structuredClone(state.settings.graphics.source_inputs);
  await ui.item('settings',1);state=await call({op:'status'});
  assert.equal(state.settings.graphics.view.refused,null,state.settings.graphics.last_error);
  assert.equal(state.settings.graphics.material_controls.close_relief,wanted);
  const saved=JSON.parse(read(join(profile,'kv-'+Buffer.from('graphicsCustom').toString('hex')+'.json'),128*1024));assert.equal(saved.closeRelief,wanted);
  const next=structuredClone(state.settings.graphics.source_inputs);next.tier=old.tier;next.close_relief=old.close_relief;assert.deepEqual(next,old,'surface edit changed unrelated quality inputs');
  assert.equal(state.generation,before.generation);assert.equal(state.settings.graphics.whole_preset_ready,false);
  assert.deepEqual({clock:state.progress.clock,elapsed:state.game.elapsed,walker:state.game.walker,car:state.game.car},held,'surface controls advanced the held scene');
  materialSettings.steps.push({restore,controls:state.settings.graphics.material_controls,generation:state.generation});
  await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
  return call({op:'pause',value:true});
 }
 // The same ordinary pause/settings page, same actual Source scene and device.
 // No new route, clock allowance, capture or direct preference injection.
 let shadowSettings;
 async function shadowSetting(restore=false){
  const ui=pointer(call),before=await call({op:'status'}),held={clock:before.progress.clock,elapsed:before.game.elapsed,walker:before.game.walker,car:before.game.car};
  const original=structuredClone(before.settings.graphics.current_shadow_quality);
  if(!restore)shadowSettings={original,steps:[],filter_refused:false};
  const desired=restore?shadowSettings.original:{...original,sun_size:original.sun_size===1024?2048:1024,lamp_size:original.lamp_size===1024?2048:1024,sun_every_frame:!original.sun_every_frame,lamp_level:before.settings.graphics.shadow_level_override===null?(original.lamp_level===0?1:original.lamp_level-1):original.lamp_level};
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);
  let state=await ui.ready('settings');assert(state.settings.graphics.shadow_live_map_swap_ready,'actual same-device shadow owner unavailable');
  await ui.item('settings',0);state=await ui.ready('settings',(_,s)=>s.settings.page==='Shadows');
  const saved=()=>JSON.parse(read(join(profile,'kv-'+Buffer.from('graphicsCustom').toString('hex')+'.json'),128*1024));
  const fields={SunSize:['sun_size','shadowSize'],SunUpdates:['sun_every_frame','sunEveryFrame'],LampLevel:['lamp_level','cars'],LampSize:['lamp_size','lampMap']};
  async function act(action){state=await call({op:'settings',action});assert(!state.error,state.error);assert.deepEqual({clock:state.progress.clock,elapsed:state.game.elapsed,walker:state.game.walker,car:state.game.car},held,'shadow controls moved the held world');}
  async function row(name){for(let n=0;n<6&&state.settings.selected!==name;n++)await act('down');assert.equal(state.settings.selected,name);}
  for(const [name,[field,key]] of Object.entries(fields)){
    await row(name);
    for(let n=0;n<5&&state.settings.graphics.current_shadow_quality[field]!==desired[field];n++){
      const previous=state.settings.graphics.current_shadow_quality[field],refusals=state.settings.graphics.refusals;
      await act(typeof previous==='boolean'?'activate':previous>desired[field]?'left':'right');
      assert.equal(state.settings.graphics.refusals,refusals,state.settings.graphics.last_error);
      assert.equal(saved()[key],state.settings.graphics.current_shadow_quality[field]);
    }
    assert.equal(state.settings.graphics.current_shadow_quality[field],desired[field]);
  }
  await row('ShadowEdges');
  if(!restore){
    if(!original.soft){
      if(state.settings.graphics.current_shadow_quality.sun_blur!==2)await act('right');
      const prefs=JSON.stringify(saved()),accepted=structuredClone(state.settings.graphics.current_shadow_quality),refusals=state.settings.graphics.refusals;
      await act('right');assert.equal(state.settings.graphics.refusals,refusals+1);assert.equal(state.settings.graphics.view.refused,'ShadowEdges');
      assert.deepEqual(state.settings.graphics.current_shadow_quality,accepted);assert.equal(JSON.stringify(saved()),prefs,'refused filter change wrote Source settings');shadowSettings.filter_refused=true;
    }else{
      const prefs=JSON.stringify(saved()),refusals=state.settings.graphics.refusals;await act('left');
      assert.equal(state.settings.graphics.refusals,refusals+1);assert.equal(JSON.stringify(saved()),prefs);shadowSettings.filter_refused=true;
    }
  }else if(!desired.soft&&state.settings.graphics.current_shadow_quality.sun_blur!==desired.sun_blur){await act(desired.sun_blur===1?'left':'right');}
  const q=state.settings.graphics,c=q.shadow_gpu_credit;
  assert(q.shadow_resource_ready&&c.unacknowledged===0);assert(c.current===c.external&&c.world_pages+c.external<=c.world_capacity,'same-cache current/candidate admission escaped');
  assert.equal(state.generation,before.generation,'map replacement recreated the renderer');
  assert.equal(q.whole_preset_ready,false);assert.equal(q.shadow_live_filter_swap_ready,false);
  const current=structuredClone(q.current_shadow_quality);shadowFields=current;
  shadowSettings.steps.push({restore,current,credit:c,generation:state.generation});
  if(restore)assert.deepEqual(current,desired);
  await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
  return call({op:'pause',value:true});
 }
 async function shot(label,view){assert(captures.length<10);await call({op:'view',view});await step({},24);const status=valid(await call({op:'capture',path:join(out,label+'.png')})),raw=JSON.parse(read(join(out,label+'.json'),8*1024*1024)),s={...status,...raw};assert.deepEqual(raw.game,status.game);valid(s);bank(s);assert.equal(s.game.walker_support.level,target.goal_level);assert.equal(s.capture_samples,acceptedRenderSamples(s));if(label.includes('rain'))assert(s.weather_fx.conditions.rain>.9);const d=s.capture_draw;if(shadowFields){const q=s.settings.graphics,g=s.sun_shadows.gpu;assert.deepEqual(q.shadow_request,shadowFields);assert(q.shadow_resource_ready&&g);assert.deepEqual(q.shadow_resource_sizes,[g.size,shadowFields.lamp_size]);assert(g.size>0&&g.size<=shadowFields.sun_size);assert.equal(g.ultra_filter,shadowFields.soft);assert.equal(g.refresh_ms,shadowFields.sun_every_frame?0:24);assert.equal(s.street_lamps.shadow_level,shadowFields.lamp_level);assert.equal(q.whole_preset_ready,false);}assert(d.world_draws>0&&d.mapped_water_draws>0);assert(d.water_source_base_draws>0,'complete Source Base picture not submitted');if(view==='overhead')assert.equal(d.water_source_depth_draws,0,'overview must not add Source ground depth');else assert(d.water_source_depth_draws>0,'actual street Base depth missing');assert(d[target.kind==='quiet'?'mapped_water_quiet_draws':target.kind==='weir'?'mapped_water_weir_draws':'mapped_water_open_draws']>0,'selected Source water picture was not submitted');assert(read(join(out,label+'.png'),8*1024*1024).length>1000);if(view==='eye'){const feet=s.game.walker_support.gz+s.game.walker.z;assert(Number.isFinite(feet)&&s.camera.eye[1]-feet>.8&&s.camera.eye[1]-feet<2.4);}if(view==='overhead'){assert(Math.abs(s.camera.eye[1]-s.camera.target[1]-100)<1e-4);assert.equal(s.mapped_water.bank_frame[0],0);assert.equal(s.mapped_water.bank_frame[2],0);}else{assert.equal(s.mapped_water.bank_frame[2],s.mapped_water.effects_wanted===false?0:1);}const river=riverPicture(s,label,{expect:target.kind==='open'?view!=='overhead'&&s.mapped_water.effects_wanted!==false:null,slabs:target.kind==='open'&&target.goal_level>0&&view!=='overhead'});captures.push({label,view,target,camera:s.camera,walker:s.game.walker,support:s.game.walker_support,draw:d,bank:bank(s),frame:s.mapped_water.bank_frame,river});mark(label,s);return s;}

 try{await lease.take();deadline=Date.now()+600000;hardTimer=setTimeout(()=>{if(active&&!active.exited)active.child.kill();},600000);let s=await launch(false);const foot=s.startup_stock?.foot;assert(s.startup_stock?.context==='fresh_foot'&&foot?.length===2,'actual Source fresh-foot placement absent');assert.deepEqual(s.startup_stock.target,source.start,'geographic launch target changed');assert(Math.hypot(s.game.walker.x-foot[0],s.game.walker.y-foot[1])<.001,'cold player differs from actual Source foot recipe');routeStart=foot.slice();source.accepted_cold_foot=routeStart;await qualifyCold(s);seed=await seedNoonSave({out,profile,call,stop});const raw=read(join(profile,'kv-'+Buffer.from('save:hand:1').toString('hex')+'.json'));assert(validator.upgrade(JSON.parse(raw)),'Source rejects actual clock-only noon save');s=await launch(true);assertNoonResume(s,seed);await qualifyCold(s);const heading=s.game.walker.h;await choose('clear');for(const t of source.targets){target=t;await bankReady();s=await walk(t.goal,t.goal_level,t.label);await probe(t.goal,t.goal_level,'actual-'+t.label+'-foot-goal');await bankReady();await aim('eye');await shot(t.label+'-eye','eye');await aim('third');await shot(t.label+'-third','third');await shot(t.label+'-top','overhead');}if(settingsCheck){await shadowSetting();await materialSetting();s=await waterSetting(false);await shot('vltava-water-setting-plain-eye','eye');waterSettings={source_inputs:structuredClone(s.settings.graphics.source_inputs),off_persisted:true,off_queued:s.mapped_water.effects_queued,frame_bytes:s.mapped_water.frame_bytes,allowance:s.mapped_water.quality_gpu_allowance_bytes};await call({op:'pause',value:false});}await call({op:'view',view:'eye'});await choose('rain');for(let n=0;n<60;n++)await step({},60);await waitWeather({call},'rain');await aim('eye');await shot(target.label+'-rain-eye','eye');await call({op:'gpu_destroy'});await ready('actual-GPU-recreated');await bankReady();await call({op:'view',view:'eye'});await waitWeather({call},'rain');await aim('third');await shot(target.label+'-recreated-third','third');if(settingsCheck){assert.equal(last.mapped_water.effects_queued,false,'water off did not survive actual GPU recreation');assert.deepEqual(last.settings.graphics.source_inputs,waterSettings.source_inputs,'GPU recreation changed the admitted Source quality request');s=await waterSetting(true);await shot('vltava-water-setting-waves-eye','eye');waterSettings.off_recovered=true;waterSettings.on_restored=true;await materialSetting(true);await shadowSetting(true);await call({op:'pause',value:false});}await walk(routeStart,0,'real-water-route-ground-return');await call({op:'view',view:'eye'});s=await call({op:'status'});await call({op:'orbit',yaw:wrap(heading-s.game.walker.h),pitch:0});await step({},12);await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});s=await step({},24);valid(s);assert(Math.abs(wrap(s.game.walker.h-heading))<1e-8);await stop();passed=true;
 }catch(e){error=e;}finally{try{if(active&&!active.exited){if(active.confirmed)try{await send({op:'shutdown'},active.port);}catch{}try{await within(active.done,3000,'cleanup');}catch{}if(!active.exited){active.child.kill();try{await within(active.done,3000,'kill-cleanup');}catch{}}}clearTimeout(hardTimer);for(const a of runs)writeFileSync(join(out,'native-'+a.number+'.log'),a.log);json(join(out,'result.json'),{passed:passed&&!error,scope:source.scope,binary,binary_sha256:binaryHash,observer_sha256:hash(read(new URL(import.meta.url))),source,source_save_validator_sha256:validator.sha256,water_settings:waterSettings,material_settings:materialSettings,shadow_live_settings:shadowSettings,shadow_resources:{tier:shadowTier,request:shadowFields,scope:"actual Source shadow fields over unchanged High context; whole presets and live filter swap remain gated"},noon_source_save_seed:seed,fixed_steps:fixed.stats,surfaceChecks,paths,trace,captures,visual_review_required:true,physics_qualified:false,audio_qualified:false,performance_qualified:false,runs:runs.map(a=>({pid:a.child.pid,args:a.args,cleanup_observed:a.exited,exit:a.exit})),error:error?.stack??null});json(join(out,'last.json'),last??null);}finally{for(const signal of signals)process.removeListener(signal,interrupt);lease.out();}}
 if(error)throw error;console.log('Passed ordinary mapped water picture check; inspect '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(selfTest(),null,2));else await main();}
