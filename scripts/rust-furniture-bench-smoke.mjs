// Root owns the serialized Native/GPU run. Self-test reads actual Source only.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,statSync,existsSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {spawn} from 'node:child_process';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {nearestFrontDoor} from './rust-courier-smoke.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const read=(p,max=8*1024*1024)=>{assert(statSync(p).size<=max);return readFileSync(p);};
const json=(p,v)=>{const s=JSON.stringify(v,null,2);assert(Buffer.byteLength(s)<=16*1024*1024);writeFileSync(p,s);};
export function audit(){
 const data=join(root,'public/data/ujezd_now'),mapped=JSON.parse(read(join(data,'street-furniture.json'))),tile=JSON.parse(read(join(data,'tiles/2_1.json'))),p=mapped.points[899];
 assert.equal(mapped.kinds[p[2]],'bench');assert.deepEqual(p,[78.8,-156.6,12,273]);
 const edge=tile.walk.find(e=>e.id==='1550175813>1924916631>0');assert(edge&&!edge.bridge&&!edge.tunnel&&!(edge.level??0));
 let nearest;for(let i=1;i<edge.pts.length;i++){const a=edge.pts[i-1],b=edge.pts[i],d=b.map((v,k)=>v-a[k]),t=Math.max(0,Math.min(1,((p[0]-a[0])*d[0]+(p[1]-a[1])*d[1])/(d[0]**2+d[1]**2))),point=a.map((v,k)=>v+t*d[k]),distance=Math.hypot(point[0]-p[0],point[1]-p[1]);if(!nearest||distance<nearest.distance)nearest={point,distance,edge:edge.id};}
 assert(nearest.distance>1&&nearest.distance<1.5);
 const files=['index.json','street-furniture.json','lamps.bin.gz','tiles/2_1.json','tiles/2_1.height.bin.gz','tiles/2_1.ipr.bin.gz','tiles/2_1.tin.bin.gz','tiles/2_1.levels.bin.gz'];
 return{area:'ujezd',tile:[2,1],row:899,point:p.slice(0,2),angle:p[3],source_walk:nearest,cold:[67,-161.6],inputs:Object.fromEntries(files.map(p=>{if(!existsSync(join(data,p))){assert(/\.(tin|levels)\.bin\.gz$/.test(p),'required Source input absent');return[p,{absent:true}];}const b=read(join(data,p));return[p,{bytes:b.length,sha256:hash(b)}];})),scope:'Mapped Source kind0; standing raster/no foot kick, real R2 car hit, timber and paused current-pose GPU recovery. Full inferred furniture density remains required.'};
}
export async function main(args=process.argv.slice(2)){
 assert(args.every(a=>a.startsWith('--binary=')));const source=audit(),binary=resolve(root,args.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
 const out=join(root,'docs/evidence/rust-furniture-bench',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);const lease=await checkIn('bench','Actual Source bench ordinary R2 and current-pose recovery');
 let child,done,port,confirmed=false,exited=false,log='',last,error,passed=false,deadline;const trace=[],pictures=[];
 const body=s=>s.physics?.benches?.active?.find(b=>b.row===source.row&&b.tile.join('_')==='2_1');
 const valid=s=>{assert.equal(s.handling,'physical');assert(!s.error&&!s.failure&&!s.physics.error&&!s.physics.scene?.fault);assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_error===null&&!s.tile_errors?.length);assert(!s.benches?.error,s.benches?.error);last=s;return s;};
 const call=async c=>{assert(confirmed&&!exited&&Date.now()<deadline,'bounded owned child');return send(c,port);};const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
 const mark=(label,s=last)=>{assert(trace.length<32);trace.push({label,game:s.game,physics:s.physics.benches,benches:s.benches,audio:s.audio.crashes,graphics:s.graphics});};
 async function waitFor(test,label){const end=Date.now()+90000;while(Date.now()<end){const s=await call({op:'status'});last=s;if(s.game&&test(s))return valid(s);await sleep(30);}throw Error('bounded real bench readiness: '+label);}
 // Genuine Core WalkingWay connectors keep the real trees/bench/parked-car
 // geometry in the approach. The authored footway has a tree beside it.
 let walkLeg=0,walkReceipts=0,walkBytes=0;
 const recordWalkRoute=r=>{const b=Buffer.from(JSON.stringify(r));assert(walkReceipts<64&&b.length<2*1024*1024&&walkBytes+b.length<=8*1024*1024);walkBytes+=b.length;const file='source-walk-'+walkReceipts+++'.json';writeFileSync(join(out,file),b);return{path:file,bytes:b.length,sha256:hash(b)};};
 async function walk(point,tolerance=.2){assert(walkLeg<2);await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:point,goalLevel:0,label:'bench-'+walkLeg++,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<tolerance,guard:valid});return call({op:'status'});}
 async function shot(label,view,target){await call({op:'view',view});let s=await step({handbrake:last.game.driving},12);if(view!=='overhead'){const p=s.game.driving?s.game.car:s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({handbrake:s.game.driving},12);}const path=join(out,label+'.png');valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,label+'.json')));assert(raw.capture_draw.furniture_bench_instances>0&&raw.capture_draw.furniture_bench_draws>0,'actual shared furniture bench draw missing');assert(read(path).length>1000);pictures.push({label,camera:raw.camera,draw:raw.capture_draw,body:body(raw),benches:raw.benches});return raw;}
 try{
  await lease.take();deadline=Date.now()+300000;const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));port=server.address().port;await new Promise(r=>server.close(r));
  const launch=['--stream','--source-atmosphere','--rapier-r1','--rapier-r2','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile','2_1','--at='+source.cold.join(','),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];
  child=spawn(binary,launch,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});done=new Promise(r=>{child.once('error',e=>{error=e;exited=true;r();});child.once('close',(code,signal)=>{exited=true;if(code!==0&&!error)error=Error('native exit '+code+'/'+signal);r();});});for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>4*1024*1024){error=Error('owned log bound');child.kill();}else log+=b;});
  const end=Date.now()+20000;while(Date.now()<end&&!confirmed){assert(!exited,log);confirmed=confirmsPort(log,port);if(!confirmed)await sleep(30);}assert(confirmed,'owned native port');
  let s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.ground_ready&&s.physics.ready&&s.physics.r2_ready&&s.benches?.published_tiles?.some(t=>t.tile.join('_')==='2_1'),'cold Source/Scene/draw');assert(!s.game.driving);mark('actual-cold-bench-owner',s);
  await walk(source.source_walk.point);s=await waitFor(s=>!!body(s),'standing body interest');let bench=body(s);assert(!bench.detached);const centre=bench.centre;
  for(const view of ['third','eye','overhead'])await shot('bench-standing-'+view,view,centre);
  await call({op:'view',view:'eye'});for(let n=0;n<45;n++){s=await call({op:'status'});const p=s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-centre[2]-p.y,centre[0]-p.x)-p.h),pitch:0});s=await step({throttle:1,run:true},1);assert(!body(s).detached,'Source bench must resist standing foot kick');}
  mark('actual-standing-bench-resists-foot',s);await walk(nearestFrontDoor(s));s=await call({op:'interact'});for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(s.game.driving&&!s.game.boarding.play,'ordinary real Hatch entry');
  // Align by an ordinary low-speed reverse turn, then approach the actual
  // authored bench over real ground. No collision/pose/RNG mutation exists.
  for(let n=0;n<1200&&Math.abs(wrap(s.game.car.h))>.1;n++){const c=s.game.car,v=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);s=await step({throttle:Math.max(-.6,Math.min(.6,(-1-v)*1.2)),steer:Math.sign(wrap(c.h))},1);}
  assert(Math.abs(wrap(s.game.car.h))<.15,'bounded ordinary bench run-up alignment');await step({handbrake:true},90);s=await call({op:'status'});const start=[s.game.car.x,s.game.car.y],target=source.point;let hit=false,transitionHandle;
  for(let n=0;n<1800;n++){if(body(s)&&!body(s).detached)transitionHandle=body(s).body_handle;const c=pursuit(s,0,start,[target],{cruise:8,turnSpeed:3,arrival:.05});s=await step(c.input??{throttle:.6},1);if(body(s)?.detached){hit=true;break;}assert(Math.hypot(s.game.car.x-target[0],s.game.car.y-target[1])<35,'bounded genuine bench car approach');}
  assert(hit,'ordinary real car failed to knock genuine bench899');assert(transitionHandle,'actual standing row never admitted before hit');assert.deepEqual(body(s).body_handle,transitionHandle,'same standing-to-moving body identity');assert(s.game.car.damage>0);await step({handbrake:true},90);s=await call({op:'status'});bench=body(s);assert(bench.detached);assert(s.audio.crashes.recent.some(r=>String(r.kind).toLowerCase()==='timber'),'typed actual bench timber cue missing');mark('actual-R2-bench-knock',s);
  for(const view of ['third','eye','overhead'])await shot('bench-knocked-'+view,view,bench.centre);
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held={clock:s.progress.clock,game:s.game,bench:body(s),steps:s.physics.scene.steps},generation=s.graphics.generation;await call({op:'gpu_destroy'});
  s=await waitFor(s=>s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.benches?.published_tiles?.length&&body(s),'current-pose GPU recreation');assert(s.game.paused);assert.deepEqual({clock:s.progress.clock,game:s.game,bench:body(s),steps:s.physics.scene.steps},held,'GPU recovery changed authoritative paused bench');await shot('bench-paused-recovered-eye','eye',body(s).centre);mark('actual-bench-current-pose-recovery',s);
  await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;
 }catch(e){error=e;}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
  assert.equal(hash(read(binary,512*1024*1024)),binaryHash);writeFileSync(join(out,'native.log'),log);if(last)json(join(out,'last.json'),last);json(join(out,'result.json'),{passed:passed&&!error,source,binary,binary_sha256:binaryHash,trace,pictures,fixed_steps:fixed.stats,cleanup_observed:exited,visual_review_required:true,performance_qualified:false,audio_device_qualified:false,error:error?.stack??null});lease.out();
 }if(error)throw error;console.log('Passed ordinary Source bench; review '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(audit()));else await main();}
