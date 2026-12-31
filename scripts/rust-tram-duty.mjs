// Real line 9 relief. --pilot or --route relocates only the isolated foot save to Anděl. Requires a native build, a matching bank and an ordinary Újezd foot save.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {spawn} from 'node:child_process';
import {writeFileSync,mkdirSync,copyFileSync,readFileSync,appendFileSync,statfsSync,createReadStream} from 'node:fs';
import {createServer} from 'node:net';
import {join,resolve,basename} from 'node:path';
import {setTimeout as sleep} from 'node:timers/promises';
import proj4 from 'proj4';
import {schedule,dutySession} from './rust-tram-line9.mjs';
import {pilotDigest} from './rust-tram-series.mjs';
import {lineClearance} from './rust-tram-clearance.mjs';
import {stationaryProbes,trafficHolds} from './rust-tram-lookout.mjs';
import {tramCityArgs} from './rust-tram-play.mjs';
import {drivePilot} from './rust-tram-pilot-drive.mjs';
import {frameReport,livePilot,readLiveFrames} from './rust-tram-live.mjs';
import {checkIn} from './game-lock.mjs';
import {command as send} from './rust-control.mjs';
import {fixedStepper,validateReadinessFaults} from './rust-fixed-steps.mjs';
import {auditRun,nativeTestArgs,sync,comparison,observationCache,drivingClock} from './rust-tram-run.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {observeTram,passenger} from './rust-tram-passenger-check.mjs';

async function relief({call,step,shot,id,before,out,stops,limits,track}){
 const key=key=>call({op:'tram',key});
 const prior=await shot('boarding','eye');
 const check=s=>{
   const a=passenger(s,id),r=s.trams.runtime;
   assert(r.driving&&r.manual.duty);
   assert.equal(r.takeovers,0);
   assert.equal(s.progress.money,before);
   assert.equal(s.police.heat,prior.police.heat);
   assert.equal(s.police.body_presence.original,prior.police.body_presence.original);
   return a;
 };
 // Take the labelled passenger-card action with the real pointer on
 // desk runs. The long service still exercises the keyboard J path.
 let s;
 if(deskOnly){
   const rect=prior.pointer_ui.tram_duty;
   assert(rect,'missing duty offer at the current doorway');
   const [l,t,r,b]=rect;
   await call({op:'pointer',kind:'move',x:(l+r)/2,y:(t+b)/2});
   const down=await call({op:'pointer',kind:'press'});
   assert(down.pointer_consumed,'duty press not consumed');
   s=await call({op:'pointer',kind:'release'});
   assert.equal(s.pointer_ui.tram_duty,null);
 }else s=await key('duty');
 // The input reply can precede the first fixed-step physics publication
 // for the new driver. Require the exact same actor and position before
 // and after it and the full rigid-frame check on the next tick.
 const beforeActor=passenger(prior,id);
 assert(s.trams.runtime.driving && s.trams.runtime.manual?.duty);
 assert.equal(s.trams.runtime.vehicle,id);
 assert.equal(s.trams.runtime.actors.find(a=>a.id===id)?.station,beforeActor.station);
 if(s.physics?.r2_requested && (!s.physics.r2_ready || !s.physics.r2?.active ||
      !Number.isFinite(s.trams.runtime.physics?.clock))){
   console.log('Relief command before rigid frame',s.physics.r2_ready,s.physics.r2?.active,s.trams.runtime.physics?.clock);
   validateReadinessFaults(s);
   writeFileSync(join(out,'relief-input.json'),JSON.stringify(s));
   s=await step({},1);
 }
 const start=check(s).station;
 assert.equal(start,beforeActor.station);
 s=await shot('cab','eye');
 check(s);
 if(wetNight){
   assert(s.progress.weather.conditions.rain>.9);
   assert(s.progress.clock%86400>=20*3600);
 }
 if(pilot)return drivePilot({call,step,shot,id,s,check,passenger,out,stops,limits,track,deskOnly,routeOnly,wetNight});
 await key('doors');
 s=await step({},60);
 check(s);
 assert(s.trams.runtime.manual.locked);
 check(await shot('platform','third'));
 await key('doors');
 s=await step({throttle:1},90);
 assert.equal(check(s).station,start);
 assert(s.trams.runtime.manual.duty.warning>0);
 check(await shot('warning','eye'));
 for(let i=0;s.trams.runtime.manual.locked&&i<60;i++)s=await step({},30);
 assert(!s.trams.runtime.manual.locked);
 assert.equal(s.trams.runtime.manual.duty.served,1);
 assert(s.trams.runtime.passengers.off>0);
 check(await shot('closed','overhead'));
 for(let i=0;i<20&&check(s).station-start<18;i++)s=await step({throttle:1},60);
 assert(check(s).station-start>10);
 check(await shot('moving','eye'));
 check(await key('interact')); // No handover between stops.
 for(let i=0;i<20&&check(s).speed>0;i++)s=await step({throttle:-1},60);
 assert.equal(check(s).speed,0);
 console.log('Line 9 relief passed',id,check(s).station-start);
 if(!process.argv.includes('--next-stop'))return;
 // Extend the check to the next booked platform. Read only the timetable
 // marker and the ordinary actor state. Drive through standard inputs.
 const lines=JSON.parse(readFileSync(resolve(bank,'praha_now/lines.json'))).lines;
 const line=lines.find(l=>l.ref==='9');
 const [station,name]=line.stops.find(([at])=>at>check(s).station+15.55);
 assert.equal(name,'Národní divadlo');
 let lastWait=null;
 for(let i=0;i<800;i++){
   const a=passenger(s,id),gap=station-a.station-15.55;
   const {grade,handle,acceleration}=s.trams.runtime.manual.t15;
   appendFileSync(join(out,'drive.jsonl'),JSON.stringify({time:s.progress.clock,station:a.station,gap,speed:a.speed,grade,handle,acceleration,waiting:a.wait_for})+'\n');
   if(a.wait_for!==lastWait||i%100===0)console.log({gap,speed:a.speed,grade,waiting:a.wait_for});
   lastWait=a.wait_for;
   if(gap<=8&&a.speed===0)break;
   assert(gap>=-9,'missed the booked platform');
   const limit=line.speed.findLast(([at])=>at<=a.station+15.55)[1]/3.6;
   const target=Math.min(8,limit-.5,Math.sqrt(Math.max(0,1.5*(gap-3))));
   const throttle=a.speed>target+.15||gap<=3?-1:a.speed<target-.4?1:0;
   s=await step({throttle},a.wait_for&&a.speed===0?90:gap<50?12:30);
 }
 const stopped=passenger(s,id);
 if(Math.abs(station-stopped.station-15.55)>9)await shot('approach-blocked','eye');
 assert.equal(stopped.speed,0);
 assert(Math.abs(station-stopped.station-15.55)<=9);
 await shot('next-stop','eye');
 s=await key('interact');
 for(let i=0;s.trams.runtime.active&&i<30;i++)s=await step({},6);
 assert(!s.trams.runtime.active);
 const returned=s.trams.runtime.actors.filter(a=>a.id===id);
 assert.equal(returned.length,1);
 assert(!returned[0].rider);
 assert.equal(s.trams.runtime.takeovers,0);
 await shot('handover','eye');
 console.log('Handed back',id,name);
}

const root=resolve(import.meta.dirname,'..');
const pilot_sha256=pilotDigest();
const deskOnly=process.argv.includes('--desk');
const hd=process.argv.includes('--hd');
const wetNight=process.argv.includes('--wet-night');
const afternoon=process.argv.includes('--afternoon');
const sun=process.argv.includes('--summer-light');
assert(!sun || (deskOnly&&!wetNight),'--summer-light requires --desk without --wet-night');
const clean=process.argv.includes('--clean');
const decisions=process.argv.includes('--decisions');
const card=process.argv.find(a=>a.startsWith('--line9='));
assert(!afternoon||card&&!wetNight,'--afternoon selects a dry line 9 working at 16:30');
const probe=process.argv.find(a=>a.startsWith('--menu-check='));
const menuCheck=probe?.slice('--menu-check='.length);
const live=process.argv.includes('--live-pilot');
const routeOnly=live||process.argv.includes('--route')||!!card&&!deskOnly;
assert(!wetNight || deskOnly || routeOnly,'--wet-night requires --desk or --route');
assert(!(routeOnly&&(deskOnly||process.argv.includes('--pilot'))),'--route already exercises the full drive, omit --desk and --pilot');
const pilot=routeOnly||deskOnly||process.argv.includes('--pilot');
const stills=process.argv.find(a=>a.startsWith('--stills='));
if(stills)assert(/^--stills=[a-zA-Z0-9-]+(,[a-zA-Z0-9-]+)*$/.test(stills),'provide a comma-separated list of shot labels');
const direction=card?.slice('--line9='.length);
const early=process.argv.includes('--early');
const miss=process.argv.includes('--miss');
assert(!miss||card&&!early&&!wetNight,'--miss requires a separate daytime line 9 working');
const again=process.argv.includes('--again');
const prior=process.argv.find(a=>a.startsWith('--prior='));
assert(!probe||card&&['live','unavailable'].includes(menuCheck)&&!deskOnly&&!early&&!miss&&!again,
  '--menu-check=live or unavailable requires a separate --line9 launch');
assert(!card||['out','back'].includes(direction),'--line9=out or --line9=back');
assert(!card||!sun&&!process.argv.includes('--pilot'),'line 9 uses the menu time and starting platform');
assert(!card||!clean||deskOnly,'keep the duty card visible on a line 9 drive');
assert(!card||!deskOnly||!miss&&!early,'the menu desk exercise includes the first exchange and handover');
assert(card||!early&&!again&&!prior,'--early, --again and --prior require --line9');
const city=live||!!card||process.argv.includes('--city');
const graphics=process.argv.find(a=>a.startsWith('--graphics='));
if(graphics)assert(/^--graphics=(auto|medium|high|ultra)$/.test(graphics),'unsupported duty graphics preset');
const headless=process.argv.includes('--headless');
const record=process.argv.includes('--record');
const replay=process.argv.find(a=>a.startsWith('--replay='));
const pair=process.argv.includes('--compare');
if(pair)assert(!record&&!headless&&!replay,'--compare starts both processes itself');
const parity=!!(record||replay||pair);
const reportObstruction=process.argv.includes('--report-obstruction');
assert(!reportObstruction || card&&!parity&&!early&&!miss&&!deskOnly&&!menuCheck,
  '--report-obstruction needs a separate line 9 working');
const witness=process.argv.find(a=>a.startsWith('--witness='));
if(witness)assert(parity&&/^--witness=\d{1,8}$/.test(witness),'--witness=NUMBER needs a record or replay');
const observeOnly=headless||parity;
assert(!live||!card&&!observeOnly&&!stills&&!clean&&!decisions,'--live-pilot needs a foot save and normal window');
if(observeOnly){
 assert(card&&!menuCheck&&!deskOnly&&!stills&&!clean,'use a line 9 working without stills, menu checks or desk inspection');
 assert(!record||!replay,'record and replay are separate runs');
 if(replay)assert(/^--replay=\d{13}-\d+$/.test(replay),'replay needs the id of a recorded run');
 if(parity)assert(graphics&&graphics!=='--graphics=auto','fix the graphics preset for both sides of the comparison');
}
const argsOnly=process.argv.slice(2).filter(a=>a!==replay&&a!==witness&&a!==probe&&a!==graphics&&a!==stills&&a!==card&&a!==prior&&!['--live-pilot','--headless','--record','--compare','--city','--early','--miss','--again','--summer-light','--hd','--decisions','--clean','--wet-night','--afternoon','--report-obstruction','--next-stop','--pilot','--route','--desk'].includes(a));
const [bank,seed,bin]=card?[argsOnly[0],null,argsOnly[1]]:argsOnly;
if(!bank||!seed&&!card)throw Error('Usage: node scripts/rust-tram-duty.mjs BANK (FOOT_SAVE | --line9=out|back) [EXE] [--city] [--headless] [--compare|--record|--replay=RUN_ID] [--witness=NUMBER] [--early|--miss|--menu-check=live|unavailable] [--again] [--next-stop|--pilot|--route|--live-pilot|--desk] [--hd] [--graphics=auto|medium|high|ultra] [--decisions] [--clean] [--wet-night|--afternoon|--summer-light] [--report-obstruction] [--stills=cab,over-seat,...]');
const sourceSlot=seed?Buffer.from(basename(seed).slice(3,-5),'hex').toString().replace(/^save:/,''):null;
const slot=sourceSlot==='auto'?'hand:'+JSON.parse(readFileSync(seed)).at:sourceSlot;
assert(card||/^hand:\d+$/.test(slot));
// A paired benchmark holds one game-lock lease through two successive
// native processes. No scene, state, profile, port or pilot is reused.
const observations=pair?observationCache():null;
let lease;
try{
  const first=await run(headless,replay?.slice(9));
  if(pair){
    const second=await run(true,basename(first.out));
    const measured=comparison(first.driving,second.driving);
    writeFileSync(join(second.out,'comparison.json'),JSON.stringify(measured,null,2)+'\n');
    console.log('Matched driving interval',JSON.stringify(measured));
  }
}finally{
  lease?.out();
}

async function run(headless,from){
const out=join(root,'docs/evidence/tram-duty',Date.now()+'-'+process.pid);
const profile=join(out,'profile');
mkdirSync(profile,{recursive:true});
const dest=join(profile,'kv-'+Buffer.from('save:'+(slot??'auto')).toString('hex')+'.json');
const timetable=card||pilot?readFileSync(resolve(bank,'praha_now','lines.json')):null;
const loaded=timetable?{
  bank:basename(resolve(bank)),lines_sha256:createHash('sha256').update(timetable).digest('hex'),
}:null;
const network=timetable?JSON.parse(timetable).lines:null;
let platform,stops,limits,track,working;
if(card){
 // The optional prior slot is observed for preservation only. No resume,
 // start coordinates, test time, traffic placement or actor injection.
 if(prior)copyFileSync(prior.slice('--prior='.length),dest);
 const line=network.find(l=>l.ref==='9');
 working={...schedule(line,direction),miss,network,afternoon,reportObstruction};
 ({stops}=working);
 limits=line.speed;
 track=line.pts;
 if(!menuCheck&&!early&&!deskOnly)working.clearance=lineClearance(resolve(bank,'praha_now'),track,stops);
}else if(pilot){
 const ujezd=deskOnly&&!process.argv.includes('--pilot');
 const data=resolve(bank,'praha_now');
 const line=network.find(l=>l.ref==='9');
 const start=line.stops.findIndex(([,name])=>name==='Anděl');
 stops=line.stops.slice(start,start+6);
 limits=line.speed;
 track=line.pts;
 assert.deepEqual(stops.map(a=>a[1]),['Anděl','Arbesovo náměstí','Švandovo divadlo','Újezd','Národní divadlo','Národní třída']);
 if(ujezd)stops=stops.slice(3,4);
 const [station,name,letter]=stops[0];
 const [west,south,east,north]=JSON.parse(readFileSync(join(data,'index.json'))).bbox_wgs84;
 const projection='+proj=tmerc +lat_0='+(south+north)/2+' +lon_0='+(west+east)/2+' +k=1 +ellps=WGS84 +units=m +x_0=0 +y_0=0';
 // Start the isolated player on the platform at a measured boarding
 // position. Leave the live vehicle, timetable and pedestrian flow intact.
 const point=ujezd?[-4360.46,2317.59]:[-4451.65,1366.08];
 const [lon,lat]=proj4(projection,'EPSG:4326',point);
 const startOnFoot={...JSON.parse(readFileSync(seed)),lon,lat,street:null};
 if(wetNight){
   // Weather acceptance is deliberately separate from an ordinary run.
   startOnFoot.clock=Math.floor(startOnFoot.clock/86400)*86400+20*3600+35*60;
   startOnFoot.weather={kind:'rain',fixed:true};
 }
 if(sun){
   // Morning sun from the right for the seat, tread and the blind.
   startOnFoot.season=172;
   startOnFoot.clock=Math.floor(startOnFoot.clock/86400)*86400+7*3600;
   startOnFoot.weather={kind:'clear',fixed:true};
 }
 writeFileSync(dest,JSON.stringify(startOnFoot));
 platform={station,name,letter,point};
}else copyFileSync(seed,dest);
console.log(out);
if(!lease){
  lease=await checkIn('bench',pair?'Compare native and headless line 9 to '+stops.at(-1)[1]:menuCheck?'Native 15T real time menu '+menuCheck:card&&deskOnly?'Native 15T controls from the duty roster':card?(headless?'Headless ':'Native ')+'line 9 menu to '+stops.at(-1)[1]:routeOnly?'Native line 9 Anděl – Národní třída':'Native line 9 service and 15T cab');
  await lease.take();
}
let child,done,timer,unchanged,report,readClock,assistance,log='',connected=false,failedLog=false;
const holds=card&&!early&&!miss&&!deskOnly&&!menuCheck?trafficHolds():null;
const executable=resolve(bin??join(root,'.night/sop-native.exe'));
let binary_sha256;
// A failed physics step can close the control port. Keep a short
// history from successful replies. Never replay a gameplay command.
const roadObjects=[];
let seenClock=-Infinity;
let remaining=(decisions?8:4)*1024*1024;
const tail=[];
let tailBytes=0;
const stop=()=>child?.kill();
try{
 if(holds||live){
   // Identify a repeatable service series even when the local binary is
   // rebuilt under the same name. Keep hashing outside the drive clock.
   const digest=createHash('sha256');
   for await(const chunk of createReadStream(executable))digest.update(chunk);
   binary_sha256=digest.digest('hex');
 }
 const server=createServer();
 await new Promise((ok,fail)=>server.once('error',fail).listen(0,'127.0.0.1',ok));
 const {port}=server.address();
 await new Promise(ok=>server.close(ok));
 const args=tramCityArgs({bank,profile,city,slot:card?null:slot});
 if(live){
   args.push('--metrics-out',join(out,'frames.json'),'--profile-drive-telemetry',
     '--profile-population-time-ms',String(JSON.parse(readFileSync(dest)).at));
 }else args.push('--mute');
 args.push('--test-port',String(port),'--width',hd?'1920':'1280','--height',hd?'1200':'800');
 const missing=menuCheck==='unavailable'?join(out,'uninstalled-tram-cache.bin'):null;
 if(missing){
   const key=args.indexOf('--tram-model-cache');
   assert(key>=0);
   args[key+1]=missing; // Only this process points at a missing file. Never move a bank.
 }
 if(!menuCheck&&!live){
   args.push(...nativeTestArgs({city,headless,parity}));
 }
 // The scripted 5 Hz observer can lead Auto to reduce detail. For a cab
 // comparison use the same session-only preset switch as the native game.
 const processAt=performance.now();
 if(graphics)args.push(graphics);
 child=spawn(executable,args,{cwd:root,windowsHide:true,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,sop_physics=warn,wgpu_core=warn,wgpu_hal=warn'+(decisions?',sop_native::tram_lookout=debug':'')}});
 done=new Promise(ok=>child.once('close',(code,signal)=>{
   if(!child.killed && (signal||code!==0)){
     const note='native exited '+(signal??('0x'+(code>>>0).toString(16)));
     console.error(note);
     appendFileSync(join(out,'run.log'),note+'\n');
   }
   ok(code);
 }));
 child.once('error',e=>console.error(e));
 for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{
   // A long shift can outlive the frame log budget. Keep its opening,
   // scan every chunk for faults, and save the last 1 MiB if it fills.
   const incoming=b.toString();
   failedLog||=/panicked|uncaptured GPU error/i.test(log.slice(-64)+incoming);
   log=(connected?log.slice(-4096):log.slice(-262144))+incoming;
   if(remaining>=b.length){
     remaining-=b.length;
     appendFileSync(join(out,'run.log'),b);
   }else{
     remaining=0;
     tail.push(b);
     tailBytes+=b.length;
     while(tailBytes>1048576 && tail.length>1)tailBytes-=tail.shift().length;
   }
 });
 timer=setTimeout(stop,live?50*60_000:menuCheck?300000:card&&!early&&!miss?4*3600000:pilot?1500000:600000);
 process.on('SIGINT',stop);
 const until=Date.now()+90000;
 while(!confirmsPort(log,port)){assert(child.exitCode===null&&Date.now()<until,log.slice(-1500));await sleep(50);}
 connected=true;
 const audit=parity?auditRun({out,from,observations,witness:witness?Number(witness.slice(10)):null,scenario:{
   bank:basename(resolve(bank)),direction,early,miss,again,wetNight,...(afternoon?{afternoon}:{}),graphics,hd,
   prior:prior?createHash('sha256').update(readFileSync(dest)).digest('hex'):null,
   timetable:createHash('sha256').update(readFileSync(resolve(bank,'praha_now','lines.json'))).digest('hex'),
 }}):null;
 let requests=0,lastFrames=0;
 const native=async cmd=>{
   assert(child.exitCode===null&&!child.killed);
   const s=await send(cmd,port);
   requests++;
   if(decisions && holds && !parity && Number.isFinite(s.progress?.clock)){
     seenClock=s.progress.clock;
     const p=s.physics;
     if(p?.traffic_sign_posts && seenClock-(roadObjects.at(-1)?.clock??-Infinity)>=6){
       const props={};
       for(const kind of ['benches','boards','lamp_posts','traffic_sign_posts','wire_poles']){
         props[kind]=(p[kind]?.active??[]).filter(v=>v.detached);
       }
       props.bins=(p.poses??[]).filter(v=>v.detached);
       roadObjects.push({clock:seenClock,props});
       // A free fall reaches the contact sweep limit after about 29 s.
       // Retain a minute so the last grounded poses survive the failure.
       if(roadObjects.length>11)roadObjects.shift();
     }
   }
   if(s.game){
     assert.equal(s.headless===true,headless,'native presentation mode');
     lastFrames=s.frames;
     if(headless)assert.equal(lastFrames,0,'headless mode presented a frame');
   }
   return s;
 };
 // Read status at a photo marker without sending a capture or advancing
 // the clock. Views and pointer commands still take the ordinary path.
 const call=cmd=>{
   const action=observeOnly&&cmd.op==='capture'?{op:'status'}:cmd;
   return audit?audit.next(action,native):native(action);
 };
 // Match publication cadence on the two replay runs. Long batches can
 // otherwise yield at different wall-time budgets on the two devices.
 const runner=fixedStepper({call:native,validate:validateReadinessFaults,fast:true,
   maxBatch:parity?sync.batch:120});
 // Preserve one small readiness witness if a world query is repeatedly
 // deferred. Neither retry a game command nor extend the idle timeout.
 let stalledAt=0,lastWrite=0;
 const onReply=s=>{
   audit?.receipt(s);
   assistance=s.trams?.runtime?.trip?.assistance??assistance;
   if(s.batch?.completed || !['ground','preparing'].includes(s.batch?.reason)){stalledAt=0;return;}
   const now=Date.now();
   if(!stalledAt)stalledAt=now;
   if(now-stalledAt<1800 || now-lastWrite<3000)return;
   lastWrite=now;
   const r=s.trams?.runtime,p=s.physics;
   const witness={
     clock:s.progress?.clock,delay_ms:now-stalledAt,reason:s.batch?.reason,streaming:s.streaming,
     ground:s.ground_ready,position:s.game?.walker,stage:r?.trip?.phase,halt:r?.trip?.halt,
     vehicle:r?.actors?.find(a=>a.rider),hold:r?.physics?.hold,waiting_at:r?.physics?.waiting_at,
     consumer:p?.r2_consumer_wait,trunk:p?.r2_unsupported_trunk,region:p?.source_consumer_support,
     upgrade:p?.io?.upgrade?.wait,admission:p?.io?.cpu_admission,world:p?.world_ready,
     trams:s.trams?.hold,pictures:r?.pictures?.missing,
     city:s.metro_trip?.interior?.city_waits,motion:s.motion?.held,
     traffic:{pending:s.traffic?.state?.pending,reason:s.traffic?.state?.held_reason,
       actors:s.traffic?.state?.held_actors},
     prefix:p?.held_source_prefix,floor:p?.person_floor,vehicle_support:p?.finite_vehicle_support,
     support:p?.support_unready,ready:p?.r2_ready,
     fixtures:{bench:p?.bench_wait,bin:p?.bin_support_wait,lamp:p?.lamp_posts_wait,
       lamp_error:s.street_lamps?.posts?.error,lamp_source:s.street_lamps?.source_error,
       ...(p?.lamp_posts_wait?{lamps:{
         source_wait:s.street_lamps?.posts?.source_wait,
         retained:p.lamp_posts?.active?.map(({source,centre,detached,sleeping})=>({
           origin:source?.origin,centre,detached,sleeping
         }))
       }}:{}),
       sign:p?.traffic_sign_posts_wait,wire:p?.wire_poles_wait}
   };
   writeFileSync(join(out,'readiness.json'),JSON.stringify(witness,null,2)+'\n');
 };
 const step=card?(input,count,betweenStops=false)=>{
   const run=c=>runner.step(c.input,c.count,{onReply,
     briefTramDrive:betweenStops&&headless&&!parity&&!deskOnly&&
       !(decisions&&holds&&seenClock-(roadObjects.at(-1)?.clock??-Infinity)>=6)});
   const controls={op:'step',input,count};
   return audit?audit.next(controls,run):run(controls);
 }:runner.step;
 if(!card){
  for(;;){
    const s=validateReadinessFaults(await call({op:'status'}));
    if(s.ready&&s.graphics?.ready&&s.police.gpu_ready&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&!s.streaming.required_missing&&!s.save.busy&&s.trams.ready&&s.trams.render)break;
    assert(Date.now()<until,'readiness timeout');
    await sleep(50);
  }
 }
 // Keep all assertions, capture calls and refreshes in compact runs. Each
 // capture produces a PNG and an adjacent JSON dump of the whole world.
 // Only reuse a scratch pair within the brand new output directory.
 const {bavail,bsize}=statfsSync(out);
 const compact=!stills && (card || bavail*bsize < 3*2**30);
 const retain=stills ? new Set(stills.slice('--stills='.length).split(',')) : null;
 if(compact&&!card)console.warn('Low space, retaining key frames and the last checkpoint. Pass --stills=... to select frames.');
 async function shot(label,view,yaw=0,pitch=0,frames=1,settle=12){
   console.log(label);
   const keep=card ? /^(blocked|no-release|interlock|dispatch)-/.test(label) || (retain?.has(label)??
     /^(cab|origin-exterior|origin-overhead|bridge|stop-(7|8|14|19|29|30|37)|finished)$/.test(label)) : retain ? retain.has(label) : !compact ||
     /^(cab|over-shoulder|beside-seat|right-grab|unused-release|warning|door-switches|instruments|handover|stop-\d+|andel-exterior|andel-overhead|bridge|first-saloon|eight-channels|driver-mirror|platform-mirror)$/.test(label);
   const target=(suffix='')=>join(out,(keep ? label+suffix : 'checkpoint')+'.png');
   if(view!==null){
     await call({op:'view',view});
     await call({op:'orbit',yaw,pitch});
   }
   await step({},settle);
   if(observeOnly){
     for(let frame=1;frame<frames;frame++)await step({},1);
     const s=validateReadinessFaults(await call({op:'status'}));
     if(/^(blocked|no-release|interlock|dispatch)-/.test(label))
       writeFileSync(join(out,label+'.json'),JSON.stringify(s));
     return s;
   }
   if(card && !keep && frames===1) return validateReadinessFaults(await call({op:'status'}));
   // A fast batch advances simulation time, but may submit only one
   // render. Observe each actual refresh for interleaved camera displays.
   for(let frame=1;frame<frames;frame++){
     validateReadinessFaults(await call({op:'capture',path:target('-'+frame),hide_hud:clean}));
     await step({},1);
   }
   const path=target();
   const s=validateReadinessFaults(await call({op:'capture',path,hide_hud:clean}));
   assert(readFileSync(path).length>1000);
   return s;
 }
 if(live){
   const run=await livePilot({call,stops,track,limits,out});
   await call({op:'shutdown'});
   assert.equal(await done,0);
   assert(!failedLog,'native panic or GPU fault during live tram run');
   const trace=createReadStream(join(out,'frames.json'),{encoding:'utf8',highWaterMark:1024*1024});
   const frames=await readLiveFrames(trace,run.legs);
   const stats=frameReport(frames,run.legs);
   const measured={...run,binary_sha256,stats,legs:run.legs.map(leg=>({...leg,stats:frameReport(frames,[leg])}))};
   writeFileSync(join(out,'live.json'),JSON.stringify(measured,null,2)+'\n');
   console.log('Live drive',JSON.stringify(stats));
   return {out};
 }else if(menuCheck){
   const session=dutySession({call,out,profile,...working,wetNight,early:true,menuCheck,missing});
   unchanged=session.unchanged;
   report=await session.liveMenu();
 }else if(card){
   const session=dutySession({call,out,profile,...working,wetNight,early,deskOnly,synchronized:parity});
   unchanged=session.unchanged;
   let s=await session.go();
   readClock=drivingClock({headless,processAt,stats:runner.stats,counters:()=>({frames:lastFrames,requests})});
   audit?.start(s);
   s=await step({},6);
   const id=s.trams.runtime.vehicle;
   const check=s=>{
     const a=passenger(s,id),r=s.trams.runtime;
     assert(r.driving&&r.manual.duty&&r.trip.tram===id);
     assert.equal(r.takeovers,0);
     assert.equal(s.police.heat,0);
     assert(s.stop_waiting.requested && !s.stop_waiting.error && !s.stop_waiting.degraded,'platform queues');
     return a;
   };
   check(s);
   s=await shot('cab',null);
   s=await session.pause();
   let survey;
   if(early){
     s=await call({op:'tram',key:'interact'});
     for(let i=0;s.trams.runtime.active&&i<30;i++)s=await step({},6);
     assert(!s.trams.runtime.active,'early handover');
   }else{
     survey=await drivePilot({call,step,shot,id,s,check,passenger,out,stops,limits,track,deskOnly,routeOnly,wetNight,working,retain,holds});
   }
   const driving={...readClock(),verification:audit?.finish()};
   console.log('Drive clock',JSON.stringify(driving));
   report=await session.results(id,again);
   report.driving=driving;
   if(!again)report.relief=await session.walkAway(step);
   const {completed,simulated_seconds,step_wall_ms,wait_reasons}=runner.stats;
   report.steps={completed,simulated_seconds,step_wall_ms,wait_reasons};
   report.city={graphics:graphics?.slice('--graphics='.length)??'default',buses:args.includes('--buses'),queues:args.includes('--stop-waiting'),signs:args.includes('--stop-bank-cache')};
   if(survey){
     report.track=survey.track;
     const m=report.meters,p=survey.platforms;
     assert.equal(m.boarded,p.reduce((sum,c)=>sum+(c.on??0),0),'boardings frozen at relief');
     assert.equal(m.aboard,p.at(-1).aboard);
     assert(m.peak>=Math.max(...p.map(c=>c.aboard??0)) && m.peak<=200);
     assert(Math.abs(m.distance_m-survey.track.metres)<.10,'meter distance against measured chainage');
     if(deskOnly)assert(m.distance_m>.5 && m.distance_m<9,'desk alignment before relief');
     else assert(m.drawn_kwh>0 && m.returned_kwh>0,'final energy from 15T meter');
     report.calls.forEach((c,i)=>Object.assign(c,survey.platforms[i]));
   }
   session.unchanged();
 }else{
   // Record the actual platform offers while waiting for relief. These
   // explain missed connections without changing the timetable or the car.
   let next=0,previous,standing,recorded=false;
   const approach=async(input,count)=>{
     const s=await step(input,count);
     const r=s.trams.runtime;
     if(platform && !r.active){
       const rows=r.board?.rows??[];
       const here=rows.filter(q=>q.here).map(q=>q.tram).join();
       if(s.progress.clock>=next || here!==previous){
         const close=r.actors.filter(a=>r.lines[a.line].ref==='9'&&Math.abs(a.station+15.55-platform.station)<500);
         const line9=close.map(({id,kind,station,dwell,speed,pictured,wait_for,blocker,held,for_player,stuck})=>({
           id,kind,metres:Math.round(platform.station-station-15.55),dwell,speed,pictured,
           wait_for,blocker,held,for_player,stuck}));
         // A scheduled 15T may be several vehicles behind the obstruction.
         // Keep a single witness under the current lease, without adding
         // a step or changing the camera/timetable to see the head of the queue.
         if(!recorded&&retain?.has('relief-wait')){
           const lead=line9.filter(t=>t.pictured&&t.dwell<=0&&t.speed<0.1&&Math.abs(t.metres)<175)
             .sort((a,b)=>a.metres-b.metres)[0];
           if(!lead)standing=undefined;
           else if(standing?.id!==lead.id||Math.abs(standing.metres-lead.metres)>1)
             standing={id:lead.id,metres:lead.metres,since:s.progress.clock};
           else if(s.progress.clock-standing.since>=45){
             recorded=true;
             console.log('relief-wait',lead.id,lead.metres);
             validateReadinessFaults(await call({op:'capture',path:join(out,'relief-wait.png'),hide_hud:clean}));
           }
         }
         const nearby=rows.filter(q=>q.here).map(q=>[q.tram,r.lines[q.route]?.ref,q.mine]);
         const record={clock:s.progress.clock,board:r.board?.name,platform:r.board?.platform,
           railSteps:s.crowd?.state?.walking?.rail_clearance_steps,
           boardable:s.trams.boardable,here:nearby,line9};
         const held=close.find(a=>!a.speed&&!a.dwell&&Math.abs(platform.station-a.station-15.55)<90);
         if(held)record.probes=stationaryProbes(s,network,held.parts[1]);
         appendFileSync(join(out,'arrivals.jsonl'),JSON.stringify(record)+'\n');
         previous=here;
         next=s.progress.clock+15;
       }
     }
     return s;
   };
   await observeTram({call,step:approach,shot,mark:(label,s)=>console.log(label,s?.game?.walker?.x,s?.game?.walker?.y),recordWalkRoute:route=>{
     const buf=Buffer.from(JSON.stringify(route));
     const sha256=createHash('sha256').update(buf).digest('hex');
     appendFileSync(join(out,'routes.jsonl'),buf+'\n');
     return {bytes:buf.length,sha256};
   },allServices:true,manualDriving:true,relief:args=>relief({...args,out,stops,limits,track}),platform});
 }
 await call({op:'shutdown'});
 assert.equal(await done,0);
 unchanged?.();
 assert(!failedLog,'native panic or GPU fault during tram run');
 if(report){
   const lines=readFileSync(resolve(bank,'praha_now','lines.json'));
   const sha256=createHash('sha256').update(lines).digest('hex');
   if(loaded)assert.equal(sha256,loaded.lines_sha256,'tram timetable changed during service');
   writeFileSync(join(out,'duty.json'),JSON.stringify({
     bank:basename(resolve(bank)),lines_sha256:sha256,binary_sha256,pilot_sha256,traffic_holds:holds?.summary(),
     prior_slot:!!prior,auto_unchanged:true,dispatch_drill:reportObstruction,...report
   },null,2)+'\n');
 }
}catch(error){
 if(readClock){
   // A failed command is never retried. Preserve time up to failure,
   // outside the completed duty and paired comparison files.
   try{
     const failure=String(error.message).split('\n')[0].slice(0,240);
     const timing={incomplete:true,direction,wetNight,afternoon,failure,assistance,dispatch_drill:reportObstruction,driving:readClock(),
       ...loaded,binary_sha256,pilot_sha256,traffic_holds:holds?.summary()};
     writeFileSync(join(out,'incomplete.json'),JSON.stringify(timing,null,2)+'\n');
     if(roadObjects.length && (/preflight|physics|idle-readiness/i.test(failure) ||
         ['ECONNREFUSED','ECONNRESET'].includes(error.code))){
       writeFileSync(join(out,'road-objects.json'),JSON.stringify(roadObjects)+'\n');
     }
   }catch(logError){console.warn('Incomplete timing unavailable',logError.message);}
 }
 // The port can close before winit unwinds. Let the native error reach
 // stderr, do not replay a failed gameplay command during shutdown.
 if(!child?.killed && ['ECONNREFUSED','ECONNRESET'].includes(error.code)){
   await Promise.race([done,sleep(10000,null,{ref:false})]);
   console.error(log.slice(-660));
 }
 throw error;
}finally{
 clearTimeout(timer);
 process.off('SIGINT',stop);
 stop();
 await done;
 if(tail.length)writeFileSync(join(out,'run-tail.log'),Buffer.concat(tail));
}
return {out,driving:report?.driving};
}
