// One ordinary real Source porch walk and retained authored-model recovery.
// Root owns the serialized Native/GPU run; --self-test reads actual inputs only.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,statSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {spawn} from 'node:child_process';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const read=(p,max=8*1024*1024)=>{assert(statSync(p).size<=max);return readFileSync(p);};
const json=(p,v)=>{const s=JSON.stringify(v,null,2);assert(Buffer.byteLength(s)<=16*1024*1024);writeFileSync(p,s);};
export function audit(square=false){
 if(square)return auditSquare();
 const data=join(root,'public/data/praha_now'),tile=JSON.parse(read(join(data,'tiles/54_61.json'))),manifest=JSON.parse(read(join(data,'landmarks.json'))),entry=manifest.find(e=>e.name==='divadlo');
 assert.deepEqual(entry.tiles,['54_61']);assert.equal(entry.home,'54_61');
 const approach=tile.walk.find(e=>e.id==='1548825608>1548825616>0'),porch=tile.walk.find(e=>e.id==='1548825606>1548825608>0');
 assert(approach&&porch&&[approach,porch].every(e=>!e.bridge&&!e.tunnel&&!(e.level??0)));
 const cold=approach.pts.find(p=>p[0]===-3752.37&&p[1]===2405.26),goal=porch.pts.find(p=>p[0]===-3749.25&&p[1]===2385.72);assert(cold&&goal);
 const files=['public/national-theatre.glb','public/data/praha_now/index.json','public/data/praha_now/landmarks.json','public/data/praha_now/tiles/54_61.json','public/data/praha_now/tiles/54_61.ipr.bin.gz','public/data/praha_now/tiles/54_61.height.bin.gz'];
 return{area:'praha',tile:[54,61],name:'divadlo',cold,goal,porch_edge:porch.id,approach_edge:approach.id,target:[-3750,18.3,-2392],inputs:Object.fromEntries(files.map(p=>{const b=read(join(root,p));return[p,{bytes:b.length,sha256:hash(b)}];})),scope:'Actual authored National Theatre geometry/atlas, exact IPR ownership and carriage-porch walk, TPV/Eye/overhead and paused same-state GPU recovery; remaining landmark family stays open.'};
}
function auditSquare(){
 const data=join(root,'public/data/praha_now'),tile=JSON.parse(read(join(data,'tiles/56_64.json'))),manifest=JSON.parse(read(join(data,'landmarks.json'))),offers=manifest.filter(e=>e.home==='56_64');assert.deepEqual(offers.map(e=>e.name),['tyn','radnice','mikulas','hus','sloup']);assert.deepEqual(offers[0].tiles,['56_64','57_64']);
 const edge=tile.walk.find(e=>e.id==='315528562>10945937855>0');assert(edge&&!edge.bridge&&!edge.tunnel&&!(edge.level??0));const cold=edge.pts[0];assert.deepEqual(cold,[-3120.88,3106.59]);assert.deepEqual(edge.pts.at(-1),[-3145.8,3098.19]);
 const files=['public/old-town-sloup.glb','public/jan-hus.glb','public/data/praha_now/index.json','public/data/praha_now/landmarks.json','public/data/praha_now/tiles/56_64.json','public/data/praha_now/tiles/56_64.ipr.bin.gz','public/data/praha_now/tiles/56_64.height.bin.gz'];
 return{area:'praha',tile:[56,64],name:'sloup',cold,goal:[-3159,3088],source_walk:edge.id,target:[-3168.4,20,-3083.9],ready_names:['hus','sloup'],fallback_names:['tyn','radnice','mikulas'],inputs:Object.fromEntries(files.map(p=>{const b=read(join(root,p));return[p,{bytes:b.length,sha256:hash(b)}];})),scope:'Whole five-offer Square context: actual Column and Hus models share publication; Tyn cross-tile and Radnice/Mikulas atlas/ownership remain genuine coarse pending completion. Ordinary Source walk plus access-qualified plaza connector, TPV/Eye/overhead and paused recovery.'};
}
const findModel=(s,source)=>s.landmarks?.tiles?.find(t=>t.ticket.tile.join('_')===source.tile.join('_')&&['coarse','fine'].includes(t.readiness))?.models.find(m=>m.name===source.name&&m.current_owner);
const findPage=(s,source)=>s.landmark_pages?.pages?.find(p=>p.ticket.tile.join('_')===source.tile.join('_')&&p.ready&&(source.ready_names??[source.name]).every(name=>p.models.some(m=>m.name===name&&m.current_owner)));
export async function main(args=process.argv.slice(2)){
 assert(args.every(a=>a==='--square'||a.startsWith('--binary=')));const square=args.includes('--square'),source=audit(square),model=s=>findModel(s,source),page=s=>findPage(s,source),prefix=square?'Square':'Theatre',binary=resolve(root,args.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
 const out=join(root,'docs/evidence/rust-landmarks',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);const lease=await checkIn('bench','Actual '+prefix+' authored static recovery');
 let child,done,port,confirmed=false,exited=false,log='',last,error,passed=false,deadline;const trace=[],pictures=[],paths=[];
 const valid=s=>{assert.equal(s.handling,'physical');assert(!s.error&&!s.failure&&!s.physics.error&&!s.physics.scene?.fault);assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_error===null&&!s.tile_errors?.length);assert(!s.game.driving&&!s.game.boarding.play);last=s;return s;};
 const call=async c=>{assert(confirmed&&!exited&&Date.now()<deadline,'bounded owned child');return send(c,port);};const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
 const mark=(label,s=last)=>{assert(trace.length<24);trace.push({label,game:s.game,landmarks:s.landmarks,pages:s.landmark_pages,physics:s.physics,graphics:s.graphics});};
 async function ready(label,afterGeneration=-1){const end=Date.now()+90000;while(Date.now()<end){const s=await call({op:'status'});last=s;if(s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>afterGeneration&&s.ground_ready&&s.physics.ready&&model(s)&&page(s))return valid(s);await sleep(30);}throw Error('bounded real Theatre readiness: '+label);}
 let serial=0,walkBytes=0;const recordWalkRoute=r=>{const b=Buffer.from(JSON.stringify(r));assert(serial<24&&b.length<2*1024*1024&&walkBytes+b.length<=8*1024*1024);walkBytes+=b.length;const file='source-walk-'+serial+++'.json';writeFileSync(join(out,file),b);return{path:file,bytes:b.length,sha256:hash(b)};};
 async function shot(label,view){await call({op:'view',view});let s=await step({},12);if(view!=='overhead'){const p=s.game.walker,target=source.target;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({},12);}await ready(label);const path=join(out,label+'.png');valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,label+'.json')));assert(page(raw)&&model(raw),'actual same-owner model page absent');assert(raw.capture_draw.landmark_draws>0&&(square?[19632,43394].includes(raw.capture_draw.landmark_triangles):raw.capture_draw.landmark_triangles>=26182),'authored model must actually draw');assert(read(path).length>1000);pictures.push({label,camera:raw.camera,draw:raw.capture_draw,model:model(raw),pages:raw.landmark_pages});}
 try{
  await lease.take();deadline=Date.now()+300000;const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));port=server.address().port;await new Promise(r=>server.close(r));
  const launch=['--stream','--source-atmosphere','--rapier-r1','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile',source.tile.join('_'),'--at='+source.cold.join(','),'--data',join(root,'public/data/praha_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];
  child=spawn(binary,launch,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});done=new Promise(r=>{child.once('error',e=>{error=e;exited=true;r();});child.once('close',(code,signal)=>{exited=true;if(code!==0&&!error)error=Error('native exit '+code+'/'+signal);r();});});for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>4*1024*1024){error=Error('owned log bound');child.kill();}else log+=b;});
  const end=Date.now()+20000;while(Date.now()<end&&!confirmed){assert(!exited,log);confirmed=confirmsPort(log,port);if(!confirmed)await sleep(30);}assert(confirmed,'owned native port');
  let s=await ready('cold complete Source model');if(square){const row=s.landmarks.tiles.find(t=>t.ticket.tile.join('_')==='56_64');assert.deepEqual(row.models.map(m=>m.name),source.ready_names);assert.deepEqual(row.errors.map(e=>e[0]),source.fallback_names);assert.equal(model(s).parents,0);assert.deepEqual(model(s).solid_rows,[]);assert.deepEqual(model(s).house_rows,[101]);assert.equal(model(s).triangles,19632);for(const m of row.models){const file=m.name==='hus'?'public/jan-hus.glb':'public/old-town-sloup.glb';assert.equal(Buffer.from(m.digest).toString('hex'),source.inputs[file].sha256);}}else{assert.equal(model(s).parents,710);assert.deepEqual(model(s).solid_rows,[3]);assert.deepEqual(model(s).house_rows,[3,41,42]);assert.equal(model(s).triangles,26182);}mark('actual-'+prefix+'-complete',s);
  if(!square)for(const view of ['third','eye','overhead'])await shot(prefix+'-standing-'+view,view);
  await call({op:'view',view:'third'});paths.push(await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:source.goal,goalLevel:0,label:square?'actual-Source-Square-approach':'actual-Source-carriage-porch',endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-source.goal[0],s.game.walker.y-source.goal[1])<.2,guard:valid}));s=await ready('ordinary approach complete');mark(square?'actual-square-approached':'actual-carriage-porch-walked',s);if(square){for(const view of ['third','eye','overhead'])await shot(prefix+'-approached-'+view,view);}else await shot(prefix+'-approached-eye','eye');
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held={clock:s.progress.clock,game:s.game,model:model(s),steps:s.physics.scene.steps},generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('complete ground/page GPU recovery',generation);assert(s.game.paused);assert.deepEqual({clock:s.progress.clock,game:s.game,model:model(s),steps:s.physics.scene.steps},held,'GPU recovery changed paused Source model/authority');await shot(prefix+'-paused-recovered-eye','eye');mark('actual-static-model-recovery',s);
  await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;
 }catch(e){error=e;}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
  assert.equal(hash(read(binary,512*1024*1024)),binaryHash);writeFileSync(join(out,'native.log'),log);if(last)json(join(out,'last.json'),last);json(join(out,'result.json'),{passed:passed&&!error,source,binary,binary_sha256:binaryHash,trace,pictures,paths,fixed_steps:fixed.stats,cleanup_observed:exited,visual_review_required:true,performance_qualified:false,error:error?.stack??null});lease.out();
 }if(error)throw error;console.log('Passed ordinary authored '+prefix+'; review '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(audit(process.argv.includes('--square'))));else await main();}
