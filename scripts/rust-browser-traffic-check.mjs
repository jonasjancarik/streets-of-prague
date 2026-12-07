// Thin actual traffic extension to the existing browser correctness route.
// Reads genuine Rust actors and sends ordinary controls; never creates/moves one.
import assert from 'node:assert/strict';
import {join,resolve,dirname} from 'node:path';
import {readFileSync,statSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import vm from 'node:vm';
import {pathToFileURL} from 'node:url';
const city=s=>s.streaming?.traffic;
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
const wait=ms=>new Promise(r=>setTimeout(r,ms));
export function preflightPeople(root=resolve(import.meta.dirname,'..'),at=[2.7,-184],constructorAt=at,driveFrom=null,area='ujezd',driveTarget={point:[-17.2,-30.8],heading:Math.PI,main:false}){
 assert(['ujezd','praha'].includes(area));
 assert(at.length===2&&constructorAt.length===2&&[...at,...constructorAt].every(Number.isFinite));
 const dataRoot=area==='ujezd'?process.env.SOP_TEST_UJEZD_DATA:process.env.SOP_NATIVE_DATA,prefix='public/data/'+area+'_now/';
 const begun=performance.now(),read=(p,cap)=>{const file=dataRoot&&p.startsWith(prefix)?join(dataRoot,p.slice(prefix.length)):join(root,p);assert(statSync(file).size<=cap);return readFileSync(file);},hash=b=>createHash('sha256').update(b).digest('hex');
 const indexRaw=read('public/data/'+area+'_now/index.json',area==='praha'?2*1024*1024:1024*1024),metaRaw=read('public/data/'+area+'_now/footfall.json',16384),pngRaw=read('public/data/'+area+'_now/footfall.png',8*1024*1024),index=JSON.parse(indexRaw),meta=JSON.parse(metaRaw);
 assert.equal(index.area,area);assert.deepEqual(meta.box,[-index.origin[0],-index.origin[1],index.size[0]-index.origin[0],index.size[1]-index.origin[1]].map(n=>Math.round(n*100)/100));
 assert.equal(pngRaw[24],8);assert.equal(pngRaw[25],0);assert(pngRaw.readUInt32BE(16)*pngRaw.readUInt32BE(20)<=4194304);
 const tools=resolve(process.env.SOP_NODE_TOOLS??root),require=createRequire(join(tools,'package.json')),ts=require('typescript');
 const {PNG}=require(join(dirname(require.resolve('playwright-core/package.json')),'lib/utilsBundle.js')),png=PNG.sync.read(pngRaw);
 assert.deepEqual([png.width,png.height],meta.size);const share=new Float32Array(png.width*png.height);for(let i=0;i<share.length;i++){assert(png.data[4*i]===png.data[4*i+1]&&png.data[4*i+1]===png.data[4*i+2]&&png.data[4*i+3]===255);share[i]=(png.data[4*i]/255)**2;}
 const cache=new Map();function load(p){p=resolve(p);if(cache.has(p))return cache.get(p);const exports={};cache.set(p,exports);const js=ts.transpileModule(readFileSync(p,'utf8'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText;vm.runInNewContext(js,{exports,require:n=>n==='./data.ts'?{dataUrl:()=>assert.fail('preflight does not fetch')}:n.startsWith('.')?load(resolve(dirname(p),n)):require(n),Float32Array,Float64Array,Uint32Array,Uint8Array,Math,performance,console},{filename:p});return exports;}
 const {Footfall}=load(join(root,'src/footfall.ts')),{WalkGraph,DriveGraph,Route}=load(join(root,'src/network.ts')),field=new Footfall(share,png.width,png.height,meta.box,meta.cell);field.beyond=()=>0;
 const source=readFileSync(join(root,'src/tiles.ts'),'utf8'),method=source.slice(source.indexOf('  around(x: number'),source.indexOf('  // Shared by rendering and the parking halo.'));
 assert(method.startsWith('  around('));const js=ts.transpileModule('export class Around {'+method+'}',{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText,exports={};vm.runInNewContext(js,{exports,Math});
 const around=new exports.Around();Object.assign(around,{T:index.tile,ox:index.origin[0],oy:index.origin[1],has:(i,j)=>index.tiles.some(t=>t[0]===i&&t[1]===j)});
 const row=k=>{const b=read('public/data/'+area+'_now/tiles/'+k+'.json',512*1024);return{key:k,sha256:hash(b),tile:JSON.parse(b)};};
 const keys=Array.from(around.around(...at,330)),rows=keys.map(row),constructorRows=Array.from(around.around(...constructorAt,380)).map(row),constructorGraph=new WalkGraph(),drive=new DriveGraph();
 constructorRows.forEach(r=>{constructorGraph.add(r.tile.walk);drive.add(r.tile.drive);});
 const main=readFileSync(join(root,'src/main.ts'),'utf8'),stockAt=main.indexOf('  const streetNear ='),stockEnd=main.indexOf('\n  };',stockAt);assert(stockAt>=0&&stockEnd>stockAt);
 const stockJs=ts.transpileModule(main.slice(stockAt,stockEnd+5)+';exports.streetNear=streetNear;',{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText,stockExports={};vm.runInNewContext(stockJs,{drive,Math,exports:stockExports});
 const selected=stockExports.streetNear(...constructorAt),q=selected.q,side=(selected.edge.kerb?.[0]??selected.edge.width/2)+1.2;
 let driveRoute=null;
 if(driveFrom){
  // One bounded actual-map approach query; Source Route makes every junction.
  // Default is the westbound entry. Continuation uses this SAME Source lane
  // and junction builder with an explicit ordinary geographic endpoint.
  assert(driveTarget.point?.length===2&&[...driveTarget.point,driveTarget.heading].every(Number.isFinite)&&typeof driveTarget.main==='boolean');
  const pick=(at,h)=>{let best=null;for(const e of drive.edges){if(e.width<3.5)continue;for(let station=0;station<=e.path.length;station+=3){const q=e.path.at(station),angle=Math.abs(Math.atan2(Math.sin(q.ang-h),Math.cos(q.ang-h)));if(angle>.7)continue;const d=Math.hypot(q.x-at[0],q.y-at[1]);if(!best||d<best.distance)best={edge:e,station,distance:d};}}assert(best&&best.distance<15,'actual Source route endpoint has no matching lane');return best;};
  const first=pick(driveFrom,driveFrom[2]),goal=pick(driveTarget.point,driveTarget.heading),queue=[first.edge],previous=new Map([[first.edge,null]]);
  for(let i=0;i<queue.length&&!previous.has(goal.edge);i++){assert(i<drive.edges.length);const e=queue[i];for(const next of drive.out.get(e.v)||[]){if(next===e.twin||next.width<3.5||previous.has(next))continue;previous.set(next,e);queue.push(next);}}
  assert(previous.has(goal.edge),'real accepted Source graph cannot connect current lane to the requested geographic endpoint');
  const plan=[];for(let e=goal.edge;e;e=previous.get(e))plan.push(e);plan.reverse();assert.equal(plan[0],first.edge);
  const route=new Route(drive,first.edge,first.station,()=>.5,driveTarget.main);route.follow(plan.slice(1));const points=[],headings=[],curves=[],seenCurves=new Set();let metres=0,done=false;
  const rememberCurves=()=>{for(const leg of route.legs)if(!leg.edge&&!seenCurves.has(leg.path)){assert(curves.length<64&&leg.path.pts.length<=256,'bounded actual Source junction path');seenCurves.add(leg.path);curves.push({points:leg.path.pts,length:leg.path.length,turn:leg.turn});}};
  for(let i=0;i<4000;i++){rememberCurves();if(route.leg.edge===goal.edge&&route.s>=goal.station){const p=route.leg.path.at(route.s);points.push([p.x,p.y]);headings.push(p.ang);done=true;break;}const to=route.to(goal.edge,goal.station),step=Number.isFinite(to)?Math.min(3,Math.max(0,to)):3;assert(step>0);const p=route.advance(step);points.push([p.x,p.y]);headings.push(p.ang);metres+=step;assert(!route.ended,'Source route ended before its genuine endpoint');}
  assert(done&&points.length>1&&metres>90);driveRoute={source:'actual_Source_DriveGraph_Route',from:driveFrom,target:driveTarget,edges:plan.map(e=>({id:e.id,name:e.name,oneway:e.oneway,width:e.width,bridge:!!e.bridge,tunnel:!!e.tunnel,level:e.level??0,levels:e.levels??[],kerb:e.kerb,lane_offset:e.laneOffset,driving_width:e.kerb?.[0]!=null&&e.kerb[1]!=null?Math.min(e.width,e.kerb[0]+e.kerb[1]):e.width})),points,headings,curves,metres,work:previous.size};
 }
 const graph=new WalkGraph(),edges=rows.flatMap(r=>graph.add(r.tile.walk)),draw=edges.reduce((sum,e)=>{const p=e.pts[e.pts.length>>1];if(Math.hypot(p[0]-at[0],p[1]-at[1])>=330)return sum;return sum+e.path.length*field.pull(e);},0),wanted=Math.round(Math.min(1200,40+draw));
 assert(Number.isFinite(draw)&&wanted>=40&&wanted<=1200&&keys.length<=25);assert.equal(new Footfall(null).at(...at),.036);
 return{drive_route:driveRoute,profile:'actual_'+area+'_Source_people_input',at,constructed_room:2400,maximum_usual:1200,wanted,draw,walk_occurrences:edges.length,constructor_edges:constructorGraph.edges.length,constructor_at:constructorAt,constructor_rows:constructorRows.map(r=>({key:r.key,sha256:r.sha256})),startup_street:{edge:selected.edge.id,pose:[q.x+Math.sin(q.ang)*(side-2.3),q.y-Math.cos(q.ang)*(side-2.3),q.ang],foot_target:[q.x+Math.sin(q.ang)*side,q.y-Math.cos(q.ang)*side]},metadata_rows:rows.map(({key,sha256,tile})=>({key,sha256,walk:tile.walk.length})),footfall:{meta_sha256:hash(metaRaw),png_sha256:hash(pngRaw),size:meta.size,pixels:share.length},source_sha256:Object.fromEntries(['src/footfall.ts','src/tiles.ts','src/network.ts','src/main.ts'].map(p=>[p,hash(readFileSync(join(root,p),'utf8').replaceAll('\r\n','\n'))])),cpu_ms:performance.now()-begun};
}
async function advance(page,n,input={}){const s=await page.evaluate(({n,input})=>__rust.step(n,input),{n,input});await wait(12);return s;}
// Return along the ordinary just-traversed start approach; the endpoint is
// Source's actual nearestWalkable result, never a fixture/teleport/connector.
export async function approachSourceOriginal(page,record){
 let s=await page.evaluate(()=>__rust.status()),stock=city(s)?.startup_stock;
 assert(stock?.ready&&!stock.omitted,'the real Source stock omitted its Hatch: '+JSON.stringify(stock));
 const goal=stock.foot;assert(Array.isArray(goal)&&goal.every(Number.isFinite));let last=[s.game.walker.x,s.game.walker.y],stalled=0;
 for(let n=0;n<600;n+=5){const w=s.game.walker,d=Math.hypot(goal[0]-w.x,goal[1]-w.y);if(d<.3)return record('Source-original-ordinary-foot-approach',s);
  const wanted=Math.atan2(goal[1]-w.y,goal[0]-w.x),turn=Math.atan2(Math.sin(wanted-w.h),Math.cos(wanted-w.h));await page.evaluate(turn=>__rust.orbit(turn,0),turn);s=await advance(page,5,{throttle:d<1?.3:.8});
  const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005?stalled+5:0;last=[s.game.walker.x,s.game.walker.y];assert(stalled<180,'actual Source Original approach obstructed '+JSON.stringify({goal,walker:s.game.walker,stock,wait:city(s).wait}));
 }assert.fail('ordinary Source Original approach did not reach its real endpoint');
}
async function observeStarter(page,record){
 let s=await page.evaluate(()=>__rust.status()),stock=city(s)?.startup_stock;
 if(stock.starter_omitted)return{omitted:stock.starter_omitted,constructor_draws:stock.constructor_draws};
 const id=stock.starter_id;assert(id&&city(s).starter_body?.source_startup,'authentic Source startup Bike missing');
 let entered=false,last=[s.game.walker.x,s.game.walker.y],stalled=0;
 for(let n=0;n<1200;n+=5){
  const b=city(s).starter_body;assert(b&&same(b.id,id),'Source startup Bike retired before the ordinary encounter');const w=s.game.walker,goal=[b.x-Math.sin(b.h)*.9,b.y+Math.cos(b.h)*.9],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
  if(d<.4){assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);assert(s.game.driving&&same(s.streaming.physics.owned.controlled,id),'ordinary E selected another actual nearer body');entered=true;break;}
  const wanted=Math.atan2(goal[1]-w.y,goal[0]-w.x),turn=Math.atan2(Math.sin(wanted-w.h),Math.cos(wanted-w.h));await page.evaluate(turn=>__rust.orbit(turn,0),turn);s=await advance(page,5,{throttle:d<1?.3:.8});
  const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005?stalled+5:0;last=[s.game.walker.x,s.game.walker.y];assert(stalled<180,'actual starter approach obstructed '+JSON.stringify({goal,walker:s.game.walker,bike:b}));
 }
 assert(entered,'ordinary Source starter encounter did not reach the genuine Bike');record('Source-starter-same-lease-mounted',s);
 const before=[s.game.car.x,s.game.car.y];s=await advance(page,90,{throttle:.25});assert(s.game.driving&&Math.hypot(s.game.car.x-before[0],s.game.car.y-before[1])>.5);s=await advance(page,180,{brake:true});
 const raw=await page.evaluate(()=>__rust.saveSlot('hand:1700000000007',1700000000007)),car=JSON.parse(raw).car;assert(car&&car.type==='bike');
 assert(await page.evaluate(()=>__rust.interact()));s=record('Source-starter-same-body-return',await advance(page,1));assert(!s.game.driving&&same(city(s).starter_body?.id,id));
 return{id,Source_capture:car,same_lease_E_drive_return:true};
}
export async function observeTraffic(page,out,record){
 let s=await page.evaluate(()=>__rust.status());assert(city(s)?.runtime.initial_complete&&city(s).arrival.ready,'actual Source people/traffic scatter incomplete');
 const population=city(s).crowd.source;assert.equal(population.constructed,2400);assert.equal(city(s).crowd.ambient,population.wanted);assert(population.initialized&&population.wanted>=40&&population.wanted<=1200);
 const peopleBefore=new Map(city(s).crowd.poses.filter(p=>!p.held).map(p=>[JSON.stringify(p.id),[p.x,p.y]]));
 const count=city(s).runtime.active;assert(count>0&&city(s).actors.length===count,'real logical traffic missing');
 assert(city(s).actors.some(a=>a.two_wheel),'Source Bike/Moto presence must not be hidden');
 const before=new Map(city(s).actors.map(a=>[JSON.stringify(a.id),[a.x,a.y]]));
 s=await advance(page,120);record('traffic-same-actors-moved',s);
 assert.equal(s.streaming.actor_gpu_loan,s.streaming.actor_gpu_bytes+s.streaming.actor_queue_bytes,'all resident actor banks plus exactly one bounded mutable publication must stay paid');
 assert(s.streaming.actor_queue_bytes>0&&!s.streaming.actor_queue_pending,'accelerated steps must wait for actual actor Queue completion');
 assert(city(s).crowd.poses.some(p=>{const before=peopleBefore.get(JSON.stringify(p.id));return before&&!p.held&&Math.hypot(p.x-before[0],p.y-before[1])>.05;}),'real same-ID Source pedestrian did not walk');
 assert(city(s).actors.some(a=>{const p=before.get(JSON.stringify(a.id));return p&&Math.hypot(a.x-p[0],a.y-p[1])>.1;}),'actual same-ID traffic did not move');
 assert(s.cpu_ledger.used<=s.cpu_ledger.limit&&s.cpu_ledger.unattributed_cpu===0,'traffic loans must close actual Source CPU ledger');
 assert(city(s).cycles&&city(s).cycles.frames>=0,'real cycle picture coordinator absent');
 if(s.game.driving){assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);}
 assert(!s.game.driving&&!s.game.boarding.play,'ordinary traffic approach requires genuine Foot');
 const starter=await observeStarter(page,record);s=await page.evaluate(()=>__rust.status());
 await page.evaluate(()=>__rust.view('third'));
 let target,approached=false,stalled=0,last=[s.game.walker.x,s.game.walker.y];
 for(let tick=0;tick<1800;tick+=5){
  const w=s.game.walker;
  if(!target){const near=city(s).actors.filter(a=>a.takeable&&a.speed<1.5&&Math.hypot(a.x-w.x,a.y-w.y)<40).sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y));target=near[0]?.id;}
  const a=city(s).actors.find(a=>same(a.id,target));
  if(!a){s=await advance(page,5);target=null;continue;}
  const goal=[a.x+Math.sin(a.h)*1.8,a.y-Math.cos(a.h)*1.8],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
  if(d<.45&&await page.evaluate(()=>__rust.interact())){approached=true;break;}
  const wanted=Math.atan2(goal[1]-w.y,goal[0]-w.x),turn=Math.atan2(Math.sin(wanted-w.h),Math.cos(wanted-w.h));
  await page.evaluate(turn=>__rust.orbit(turn,0),turn);
  s=await advance(page,5,{throttle:d<1?.3:.8});
  const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005?stalled+5:0;last=[s.game.walker.x,s.game.walker.y];
  assert(stalled<180,'actual ordinary traffic approach is obstructed: '+JSON.stringify({target,walker:s.game.walker,actor:a,wait:city(s).wait}));
 }
 assert(approached,'no genuinely reachable ordinary Traffic door on the bounded live route');
 let entered=record('traffic-real-E-approach',await page.evaluate(()=>__rust.status()));
 assert(city(entered).take.pending,'E did not retain the genuine Traffic driver');
 const id=entered.streaming.physics.owned.id,epoch=entered.streaming.physics.epoch;
 // Cancel through the actual existing GetIn host, then re-enter the SAME car.
 assert(await page.evaluate(()=>__rust.interact()),'ordinary E cancel refused');
 for(let i=0;i<240;i++){s=await advance(page,1);if(!city(s).take.pending&&!s.game.boarding.play)break;}
 record('traffic-actual-canceled-driver-published',s);assert(!city(s).take.pending&&!s.game.driving);assert(city(s).take.evictions===1&&city(s).take.cancellations===1);
 assert(same(s.streaming.physics.owned.id,id)&&s.streaming.physics.owned.parked,'cancellation lost the same body/lease');
 assert(await page.evaluate(()=>__rust.interact()),'same real vacant car re-entry refused');
 for(let i=0;i<300;i++){s=await advance(page,1);if(s.game.driving&&!s.game.boarding.play)break;}
 record('traffic-same-car-seated',s);assert(s.game.driving&&!s.game.boarding.play&&same(s.streaming.physics.owned.id,id));assert.equal(s.streaming.physics.epoch,epoch);
 const distance=s.game.distance_driven;s=await advance(page,120,{throttle:.3});assert(s.game.distance_driven>distance+.5,'taken actual car did not drive');s=await advance(page,120,{brake:true});
 const raw=await page.evaluate(()=>__rust.saveSlot('hand:1700000000500',1700000000500)),saved=JSON.parse(raw);assert(saved.car&&typeof saved.heat==='number');
 for(const v of ['third','eye','overhead']){await page.evaluate(async v=>{__rust.view(v);await __rust.step(1);},v);await page.screenshot({path:join(out,'traffic-owned-'+v+'.png')});}
 assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);assert(!s.game.driving&&s.streaming.physics.owned.parked&&same(s.streaming.physics.owned.id,id));
 const canceled=await page.evaluate(async raw=>{
  __rust.pause(true);const before=__rust.status(),draws=__rust.randomDraws(),slot=localStorage.getItem('save:hand:1700000000500');
  const pending=__rust.importSource(raw).then(()=>({ok:true}),error=>({error:String(error)}));
  const middle=__rust.status();__rust.settings.escape();const outcome=await pending,after=__rust.status();
  return{before,middle,after,draws,after_draws:__rust.randomDraws(),slot,after_slot:localStorage.getItem('save:hand:1700000000500'),outcome};
 },raw);
 assert(canceled.middle.streaming.arrival_candidate.pending,'real Source replacement must stage before publication');
 assert.match(canceled.outcome.error,/Arrival canceled/);assert.equal(canceled.after.streaming.physics.epoch,canceled.before.streaming.physics.epoch);
 assert.deepEqual(canceled.after.progress,canceled.before.progress);assert.deepEqual(canceled.after.game.walker,canceled.before.game.walker);assert.deepEqual(city(canceled.after).actors,city(canceled.before).actors);
 assert.equal(canceled.after_draws,canceled.draws);assert.equal(canceled.after_slot,canceled.slot);assert(!canceled.after.streaming.arrival_candidate.pending);
 record('traffic-cold-arrival-canceled-old-scene-retained',canceled.after);await page.evaluate(()=>__rust.pause(false));
 await page.evaluate(raw=>__rust.importSource(raw),raw);
 await page.evaluate(()=>__rust.resume());await page.waitForFunction(()=>__rust.status().streaming?.traffic?.runtime.initial_complete&&__rust.status().streaming.traffic.arrival.ready,null,{timeout:120000});
 s=record('traffic-source-menu-fresh-namespace',await page.evaluate(()=>__rust.step(1)));assert(s.game.driving&&s.streaming.physics.owned.live);assert(s.streaming.physics.epoch>epoch);assert.equal(s.game.car.damage,saved.car.damage);assert.equal(city(s).wanted.heat,saved.heat);
 const loadedType=saved.car.type;
 await page.reload({waitUntil:'domcontentloaded'});
 await page.waitForFunction(()=>globalThis.__rust,null,{timeout:120000});await page.waitForFunction(()=>__rust.status().frames>0,null,{timeout:15000});
 const fresh=record('traffic-fresh-browser-before-Source-load',await page.evaluate(()=>__rust.status()));assert(fresh.streaming.traffic.runtime.initial_complete&&fresh.streaming.traffic.arrival.ready);
 await page.evaluate(raw=>__rust.importSource(raw),raw);await page.evaluate(()=>__rust.resume());
 await page.waitForFunction(()=>__rust.status().streaming?.traffic?.runtime.initial_complete&&__rust.status().streaming.traffic.arrival.ready,null,{timeout:120000});
 s=record('traffic-fresh-browser-Source-owned-restored',await page.evaluate(()=>__rust.step(1)));assert(s.game.driving&&s.streaming.physics.owned.live);assert.equal(s.streaming.physics.r2.owned_four_wheel.class,loadedType);assert.equal(s.game.car.damage,saved.car.damage);
 assert.equal(s.traffic_picture?.avatars.capacity,48,'actual same-bank Source rider capacity');assert(s.traffic_picture.avatars.visible<=48);
 const cycles=[];for(const kind of ['bike','moto'])cycles.push(await observeOccupiedCycle(page,out,record,kind));
 return {logical_traffic:count,starter,Source_people:{constructed:population.constructed,wanted:population.wanted,same_ID_motion:true,arrival_cancel_old_scene_rng_and_slot_retained:true},same_ID_motion:true,actual_E_driver_cancel_return:true,Source_capture_restore:true,fresh_browser_reload:true,owned_cycles:cycles,full_browser_parity:false};
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){assert.equal(process.argv[2],'--source-people');console.log(JSON.stringify(preflightPeople(),null,2));}

async function observeOccupiedCycle(page,out,record,kind){
 let s=await page.evaluate(()=>__rust.status());if(s.game.driving){assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);}
 assert(!s.game.driving&&!s.game.boarding.play);await page.evaluate(()=>__rust.view('third'));
 let target,actor,entered=false,last=[s.game.walker.x,s.game.walker.y],stalled=0;
 for(let tick=0;tick<2400;tick+=5){
  const w=s.game.walker;
  if(!target)target=city(s).actors.filter(a=>a.type===kind&&a.rider&&a.speed<1.5&&Math.hypot(a.x-w.x,a.y-w.y)<45).sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y))[0]?.id;
  actor=city(s).actors.find(a=>same(a.id,target));if(!actor){target=null;s=await advance(page,5);continue;}
  const goal=[actor.x-Math.sin(actor.h)*.9,actor.y+Math.cos(actor.h)*.9],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
  if(d<.4){
   await page.evaluate(()=>__rust.interact());s=await page.evaluate(()=>__rust.status());
   if(city(s).cycle_take.pending){
    const pending=city(s).cycle_take;assert(same(pending.pending.car,target));
    assert(await page.evaluate(()=>__rust.interact()));s=record('traffic-'+kind+'-E-cancel',await page.evaluate(()=>__rust.status()));
    assert(!city(s).cycle_take.pending&&!s.game.driving);assert.equal(city(s).cycle_take.cancels,pending.cancels+1);assert(city(s).actors.some(a=>same(a.id,target)&&a.rider),'cancel detached the real NPC');
    assert(await page.evaluate(()=>__rust.interact()));
    for(let n=0;n<900;n++){s=await advance(page,1);if(s.game.driving&&!city(s).cycle_take.pending)break;}
    assert(s.game.driving&&same(s.streaming.physics.owned.controlled,target));assert.equal(s.streaming.physics.owned.kind,kind);assert(city(s).cycle_take.last_person);assert.equal(Boolean(city(s).cycle_take.last_bag),Boolean(actor.courier));entered=true;break;
   }
  }
  const wanted=Math.atan2(goal[1]-w.y,goal[0]-w.x),turn=Math.atan2(Math.sin(wanted-w.h),Math.cos(wanted-w.h));await page.evaluate(turn=>__rust.orbit(turn,0),turn);s=await advance(page,5,{throttle:d<1?.3:.8});
  const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005?stalled+5:0;last=[s.game.walker.x,s.game.walker.y];assert(stalled<180,'actual '+kind+' approach obstructed '+JSON.stringify({target,walker:s.game.walker,actor}));
 }
 assert(entered,'no genuine reachable occupied '+kind+' on the bounded live route');
 const taken=record('traffic-'+kind+'-same-body-mounted',s),epoch=s.streaming.physics.epoch;
 assert(!city(s).actors.some(a=>same(a.id,target)),'taken cycle still belongs to Traffic');assert(s.traffic_picture.avatars.visible<=48);
 const start=[s.game.car.x,s.game.car.y];s=await advance(page,120,{throttle:.25});assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])>.5,'actual same cycle did not drive');s=await advance(page,180,{brake:true});assert(s.game.driving,'ordinary bounded cycle drive unexpectedly fell; preserve receipt');
 const raw=await page.evaluate(()=>__rust.saveSlot('hand:1700000000600',1700000000600)),saved=JSON.parse(raw);assert.equal(saved.car.type,kind);assert.equal(saved.car.broken,0);assert.deepEqual(saved.car.blows,[]);assert.equal(saved.car.box??null,null);
 for(const v of ['third','eye','overhead']){await page.evaluate(async v=>{__rust.view(v);await __rust.step(1);},v);await page.screenshot({path:join(out,'traffic-owned-'+kind+'-'+v+'.png')});}
 assert(await page.evaluate(()=>__rust.interact()));s=record('traffic-'+kind+'-ordinary-E-return',await advance(page,1));assert(!s.game.driving&&s.streaming.physics.owned.parked&&same(s.streaming.physics.owned.id,target));
 // Bags keep Source E priority. A real nearby dropped box may be picked up
 // before the next E mounts the same vacant body; no target filtering.
 for(let n=0;n<3&&!s.game.driving;n++){await page.evaluate(()=>__rust.interact());s=await advance(page,1);}
 assert(s.game.driving&&same(s.streaming.physics.owned.controlled,target),'ordinary same-cycle remount lost its lease');
 await page.evaluate(raw=>__rust.importSource(raw),raw);await page.evaluate(()=>__rust.resume());await page.waitForFunction(()=>__rust.status().streaming?.traffic?.runtime.initial_complete&&__rust.status().streaming.traffic.arrival.ready,null,{timeout:120000});
 s=record('traffic-'+kind+'-Source-menu-restored',await advance(page,1));assert(s.game.driving&&s.streaming.physics.epoch>epoch);assert.equal(s.streaming.physics.owned.kind,kind);assert.equal(s.game.car.damage,saved.car.damage);
 await page.reload({waitUntil:'domcontentloaded'});await page.waitForFunction(()=>globalThis.__rust&&__rust.status().frames>0,null,{timeout:120000});
 await page.evaluate(raw=>__rust.importSource(raw),raw);await page.evaluate(()=>__rust.resume());await page.waitForFunction(()=>__rust.status().streaming?.traffic?.runtime.initial_complete&&__rust.status().streaming.traffic.arrival.ready,null,{timeout:120000});
 s=record('traffic-'+kind+'-fresh-browser-Source-restored',await advance(page,1));assert(s.game.driving&&s.streaming.physics.owned.live);assert.equal(s.streaming.physics.owned.kind,kind);assert.equal(s.game.car.damage,saved.car.damage);
 return{kind,id:target,driver:taken.streaming.traffic.cycle_take.last_person,bag:taken.streaming.traffic.cycle_take.last_bag,same_lease_E_cancel_drive_return:true,Source_menu_and_fresh_restore:true,fall_visuals:'require actual collision receipt; no forced actor state'};
}

// Full Police extends this same ordinary traffic observer; no actor commands.
// A missing genuine reachable opportunity is a failed receipt, never placement.
export async function observePolice(page,out,record){
 const law=s=>{const p=city(s)?.police;assert(p?.runtime?.profile==='source_police_full_primary_capacity'&&p.runtime.max_supported_stars===5,'actual complete Source Police capability');assert.equal(p.runtime.fault,null);assert.equal(p.arrest.fault,null);return p;};
 let s=await page.evaluate(()=>__rust.status());law(s);
 if(s.game.driving){assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);}
 await page.evaluate(()=>__rust.view('third'));
 let target=null,car=null,entered=false,last=[s.game.walker.x,s.game.walker.y],stalled=0;
 for(let tick=0;tick<2400;tick+=5){
  const p=law(s),rows=[...p.runtime.patrols,...p.runtime.cars],w=s.game.walker;
  if(!target)target=rows.filter(c=>c.speed<1.5&&!c.wrecked&&Math.hypot(c.x-w.x,c.y-w.y)<45).sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y))[0]?.id;
  car=rows.find(c=>same(c.id,target));if(!car){target=null;s=await advance(page,5);continue;}
  const geometry=car.entry_geometry;assert(geometry?.doors?.length===4,'actual canonical Police door geometry');
  const door=geometry.doors.find(d=>d.n===1),along=(door.front+door.back)/2-.25,left=door.side*(geometry.width/2+.55);
  const goal=[car.x+Math.cos(car.h)*along-Math.sin(car.h)*left,car.y+Math.sin(car.h)*along+Math.cos(car.h)*left],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
  if(d<.4){
   const before=await page.evaluate(()=>({s:__rust.status(),draws:__rust.randomDraws()}));
   if(await page.evaluate(()=>__rust.interact())){
    const chosen=await page.evaluate(()=>__rust.status());assert(same(law(chosen).selected_E?.id,target),'ordinary priority selected a different real body');
    assert(await page.evaluate(()=>__rust.interact()));const cancelled=record('Police-chosen-E-canceled',await page.evaluate(()=>__rust.status()));
    assert(!law(cancelled).selected_E&&!cancelled.game.driving);assert.equal(await page.evaluate(()=>__rust.randomDraws()),before.draws,'unpublished choice cancellation consumed Source RNG');
    assert.deepEqual(law(cancelled).runtime.officers,law(before.s).runtime.officers,'cancellation detached actual crew');
    assert(await page.evaluate(()=>__rust.interact()));
    for(let n=0;n<600;n++){s=await advance(page,1);if(s.game.driving&&!s.game.boarding.play)break;}
    assert(s.game.driving&&same(s.streaming.physics.owned.controlled,target),'same selected Police ownership failed');entered=true;break;
   }
  }
  const turn=Math.atan2(Math.sin(Math.atan2(goal[1]-w.y,goal[0]-w.x)-w.h),Math.cos(Math.atan2(goal[1]-w.y,goal[0]-w.x)-w.h));await page.evaluate(turn=>__rust.orbit(turn,0),turn);s=await advance(page,5,{throttle:d<1?.3:.8});
  const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005?stalled+5:0;last=[s.game.walker.x,s.game.walker.y];assert(stalled<180,'actual Police door approach obstructed '+JSON.stringify({target,goal,walker:s.game.walker,car}));
 }
 assert(entered,'no genuine reachable Police opportunity on this ordinary route');
 s=record('Police-same-body-ordinary-E',s);const owned=s.streaming.physics.owned,epoch=s.streaming.physics.epoch;
 assert(owned.source_police_taken&&owned.kind==='police'&&owned.live);assert(s.streaming.physics.r2.owned_four_wheel.body_handle);
 assert(!law(s).runtime.cars.some(c=>same(c.id,target))&&!law(s).runtime.patrols.some(c=>same(c.id,target)),'controlled Police still has another car mover');
 const from=[s.game.car.x,s.game.car.y];s=await advance(page,75,{throttle:.25});assert(s.game.driving&&Math.hypot(s.game.car.x-from[0],s.game.car.y-from[1])>.5);s=await advance(page,180,{brake:true});
 await page.keyboard.press('x');s=await advance(page,1);assert.equal(s.game.car.beacon,'siren');
 if(s.audio.synth){assert(s.audio.synth.police.calls>0&&/^Queued/.test(s.audio.synth.police.siren),'same Source siren snapshot not submitted');assert(s.audio.synth.retained_bytes<=s.audio.synth.cpu_charge);}
 const raw=await page.evaluate(()=>__rust.saveSlot('hand:1700000000700',1700000000700)),saved=JSON.parse(raw);assert.equal(saved.car.type,'police');assert.equal(saved.car.variant,null);assert.equal(saved.car.damage,s.game.car.damage);assert.equal(saved.heat,city(s).wanted.heat);
 for(const v of ['third','eye','overhead']){await page.evaluate(async v=>{__rust.view(v);await __rust.step(1);},v);await page.screenshot({path:join(out,'Police-owned-'+v+'.png')});}
 assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);assert(!s.game.driving&&same(s.streaming.physics.owned.id,target)&&s.streaming.physics.owned.parked);
 const beforeRemount=city(s).wanted.heat;assert(await page.evaluate(()=>__rust.interact()));s=await advance(page,180);assert(s.game.driving&&same(s.streaming.physics.owned.controlled,target));assert(city(s).wanted.heat<=beforeRemount,'same Source-taken remount charged another theft');
 for(const fresh of [false,true]){if(fresh){await page.reload({waitUntil:'domcontentloaded'});await page.waitForFunction(()=>globalThis.__rust&&__rust.status().frames>0,null,{timeout:120000});}
  await page.evaluate(raw=>__rust.importSource(raw),raw);await page.evaluate(()=>__rust.resume());await page.waitForFunction(()=>__rust.status().streaming?.traffic?.police&&__rust.status().streaming.traffic.arrival.ready,null,{timeout:120000});
  s=record(fresh?'Police-fresh-Source-restore':'Police-menu-Source-restore',await advance(page,1));assert(s.game.driving&&s.streaming.physics.epoch>epoch&&s.streaming.physics.owned.source_police_taken);assert.equal(s.streaming.physics.owned.paint,saved.car.paint);assert.equal(s.game.car.damage,saved.car.damage);assert.equal(city(s).wanted.heat,saved.heat);
 }
 return{ordinary_E_cancel_same_body:true,source_id:target,actual_cab_three_views:true,drive_return_remount_once_crime:true,Source_menu_and_fresh_restore:true,full_five_star_policy:law(s).runtime.max_supported_stars,five_star_device_response_qualified:false};
}

// A real cycle exit/fall, then the same Source death and hospital return. This
// extends the occupied-cycle route above; no actor/health/position is injected.
export async function observeFatalRecovery(page,out,record,{backend}){
 let s=await page.evaluate(()=>__rust.status());const original=s;
 assert(s.game.driving&&s.streaming.physics.owned.kind==='moto','fatal continuation starts on the actual previously restored Moto');
 const epoch=s.streaming.physics.epoch,id=s.streaming.physics.owned.controlled,first=s.streaming.recovery.wasted,attempts=[];
 const sound=(await page.evaluate(()=>__rust.audioStatus())).on;
 if(sound)await page.keyboard.press('KeyM');
 const slot='hand:1700000000600',prior=await page.evaluate(slot=>localStorage.getItem('save:'+slot),slot);
 for(let round=0;round<8&&s.streaming.recovery.wasted===first;round++){
  // Ordinary lane assistance and throttle, on the actual current accepted road.
  for(let n=0;n<240&&s.game.driving;n+=4){
   s=await advance(page,4,{throttle:.8,run:true});
   if(s.streaming.recovery.wasted>first)break;
   const speed=Math.hypot(s.game.car.vx,s.game.car.vy),want=Math.min(28,(s.progress.health+1)/1.2);
   if(speed>=want){const before=s;assert(await page.evaluate(()=>__rust.interact()),'ordinary moving-cycle E refused');s=await page.evaluate(()=>__rust.status());
    assert(!s.game.driving,'moving-cycle E did not use the real return owner');
    assert(Math.abs(s.progress.health-Math.max(0,before.progress.health-speed*1.2))<1e-6,'actual Source exit health arithmetic');
    attempts.push({kind:'ordinary_cycle_exit',speed,health_before:before.progress.health,health_after:s.progress.health});break;
   }
  }
  if(s.streaming.recovery.wasted>first)break;
  if(!s.game.driving){
   attempts.push({kind:'actual_exit_or_controller_fall',health:s.progress.health,walker:s.game.walker});
   // Follow the same returned body and ordinary E priority (including bags).
   let mounted=false,stalled=0,last=[s.game.walker.x,s.game.walker.y];
   for(let n=0;n<1800;n+=4){
    if(s.streaming.recovery.wasted>first)break;
    const body=s.streaming.physics.owned.parked_pose,w=s.game.walker;
    assert(body&&same(body.id,id),'actual returned cycle/lease disappeared');
    const goal=[body.x-Math.sin(body.h)*.9,body.y+Math.cos(body.h)*.9],d=Math.hypot(goal[0]-w.x,goal[1]-w.y);
    if(d<.4){await page.evaluate(()=>__rust.interact());s=await advance(page,1);if(s.game.driving){assert(same(s.streaming.physics.owned.controlled,id));mounted=true;break;}}
    const turn=Math.atan2(Math.sin(Math.atan2(goal[1]-w.y,goal[0]-w.x)-w.h),Math.cos(Math.atan2(goal[1]-w.y,goal[0]-w.x)-w.h));
    await page.evaluate(turn=>__rust.orbit(turn,0),turn);s=await advance(page,4,{throttle:d<1?.3:.8});
    const moved=Math.hypot(s.game.walker.x-last[0],s.game.walker.y-last[1]);stalled=moved<.005&&s.game.walker.down<=0?stalled+4:0;last=[s.game.walker.x,s.game.walker.y];assert(stalled<180,'actual returned-cycle approach blocked');
   }
   assert(mounted||s.streaming.recovery.wasted>first,'same genuine cycle did not remount');
  }
 }
 s=record('actual-muted-cycle-wasted',s);assert.equal(s.streaming.recovery.wasted,first+1,'bounded real cycle route did not cause fatal injury');
 assert.equal(s.progress.health,0);assert(s.streaming.recovery.wasted_in>0&&s.streaming.recovery.frozen>0&&!s.game.driving&&s.game.walker.down>0);
 assert.equal(s.streaming.physics.epoch,epoch);assert.equal(city(s).wanted.heat,0);assert(!city(s).inspector||city(s).inspector.owed===0);
 assert.equal((await page.evaluate(()=>__rust.audioStatus())).on,false,'muted injury must still run gameplay');
 const rejected=await page.evaluate(async slot=>{try{await __rust.saveSlot(slot,1700000000600);return false;}catch{return true;}},slot);assert(rejected,'dead Source player saved before recovery');
 assert.equal(await page.evaluate(slot=>localStorage.getItem('save:'+slot),slot),prior,'busy save replaced existing slot');
 await page.evaluate(()=>__rust.pause(true));const held=await page.evaluate(()=>({s:__rust.status(),draws:__rust.randomDraws()}));
 const after=await advance(page,60,{throttle:1});assert.deepEqual(after.progress,held.s.progress);assert.deepEqual(after.streaming.recovery,held.s.streaming.recovery);assert.equal(await page.evaluate(()=>__rust.randomDraws()),held.draws);
 const failed=await page.evaluate(async()=>{try{await __rust.importSource('{broken');return false;}catch{return true;}});assert(failed);assert.deepEqual((await page.evaluate(()=>__rust.status())).streaming.recovery,held.s.streaming.recovery,'failed load reset the active death owner');
 for(const view of ['third','eye','overhead']){await page.evaluate(async view=>{__rust.view(view);await __rust.step(1);},view);await page.screenshot({path:join(out,'actual-wasted-'+view+'.png')});}
 // The existing graphics recovery is presentation-only, even while wasted.
 await page.evaluate(()=>__rust.destroyDevice());await page.waitForFunction(backend=>{const g=__rust.status().graphics;return backend==='webgpu'?g.callback_observed:g.destroyed_by_host&&g.lost;},backend,{timeout:10000});
 await page.evaluate(()=>__rust.recoverGraphics());s=await advance(page,1);assert.deepEqual(s.streaming.recovery,held.s.streaming.recovery);assert.deepEqual(s.progress,held.s.progress);assert.equal(s.streaming.physics.epoch,epoch);
 await page.evaluate(()=>__rust.pause(false));
 for(let n=0;n<300;n++){s=await advance(page,1);if(s.streaming.recovery.wasted_in<=0&&s.streaming.recovery.frozen<=0&&!s.streaming.recovery.hospital&&!city(s).police.arrest.active)break;}
 s=record('actual-wasted-same-Scene-return',s);assert.equal(s.progress.health,100);assert.equal(s.streaming.recovery.wasted,first+1);assert(!s.streaming.recovery.hospital&&!s.game.driving);assert.equal(s.streaming.physics.epoch,epoch);
 const jump=s.progress.clock-held.s.progress.clock;assert(jump>=4*3600&&jump<=12*3600+6,'Source hospital clock advance');assert.equal(s.progress.money,held.s.progress.money,'wasted must not charge arrest/Inspector debt');
 const saved=JSON.parse(await page.evaluate(()=>__rust.saveSlot('hand:1700000000800',1700000000800)));assert.equal(saved.health,100);assert.equal(saved.heat,0);
 if(sound)await page.keyboard.press('KeyM');
 return{cause:'genuine_cycle_exit_or_fall',attempts,same_scene_epoch:epoch,wasted:first+1,game_seconds:jump,muted_gameplay:true,pause_failedload_and_gpu_recovery_retained:true,Source_save_after_return:true,initial_health:original.progress.health};
}
