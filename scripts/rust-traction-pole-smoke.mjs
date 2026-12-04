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
 const data=join(root,'public/data/ujezd_now'),a=JSON.parse(read(join(data,'tiles/1_1.json'))),b=JSON.parse(read(join(data,'tiles/1_2.json')));
 const road=a.drive.find(e=>e.id==='2100509957>2100509959>0'),link=b.drive.find(e=>e.id==='2100509959>1235949541>0'),walk=b.walk.find(e=>e.id==='6815151915>13529047937>0');
 assert(road&&link&&walk);assert.equal(road.name,'Újezd');assert([road,link,walk].every(e=>!e.bridge&&!e.tunnel&&!(e.level??0)));assert.deepEqual(road.pts[0],[-165.51,-106.95]);assert.deepEqual(walk.pts.find(p=>p[0]===-172.73),[-172.73,13.91]);
 const point=[-172.759911319,2.356709327],drive={road_edges:[road.id,link.id],points:[...road.pts,...link.pts.slice(1),point]},files=['index.json','street-furniture.json','lamps.bin.gz',...['1_1','1_2'].flatMap(id=>['.json','.height.bin.gz','.ipr.bin.gz','.tin.bin.gz','.levels.bin.gz'].map(suffix=>'tiles/'+id+suffix))];
 return{area:'ujezd',tile:[1,2],ordinal:0,point,height:12.750222392,vertices:[0,240],span:[876,912],cold:road.pts[0],road:[-172.73,13.91],edge:walk.id,drive,expected:{tough:9,give:.5,mass:400},inputs:Object.fromEntries(files.map(p=>{if(!existsSync(join(data,p))){assert(/\.(tin|levels)\.bin\.gz$/.test(p),'required Source input absent');return[p,{absent:true}];}const b=read(join(data,p));return[p,{bytes:b.length,sha256:hash(b)}];})),scope:'Actual Source Újezd pole0 and attached complete36-vertex span; ordinary road/foot approach, same32-prop R2 handoff to400kg, exact Source post damage/one authority, retained current-pose TPV/Eye/top and paused GPU recovery. Muted audio output is unqualified.'};
}
export async function main(args=process.argv.slice(2)){
 assert(args.every(a=>a.startsWith('--binary=')));const source=audit(),binary=resolve(root,args.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
 const out=join(root,'docs/evidence/rust-traction-poles',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);const lease=await checkIn('bench','Actual Source traction pole and current-pose recovery');
 let child,done,port,confirmed=false,exited=false,log='',last,error,passed=false,deadline;const trace=[],pictures=[];let driving=null;
 const body=s=>s.physics.wire_poles?.active?.find(t=>t.source.ordinal===source.ordinal&&t.source.ticket.tile.join('_')==='1_2');
 const hit=s=>body(s)?.detached?body(s):null;
 const valid=s=>{assert.equal(s.handling,'physical');assert(!s.error&&!s.failure&&!s.physics.error&&!s.physics.scene?.fault);assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_error===null&&!s.tile_errors?.length);assert(!s.wires?.poles?.error,s.wires?.poles?.error);last=s;return s;};
 const call=async c=>{assert(confirmed&&!exited&&Date.now()<deadline,'bounded owned child');return send(c,port);};const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
 const mark=(label,s=last)=>{assert(trace.length<32);trace.push({label,game:s.game,physics:s.physics.wire_poles,wires:s.wires,audio:s.audio.crashes,graphics:s.graphics});};
 async function waitFor(test,label){const end=Date.now()+90000;while(Date.now()<end){const s=await call({op:'status'});last=s;if(s.game&&test(s))return valid(s);await sleep(30);}throw Error('bounded real standing readiness: '+label);}
 // Genuine Core WalkingWay connectors keep the real trees/bench/parked-car
 // geometry in the approach. The authored footway has a tree beside it.
 let walkLeg=0,walkReceipts=0,walkBytes=0;
 const recordWalkRoute=r=>{const b=Buffer.from(JSON.stringify(r));assert(walkReceipts<64&&b.length<2*1024*1024&&walkBytes+b.length<=8*1024*1024);walkBytes+=b.length;const file='source-walk-'+walkReceipts+++'.json';writeFileSync(join(out,file),b);return{path:file,bytes:b.length,sha256:hash(b)};};
 async function walk(point,tolerance=.2){assert(walkLeg<2);await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:point,goalLevel:0,label:'standing-'+walkLeg++,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<tolerance,guard:valid});return call({op:'status'});}
 async function shot(label,view,target){await call({op:'view',view});let s=await step({handbrake:last.game.driving},12);if(view!=='overhead'){const p=s.game.driving?s.game.car:s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({handbrake:s.game.driving},12);}const path=join(out,label+'.png');valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,label+'.json')));assert(raw.capture_draw.tram_wire_draws>0,'actual Source wire/pole draw missing');if(label.startsWith('pole-fallen')||label.includes('recovered'))assert(raw.capture_draw.tram_wire_pole_actors>0,'actual retained pole actor draw missing');assert(read(path).length>1000);pictures.push({label,camera:raw.camera,draw:raw.capture_draw,body:body(raw),standing:raw.standing_trees});return raw;}
 try{
  await lease.take();deadline=Date.now()+300000;const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));port=server.address().port;await new Promise(r=>server.close(r));
  const launch=['--stream','--source-atmosphere','--rapier-r1','--rapier-r2','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile','1_1','--at='+source.cold.join(','),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];
  child=spawn(binary,launch,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});done=new Promise(r=>{child.once('error',e=>{error=e;exited=true;r();});child.once('close',(code,signal)=>{exited=true;if(code!==0&&!error)error=Error('native exit '+code+'/'+signal);r();});});for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>4*1024*1024){error=Error('owned log bound');child.kill();}else log+=b;});
  const end=Date.now()+20000;while(Date.now()<end&&!confirmed){assert(!exited,log);confirmed=confirmsPort(log,port);if(!confirmed)await sleep(30);}assert(confirmed,'owned native port');
  let s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.ground_ready&&s.physics.ready&&s.physics.r2_ready&&s.wires?.gpu?.ready,'cold Source/Scene/draw');assert(!s.game.driving);mark('actual-cold-pole-source',s);
  await walk(source.road);s=await waitFor(s=>s.wires?.cpu?.rows?.some(r=>r.ticket.tile.join('_')==='1_2'&&r.cpu_ready&&r.uploaded&&!r.last_error&&r.geometry.standing===11),'actual pole Source row/draw owner');const target=[source.point[0],source.height+4.1,-source.point[1]];
  for(const view of ['third','eye','overhead'])await shot('pole-standing-'+view,view,target);
  await call({op:'view',view:'eye'});s=await walk(nearestFrontDoor(await call({op:'status'})));s=await call({op:'interact'});for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(s.game.driving&&!s.game.boarding.play,'ordinary actual Hatch entry');
  const points=source.drive.points,start=[s.game.car.x,s.game.car.y];assert(Math.hypot(start[0]-source.cold[0],start[1]-source.cold[1])<20,'actual cold parked car is outside genuine road setup');
  const heading=Math.atan2(points[1][1]-start[1],points[1][0]-start[0]),reverse=Math.cos(heading-s.game.car.h)<0;let segment=1,stalled=0,best=Infinity,transitionHandle;
  driving={edges:source.drive.road_edges,points,reverse,start,samples:[],closest:Infinity,peak_speed:0};
  let knocked=false;for(let n=0;n<3600;n++){
   while(segment<points.length-1&&Math.hypot(s.game.car.x-points[segment][0],s.game.car.y-points[segment][1])<4){segment++;best=Infinity;stalled=0;}
   if(body(s)&&!body(s).detached)transitionHandle=body(s).body_handle;
   const from=segment===1?start:points[segment-1],ctl=pursuit(s,0,from,[points[segment]],{cruise:14,turnSpeed:8,arrival:.05,reverse,earlyCornerBrake:true});s=await step(ctl.input??{throttle:reverse?-1:1},1);
   const c=s.game.car,d=Math.hypot(c.x-points[segment][0],c.y-points[segment][1]);driving.closest=Math.min(driving.closest,Math.hypot(c.x-source.point[0],c.y-source.point[1]));driving.peak_speed=Math.max(driving.peak_speed,Math.hypot(c.vx,c.vy));if(n%60===0&&driving.samples.length<64)driving.samples.push({step:n,segment,input:ctl.input,position:[c.x,c.y],heading:c.h,velocity:[c.vx,c.vy],damage:c.damage,pole:body(s)});
   if(hit(s)){knocked=true;break;}if(d<best-.03){best=d;stalled=0;}else stalled++;assert(stalled<300,'actual authored Újezd pole approach is obstructed');
  }
  assert(knocked,'ordinary actual R2 car did not detach Source pole0');assert(transitionHandle,'actual Source standing authority absent before contact');assert.deepEqual(body(s).body_handle,transitionHandle,'same sole body across detachment');assert.equal(s.physics.wire_poles.mass,400);assert.equal(s.physics.wire_poles.give,.5);assert(s.game.car.damage>0);await step({handbrake:true},90);s=await call({op:'status'});assert.equal(s.audio.device,false);mark('actual-pole-solved-contact');
  for(const view of ['third','eye','overhead'])await shot('pole-fallen-'+view,view,body(s).centre);
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held={clock:s.progress.clock,game:s.game,pole:body(s),steps:s.physics.scene.steps},generation=s.graphics.generation;await call({op:'gpu_destroy'});
  s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.ground_ready&&s.physics.ready&&body(s)?.detached,'same Source pole pose/ground/frame GPU recreation');assert(s.game.paused);assert.deepEqual({clock:s.progress.clock,game:s.game,pole:body(s),steps:s.physics.scene.steps},held,'GPU recovery changed paused Source rigid pose/identity');await shot('pole-paused-recovered-eye','eye',body(s).centre);mark('actual-pole-retained-pose-recovery');
  await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;
 }catch(e){error=e;}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
  assert.equal(hash(read(binary,512*1024*1024)),binaryHash);writeFileSync(join(out,'native.log'),log);if(last)json(join(out,'last.json'),last);json(join(out,'result.json'),{passed:passed&&!error,source,binary,binary_sha256:binaryHash,trace,pictures,driving,fixed_steps:fixed.stats,cleanup_observed:exited,visual_review_required:true,performance_qualified:false,audio_device_qualified:false,audio_output:{qualified:false,reason:'Muted accelerated run: real typed Post mapping/Source contact retained; actual audio output remains a separate checkpoint'},error:error?.stack??null});lease.out();
 }if(error)throw error;console.log('Passed ordinary Source traction pole; review '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(audit()));else await main();}
