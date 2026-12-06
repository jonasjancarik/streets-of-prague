// Ordinary controls only. Root runs the real device; --self-test is CPU-only.
import assert from 'node:assert/strict';
import {pursuit} from './rust-driving-controls.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {nearestFrontDoor,originalCarGap} from './rust-courier-smoke.mjs';
import {originalHatch} from './rust-courier-route.mjs';
import {neighborStatus} from './rust-rapier-r1-check.mjs';
import {treeDetours} from './rust-rapier-underpass-tree-walk.mjs';
const same=(a,b)=>a[0]===b[0]&&a[1]===b[1],speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
export function westernWalkingAllowance(way,consumed=0){
  assert(Number.isFinite(way.length)&&way.length>=0&&Number.isFinite(way.start_gap)&&way.start_gap>=0
    &&Array.isArray(way.points)&&way.points.length>=2&&way.points.length<=8192&&Number.isInteger(consumed)&&consumed>=0,'actual first Way required for walking allowance');
  // Ordinary .4 forward throttle targets1.44m/s. Reserve a slower1.2m/s
  // planning pace, .5s per real point for turning/settling, and the SAME four
  // <=1200-tick local maneuvers. This is a finite external-driver allowance,
  // never a Source clock/deadline, collision or arrival predicate change.
  const metres=way.length+way.start_gap,minimum_speed=1.2,point_settle_seconds=.5*way.points.length,
    detour_steps=4*1200,settle_seconds=5;
  const max_steps=Math.max(7200,consumed+Math.ceil(60*(metres/minimum_speed+point_settle_seconds+settle_seconds))+detour_steps);
  assert(max_steps<=36000,'actual first Western walking Way exceeds finite600sim-second allowance');
  return{profile:'western_actual_first_way',max_steps,first_way_length:way.length,start_gap:way.start_gap,points:way.points.length,
    admitted_after_steps:consumed,minimum_speed,point_settle_seconds,settle_seconds,detour_steps,hard_max_steps:36000};
}
export function westernPlan(tile,contact){
  assert.equal(tile.i,51);assert.equal(tile.j,61);
  const street=tile.drive.find(e=>e.id==='1838549219>25674684>0');
  assert(street&&street.name==='Petřínská'&&street.oneway===true&&!street.tunnel);
  const tunnel=tile.walk.find(e=>e.id==='300107604>300107605>0');
  assert(tunnel?.tunnel&&tunnel.level===-1&&tunnel.pts.length===2);
  const before=tile.walk.find(e=>e.v===tunnel.u&&!e.tunnel),after=tile.walk.find(e=>e.u===tunnel.v&&!e.tunnel);
  assert(before&&after);
  const mid=tunnel.pts[0].map((v,i)=>(v+tunnel.pts[1][i])/2);
  const structure=tile.structures.find(s=>s.kind==='tunnel'&&s.level===tunnel.level);assert(structure);
  const ring=structure.polys.map(p=>p[0]).find(r=>mid[0]>=Math.min(...r.map(p=>p[0]))&&mid[0]<=Math.max(...r.map(p=>p[0]))&&mid[1]>=Math.min(...r.map(p=>p[1]))&&mid[1]<=Math.max(...r.map(p=>p[1])));assert(ring);
  assert(ring.reduce((n,a,i)=>{const b=ring[(i+1)%ring.length];return n+a[0]*b[1]-b[0]*a[1];},0)<0,'actual portal rings must preserve Source clockwise order');
  const edge=ring.map((a,i)=>[a,ring[(i+1)%ring.length]]).filter(([a,b])=>Math.hypot(b[0]-a[0],b[1]-a[1])<10).sort((a,b)=>(b[0][1]+b[1][1])-(a[0][1]+a[1][1]))[0];assert(edge);
  const [a,b]=edge,length=Math.hypot(b[0]-a[0],b[1]-a[1]),outward=[-(b[1]-a[1])/length,(b[0]-a[0])/length];
  const center=a.map((v,i)=>v+(b[i]-v)*.8);
  const portal={edge,source_fraction:.8,center,outward,outside:center.map((v,i)=>v+outward[i]*1.5),inside:center.map((v,i)=>v-outward[i]*.75)};
  return {tile:[51,61],street_id:street.id,tunnel_id:tunnel.id,
    // Revisit the SAME already-driven contact street, then its actual connected
    // Petřínská polyline. Westward is explicitly AGAINST the mapped one-way.
    west:[contact.approach_points[2],contact.approach_points[1],...street.pts.slice().reverse()],
    entry:before.pts[0],exit:after.pts.at(-1),tunnel:structuredClone(tunnel.pts),portal,
    movement_scope:'ordinary westward reverse against mapped direction; not a legal DriveWay',
    foot_scope:'actual Core WalkingWay and legacy walker support; Rapier owns detached props only'};
}
// Submission proof only; Root still reviews the actual left slope. The central
// opening matches current Source/data and is not a closure acceptance claim.
export function underpassGroundPicture(capture,view){
  assert.equal(capture.game.walker_support.level,-1);assert.equal(capture.game.view,view);
  const n=capture.capture_draw.underground_ground_base_draws;
  assert(Number.isSafeInteger(n)&&n>=0,'actual GroundBase picture counter required');
  if(view==='eye'||view==='third')assert(n>0,'underground street view did not submit the genuine two-sided GroundBase');
  else assert.equal(n,0,'normal overhead changed authored base culling');
  const source=capture.shared_lighting?.cutaway;
  assert(source?.requested&&!source.pending&&source.epoch>0&&Number.isFinite(source.phase),'actual Source cutaway/support picture is pending');
  const {cut,dig}=source.picture;assert.equal(source.physics_cut,false);assert.equal(source.new_gpu_bytes,0);assert.equal(source.new_queue_bytes,0);
  assert.equal(cut.length,4);assert.equal(dig.length,4);assert([...cut,...dig].every(Number.isFinite));
  if(view==='eye'){assert.equal(cut[3],0,'Eye must retain the actual passage vault');assert.equal(dig[2],0);}
  else{assert(cut[3]>.3&&dig[2]>.3,'actual buried Source CUT/DIG never opened');assert.equal(cut[3],dig[2]);}
  return{view,camera:capture.camera,two_sided_base_draws:n,source_cutaway:source,visual_review_required:true};
}
export async function observeWestern({call,step,shot,mark,source,recordWalkRoute}){
  const plan=source.western;assert(plan&&recordWalkRoute);
  let s=await call({op:'status'});const {p}=neighborStatus(s),epoch=p.epoch,
    home=structuredClone(p.poses),start=[s.game.car.x,s.game.car.y],published=p.io.upgrade.published;
  let steps=0,reverseSteps=0,reverseDistance=0,installed=false;
  const traversal=[null,null],localTrees=treeDetours();
  const samples=[];
  function guard(v){const {p}=neighborStatus(v);assert.equal(p.epoch,epoch);assert.deepEqual(p.poses,home,'western journey changed sleeping Home props');
    installed ||= p.installed.some(t=>same(t.tile,plan.tile));return p;}
  async function advance(input,count=1){const before=s;s=await step(input,count);steps+=count;guard(s);return before;}
  async function drive(points,reverse,label){
    const from=[s.game.car.x,s.game.car.y],until=Date.now()+120000;let segment=0,best=Infinity,stalled=0;
    for(let n=0;n<24000&&segment<points.length&&Date.now()<until;n++){
      guard(s);const car=s.game.car;
      const state=reverse?{...s,game:{...s.game,car:{...car,h:car.h+Math.PI}}}:s;
      const control=pursuit(state,segment,from,points,{cruise:3.5,turnSpeed:2,arrival:1.2});
      if(control.reached){segment++;best=Infinity;stalled=0;continue;}
      const input=reverse?{throttle:-control.input.throttle,steer:-control.input.steer}:control.input;
      await advance(input);
      if(reverse){reverseSteps++;reverseDistance+=Math.hypot(s.game.car.x-car.x,s.game.car.y-car.y);}
      const left=Math.hypot(s.game.car.x-points[segment][0],s.game.car.y-points[segment][1]);
      if(left<best-.03){best=left;stalled=0;}else stalled++;
      assert(stalled<600,`${label}: ordinary street controls are obstructed`);
    }
    assert.equal(segment,points.length,`${label}: ordinary drive bounds exhausted`);
    for(let n=0;n<360&&speed(s)>.1;n++)await advance({handbrake:true});assert(speed(s)<.1);
    samples.push({label,car:s.game.car,installed:s.physics.installed,shape_bytes:s.physics.scene.shape_reservation_bytes,collisions:s.game.collisions});mark(label,s);
  }
  await drive(plan.west,true,'r1-western-reverse-against-mapped-oneway');
  assert(installed&&s.physics.installed.some(t=>same(t.tile,plan.tile)),'whole western collider receipt was not installed');
  assert(s.physics.io.upgrade.published>published,'western owner was not atomically upgraded');
  await advance({handbrake:true},180);
  await shot('r1-western-parked-third','third');await shot('r1-western-parked-top','overhead');
  const parked=structuredClone(s.game.car);s=await call({op:'interact'});
  for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)await advance({});
  assert(!s.game.driving&&!s.game.boarding.play,'ordinary western Hatch exit did not complete');
  async function walk(goal,label,arrived=v=>Math.hypot(v.game.walker.x-goal[0],v.game.walker.y-goal[1])<.5,goalLevel=null){
    const result=await walkSourceRoute({call,step:async(input,count=1)=>{await advance(input,count);const w=s.game.walker;
      if(s.game.walker_support.level===-1)for(let i=0;i<plan.tunnel.length;i++)if(!traversal[i]&&Math.hypot(w.x-plan.tunnel[i][0],w.y-plan.tunnel[i][1])<1)
        traversal[i]={point:[w.x,w.y],level:s.game.walker_support.level,height:s.game.walker_support.height,elapsed:s.game.elapsed};
      return s;},mark,recordWalkRoute},{goal,label,arrived,endpointGap:.5,goalLevel,onObstruction:localTrees.onObstruction,stepAllowance:westernWalkingAllowance,guard:v=>{
        guard(v);assert(!v.game.driving);originalHatch(v,{occupied:false});
        assert(Math.hypot(v.game.car.x-parked.x,v.game.car.y-parked.y)<5,'actual null-control Hatch rolled outside this bounded review');
      }});s=await call({op:'status'});return result;
  }
  const walks=[];walks.push(await walk(plan.portal.outside,'western-authored-north-portal-approach'));
  walks.push(await walk(plan.portal.inside,'western-natural-portal-entry',v=>Math.hypot(v.game.walker.x-plan.portal.inside[0],v.game.walker.y-plan.portal.inside[1])<.25&&v.game.walker_support.level===-1));
  assert.equal(s.game.walker_support.level,-1,'ordinary access-qualified portal approach did not naturally select level -1');
  walks.push(await walk(plan.tunnel[0],'western-real-underpass',undefined,-1));
  assert(traversal.every(Boolean),'actual walker did not traverse BOTH mapped ends on level -1 support; nearby arrival is not tunnel proof');
  const groundPictures={eye:underpassGroundPicture(await shot('r1-western-underpass-eye','eye'),'eye')};
  groundPictures.third=underpassGroundPicture(await shot('r1-western-underpass-third','third'),'third');
  groundPictures.top=underpassGroundPicture(await shot('r1-western-underpass-top','overhead'),'overhead');
  walks.push(await walk(plan.portal.inside,'western-return-through-actual-bore',undefined,-1));
  const localExit={source:plan.portal,kind:'ordinary local controls; not a WalkingWay/access certificate',before:{point:[s.game.walker.x,s.game.walker.y],support:s.game.walker_support},steps:0};
  let best=Infinity,stalled=0;
  while(Math.hypot(s.game.walker.x-plan.portal.outside[0],s.game.walker.y-plan.portal.outside[1])>.2){
    const w=s.game.walker,d=Math.hypot(w.x-plan.portal.outside[0],w.y-plan.portal.outside[1]);
    await call({op:'orbit',yaw:Math.atan2(Math.sin(Math.atan2(plan.portal.outside[1]-w.y,plan.portal.outside[0]-w.x)-w.h),Math.cos(Math.atan2(plan.portal.outside[1]-w.y,plan.portal.outside[0]-w.x)-w.h)),pitch:0});
    await advance({throttle:.4});localExit.steps++;
    if(d<best-.02){best=d;stalled=0;}else stalled++;
    assert(localExit.steps<300&&stalled<180,'actual authored local portal exit obstructed');
  }
  assert.equal(s.game.walker_support.level,0,'local exit did not naturally regain actual upper support');
  localExit.after={point:[s.game.walker.x,s.game.walker.y],support:s.game.walker_support};mark('r1-western-natural-local-portal-exit',s);
  walks.push(await walk(nearestFrontDoor(s),'western-return-actual-hatch',v=>originalCarGap(v)<=1.8));
  s=await call({op:'interact'});
  for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)await advance({});
  assert(s.game.driving&&!s.game.boarding.play,'ordinary return did not remount Original Hatch');originalHatch(s);
  await call({op:'view',view:'third'});
  await drive([...plan.west.slice(0,-1).reverse(),start],false,'r1-western-returned-home');
  for(let n=0;n<120&&s.physics.installed.some(t=>same(t.tile,plan.tile));n++){await advance({handbrake:true});await sleep(16);}
  assert(!s.physics.required.some(t=>same(t,plan.tile))&&!s.physics.installed.some(t=>same(t.tile,plan.tile)),'unused western colliders did not retire');
  guard(s);await shot('r1-western-returned-home-third','third');
  return {plan,samples,walks,ground_pictures:groundPictures,local_tree_detours:localTrees.receipts,local_exit:localExit,steps,parked_initial:parked,reverse_steps:reverseSteps,reverse_distance:reverseDistance,actual_level_minus_one_traversed:true,traversal,
    western_colliders_retired:true,upper_terrain_preserved:true,performance_qualified:false,
    walker_authority:'existing Source-support walker, not Rapier',prop_authority:'Rapier only after genuine knock'};
}
