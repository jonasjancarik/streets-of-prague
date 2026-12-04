// Real Source moorings + ordinary walking/pedalling. No actor/boat pose commands.
import assert from 'node:assert/strict';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {trafficDetours} from './rust-bus-traffic-walk.mjs';
export const BOAT_START=[-4011.4125089311196,1735.1710945044194];
const distance=(s,p)=>Math.hypot(s.game.walker.x-p[0],s.game.walker.y-p[1]);
export function boat(s){const b=s.boat;assert(b?.requested&&b.ready&&!b.error&&!b.gpu_error,JSON.stringify({error:b?.error,gpu_error:b?.gpu_error,hold:b?.hold}));assert.equal(b.profile,'actual_source_boats');assert.equal(b.epoch,s.pause_menu.scene_epoch);assert.equal(b.boats.length,13);assert.equal(b.boats.filter(b=>b.kind==='cruise').length,4);assert(b.render&&b.render.bytes<=8*1024*1024);assert(!s.game.driving&&!s.game.boarding.play);return b;}
function seated(s,id){const b=boat(s);assert(b.active&&b.rider===id);const p=b.boats[id];assert(p.live&&p.kind!=='cruise'&&Number.isFinite(p.z));assert.equal(s.game.walker.x,p.x);assert.equal(s.game.walker.y,p.y);assert.equal(s.game.walker.h,p.h);assert.equal(s.game.walker.vx,0);assert.equal(s.game.walker.vy,0);return p;}
export async function observeBoats({call,step,mark,shot,pauseResume,saveMidRide,recordWalkRoute}){
 let s=await call({op:'status'});boat(s);const money=s.progress.money,completed=[];
 async function approach(id,bank,label){
  if(distance(s,bank)>4){await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:bank,goalLevel:0,label,endpointGap:3,arrived:s=>s.boat.near===id||distance(s,bank)<=4,guard:s=>{boat(s);assert(!s.boat.active&&s.game.walker_support.level===0);},onObstruction:trafficDetours({controlBatch:3}),stepAllowance:way=>({profile:"actual_boat_bank_walking_length",max_steps:Math.max(7200,Math.ceil((way.length/3.6*1.5+30)*60))})});s=await call({op:'status'});}
  // The final few metres use the established local Eye/orbit pattern. This is
  // a measured dry surface corridor, never a fabricated WalkingWay connector.
  const start=[s.game.walker.x,s.game.walker.y],d=distance(s,bank),queries=[];
  for(let n=0;n<=Math.ceil(d/.25);n++){const t=n/Math.max(1,Math.ceil(d/.25)),p=[start[0]+(bank[0]-start[0])*t,start[1]+(bank[1]-start[1])*t];let height;
   for(const a of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){const g=await call({op:'surface',x:p[0]+a[0],y:p[1]+a[1],level:0});assert(g.ready&&g.water===false&&g.cell!==255,'real boat bank footprint unavailable');height??=g.height;assert(Number.isFinite(g.height));queries.push(g.height);}
   if(n)assert(Math.abs(height-queries[(n-1)*5])<=.45,'real bank corridor has an unclimbable step');
  }
  await call({op:'view',view:'eye'});let steps=0,best=Infinity,stalled=0;
  while(s.boat.near!==id){assert(steps<600&&stalled<180,'actual local boat approach obstructed');const w=s.game.walker,d=distance(s,bank);assert(d>.08,'Source boat is not boardable at its actual landing');const h=Math.atan2(bank[1]-w.y,bank[0]-w.x)-w.h;await call({op:'orbit',yaw:Math.atan2(Math.sin(h),Math.cos(h)),pitch:0});s=await step({throttle:Math.min(.4,d*1.5/3.6)},1);steps++;if(d<best-.02){best=d;stalled=0;}else stalled++;}
  mark(label,{...s,courier_walk:{kind:'ordinary local bank controls; no new WalkingWay certificate',from:start,goal:bank,surface_queries:queries.length,steps}});
 }
 for(const kind of ['pedal','swan']){
  let waited=0,target;
  while(!(target=boat(s).moorings?.filter(m=>m.kind===kind).sort((a,b)=>distance(s,a.bank)-distance(s,b.bank))[0])){assert(waited<3600,'Source mooring not available in the actual loaded neighborhood');s=await step({},6);waited+=6;}
  if(kind==='pedal'){assert(boat(s).boats.some(b=>b.kind==='cruise'&&b.live),'actual wide fairway must admit ambient cruises');mark('boat-source-ambient-courses',s);await shot('boat-ambient-shore-top','overhead');s=await call({op:'status'});}
  const id=target.id;assert(id>=4&&id<13);await approach(id,target.bank,`boat-${kind}-ordinary-bank`);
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
  mark(`boat-${kind}-source-bank-exit`,s);completed.push({id,kind,waiting_ticks:waited,forward_ticks:forward,reverse_ticks:reversed,steering_sign:turnSign,landing:q});
 }
 const liveCruises=boat(s).boats.filter(b=>b.kind==='cruise'&&b.live).length;
 return{completed:true,boats:completed,expected_money:money,logical_boats:13,cruises:4,cruises_nonboardable:true,live_cruises:liveCruises,ambient_cruise_policy:"Source fairway/cut/loading admission; no forced placement",cruise_rendering_qualified:false,mid_ride_source_save:true,source_restore_uses_nearest_walkable_150m:true,performance_qualified:false,audio_output_checked:false};
}
export function selfTest(){const s={boat:{requested:true,ready:true,profile:'actual_source_boats',epoch:2,boats:Array.from({length:13},(_,i)=>({kind:i<4?'cruise':'pedal'})),render:{bytes:7e6}},pause_menu:{scene_epoch:2},game:{driving:false,boarding:{play:null}}};assert.equal(boat(s).boats.length,13);assert.throws(()=>boat({...s,game:{...s.game,driving:true}}));assert.throws(()=>boat({...s,boat:{...s.boat,error:'unavailable actual model'}}));}
