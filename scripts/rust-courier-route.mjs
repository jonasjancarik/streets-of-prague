// External ordinary-control observer. No route/movement/clock owner is created.
import assert from 'node:assert/strict';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {routeReadiness,usableWay} from './rust-taxi-route-check.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const distance=(s,p)=>Math.hypot(s.game.car.x-p[0],s.game.car.y-p[1]);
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
export async function driveCourierLeg({call,step,mission,mark,recordRoute,onStep=()=>{}},{stage,goal}){
  assert([1,2].includes(stage)&&goal?.length===2&&goal.every(Number.isFinite));
  let s=await call({op:'status'}),m=mission(s),way,segment=1,best=0,stalled=0,steps=0,queries=0;
  const body=originalHatch(s),run=m.run,done=m.progress.courier_done,start=Date.now(),directions=[],wait={polls:0,steps:0,wall_ms:0};
  const complete=()=>{m=mission(s);return m.state==='idle'||m.step!==stage;};
  const guard=()=>{assert(Date.now()-start<180000&&steps<36000,'bounded Courier approach exhausted');
    assert.equal(originalHatch(s),body);assert(!s.game.paused);m=mission(s);
    assert(m.id==='courier'&&m.state==='on'&&m.run===run&&m.step===stage,'Courier ended before genuine arrival');};
  async function advance(input,count){const before=s;s=await step(input,count);steps+=count;onStep(before,s,count);}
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
        assert.equal(s.progress.clock,clock,'read-only directions advanced Source clock');
        const readiness=routeReadiness(s,mission(s).target);
        if(readiness==='pending'){way=undefined;continue;}
        if(s.drive_route?.state==='missing'&&readiness==='legacy'){await advance({handbrake:true},6);await sleep(10);continue;}
        way=usableWay(s,goal,10);segment=1;
        const stored=recordRoute(way);assert(stored.bytes<=2*1024*1024&&stored.sha256);
        directions.push({revision:way.revision,from:way.from,goal:way.goal,gap:way.gap,length:way.length,edges:way.edges.length,points:way.points.length,...stored});
        best=station(s,way,segment);stalled=0;
        if(directions.length===1)mark(`courier-${stage}-actual-route`,s);
      }
      assert(segment<way.points.length,`actual road endpoint remains outside Courier 12m range (${distance(s,goal)}m); no off-road shortcut`);
      const c=s.game.car,wheelbase=c.axles?.front-c.axles?.rear,radius=c.physical_spec?.radius;
      assert(Number.isFinite(wheelbase)&&wheelbase>.1&&Number.isFinite(radius)&&radius>0);
      const input=pursuit(s,segment,[c.x,c.y],way.points,{wheelbase,radius,cruise:close?1:9,turnSpeed:close?1:3,arrival:close?1:2,earlyCornerBrake:true});
      if(input.reached){segment++;continue;}
      const count=cruiseStepCount(s,way.points[segment],input.input,close?1:6);
      await advance(input.input,count);
      const at=station(s,way,segment);if(at>best+.1){best=at;stalled=0;}else stalled+=count;
      assert(stalled<600,'ordinary Courier Physical approach is obstructed');
    }
    m=mission(s);assert(stage===1?m.state==='on'&&m.run===run&&m.step===2:m.state==='idle'&&m.progress.courier_done===done+1,`actual Courier ended without the requested Source transition: ${JSON.stringify(m)}`);
    mark(`courier-${stage}-source-transition`,s);
  }finally{mark(`courier-${stage}-route-summary`,{...s,courier_route:{stage,goal,steps,queries,wait,directions}});}
  return {stage,goal,steps,queries,wait,directions,point:[s.game.car.x,s.game.car.y],clock:s.progress.clock};
}
export async function selfTest(){
  const s={game:{car:{class:'hatch'},driving:true,boarding:{play:null}},player_vehicle:{id:null,controlled:false,key:2**32+2},pause_menu:{scene_epoch:1}};
  assert.equal(originalHatch(s),2**32+2);
  for(const p of [{...s.player_vehicle,id:{slot:0,generation:1}},{...s.player_vehicle,key:2}])assert.throws(()=>originalHatch({...s,player_vehicle:p}));
  assert.throws(()=>originalHatch({...s,game:{...s.game,driving:false}}));
  assert.equal(station({game:{car:{x:4,y:3}}},{points:[[0,0],[10,0]],stations:[0,10]},1),4);
  const near={...s,game:{...s.game,paused:false,car:{...s.game.car,x:0,y:0}},m:{id:'courier',run:1,state:'on',step:1,progress:{courier_done:0}},progress:{clock:0}};
  const counts=[];let current=near;
  const context={call:async()=>current,mission:x=>x.m,mark:()=>{},recordRoute:()=>assert.fail('close Source arrival should not request directions'),step:async(input,count)=>{counts.push({input,count});current={...current,m:{...current.m,step:2}};return current;}};
  const arrival=await driveCourierLeg(context,{stage:1,goal:[10,0]});assert.equal(arrival.steps,1);assert.deepEqual(counts,[{input:{handbrake:true},count:1}]);
  current={...near,route_navigation:{requested:true,ready:false,preparing:false,error:null,from:[0,0],goal:[100,0]},m:{...near.m,target:[100,0]}};
  await assert.rejects(driveCourierLeg(context,{stage:1,goal:[100,0]}),/blocked without pending work/);
}
