// Real Source moorings + ordinary walking/pedalling. No actor/boat pose commands.
import assert from 'node:assert/strict';
import {sourceDetailPolicy,detailShots} from './rust-source-detail-reach.mjs';
import {walkSourceRoute,walkingCruiseSteps} from './rust-courier-walk.mjs';
import {trafficDetours} from './rust-bus-traffic-walk.mjs';
import {treeDetours} from './rust-rapier-underpass-tree-walk.mjs';
export const BOAT_START=[-4011.4125089311196,1735.1710945044194];
const distance=(s,p)=>Math.hypot(s.game.walker.x-p[0],s.game.walker.y-p[1]);
export function boat(s){const b=s.boat;assert(b?.requested&&b.ready&&!b.error&&!b.gpu_error,JSON.stringify({error:b?.error,gpu_error:b?.gpu_error,hold:b?.hold}));assert.equal(b.profile,'actual_source_boats');assert.equal(b.epoch,s.pause_menu.scene_epoch);assert.equal(b.boats.length,13);assert.equal(b.boats.filter(b=>b.kind==='cruise').length,4);assert(b.render&&b.render.bytes<=8*1024*1024);assert(!s.game.driving&&!s.game.boarding.play);return b;}
function seated(s,id){const b=boat(s);assert(b.active&&b.rider===id);const p=b.boats[id];assert(p.live&&p.kind!=='cruise'&&Number.isFinite(p.z));assert.equal(s.game.walker.x,p.x);assert.equal(s.game.walker.y,p.y);assert.equal(s.game.walker.h,p.h);assert.equal(s.game.walker.vx,0);assert.equal(s.game.walker.vy,0);return p;}
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function measuredSwanMooring(s,id,bank){const p=s.boat?.boats?.[id];return id===6&&p?.kind==='swan'&&p.live&&p.moored&&Math.hypot(p.x+3988.0035384769685,p.y-2238.98492311576)<.003&&Math.abs(wrap(p.h-Math.PI/2))<1e-8&&p.v===0&&p.w===0&&Math.hypot(bank[0]+3984.5535384769687,bank[1]-2238.98492311576)<.003;}
// Only this genuine Source Swan6 mooring has the measured reverse/turn corridor.
export function swanMooringStart(s,id,bank){
 const p=boat(s).boats[id];assert(id===6&&p.kind==='swan'&&p.live&&p.moored&&!s.boat.active&&s.boat.near===id,'measured departure requires the actual boardable moored Swan6');
 assert(Math.hypot(p.x+3988.0035384769685,p.y-2238.98492311576)<.003&&Math.abs(wrap(p.h-Math.PI/2))<1e-8&&p.v===0&&p.w===0,'another Swan pose has no measured departure');
 assert(Math.hypot(bank[0]+3984.5535384769687,bank[1]-2238.98492311576)<.003,'another Swan bank has no measured departure');
 return{epoch:s.boat.epoch,id,point:[p.x,p.y],heading:p.h,bank:[...bank]};
}
export function swanHullProbes(point,h){
 assert(point.length===2&&point.every(Number.isFinite)&&Number.isFinite(h));const c=Math.cos(h),s=Math.sin(h);
 // Exact Source SPECS.swan (3.4x1.9) and boats.ts fits seven-probe footprint.
 return[[2.7,0],[-2.7,1.45],[-2.7,-1.45],[0,1.45],[0,-1.45],[1.62,.87],[1.62,-.87]].map(([f,r])=>[point[0]+c*f+s*r,point[1]+s*f-c*r]);
}
// Same ordinary Source Shift/W controls; the measured dry segment remains the
// authority. Near corners retain the original one-tick/.04m settling policy.
export function quayControl(s,goal,stalled=0){
 const d=distance(s,goal);assert(Number.isFinite(d)&&d>=0&&goal.length===2&&goal.every(Number.isFinite));
 const run=d>3&&stalled===0;
 return{input:{throttle:run?1:Math.min(.4,d*1.5/3.6),run},count:d>3?walkingCruiseSteps(s,goal,{stalled}):1};
}
// Read-only Source nearestWalkable ring-zero proof. Dry/nonblocked alone is
// insufficient: a nonzero cell may restore to a different bank on cold load.
export function bankCheckpoint(s,id,bank,probes){
 boat(s);assert(!s.boat.active&&s.boat.near===id&&s.boat.boats[id]?.kind==='swan');
 assert(!s.game.paused&&!s.game.walker.flight&&s.game.walker_support.level===0);
 const p=s.physics,w=s.game.walker;
 assert(s.ready&&s.ground_ready&&!s.blocked&&Number.isFinite(s.ground)&&p?.ready&&p.r2_ready&&!p.error&&!p.held_source_prefix&&!p.r2_consumer_wait&&p.epoch===s.pause_menu.scene_epoch,'bank checkpoint requires actual current Foot/R2 support');
 assert(Number.isInteger(p.scene?.steps)&&[w.x,w.y,w.h,w.vx,w.vy,s.progress.clock,s.progress.money,s.progress.health].every(Number.isFinite));
 assert(bank.length===2&&bank.every(Number.isFinite)&&Math.hypot(w.x-bank[0],w.y-bank[1])<=4.5,'bank checkpoint is not the current reachable Source landing');assert.deepEqual(s.boat.moorings.find(m=>m.id===id)?.bank,bank,'bank checkpoint names another actual mooring');
 const offsets=[[0,0],[1,0],[-1,0],[0,1],[0,-1]];assert.equal(probes.length,offsets.length);
 for(let n=0;n<offsets.length;n++){const q=probes[n],g=q.surface;assert.deepEqual(q.point,[w.x+offsets[n][0],w.y+offsets[n][1]]);assert(g.ready&&typeof g.water==='boolean'&&Number.isFinite(g.height)&&Number.isInteger(g.cell)&&g.cell>=0&&g.cell<=255,'bank checkpoint Source probe unready');if(n===0)assert(g.water===false&&g.cell!==255,'bank checkpoint lacks real dry Source support');}
 return{kind:'ordinary Native Foot save before E',id,epoch:p.epoch,scene_step:p.scene.steps,point:[w.x,w.y],bank:[...bank],clock:s.progress.clock,money:s.progress.money,health:s.progress.health,source_nearest_walkable_ring0:probes.every(q=>q.surface.cell===0&&q.surface.water===false),probes};
}
export async function observeBoats({call,step,mark,shot,pauseResume,saveMidRide,saveBankCheckpoint,recordWalkRoute,routeTrees,kinds=['pedal','swan']}){
 assert(kinds.length>0&&kinds.length<=2&&new Set(kinds).size===kinds.length&&kinds.every(k=>k==='pedal'||k==='swan'));
 shot=detailShots(shot,'boat',50,undefined);
 let s=await call({op:'status'});boat(s);sourceDetailPolicy(s,'boat',50,undefined);const money=s.progress.money,health=s.progress.health,completed=[];let quayRefusal=null;const trafficBypass=trafficDetours({controlBatch:3});
 // Authenticated existing footway points and dry lower-quay corridors. The
 // nearest graph endpoint is ABOVE a real retaining wall; it is not a landing.
 // SAME live standing trees and bench receipts are included in these paths.
 // Source five probes plus all ±.05m pose offsets were checked every .1m;
 // settle the actual footway entry before turning, then retain .04m waypoint bounds.

 async function clearSegment(from,to){
  const d=Math.hypot(to[0]-from[0],to[1]-from[1]),n=Math.max(1,Math.ceil(d/.25));assert(n<=1000,'bounded measured quay segment');let previous=null,queries=0;
  for(let k=0;k<=n;k++){const t=k/n,p=[from[0]+(to[0]-from[0])*t,from[1]+(to[1]-from[1])*t];let height;
   for(const a of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){const g=await call({op:'surface',x:p[0]+a[0],y:p[1]+a[1],level:0});queries++;if(!g.ready||g.water!==false||g.cell===255||!Number.isFinite(g.height)){quayRefusal={from,to,sample:[k,n],centre:p,probe:[p[0]+a[0],p[1]+a[1]],surface:{ready:g.ready,water:g.water,cell:g.cell,base_cell:g.base_cell,height:g.height}};mark('boat-quay-surface-refusal',{...s,boat_quay_refusal:quayRefusal});return null;}height??=g.height;}
   if(previous!==null&&Math.abs(height-previous)>.45){quayRefusal={from,to,sample:[k,n],centre:p,previous,height};mark('boat-quay-height-refusal',{...s,boat_quay_refusal:quayRefusal});return null;}previous=height;
  }return queries;
 }
 async function localWalk(points,label,{board=null,optionalStart=false}={}){
  s=await call({op:'view',view:'eye'});let steps=0,queries=0,orbits=0,batches=0,maxBatch=0;const from=[s.game.walker.x,s.game.walker.y];
  for(const goal of points){if(board!==null&&s.boat.near===board)break;const start=[s.game.walker.x,s.game.walker.y],d=distance(s,goal);const proof=await clearSegment(start,goal);if(proof===null&&optionalStart&&steps===0)return false;assert(proof!==null,'actual quay corridor changed or is obstructed: '+JSON.stringify(quayRefusal));queries+=proof;
   const maxSteps=Math.ceil((d/1.44*1.5+4)*60);let segmentSteps=0,best=Infinity,stalled=0;
   while(distance(s,goal)>.04&&(board===null||s.boat.near!==board)){assert(segmentSteps<maxSteps&&stalled<180,'actual local quay approach obstructed');boat(s);assert(!s.boat.active&&!s.game.driving&&!s.game.paused&&!s.game.boarding.play&&!s.game.walker.flight&&s.game.walker_support.level===0);const before=distance(s,goal),w=s.game.walker,h=Math.atan2(goal[1]-w.y,goal[0]-w.x)-w.h,yaw=Math.atan2(Math.sin(h),Math.cos(h));if(Math.abs(yaw)>1e-4){s=await call({op:'orbit',yaw,pitch:0});orbits++;}const control=quayControl(s,goal,stalled),count=Math.min(control.count,maxSteps-segmentSteps);s=await step(control.input,count);assert.equal(s.progress.money,money);assert.equal(s.progress.health,health,'ordinary bank approach changed health');steps+=count;segmentSteps+=count;batches++;maxBatch=Math.max(maxBatch,count);if(before<best-.02){best=before;stalled=0;}else stalled+=count;}
  }mark(label,{...s,courier_walk:{kind:'ordinary controls on current GroundView dry-bank connector; no WalkingWay edge',from,points,surface_queries:queries,steps,batches,max_batch:maxBatch,orbit_requests:orbits,pace:"ordinary Source Shift/W on dry straight; original slow corner settling"}});return true;
 }
 async function approach(id,bank,label){
  let proof;const epoch=s.pause_menu.scene_epoch,clock=s.progress.clock;for(let attempt=0;attempt<32;attempt++){const before={clock:s.progress.clock,money:s.progress.money,rng:s.boat.rng,boats:structuredClone(s.boat.boats)};s=await call({op:'boat_approach',id,epoch});assert(!s.error,s.error);assert.deepEqual({clock:s.progress.clock,money:s.progress.money,rng:s.boat.rng,boats:s.boat.boats},before,'read-only boat approach advanced Source world/boat/RNG');const receipt=s.boat_approach;assert(receipt&&receipt.epoch===epoch&&receipt.id===id);proof=receipt.query;if(proof.state==='ready')break;assert(['missing','unready'].includes(proof.state),'actual boat approach refused: '+JSON.stringify(proof));mark('boat-current-bank-support',{...s,boat_approach:receipt});s=await step({},1);}assert.equal(proof?.state,'ready','bounded current boat bank support did not settle');assert.equal(proof.revision,s.navigation.revision);const actual=boat(s).moorings.find(m=>m.id===id);assert(actual&&Math.hypot(...proof.bank.map((v,i)=>v-actual.bank[i]))<.05);const points=proof.points,entry=points[0];assert(points.length>=2&&points.length<=8192&&Math.hypot(...points.at(-1).map((v,i)=>v-proof.bank[i]))<1e-8);mark(label+'-actual-access',{...s,boat_approach:{...s.boat_approach,started_clock:clock}});
  // A genuine saved Foot can already be at this lower bank. Prove only its
  // short current dry corridor; do not walk back to a distant graph entrance.
  const localStart=[s.game.walker.x,s.game.walker.y];
  if(distance(s,bank)<=12&&(s.boat.near===id||await localWalk([bank],label+'-nearby-dry-bank',{board:id,optionalStart:true}))){assert.equal(s.boat.near,id,'actual nearby bank is not boardable');await call({op:'boat_approach',epoch});return[localStart,bank];}
  if(distance(s,entry)>.25){let treeBypass;await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:entry,goalLevel:0,label:label+'-real-footway',endpointGap:.5,pace:'run',arrived:s=>distance(s,entry)<=.25,guard:s=>{boat(s);assert(!s.boat.active);},
   qualifyWay:(_s,way)=>{treeBypass??=treeDetours({authoredTrees:routeTrees?routeTrees(way):null});},
   onObstruction:async context=>(await trafficBypass.onObstruction(context))||(await treeBypass.onObstruction(context)),
   stepAllowance:way=>({profile:'actual_boat_footway_length',max_steps:Math.max(7200,Math.ceil((way.length/3.6*1.5+30)*60))})});s=await call({op:'status'});}
  await localWalk(points,label,{board:id});assert.equal(s.boat.near,id,'actual clear landing is not boardable');await call({op:'boat_approach',epoch});return points;
 }
 async function returnToFootway(points,label){
  const reverse=points.toReversed();let join=-1;for(let n=0;n<reverse.length;n++){if(distance(s,reverse[n])<=12&&await clearSegment([s.game.walker.x,s.game.walker.y],reverse[n])!==null)join=n;}assert(join>=0,'actual returned landing cannot join its measured dry bank');await localWalk(reverse.slice(join),label);
 }
 for(const kind of kinds){
  let waited=0,target;
  while(!(target=boat(s).moorings?.filter(m=>m.kind===kind).sort((a,b)=>distance(s,a.bank)-distance(s,b.bank))[0])){assert(waited<3600,'Source mooring not available in the actual loaded neighborhood');s=await step({},6);waited+=6;}
  if(kind==='pedal'){assert(boat(s).boats.some(b=>b.kind==='cruise'&&b.live),'actual wide fairway must admit ambient cruises');mark('boat-source-ambient-courses',s);await shot('boat-ambient-shore-top','overhead');s=await call({op:'status'});}
  const id=target.id;assert(id>=4&&id<13);const corridor=await approach(id,target.bank,`boat-${kind}-ordinary-bank`);
  if(kind==='swan'){assert.equal(typeof saveBankCheckpoint,'function','genuine land save hook required before Swan boarding');await saveBankCheckpoint({money,id,bank:target.bank});s=await call({op:'status'});boat(s);assert(!s.boat.active&&s.boat.near===id,'land save lost the current boardable Swan');}
  const departure=kind==='swan'&&measuredSwanMooring(s,id,target.bank)?swanMooringStart(s,id,target.bank):null;
  s=await call({op:'boat',key:'interact'});assert(s.boat.active&&s.boat.rider===id);s=await step({},1);let p=seated(s,id);assert.equal(s.progress.money,money,'pedal boats have no invented fare');
  await shot(`boat-${kind}-eye`,'eye');await shot(`boat-${kind}-third`,'third');await shot(`boat-${kind}-top`,'overhead');s=await call({op:'status'});p=seated(s,id);
  if(departure){
   assert(s.boat.epoch===departure.epoch&&Math.hypot(p.x-departure.point[0],p.y-departure.point[1])<.003&&Math.abs(wrap(p.h-departure.heading))<1e-8&&p.v===0&&p.w===0,'capturing changed the authenticated mooring');
   const clock=s.progress.clock,phase=p.phase;let reverse=0,turn=0;
   async function move(input,count){s=await step(input,count);p=seated(s,id);assert.equal(s.boat.epoch,departure.epoch);assert.equal(s.progress.money,money);assert.equal(s.progress.health,health);assert(Math.abs((p.phase-phase)-(s.progress.clock-clock))<1e-6,'departure must use the sole Source boat/world clock');}
   async function wetHull(label){const point=[p.x,p.y],heading=p.h,at=s.progress.clock,probes=[];for(const q of swanHullProbes(point,heading)){const g=await call({op:'surface',x:q[0],y:q[1]});assert(g.ready&&g.water===true,'current Source Swan hull is outside loaded open water');probes.push(q);}s=await call({op:'status'});p=seated(s,id);assert.equal(s.progress.clock,at);assert.deepEqual([p.x,p.y,p.h],[...point,heading],'read-only hull queries moved the boat');mark(label,{...s,boat_departure:{...departure,probes}});}
   async function settle(){let ticks=0;while(Math.abs(p.v)>=.02||Math.abs(p.w)>=.02){assert(ticks<120,'ordinary neutral boat settling failed');await move({},6);ticks+=6;}}
   await wetHull('boat-swan-moored-hull');let best=0,stalled=0;
   while(Math.hypot(p.x-departure.point[0],p.y-departure.point[1])<4){assert(reverse<600&&stalled<90,'ordinary S departure has no actual water progress');await move({throttle:-1},6);reverse+=6;const d=Math.hypot(p.x-departure.point[0],p.y-departure.point[1]);if(d>best+.01){best=d;stalled=0;}else stalled+=6;}
   await settle();await wetHull('boat-swan-reversed-turning-room');best=Infinity;stalled=0;
   while(Math.abs(wrap(Math.PI-p.h))>.01||Math.abs(p.w)>=.02){assert(turn<600&&stalled<90,'ordinary quarter-turn has no actual water progress');const e=wrap(Math.PI-p.h);await move({steer:Math.max(-1,Math.min(1,4*e-1.5*p.w))},6);turn+=6;const left=Math.abs(wrap(Math.PI-p.h));if(left<best-.0001){best=left;stalled=0;}else stalled+=6;}
   await settle();await wetHull('boat-swan-westward-hull');mark('boat-swan-ordinary-departure',{...s,boat_departure:{...departure,reverse_ticks:reverse,turn_ticks:turn,point:[p.x,p.y],heading:p.h}});
  }
  const origin=[p.x,p.y],clock=s.progress.clock,phase=p.phase;let forward=0;
  let bestForward=0,forwardStalled=0;
  while(distance(s,origin)<8){assert(forward<1800&&forwardStalled<90,'ordinary W pedalling blocked by actual bank/water');s=await step({throttle:1},6);forward+=6;seated(s,id);const d=distance(s,origin);if(d>bestForward+.01){bestForward=d;forwardStalled=0;}else forwardStalled+=6;}
  for(let n=0;n<120;n+=6)s=await step({},6);p=seated(s,id);assert(p.v>=0&&p.v<.02);assert(Math.abs((p.phase-phase)-(s.progress.clock-clock))<1e-6,'boat must update once on the shared Source world clock');
  const beforeTurn=p.h;let turnSign=null;
  for(const sign of [1,-1]){s=await step({steer:sign*.25},4);const dh=Math.atan2(Math.sin(seated(s,id).h-beforeTurn),Math.cos(seated(s,id).h-beforeTurn));if(Math.abs(dh)>.001){turnSign=sign;break;}}
  assert(turnSign!==null,'actual A/D steering has no clear direction here');s=await step({steer:-turnSign*.25},4);assert(Math.abs(Math.atan2(Math.sin(seated(s,id).h-beforeTurn),Math.cos(seated(s,id).h-beforeTurn)))<.003,'opposite steering must restore actual heading');
  if(kind==='swan'){await saveMidRide(money);s=await pauseResume(s);seated(s,id);}
  let reversed=0;const drivePoint=[p.x,p.y];
  if(departure){
   // Return along the proven water corridor, then approach the SAME actual
   // mooring bank. A westward cruise cannot assume a new bank at its latitude.
   const epoch=s.boat.epoch,returnClock=s.progress.clock,returnPhase=seated(s,id).phase;let tail=0;
   async function move(input){s=await step(input,6);p=seated(s,id);tail+=6;assert(tail<1800);assert.equal(s.boat.epoch,epoch);assert.equal(s.progress.money,money);assert.equal(s.progress.health,health);assert(Math.abs((p.phase-returnPhase)-(s.progress.clock-returnClock))<1e-6);}
   while(p.x<origin[0]-.5){assert(reversed<1200,'ordinary reverse did not return to measured turning water');await move({throttle:-1});reversed+=6;}
   assert(Math.hypot(p.x-drivePoint[0],p.y-drivePoint[1])>=4&&p.v<0,'S must genuinely reverse at least four metres before returning');
   let settle=0;while(Math.abs(p.v)>=.02||Math.abs(p.w)>=.02){assert(settle<120);await move({});settle+=6;}
   let turn=0;while(Math.abs(wrap(departure.heading-p.h))>.01||Math.abs(p.w)>=.02){assert(turn<600);await move({steer:Math.max(-1,Math.min(1,4*wrap(departure.heading-p.h)-1.5*p.w))});turn+=6;}
   let approach=0;while(Math.hypot(p.x-departure.bank[0],p.y-departure.bank[1])>4.2){assert(approach<360,'ordinary return did not reach the original bank');await move({throttle:1});approach+=6;}
   settle=0;while(Math.abs(p.v)>=.02||Math.abs(p.w)>=.02){assert(settle<120);await move({});settle+=6;}
   assert(Math.hypot(p.x-departure.bank[0],p.y-departure.bank[1])<=4.5&&s.boat.bank,'actual original Source bank must be reachable before E');await move({throttle:-1});reversed+=6;
   mark('boat-swan-ordinary-return',{...s,boat_departure:{...departure,return_ticks:tail,reverse_ticks:reversed,point:[p.x,p.y],heading:p.h}});
  }else while(distance(s,drivePoint)<4||!s.boat.bank){assert(reversed<1800,'ordinary S reverse pedalling blocked');s=await step({throttle:-1},6);reversed+=6;seated(s,id);}
  assert(seated(s,id).v<0,'S must genuinely reverse the same boat');
  // Source E is allowed at a reachable bank, including while moving.
  const release={clock:s.progress.clock,rng:s.boat.rng,boats:structuredClone(s.boat.boats)};
  s=await call({op:'boat',key:'interact'});assert(!s.boat.active,'Source reachable-bank E did not release actual ride');assert.equal(s.progress.clock,release.clock,'E must not advance the boat clock');assert.equal(s.boat.rng,release.rng,'bank exit must not consume boat RNG');assert.deepEqual(s.boat.boats,release.boats,'bank exit changed the existing boat owner');assert(s.boat.last_landing?.every(Number.isFinite));const q=s.boat.last_landing;assert.deepEqual([s.game.walker.x,s.game.walker.y],q);
  const floor=await call({op:'surface',x:q[0],y:q[1],level:0});assert(floor.ready&&floor.water===false&&floor.cell!==255);const level=s.game.walker_support.level;assert(Number.isInteger(level),'Source bank sync must select actual support');const support=level===0?floor:await call({op:'surface',x:q[0],y:q[1],level});assert(support.ready&&Number.isFinite(support.height));assert.equal(s.game.walker_support.gz,support.height,'bank sync must commit actual Source support before the next tick');s=await step({},1);assert(!s.blocked&&!s.game.walker.flight);assert.equal(s.progress.money,money);
  mark(`boat-${kind}-source-bank-exit`,s);if(kind!=='swan')await returnToFootway(corridor,`boat-${kind}-ordinary-return-to-footway`);completed.push({id,kind,waiting_ticks:waited,forward_ticks:forward,reverse_ticks:reversed,steering_sign:turnSign,landing:q});
 }
 const liveCruises=boat(s).boats.filter(b=>b.kind==='cruise'&&b.live).length;
 return{completed:true,boats:completed,expected_money:money,logical_boats:13,cruises:4,cruises_nonboardable:true,live_cruises:liveCruises,ambient_cruise_policy:"Source fairway/cut/loading admission; no forced placement",cruise_rendering_qualified:false,mid_ride_source_save:true,source_restore_uses_nearest_walkable_150m:true,performance_qualified:false,audio_output_checked:false};
}
export function selfTest(){assert.equal(typeof trafficDetours({controlBatch:3}).onObstruction,"function");const s={boat:{requested:true,ready:true,profile:'actual_source_boats',epoch:2,boats:Array.from({length:13},(_,i)=>({kind:i<4?'cruise':'pedal'})),render:{bytes:7e6}},pause_menu:{scene_epoch:2},game:{driving:false,boarding:{play:null}}};assert.equal(boat(s).boats.length,13);assert.throws(()=>boat({...s,game:{...s.game,driving:true}}));assert.throws(()=>boat({...s,boat:{...s.boat,error:'unavailable actual model'}}));
 const ready={...s,ready:true,ground_ready:true,ground:6.63,blocked:false,physics:{ready:true,r2_ready:true,error:null,held_source_prefix:false,r2_consumer_wait:null,epoch:2,scene:{steps:5395}},progress:{clock:145961,money:10000,health:100},game:{...s.game,paused:false,walker:{x:0,y:0,h:0,vx:0,vy:0,down:0,flight:null},walker_support:{level:0}},boat:{...s.boat,active:false,near:6,moorings:[{id:6,bank:[3,0]}],boats:s.boat.boats.map((b,n)=>n===6?{...b,kind:'swan'}:b)}};
 assert.deepEqual(quayControl(ready,[30,0]),{input:{throttle:1,run:true},count:60});
 for(const d of [3.01,4,8,25]){const n=quayControl(ready,[d,0]).count;assert(n<=60&&n*7.5/60<=d-.2);}
 assert.equal(quayControl(ready,[3,0]).count,1);assert.equal(quayControl(ready,[3,0]).input.run,false);
 assert.equal(quayControl(ready,[30,0],1).count,1);assert.equal(quayControl({...ready,physics:{...ready.physics,r2_ready:false}},[30,0]).count,1);
 const probes=[[0,0],[1,0],[-1,0],[0,1],[0,-1]].map(point=>({point,surface:{ready:true,water:false,cell:0,height:6.63}}));
 assert.equal(bankCheckpoint(ready,6,[3,0],probes).source_nearest_walkable_ring0,true);
 const bankEdge=structuredClone(probes);bankEdge[1].surface.water=true;bankEdge[1].surface.cell=255;assert.equal(bankCheckpoint(ready,6,[3,0],bankEdge).source_nearest_walkable_ring0,false,'a genuine land save is not assumed cold-restore fit beside water');
 for(const edit of [q=>q.boat.active=true,q=>q.boat.near=7,q=>q.physics.epoch=3,q=>q.physics.r2_ready=false,q=>q.game.walker_support.level=1]){const bad=structuredClone(ready);edit(bad);assert.throws(()=>bankCheckpoint(bad,6,[3,0],probes));}
 const moored=structuredClone(ready);moored.boat.boats[6]={kind:'swan',live:true,moored:true,x:-3988.0035384769685,y:2238.98492311576,h:Math.PI/2,v:0,w:0};
 const bank=[-3984.5535384769687,2238.98492311576];assert(measuredSwanMooring(moored,6,bank));assert(!measuredSwanMooring(moored,9,bank));assert.equal(swanMooringStart(moored,6,bank).id,6);assert.equal(swanHullProbes([0,0],0).length,7);
 for(const edit of [q=>q.boat.boats[6].moored=false,q=>q.boat.boats[6].x+=.1,q=>q.boat.boats[6].h+=.1,q=>q.boat.active=true,q=>q.boat.near=7]){const bad=structuredClone(moored);edit(bad);assert.throws(()=>swanMooringStart(bad,6,bank));}assert.throws(()=>swanMooringStart(moored,6,[bank[0]+1,bank[1]]));
 const wet=structuredClone(probes);wet[0].surface.water=true;assert.throws(()=>bankCheckpoint(ready,6,[3,0],wet));
}
