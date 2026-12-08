// Ordinary controls only. Root runs the serialized GPU check; --self-test is CPU-only.
import assert from 'node:assert/strict';
import {acceptedRenderSamples} from './rust-first-person-check.mjs';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,statSync,writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import ts from 'typescript';
import proj4 from 'proj4';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..');
const hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const clamp=(v,a=-1,b=1)=>Math.max(a,Math.min(b,v));
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=c=>Math.hypot(c.vx,c.vy);
const option=n=>process.argv.slice(2).find(a=>a.startsWith(`--${n}=`))?.slice(n.length+3);
const savePath=(p,s)=>join(p,`kv-${Buffer.from(`save:${s}`).toString('hex')}.json`);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,v){const s=JSON.stringify(v,null,2);assert(Buffer.byteLength(s)<=16*1024*1024,'evidence exceeds16MiB');writeFileSync(p,s);}
export function chooseTarget(s,requested,qualify){
  const rows=s.traffic?.state?.profiles;assert(Array.isArray(rows)&&rows.length<=1024,'actual bounded profiles required');
  const poses=s.traffic.poses??[];assert(poses.length<=1024);
  const candidates=requested?[rows.find(p=>key(p.id)===requested)]:rows.filter(p=>p.class==='sedan'&&p.supported_player_four_wheel);
  assert(candidates.length&&candidates[0],'no supported Sedan in the initial genuine cohort');
  for(const row of candidates){
    assert(row.class==='sedan'&&row.body_style==='default'&&row.supported_player_four_wheel&&row.variant?.id==='sedan','unsupported actual source Sedan profile');
    const pose=poses.find(p=>key(p.id)===key(row.id));assert(pose,'actual profile has no same-generation pose');
    const held=(s.traffic.state.held_actors??[]).some(id=>key(id)===key(row.id));
    const qualification=qualify?.(row,pose,held);
    if(qualification&&!qualification.eligible)continue;
    assert(!held,'initial target support unavailable');
    return {id:structuredClone(row.id),profile:structuredClone(row),initial:structuredClone(pose),...(qualification?{qualification}:{})};
  }
  assert.fail('no initial ahead/reachable/nonheld Sedan in the genuine cohort; no reseed or retarget');
}
export function validateStartSeed(seed,start,initial){
  assert(start==='foot'||start==='occupied','--start must be foot or occupied');
  assert(seed.v===2&&seed.area==='ujezd'&&seed.heat===0&&seed.weather?.kind==='clear'&&seed.weather.fixed,'use unchanged actual clear Source seed');
  if(start==='foot'){
    assert(seed.car===null&&seed.clock===43200,'foot start requires unchanged actual noon on-foot seed');
    assert(Math.hypot(initial[0]-2.7,initial[1]+184)<.003,'actual foot seed geography changed');
  }else{
    assert(seed.car?.type==='hatch'&&seed.car.variant===null&&!seed.car.ram&&!('box'in seed.car),'occupied start requires genuine supported original Hatch save');
    assert(Number.isFinite(seed.clock)&&seed.clock>=43200,'occupied seed must retain its actual noon-or-later Source clock');
  }
}
export function qualifyAhead(car,pose,held,roads){
  const f=[Math.cos(car.h),Math.sin(car.h)],dx=pose.x-car.x,dy=pose.y-car.y;
  assert([car.x,car.y,car.h,pose.x,pose.y,pose.h,pose.vx,pose.vy].every(Number.isFinite),'invalid actual initial body pose');
  const ahead=dx*f[0]+dy*f[1],distance=Math.hypot(dx,dy),predicted=[pose.x+3*pose.vx,pose.y+3*pose.vy];
  const proof={eligible:false,ahead,distance,three_second_position:predicted};
  if(held)return {...proof,reason:'native-held'};
  if(ahead<=2||distance>160||Math.abs(wrap(pose.h-car.h))>=.8)return {...proof,reason:'not-close-aligned-ahead'};
  // Declared coverage is an additional conservative observer check; actual Native
  // heldActors/step readiness remain authoritative, never replaced by this box.
  if(!roads.covered([car.x,car.y])||!roads.covered([pose.x,pose.y])||!roads.covered(predicted))return {...proof,reason:'declared-8m-footprint-or-lookahead'};
  let plan;
  try{plan=roads.plan(car,pose);}catch(e){if(!['no aligned actual directed road within15m','no connected directed route to the pinned real target'].includes(e.message))throw e;return {...proof,reason:e.message};}
  let length=0;
  for(let i=0;i<plan.pts.length;i++){
    if(!roads.covered(plan.pts[i]))return {...proof,reason:'directed-route-leaves-declared-8m-coverage'};
    if(i)length+=Math.hypot(plan.pts[i][0]-plan.pts[i-1][0],plan.pts[i][1]-plan.pts[i-1][1]);
  }
  if(length>160)return {...proof,reason:'directed-route-over160m',route_length:length};
  return {...proof,eligible:true,reason:'initial-native-ready-and-declared-route',route_length:length,roads:plan.ids};
}
function owners(s,id){const k=key(id);return (s.traffic?.poses??[]).filter(p=>key(p.id)===k).length+(s.motion?.poses??[]).filter(p=>key(p.id)===k).length+Number(key(s.player_vehicle?.id)===k);}
export function observeRelease(before,after,target){
  const events=after.motion?.events??[];assert(events.length<=1024);
  const releases=events.filter(e=>e.detached);
  assert(releases.every(e=>key(e.detached)===key(target.id)),'wrong actor released; target is never replaced');
  if(!releases.length)return null;
  assert.equal(releases.length,1,'duplicate target release');const e=releases[0];
  assert(before.traffic.poses.some(p=>key(p.id)===key(target.id)),'release did not transfer an existing agent');
  assert(e.a==='Foreground'||e.b==='Foreground','target release did not involve the real original Hatch');
  assert(!after.traffic.poses.some(p=>key(p.id)===key(target.id)),'target still owned by Traffic');
  const p=after.motion.poses.find(p=>key(p.id)===key(target.id));assert(p,'same released ID has no genuine loose pose');
  assert.equal(owners(after,target.id),1,'duplicate/missing released owner');
  assert(Number.isFinite(e.hit)&&e.hit>=0,'invalid actual contact');
  return {event:structuredClone(e),initial:structuredClone(p)};
}
function cabin(s,id){return s.player_vehicle?.loose_cabins?.find(p=>key(p.id)===key(id));}
function noDents(s,id){const c=cabin(s,id);assert(c?.empty&&c.car.class==='sedan','completed source vacancy unavailable');if(c.car.dents!=null)assert(Array.isArray(c.car.dents.blows),'actual dent snapshot malformed');assert(!(c.car.dents?.blows??[]).length,'generated dents require actual deformation; no clearing/bypass');return c.car;}
function steer(c,p,want){const v=speed(c),dx=p[0]-c.x,dy=p[1]-c.y,d=Math.hypot(dx,dy),e=wrap(Math.atan2(dy,dx)-c.h),curve=2*Math.sin(e)/Math.max(d,3),range=Math.min(Math.atan(2.42/5.28),.065+Math.atan(2.42*12/(v*v+1)));return {throttle:clamp((want-v)*.8),steer:clamp((Math.atan(2.42*curve)+.0027*v*v*curve)/range)};}
export async function sourceRoads(){
  // Original graph, lane offsets and junctions only. No offline-city collision raster.
  const source=read(join(root,'src/network.ts'),128*1024),levels=read(join(root,'src/roadLevels.ts'),64*1024);
  const compile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  const url=s=>`data:text/javascript;base64,${Buffer.from(s).toString('base64')}`;
  const compiled=compile(source.toString());assert(compiled.includes("'./roadLevels.ts'"),'source graph import changed');
  const N=await import(url(compiled.replace("'./roadLevels.ts'",JSON.stringify(url(compile(levels.toString()))))));
  const carSource=read(join(root,'src/car.ts'),512*1024),ast=ts.createSourceFile('car.ts',carSource.toString(),ts.ScriptTarget.Latest,true);
  const types=ast.statements.filter(ts.isVariableStatement).flatMap(s=>s.declarationList.declarations).find(d=>d.name.getText(ast)==='TYPES')?.initializer;
  const sedan=types?.properties?.find(p=>p.name?.getText(ast)==='sedan')?.initializer;
  const width=sedan?.properties?.find(p=>p.name?.getText(ast)==='W')?.initializer;assert(width&&ts.isNumericLiteral(width),'actual source Sedan width unavailable');const targetWidth=Number(width.text);
  const indexRaw=read(join(root,'public/data/ujezd_now/index.json'),4*1024*1024),index=JSON.parse(indexRaw),g=new N.DriveGraph(),inputs=[];let bytes=0,points=0;
  assert(index.tiles.length<=49,'bounded map tile count');
  for(const [i,j]of index.tiles){const file=`tiles/${i}_${j}.json`,raw=read(join(root,'public/data/ujezd_now',file),16*1024*1024);bytes+=raw.length;assert(bytes<=64*1024*1024,'map input cap');const t=JSON.parse(raw);assert(t.i===i&&t.j===j&&Array.isArray(t.drive));for(const e of t.drive){assert(Array.isArray(e.pts));points+=e.pts.length;assert(points<=262144,'drive point cap');}g.add(t.drive);assert(g.edges.length<=4096,'drive edge cap');inputs.push({file,sha256:hash(raw)});}
  const allowed=e=>!e.bridge&&!e.tunnel&&!['steps','path','footway','pedestrian','cycleway','busway','motorway','motorway_link'].includes(e.hw);
  function project(e,p){let best={distance:Infinity};for(let i=1;i<e.path.pts.length;i++){const a=e.path.pts[i-1],b=e.path.pts[i],dx=b[0]-a[0],dy=b[1]-a[1],l=Math.hypot(dx,dy);if(!l)continue;const u=clamp(((p[0]-a[0])*dx+(p[1]-a[1])*dy)/(l*l),0,1),x=a[0]+u*dx,y=a[1]+u*dy,d=Math.hypot(x-p[0],y-p[1]);if(d<best.distance)best={distance:d,s:e.path.cum[i-1]+u*l,ang:Math.atan2(dy,dx)};}return best;}
  function nearest(p,h){let best;for(const e of g.edges){if(!allowed(e)||!e.path.length)continue;const q=project(e,p),angle=Math.abs(wrap(q.ang-h));if(q.distance>15||angle>1.1)continue;const score=q.distance+6*(1-Math.cos(angle));if(!best||score<best.score)best={e,...q,score};}assert(best,'no aligned actual directed road within15m');return best;}
  function plan(car,target){
    const start=nearest([car.x,car.y],car.h),goal=nearest([target.x,target.y],target.h),distance=new Map([[start.e,0]]),previous=new Map(),open=new Set([start.e]);let chosen,work=0;
    while(open.size){assert(++work<=4096,'routing node cap');let at;for(const e of open)if(!at||distance.get(e)<distance.get(at))at=e;open.delete(at);if(at===goal.e&&(at!==start.e||goal.s>=start.s-2)){chosen=at;break;}const all=(g.out.get(at.v)??[]).filter(allowed),forward=all.filter(e=>e!==at.twin);for(const next of forward.length?forward:all){const cost=distance.get(at)+next.path.length+1;if(cost<(distance.get(next)??Infinity)){distance.set(next,cost);previous.set(next,at);open.add(next);}}}
    assert(chosen,'no connected directed route to the pinned real target');const edges=[chosen];while(edges[0]!==start.e){assert(edges.length<=128);edges.unshift(previous.get(edges[0]));assert(edges[0]);}
    const pts=[];const append=(path,from,to)=>{for(let s=from;s<to;s+=3){const p=path.at(s);pts.push([p.x,p.y]);assert(pts.length<=8192);}const p=path.at(to);pts.push([p.x,p.y]);};
    for(let i=0;i<edges.length;i++){const e=edges[i],prev=edges[i-1],next=edges[i+1],from=prev?N.junctionTrim(prev,e):start.s,to=next?Math.max(from,e.path.length-N.junctionTrim(e,next)):Math.max(from,goal.s);append(e.path,from,to);if(next){const curve=N.junctionCurve(e.path.at(to),next.path.at(N.junctionTrim(e,next)));append(curve,0,curve.length);}}
    return {pts,ids:edges.map(e=>e.id),cursor:0};
  }
  function glance(target,playerWidth){const q=nearest([target.x,target.y],target.h),e=q.e;assert(Number.isFinite(playerWidth)&&playerWidth>0);for(const lateral of [1.6,-1.6])if(Math.abs(e.laneOffset)+targetWidth/2<=e.width/2&&Math.abs(e.laneOffset-lateral)+playerWidth/2<=e.width/2)return {lateral,road:e.id,width:e.width,lane_offset:e.laneOffset,target_width:targetWidth,player_width:playerWidth};return null;}
  const declared=new Set(index.tiles.map(([i,j])=>i+'_'+j));
  const covered=point=>[-8,0,8].every(dx=>[-8,0,8].every(dy=>{const x=point[0]+dx,y=point[1]+dy;return Number.isFinite(x)&&Number.isFinite(y)&&x>=-index.origin[0]&&y>=-index.origin[1]&&x<=index.size[0]-index.origin[0]&&y<=index.size[1]-index.origin[1]&&declared.has(Math.floor((x+index.origin[0])/index.tile)+'_'+Math.floor((y+index.origin[1])/index.tile));}));
  return {plan,glance,covered,provenance:{network_sha256:hash(source),road_levels_sha256:hash(levels),car_source_sha256:hash(carSource),index_sha256:hash(indexRaw),inputs,edges:g.edges.length},index};
}
export function selfTest(){
  const id={slot:1,generation:1},other={slot:1,generation:2},profile={id,class:'sedan',body_style:'default',variant:{id:'sedan',name:'actual source name'},supported_player_four_wheel:true},pose={id,x:0,y:0};
  const s={traffic:{state:{profiles:[profile],held_actors:[]},poses:[pose]},motion:{poses:[],events:[]}};assert.deepEqual(chooseTarget(s).id,id);assert.throws(()=>chooseTarget({...s,traffic:{...s.traffic,poses:[{id:other}]}}));assert.throws(()=>chooseTarget({...s,traffic:{...s.traffic,state:{...s.traffic.state,held_actors:[id]}}}));
  const after={traffic:{poses:[]},motion:{poses:[pose],events:[{a:'Foreground',b:'City',detached:id,hit:1.5}]}};assert(observeRelease(s,after,{id}));assert.throws(()=>observeRelease(s,{...after,motion:{...after.motion,events:[{...after.motion.events[0],detached:other}]}},{id}));assert.throws(()=>observeRelease(s,{...after,traffic:{poses:[pose]}},{id}));
  assert.throws(()=>noDents({player_vehicle:{loose_cabins:[{id,empty:true,car:{class:'sedan',dents:{blows:[{depth:.02}]}}}]}},id));
  const seed={v:2,area:'ujezd',clock:43200,car:null,heat:0,weather:{kind:'clear',fixed:true}};
  validateStartSeed(seed,'foot',[2.7,-184]);
  const occupied={...seed,clock:43278.66666692309,car:{type:'hatch',variant:null,ram:false,paint:'#a03f3f'}};
  const before=JSON.stringify(occupied);validateStartSeed(occupied,'occupied',[16.7,-508.6]);assert.equal(JSON.stringify(occupied),before);
  assert.throws(()=>validateStartSeed(occupied,'foot',[2.7,-184]));
  assert.throws(()=>validateStartSeed({...occupied,clock:0},'occupied',[16.7,-508.6]));
  assert.throws(()=>validateStartSeed({...occupied,car:{type:'sedan',variant:null}},'occupied',[16.7,-508.6]));
  const car={x:0,y:0,h:0},ahead={x:20,y:0,h:0,vx:2,vy:0};
  const roads={covered:()=>true,plan:()=>({pts:[[0,0],[20,0]],ids:['observer-only']})};
  assert(qualifyAhead(car,ahead,false,roads).eligible);
  assert.equal(qualifyAhead(car,ahead,true,roads).reason,'native-held');
  assert(!qualifyAhead(car,{...ahead,x:-20},false,roads).eligible);
  assert(!qualifyAhead(car,{...ahead,h:Math.PI},false,roads).eligible);
  assert(!qualifyAhead(car,ahead,false,{...roads,covered:p=>p[0]<25}).eligible,'three-second lookahead must refuse declared boundary');
  assert(!qualifyAhead(car,ahead,false,{...roads,plan:()=>{throw Error('no connected directed route to the pinned real target')}}).eligible);
  assert.throws(()=>qualifyAhead(car,ahead,false,{...roads,plan:()=>{throw Error('routing node cap')}}),'resource errors cannot become candidate absence');
  const second={slot:2,generation:1},cohort={traffic:{state:{profiles:[profile,{...profile,id:second}],held_actors:[id]},poses:[pose,{...pose,id:second}]}};
  assert.deepEqual(chooseTarget(cohort,undefined,(_r,_p,held)=>({eligible:!held})).id,second);
  assert.throws(()=>chooseTarget(cohort,key(id),()=>({eligible:true})),'requested held actor cannot be overridden');
  assert.throws(()=>chooseTarget(cohort,undefined,()=>({eligible:false})),'no fallback population/retarget');

}
async function main(){
  assert(process.argv.slice(2).every(a=>/^--(?:seed-profile|seed-slot|near-traffic-cache|facade-cache|binary|target|start)=/.test(a)),'unsupported argument; fixed fast-muted correctness only');
  assert(option('near-traffic-cache'),'--near-traffic-cache=FILE required');
  const seedProfile=resolve(root,option('seed-profile')??'docs/evidence/rust-traffic-smoke/1796071307065-18068/profile'),seedSlot=option('seed-slot')??'hand:1',start=option('start')??'foot';assert(start==='foot'||start==='occupied');assert(/^hand:\d+$/.test(seedSlot)||(start==='occupied'&&seedSlot==='auto'));
  const seedRaw=read(savePath(seedProfile,seedSlot),1024*1024),seed=JSON.parse(seedRaw),validator=await sourceValidator();assert(validator.upgrade(seed),'actual save.ts rejected seed');
  const roads=await sourceRoads(),[w,s,e,n]=roads.index.bbox_wgs84,projection=`+proj=tmerc +lat_0=${(s+n)/2} +lon_0=${(w+e)/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`,initial=proj4('EPSG:4326',projection,[seed.lon,seed.lat]);validateStartSeed(seed,start,initial);assert(roads.covered(initial),'initial saved body lacks declared8m footprint; no fallback placement');
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024)),near=resolve(root,option('near-traffic-cache')),nearHash=hash(read(near,32*1024*1024)),seedHash=hash(seedRaw),requested=option('target');assert(!requested||/^\d{1,4}:[1-9]\d{0,9}$/.test(requested),'target is slot:generation');
  const out=join(root,'docs/evidence/rust-contact-entry-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(join(out,'profile'),{recursive:true});const profile=join(out,'profile');writeFileSync(savePath(profile,'hand:1'),seedRaw,{flag:'wx'});
  let child,done,port,confirmed=false,exited=false,closed=false,overflow=false,log='',logBytes=0,last,deadline,aborted=false,error,passed=false,target,release,plans=0;const trace=[],captures=[],selection=[];
  const signals=['SIGINT','SIGTERM','SIGHUP'],before=new Map(signals.map(s=>[s,process.listeners(s)])),lease=await checkIn('bench','Exclusive native ordinary same-lease traffic contact entry (not performance)');for(const sig of signals)for(const l of process.listeners(sig))if(!before.get(sig).includes(l))process.removeListener(sig,l);
  const interrupt=()=>{aborted=true;if(child&&!exited)child.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted awaiting exclusive device; no child launched'});lease.out();process.exit(130);}};for(const sig of signals)process.on(sig,interrupt);
  function bounded(){assert(!aborted,'interrupted');assert(Date.now()<deadline,'whole scenario deadline');assert(!overflow,'owned log exceeded4MiB');assert(!exited,'owned child exited');}
  async function call(c){bounded();assert(confirmed,'only confirmed owned child may receive commands');last=await send(c,port);return last;}
  function valid(s){bounded();assert(s.handling==='physical'&&s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'actual foreground support unavailable/blocked');assert(!s.camera_blocked&&s.follow_camera?.error===null&&s.presentation_error===null);assert(s.traffic?.requested,'actual traffic requested status absent');if(s.traffic.state)assert.equal(s.traffic.state.fault,null);if(s.motion)assert.equal(s.motion.fault,null);assert(!s.tile_errors?.length);const ids=[...(s.traffic.poses??[]),...(s.motion?.poses??[])].map(p=>key(p.id));if(s.player_vehicle?.id)ids.push(key(s.player_vehicle.id));assert.equal(new Set(ids).size,ids.length,'duplicate body lifetime');return s;}
  const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
  function mark(label,s=last){assert(trace.length<160,'trace cap');trace.push({label,elapsed:s.game.elapsed,game:s.game,profiles:s.traffic.state?.profiles??null,held:s.traffic.state?.held_actors??null,motion:s.motion,player_vehicle:s.player_vehicle});}
  async function ready(label,generation=0){const until=Date.now()+90000;while(Date.now()<until){const s=await call({op:'status'});if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&s.graphics.generation>=generation&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted){valid(s);mark(label,s);return s;}await sleep(30);}throw Error(`readiness timeout: ${label}`);}
  async function shot(label,view){await call({op:'view',view});const s=await step({},1);await call({op:'capture',path:join(out,`${label}.png`)});const m=JSON.parse(read(join(out,`${label}.json`),16*1024*1024));assert.equal(m.capture_samples,acceptedRenderSamples(m));captures.push({label,view,camera:m.camera,id:s.player_vehicle.id});return s;}
  function actor(s){return s.traffic.poses.find(p=>key(p.id)===key(target.id))??s.motion?.poses?.find(p=>key(p.id)===key(target.id));}
  async function drive(input){const before=last,s=await step(input,1),r=observeRelease(before,s,target);if(r){assert(!release,'release replay');release=r;mark('actual-target-contact-release',s);}else if(!release){assert.equal(s.game.collisions,before.game.collisions,'unqualified contact/wall collision before target release');assert(actor(s),'pinned target retired/disappeared');const p=s.traffic.state.profiles.find(p=>key(p.id)===key(target.id));assert.deepEqual(p,target.profile,'pinned actual profile changed');if(Math.hypot(actor(s).x-s.game.car.x,actor(s).y-s.game.car.y)<40)assert(!s.traffic.state.held_actors.some(id=>key(id)===key(target.id)),'near target terrain unavailable');}return s;}
  async function walkTo(point){await call({op:'view',view:'third'});let s=last;for(let i=0;i<1800;i++){const dx=point[0]-s.game.walker.x,dy=point[1]-s.game.walker.y,d=Math.hypot(dx,dy);if(d<.25)return s;await call({op:'orbit',yaw:wrap(Math.atan2(dy,dx)-s.game.walker.h),pitch:0});s=await step({throttle:clamp(d,0,.7)},1);assert(!s.game.driving);assert(actor(s),'released target retired while walking');}throw Error('ordinary walking could not reach actual target door');}
  try{
    await lease.take();assert(!aborted);deadline=Date.now()+300000;
    const reserve=createServer();await new Promise((r,j)=>{reserve.once('error',j);reserve.listen(0,'127.0.0.1',r);});port=reserve.address().port;await new Promise((r,j)=>reserve.close(e=>e?j(e):r()));
    const args=['--stream','--traffic','--source-atmosphere','--near-traffic-cache',near,'--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--resume','hand:1','--test-port',String(port),'--width','960','--height','640',...(option('facade-cache')?['--facade-cache',resolve(root,option('facade-cache'))]:[])];
    child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});let launchError;done=new Promise(r=>{child.on('error',e=>{exited=true;launchError=String(e);});child.on('exit',()=>{exited=true;});child.on('close',(code,signal)=>{closed=true;r({code,signal,error:launchError});});});const append=b=>{logBytes+=b.length;if(logBytes>4*1024*1024){overflow=true;child.kill();}else log+=b.toString();};child.stdout.on('data',append);child.stderr.on('data',append);
    const until=Date.now()+20000;while(Date.now()<until){bounded();if(log.replace(/\x1b\[[0-9;]*m/g,'').split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){confirmed=true;break;}await sleep(30);}assert(confirmed,'owned dynamic API port not confirmed');
    let s=await ready(start==='occupied'?'genuine-occupied-cold-source':'cold-noon-foot');assert(!s.game.boarding.play&&s.game.driving===(start==='occupied'));assert.equal(s.progress.clock,seed.clock,'cold resume changed actual Source clock before any step');if(start==='occupied'){assert(s.game.car.class==='hatch'&&!s.player_vehicle?.id);assert(Math.hypot(s.game.car.x-initial[0],s.game.car.y-initial[1])<.003,'occupied resume changed actual saved geography');assert(Math.abs(wrap(s.game.car.h-(90-seed.heading)*Math.PI/180))<1e-8,'occupied resume changed actual saved heading');}for(let i=0;i<60&&!s.traffic.state?.initialized;i++)s=await step({},1);assert.equal(s.game.collisions,0,'unqualified contact occurred before initial target selection');mark('initial-real-cohort',s);target=chooseTarget(s,requested,start==='occupied'?((row,pose,held)=>{bounded();const check=qualifyAhead(s.game.car,pose,held,roads);selection.push({id:row.id,...check});return check;}):undefined);assert(s.motion,'actual contact owner not installed');mark('initial-real-profile-pinned',s);json(join(out,'target.json'),target);
    if(start==='foot'){
    s=await step({throttle:1},45);s=await call({op:'interact'});assert(s.game.boarding.play,'ordinary hatch entry did not start');for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await step({},1);assert(s.game.driving&&!s.game.boarding.play);mark('original-hatch-occupied',s);
    // Proven ordinary three-point manoeuvre; no heading/position assignment.
    const h=s.game.car.h;let turned=0,prior=h;for(const [angle,direction,turn]of[[1.2,1,1],[2.5,-1,-1],[Math.PI,1,1]]){for(let i=0;i<2400&&turned<angle&&!release;i++){const c=s.game.car,f=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);s=await drive({throttle:clamp((direction*.75-f)*1.2,-.5,.5),steer:turn});turned+=wrap(s.game.car.h-prior);prior=s.game.car.h;}assert(!release,'contact during parking manoeuvre, not the planned intercept');assert(turned>=angle,'parking turn failed');for(let i=0;i<180;i++)s=await drive({handbrake:true});turned+=wrap(s.game.car.h-prior);prior=s.game.car.h;}assert(Math.abs(wrap(s.game.car.h-h-Math.PI))<.2);mark('ordinary-south-parking-turn',s);
    }else{assert(s.game.driving&&!s.game.boarding.play&&s.game.car.class==='hatch'&&!s.player_vehicle?.id,'occupied Source resume must keep actual original Hatch, quick-seat and foreground role');mark('genuine-occupied-start-without-parking-turn',s);}
    let plan;
    for(let i=0;i<30000&&!release;i++){
      const p=actor(s);assert(p,'pinned target retired');const c=s.game.car,d=Math.hypot(p.x-c.x,p.y-c.y);let aim,want;
      if(d<32&&Math.abs(wrap(p.h-c.h))<.8){const fx=Math.cos(p.h),fy=Math.sin(p.h),left=[-fy,fx],along=(c.x-p.x)*fx+(c.y-p.y)*fy,g=roads.glance(p,c.interaction_geometry.width);assert(along<6,'passed pinned target without a qualified release');if(g){aim=[p.x+fx*3+left[0]*g.lateral,p.y+fy*3+left[1]*g.lateral];want=clamp(speed(p)+(along< -2?4.5:2),2,16);if(!target.glance)target.glance=g;}else{aim=[p.x-fx*10,p.y-fy*10];want=clamp(speed(p)+clamp(-along-10,-2,2),0,9);}}
      else{if(!plan||i%60===0){assert(++plans<=500,'route plan cap');plan=roads.plan(c,p);}let nearest=plan.cursor,best=Infinity;for(let k=plan.cursor;k<Math.min(plan.pts.length,plan.cursor+10);k++){const d=Math.hypot(plan.pts[k][0]-c.x,plan.pts[k][1]-c.y);if(d<best){best=d;nearest=k;}}assert(best<12,'left actual planned road corridor');plan.cursor=nearest;aim=plan.pts[Math.min(nearest+2,plan.pts.length-1)];want=Math.abs(wrap(Math.atan2(aim[1]-c.y,aim[0]-c.x)-c.h))>.25?4.5:9;}
      s=await drive(steer(c,aim,want));if(i%600===599)mark(`pursuit-${(i+1)/60}s`,s);
    }
    assert(release,'bounded ordinary intercept produced no target release');noDents(s,target.id);
    for(let i=0;i<1800;i++){const p=actor(s);assert(p,'released target retired');if(speed(s.game.car)<.15&&speed(p)<.15)break;const c=s.game.car,f=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);s=await drive({throttle:Math.abs(f)>.3?-Math.sign(f):0,handbrake:true});}assert(speed(s.game.car)<.3&&speed(actor(s))<.3,'actual coast/stop timeout');noDents(s,target.id);mark('real-target-coasted-stopped',s);
    s=await call({op:'interact'});assert(s.game.boarding.play,'original hatch exit was not timed');for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await step({},1);assert(!s.game.driving&&!s.game.boarding.play);
    const c=noDents(s,target.id),door=c.interaction_geometry?.doors?.find(d=>d.n<=2);assert(door,'actual authored front door missing');const along=(door.front+door.back)/2-.25,left=door.side*(c.interaction_geometry.width/2+.55),point=[c.x+Math.cos(c.h)*along-Math.sin(c.h)*left,c.y+Math.sin(c.h)*along+Math.cos(c.h)*left];s=await walkTo(point);noDents(s,target.id);s=await shot('released-body-third','third');await call({op:'view',view:'eye'});await call({op:'orbit',yaw:wrap(Math.atan2(c.y-s.game.walker.y,c.x-s.game.walker.x)-s.game.walker.h),pitch:-.2});s=await shot('released-body-pedestrian-eye','eye');assert(s.camera.eye[1]-s.ground>1.4&&s.camera.eye[1]-s.ground<2.1,'not actual pedestrian eye height');s=await shot('released-body-overhead','overhead');await call({op:'view',view:'third'});
    s=await call({op:'interact'});assert(key(s.player_vehicle.id)===key(target.id)&&s.player_vehicle.phase==='Entering'&&s.game.boarding.play,'ordinary E did not start genuine same-body approach; readiness may be unavailable');mark('same-id-approach-started',s);s=await call({op:'interact'});assert(!s.player_vehicle.id&&cabin(s,target.id)?.empty,'approach cancel did not return same empty lease');s=await call({op:'interact'});for(let i=0;i<600&&(!s.game.driving||s.game.boarding.play);i++)s=await step({},1);assert(s.game.driving&&s.player_vehicle.phase==='Seated'&&key(s.player_vehicle.id)===key(target.id));assert.equal(owners(s,target.id),1);assert.equal(s.game.car.variant.name,target.profile.variant.name);mark('same-id-source-seated',s);await shot('occupied-third','third');
    s=await call({op:'pause_menu',action:'toggle'});const frozen=structuredClone({game:s.game,progress:s.progress,id:s.player_vehicle.id});s=await step({throttle:1},120);assert.deepEqual({game:s.game,progress:s.progress,id:s.player_vehicle.id},frozen,'pause advanced gameplay/lease');const generation=s.graphics.generation;await call({op:'gpu_destroy'});s=await ready('same-id-gpu-recovered',generation+1);assert.deepEqual({game:s.game,progress:s.progress,id:s.player_vehicle.id},frozen,'GPU recovery changed source owner');s=await call({op:'pause_menu',action:'close'});assert(!s.game.paused);assert.equal(key(s.player_vehicle.id),key(target.id));passed=true;
  }catch(e){error=e;}
  finally{
    try{
      if(child&&!exited){
        if(confirmed)try{await send({op:'shutdown'},port);}catch{}
        await Promise.race([done,sleep(3000)]);
        if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}
      }
      if(child){
        const result=await Promise.race([done,sleep(3000).then(()=>null)]);
        assert(result&&closed&&result.code===0&&!result.error,'owned child failed/cleanup incomplete');
        assert(!/panicked|uncaptured GPU error/i.test(log),'native panic/GPU fault');
      }
      assert.equal(hash(read(savePath(seedProfile,seedSlot),1024*1024)),seedHash,'source seed changed');
      assert.equal(hash(read(binary,512*1024*1024)),binaryHash,'binary changed during check');
      assert.equal(hash(read(near,32*1024*1024)),nearHash,'near-body input changed during check');
      if(passed){
        const saved=validator.upgrade(JSON.parse(read(savePath(profile,'auto'),1024*1024)));
        assert(saved&&saved.car?.type==='sedan'&&saved.car.variant===target.profile.variant.name,'actual shutdown save lost the captured supported body');
      }
    }catch(e){passed=false;error??=e;}
    try{
      writeFileSync(join(out,'native.log'),log);
      json(join(out,'last.json'),{last,trace,captures});
      json(join(out,'result.json'),{passed:passed&&!error&&!aborted,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,scope:'one actual initial supported Sedan, source contact-release and same-lease ordinary E; no theft/parking/population claim',binary,binary_sha256:binaryHash,near_cache:near,near_sha256:nearHash,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,start,source_seed_clock:seed.clock,initial,selection,patched_fields:[],source_validator_sha256:validator.sha256,harness_sha256:hash(read(new URL(import.meta.url),128*1024)),roads:roads.provenance,target,release,plans,fixed_steps:fixed.stats,pid:child?.pid,args:child?.spawnargs?.slice(1),cleanup_observed:closed,interrupted:aborted,trace,captures,error:error?.stack??null});
    }finally{for(const sig of signals)process.removeListener(sig,interrupt);lease.out();}
  }
  if(error)throw error;assert(passed,'scenario did not complete');console.log(`Passed native ordinary contact entry: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){selfTest();console.log('Contact-entry observer CPU self-test passed (no game/device).');}else await main();}
