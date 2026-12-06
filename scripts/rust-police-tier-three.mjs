// Tier three uses the existing real Police runner: no scripted crime/heat/poses.
import assert from 'node:assert/strict';
import {sourceDetailPolicy} from './rust-source-detail-reach.mjs';
import {police,observePolice,policeUniforms} from './rust-police-check.mjs';
import {medicalDriveTargets} from './rust-medical-check.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {incomingCursor} from './rust-metro-check.mjs';
import {routeProgress} from './rust-tour-check.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {nearestFrontDoor} from './rust-courier-smoke.mjs';
const key=id=>`${id?.generation}:${id?.slot}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function threeStar(s){
 const p=police(s);assert(['native_known_three_star_police','source_police_full_primary_capacity'].includes(p.runtime.profile));assert(p.runtime.max_supported_stars>=3);
 assert(!p.tracks_error&&!p.metadata_error,'required real Source response data failed');return p;
}
export async function observeTierThree(c,{stars=3}={}){
 assert([3,5].includes(stars));const full=stars===5;const label=full?'police-five-star':'police-three-star';
 const {call,mark,shot,recover,data,index}=c;
 const setup=await observePolice(c,{twoStars:true,responseStars:stars,stopAfterCrime:true,trafficBackoff:true});
 let s=setup.s;assert.equal(threeStar(s).runtime.stars,stars);assert(s.police.runtime.heat>=stars**2);if(full){assert.equal(s.police.runtime.profile,'source_police_full_primary_capacity');assert.equal(s.police.runtime.max_supported_stars,5);}else{assert(s.police.runtime.heat<16);}
 const blockMembers=new Map(),shots=new Map(),mass=new Map(),airKeys=new Set(),routes=[];let ticks=0,way=null,segment=1,wayRevision=null,block=null;
 function read(v){const p=threeStar(v),r=v.physics?.r2;assert(!p.arrest.active,'armed response was replaced by a closer genuine arrest');
  const b=p.runtime.response_setup?.block;if(b){block=b;assert(b.cars.length>=2&&b.cars.length<=4);for(const id of b.cars)blockMembers.set(`${v.physics.epoch}/${key(id)}`,structuredClone(b.key));}
  for(const row of r?.nearby_four_wheel??[]){if(row.class!=='police')continue;const m=row.readback,k=`${m.owner}/${key(row.id)}`;assert.equal(m.owner,v.physics.epoch);assert.equal(m.sequence,v.physics.scene.steps);assert.equal(m.wheel_count,4);
   assert(m.mass===1500||m.mass===2400&&blockMembers.has(k),'finite mass lacks actual same-ID Source block proof');mass.set(k,{id:row.id,mass:m.mass,sequence:m.sequence});}
  for(const e of p.runtime.events){if(e.kind==='shot'||e.kind==='car_shot'){const id=e.kind==='shot'?e.person:e.car;assert(e.kind==='shot'?p.runtime.officers.some(o=>key(o.id)===key(id)):p.runtime.cars.some(c=>key(c.id)===key(id)));shots.set(`${p.runtime.stamp}/${e.kind}/${key(id)}`,structuredClone(e));}}
  const a=p.air;if(a){assert(a.watching<=1);const seen=new Set();for(const e of a.aircraft){const k=`${e.key.epoch}/${e.key.serial}`;assert(!seen.has(k));seen.add(k);airKeys.add(k);assert([e.state.point,e.state.velocity,[e.state.z,e.state.heading,e.state.pitch,e.state.roll,e.state.blades,e.state.fan]].flat().every(Number.isFinite));}}
 }
 const step=async(input,count=1)=>{s=await c.step(input,count);ticks+=count;read(s);return s;};
 async function query(goal){const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});assert.equal(s.progress.clock,clock);routes.push({goal,state:s.drive_route?.state,length:s.drive_route?.length});assert(routes.length<=48,'bounded ordinary response road queries');
  if(['missing','unready'].includes(s.drive_route?.state)){assert(!s.route_navigation?.error);await step({handbrake:true},6);return null;}return usableWay(s,goal,4);}
 // Source heat is persisted while the real caller remains in the car. The
 // existing menu helper resets actual owners; the observer reboards normally.
 if(c.checkpointWanted){s=await c.checkpointWanted(s);assert.equal(s.police.heat,setup.s.police.runtime.heat);const door=nearestFrontDoor(s);
  await walkSourceRoute({...c,step},{goal:door,label:'tier-three-source-original-door',endpointGap:1.5,arrived:v=>Math.hypot(v.game.walker.x-door[0],v.game.walker.y-door[1])<.45,guard:v=>assert(!v.game.driving)});
  s=await call({op:'interact'});for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)await step({handbrake:true});assert(s.game.driving);}
 const recoveryStart={wasted:s.recovery.wasted,health:s.progress.health,money:s.progress.money};
 await call({op:'view',view:'eye'});read(s);
 // Real Source edge endpoints, then the live direction validator. Drive until
 // the policy actually publishes its offscreen roadblock and watching aircraft.
 while((!block||!airKeys.size)&&ticks<12000){
  if(!way||segment>=way.points.length||wayRevision!==s.navigation.retired_revision){way=null;
   const plan=medicalDriveTargets(data,index,s);for(const candidate of plan.targets){way=await query(candidate.point);if(way){segment=incomingCursor(s,way).segment;wayRevision=s.navigation.retired_revision;break;}}
   assert(way,'no actual forward road for ordinary tier-three response');}
  segment=routeProgress(s,way,segment).segment;const q=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:14,turnSpeed:3,arrival:3,earlyCornerBrake:true});if(q.reached){segment++;continue;}await step(q.input);
 }
 assert(block&&airKeys.size,'actual three-star roadblock/air response did not arrive');mark('police-three-star-real-response',s);
 const goal=[block.spot.point[0]-Math.cos(block.spot.heading)*16,block.spot.point[1]-Math.sin(block.spot.heading)*16];way=await query(goal);
 assert(way,'actual roadblock run-up directions unavailable');segment=incomingCursor(s,way).segment;
 while(ticks<16000&&Math.hypot(s.game.car.x-goal[0],s.game.car.y-goal[1])>4){segment=routeProgress(s,way,segment).segment;const q=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:8,turnSpeed:2,arrival:3,earlyCornerBrake:true});if(q.reached){segment++;if(segment>=way.points.length)break;}else await step(q.input);}
 for(let n=0;n<300&&speed(s)>.1;n++)await step({handbrake:true});
 assert(Math.hypot(s.game.car.x-block.spot.point[0],s.game.car.y-block.spot.point[1])<28,'actual block officers are outside genuine gun range');
 assert([...mass.values()].some(p=>p.mass===2400),'real parked roadblock was not admitted by the same finite body');
 const uniforms=[];for(const view of['third','eye','overhead']){const p=await shot(label+'-response-'+view,view);s=p;read(p);uniforms.push(...policeUniforms(p,true));assert(p.police.air_render?.gpu_bytes>0&&p.police.air_render.keys.length>0,'actual prepared aircraft draw owner missing');sourceDetailPolicy(p,'player_air',60);}
 s=await recover(s);read(s);
 if(full)assert([...shots.values()].some(e=>e.kind==='car_shot'),'five-star Source car shooting did not occur at the actual response');
 const {wasted,health,money}=recoveryStart;let injured=s.progress.health<health;
 while(ticks<22000&&s.recovery.wasted===wasted){await step({handbrake:true});injured||=s.progress.health<health;}
 assert(injured&&shots.size>0&&s.recovery.wasted===wasted+1,'real armed officers did not cause exactly one Source wasted transition');assert.equal(s.police.runtime.heat,0);assert(!s.game.driving);mark('police-three-star-shot-wasted',s);
 // Recovery is the existing Source hospital flow, not a second movement owner.
 while(ticks<24000&&(s.recovery.wasted_in>0||s.recovery.hospital||s.restoring||s.progress.health<100)){s=await c.step({},1);ticks++;if(s.police.initialized)threeStar(s);else assert(!s.police.error&&!s.police.gpu_error);}
 assert.equal(s.progress.health,100);assert.equal(s.recovery.wasted,wasted+1);assert.equal(s.progress.money,money);assert.equal(s.police.heat,0);assert(!s.game.driving);
 await shot(label+'-hospital-third','third');await shot(label+'-hospital-eye','eye');mark('police-three-star-hospital',s);
 return{completed:true,expected_money:s.progress.money,ordinary_three_star:!full,ordinary_five_star:full,response_stars:stars,setup:{notice:setup.notice,contact:setup.hit_cop,approach_steps:setup.approach_steps},ticks,routes,block,block_members:[...blockMembers],finite_mass:[...mass.values()],air_keys:[...airKeys],shots:[...shots.values()],uniforms,source_wasted:s.recovery.wasted,audio_output_checked:false,visual_review_required:true};
}
