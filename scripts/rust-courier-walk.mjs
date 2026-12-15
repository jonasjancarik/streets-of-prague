// Genuine Core WalkingWay + ordinary Eye controls; no placement or path synthesis.
import assert from 'node:assert/strict';
import {routeSummary} from './rust-courier-route.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const distance=(s,p)=>Math.hypot(s.game.walker.x-p[0],s.game.walker.y-p[1]);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
// Revalidate every revision, but do not walk back to a connector already
// traversed on the identical remaining Source segment. A changed suffix or
// an actor outside that segment starts the new qualified way at its first node.
export function continuedWalkIndex(previous,index,next,walker,radius){
  if(!previous||index<1||index>=previous.points.length)return 0;
  if(previous.from?.level!==next.from?.level)return 0;
  const suffix=previous.points.slice(index),n=next.points.length-suffix.length;
  if(n<1||suffix.some((p,i)=>p[0]!==next.points[n+i][0]||p[1]!==next.points[n+i][1]))return 0;
  const a=next.points[n-1],b=next.points[n],dx=b[0]-a[0],dy=b[1]-a[1],length2=dx*dx+dy*dy;
  if(!length2)return 0;
  const t=((walker.x-a[0])*dx+(walker.y-a[1])*dy)/length2;
  return t>=0&&t<=1&&Math.hypot(walker.x-a[0]-t*dx,walker.y-a[1]-t*dy)<=radius?n:0;
}
export function usableWalk(s,goal,endpointGap=10,goalLevel=null){
  const w=s.walk_route,p=s.game.walker;
  assert.equal(w?.state,'ready',`actual walking directions unavailable: ${JSON.stringify(w)}`);
  assert.equal(w.profile,'native_known_foot');assert.equal(w.revision,s.navigation.revision,'stale walking directions');
  assert.deepEqual(w.from,{x:p.x,y:p.y,level:s.game.walker_support.level});
  assert.deepEqual(w.goal,{x:goal[0],y:goal[1],level:goalLevel},'Source goal must retain its actual optional level');
  assert(w.start_access===true&&Number.isFinite(w.start_gap)&&w.start_gap>=0&&w.start_gap<=30,'actual first walking connector was not access-qualified');
  assert(typeof w.reached==='boolean'&&typeof w.nearest_path==='boolean'&&(w.reached||w.nearest_path),'no Source reached/nearest walking path');
  assert(Number.isFinite(w.gap)&&w.gap>=0&&w.gap<=endpointGap,'actual walking endpoint remains outside required arrival range');
  assert(w.points?.length>=2&&w.points.length<=8192&&w.points.every(q=>q.length===2&&q.every(Number.isFinite)));
  assert(w.stations?.length===w.points.length&&w.stations[0]===0&&w.stations.every(Number.isFinite));
  assert(Number.isFinite(w.length)&&w.length>=0&&w.length===w.stations.at(-1));
  for(let n=1;n<w.stations.length;n++)assert(w.stations[n]>=w.stations[n-1],'invalid actual walking stations');
  assert(distance(s,w.points[0])<=30,'source start connector exceeds actual search window');
  assert(Math.abs(distance(s,w.points[0])-w.start_gap)<1e-6,'walking start proof names another connector');
  const actualGap=Math.hypot(w.points.at(-1)[0]-goal[0],w.points.at(-1)[1]-goal[1]);
  assert(actualGap<=endpointGap,'walking endpoint does not enter Source arrival range');
  assert(Math.abs(actualGap-w.gap)<1e-6,'walking endpoint summary names another gap');
  return w;
}
// The contact ledger is city-wide. A pedestrian continuously pressed
// against a distant parked car was costing one status round trip per tick.
// Keep single-tick observation for every other mutation, incomplete ledger
// or push within the walker's reach plus the feedback margin. This changes
// only how long the runner holds the same controls on a straight segment.
function needsContactSample(s,speed) {
  const c=s.crowd?.person_contacts;
  if(!c||c.mutations===0)return false;
  const rows=c.mutation_records;
  if(c.fault||c.mutation_records_truncated!==false||!Array.isArray(rows)||rows.length!==c.mutations)return true;
  return rows.some(row=>{
    const push=row?.CivilianPush;
    if(!push?.car?.City||Object.keys(row).length!==1)return true;
    const {from,to}=push;
    if(![from,to].every(p=>Array.isArray(p)&&p.length===2&&p.every(Number.isFinite)))return true;
    return distance(s,from)<=speed+2+Math.hypot(to[0]-from[0],to[1]-from[1]);
  });
}
// The final goal can lie beside a long genuine Source detour. Batch only on
// the current straight segment, including its slow approach to the unchanged
// arrival radius. Turns, contact, interrupted control and holds stay one tick.
export function walkingCruiseSteps(s,point,{goal=point,stalled=0,waypointRadius=.2,interrupted=false}={}){
  assert(Number.isFinite(waypointRadius)&&waypointRadius>=.2&&waypointRadius<=1,'bounded actual waypoint radius');
  const p=s.game.walker,d=Math.hypot(point[0]-p.x,point[1]-p.y),turn=wrap(Math.atan2(point[1]-p.y,point[0]-p.x)-p.h);
  if(!Number.isFinite(d)||!Number.isFinite(turn)||Math.abs(turn)>=.02)return 1;
  const physics=s.physics,speed=Math.max(7.5,Math.hypot(p.vx,p.vy));
  if(!Number.isFinite(speed)||stalled||interrupted||physics?.ready!==true||physics.error||physics.scene?.fault
    ||physics.held_source_prefix||physics.r2_consumer_wait||!(physics.r2_requested===false||physics.r2_ready===true)
    ||s.game.driving||s.game.paused||s.game.boarding?.play||s.blocked||p.flight||p.down>0||needsContactSample(s,speed))return 1;
  // Source admits at most7.5m/s; actual overspeed remains a larger bound.
  // Long straight batches retain the existing two-metre feedback margin.
  // Near a node, pay attention again BEFORE its actual radius, rather than
  // issuing one RPC per slow tick across the entire last three metres.
  const nearGoal=distance(s,goal)<=14,reserve=d<3||nearGoal?waypointRadius:2;
  return Math.max(1,Math.min(nearGoal?6:60,Math.floor((d-reserve)/speed*60)));
}
// A guide can leave a stop between ordinary controls. Request a new
// WalkingWay on material displacement, with finer feedback near the goal.
// A finished route can only continue toward a genuinely moved target.
function followPoint(walker,previous,current,finished){
  assert(Array.isArray(current)&&current.length===2&&current.every(Number.isFinite),'missing live walking target');
  const moved=Math.hypot(current[0]-previous[0],current[1]-previous[1]);
  const gap=Math.hypot(walker.x-previous[0],walker.y-previous[1]);
  const threshold=finished ? .2 : Math.min(20,Math.max(2,gap*.25));
  return moved>threshold ? [...current] : null;
}
export async function walkSourceRoute({call,step,mark,recordWalkRoute,onStep=()=>{}},{goal,label,arrived,guard,endpointGap=10,qualifyWay=()=>{},goalLevel=null,movingGoal=null,onObstruction=null,contactBlocked=null,stepAllowance=null,interrupted=()=>null,waypointRadius=.2,pace='walk'}){
  assert(Number.isFinite(waypointRadius)&&waypointRadius>=.2&&waypointRadius<=1,'bounded ordinary intermediate-node steering radius');
  assert(['walk','run'].includes(pace),'ordinary walking or running controls required');
  let s=await call({op:'status'}),way,index=0,steps=0,queries=0,readyPaths=0,stalled=0,best=Infinity,obstructionTried=false;
  let lastControl=null,allowance={profile:'default_courier',max_steps:7200},allowanceSet=false,oriented=false;const detours=[];
  const start=Date.now(),elapsedStart=s.game.elapsed,records=[],controls=[],wait={polls:0,steps:0,wall_ms:0},batching={steps:0,batches:0,max_batch:0,orbit_requests:0,straight_reused_heading:0};
  const check=()=>{assert(Date.now()-start<120000&&steps<allowance.max_steps,'bounded ordinary walking approach exhausted');
    assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused&&s.game.walker.flight==null,'walking lost actual foot control');guard(s);};
  async function advance(input,count){if(stepAllowance){count=Math.min(count,allowance.max_steps-steps);assert(count>0,'bounded ordinary walking approach exhausted');}const before=s;s=await step(input,count);steps+=count;onStep(before,s,count);
    batching.steps+=count;batching.batches++;batching.max_batch=Math.max(batching.max_batch,count);
    const contact=s.crowd?.person_contacts;
    lastControl={steps,count,index,input,target:way?.points[index],before:[before.game.walker.x,before.game.walker.y],after:[s.game.walker.x,s.game.walker.y],heading:s.game.walker.h,velocity:[s.game.walker.vx,s.game.walker.vy],clock:s.progress.clock,mutations:contact?.mutation_records?.slice(0,2)};
    if(controls.length<64&&(steps%30<count||contact?.mutations>0))controls.push(lastControl);
  }
  await call({op:'view',view:'eye'});
  try{
    while(!arrived(s)){
      check();
      const reason=interrupted(s);
      if(reason){
        mark(`courier-${label}-walking-interrupted`,{...s,courier_walk_interruption:reason});
        return {label,goal,steps,queries,ready_paths:readyPaths,wait,records,step_allowance:allowance,detours,point:[s.game.walker.x,s.game.walker.y],clock:s.progress.clock,interrupted:reason};
      }
      if(movingGoal&&way){
        const target=followPoint(s.game.walker,goal,movingGoal(s),index>=way.points.length);
        if(target){goal=target;way=undefined;}
      }
      if(!way||way.revision!==s.navigation.revision){
        assert(queries<1200&&readyPaths<64,'bounded walking query/readiness budget exhausted');
        const clock=s.progress.clock;s=await call({op:'walk_route',x:goal[0],y:goal[1],...(goalLevel===null?{}:{level:goalLevel})});queries++;
        const record=recordWalkRoute(s.walk_route);records.push({...routeSummary(s.walk_route),...record,
          navigation_owners:{tiles:s.navigation.tiles,metadata:s.navigation.metadata?.wanted,retired_revision:s.navigation.retired_revision}});
        assert(record.bytes<=2*1024*1024&&record.sha256);assert.equal(s.progress.clock,clock,'read-only walking query advanced clock');
        if(['missing','unready'].includes(s.walk_route?.state)){
          assert.notEqual(s.walk_route.reason,'actual on-foot walker required','walking query refuses the actual actor phase');
          const began=Date.now();assert(wait.polls<1200&&wait.steps<1200&&wait.wall_ms<60000,'walking access/metadata remained unready');
          wait.polls++;wait.steps++;await advance({},1);await sleep(10);wait.wall_ms+=Date.now()-began;way=undefined;continue;
        }
        const next=usableWalk(s,goal,endpointGap,goalLevel);qualifyWay(s,next);
        const continued=continuedWalkIndex(way,index,next,s.game.walker,waypointRadius);way=next;
        if(stepAllowance&&!allowanceSet){
          const admitted=stepAllowance(way,steps);
          assert(admitted&&Number.isInteger(admitted.max_steps)&&admitted.max_steps>=7200&&admitted.max_steps<=36000&&admitted.max_steps>steps,'invalid bounded walking allowance');
          allowance=admitted;allowanceSet=true;
        }
        readyPaths++;index=continued;best=Infinity;stalled=0;obstructionTried=false;
        if(readyPaths===1)mark(`courier-${label}-actual-walking-way`,s);
      }
      assert(index<way.points.length,'actual walking way ended before Source arrival; no invented goal connector');
      const point=way.points[index],d=distance(s,point);
      if(d<(index+1<way.points.length?waypointRadius:.2)){index++;best=Infinity;stalled=0;obstructionTried=false;if(index===way.points.length)await advance({},1);continue;}
      const p=s.game.walker,dx=point[0]-p.x,dy=point[1]-p.y;
      const yaw=wrap(Math.atan2(dy,dx)-p.h);
      if(!oriented||Math.abs(yaw)>1e-4){s=await call({op:'orbit',yaw,pitch:0});oriented=true;batching.orbit_requests++;check();}else batching.straight_reused_heading++;
      const count=walkingCruiseSteps(s,point,{goal,stalled,waypointRadius:index+1<way.points.length?waypointRadius:.2});
      await advance(pace==='run'?{throttle:1,run:true}:{throttle:d<1?.4:.8,run:d>3&&distance(s,goal)>14},count);
      if(d<best-.05){best=d;stalled=0;}else stalled+=count;
      // A caller can prove a specific contact from the ordinary post-step
      // readback. Keep the existing timeout for every unclassified stall.
      if(onObstruction&&!obstructionTried&&(stalled>=90||
          (stalled>=8&&contactBlocked?.(s,way,index)))){
        obstructionTried=true;
        const bypass=await onObstruction({call,advance:async(input,count=1)=>{await advance(input,count);return s;},status:()=>s,check,mark,way,index,defer:()=>{obstructionTried=false;}});
        // A knockdown or missing contact at the first sample is not a
        // corridor attempt. Keep the same stall deadline, one real try.
        if(bypass){
          detours.push({point:[s.game.walker.x,s.game.walker.y],clock:s.progress.clock});
          way=undefined;best=Infinity;stalled=0;continue;
        }
      }
      assert(stalled<240,'actual walking route is obstructed');
    }
    mark(`courier-${label}-ordinary-foot-arrival`,s);
  }finally{batching.wall_ms=Date.now()-start;batching.game_elapsed_delta_s=Number.isFinite(elapsedStart)&&Number.isFinite(s.game.elapsed)?s.game.elapsed-elapsedStart:null;batching.simulation_to_wall_ratio=batching.wall_ms&&batching.game_elapsed_delta_s!==null?batching.game_elapsed_delta_s*1000/batching.wall_ms:null;
    mark(`courier-${label}-walk-summary`,{...s,courier_walk:{label,goal,steps,queries,ready_paths:readyPaths,wait,records,step_allowance:allowance,controls,last_control:lastControl,detours,batching,waypoint_index:index,target:way?.points[index],way_revision:way?.revision}});}
  return {label,goal,steps,queries,ready_paths:readyPaths,wait,records,step_allowance:allowance,detours,batching,point:[s.game.walker.x,s.game.walker.y],clock:s.progress.clock};
}
export async function selfTest(){
  const at={x:1,y:0};
  assert.equal(followPoint(at,[120,0],[130,0],false),null);
  assert.deepEqual(followPoint(at,[120,0],[100,1],false),[100,1]);
  assert.deepEqual(followPoint(at,[2,0],[5,0],false),[5,0]);
  assert.equal(followPoint(at,[2,0],[2,0],true),null);
  assert.deepEqual(followPoint(at,[2,0],[2.5,0],true),[2.5,0]);
  assert.throws(()=>followPoint(at,[2,0],[NaN,0],false));
  const prior={points:[[0,0],[4,0],[8,0]]},next={points:[[1,0],[4,0],[8,0]]};
  assert.equal(continuedWalkIndex(prior,1,next,{x:2,y:0},.2),1);
  assert.equal(continuedWalkIndex(prior,1,next,{x:2,y:1},.2),0);
  assert.equal(continuedWalkIndex(prior,0,next,{x:2,y:0},.2),0);
  assert.equal(continuedWalkIndex(prior,1,{points:[[1,0],[4,1],[8,0]]},{x:2,y:0},.2),0);
  assert.equal(continuedWalkIndex(prior,1,next,{x:0,y:0},.2),0);
  const s={game:{walker:{x:0,y:0,h:0},walker_support:{level:0}},navigation:{revision:1},walk_route:{state:'ready',profile:'native_known_foot',revision:1,from:{x:0,y:0,level:0},goal:{x:50,y:0,level:null},start_access:true,start_gap:2,reached:true,nearest_path:false,gap:0,length:48,points:[[2,0],[50,0]],stations:[0,48]}};
  assert.equal(usableWalk(s,[50,0]),s.walk_route);
  assert.equal(walkingCruiseSteps(s,[25,0]),1);
  assert.equal(walkingCruiseSteps(s,[2,0]),1);
  assert.equal(walkingCruiseSteps(s,[0,25]),1);
  assert.equal(walkingCruiseSteps({...s,game:{...s.game,walker:{...s.game.walker,h:NaN}}},[25,0]),1);
  const ready={...s,physics:{ready:true,r2_requested:true,r2_ready:true},game:{...s.game,walker:{...s.game.walker,vx:0,vy:0}}};
  assert.equal(walkingCruiseSteps(ready,[25,0],{goal:[100,0]}),60);
  for(const d of [3,4,8,25]){const n=walkingCruiseSteps(ready,[d,0],{goal:[100,0]});assert(n*7.5/60<=d-2&&n<=60,'straight input cannot consume the next corner');}
  for(const patch of [{r2_ready:false},{held_source_prefix:true},{r2_consumer_wait:'actual_source_tile_parking'},{ready:false}])assert.equal(walkingCruiseSteps({...ready,physics:{...ready.physics,...patch}},[25,0],{goal:[100,0]}),1);
  assert.equal(walkingCruiseSteps(ready,[25,0],{goal:[10,0]}),6);assert.equal(walkingCruiseSteps(ready,[25,0],{goal:[100,0],stalled:6}),1);
  for(const d of [.2,.21,.3,.5,.9,1,1.6,2,2.9]){const n=walkingCruiseSteps(ready,[d,0],{goal:[100,0]});assert(n>=1&&n<=60);if(n>1)assert(n*7.5/60<=d-.2,'near-node input must end before the unchanged arrival radius');}
  assert.equal(walkingCruiseSteps(ready,[2,0],{goal:[100,0]}),14);assert.equal(walkingCruiseSteps(ready,[2,0],{goal:[100,0],waypointRadius:1}),8);assert.equal(walkingCruiseSteps(ready,[2,0]),6);
  for(const edit of [s=>s.game.walker.h=.02,s=>s.game.paused=true,s=>s.game.driving=true,s=>s.game.boarding={play:{}},s=>s.blocked=true,s=>s.game.walker.flight={},s=>s.game.walker.down=1,s=>s.game.walker.vx=NaN,s=>s.crowd={person_contacts:{mutations:1}}]){const bad=structuredClone(ready);edit(bad);assert.equal(walkingCruiseSteps(bad,[2,0],{goal:[100,0]}),1);}
  assert.equal(walkingCruiseSteps(ready,[2,0],{goal:[100,0],interrupted:true}),1);assert.throws(()=>walkingCruiseSteps(ready,[2,0],{waypointRadius:.1}));
  const remote={CivilianPush:{car:{City:{slot:3517,generation:1}},from:[-40,33],to:[-40.01,32.99]}};
  const sample=(row,extra={})=>walkingCruiseSteps({...ready,crowd:{person_contacts:{
    mutations:1,mutation_records:[row],mutation_records_truncated:false,...extra}}},[25,0],{goal:[100,0]});
  assert.equal(sample(remote),60);
  for(const extra of [{mutation_records_truncated:true},{mutations:2},{fault:'contact fault'}])assert.equal(sample(remote,extra),1);
  for(const row of [{PlayerPush:remote.CivilianPush},{PlayerKnock:{}},{...remote,PlayerPush:{}},
      ...[{to:[0,0]},{from:[9,0]},{from:[NaN,0]},{car:'Foreground'}].map(edit=>({CivilianPush:{...remote.CivilianPush,...edit}}))]){
    assert.equal(sample(row),1);
  }
  const fast={...ready,game:{...ready.game,walker:{...ready.game.walker,vx:20}}};assert.equal(walkingCruiseSteps(fast,[3,0],{goal:[100,0]}),3,'actual overspeed also bounds the same input');
  const authored=structuredClone(s);authored.walk_route.goal.level=-1;assert.equal(usableWalk(authored,[50,0],10,-1),authored.walk_route);
  assert.throws(()=>usableWalk(authored,[50,0]));
  const nearest=structuredClone(s);nearest.walk_route={...nearest.walk_route,reached:false,nearest_path:true,gap:9,length:39,points:[[2,0],[41,0]],stations:[0,39]};assert.equal(usableWalk(nearest,[50,0]),nearest.walk_route);
  for(const field of ['start_access','revision','gap']){const bad=structuredClone(s);bad.walk_route[field]=field==='start_access'?false:999;assert.throws(()=>usableWalk(bad,[50,0]));}
  const inferred=structuredClone(s);inferred.walk_route.goal.level=0;assert.throws(()=>usableWalk(inferred,[50,0]));
  const blocked=structuredClone(nearest);blocked.walk_route.points[1]=[39,0];assert.throws(()=>usableWalk(blocked,[50,0]));
  const current={...s,game:{...s.game,driving:false,paused:false,boarding:{play:null}},progress:{clock:10}};
  const replies=[],commands=[];
  const context={call:async command=>{commands.push(command);return command.op==='walk_route'?{...current,walk_route:{...s.walk_route,start_access:false}}:current;},
    step:()=>assert.fail('unqualified connector must never produce movement'),mark:()=>{},recordWalkRoute:reply=>{replies.push(reply);return{bytes:500,sha256:'actual-test-hash'};}};
  await assert.rejects(walkSourceRoute(context,{goal:[50,0],label:'cpu-contract',arrived:()=>false,guard:()=>{}}),/first walking connector/);
  for(const readyAt of [135,300]){
    let ticks=0,tries=0,first;
    const stuck={...context,recordWalkRoute:()=>({bytes:500,sha256:'actual-test-hash'}),call:async()=>current,step:async(_,n)=>{ticks+=n;return current;}};
    await assert.rejects(walkSourceRoute(stuck,{goal:[50,0],label:'late-contact',arrived:()=>false,guard:()=>{},
      onObstruction:async({defer})=>{first??=ticks;if(ticks<readyAt){defer();return false;}tries++;return false;}
    }),/actual walking route is obstructed/);
    assert(first>=90&&first<135&&ticks>=240&&ticks<270);
    assert.equal(tries,readyAt===135?1:0);
  }
  assert.equal(replies.length,1);assert.equal(replies[0].start_access,false);assert.equal(commands.filter(c=>c.op==='walk_route').length,1);
}
