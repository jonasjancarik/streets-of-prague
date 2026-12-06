// Genuine naturally admitted cycle encounter. No spawn/placement/body/effect API.
import assert from'node:assert/strict';
import{riddenState,riddenContact,selfTest as riddenTest}from'./rust-rapier-r2-ridden-check.mjs';
import{createHash}from'node:crypto';
import{pursuit}from'./rust-driving-controls.mjs';
import{usableWay}from'./rust-taxi-route-check.mjs';
import{actorKey,cyclePoses,validateCycles}from'./rust-smoke-cycles.mjs';
// Same accepted authentic donor picture: no actor request, placement or RNG operation.
export function naturalM013(s){
 const n=s.cycles?.natural_m013;if(!n)return null;
 const all=n.other_donors_ready===true;assert.equal(n.donor,all?'source-catalogue-14':'male-adult-07');assert.equal(n.choice,all?null:9);assert.equal(n.bank_bound,48);
 assert(Number.isSafeInteger(n.controllers)&&n.controllers>=0&&n.controllers<=48);
 assert(n.actual_cpu_bytes<=n.header_credit+n.controller_credit,'M013 controller/selector payload lacks its real Graph loan');
 assert(Array.isArray(n.selected)&&n.selected.length<=48);
 const global=n.global_role_priority_complete===true;
 const key=id=>JSON.stringify(id),seen=new Set();
 for(const row of n.selected){assert(!seen.has(key(row.id)),'M013 full ID appears twice');seen.add(key(row.id));assert((global?[0,1,2,3,4,5,6]:[0,1,2]).includes(row.kind));assert(Number.isFinite(row.distance)&&row.distance>=0);}
 assert.equal(n.selected.filter(r=>r.kind===0).length,n.selected_people);
 assert.equal(n.selected.some(r=>r.kind===1),n.inspector_selected);
 if(!s.physics?.held_source_prefix){
  const limit=s.settings?.graphics?.source_inputs?.street?.avatars;if(limit!==undefined&&n.selected.length+(n.foreground_priority??0)>Math.max(limit,n.foreground_priority??0))assert(global&&n.selected.every(p=>p.kind>=3),'only existing Source priority roles may survive a contracting tier budget');
  for(const row of n.selected){
   if(row.kind===0){const p=s.crowd?.state?.poses?.find(p=>key(p.id)===key(row.id));assert(p&&p.appearance.choice===row.donor&&(all||row.donor===9),'selected donor lost its same current Crowd owner');assert.deepEqual(row.revision,p.revision,'M013 pose revision crossed Source reuse');}
   if(row.kind>=3){const family={3:'police',4:'fire',5:'medical',6:'refuse'}[row.kind],picture=s[family]?.role_lod;assert(picture,'accepted actual role picture absent');assert(picture.full_keys.some(p=>key(p.id)===key(row.id)&&p.kind===row.kind&&p.donor===row.donor&&JSON.stringify(p.revision)===JSON.stringify(row.revision)),'selected uniform packet lost its same full ID/revision/donor');}
   if(row.kind===2){const p=cyclePoses(s).find(p=>key(p.id)===key(row.id));assert(p?.rider&&p.rider.seed%14===row.donor&&(all||row.donor===9),'mounted packet has a different genuine donor');}
  }
 }
 if(s.capture_draw)assert(n.selected.length<=s.capture_draw.city_avatar_instances,'actual selected M013 packet missing from the shared draw');
 if(global){for(const family of ['police','fire','medical','refuse']){const picture=s[family]?.role_lod;if(!picture)continue;assert(picture.full<=48&&picture.full+picture.coarse<=picture.capacity);const ids=new Set();for(const p of [...picture.full_keys,...picture.coarse_keys]){assert(!ids.has(key(p.id)),'full/simple fallback duplicated same role identity');ids.add(key(p.id));}assert.equal(ids.size,picture.full+picture.coarse);}}
 return{selected:n.selected.length,natural_people:n.selected_people,inspector:n.inspector_selected,controllers:n.controllers,refused:n.refused,scope:all?'all14 actual Source donors + global role fallback':global?'global Source claims + genuine role fallback; other13 civilian donors remain required':'M013 only; other13 donors and role fallback remain required'};
}
const same=(a,b)=>actorKey({id:a})===actorKey({id:b});
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const selectionRadius=200; // Actual replay riders were152–178m north, still in Home52_61.
const routeProbeLimit=64;
// Ordinary control targets only; the actual vehicle solver owns every step.
// A 9m/s follower cannot catch a6.75m/s courier above the Source3.5m/s threshold.
const contactCruise=13,localRadius=32,localRegion=48;
const controlProfile={corridor_cruise:9,contact_cruise:contactCruise,local_radius:localRadius,local_region:localRegion};
export function riderRouteCandidate(s,goal){
 const r=s.drive_route;
 assert(r&&['ready','missing','outside','no_route','error'].includes(r.state),'invalid actual encounter directions state');
 assert(Number.isSafeInteger(r.revision)&&r.revision===s.navigation.revision,'stale actual candidate directions');
 const summary={state:r.state,revision:r.revision,reached:r.reached,gap:r.gap,length:r.length,
  points:r.points?.length,edges:r.edges?.length,first:r.points?.[0],last:r.points?.at(-1),tile:r.tile};
 assert.notEqual(r.state,'error',`actual encounter directions error: ${JSON.stringify(r)}`);
 if(r.state!=='ready')return{rejection:r.state,summary};
 if(!r.reached)return{rejection:'partial',summary};
 assert(Number.isFinite(r.gap)&&r.gap>=0);
 if(r.gap>8)return{rejection:'endpoint_gap',summary};
 const way=usableWay(s,goal,8); // Malformed/stale/source-support contracts still fail.
 if(way.length>500||way.points.length>256||way.edges.length>64)return{rejection:'local_profile_limits',summary};
 if(!way.levels.every(l=>l===0))return{rejection:'layered_profile',summary};
 return{way,summary,rejection:null};
}
// Observer feasibility only: this is not a predicted collision or a route.
// Select a real front-sector body that the ordinary control target can approach
// above Source's normal threshold; this neither predicts nor fabricates a hit.
export function riderApproach(car,p){
 const dx=p.x-car.x,dy=p.y-car.y,distance=Math.hypot(dx,dy);
 if(!p.rider||p.level!==0||!Number.isFinite(distance)||distance<.1||distance>selectionRadius)return null;
 const heading_error=wrap(Math.atan2(dy,dx)-car.h);
 const radial_velocity=(p.vx*dx+p.vy*dy)/distance,closing_bound=contactCruise-radial_velocity;
 if(!Number.isFinite(closing_bound)||Math.abs(heading_error)>Math.PI/3||closing_bound<=4)return null;
 return{distance,heading_error,radial_velocity,closing_bound};
}
export function attachRiderPartial(error,partial){
 // AssertionError may already have cached its stack. Updating message alone
 // loses the receipt when the outer harness serializes error.stack.
 const stack=error.stack,detail='\nR2 rider partial '+JSON.stringify(partial);
 error.rider_partial=partial;error.message+=detail;
 error.stack=stack?stack+detail:error.message;
 return error;
}
export function riderReceipt(s,old,event,{foregroundOnly=true}={}){
 validateCycles(s);
 assert(same(old.id,event.car)&&event.external?.[0]===s.physics.epoch
  &&event.external[1]===s.physics.scene.steps,'throw is not this same Scene frame');
 const dynamic=riddenContact(s,event.car),solved=dynamic.solved;
 assert.equal(dynamic.body.readback.kind??'bike',old.kind,'same full ID changed its actual Source cycle kind');
 assert(solved?.closing_speed>3.5&&Math.hypot(...solved.impulse)>0,'actual solved cycle normal receipt absent');
 const impact=s.motion.events.find(e=>(e.detached&&same(e.detached,event.car)||e.detached_source&&same(e.detached_source,event.car))
  &&(!foregroundOnly||e.a==='Foreground'||e.b==='Foreground'));
 assert(impact&&impact.hit===solved.closing_speed,'existing Source shunt consumer absent');
 const loose=s.motion.cycle_poses.find(p=>same(p.id,event.car));
 const person=s.crowd.state.poses.find(p=>same(p.id,event.person));
 assert(loose&&!loose.rider&&!s.traffic.cycle_poses.some(p=>same(p.id,event.car)), 'same cycle lease was lost or duplicated');
 assert(person?.state==='down'&&!person.held&&Number.isFinite(person.height),'real supported fallen person absent');
 assert.deepEqual(event.source_look,old.rider.look);assert.deepEqual(person.appearance.look,old.rider.look);
 assert.equal(person.rider_seed,old.rider.seed,'genuine appearance claim changed during ejection');
 const bag=event.bag===null?null:s.cycles.contacts.bags.find(b=>b.bag_id===event.bag);
 assert.equal(Boolean(bag),old.courier!==null,'actual courier branch lost/created a bag');
 if(bag){assert.equal(bag.age,0);assert(Number.isFinite(bag.height));}
 return{finite_mass:dynamic.body,event:structuredClone(event),solved:structuredClone(solved),impact:structuredClone(impact),
  cycle_before:structuredClone(old),cycle_after:structuredClone(loose),person:structuredClone(person),bag:structuredClone(bag)};
}
export async function observeRiders({call,step,shot,mark,guard,turnTo,parkingTurn,leaveOnFoot=false}){
 let s=await call({op:'status'});validateCycles(s);guard(s);
 assert(s.game.driving&&!s.game.boarding.play);await call({op:'view',view:'third'});
 const start={steps:s.physics.scene.steps,point:[s.game.car.x,s.game.car.y],collisions:s.game.collisions,damage:s.game.car.damage};
 const until=Date.now()+120000,directions=[];let ticks=0,probes=0,accepted=null,target=null,best=Infinity,stalled=0;
 const observed=new Map(),eventIds=new Set(),dynamicObserved=new Map();
 let selection=null,lastControl=null,lastProbe=null,lastDirections=null,initialTurn=null,lastProbePose=null;
 const routeChecks=[],rejectedRoutes=new Map();
 async function clearForward(label){
  const car=s.game.car,ux=Math.cos(car.h),uy=Math.sin(car.h),samples=[];
  const level=s.game.car_support.level??0;
  // These are observer spot checks, not a second collision authority. Reuse
  // nearby samples; Native still checks actual support/contacts on EVERY step.
  if(lastProbePose&&lastProbePose.label===label&&lastProbePose.level===level
   &&Math.hypot(car.x-lastProbePose.x,car.y-lastProbePose.y)<2
   &&Math.abs(wrap(car.h-lastProbePose.h))<.1)return;
  for(const off of[-car.interaction_geometry.width/2,0,car.interaction_geometry.width/2]){
   assert(++probes<=36000,'bounded actual road-surface probes exhausted'); // ≤3 per admitted control tick.
   const point=[car.x+ux*2-uy*off,car.y+uy*2+ux*off];
   const p=await call({op:'surface',x:point[0],y:point[1],level});
   samples.push({point,ready:p.ready,level:p.level,cell:p.cell,height:p.height});
   lastProbe={label,samples};
   assert(p.ready&&p.level===0&&p.cell===0&&Number.isFinite(p.height),'ordinary encounter forward samples obstructed/unready');
  }
  lastProbePose={x:car.x,y:car.y,h:car.h,level,label};
 }
 async function advance(input={},n=1){
  assert(ticks+n<=12000&&Date.now()<until,'bounded natural R2 rider encounter exhausted');
  const before=new Map(cyclePoses(s).filter(p=>p.rider).map(p=>[actorKey(p),structuredClone(p)]));
  for(const [key,p]of before)observed.set(key,p);
  lastControl={input:structuredClone(input),count:n,point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,
   target:target?{id:target.id,point:[target.x,target.y],velocity:[target.vx,target.vy]}:null};
  s=await step(input,n);ticks+=n;guard(s);validateCycles(s);
  for(const node of s.physics.r2.ridden_bikes){const key=s.physics.epoch+':'+actorKey({id:node.id});dynamicObserved.set(key,riddenState(s,node.id,dynamicObserved.get(key)));}
  assert(s.game.driving&&!s.game.boarding.play,'encounter lost occupied original Hatch');
  for(const event of s.cycles.contacts.events){
   if(!event.external)continue;
   const key=event.external.join(':')+':'+actorKey({id:event.car});
   assert(!eventIds.has(key),'external rider effect replayed');eventIds.add(key);
   const old=before.get(actorKey({id:event.car}));assert(old,'external contact has no actual pre-step rider');
   const receipt=riderReceipt(s,old,event);assert(!accepted,'bounded encounter produced more than one rider contact');accepted=receipt;
  }
  return s;
 }
 try {
 // No reroll: retain real normal population/clock and choose only actual bodies.
 for(let n=0;n<1200&&!target&&!accepted;n++){
  const c=s.game.car;
  const candidates=(s.traffic.cycle_poses??[]).map(p=>({p,approach:riderApproach(c,p)})).filter(p=>p.approach)
   .sort((a,b)=>Number(b.p.courier!==null)-Number(a.p.courier!==null)||a.approach.distance-b.approach.distance);
  for(const candidate of candidates){
   const p=candidate.p,old=rejectedRoutes.get(actorKey(p));
   // A rejected path is retried only after real actor/body movement or graph
   // revision changes; stationary polling never starts another route search.
   if(old&&old.revision===s.navigation.revision&&Math.hypot(p.x-old.goal[0],p.y-old.goal[1])<8
    &&Math.hypot(c.x-old.from[0],c.y-old.from[1])<2)continue;
   assert(routeChecks.length<routeProbeLimit,'bounded actual candidate route probes exhausted');
   const goal=[p.x,p.y],clock=s.progress.clock;
   s=await call({op:'drive_route',x:goal[0],y:goal[1]});guard(s);assert.equal(s.progress.clock,clock);
   const checked=riderRouteCandidate(s,goal);lastDirections=checked.summary;
   const raw=JSON.stringify(s.drive_route),bytes=Buffer.byteLength(raw);assert(bytes<=2*1024*1024,'actual candidate reply exceeds Source bound');
   const record={id:p.id,goal,from:[c.x,c.y],revision:s.navigation.revision,...checked.summary,rejection:checked.rejection,
    bytes,sha256:createHash('sha256').update(raw).digest('hex')};
   routeChecks.push(record);
   if(checked.rejection){rejectedRoutes.set(actorKey(p),record);continue;}
   target=p;
   selection={point:[c.x,c.y],heading:c.h,target:structuredClone(p),approach:candidate.approach,route:checked.summary,
    candidates:candidates.map(({p,approach})=>({id:p.id,courier:p.courier,...approach}))};
   break;
  }
  if(!target)await advance({handbrake:true});
 }
 assert(target||accepted,'no naturally admitted reachable front/approaching rider within bounded current graph');
 const approachTarget=target?.id??accepted.event.car,approachGoal=target?[target.x,target.y]:[accepted.cycle_before.x,accepted.cycle_before.y];
 let localTarget=null;
 const closeRider=radius=>(s.traffic.cycle_poses??[]).map(p=>({p,approach:riderApproach(s.game.car,p)}))
  .filter(p=>p.approach&&p.approach.distance<=radius)
  .sort((a,b)=>Number(b.p.courier!==null)-Number(a.p.courier!==null)||a.approach.distance-b.approach.distance)[0]?.p??null;
 // Use the initial real observation to choose a FIXED road corridor, rather
 // than chase a faraway rider as it changes roads/levels. Its genuine DriveWay
 // remains ordinary-input guidance; actual collision/support decides each step.
 // The contact candidate is selected by full ID only when actually nearby.
 for(let query=0;query<2&&!accepted;query++){
  const goal=approachGoal,clock=s.progress.clock;
  s=await call({op:'drive_route',x:goal[0],y:goal[1]});guard(s);assert.equal(s.progress.clock,clock);
  const rawWay=s.drive_route;
  lastDirections=rawWay?{state:rawWay.state,reached:rawWay.reached,gap:rawWay.gap,length:rawWay.length,
   revision:rawWay.revision,from:rawWay.from,goal:rawWay.goal,point_count:rawWay.points?.length,
   edge_count:rawWay.edges?.length,points:rawWay.points?.slice(0,256),points_truncated:(rawWay.points?.length??0)>256}:null;
  const way=usableWay(s,goal,8);assert(way.length<=500&&way.points.length<=256&&way.edges.length<=64,'actual encounter route exceeds bounded local profile');
  assert(way.levels.every(l=>l===0),'layered encounter approach is outside this level-zero rider profile');
  if(query===0){
   const a=way.points[0],b=way.points[1],heading=Math.atan2(b[1]-a[1],b[0]-a[0]);
   const error=wrap(heading-s.game.car.h);
   if(Math.abs(error)>Math.PI*.75){
    // The genuine one-way route initially heads south from the north-facing
    // parked Hatch. Reuse its ordinary three-point maneuver before following
    // the road; pursuit cannot make a forward U-turn inside this narrow lane.
    assert(typeof parkingTurn==='function');
    const before={point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,route_heading:heading};
    s=await parkingTurn(s,async(input,count=1)=>{
     // Keep real one-frame ejection receipts observable during the maneuver's
     // brake/coast intervals too; the road-clear caller still uses batching.
     for(let i=0;i<count;i++)await advance(input,1);
     return s;
    });guard(s);validateCycles(s);
    initialTurn={before,after:{point:[s.game.car.x,s.game.car.y],heading:s.game.car.h}};
    mark('r2-rider-ordinary-route-alignment',s);
    continue; // Requery from the actual body to the same fixed road point.
   }
  }
  const raw=JSON.stringify(way);assert(Buffer.byteLength(raw)<=256*1024);
  directions.push({sha256:createHash('sha256').update(raw).digest('hex'),bytes:Buffer.byteLength(raw),way});
  let segment=1;
  for(let n=0;n<10000&&segment<way.points.length&&!accepted;n++){
   target=closeRider(localRadius);
   if(target){localTarget=target.id;break;}
   const control=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,
    radius:s.game.car.physical_spec.radius,cruise:9,turnSpeed:2,arrival:1.2,earlyCornerBrake:true});
   if(control.reached){segment++;continue;}await clearForward('actual-drive-way');await advance(control.input);
  }
  assert(accepted||localTarget||segment===way.points.length,'ordinary fixed encounter corridor did not finish');
  break;
 }
 let localStart=null;
 for(let n=0;n<1800&&!accepted;n++){
  if(!localTarget){target=closeRider(localRadius);if(!target){await advance({handbrake:true});continue;}localTarget=target.id;}
  target=(s.traffic.cycle_poses??[]).find(p=>same(p.id,localTarget)&&p.rider);assert(target,'actual nearby target retired; no fabricated rider');
  const car=s.game.car,dist=Math.hypot(target.x-car.x,target.y-car.y);
  assert(dist<=localRegion,'local contact attempt left bounded genuine encounter region');
  if(!localStart)localStart={point:[car.x,car.y],target:structuredClone(target)};
  // These finite actual samples are local readiness evidence, not a certificate
  // for the whole swept chassis or a moving traffic corridor. Native contacts
  // and trunk holds still decide every real step.
  const angle=wrap(Math.atan2(target.y-car.y,target.x-car.x)-car.h);
  assert(Math.abs(angle)<Math.PI/2,'selected rider passed behind; refusing a speculative forward U-turn');
  await clearForward('local-live-target');
  const control=pursuit(s,0,[car.x,car.y],[[target.x,target.y]],{wheelbase:car.axles.front-car.axles.rear,
   radius:car.physical_spec.radius,cruise:contactCruise,turnSpeed:3,arrival:.05});
  await advance(control.input);
  if(dist<best-.03){best=dist;stalled=0;}else stalled++;assert(stalled<600,'ordinary local encounter is not progressing');
 }
 assert(accepted,'normal Physical controls produced no genuine solved rider ejection');
 mark('r2-genuine-rider-ejection',s);await call({op:'pause',value:true});
 const captures=[];
 for(const view of['third','overhead']){
  const p=await shot('r2-rider-ejected-'+view,view);guard(p);validateCycles(p);
  assert(p.cycles.view.extra_people>0&&(p.capture_draw.simple_person_instances>0||p.capture_draw.city_avatar_instances>0),'actual aggregate fallen-person picture absent');
  if(accepted.bag)assert(p.capture_draw.ground_bag_instances>0);
  captures.push({view,draw:p.capture_draw,view_state:p.cycles.view});
 }
 await call({op:'pause',value:false});s=await call({op:'status'});
 for(let n=0;n<360&&speed(s)>.1;n++)await advance({handbrake:true});assert(speed(s)<.1,'ordinary brakes did not stop');
 s=await call({op:'interact'});assert.equal(s.game.boarding.play?.kind,'out');
 for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++){
  // Same real fixed steps after accepted effect; forbid replay without requiring
  // the player to remain seated during Source's ordinary exit animation.
  s=await step({handbrake:true},1);ticks++;guard(s);validateCycles(s);
  assert(!s.cycles.contacts.events.some(e=>e.external),'accepted external rider effect replayed during exit');
 }
 assert(!s.game.driving&&!s.game.boarding.play);
 const person=s.crowd.state.poses.find(p=>same(p.id,accepted.event.person));assert(person,'real ejected person disappeared before Eye inspection');
 await call({op:'view',view:'eye'});await turnTo([person.x,person.y]);await call({op:'pause',value:true});
 const eye=await shot('r2-rider-ejected-pedestrian-eye','eye');guard(eye);validateCycles(eye);
 const h=eye.camera.eye[1]-eye.ground;assert(h>=1.45&&h<=1.95,'Eye capture is not genuine pedestrian scale');
 assert(eye.crowd.state.poses.some(p=>same(p.id,accepted.event.person)));
 assert(eye.capture_draw.simple_person_instances>0||eye.capture_draw.city_avatar_instances>0);
 captures.push({view:'pedestrian-eye',eye:eye.camera.eye,view_state:eye.cycles.view,draw:eye.capture_draw});
 await call({op:'pause',value:false});await call({op:'view',view:'third'});
 if(leaveOnFoot)return{status:await call({op:'status'}),receipt:{start,accepted,captures,steps:ticks,target:accepted.event.car,original_remounted:false,forced_encounter:false}};
 s=await call({op:'interact'});
 if(!s.game.boarding.play&&accepted.bag){
  assert(s.cycles.carried_bag.carried!==null,'ordinary E selected neither real bag nor car');s=await call({op:'interact'});
 }
 assert.equal(s.game.boarding.play?.kind,'in');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++){s=await step({handbrake:true},1);ticks++;guard(s);validateCycles(s);}
 assert(s.game.driving&&!s.game.boarding.play);
 mark('r2-rider-original-remounted',s);
 return{status:s,receipt:{start,target:accepted.event.car,approach_target:approachTarget,approach_goal:approachGoal,selection,candidate_routes:routeChecks,candidate_route_probe_limit:routeProbeLimit,control_profile:controlProfile,initial_turn:initialTurn,accepted,local_start:localStart,directions,steps:ticks,surface_queries:probes,surface_probe_policy:'three actual forward samples per2m/.1rad/level-or-phase change; native support and contacts every fixed step',captures,
  observed_full_ids:[...observed.keys()],collision_count:s.game.collisions,damage:s.game.car.damage,
  legacy_nonmigrated_peers_kinematic:true,encounter_cycle_authority:'same_scene_finite_mass_dynamic_bike',finite_count_only_reservation:true,
  bag_branch_qualified:accepted.bag!==null,ragdoll_qualified:false,forced_encounter:false,visual_review_required:true}};
 }catch(error){
  const way=directions.at(-1)?.way;
 const partial={start,target:target?.id,selection_radius:selectionRadius,selection,candidate_routes:routeChecks,candidate_route_probe_limit:routeProbeLimit,control_profile:controlProfile,initial_turn:initialTurn,ticks,probes,accepted,last_control:lastControl,last_probe:lastProbe,last_directions:lastDirections,
   mounted_riders:(s.traffic.cycle_poses??[]).filter(p=>p.rider).slice(0,8).map(p=>({id:p.id,point:[p.x,p.y],velocity:[p.vx,p.vy],level:p.level,courier:p.courier,distance:Math.hypot(p.x-s.game.car.x,p.y-s.game.car.y),approach:riderApproach(s.game.car,p)})),
   nearby_vehicles:[...(s.traffic.poses??[]),...cyclePoses(s),...(s.motion?.poses??[])].map(p=>({id:p.id,point:[p.x,p.y],velocity:[p.vx,p.vy],rider:Boolean(p.rider)})).filter(p=>Math.hypot(p.point[0]-s.game.car.x,p.point[1]-s.game.car.y)<=20).slice(0,8),
   last:{point:[s.game.car.x,s.game.car.y],h:s.game.car.h,
   speed:speed(s),support:s.game.car_support,collisions:s.game.collisions,damage:s.game.car.damage,
   wait:s.physics.r2_consumer_wait,refusal:s.cycles?.contacts?.last_external_refusal},
   directions:directions.map(({sha256,bytes,way})=>({sha256,bytes,revision:way.revision,length:way.length,gap:way.gap})),
   last_route:way?{from:way.from,goal:way.goal,revision:way.revision,points:way.points,stations:way.stations,levels:way.levels}:null};
  throw attachRiderPartial(error,partial);
 }
}
export function selfTest(){
 riddenTest();
 // Observer schema/ownership checks only; these rows never enter the game.
 const civ={slot:1,generation:2},officer={slot:3,generation:4},coarse={slot:5,generation:6};
 const fullKey={id:officer,kind:3,donor:0,revision:{Police:19}};
 const global={cycles:{natural_m013:{donor:'male-adult-07',choice:9,bank_bound:48,controllers:1,actual_cpu_bytes:80,header_credit:100,controller_credit:0,selected:[{id:civ,kind:0,donor:9,revision:7,distance:2},{...fullKey,distance:3}],selected_people:1,inspector_selected:false,other_donors_ready:false,global_role_priority_complete:true,foreground_priority:0}},crowd:{state:{poses:[{id:civ,revision:7,appearance:{choice:9}}]}},police:{role_lod:{capacity:8,full:1,coarse:1,full_keys:[fullKey],coarse_keys:[{id:coarse,kind:3,donor:1,revision:{Police:20}}]}},settings:{graphics:{source_inputs:{street:{avatars:2}}}},physics:{held_source_prefix:false},capture_draw:{city_avatar_instances:2}};
 assert.equal(naturalM013(global).selected,2);
 const all=structuredClone(global);Object.assign(all.cycles.natural_m013,{donor:'source-catalogue-14',choice:null,other_donors_ready:true});all.cycles.natural_m013.selected[0].donor=2;all.crowd.state.poses[0].appearance.choice=2;assert.equal(naturalM013(all).selected,2);
 const wrongDonor=structuredClone(all);wrongDonor.crowd.state.poses[0].appearance.choice=9;assert.throws(()=>naturalM013(wrongDonor));
 const stale=structuredClone(global);stale.police.role_lod.full_keys[0].revision={Police:20};assert.throws(()=>naturalM013(stale));
 const duplicated=structuredClone(global);duplicated.police.role_lod.coarse_keys[0].id=officer;assert.throws(()=>naturalM013(duplicated));
 const lost=structuredClone(global);lost.police.role_lod.full_keys=[];assert.throws(()=>naturalM013(lost));
 const held=structuredClone(global);held.physics.held_source_prefix=true;held.crowd.state.poses=[];assert.equal(naturalM013(held).selected,2);

 const routeState=length=>({navigation:{revision:3},game:{car:{x:0,y:0,h:0},car_support:{level:0}},drive_route:{state:'ready',revision:3,from:[0,0,0],goal:[length,0],reached:true,gap:0,length,points:[[0,0],[length,0]],stations:[0,length],levels:[0,0],edges:[{id:'actual-query-fixture',speed:6}]}});
 const long=routeState(516.419),local=routeState(40);
 assert.equal(riderRouteCandidate(long,long.drive_route.goal).rejection,'local_profile_limits');
 assert(riderRouteCandidate(local,local.drive_route.goal).way,'a later reachable candidate remains selectable');
 for(const state of ['no_route','outside','missing']){const s=routeState(40);s.drive_route={state,revision:3};assert.equal(riderRouteCandidate(s,[40,0]).rejection,state);}
 const fault=routeState(40);fault.drive_route={state:'error',revision:3,kind:'source',reason:'real failure'};assert.throws(()=>riderRouteCandidate(fault,[40,0]));
 const bad=routeState(40);bad.drive_route.from[0]=1;assert.throws(()=>riderRouteCandidate(bad,[40,0]),'invalid Source/body proof is not an unreachable-candidate retry');
 const driver={x:0,y:0,h:0};
 const candidate={x:12,y:0,vx:-6.75,vy:0,level:0,rider:{}};
 assert.equal(riderApproach(driver,candidate).closing_bound,19.75);
 assert.equal(riderApproach(driver,{...candidate,vx:6.75}).closing_bound,6.25,'ordinary controls can overtake the actual courier profile');
 assert.equal(riderApproach(driver,{...candidate,vx:10.25}),null,'insufficient closing speed must still refuse selection');
 assert.equal(riderApproach(driver,{...candidate,x:-12}),null,'no forced forward U-turn');
 assert.equal(riderApproach(driver,{...candidate,level:-1}),null,'no invented layer connection');
 assert.equal(riderApproach(driver,{...candidate,vx:NaN}),null);
 const actualCar={x:-4193.709119576981,y:2253.027326130338,h:1.5708772597530192};
 const actualNorth={x:-4196.05321467962,y:2405.5281773615857,vx:-2.0553033772375784,vy:4.110405687461025,level:0,rider:{}};
 assert(riderApproach(actualCar,actualNorth)?.distance>150,'actual mapped northbound rider remains selectable');
 assert.equal(riderApproach(driver,{...candidate,x:201}),null,'selection remains bounded');
 const failure=new assert.AssertionError({message:'actual route unavailable'}),cached=failure.stack;
 attachRiderPartial(failure,{target:{slot:26,generation:1},last_directions:{state:'missing'}});
 assert(failure.stack.startsWith(cached)&&failure.stack.includes('"state":"missing"'));
 assert(failure.message.includes('"slot":26')&&failure.rider_partial.target.generation===1);
 const car={slot:1,generation:1},person={slot:2,generation:1},look={hex:[1,2,3,4],sleeves:true};
 const old={id:car,kind:'bike',courier:null,rider:{look,seed:104729}};
 const event={car,person,bag:null,source_look:look,external:[7,9]};
 const loose={id:car,kind:'bike',courier:null,rider:null,x:0,y:0,h:0,height:0,vx:0,vy:0,paint:[0,0,0,1]};
 const s={cycles:{requested:true,contacts:{fault:null,bags:[]}},traffic:{cycle_poses:[]},
  motion:{cycle_poses:[loose],events:[{a:'Foreground',b:'City(CityActorId { slot: 1, generation: 1 })',detached:car,hit:6}]},
  crowd:{state:{active:1,poses:[{id:person,state:'down',held:false,height:0,appearance:{look},rider_seed:104729}]}},
  physics:{epoch:7,scene:{steps:9},r2:{proxies:[],ridden_bikes:[{id:car,body_handle:[4,1],readback:{owner:7,sequence:9,mass:90,wheel_count:2,linear_velocity:[1,0,0],angular_velocity:[0,0,0],wheel_rotation:[0,0,0,0],wheel_steering:[0,0,0,0],suspension_length:[.1,.1,0,0],wheel_contact:[true,true,false,false],model:Array.from({length:4},(_,i)=>Array.from({length:4},(_,j)=>Number(i===j)))}}],contacts:[{key:{Car:car},already_solved:true,closing_speed:6,impulse:[900,0,0]}]}}};
 riderReceipt(s,old,event);
 for(const change of[
  (s,e)=>e.external[0]++, (s,e)=>e.source_look.hex[0]++,
  s=>s.crowd.state.poses[0].id=car,s=>s.physics.r2.contacts[0].impulse=[0,0,0],
  s=>s.motion.cycle_poses[0].rider={look,seed:104729},
 ]){const state=structuredClone(s),e=structuredClone(event);change(state,e);assert.throws(()=>riderReceipt(state,old,e));}
}
