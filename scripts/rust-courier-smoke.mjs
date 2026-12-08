// Root runs the real native/GPU scenario. --self-test launches nothing.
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
import {observeCourier,observeOriginalHdr,mission as courierMission,carry,assertSaved as courierSaved,assertPersisted as courierPersisted,selfTest as contractTest} from './rust-courier-check.mjs';
import {observeTour,mission as tourMission,assertSaved as tourSaved,assertPersisted as tourPersisted,selfTest as tourTest} from './rust-tour-check.mjs';
import {observeFetch,mission as fetchMission,assertSaved as fetchSaved,assertPersisted as fetchPersisted,selfTest as fetchTest} from './rust-fetch-check.mjs';
import {originalHatch,routeSummary} from './rust-courier-route.mjs';
import {walkSourceRoute,selfTest as walkTest} from './rust-courier-walk.mjs';
import {observeFootCourier,idleFootState,selfTest as footTest} from './rust-foot-courier-check.mjs';
const root=resolve(import.meta.dirname,'..');
const hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const path=(profile,slot)=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,value){const raw=JSON.stringify(value,null,2);assert(Buffer.byteLength(raw)<=16*1024*1024,'evidence JSON bound');writeFileSync(p,raw);}
export function projection(index){assert(index.bbox_wgs84?.length===4&&index.bbox_wgs84.every(Number.isFinite));return `+proj=tmerc +lat_0=${(index.bbox_wgs84[1]+index.bbox_wgs84[3])/2} +lon_0=${(index.bbox_wgs84[0]+index.bbox_wgs84[2])/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`;}
export function checkSeed(seed,index){
  assert(seed.v===2&&seed.car===null&&seed.area===index.area,'supply a genuine same-map on-foot save; no body/area patch');
  assert(Number.isFinite(seed.clock)&&seed.clock>=0&&seed.clock<604800);assert.equal(seed.heat,0);
  assert.deepEqual(seed.weather,{fixed:true,kind:'clear'});assert.equal(seed.jobs?.done?.courier??0,0,'first-time actual Courier seed required');
  assert([seed.lat,seed.lon,seed.heading].every(Number.isFinite));
  return proj4('EPSG:4326',projection(index),[seed.lon,seed.lat]);
}
export function nearestFrontDoor(s,car=null){
  if(!car)originalHatch(s,{occupied:false});return frontDoorPoint(car??s.game.car,s.game.walker);
}
export function frontDoorPoint(c,w){
  const g=c.interaction_geometry;
  assert(g&&Number.isFinite(g.width)&&g.width>0&&g.doors?.length<=256);
  const doors=g.doors.filter(d=>d.real&&[1,2].includes(d.n)).map(d=>{
    assert([d.front,d.back,d.side].every(Number.isFinite));
    const along=(d.front+d.back)/2-.25,left=d.side*(g.width/2+.55);
    return [c.x+Math.cos(c.h)*along-Math.sin(c.h)*left,c.y+Math.sin(c.h)*along+Math.cos(c.h)*left];
  });
  assert(doors.length>0,'actual source front-door geometry absent');
  return doors.sort((a,b)=>Math.hypot(a[0]-w.x,a[1]-w.y)-Math.hypot(b[0]-w.x,b[1]-w.y))[0];
}
// Exact interaction::Vehicle::gap capsule, not a rectangle/door-distance gate.
// This proves only proximity. Ordinary E owns support, body/bag priority, door
// selection and actual admission; board() still verifies the original Hatch.
export function originalCarGap(s,car=null){
  if(!car)originalHatch(s,{occupied:false});const c=car??s.game.car,w=s.game.walker,length=c.interaction_geometry?.length;
  assert(Number.isFinite(length)&&length>0&&[c.x,c.y,c.h,w.x,w.y].every(Number.isFinite));
  const co=Math.cos(c.h),si=Math.sin(c.h),dx=w.x-c.x,dy=w.y-c.y,half=Math.min(length/2,2.3),run=length/2-half;
  const along=Math.max(-run,Math.min(run,dx*co+dy*si));
  return Math.hypot(dx-co*along,dy-si*along)-half;
}
function checkedArgs(argv){
  assert(argv.every(a=>a==='--eye-capture-check'||a==='--mission-portraits'||a==='--bag-check'||a==='--pedestrian-check'||a==='--tour-check'||a==='--fetch-check'||a==='--parked-union-check'||/^--(?:binary|data|near-traffic-cache|seed-profile|seed-slot)=.+$/.test(a)),'unsupported mission observer option');
}
// Recovery of this UI bank does not require an unrelated optional roof upgrade
// to finish. The actual current pages, sole body and image ACK still must be ready.
export function portraitRecoveryReady(s,e){
 const g=s.graphics,p=s.physics,c=s.streaming,m=s.taxi_mission?.runtime,a=s.taxi_mission?.portrait,u=p?.io?.upgrade,j=u?.pending,r=p?.r2;
 const optional=c?.pending_jobs===1&&u?.preparing===true&&!u.error&&u.wait==='primary_gpu_admission'
  &&j?.cpu_ready===true&&j.scene===false&&j.capture===false&&j.epoch===e.epoch&&j.gpu_bytes===0&&j.uploaded===0;
 return s.ready===true&&g?.ready===true&&g.initializing===false&&g.retired_callback_pending===false&&g.generation>e.generation
  &&s.game?.paused===true&&s.progress?.clock===e.clock&&!s.restoring&&s.ground_ready===true&&s.save?.busy===false
  &&c?.required_missing===0&&c.coarse_ready===c.wanted&&c.collision_ready===c.wanted&&c.fine_ready===c.wanted&&(c.pending_jobs===0||optional)
  &&p?.ready===true&&p.r2_ready===true&&!p.error&&!p.held_source_prefix&&!p.r2_consumer_wait&&p.epoch===e.epoch
  &&p.scene?.epoch===e.epoch&&p.scene.steps===e.steps&&p.scene.fault===false&&r?.active===true&&r.pending_contacts===false
  &&r.readback?.motion?.owner===e.epoch&&r.readback.motion.sequence===e.steps
  &&Array.isArray(r.body_handle)&&r.body_handle.length===e.body.length&&r.body_handle.every((v,i)=>v===e.body[i])
  &&m?.epoch===e.epoch&&m.run===e.run&&m.dialog?.active===true&&m.dialog.line===e.line&&m.current_line?.text===e.text&&m.current_line.who===e.speaker
  &&a?.ready===true&&a.pending===false&&a.error===null&&a.workers===0&&a.run===e.run&&a.line===e.line&&a.speaker===e.speaker
  &&a.credit?.decoded_cpu===0&&a.credit.queue_gpu===0;
}
const expectedChildRuns=(portraitOnly,eyeCapture)=>(portraitOnly||eyeCapture)?1:2;
export async function selfTest(){
  assert.equal(expectedChildRuns(false,true),1);assert.equal(expectedChildRuns(true,false),1);assert.equal(expectedChildRuns(false,false),2);
  checkedArgs(['--mission-portraits','--near-traffic-cache=actual-bank','--binary=actual-executable']);
  checkedArgs(['--eye-capture-check','--near-traffic-cache=actual-bank','--binary=actual-executable']);
  assert.throws(()=>checkedArgs(['--invented-portrait-mode']),/unsupported/);await contractTest();await walkTest();await footTest();await tourTest();await fetchTest();
  const i={area:'praha',bbox_wgs84:[14,50,15,51]},s={v:2,area:'praha',car:null,clock:126837,heat:0,lat:50.5,lon:14.5,heading:0,weather:{fixed:true,kind:'clear'},jobs:{done:{}}};
  assert(Math.hypot(...checkSeed(s,i))<1e-8);assert.throws(()=>checkSeed({...s,area:'ujezd'},i));assert.throws(()=>checkSeed({...s,car:{type:'hatch'}},i));
  const a={game:{car:{class:'hatch',x:0,y:0,h:0,interaction_geometry:{width:2,doors:[{n:1,real:true,side:1,front:1,back:-1},{n:2,real:true,side:-1,front:1,back:-1}]}},walker:{x:0,y:-4}},player_vehicle:{id:null,controlled:false,key:2**32+2},pause_menu:{scene_epoch:1}};
  assert.deepEqual(nearestFrontDoor(a),[-.25,-1.55]);
  const capsule={...a,game:{...a.game,car:{...a.game.car,interaction_geometry:{...a.game.car.interaction_geometry,length:3.9}},walker:{x:0,y:3.74}}};
  assert(originalCarGap(capsule)<1.8,'Source capsule is based on actual length, not width');
  assert(originalCarGap({...capsule,game:{...capsule.game,walker:{x:0,y:3.76}}})>1.8);
  const opposite={...capsule,game:{...capsule.game,walker:{x:-.2777808245,y:1.245}}};
  assert(originalCarGap(opposite)<=1.8);assert(Math.hypot(opposite.game.walker.x+.25,opposite.game.walker.y+1.55)>.6,'regression must retain opposite-door exact-goal failure');
  assert(confirmsPort(JSON.stringify({target:'sop_native::test_server',fields:{message:'native test API listening',port:12345}}),12345));
  assert(!confirmsPort(JSON.stringify({target:'sop_native::test_server',fields:{message:'another message',port:12345}}),12345));
  assert(!confirmsPort(JSON.stringify({target:'sop_native::test_server',fields:{message:'native test API listening',port:12346}}),12345));
}
export async function main(argv){
  checkedArgs(argv);
  const tour=argv.includes('--tour-check');
  const fetch=argv.includes('--fetch-check'),parkedUnion=argv.includes('--parked-union-check');assert(!parkedUnion||fetch,'parked union check uses actual Fetch lifecycle');
  const mission=fetch?fetchMission:tour?tourMission:courierMission,assertSaved=fetch?fetchSaved:tour?tourSaved:courierSaved,assertPersisted=fetch?fetchPersisted:tour?tourPersisted:courierPersisted;
  assert(!fetch||!tour&&!argv.includes('--pedestrian-check')&&!argv.includes('--bag-check'),'Fetch is a distinct ordinary activity');
  assert(!tour||!argv.includes('--pedestrian-check')&&!argv.includes('--bag-check'),'Tour is a distinct ordinary activity');
  const eyeCapture=argv.includes('--eye-capture-check');assert(!eyeCapture||!['--mission-portraits','--bag-check','--pedestrian-check','--tour-check','--fetch-check','--parked-union-check'].some(a=>argv.includes(a)),'Eye capture diagnosis is a separate bounded control path');
  const portraitOnly=argv.includes('--mission-portraits');assert(!portraitOnly||!fetch&&!tour&&!argv.includes('--pedestrian-check')&&!argv.includes('--bag-check'),'portrait review uses only the existing classic Courier briefing');
  const pedestrian=argv.includes('--pedestrian-check');assert(!pedestrian||!argv.includes('--bag-check'),'pedestrian handParcel and classic carried-box putdown are distinct scenarios');
  const option=k=>argv.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);
  assert(option('near-traffic-cache'),'--near-traffic-cache=FILE required for real shared bag/traffic consumers');
  const data=resolve(root,option('data')??'public/data/praha_now'),indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
  const seedProfile=resolve(root,option('seed-profile')??'docs/evidence/rust-map-seed/1796120036036-47364/profile'),seedSlot=option('seed-slot')??'hand:1796120040582';
  assert(/^hand:\d+$/.test(seedSlot));const seedRaw=read(path(seedProfile,seedSlot),1024*1024),seed=JSON.parse(seedRaw),initial=checkSeed(seed,index),seedHash=hash(seedRaw);
  const validator=await sourceValidator();assert(validator.upgrade(seed),'actual save.ts rejected genuine seed');
  const reference=JSON.parse(read(join(root,'public/data/ujezd_now/index.json'),4*1024*1024)),geo=proj4('EPSG:4326',projection(reference),[seed.lon,seed.lat]);
  assert(Math.hypot(geo[0]-2.7,geo[1]+184)<.003,'supply the genuine known-safe geographic foot seed, not invented coordinates');
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024));
  const near=resolve(root,option('near-traffic-cache')),nearHash=hash(read(near,32*1024*1024));
  const inputs=Object.fromEntries(['index.json','lines.json','signals.json'].map(n=>{const b=n==='index.json'?indexRaw:read(join(data,n),4*1024*1024);return[n,{bytes:b.length,sha256:hash(b)}];}));
  const sourceHashes=Object.fromEntries(['src/portraits.ts','index.html',...(portraitOnly?['courier','driver','paramedic-f','conductor','foreman','mechanic','barmaid','bouncer'].map(id=>'public/portraits/'+id+'.webp').concat(['public/skylines/hradcany.webp','public/portraits/cast.json']):[]),'src/jobs.ts','src/missions.ts','src/footCourier.ts','src/figures.ts','src/people.ts','scripts/rust-courier-smoke.mjs','scripts/rust-courier-check.mjs',...(eyeCapture?['rust/crates/sop-render/src/source_capture.rs','rust/crates/sop-native/src/native_capture_hdr.rs']:[]),'scripts/rust-tour-check.mjs','scripts/rust-tour-smoke.mjs','scripts/rust-fetch-check.mjs','scripts/rust-fetch-parked-walk.mjs','scripts/rust-fetch-smoke.mjs','scripts/rust-courier-route.mjs','scripts/rust-courier-walk.mjs','scripts/rust-foot-courier-check.mjs','scripts/rust-driving-controls.mjs','scripts/rust-taxi-route-check.mjs','scripts/rust-fixed-steps.mjs','scripts/rust-control.mjs','scripts/game-lock.mjs','scripts/rust-portable-smoke.mjs','scripts/rust-cycle-mount-smoke.mjs'].map(p=>[p,hash(read(join(root,p),1024*1024))]));
  const out=join(root,`docs/evidence/${fetch?'rust-fetch-smoke':tour?'rust-tour-smoke':pedestrian?'rust-foot-courier-smoke':'rust-courier-smoke'}`,`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});
  const profile=join(out,'profile');mkdirSync(profile);writeFileSync(path(profile,seedSlot),seedRaw,{flag:'wx'});
  const runs=[],trace=[],captures=[],directions=[],walkDirections=[];let active,last,error,passed=false,deadline,interrupted=false,evidence,saved,footCar;
  const signals=['SIGINT','SIGTERM','SIGHUP'],priorListeners=new Map(signals.map(signal=>[signal,process.listeners(signal)]));
  const lease=await checkIn('bench',`Exclusive native ${pedestrian?'pedestrian':'classic'} Courier ordinary-control correctness (not timing)`);
  // game-lock's generic signal exit would bypass owned-child cleanup/evidence.
  for(const signal of signals)for(const listener of process.listeners(signal))if(!priorListeners.get(signal).includes(listener))process.removeListener(signal,listener);
  const interrupt=()=>{interrupted=true;active?.child.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive game lock; no child launched'});lease.out();process.exit(130);}};
  for(const signal of signals)process.on(signal,interrupt);
  const bound=()=>{assert(!interrupted,'owned scenario interrupted');assert(Date.now()<deadline,'whole Courier observer deadline');assert(!active?.overflow,'native log bound');};
  async function call(command){bound();assert(active?.confirmed&&!active.exited,'only confirmed owned child may receive commands');const s=await send(command,active.port);if(s.game)last=s;return s;}
  function valid(s){bound();assert.equal(s.handling,'physical');assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'actual support unavailable');
    assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.presentation_error,null);assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    assert(s.detailed_avatar?.gpu_ready&&s.shared_lighting?.hdr_samples===4);if(parkedUnion&&s.player_vehicle?.controlled){assert(s.player_vehicle.id&&s.player_vehicle.kind===s.game.car.class,'genuine Source City owner absent');}else originalHatch(s,{occupied:false});
    if(pedestrian)assert(!s.game.driving&&!s.game.boarding.play,'pedestrian scenario unexpectedly entered a vehicle');return s;}
  function mark(label,s=last){assert(trace.length<64);trace.push({label,run:active?.number,game:s.game,progress:s.progress,taxi_mission:s.taxi_mission,cycles:s.cycles,courier_route:s.courier_route,courier_walk:s.courier_walk,player_vehicle:s.player_vehicle,graphics:s.graphics});}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  // Whole-load readiness must preserve the saved clock. The new scene's
  // traffic initializes on its first ordinary step; completed-job persistence
  // is checked without pretending that acceptance is already ready.
  async function ready(label,readyWhen=null){const until=Date.now()+90000;while(Date.now()<until){assert(!active.exited,active.log);const s=await call({op:'status'});
    assert(!s.tile_errors?.length,JSON.stringify(s.tile_errors));
    if(readyWhen?readyWhen(s):(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&!s.save.busy)){valid(s);mark(label,s);return s;}await sleep(30);
  }throw Error(`owned readiness timeout: ${label}`);}
  async function start(slot,label){bound();assert(!active);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);
    for(const [name,input] of Object.entries(inputs))assert.equal(hash(read(join(data,name),4*1024*1024)),input.sha256,'selected map input changed');
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=['--stream','--traffic','--crowd',...(tour?[]:['--cycles']),'--near-traffic-cache',near,'--source-atmosphere','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--data',data,'--assets',join(root,'public'),'--save-dir',profile,'--resume',slot,'--test-port',String(port),'--width','960','--height','640'];
    const child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
    const a=active={child,args,port,number:runs.length,exited:false,confirmed:false,log:''};runs.push(a);
    a.done=new Promise(r=>{child.once('error',e=>{a.exited=true;r({error:String(e)});});child.once('exit',(code,signal)=>{a.exited=true;a.exit={code,signal};r(a.exit);});});
    for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(a.log)+b.length>4*1024*1024){a.overflow=true;child.kill();}else a.log+=b;});
    a.timer=setTimeout(()=>{a.timeout=true;child.kill();},480000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(confirmsPort(a.log,port)){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned JSON port not confirmed');return ready(label);
  }
  async function retire(){const a=active;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'source quit/final-save timeout');const ended=await a.done;assert.equal(ended.code,0,a.log);assert(!a.timeout&&!/panicked|uncaptured GPU error/i.test(a.log));clearTimeout(a.timer);a.cleanup={exited:true,exit:ended};active=null;}
  async function shot(label,view,{yaw=0,pitch=0}={}){await call({op:'view',view});await call({op:'orbit',yaw,pitch});await step({handbrake:last.game.driving},24);
    const status=await call({op:'capture',path:join(out,`${label}.png`)}),draw=JSON.parse(read(join(out,`${label}.json`),4*1024*1024));valid(status);assert.deepEqual(draw.game,status.game,'capture is not bound to current actual actors');
    const s={...status,...draw};assert(s.capture_draw);assert.equal(s.capture_samples,acceptedRenderSamples(s));assert(read(join(out,`${label}.png`),8*1024*1024).length>1000);
    if(pedestrian&&evidence?.completed){idleFootState(s);assert.equal(s.capture_draw.carried_bag_instances,0,'completed parcel picture survived lifecycle');}
    captures.push({label,view,clock:s.progress.clock,game:s.game,mission:s.taxi_mission,draw:s.capture_draw,primary_hdr:s.capture_primary_hdr??null});mark(label,s);return s;
  }
  async function walk(point,tolerance=.25){let s=await call({op:'status'});assert(!s.game.driving&&!s.game.boarding.play);await call({op:'view',view:'eye'});
    assert(Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<25,'actual Hatch/review point not within bounded ordinary walking reach');
    let best=Infinity,stalled=0;
    for(let n=0;n<1500;){const w=s.game.walker,dx=point[0]-w.x,dy=point[1]-w.y,d=Math.hypot(dx,dy);if(d<tolerance)break;
      const count=tolerance<.25&&d<1?1:6;
      await call({op:'orbit',yaw:wrap(Math.atan2(dy,dx)-w.h),pitch:0});s=await step({throttle:d<1?.4:.7},count);n+=count;
      if(d<best-.05){best=d;stalled=0;}else stalled+=count;assert(stalled<240,'ordinary walking is obstructed');
    }s=await step({},6);assert(Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<tolerance+.15,'ordinary walk target not reached');return s;
  }
  async function board(){let s=await call({op:'interact'});assert(s.game.boarding.play?.kind==='in'||s.game.driving,'ordinary E did not select actual Hatch');
    for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n+=6)s=await step({},6);originalHatch(s);await call({op:'view',view:'third'});mark('ordinary-hatch-timed-entry',s);return s;}
  async function bagReview({carry,colour}){let s=await step({handbrake:true},30);carry(s,colour);assert(speed(s)<.1);s=await call({op:'interact'});
    for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n+=6)s=await step({},6);assert(!s.game.driving&&!s.game.boarding.play,'Source exit blocked; bag review unavailable');
    const exit=[s.game.walker.x,s.game.walker.y],c=s.game.car,w=s.game.walker,dx=w.x-c.x,dy=w.y-c.y,d=Math.hypot(dx,dy);assert(d>.1);
    const away=[w.x+dx/d*3,w.y+dy/d*3];await walk(away);s=await shot('courier-orange-back-third','third');carry(s,colour);
    assert(s.capture_draw.carried_bag_draws>0&&s.capture_draw.carried_bag_instances===1,'actual carried orange geometry was not submitted');
    s=await shot('courier-orange-back-top','overhead');carry(s,colour);
    const prior=new Set(s.cycles.contacts.bags.map(b=>b.bag_id)),dropFrom=[s.game.walker.x,s.game.walker.y],h=s.game.walker.h;
    s=await call({op:'interact'});carry(s,null);assert(!s.game.driving&&!s.game.boarding.play,'E selected vehicle instead of genuine putdown');
    const fresh=s.cycles.contacts.bags.filter(b=>!prior.has(b.bag_id)&&b.colour===colour);assert.equal(fresh.length,1,'real orange ground bag lease absent/ambiguous');const bag=fresh[0];
    assert(Math.hypot(bag.x-dropFrom[0]-.7*Math.cos(h),bag.y-dropFrom[1]-.7*Math.sin(h))<1e-6,'putdown did not use Source .7m offset');
    // The .7m Source drop is too close to frame fully from a standing eye.
    // Move the real walker back, then look at the actual authored ground-box
    // center (.17*SCALE), without changing camera height or box geometry.
    s=await walk([dropFrom[0]-Math.cos(h),dropFrom[1]-Math.sin(h)],.08);
    const reviewWalker=s.game.walker,eye=s.camera.eye,yaw=wrap(Math.atan2(bag.y-reviewWalker.y,bag.x-reviewWalker.x)-reviewWalker.h);
    const figureUnits=s.detailed_avatar?.prepared&&s.detailed_avatar.gpu_ready&&s.detailed_avatar.street_view?1:1.35;
    const pitch=Math.max(-.65,Math.min(.2,Math.atan2(bag.height+.17*figureUnits-eye[1],Math.hypot(bag.x-eye[0],bag.y+eye[2]))));
    s=await shot('courier-orange-ground-eye','eye',{yaw,pitch});assert(s.capture_draw.ground_bag_draws>0);
    assert(Math.hypot(bag.x-s.game.walker.x,bag.y-s.game.walker.y)<2,'ordinary review moved outside Source bag pickup reach');
    s=await shot('courier-orange-ground-top','overhead');
    // The photo backstep can make the real car's capsule nearer than the bag.
    // Return through ordinary walking before asking Source E to pick it up.
    s=await walk(dropFrom,.08);
    await call({op:'interact'});s=await call({op:'status'});carry(s,colour);
    assert(!s.cycles.contacts.bags.some(b=>b.bag_id===bag.bag_id),'pickup duplicated retained ground bag');await walk(exit);s=await board();
    mark('courier-ordinary-putdown-pickup-remount',s);return {performed:true,exit,away,bag,source_offset:.7};
  }
  async function reviewTourist(who,{guard}){
    let s=await call({op:'status'});originalHatch(s);assert(speed(s)<.2);guard(s);
    const body=originalHatch(s),id=JSON.stringify(who.id);
    s=await call({op:'interact'});
    for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++){s=await step({},1);guard(s);}
    assert(!s.game.driving&&!s.game.boarding.play,'Tour review requires a real ordinary exit');
    const current=state=>{const p=state.crowd.state.poses.find(p=>JSON.stringify(p.id)===id);assert(p&&!p.held&&p.state==='flee','actual waiting tourist changed/retired');return p;};
    const walking=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:[who.x,who.y],label:'tour-waiter',endpointGap:4,
      arrived:v=>{const p=current(v),w=v.game.walker;return Math.hypot(w.x-p.x,w.y-p.y)<=4;},guard:v=>{guard(v);assert.equal(originalHatch(v,{occupied:false}),body);current(v);}});
    const reviews=[];
    for(const view of ['third','overhead','eye']){
      s=await call({op:'status'});const p=current(s),w=s.game.walker,lens=s.eye_camera;guard(s);
      assert(lens&&Number.isFinite(lens.height)&&Number.isFinite(lens.ahead),'actual retained pedestrian lens unavailable');
      const ex=w.x+Math.cos(w.h)*lens.ahead,ey=w.y+Math.sin(w.h)*lens.ahead;
      const aim=view==='eye'?{yaw:wrap(Math.atan2(p.y-w.y,p.x-w.x)-w.h),pitch:Math.max(-.65,Math.min(.2,Math.atan2(p.height+.9-lens.height,Math.hypot(p.x-ex,p.y-ey))))}:{};
      s=await shot('tour-waiter-'+view,view,aim);current(s);guard(s);
      assert(s.capture_draw.simple_person_instances>0,'actual simple people bank not submitted');
      reviews.push({view,person:current(s),camera:s.camera,draw:s.capture_draw});
    }
    s=await call({op:'status'});const goal=nearestFrontDoor(s);
    const returned=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:'tour-return-hatch',endpointGap:.4,
      arrived:v=>originalCarGap(v)<=1.8,guard:v=>{guard(v);assert.equal(originalHatch(v,{occupied:false}),body);}});
    s=await board();guard(s);assert.equal(originalHatch(s),body);
    return {walking,reviews,returned,body,person:who.id,pedestrian_eye_actual:true};
  }
  function recordRoute(way){const raw=JSON.stringify(way),i=directions.length,bytes=Buffer.byteLength(raw);assert(i<512&&bytes<=2*1024*1024);
    const file=i<8?`courier-directions-${i}.json`:null;if(file)writeFileSync(join(out,file),raw,{flag:'wx'});
    const r={index:i,file,stored:file!==null,bytes,sha256:hash(raw),...routeSummary(way)};directions.push(r);return r;}
  function recordWalkRoute(way){const raw=JSON.stringify(way),i=walkDirections.length,bytes=Buffer.byteLength(raw);assert(i<2400&&bytes<=2*1024*1024);
    const file=i<4?`courier-walk-directions-${i}.json`:null;if(file)writeFileSync(join(out,file),raw,{flag:'wx'});
    const r={index:i,file,stored:file!==null,bytes,sha256:hash(raw),...routeSummary(way),nearest_path:way.nearest_path,streets:way.streets,start_access:way.start_access,start_gap:way.start_gap};walkDirections.push(r);return r;}
  async function walkingArrival({stage,goal,run,body,road_end,onStep}){
    let s=await call({op:'status'});assert.equal(originalHatch(s),body);assert(speed(s)<.1);
    const done=mission(s).progress.courier_done;
    footCar={key:body,point:[s.game.car.x,s.game.car.y],heading:s.game.car.h};
    s=await call({op:'interact'});
    for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++){
      const before=s;s=await step({},1);onStep(before,s,1);
    }
    assert(!s.game.driving&&!s.game.boarding.play,'actual road-end exit is blocked');
    const exit=[s.game.walker.x,s.game.walker.y];
    const arrived=state=>{const m=mission(state);return stage===2?m.progress.courier_done>done:m.state==='on'&&m.run===run&&m.step>stage;};
    const path=await walkSourceRoute({call,step,mark,recordWalkRoute,onStep},{goal,label:'delivery',arrived,
      guard:state=>{assert.equal(originalHatch(state,{occupied:false}),body);const m=mission(state);assert(m.id==='courier'&&m.state==='on'&&m.run===run&&m.step===stage,'Source delivery ended before ordinary foot arrival');}});
    return {road_end,exit,path,actual_car:footCar};
  }
  async function returnToActualCar(){let s=await call({op:'status'});assert(footCar&&!s.game.driving);assert.equal(originalHatch(s,{occupied:false}),footCar.key);assertPersisted(s,evidence.expected);
    await shot('courier-delivery-pedestrian-eye','eye');s=await call({op:'status'});
    const goal=nearestFrontDoor(s),path=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:'return-original-hatch',endpointGap:.4,
      arrived:state=>originalCarGap(state)<=1.8,
      guard:state=>{assert.equal(originalHatch(state,{occupied:false}),footCar.key);assertPersisted(state,evidence.expected);}});
    s=await call({op:'status'});const interaction={point:[s.game.walker.x,s.game.walker.y],source_capsule_gap:originalCarGap(s),source_reach:1.8};
    assert(interaction.source_capsule_gap<=interaction.source_reach);
    s=await board();assertPersisted(s,evidence.expected);return {path,interaction,key:footCar.key,actual_parked_point:[s.game.car.x,s.game.car.y]};
  }
  async function portraitReview({line,run,text}){
    const wait=async(published=true)=>{const until=Date.now()+30000;let s;
      do{s=await call({op:'status'});const p=s.taxi_mission?.portrait,m=mission(s);
        assert(m.dialog.active&&m.run===run&&m.dialog.line===line&&m.current_line.text===text,'actual dialog changed while artwork prepared');
        assert.equal(p?.error,null,JSON.stringify(p));
        if(p?.ready&&(!published||p.published&&p.opacity>=.999&&p.gpu?.drawn_source>0)&&p.line===line&&p.run===run&&p.speaker===m.current_line.who){assert.equal(m.dialog.portrait_ready,true);return s;}
        await sleep(50);
      }while(Date.now()<until);throw Error('actual mission portrait GPU/ACK readiness timeout: '+JSON.stringify(s?.taxi_mission?.portrait));};
    let s=await wait();mark('mission-portrait-actual-ready-'+line,s);
    if(line===1){const before={clock:s.progress.clock,game:structuredClone(s.game),text,run,line};
      await call({op:'pause_menu',action:'toggle'});s=await step({throttle:1},60);assert(s.game.paused);assert.equal(s.progress.clock,before.clock);
      const generation=s.graphics.generation,recovery={generation,epoch:s.physics.epoch,steps:s.physics.scene.steps,body:structuredClone(s.physics.r2.body_handle),clock:s.progress.clock,run,line,text,speaker:mission(s).current_line.who};await call({op:'gpu_destroy'});s=await ready('mission-portrait-paused-gpu-recreated',state=>portraitRecoveryReady(state,recovery));assert(s.graphics.generation>generation);
      s=await wait(false);assert(s.game.paused);assert.equal(s.progress.clock,before.clock);assert.equal(mission(s).current_line.text,text);
      assert.deepEqual(s.game.car,before.game.car,'portrait recovery changed actual car');
      await call({op:'pause_menu',action:'close'});s=await wait();mark('mission-portrait-recovery-same-dialog',s);
      await shot('mission-portrait-recovered-eye','eye');s=await shot('mission-portrait-recovered-top','overhead');
    }
    return s;
  }
  async function save(){let s=await call({op:'status'}),until=Date.now()+15000;while(s.save.busy&&Date.now()<until){await sleep(30);s=await call({op:'status'});}assert(!s.save.busy);
    const before=s.save.completed;await call({op:'save'});until=Date.now()+15000;do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>before)break;await sleep(30);}while(Date.now()<until);
    assert(!s.save.busy&&s.save.completed>before);assert(/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!==seedSlot);
    const raw=read(path(profile,s.save.last_slot),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data,'actual source validator rejected native F5');
    if(pedestrian){assert.equal(data.car,null);idleFootState(s);const xy=proj4('EPSG:4326',projection(index),[data.lon,data.lat]),w=s.game.walker;
      assert(Math.hypot(xy[0]-w.x,xy[1]-w.y)<.003,'foot source save changed actual geography');assert(Math.abs(wrap((90-data.heading)*Math.PI/180-w.h))<1e-8,'foot source save changed actual heading');
    }else assert.equal(data.car?.type,parkedUnion?s.game.car.class:'hatch');assertSaved(data,evidence.expected);assertPersisted(s,evidence.expected);
    assert(!('mission_portrait' in data)&&!('dialog_portrait' in data),'portrait leaked into Source save');assert.equal(data.clock,s.progress.clock);mark('courier-source-f5',s);return {slot:s.save.last_slot,data,sha256:hash(raw)};
  }
  async function menuLoad(){let s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
    const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');assert(s.saved_games.state.entries<=64);
    for(let i=0;i<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;i++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);
    const epoch=s.pause_menu.scene_epoch;await call({op:'saved_games',action:'activate'});s=await call({op:'status'});assert(s.saved_games.state.confirming&&!s.restoring);await call({op:'saved_games',action:'activate'});s=await ready('courier-menu-reloaded');assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(s.progress.clock,saved.data.clock);assert.equal(hash(read(path(profile,'auto'),1024*1024)),saved.sha256);assertPersisted(s,evidence.expected);if(pedestrian)idleFootState(s);return s;
  }
  try{
    await lease.take();deadline=Date.now()+600000;
    let s=await start(seedSlot,'genuine-cold-foot');assert.equal(s.progress.clock,seed.clock);assert(!s.game.driving&&!s.game.boarding.play);
    assert(Math.hypot(s.game.walker.x-initial[0],s.game.walker.y-initial[1])<.003,'genuine seed geography changed');
    if(pedestrian){await shot('pedestrian-courier-cold-eye','eye');evidence=await observeFootCourier({call,step,shot,mark,recordWalkRoute});}
    else{const door=nearestFrontDoor(s);mark('actual-original-hatch-door',s);await walk(door);await board();await step({handbrake:true},6);
      evidence=eyeCapture?await observeOriginalHdr({call,shot,readSetting:name=>{const p=join(profile,`kv-${Buffer.from(name).toString('hex')}.json`);return existsSync(p)?read(p,65536).toString('utf8'):null;}}):fetch?await observeFetch({call,step,shot,mark,recordRoute,recordWalkRoute,nearestFrontDoor,originalCarGap,parkedUnion:argv.includes('--parked-union-check')}):tour?await observeTour({call,step,shot,mark,recordRoute,reviewTourist,index}):await observeCourier({call,step,shot,mark,recordRoute,walkingArrival,bagReview:argv.includes('--bag-check')?bagReview:undefined,portraitReview:portraitOnly?portraitReview:undefined,portraitOnly});}
    if(eyeCapture){assert(evidence.capture_completed&&!evidence.completed);await retire();passed=true;}else if(portraitOnly){
      assert(evidence.briefing_completed&&!evidence.completed);await retire();
      const raw=read(path(profile,'auto'),1024*1024),data=validator.upgrade(JSON.parse(raw));assert(data,'ordinary quit Source save rejected');
      assert.equal(data.money,evidence.before.money);assert.equal(data.jobs.done.courier??0,evidence.before.progress.courier_done);
      assert.equal(data.jobs.failed,evidence.before.progress.failed);assert.equal(data.jobs.earned,evidence.before.progress.earned);
      for(const field of ['dialog','mission_portrait','dialog_portrait'])assert(!Object.hasOwn(data,field),'transient illustration/dialog leaked into Source save');
      saved={slot:'auto',sha256:hash(raw),scope:'ordinary_quit_after_actual_briefing'};passed=true;
    }else{
    if(footCar)evidence.return_to_car=await returnToActualCar();
    s=await call({op:'pause_menu',action:'toggle'});const held={clock:s.progress.clock,car:s.game.car,progress:mission(s).progress};s=await step({throttle:1},120);assert.deepEqual({clock:s.progress.clock,car:s.game.car,progress:mission(s).progress},held,'pause advanced clock/body/reward');await call({op:'pause_menu',action:'close'});
    saved=await save();s=await menuLoad();const generation=s.graphics.generation,clock=s.progress.clock;await call({op:'gpu_destroy'});s=await ready('courier-device-recreated');assert(s.graphics.generation>generation&&s.graphics.last_fault.callback.reason==='Destroyed');assert.equal(s.progress.clock,clock);assertPersisted(s,evidence.expected);await shot('courier-device-recreated-third','third');await retire();
    s=await start(saved.slot,'courier-fresh-source-resume');assert.equal(s.progress.clock,saved.data.clock);assertPersisted(s,evidence.expected);
    // Original Hatch saves can legitimately resume through timed boarding.
    if(pedestrian){assert(!s.game.driving&&!s.game.boarding.play);idleFootState(s);}
    else{for(let n=0;n<420&&s.game.boarding.play;n+=6)s=await step({},6);if(parkedUnion){assert(s.game.driving&&s.player_vehicle.controlled&&s.game.car.class===saved.data.car.type);}else originalHatch(s);}
    await shot('courier-fresh-third','third');await shot('courier-fresh-eye','eye');await shot('courier-fresh-top','overhead');
    if(pedestrian||fetch){const epoch=last.pause_menu.scene_epoch;await call({op:'reset'});s=await ready('mission-ordinary-R-reset');assert(s.pause_menu.scene_epoch>epoch);assertPersisted(s,evidence.expected);if(pedestrian)idleFootState(s);
      s=await step({},1);assertPersisted(s,evidence.expected);if(pedestrian)idleFootState(s);evidence.reset={epoch_before:epoch,epoch_after:s.pause_menu.scene_epoch,ordinary_step:true};mark('mission-reset-no-replay',s);}
    await retire();passed=true;
    }
  }catch(e){error=e;}
  finally{
    try{
      for(const a of runs)clearTimeout(a.timer);
      if(active&&!active.exited){if(active.confirmed)try{await send({op:'shutdown'},active.port);}catch{}await Promise.race([active.done,sleep(3000)]);if(!active.exited){active.child.kill();await Promise.race([active.done,sleep(3000)]);}}
      for(const a of runs)if(a.exited)a.cleanup??={exited:true,exit:a.exit??null};
      try{assert.equal(hash(read(path(seedProfile,seedSlot),1024*1024)),seedHash);assert.equal(hash(read(path(profile,seedSlot),1024*1024)),seedHash);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);if(saved)assert.equal(hash(read(path(profile,saved.slot),1024*1024)),saved.sha256);
        for(const [p,h] of Object.entries(sourceHashes))assert.equal(hash(read(join(root,p),1024*1024)),h,'observer/source file changed');
        for(const [p,b] of Object.entries(inputs))assert.equal(hash(read(join(data,p),4*1024*1024)),b.sha256,'map input changed');
      }catch(e){error??=e;passed=false;}
      passed=passed&&!error&&!interrupted&&runs.length===expectedChildRuns(portraitOnly,eyeCapture)&&runs.every(a=>a.exited);
      for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace});
      json(join(out,'result.json'),{passed,classic_courier:!eyeCapture&&!portraitOnly&&!pedestrian&&!tour&&!fetch,original_hatch_hdr_capture:eyeCapture,mission_portrait_briefing:portraitOnly,existing_car_fetch:fetch,sightseeing_tour:tour,pedestrian_courier:pedestrian,pedestrian_recipe_qualified:pedestrian&&evidence?.recipe==='pedestrian'&&!!evidence.completed,completed:!!evidence?.completed,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,patched_seed_fields:[],binary,binary_sha256:binaryHash,data,data_inputs:inputs,index_sha256:hash(indexRaw),projection:projection(index),initial_local:initial,near_cache:near,near_sha256:nearHash,
        source_hashes:sourceHashes,save_source_sha256:validator.sha256,
        courier:tour||fetch?undefined:evidence,tour:tour?evidence:undefined,fetch:fetch?evidence:undefined,directions,walk_directions:walkDirections,saved,fixed_steps:fixed.stats,captures,trace,runs:runs.map(a=>({number:a.number,pid:a.child.pid,args:a.args,cleanup:a.cleanup??null,timeout:!!a.timeout})),error:error?.stack??null});
    }finally{for(const signal of signals)process.removeListener(signal,interrupt);lease.out();}
  }
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`Passed actual ${eyeCapture?'Original Hatch HDR capture diagnosis':fetch?'existing-car Fetch':tour?'sightseeing Tour':pedestrian?'pedestrian Courier':'classic Courier'} observer: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){assert.equal(process.argv.length,3);await selfTest();console.log('Courier source/status/route CPU self-check passed (no game/device).');}else await main(process.argv.slice(2));}
