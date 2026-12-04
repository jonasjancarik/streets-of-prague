// Real Source moorings + ordinary walking/pedalling. No actor/boat pose commands.
import assert from 'node:assert/strict';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {trafficDetours} from './rust-bus-traffic-walk.mjs';
export const BOAT_START=[-4011.4125089311196,1735.1710945044194];
const distance=(s,p)=>Math.hypot(s.game.walker.x-p[0],s.game.walker.y-p[1]);
export function boat(s){const b=s.boat;assert(b?.requested&&b.ready&&!b.error&&!b.gpu_error,JSON.stringify({error:b?.error,gpu_error:b?.gpu_error,hold:b?.hold}));assert.equal(b.profile,'actual_source_boats');assert.equal(b.epoch,s.pause_menu.scene_epoch);assert.equal(b.boats.length,13);assert.equal(b.boats.filter(b=>b.kind==='cruise').length,4);assert(b.render&&b.render.bytes<=8*1024*1024);assert(!s.game.driving&&!s.game.boarding.play);return b;}
function seated(s,id){const b=boat(s);assert(b.active&&b.rider===id);const p=b.boats[id];assert(p.live&&p.kind!=='cruise'&&Number.isFinite(p.z));assert.equal(s.game.walker.x,p.x);assert.equal(s.game.walker.y,p.y);assert.equal(s.game.walker.h,p.h);assert.equal(s.game.walker.vx,0);assert.equal(s.game.walker.vy,0);return p;}
const BANK_CORRIDORS={
 4:[[-4027.1821288585684,1930.0460213694573],[-4024.1391265205966,1930.0919883354347],[-4023.8891265205966,1930.8419883354347],[-4025.3891265205966,1978.3419883354347],[-4024.3891265205966,1979.3419883354347]],
 5:[[-4027.2017034974483,1930.1707939063174],[-4024.2661575053116,1930.1999028423309],[-4023.7661575053116,1930.9499028423309],[-4023.0161575053116,1943.1999028423309]],
 6:[[-4060.2225879882485,2119.7574420767733],[-4065.4984938338953,2119.7273768966106],[-4065.7484938338953,2119.2273768966106],[-4071.4984938338953,2101.4773768966106]]
};
// First successful placement can choose the island instead of the western
// quay. This joins actual footway1185935184>4749441977>0 on the island;
// it does not draw a walking connector across the water to the eastern bank.
const ISLAND_SWAN=[[-3963.96,2338.68],[-3986.7315015029717,2330.2911930087444],[-3987.7315015029717,2329.2911930087444],[-3987.7315015029717,2327.5411930087444],[-3987.2315015029717,2322.0411930087444],[-3986.7315015029717,2318.5411930087444],[-3963.9815015029717,2249.5411930087444],[-3946.7315015029717,2164.7911930087444]];
export function boatBankCorridor(id,bank){const choices=id===6?[BANK_CORRIDORS[6],ISLAND_SWAN]:[BANK_CORRIDORS[id]],p=choices.find(p=>p&&Math.hypot(bank[0]-p.at(-1)[0],bank[1]-p.at(-1)[1])<.05);assert(p,"actual Source mooring differs from the measured routes: "+JSON.stringify({id,bank}));return p;}
export async function observeBoats({call,step,mark,shot,pauseResume,saveMidRide,recordWalkRoute,kinds=['pedal','swan']}){
 assert(kinds.length>0&&kinds.length<=2&&new Set(kinds).size===kinds.length&&kinds.every(k=>k==='pedal'||k==='swan'));
 let s=await call({op:'status'});boat(s);const money=s.progress.money,completed=[];let quayRefusal=null;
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
 async function localWalk(points,label,{board=null}={}){
  await call({op:'view',view:'eye'});let steps=0,queries=0;const from=[s.game.walker.x,s.game.walker.y];
  for(const goal of points){if(board!==null&&s.boat.near===board)break;const start=[s.game.walker.x,s.game.walker.y],d=distance(s,goal);const proof=await clearSegment(start,goal);assert(proof!==null,'actual quay corridor changed or is obstructed: '+JSON.stringify(quayRefusal));queries+=proof;
   const maxSteps=Math.ceil((d/1.44*1.5+4)*60);let segmentSteps=0,best=Infinity,stalled=0;
   while(distance(s,goal)>.04&&(board===null||s.boat.near!==board)){assert(segmentSteps<maxSteps&&stalled<180,'actual local quay approach obstructed');boat(s);assert(!s.boat.active&&!s.game.driving&&!s.game.paused&&!s.game.boarding.play&&!s.game.walker.flight&&s.game.walker_support.level===0);const before=distance(s,goal),w=s.game.walker,h=Math.atan2(goal[1]-w.y,goal[0]-w.x)-w.h;await call({op:'orbit',yaw:Math.atan2(Math.sin(h),Math.cos(h)),pitch:0});const count=Math.min(before>3?6:1,maxSteps-segmentSteps);s=await step({throttle:Math.min(.4,before*1.5/3.6)},count);steps+=count;segmentSteps+=count;if(before<best-.02){best=before;stalled=0;}else stalled+=count;}
  }mark(label,{...s,courier_walk:{kind:'ordinary controls on measured dry quay; no WalkingWay connector',from,points,surface_queries:queries,steps}});
 }
 async function approach(id,bank,label){
  const points=boatBankCorridor(id,bank),entry=points[0];
  if(distance(s,entry)>.25){await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:entry,goalLevel:0,label:label+'-real-footway',endpointGap:.5,arrived:s=>distance(s,entry)<=.25,guard:s=>{boat(s);assert(!s.boat.active);},onObstruction:trafficDetours({controlBatch:3}),stepAllowance:way=>({profile:'actual_boat_footway_length',max_steps:Math.max(7200,Math.ceil((way.length/3.6*1.5+30)*60))})});s=await call({op:'status'});}
  await localWalk(points,label,{board:id});assert.equal(s.boat.near,id,'actual clear landing is not boardable');return points;
 }
 async function returnToFootway(points,label){
  const reverse=points.toReversed();let join=-1;for(let n=0;n<reverse.length;n++){if(distance(s,reverse[n])<=12&&await clearSegment([s.game.walker.x,s.game.walker.y],reverse[n])!==null)join=n;}assert(join>=0,'actual returned landing cannot join its measured dry bank');await localWalk(reverse.slice(join),label);
 }
 for(const kind of kinds){
  let waited=0,target;
  while(!(target=boat(s).moorings?.filter(m=>m.kind===kind).sort((a,b)=>distance(s,a.bank)-distance(s,b.bank))[0])){assert(waited<3600,'Source mooring not available in the actual loaded neighborhood');s=await step({},6);waited+=6;}
  if(kind==='pedal'){assert(boat(s).boats.some(b=>b.kind==='cruise'&&b.live),'actual wide fairway must admit ambient cruises');mark('boat-source-ambient-courses',s);await shot('boat-ambient-shore-top','overhead');s=await call({op:'status'});}
  const id=target.id;assert(id>=4&&id<13);const corridor=await approach(id,target.bank,`boat-${kind}-ordinary-bank`);
  s=await call({op:'boat',key:'interact'});assert(s.boat.active&&s.boat.rider===id);s=await step({},1);let p=seated(s,id);assert.equal(s.progress.money,money,'pedal boats have no invented fare');
  await shot(`boat-${kind}-eye`,'eye');await shot(`boat-${kind}-third`,'third');await shot(`boat-${kind}-top`,'overhead');s=await call({op:'status'});p=seated(s,id);
  const origin=[p.x,p.y],clock=s.progress.clock,phase=p.phase;let forward=0;
  while(distance(s,origin)<8){assert(forward<1800,'ordinary W pedalling blocked by actual bank/water');s=await step({throttle:1},6);forward+=6;seated(s,id);}
  for(let n=0;n<120;n+=6)s=await step({},6);p=seated(s,id);assert(p.v>=0&&p.v<.02);assert(Math.abs((p.phase-phase)-(s.progress.clock-clock))<1e-6,'boat must update once on the shared Source world clock');
  const beforeTurn=p.h;let turnSign=null;
  for(const sign of [1,-1]){s=await step({steer:sign*.25},4);const dh=Math.atan2(Math.sin(seated(s,id).h-beforeTurn),Math.cos(seated(s,id).h-beforeTurn));if(Math.abs(dh)>.001){turnSign=sign;break;}}
  assert(turnSign!==null,'actual A/D steering has no clear direction here');s=await step({steer:-turnSign*.25},4);assert(Math.abs(Math.atan2(Math.sin(seated(s,id).h-beforeTurn),Math.cos(seated(s,id).h-beforeTurn)))<.003,'opposite steering must restore actual heading');
  if(kind==='swan'){await saveMidRide(money);s=await pauseResume(s);seated(s,id);}
  let reversed=0;const drivePoint=[p.x,p.y];
  while(distance(s,drivePoint)<4||!s.boat.bank){assert(reversed<1800,'ordinary S reverse pedalling blocked');s=await step({throttle:-1},6);reversed+=6;seated(s,id);}
  assert(seated(s,id).v<0,'S must genuinely reverse the same boat');
  // Source E is allowed at a reachable bank, including while moving.
  s=await call({op:'boat',key:'interact'});assert(!s.boat.active,'Source reachable-bank E did not release actual ride');assert(s.boat.last_landing?.every(Number.isFinite));const q=s.boat.last_landing;assert.deepEqual([s.game.walker.x,s.game.walker.y],q);
  const floor=await call({op:'surface',x:q[0],y:q[1],level:0});assert(floor.ready&&floor.water===false&&floor.cell!==255);s=await step({},1);assert(!s.blocked&&!s.game.walker.flight);assert.equal(s.progress.money,money);
  mark(`boat-${kind}-source-bank-exit`,s);if(kind==='pedal')await returnToFootway(corridor,'boat-pedal-ordinary-return-to-footway');completed.push({id,kind,waiting_ticks:waited,forward_ticks:forward,reverse_ticks:reversed,steering_sign:turnSign,landing:q});
 }
 const liveCruises=boat(s).boats.filter(b=>b.kind==='cruise'&&b.live).length;
 return{completed:true,boats:completed,expected_money:money,logical_boats:13,cruises:4,cruises_nonboardable:true,live_cruises:liveCruises,ambient_cruise_policy:"Source fairway/cut/loading admission; no forced placement",cruise_rendering_qualified:false,mid_ride_source_save:true,source_restore_uses_nearest_walkable_150m:true,performance_qualified:false,audio_output_checked:false};
}
export function selfTest(){for(const [id,p] of [...[4,5,6].map(id=>[id,BANK_CORRIDORS[id]]),[6,ISLAND_SWAN]]){assert(p.length>=4&&p.length<=8);assert(p.flat().every(Number.isFinite));assert.equal(boatBankCorridor(id,p.at(-1)),p);assert.throws(()=>boatBankCorridor(id,[p.at(-1)[0]+1,p.at(-1)[1]]));}assert.throws(()=>boatBankCorridor(12,[0,0]));const s={boat:{requested:true,ready:true,profile:'actual_source_boats',epoch:2,boats:Array.from({length:13},(_,i)=>({kind:i<4?'cruise':'pedal'})),render:{bytes:7e6}},pause_menu:{scene_epoch:2},game:{driving:false,boarding:{play:null}}};assert.equal(boat(s).boats.length,13);assert.throws(()=>boat({...s,game:{...s.game,driving:true}}));assert.throws(()=>boat({...s,boat:{...s.boat,error:'unavailable actual model'}}));}
