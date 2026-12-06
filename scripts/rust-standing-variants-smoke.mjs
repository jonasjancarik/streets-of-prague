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
import {pointer} from './rust-ui-pointer-check.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const read=(p,max=8*1024*1024)=>{assert(statSync(p).size<=max);return readFileSync(p);};
const json=(p,v)=>{const s=JSON.stringify(v,null,2);assert(Buffer.byteLength(s)<=16*1024*1024);writeFileSync(p,s);};
export function audit(sourceRoot=root){
 const data=join(sourceRoot,'public/data/ujezd_now'),tile=JSON.parse(read(join(data,'tiles/2_1.json'))),edge=tile.walk.find(e=>e.id==='1295555756>8525186768>0');
 assert(edge&&edge.hw==='service'&&!edge.bridge&&!edge.tunnel&&!(edge.level??0));assert.deepEqual(edge.pts,[[-43.15,-256.61],[-77.53,-258.67]]);
 const point=[-52.7834358215332,-250.83172607421875],a=edge.pts[0],b=edge.pts[1],d=b.map((v,k)=>v-a[k]),t=((point[0]-a[0])*d[0]+(point[1]-a[1])*d[1])/(d[0]**2+d[1]**2),road=a.map((v,k)=>v+t*d[k]);assert(t>0&&t<1&&Math.hypot(point[0]-road[0],point[1]-road[1])<7);
 const cold=[1.24,-244.6],roadEdge=tile.drive.find(e=>e.id==='25674684>25674988>0');assert(roadEdge&&roadEdge.name==='Zborovská'&&roadEdge.pts.some(p=>p[0]===cold[0]&&p[1]===cold[1]));
 const entry=tile.walk.find(e=>e.id==='1295555726>9233510765>0'),south=tile.walk.find(e=>e.id==='1295555726>1295555731>0'),north=tile.walk.find(e=>e.id==='1295555731>1295555756>0');assert([entry,south,north].every(e=>e&&e.hw==='service'&&!e.bridge&&!e.tunnel&&!(e.level??0)));
 const roadEnd=roadEdge.pts.find(p=>p[0]===4.94&&p[1]===-315.48);assert(roadEnd);const drive={road_edge:roadEdge.id,service_edges:[entry.id,south.id,north.id],points:[roadEnd,...entry.pts.toReversed(),...south.pts.slice(1),...north.pts.slice(1),point]};drive.points=drive.points.filter((p,i,a)=>i===0||p[0]!==a[i-1][0]||p[1]!==a[i-1][1]);
 const files=['tiles/2_0.json','tiles/2_0.height.bin.gz','tiles/2_0.ipr.bin.gz','index.json','street-furniture.json','lamps.bin.gz','tiles/2_1.json','tiles/2_1.height.bin.gz','tiles/2_1.ipr.bin.gz',...['2_0','2_1'].flatMap(id=>['.tin.bin.gz','.levels.bin.gz'].map(suffix=>'tiles/'+id+suffix))];
 const lawn=Object.fromEntries(['lawn','meadow','dtm_green'].map(k=>[k,(tile.areas[k]??[]).filter(p=>p[0].some(q=>Math.hypot(q[0]-road[0],q[1]-road[1])<24)).length]));assert(lawn.lawn>0);const nearbyOffers=tile.trees.filter(p=>Math.hypot(p[0]-road[0],p[1]-road[1])<22);assert(nearbyOffers.length>0);
 const southTile=JSON.parse(read(join(data,'tiles/2_0.json'))),leafTree=southTile.trees.find(t=>t[0]===-48.3&&t[1]===-311.2);assert(leafTree&&!(leafTree[2]===1),'actual deciduous service-road offer');
 const leafEdge=[...tile.walk,...southTile.walk].find(e=>e.id==='1295555724>1295555726>0');assert(leafEdge&&!leafEdge.bridge&&!leafEdge.tunnel&&!(leafEdge.level??0),'actual ordinary litter footway');
 let leafPoint,leafDistance=Infinity;for(let i=1;i<leafEdge.pts.length;i++){const a=leafEdge.pts[i-1],b=leafEdge.pts[i],dx=b[0]-a[0],dy=b[1]-a[1],u=Math.max(0,Math.min(1,((leafTree[0]-a[0])*dx+(leafTree[1]-a[1])*dy)/(dx*dx+dy*dy))),p=[a[0]+u*dx,a[1]+u*dy],d=Math.hypot(p[0]-leafTree[0],p[1]-leafTree[1]);if(d<leafDistance){leafDistance=d;leafPoint=p;}}assert(leafDistance>3&&leafDistance<5);
 const ironwork={tile:[2,1],point:[-46.4,-219.5],kind:0,footway:'3974466947>13095006376>0',footpoint:[-46.693691823605114,-215.43764777192175]};const ironEdge=tile.walk.find(e=>e.id===ironwork.footway);assert(ironEdge&&!ironEdge.bridge&&!ironEdge.tunnel&&!(ironEdge.level??0),'actual ordinary casting footway');assert(tile.utility.some(m=>m[0]===ironwork.point[0]&&m[1]===ironwork.point[1]&&m[2]===ironwork.kind));ironwork.images=Object.fromEntries(['ironwork.webp','ironwork-normal.webp'].map(p=>{const b=read(join(sourceRoot,'public',p));return[p,{bytes:b.length,sha256:hash(b)}];}));
 const litter={tile:[2,0],tree:leafTree.slice(0,5),footway:leafEdge.id,point:leafPoint,tree_to_footway:leafDistance,scope:'Requires actual grouped deciduous tree, Source season, real open finite-curvature floor, nonzero accepted leaves and real draw/recovery; raw offer alone is not readiness'};
 return{ironwork,street_detail_source:{lawn,nearby_raw_offers:nearbyOffers.length,nearby_raw_conifers:nearbyOffers.filter(t=>t[2]===1).length,litter,grass_asset:'grass-blades.webp',geometry_qualified_by:'actual runtime Source footing/grid/height/fence and grouped standing instances'},area:'ujezd',tile:[2,1],ordinal:96,source_kind:1,point,cold,road,edge:edge.id,drive,expected:{tough:2.5,give:.15,flat:true},inputs:Object.fromEntries(files.map(p=>{if(!existsSync(join(data,p))){assert(/\.(tin|levels)\.bin\.gz$/.test(p),'required Source input absent');return[p,{absent:true}];}const b=read(join(data,p));return[p,{bytes:b.length,sha256:hash(b)}];})),scope:'Authentic Source shrub96 generated by current actual2_1 standing producer, real Zborovská and southern service-road/foot approach and R2 car contact, Hedge cue, counted grid release, retained flatten TPV/Eye/top and paused GPU recovery. Conifer snap/fixedWall also have focused actualSource/R2 cases; their ordinary device scope remains separate.'};
}
export async function main(args=process.argv.slice(2)){
 assert(args.every(a=>a.startsWith('--binary=')||a==='--street-detail'||a==='--ironwork'));const streetDetail=args.includes('--street-detail'),ironwork=args.includes('--ironwork'),source=audit(),binary=resolve(root,args.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
 assert(!(streetDetail&&ironwork),'choose one bounded presentation extension');
 const out=join(root,'docs/evidence/rust-standing-variants',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);const lease=await checkIn('bench','Actual Source shrub contact and same-pose recovery');
 let child,done,port,confirmed=false,exited=false,log='',last,error,passed=false,deadline;const trace=[],pictures=[];let driving=null,litterRecovery=null;
 const body=s=>s.standing_trees?.nearest?.find(t=>t&&t.ordinal===source.ordinal&&t.tile.join('_')==='2_1');
 const hit=s=>s.physics.trunks?.last_snap?.ordinal===source.ordinal?s.physics.trunks.last_snap:null;
 const valid=s=>{last=s;assert.equal(s.handling,'physical');assert(!s.error&&!s.failure&&!s.physics.error&&!s.physics.scene?.fault);assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_error===null&&!s.tile_errors?.length,JSON.stringify({ground:s.ground_ready,blocked:s.blocked,camera:s.camera_blocked,presentation:s.presentation_error,tiles:s.tile_errors,point:[s.game.walker.x,s.game.walker.y],batch:s.batch}));assert(!s.standing_trees?.error&&!s.standing_trees?.view_error);if(streetDetail)assert(!s.street_detail?.error,s.street_detail?.error);if(ironwork)assert(!s.ironwork?.error,s.ironwork?.error);last=s;return s;};
 const call=async c=>{
  assert(confirmed&&!exited&&Date.now()<deadline,'bounded owned child');let s=await send(c,port);
  // A read-only walking query may demand new ground. Let its real jobs
  // acknowledge before checking readiness; do not advance a hidden step.
  const held=s.game&&[s.progress.clock,s.game.elapsed,s.game.walker.x,s.game.walker.y],until=Date.now()+90000;
  while(c.op==='walk_route'&&!s.ground_ready){
   assert(Date.now()<until,'walking query ground preparation remained unready');
   await waitFor(q=>{assert(!q.error&&!q.failure&&!q.physics.error&&!q.physics.scene?.fault&&!q.tile_errors?.length);return q.ground_ready&&q.physics.ready;},'actual walking query ground');
   s=await send(c,port);assert.deepEqual([s.progress.clock,s.game.elapsed,s.game.walker.x,s.game.walker.y],held,'read-only ground preparation moved the walker or clock');
  }return s;
 };const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
 const mark=(label,s=last)=>{assert(trace.length<32);trace.push({label,game:s.game,physics:s.physics.trunks,standing:s.standing_trees,audio:s.audio.crashes,graphics:s.graphics,ironwork:s.ironwork});};
 async function waitFor(test,label){const end=Date.now()+90000;while(Date.now()<end){const s=await call({op:'status'});last=s;if(s.game&&test(s))return valid(s);await sleep(30);}throw Error('bounded real standing readiness: '+label);}
 // Genuine Core WalkingWay connectors keep the real trees/bench/parked-car
 // geometry in the approach. The authored footway has a tree beside it.
 let walkLeg=0,walkReceipts=0,walkBytes=0;
 const recordWalkRoute=r=>{const b=Buffer.from(JSON.stringify(r));assert(walkReceipts<64&&b.length<2*1024*1024&&walkBytes+b.length<=8*1024*1024);walkBytes+=b.length;const file='source-walk-'+walkReceipts+++'.json';writeFileSync(join(out,file),b);return{path:file,bytes:b.length,sha256:hash(b)};};
 async function walk(point,tolerance=.2){assert(walkLeg<(streetDetail?3:2));await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:point,goalLevel:0,label:'standing-'+walkLeg++,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<tolerance,guard:valid});return call({op:'status'});}
 async function streetSetting(wanted){
  const ui=pointer(call),before=await call({op:'status'}),held={clock:before.progress.clock,game:before.game,steps:before.physics.scene.steps},inputs=structuredClone(before.settings.graphics.source_inputs);
  await call({op:'pause_menu',action:'toggle'});await ui.item('pause',5);await ui.item('settings',2);await ui.surfaces();let s=await ui.ready('settings',(_,s)=>s.settings.page==='Materials');assert(s.settings.graphics.material_controls.street_detail_ready,'actual complete street owner unavailable');await ui.item('settings',2);s=await call({op:'status'});assert.equal(s.settings.graphics.view.refused,null,s.settings.graphics.last_error);assert.equal(s.settings.graphics.material_controls.street_detail,wanted);const current=structuredClone(s.settings.graphics.source_inputs);current.tier=inputs.tier;current.street_detail=inputs.street_detail;assert.deepEqual(current,inputs,'street detail changed unrelated Source quality');const custom=JSON.parse(read(join(profile,'kv-'+Buffer.from('graphicsCustom').toString('hex')+'.json')));assert.equal(custom.streetDetail,wanted);assert.equal(s.graphics.generation,before.graphics.generation);assert.deepEqual({clock:s.progress.clock,game:{...s.game,paused:held.game.paused},steps:s.physics.scene.steps},held,'street detail moved paused bodies or clock');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.shortcut('settings','Escape');await ui.item('pause',0);
  if(!wanted){const path=join(out,'street-detail-off-eye.png');await call({op:'capture',path});const raw=JSON.parse(read(join(out,'street-detail-off-eye.json')));assert.equal(raw.capture_draw.street_grass_draws,0);assert.equal(raw.capture_draw.street_litter_draws,0);assert.equal(raw.capture_draw.hedge_skin_draws,0);assert.equal(raw.capture_draw.hedge_leaf_draws,0);pictures.push({label:'street-detail-off-eye',camera:raw.camera,draw:raw.capture_draw});}mark('Source-street-detail-'+wanted,s);
 }
 async function shot(label,view,target,litterRequired=false){await call({op:'view',view});let s=await step({handbrake:last.game.driving},12);if(view!=='overhead'){const p=s.game.driving?s.game.car:s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({handbrake:s.game.driving},12);}if(streetDetail&&view!=='overhead')await waitFor(s=>s.street_detail?.ready&&(litterRequired?s.street_detail.litter_leaves>0:s.street_detail.grass_cards>0)&&!s.street_detail.recovering,'Source '+(litterRequired?'deciduous litter':'lawn grass')+' current recipe/recovery');const path=join(out,label+'.png');valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,label+'.json')));if(streetDetail){if(view==='overhead'){assert.equal(raw.capture_draw.street_grass_draws,0);assert.equal(raw.capture_draw.street_litter_draws,0);}else{if(litterRequired)assert(raw.capture_draw.street_litter_draws>0,'genuine deciduous litter draw missing');else assert(raw.capture_draw.street_grass_draws>0,'genuine lawn grass draw missing');}}assert(raw.capture_draw.standing_tree_instances>0&&raw.capture_draw.standing_tree_draws>0,'actual Source standing draw missing');assert(read(path).length>1000);pictures.push({label,camera:raw.camera,draw:raw.capture_draw,body:body(raw),standing:raw.standing_trees});return raw;}
 try{
  await lease.take();deadline=Date.now()+300000;const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));port=server.address().port;await new Promise(r=>server.close(r));
  const launch=['--stream','--source-atmosphere','--rapier-r1','--rapier-r2','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile','2_1','--at='+source.cold.join(','),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];
  child=spawn(binary,launch,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});done=new Promise(r=>{child.once('error',e=>{error=e;exited=true;r();});child.once('close',(code,signal)=>{exited=true;if(code!==0&&!error)error=Error('native exit '+code+'/'+signal);r();});});for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>4*1024*1024){error=Error('owned log bound');child.kill();}else log+=b;});
  const end=Date.now()+20000;while(Date.now()<end&&!confirmed){assert(!exited,log);confirmed=confirmsPort(log,port);if(!confirmed)await sleep(30);}assert(confirmed,'owned native port');
  let s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.ground_ready&&s.physics.ready&&s.physics.r2_ready&&s.standing_trees?.bank_ready,'cold actual Source world');
  assert(!s.game.driving);assert(Math.hypot(s.game.car.x-source.cold[0],s.game.car.y-source.cold[1])<20,'actual cold Hatch is outside the authenticated road setup');
  if(ironwork){
   const target=source.ironwork;await walk(target.footpoint);await call({op:'view',view:'eye'});await step({},1);
   const casting=q=>q.ironwork?.placements?.find(p=>Math.hypot(p.point[0]-target.point[0],p.point[1]-target.point[1])<.001);
   s=await waitFor(q=>q.ironwork?.ready&&!q.ironwork.wait&&casting(q),'actual post-kerb48-nearest Source casting');
   assert(s.ironwork.candidates>=s.ironwork.render.rows&&s.ironwork.render.rows<=48);assert.equal(s.ironwork.radius,s.settings.graphics.source_inputs.street.castings);assert(s.ironwork.receiver_only&&!s.ironwork.mirrored);
   const accepted=casting(s),aim=[target.point[0],accepted.height+.012,-target.point[1]];
   const ironShot=async(label,view)=>{await call({op:'view',view});let q=await step({},12);if(view!=='overhead'){const p=q.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-aim[2]-p.y,aim[0]-p.x)-p.h),pitch:Math.atan2(aim[1]-q.camera.eye[1],Math.hypot(aim[0]-q.camera.eye[0],aim[2]-q.camera.eye[2]))});await step({},12);await waitFor(q=>q.ironwork?.ready&&!q.ironwork.wait&&casting(q),'actual casting current page');}const path=join(out,label+'.png');await call({op:'capture',path});const raw=JSON.parse(read(join(out,label+'.json')));assert(read(path).length>1000);if(view==='overhead')assert.equal(raw.capture_draw.ironwork_instances,0,'Source overhead uses the existing flat utility marks');else{assert(raw.capture_draw.ironwork_instances>0&&raw.capture_draw.ironwork_draws>0);assert(casting(raw));}pictures.push({label,camera:raw.camera,draw:raw.capture_draw,ironwork:raw.ironwork});return raw;};
   for(const view of ['third','eye','overhead'])await ironShot('source-castings-'+view,view);
   await call({op:'view',view:'eye'});await step({},1);s=await waitFor(q=>q.ironwork?.ready&&!q.ironwork.wait&&casting(q),'accepted casting before pause');
   s=await call({op:'pause_menu',action:'toggle'});const held={clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps},generation=s.graphics.generation;assert(s.game.paused);const images=s.ironwork.render.image_sizes;await call({op:'gpu_destroy'});
   s=await waitFor(q=>q.ready&&q.graphics.ready&&!q.graphics.initializing&&q.graphics.generation>generation&&q.ironwork?.ready&&!q.ironwork.wait&&casting(q),'paid casting GPU recreation/current page republication');assert.deepEqual({clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps},held);assert.deepEqual(s.ironwork.render.image_sizes,images);assert.deepEqual(casting(s),accepted);await ironShot('source-castings-recovered-eye','eye');mark('source-ironwork-retained-recovery');
  }else{
  if(streetDetail){
   const leaf=source.street_detail_source.litter,day=s.progress.season,t=Math.max(0,Math.min(1,(day-258)/(309-258)));assert(t*t*(3-2*t)>.4,'ordinary litter route requires actual Source autumn/winter turn, without weather injection');
   await walk(leaf.point);await call({op:'view',view:'eye'});await step({},1);
   s=await waitFor(s=>s.street_detail?.ready&&s.street_detail.litter_leaves>0&&!s.street_detail.recovering,'actual grouped deciduous service-road litter');
   const tree=s.standing_trees.nearest.find(t=>[0,3].includes(t.source_kind)&&Math.hypot(t.root[0]-leaf.tree[0],t.root[2]-leaf.tree[1])<.05);assert(tree,'authentic grouped deciduous tree missing at service footway');
   const leafTarget=[leaf.tree[0],tree.ground+.02,-leaf.tree[1]];
   await streetSetting(false);await streetSetting(true);
   for(const view of ['third','eye','overhead'])await shot('service-litter-'+view,view,leafTarget,true);
   s=await call({op:'pause_menu',action:'toggle'});const held={clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps},generation=s.graphics.generation;assert(s.game.paused);await call({op:'gpu_destroy'});
   s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.ground_ready&&s.physics.ready&&s.street_detail?.litter_leaves>0&&!s.street_detail.recovering,'same Source current litter GPU recreation');assert(s.game.paused);assert.deepEqual({clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps},held,'litter GPU recovery changed body or Source clock');
   await shot('service-litter-paused-recovered-eye','eye',leafTarget,true);litterRecovery={source:leaf,tree,leaves:s.street_detail.litter_leaves,paused_body_clock:true};mark('actual-deciduous-litter-retained-recovery');await call({op:'pause_menu',action:'toggle'});
  }
  await walk(source.road);await call({op:'view',view:'eye'});await step({},1);s=await waitFor(s=>!!body(s),'actual nearby Source shrub after ordinary foot approach');let shrub=body(s);
  assert.equal(shrub.source_kind,1);assert(!shrub.down);assert.deepEqual([shrub.breakable.tough,shrub.breakable.give,shrub.breakable.flat],[2.5,.15,true]);assert(Math.hypot(shrub.root[0]-source.point[0],shrub.root[2]-source.point[1])<.05,'actual standing producer changed');
  if(streetDetail)await waitFor(s=>s.street_detail?.ready&&s.street_detail.grass_cards>0&&!s.street_detail.recovering,'actual Home lawn (litter may legitimately be absent under conifers)');
  const target=[source.point[0],shrub.ground+.5,-source.point[1]];for(const view of ['third','eye','overhead'])await shot('shrub-standing-'+view,view,target);mark('actual-shrub-standing');
  await walk(nearestFrontDoor(s));s=await call({op:'interact'});for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(s.game.driving&&!s.game.boarding.play,'ordinary actual Hatch entry');
  const start=[s.game.car.x,s.game.car.y],points=source.drive.points,ang=Math.atan2(points[0][1]-start[1],points[0][0]-start[0]),direction=Math.cos(ang-s.game.car.h)>=0?1:-1;let snapped=false,segment=0,best=Infinity,stalled=0;
  driving={start,direction,source:source.drive,steps:0,samples:[],closest:Infinity,peak_speed:0};
  const nearRoad=c=>{let best=Infinity;for(let i=0;i<points.length;i++){const a=i?points[i-1]:start,b=points[i],dx=b[0]-a[0],dy=b[1]-a[1],u=Math.max(0,Math.min(1,((c.x-a[0])*dx+(c.y-a[1])*dy)/(dx*dx+dy*dy)));best=Math.min(best,Math.hypot(c.x-a[0]-u*dx,c.y-a[1]-u*dy));}return best;};
  for(let n=0;n<3600;n++){
   const virtual=direction>0?s:{...s,game:{...s.game,car:{...s.game.car,h:s.game.car.h+Math.PI}}},control=pursuit(virtual,segment,start,points,{cruise:7,turnSpeed:2.5,arrival:.05,earlyCornerBrake:true});
   if(control.reached){segment++;best=Infinity;stalled=0;assert(segment<points.length,'actual car reached Source shrub centre without contact');continue;}
   const input={throttle:control.input.throttle*direction,steer:control.input.steer*direction};s=await step(input,1);driving.steps++;
   const c=s.game.car,d=Math.hypot(c.x-points[segment][0],c.y-points[segment][1]);driving.closest=Math.min(driving.closest,Math.hypot(c.x-source.point[0],c.y-source.point[1]));driving.peak_speed=Math.max(driving.peak_speed,Math.hypot(c.vx,c.vy));if(n%60===0&&driving.samples.length<64)driving.samples.push({step:n,segment,input,position:[c.x,c.y],heading:c.h,velocity:[c.vx,c.vy],damage:c.damage,trunks:s.physics.trunks?.active});
   if(hit(s)){snapped=true;break;}assert(nearRoad(c)<12,'actual car left the bounded authored road/service approach');if(d<best-.03){best=d;stalled=0;}else stalled++;assert(stalled<300,'actual authored service-road approach is obstructed');
  }
  assert(snapped,'ordinary actual R2 car did not flatten Source shrub');assert.equal(hit(s).flat,true);assert.equal(hit(s).mass,60);assert.equal(hit(s).give,.15);assert(s.game.car.damage>0);await step({handbrake:true},90);s=await call({op:'status'});assert.equal(s.audio.device,false,'this accelerated muted scenario must not claim audio output');mark('actual-shrub-solved-contact');
  s=await call({op:'interact'});for(let n=0;n<360&&(s.game.driving||s.game.boarding.play);n++)s=await step({handbrake:true},1);assert(!s.game.driving&&!s.game.boarding.play,'ordinary actual exit for pedestrian view');s=await waitFor(s=>body(s)?.down,'same Source current flattened pose');
  for(const view of ['third','eye','overhead'])await shot('shrub-flattened-'+view,view,target);
  if(!streetDetail){
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held={clock:s.progress.clock,game:s.game,tree:body(s),hit:hit(s),steps:s.physics.scene.steps},generation=s.graphics.generation;await call({op:'gpu_destroy'});
  s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.ground_ready&&s.physics.ready&&body(s)?.down,'same Source pose/ground/frame GPU recreation');assert(s.game.paused);assert.deepEqual({clock:s.progress.clock,game:s.game,tree:body(s),hit:hit(s),steps:s.physics.scene.steps},held,'GPU recovery changed paused Source fall/identity');await shot('shrub-paused-recovered-eye','eye',target);mark('actual-shrub-retained-pose-recovery');
  }
  }
  await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;
 }catch(e){error=e;}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
  assert.equal(hash(read(binary,512*1024*1024)),binaryHash);writeFileSync(join(out,'native.log'),log);if(last)json(join(out,'last.json'),last);json(join(out,'result.json'),{passed:passed&&!error,source,street_detail_requested:streetDetail,ironwork_requested:ironwork,litter_recovery:litterRecovery,binary,binary_sha256:binaryHash,trace,pictures,driving,fixed_steps:fixed.stats,cleanup_observed:exited,visual_review_required:true,performance_qualified:false,audio_device_qualified:false,audio_output:{qualified:false,reason:'Muted accelerated run: no Sound owner/queue; actual Source flat receipt is retained, Hedge output remains a separate audio checkpoint'},error:error?.stack??null});lease.out();
 }if(error)throw error;console.log('Passed ordinary Source shrub; review '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(audit()));else await main();}
