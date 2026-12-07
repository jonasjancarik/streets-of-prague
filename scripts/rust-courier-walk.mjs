// Genuine Core WalkingWay + ordinary Eye controls; no placement or path synthesis.
import assert from 'node:assert/strict';
import {routeSummary} from './rust-courier-route.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const distance=(s,p)=>Math.hypot(s.game.walker.x-p[0],s.game.walker.y-p[1]);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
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
// The final goal can lie beside a long genuine Source detour. Batch only on
// the current straight segment; corners/arrival keep single-step steering.
export function walkingCruiseSteps(s,point){
  const p=s.game.walker,d=Math.hypot(point[0]-p.x,point[1]-p.y),turn=wrap(Math.atan2(point[1]-p.y,point[0]-p.x)-p.h);
  return Number.isFinite(d)&&Number.isFinite(turn)&&d>=3&&Math.abs(turn)<.08?6:1;
}
export async function walkSourceRoute({call,step,mark,recordWalkRoute,onStep=()=>{}},{goal,label,arrived,guard,endpointGap=10,qualifyWay=()=>{},goalLevel=null,onObstruction=null,stepAllowance=null,interrupted=()=>null,waypointRadius=.2,pace='walk'}){
  assert(Number.isFinite(waypointRadius)&&waypointRadius>=.2&&waypointRadius<=1,'bounded ordinary intermediate-node steering radius');
  assert(['walk','run'].includes(pace),'ordinary walking or running controls required');
  let s=await call({op:'status'}),way,index=0,steps=0,queries=0,readyPaths=0,stalled=0,best=Infinity,obstructionTried=false;
  let lastControl=null,allowance={profile:'default_courier',max_steps:7200},allowanceSet=false;const detours=[];
  const start=Date.now(),records=[],controls=[],wait={polls:0,steps:0,wall_ms:0};
  const check=()=>{assert(Date.now()-start<120000&&steps<allowance.max_steps,'bounded ordinary walking approach exhausted');
    assert(!s.game.driving&&!s.game.boarding.play&&!s.game.paused&&s.game.walker.flight==null,'walking lost actual foot control');guard(s);};
  async function advance(input,count){if(stepAllowance){count=Math.min(count,allowance.max_steps-steps);assert(count>0,'bounded ordinary walking approach exhausted');}const before=s;s=await step(input,count);steps+=count;onStep(before,s,count);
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
      if(!way||way.revision!==s.navigation.revision){
        assert(queries<1200&&readyPaths<64,'bounded walking query/readiness budget exhausted');
        const clock=s.progress.clock;s=await call({op:'walk_route',x:goal[0],y:goal[1],...(goalLevel===null?{}:{level:goalLevel})});queries++;
        const record=recordWalkRoute(s.walk_route);records.push({...routeSummary(s.walk_route),...record});
        assert(record.bytes<=2*1024*1024&&record.sha256);assert.equal(s.progress.clock,clock,'read-only walking query advanced clock');
        if(['missing','unready'].includes(s.walk_route?.state)){
          assert.notEqual(s.walk_route.reason,'actual on-foot walker required','walking query refuses the actual actor phase');
          const began=Date.now();assert(wait.polls<1200&&wait.steps<1200&&wait.wall_ms<60000,'walking access/metadata remained unready');
          wait.polls++;wait.steps++;await advance({},1);await sleep(10);wait.wall_ms+=Date.now()-began;way=undefined;continue;
        }
        way=usableWalk(s,goal,endpointGap,goalLevel);qualifyWay(s,way);
        if(stepAllowance&&!allowanceSet){
          const admitted=stepAllowance(way,steps);
          assert(admitted&&Number.isInteger(admitted.max_steps)&&admitted.max_steps>=7200&&admitted.max_steps<=36000&&admitted.max_steps>steps,'invalid bounded walking allowance');
          allowance=admitted;allowanceSet=true;
        }
        readyPaths++;index=0;best=Infinity;stalled=0;obstructionTried=false;
        if(readyPaths===1)mark(`courier-${label}-actual-walking-way`,s);
      }
      assert(index<way.points.length,'actual walking way ended before Source arrival; no invented goal connector');
      const point=way.points[index],d=distance(s,point);
      if(d<(index+1<way.points.length?waypointRadius:.2)){index++;best=Infinity;stalled=0;obstructionTried=false;if(index===way.points.length)await advance({},1);continue;}
      const p=s.game.walker,dx=point[0]-p.x,dy=point[1]-p.y;
      await call({op:'orbit',yaw:wrap(Math.atan2(dy,dx)-p.h),pitch:0});
      const count=walkingCruiseSteps(s,point);
      await advance(pace==='run'?{throttle:1,run:true}:{throttle:d<1?.4:.8,run:d>3&&distance(s,goal)>14},count);
      if(d<best-.05){best=d;stalled=0;}else stalled+=count;
      if(onObstruction&&!obstructionTried&&stalled>=90){
        obstructionTried=true;
        if(await onObstruction({call,advance:async(input,count=1)=>{await advance(input,count);return s;},status:()=>s,check,mark,way,index})){
          detours.push({point:[s.game.walker.x,s.game.walker.y],clock:s.progress.clock});
          way=undefined;best=Infinity;stalled=0;continue;
        }
      }
      assert(stalled<240,'actual walking route is obstructed');
    }
    mark(`courier-${label}-ordinary-foot-arrival`,s);
  }finally{mark(`courier-${label}-walk-summary`,{...s,courier_walk:{label,goal,steps,queries,ready_paths:readyPaths,wait,records,step_allowance:allowance,controls,last_control:lastControl,detours,waypoint_index:index,target:way?.points[index],way_revision:way?.revision}});}
  return {label,goal,steps,queries,ready_paths:readyPaths,wait,records,step_allowance:allowance,detours,point:[s.game.walker.x,s.game.walker.y],clock:s.progress.clock};
}
export async function selfTest(){
  const s={game:{walker:{x:0,y:0,h:0},walker_support:{level:0}},navigation:{revision:1},walk_route:{state:'ready',profile:'native_known_foot',revision:1,from:{x:0,y:0,level:0},goal:{x:50,y:0,level:null},start_access:true,start_gap:2,reached:true,nearest_path:false,gap:0,length:48,points:[[2,0],[50,0]],stations:[0,48]}};
  assert.equal(usableWalk(s,[50,0]),s.walk_route);
  assert.equal(walkingCruiseSteps(s,[25,0]),6);
  assert.equal(walkingCruiseSteps(s,[2,0]),1);
  assert.equal(walkingCruiseSteps(s,[0,25]),1);
  assert.equal(walkingCruiseSteps({...s,game:{...s.game,walker:{...s.game.walker,h:NaN}}},[25,0]),1);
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
  assert.equal(replies.length,1);assert.equal(replies[0].start_access,false);assert.equal(commands.filter(c=>c.op==='walk_route').length,1);
}
