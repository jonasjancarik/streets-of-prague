// Actual Anděl Source shelter. Root owns serialized Native/GPU execution.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,statSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {stripTypeScriptTypes} from 'node:module';
import {createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {spawn} from 'node:child_process';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {nearestFrontDoor} from './rust-courier-smoke.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const read=(p,max=8*1024*1024)=>{assert(statSync(p).size<=max);return readFileSync(p);};
const json=(p,v)=>{const s=JSON.stringify(v,null,2);assert(Buffer.byteLength(s)<16*1024*1024);writeFileSync(p,s);};
const nearest=(pts,p)=>{let best;for(let i=1;i<pts.length;i++){const a=pts[i-1],b=pts[i],d=b.map((v,k)=>v-a[k]),t=Math.max(0,Math.min(1,d.reduce((s,v,k)=>s+v*(p[k]-a[k]),0)/(d[0]**2+d[1]**2||1))),point=a.map((v,k)=>v+t*d[k]),distance=Math.hypot(point[0]-p[0],point[1]-p[1]);if(!best||distance<best.distance)best={point,distance};}return best;};
export async function audit(){
 const data=join(root,'public/data/praha_now'),tile=JSON.parse(read(join(data,'tiles/51_57.json'))),row=59,b=tile.buildings[row];assert.equal(b.id,'way/914807287');assert.equal(b.shelter,1);
 const source=await import('data:text/javascript;base64,'+Buffer.from(stripTypeScriptTypes(readFileSync(join(root,'src/map/stopShelters.ts'),'utf8'),{mode:'transform'})).toString('base64'));
 const shape=source.shelterOf(b,source.stopLines(tile),tile.buildings.some(b=>b.shelter)),parts=source.shelterParts(shape);assert(shape&&parts.length===6);
 const point=[shape.x,shape.y],walk=tile.walk.find(e=>e.id==='25675218>5395820601>0');assert(walk&&!walk.bridge&&!walk.tunnel&&!(walk.level??0));const frontage=nearest(walk.pts,point);assert(frontage.distance>2&&frontage.distance<4);
 const drive=tile.drive.find(e=>e.id==='25675218>338749426>0');assert(drive.name==='Na Bělidle'&&drive.width===6);
 const lines=JSON.parse(read(join(data,'lines.json'))).lines,line=lines.find(l=>l.ref==='15'&&l.to==='Sídliště Barrandov'&&l.stops.some(s=>s[1]==='Anděl'&&s[2]==='C'));assert(line);const stop=line.stops.find(s=>s[1]==='Anděl'&&s[2]==='C');assert.equal(stop[0],22086.6);
 // The authored stop on the actual Nádražní platform, projected onto its
 // existing footway. No runtime point or collision state is injected.
 const station=tile.walk.filter(e=>!e.bridge&&!e.tunnel&&!(e.level??0)).map(e=>({...nearest(e.pts,[-4395.13935755281,1341.911853848704]),edge:e.id})).sort((a,b)=>a.distance-b.distance)[0];assert(station.distance<.2);
 return{area:'praha',tile:[51,57],row,id:b.id,shape,parts:parts.length,cold:drive.pts[4],frontage:frontage.point,stop:{line:line.ref,to:line.to,source:stop,walk:station.point},inputs:Object.fromEntries(['index.json','tiles/51_57.json','tiles/51_57.height.bin.gz','tiles/51_57.ipr.bin.gz','lines.json'].map(p=>{const v=read(join(data,p));return[p,{bytes:v.length,sha256:hash(v)}];})),scope:'Actual Source225 glass offers/202 opaque offers; no visible glass. Ordinary real-stop walk, car shatter, Source keeper collision and cosmetic current-pose recovery. Whole-city fit remains separate.'};
}
export async function main(args=process.argv.slice(2)){
 assert(args.every(a=>a.startsWith('--binary=')));const source=await audit(),binary=resolve(root,args.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
 const out=join(root,'docs/evidence/rust-stop-shelter',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);const lease=await checkIn('bench','Actual Anděl shelter ordinary walk, shatter and recovery');
 let child,done,port,confirmed=false,exited=false,log='',last,error,passed=false,deadline,routeCount=0,routeBytes=0;const trace=[],pictures=[],paths=[];
 const pane=s=>s.physics?.shelters?.panes?.find(p=>p.ticket.tile.join('_')==='51_57'&&p.row===source.row);
 const valid=s=>{assert.equal(s.handling,'physical');assert(!s.error&&!s.failure&&!s.physics.error&&!s.physics.scene?.fault);assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_error===null&&!s.tile_errors?.length);assert(!s.shelters?.effects?.error,s.shelters?.effects?.error);last=s;return s;};
 const call=async c=>{assert(confirmed&&!exited&&Date.now()<deadline,'bounded owned shelter child');const r=await send(c,port);if(c.op==='step'&&['ground','preparing'].includes(r.batch?.reason))last=r;return r;};const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
 const mark=(label,s=last)=>{assert(trace.length<32);trace.push({label,game:s.game,physics:s.physics.shelters,shelters:s.shelters,audio:s.audio?.crashes,graphics:s.graphics});};
 async function waitFor(test,label){const end=Date.now()+90000;while(Date.now()<end){const s=await call({op:'status'});last=s;assert(!s.error&&!s.failure&&!s.physics?.error&&!s.physics?.scene?.fault&&!s.tile_errors?.length,'real shelter preparation failed');if(s.game&&test(s)&&s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_frame_ready)return valid(s);await sleep(30);}throw Error('bounded real shelter readiness: '+label);}
 const recordWalkRoute=r=>{const b=Buffer.from(JSON.stringify(r));assert(routeCount<72&&b.length<2*1024*1024&&routeBytes+b.length<12*1024*1024);routeBytes+=b.length;const file='source-walk-'+routeCount+++'.json';writeFileSync(join(out,file),b);return{path:file,bytes:b.length,sha256:hash(b)};};
 async function walk(goal,label){paths.push(await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,goalLevel:0,label,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-goal[0],s.game.walker.y-goal[1])<.2,guard:valid}));}
 async function shot(label,view){await call({op:'view',view});let s=await step({handbrake:last.game.driving},12);const row=s.shelters.tiles.find(t=>t.ticket.tile.join('_')==='51_57')?.source.panes.find(p=>p.row===source.row);assert(row&&Number.isFinite(row.base),'actual shelter draw/ground source required');const target=[source.shape.x,row.base+1.3,-source.shape.y];if(view!=='overhead'){const p=s.game.driving?s.game.car:s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({handbrake:s.game.driving},12);}const path=join(out,label+'.png');valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,label+'.json')));assert(pane(raw),'actual pane source/Scene lifetime');assert(raw.capture_draw.stop_shelter_draws>0&&raw.capture_draw.stop_shelter_fallback_draws===0,'real opaque shelter material draw');assert(read(path).length>1000);pictures.push({label,camera:raw.camera,draw:raw.capture_draw,shelters:raw.shelters,physics:raw.physics.shelters});return raw;}
 try{
  await lease.take();deadline=Date.now()+300000;const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));port=server.address().port;await new Promise(r=>server.close(r));
  const launch=['--stream','--source-atmosphere','--rapier-r1','--rapier-r2','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile','51_57','--at='+source.cold.join(','),'--data',join(root,'public/data/praha_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];
  child=spawn(binary,launch,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});done=new Promise(r=>{child.once('error',e=>{error=e;exited=true;r();});child.once('close',(code,signal)=>{exited=true;if(code!==0&&!error)error=Error('native exit '+code+'/'+signal);r();});});for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>4*1024*1024){error=Error('owned log bound');child.kill();}else log+=b;});
  const end=Date.now()+20000;while(Date.now()<end&&!confirmed){assert(!exited,log);confirmed=confirmsPort(log,port);if(!confirmed)await sleep(30);}assert(confirmed,'owned native port');
  let s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.physics.r2_ready&&pane(s)&&s.window_material?.ready,'cold Source pane/keeper/draw');assert(!s.game.driving&&!pane(s).broken);mark('actual-cold-Andel-shelter',s);
  await walk(source.stop.walk,'actual-Andel-platform-C');mark('actual-Andel-platform',await call({op:'status'}));await walk(source.frontage,'actual-shelter-frontage');
  for(const view of ['third','eye','overhead'])await shot('shelter-standing-'+view,view);
  await call({op:'view',view:'eye'});s=await call({op:'status'});await walk(nearestFrontDoor(s),'actual-Hatch-return');s=await call({op:'interact'});for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(s.game.driving&&!s.game.boarding.play,'ordinary real Hatch entry');
  // Na Bělidle's real parked Hatch faces away from the shelter. Approach in
  // reverse with normal steering/pedals; no turn through the platform/roof.
  const target=[source.shape.x,source.shape.y];let hit=false;
  for(let n=0;n<1800;n++){const c=s.game.car,dx=target[0]-c.x,dy=target[1]-c.y,d=Math.hypot(dx,dy),v=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h),e=wrap(Math.atan2(dy,dx)-(c.h+Math.PI)),curve=2*Math.sin(e)/Math.max(d,3),range=Math.min(Math.atan(2.42/5.28),.065+Math.atan(2.42*12/(v*v+1)));s=await step({throttle:Math.max(-1,Math.min(1,(-6-v)*.8)),steer:Math.max(-1,Math.min(1,-(Math.atan(2.42*curve)+.0027*v*v*curve)/range))},1);if(pane(s)?.broken){hit=true;break;}assert(d<40,'ordinary actual shelter approach');}assert(hit,'real car did not shatter actual pane');await step({handbrake:true},15);s=await call({op:'status'});assert(s.shelters.effects.recent.some(r=>r.source.row===source.row&&r.crumbs===160&&r.emitted));assert(s.shelters.effects.active>0);mark('actual-Source-glass-shatter',s);
  for(const view of ['third','eye','overhead']){const raw=await shot('shelter-broken-'+view,view);assert(pane(raw).broken&&raw.capture_draw.shelter_crumb_draws>0);}
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held={clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps,chips:s.shelters.effects.active,emitted:s.shelters.effects.emitted},generation=s.graphics.generation;await call({op:'gpu_destroy'});
  s=await waitFor(s=>s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&pane(s)?.broken,'paused current-state recovery');assert.deepEqual({clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps,chips:s.shelters.effects.active,emitted:s.shelters.effects.emitted},held);await shot('shelter-paused-recovered-eye','eye');mark('actual-shelter-current-state-recovery',s);
  await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;
 }catch(e){error=e;}finally{if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}assert.equal(hash(read(binary,512*1024*1024)),binaryHash);writeFileSync(join(out,'native.log'),log);if(last)json(join(out,'last.json'),last);json(join(out,'result.json'),{passed:passed&&!error,source,binary,binary_sha256:binaryHash,trace,pictures,paths,fixed_steps:fixed.stats,cleanup_observed:exited,visual_review_required:true,performance_qualified:false,audio_device_qualified:false,error:error?.stack??null});lease.out();}if(error)throw error;console.log('Passed ordinary Source Anděl shelter; review '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(await audit()));else await main();}
