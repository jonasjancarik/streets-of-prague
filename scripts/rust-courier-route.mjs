// External ordinary-control observer. No route/movement/clock owner is created.
import assert from 'node:assert/strict';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {routeReadiness,usableWay} from './rust-taxi-route-check.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const distance=(s,p)=>Math.hypot(s.game.car.x-p[0],s.game.car.y-p[1]);
export function routeSummary(reply){
  assert(reply&&typeof reply==='object'&&!Array.isArray(reply),'actual directions reply absent');
  return {state:reply.state,revision:reply.revision,from:reply.from,goal:reply.goal,reached:reply.reached,gap:reply.gap,length:reply.length,
    points:reply.points?.length,first_point:reply.points?.[0],last_point:reply.points?.at(-1),edges:reply.edges?.length,
    nearest_path:reply.nearest_path,streets:reply.streets,start_access:reply.start_access,start_gap:reply.start_gap,
    kind:reply.kind,reason:reply.reason,point:reply.point,tile:reply.tile};
}
export function originalHatch(s,{occupied=true}={}){
  const p=s.player_vehicle;
  assert.equal(s.game.car.class,'hatch','classic observer requires the genuine original Hatch');
  assert(p&&p.id==null&&!p.controlled,'original Hatch was replaced by a City lease');
  assert.equal(p.key,s.pause_menu.scene_epoch*2**32+2,'foreign foreground body key');
  if(occupied)assert(s.game.driving&&!s.game.boarding.play,'original Hatch is not fully occupied');
  return p.key;
}
function station(s,way,i){const a=way.points[i-1],b=way.points[i],c=s.game.car,dx=b[0]-a[0],dy=b[1]-a[1];
  const t=Math.max(0,Math.min(1,((c.x-a[0])*dx+(c.y-a[1])*dy)/(dx*dx+dy*dy)));
  return way.stations[i-1]+t*(way.stations[i]-way.stations[i-1]);}
export function routeDirection(s,points){
  const [a,b]=points,c=s.game.car,angle=Math.atan2(b[1]-a[1],b[0]-a[0]);
  assert([c.h,angle].every(Number.isFinite)&&Math.hypot(b[0]-a[0],b[1]-a[1])>0);
  return Math.cos(angle-c.h)<0?-1:1;
}
export function routeControl(s,segment,points,direction,close){
  assert([1,-1].includes(direction));const c=s.game.car,wheelbase=c.axles?.front-c.axles?.rear,radius=c.physical_spec?.radius;
  assert(Number.isFinite(wheelbase)&&wheelbase>.1&&Number.isFinite(radius)&&radius>0);
  // A virtual travel heading changes only the external test-driver calculation.
  // The actual car pose, velocity, DriveWay points and runtime are untouched.
  const travel=direction===-1?{...s,game:{...s.game,car:{...c,h:c.h+Math.PI}}}:s;
  const control=pursuit(travel,segment,[c.x,c.y],points,{wheelbase,radius,cruise:close?1:direction===-1?6:9,turnSpeed:close?1:direction===-1?2:3,arrival:close?1:2,earlyCornerBrake:true});
  return control.reached?control:{input:{throttle:control.input.throttle*direction,steer:control.input.steer*direction}};
}
export async function driveCourierLeg({call,step,mission,mark,recordRoute,onStep=()=>{},walkingArrival},{stage,goal}){
  assert([1,2].includes(stage)&&goal?.length===2&&goal.every(Number.isFinite));
  let s=await call({op:'status'}),m=mission(s),way,segment=1,best=0,stalled=0,steps=0,queries=0;
  const body=originalHatch(s),run=m.run,done=m.progress.courier_done,start=Date.now(),directions=[],wait={polls:0,steps:0,wall_ms:0};
  let direction=0,stopping=false,foot=null;
  const physicalBefore={collisions:s.game.collisions,damage:s.game.car.damage};
  const physical=()=>({before:physicalBefore,after:{collisions:s.game.collisions,damage:s.game.car.damage},
    collision_delta:s.game.collisions-physicalBefore.collisions,damage_delta:s.game.car.damage-physicalBefore.damage});
  const motion={forward_control_steps:0,reverse_control_steps:0,direction_change_brake_steps:0,observed_forward_distance:0,observed_reverse_distance:0,decisions:[],
    distance_method:'RPC-endpoint center chords signed by mean actual body heading; substeps not reconstructed'};
  const complete=()=>{m=mission(s);return m.state==='idle'||m.step!==stage;};
  const guard=()=>{assert(Date.now()-start<180000&&steps<36000,'bounded Courier approach exhausted');
    assert.equal(originalHatch(s),body);assert(!s.game.paused);m=mission(s);
    assert(m.id==='courier'&&m.state==='on'&&m.run===run&&m.step===stage,'Courier ended before genuine arrival');};
  async function advance(input,count,controlledDirection=0){const before=s;s=await step(input,count);steps+=count;
    if(controlledDirection===1)motion.forward_control_steps+=count;else if(controlledDirection===-1)motion.reverse_control_steps+=count;
    const a=before.game.car,b=s.game.car,dx=b.x-a.x,dy=b.y-a.y,d=Math.hypot(dx,dy),h=a.h+Math.atan2(Math.sin(b.h-a.h),Math.cos(b.h-a.h))/2;
    // Ignore only stationary numerical jitter in evidence, never in controls.
    if(d>1e-8){if(dx*Math.cos(h)+dy*Math.sin(h)<0)motion.observed_reverse_distance+=d;else motion.observed_forward_distance+=d;}
    onStep(before,s,count);}
  try{
    while(!complete()){
      guard();
      // Single-step close boundaries preserve Source left/limit bonus evidence.
      const close=distance(s,goal)<30;
      if(distance(s,goal)<=11){await advance({handbrake:true},1);continue;}
      if(!way||s.navigation.revision!==way.revision){
        const began=Date.now();
        try{while(routeReadiness(s,mission(s).target)==='pending'&&!complete()){
          guard();assert(wait.polls<1200&&wait.steps<7200&&wait.wall_ms+Date.now()-began<60000,'bounded Courier metadata readiness wait exhausted');
          const count=close?1:6;wait.polls++;wait.steps+=count;
          await advance({handbrake:true},count);await sleep(10);s=await call({op:'status'});
        }}finally{wait.wall_ms+=Date.now()-began;}
        if(complete())break;
        assert(queries<256,'bounded Courier authoritative directions exhausted');
        const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});queries++;
        // Keep the actual reply's bounded hash/endpoint summary even when a
        // subsequent Source endpoint/readiness check refuses to drive it.
        const stored=recordRoute(s.drive_route);assert(stored.bytes<=2*1024*1024&&stored.sha256);
        directions.push({...routeSummary(s.drive_route),...stored});
        assert.equal(s.progress.clock,clock,'read-only directions advanced Source clock');
        const readiness=routeReadiness(s,mission(s).target);
        if(readiness==='pending'){way=undefined;continue;}
        if(s.drive_route?.state==='missing'&&readiness==='legacy'){await advance({handbrake:true},6);await sleep(10);continue;}
        // A pedestrian-access endpoint is a transfer, never Source completion.
        // 200m is find_way's actual goal-candidate window, not a goTo radius.
        way=usableWay(s,goal,walkingArrival?200:10);segment=1;
        const chosen=routeDirection(s,way.points),c=s.game.car,along=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);
        stopping=(direction!==0&&chosen!==direction&&Math.hypot(c.vx,c.vy)>.1)||chosen*along<-.1;
        direction=chosen;motion.decisions.push({query:queries,revision:way.revision,point:[c.x,c.y],body_heading:c.h,first_tangent:Math.atan2(way.points[1][1]-way.points[0][1],way.points[1][0]-way.points[0][0]),direction:chosen===-1?'reverse':'forward',stop_before_change:stopping});
        best=station(s,way,segment);stalled=0;
        if(motion.decisions.length===1)mark(`courier-${stage}-actual-route`,s);
      }
      if(segment===way.points.length){
        await advance({handbrake:true},1);if(complete())break;
        if(Math.hypot(s.game.car.vx,s.game.car.vy)>.1)continue;
        assert(walkingArrival,'actual road ended outside Source arrival; genuine walking route required');
        const road_end={source_endpoint:way.points.at(-1),actual_stop:[s.game.car.x,s.game.car.y],gap:way.gap,revision:way.revision};
        assert(Math.hypot(s.game.car.x-road_end.source_endpoint[0],s.game.car.y-road_end.source_endpoint[1])<2,'car did not reach actual road endpoint');
        mark(`courier-${stage}-actual-road-end`,s);
        foot=await walkingArrival({stage,goal,run,body,road_end,onStep:(before,after,count)=>{s=after;onStep(before,after,count);}});s=await call({op:'status'});break;
      }
      assert(segment<way.points.length,`actual road endpoint remains outside Courier 12m range (${distance(s,goal)}m); no off-road shortcut`);
      if(stopping){await advance({handbrake:true},1);motion.direction_change_brake_steps++;stopping=Math.hypot(s.game.car.vx,s.game.car.vy)>.1;continue;}
      const precision=close||way.length-station(s,way,segment)<30;
      const input=routeControl(s,segment,way.points,direction,precision);
      if(input.reached){segment++;continue;}
      const count=cruiseStepCount(s,way.points[segment],input.input,precision?1:6);
      await advance(input.input,count,direction);
      const at=station(s,way,segment);if(at>best+.1){best=at;stalled=0;}else stalled+=count;
      assert(stalled<600,'ordinary Courier Physical approach is obstructed');
    }
    m=mission(s);assert(stage===1?m.state==='on'&&m.run===run&&m.step===2:m.state==='idle'&&m.progress.courier_done===done+1,`actual Courier ended without the requested Source transition: ${JSON.stringify(m)}`);
    mark(`courier-${stage}-source-transition`,s);
  }finally{mark(`courier-${stage}-route-summary`,{...s,courier_route:{stage,goal,steps,queries,wait,directions,motion,physical:physical(),foot}});}
  return {stage,goal,steps,queries,wait,directions,motion,physical:physical(),foot,point:[s.game.car.x,s.game.car.y],clock:s.progress.clock};
}
export async function selfTest(){
  const s={game:{car:{class:'hatch'},driving:true,boarding:{play:null}},player_vehicle:{id:null,controlled:false,key:2**32+2},pause_menu:{scene_epoch:1}};
  assert.equal(originalHatch(s),2**32+2);
  for(const p of [{...s.player_vehicle,id:{slot:0,generation:1}},{...s.player_vehicle,key:2}])assert.throws(()=>originalHatch({...s,player_vehicle:p}));
  assert.throws(()=>originalHatch({...s,game:{...s.game,driving:false}}));
  const north={game:{car:{x:1,y:0,h:Math.PI/2,vx:0,vy:0,axles:{front:1.15,rear:-1.27},physical_spec:{radius:5.28}}}},south=[[0,0],[0,-30],[20,-30]];
  assert.equal(routeDirection(north,south),-1);
  const backing=routeControl(north,1,south,-1,false);assert(backing.input.throttle<0&&backing.input.steer>0,'opposed road needs actual reverse, steering toward its center');
  const slow=routeControl({game:{car:{...north.game.car,vy:-5}}},1,south,-1,true);assert(slow.input.throttle>0,'reverse slowing needs ordinary opposite pedal');
  const aligned={game:{car:{...north.game.car,h:-Math.PI/2}}};assert.equal(routeDirection(aligned,south),1);
  assert.deepEqual(routeControl(aligned,1,south,1,false),pursuit(aligned,1,[1,0],south,{wheelbase:2.42,radius:5.28,cruise:9,turnSpeed:3,arrival:2,earlyCornerBrake:true}),'existing forward pursuit changed');
  assert.equal(station({game:{car:{x:4,y:3}}},{points:[[0,0],[10,0]],stations:[0,10]},1),4);
  const near={...s,game:{...s.game,paused:false,car:{...s.game.car,x:0,y:0}},m:{id:'courier',run:1,state:'on',step:1,progress:{courier_done:0}},progress:{clock:0}};
  const counts=[];let current=near;
  const context={call:async()=>current,mission:x=>x.m,mark:()=>{},recordRoute:()=>assert.fail('close Source arrival should not request directions'),step:async(input,count)=>{counts.push({input,count});current={...current,m:{...current.m,step:2}};return current;}};
  const arrival=await driveCourierLeg(context,{stage:1,goal:[10,0]});assert.equal(arrival.steps,1);assert.deepEqual(counts,[{input:{handbrake:true},count:1}]);
  current={...near,route_navigation:{requested:true,ready:false,preparing:false,error:null,from:[0,0],goal:[100,0]},m:{...near.m,target:[100,0]}};
  await assert.rejects(driveCourierLeg(context,{stage:1,goal:[100,0]}),/blocked without pending work/);
  const rejected={state:'ready',revision:2,from:[0,0,0],goal:[100,0],reached:true,gap:40,length:60,points:[[0,0],[60,0]],stations:[0,60],levels:[0,0],edges:[{id:'source',speed:9}]};
  const kept=[];let calls=0;
  current={...near,navigation:{revision:2},game:{...near.game,car:{...near.game.car,h:0},car_support:{level:0}},m:{...near.m,target:[100,0]}};
  await assert.rejects(driveCourierLeg({...context,call:async command=>{calls++;return command.op==='drive_route'?{...current,drive_route:rejected}:current;},recordRoute:reply=>{kept.push(reply);return{bytes:500,sha256:'actual-test-hash'};}},{stage:1,goal:[100,0]}),/actual drivable endpoint/);
  assert.equal(calls,2);assert.equal(kept[0],rejected,'rejected actual endpoint reply was lost');
  assert.equal(routeSummary(rejected).gap,40);assert.deepEqual(routeSummary(rejected).last_point,[60,0]);
}
