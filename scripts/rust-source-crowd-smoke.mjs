// Full Source logical population over the existing ordinary Praha runner.
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {main as ownedMain} from './rust-rapier-praha-smoke.mjs';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
import {walkSourceRoute,usableWalk} from './rust-courier-walk.mjs';
import {checkFirstPerson,retainedFirstPerson} from './rust-first-person-check.mjs';
const key=id=>`${id.slot}:${id.generation}`;
export function population(s,{ready=false}={}){
 checkLocalR2(s,{ready:ready&&s.physics?.scene?.steps>0});
 const c=s.crowd;assert(c?.requested&&!c.source?.error,'actual Source Crowd/Footfall owner fault');
 assert.notEqual(s.physics?.r2_consumer_wait,'actual_local_crowd_query_capacity','genuine dense person query overflow must be resolved, never clipped');
 if(!ready)return c;
 const p=c.state?.source;assert(p?.initialized&&!p.scatter_pending,'actual Source scatter is preparing');
 assert.equal(p.constructor_room,2);assert.equal(p.constructed,2400);assert.equal(p.factor,1);
 assert.equal(p.logical_capacity,2416);assert.equal(p.namespace_capacity,3440);assert.equal(p.local_physics_limit,48);
 assert(c.state.active>=40&&c.state.active<=2416&&p.wanted>=40&&p.wanted<=1200);
 const ids=c.state.poses.map(p=>key(p.id));assert.equal(new Set(ids).size,ids.length);
 assert(c.state.poses.every(p=>p.id.slot>=1024),'Source civilians consumed car/service slots');
 assert(s.cycles?.simple_people?.capacity>=2425,'actual Source figure stream still has the old1024 bound');
 assert.equal(c.render?.capacity,48,'actual shared M013 Source tier bank was not funded');
 assert(c.render.visible<=48,'Source reserved civilian/inspector/ejected/mounted role union exceeded its tier');
 assert(s.near_traffic?.city_people_picture_reserved?.every(n=>Number.isSafeInteger(n)&&n>0),'actual M013 CPU/GPU owner credit missing');
 assert(s.navigation.budget.bytes<=s.navigation.byte_limit);
 return c;
}
async function observe({call,step,shot,mark,recordWalkRoute,saved,menuReload,profile,settings=false}){
 let s=await step({handbrake:true},60);population(s,{ready:true});
 const initial=new Map(s.crowd.state.poses.map(p=>[key(p.id),[p.x,p.y]]));
 const before={epoch:s.physics.epoch,steps:s.physics.scene.steps,wanted:s.crowd.state.source.wanted,logical:s.crowd.state.active};
 s=await step({handbrake:true},120);population(s,{ready:true});
 const moving=s.crowd.state.poses.filter(p=>initial.has(key(p.id))&&Math.hypot(p.x-initial.get(key(p.id))[0],p.y-initial.get(key(p.id))[1])>.1);
 assert(moving.length>0,'real Source civilians did not walk');
 await shot('source-crowd-top','overhead');await shot('source-crowd-third','third');
 s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({});assert(!s.game.driving&&!s.game.boarding.play,'ordinary E did not finish');
 const w=s.game.walker;
 const candidates=s.crowd.state.poses.filter(p=>!p.held&&Math.hypot(p.x-w.x,p.y-w.y)<90&&Math.hypot(p.x-w.x,p.y-w.y)>1)
  .sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y));
 let chosen=null,queries=0,walking=null;
 for(const p of candidates.slice(0,8)){
  const goal=[p.x,p.y],level=p.level??null;
  const q=await call({op:'walk_route',x:p.x,y:p.y,...(level===null?{}:{level})});queries++;
  if(q.walk_route?.state!=='ready')continue;
  try{usableWalk(q,goal,3,level);}catch{continue;}
  chosen={id:p.id,position:goal,state:p.state,level};break;
 }
 if(chosen){
  walking=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:chosen.position,label:'source-crowd-pedestrian',goalLevel:chosen.level,endpointGap:3,
   arrived:s=>Math.hypot(s.game.walker.x-chosen.position[0],s.game.walker.y-chosen.position[1])<3,guard:s=>population(s)});
  s=await call({op:'status'});population(s,{ready:true});
 }
 mark('source-crowd-walking',s);await shot('source-crowd-eye','eye');await shot('source-crowd-pedestrian-third','third');
 let settingsReceipt=null;
 const epoch=s.physics.epoch;await saved('hand:1');s=await menuReload('source-crowd-menu');population(s,{ready:true});
 assert.equal(s.physics.epoch,epoch+1,'candidate namespace did not publish with the new Source epoch');
 if(settings){const settingsShot=async(label,view)=>shot(label,view??(await call({op:'status'})).game.view);const checked=await checkFirstPerson({call,step,shot:settingsShot,mark,profile});s=checked.state;settingsReceipt=checked.receipt;}
 if(settingsReceipt)retainedFirstPerson(s,settingsReceipt,profile);
 return{before,settings:settingsReceipt,moving_same_ids:moving.length,actual_subject:chosen,walking_route:walking,route_queries:queries,interaction_gap:chosen?null:"no currently reachable actual local civilian; no placement or fallback was invented",after:{epoch:s.physics.epoch,wanted:s.crowd.state.source.wanted,logical:s.crowd.state.active},scope:'Source logical roster/ordinary walking and figures;48 genuinely query-relevant rigid civilians; full density device review remains required'};
}
export async function main(argv){
 // Preparation polls must not be throttled to5Hz: physics still advances only
 // through the existing accelerated fixed1/60 commands, never redraw wall time.
 const settings=argv.includes('--settings');let receipt=null,store=null;
 const arg=argv.find(a=>a.startsWith('--near-traffic-cache='));assert(arg,'--near-traffic-cache=FILE required');
 return ownedMain(argv.filter(a=>a!==arg&&a!=='--settings'),{profile:'r2',renderHz:30,flags:['--rapier-r2','--traffic','--crowd','--cycles','--near-traffic-cache',resolve(arg.slice('--near-traffic-cache='.length))],
  source_paths:['scripts/rust-first-person-check.mjs','scripts/rust-source-crowd-smoke.mjs','scripts/rust-courier-walk.mjs','src/main.ts','src/people.ts','src/tiles.ts','rust/crates/sop-native/src/native_crowd_support.rs','rust/crates/sop-native/src/streaming.rs','rust/crates/sop-core/src/city_identity.rs','rust/crates/sop-core/src/crowd/population.rs','rust/crates/sop-native/src/native_crowd_main.rs','rust/crates/sop-native/src/native_crowd/population.rs','rust/crates/sop-physics/src/engine/person_queries.rs'],
  validate:s=>{population(s);if(receipt&&!s.restoring)retainedFirstPerson(s,receipt,store);},
  check:s=>{population(s,{ready:true});return s.physics;},
  observe:async ctx=>{const result=await observe({...ctx,settings});receipt=result.settings;store=ctx.profile;return result;}});
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href)await main(process.argv.slice(2));
