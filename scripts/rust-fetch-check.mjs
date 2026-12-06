// Source existing-car Fetch through actual DriveWay/WalkRoute and ordinary E.
// No spawn/placement, rule changes, clock edits, population retries or movers.
import assert from 'node:assert/strict';
import {originalHatch,routeControl,routeDirection,routeSummary} from './rust-courier-route.mjs';
import {routeProgress} from './rust-tour-check.mjs';
import {routeReadiness,usableWay} from './rust-taxi-route-check.mjs';
import {cruiseStepCount} from './rust-driving-controls.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {leaveParkedConnector,qualifyMarkExcursion,selfTest as parkedTest} from './rust-fetch-parked-walk.mjs';
const finite=x=>typeof x==='number'&&Number.isFinite(x);
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const gap=(s,p)=>Math.hypot(s.game.car.x-p[0],s.game.car.y-p[1]);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const fields=['done','courier_done','tour_done','fetch_done','failed','earned'];
export function mission(s,{ready=true}={}){
  const o=s.taxi_mission,m=o?.runtime;assert(o?.requested&&o.available&&o.unavailable===null&&m);
  if(ready)assert(o.ready,'actual shared mission consumers unavailable');
  assert.equal(m.epoch,s.pause_menu.scene_epoch);assert(Number.isSafeInteger(m.sequence)&&m.sequence>=0);
  assert.equal(m.fault,null);assert.equal(m.last_error,null);assert.equal(m.awaiting_receipt,false);
  for(const n of fields)assert(finite(m.progress[n]),`actual ${n} absent`);
  if(m.state!=='idle')assert(['courier','tour','fetch'].includes(m.id),'Source selected a different job');
  return m;
}
function projection(s){const m=mission(s,{ready:false}),p=s.taxi_mission.progress;assert.equal(p.sequence,m.sequence);
  for(const n of [...fields,'taxis','couriers','pubs'])assert(finite(p[n]),`actual projection ${n} absent`);return p;}
export function assertPersisted(s,e){const m=mission(s,{ready:false}),p=projection(s);
  assert.equal(m.state,'idle');assert.equal(m.id,null);assert.equal(m.plan,null);assert.equal(m.cargo,null);
  assert.equal(m.dialog.active,false);assert.equal(m.passenger.reserved,false);assert.equal(m.fetch.mark,null);
  for(const n of fields)assert.equal(m.progress[n],e[n],`runtime ${n} lost/replayed`);
  for(const n of [...fields,'taxis','couriers','pubs'])assert.equal(p[n],e[n],`projection ${n} lost/replayed`);
  assert.equal(s.progress.money,e.money);
}
export function assertSaved(s,e){assert.equal(s.money,e.money);
  for(const [key,n] of [['taxi','done'],['courier','courier_done'],['tour','tour_done'],['fetch','fetch_done']])assert.equal(s.jobs.done[key]??0,e[n]);
  assert.equal(s.jobs.failed,e.failed);assert.equal(s.jobs.earned,e.earned);
  for(const n of ['taxis','couriers','pubs'])assert.equal(s.rep[n]??0,e[n]);
}
export function sourcePlan(p,me){assert.equal(p.recipe,'fetch');const tens=n=>Math.round(n/10)*10,d=Math.hypot(p.from.x-p.to.x,p.from.y-p.to.y);
  const near=Math.hypot(me[0]-p.from.x,me[1]-p.from.y);
  assert(near>=150&&near<=600&&d>=500&&d<=1600&&p.from.name!==p.to.name,'actual Source Picker range/name changed');
  assert.equal(p.pay,tens(350+d*1.3/1000*160));assert.equal(p.bonus,tens(.4*p.pay));
  assert.equal(p.pickup_limit,Math.round(120+near*1.3/3.5));assert.equal(p.dropoff_limit,Math.round(60+d*1.3/6));
}
export function payout(s,before,plan,ratios,damage){assert.equal(ratios.length,2);assert(ratios.every(x=>finite(x)&&x>=0&&x<=1));assert(finite(damage));
  const base=Math.round(plan.pay*Math.max(.3,Math.min(1,1-damage/120))/10)*10;
  const paid=Math.round(base+plan.bonus*(ratios[0]+ratios[1])/2),expected={...before.progress,
    fetch_done:before.progress.fetch_done+1,earned:before.progress.earned+paid,
    taxis:before.projection.taxis,couriers:before.projection.couriers,pubs:Math.max(-100,Math.min(100,Math.round(before.projection.pubs+4))),money:before.money+paid};
  assertPersisted(s,expected);assert(s.taxi_mission.progress.dirty);return{paid,base,damage,ratios,expected};
}
// Reuse the qualified Source-polyline local cursor, including tiny junction
// cusps, with original-Hatch identity and single-step timed boundaries.
async function drive({call,step,mark,recordRoute,onStep},{run,stage,goal,stopDistance,endpointGap,witness=originalHatch}){
  let s=await call({op:'status'}),way,segment=1,cursor,best=0,stalled=0,steps=0,queries=0,direction=0,stopping=false;
  const body=witness(s),until=Date.now()+180000,rows=[],wait={polls:0,steps:0,wall_ms:0};
  const complete=()=>{const m=mission(s);return m.state!=='on'||m.run!==run||m.step!==stage;};
  const guard=()=>{assert(Date.now()<until&&steps<36000,'bounded Fetch road approach exhausted');assert.equal(witness(s),body);
    assert(!s.game.paused&&!complete(),'actual Fetch ended before its ordinary road arrival');};
  async function advance(input,count){const before=s;s=await step(input,count);steps+=count;onStep(before,s,count);}
  await call({op:'view',view:'third'});
  try{
    while(!complete()){
      guard();const d=gap(s,goal),precision=d<200;
      if(d<=stopDistance){for(let n=0;n<360&&speed(s)>.1&&!complete();n++)await advance({handbrake:true},1);break;}
      if(!way||s.navigation.revision!==way.revision){
        const began=Date.now();try{while(routeReadiness(s,goal)==='pending'&&!complete()){
          guard();assert(wait.polls<1200&&wait.steps<7200&&wait.wall_ms+Date.now()-began<60000,'Fetch actual metadata wait exhausted');
          const count=precision?1:6;wait.polls++;wait.steps+=count;await advance({handbrake:true},count);await sleep(10);s=await call({op:'status'});
        }}finally{wait.wall_ms+=Date.now()-began;}
        if(complete())break;assert(queries<256,'Fetch actual route query bound');
        const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});queries++;
        const stored=recordRoute(s.drive_route);rows.push({...routeSummary(s.drive_route),...stored});assert.equal(s.progress.clock,clock);
        if(routeReadiness(s,goal)==='pending'){way=undefined;continue;}
        way=usableWay(s,goal,endpointGap);segment=1;
        const chosen=routeDirection(s,way.points),c=s.game.car,along=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);
        stopping=(direction!==0&&chosen!==direction&&speed(s)>.1)||chosen*along<-.1;direction=chosen;
        cursor=routeProgress(s,way,segment);segment=cursor.segment;best=cursor.station;stalled=0;
      }
      assert(segment<way.points.length,`actual Fetch road endpoint outside Source range (${gap(s,goal)}m)`);
      if(stopping){await advance({handbrake:true},1);stopping=speed(s)>.1;continue;}
      cursor=routeProgress(s,way,segment);segment=cursor.segment;
      const control=routeControl(s,segment,way.points,direction,d<30);
      if(control.reached){segment++;continue;}
      const count=cruiseStepCount(s,way.points[segment],control.input,precision?1:6);await advance(control.input,count);
      cursor=routeProgress(s,way,segment);segment=cursor.segment;
      if(cursor.station>best+.1){best=cursor.station;stalled=0;}else stalled+=count;
      assert(stalled<600,`ordinary Fetch Physical approach obstructed: ${JSON.stringify({segment,best,cursor,point:[s.game.car.x,s.game.car.y],speed:speed(s)})}`);
    }
    if(stage===1){assert(!complete());assert(gap(s,goal)<45&&speed(s)<.2,'actual Hatch did not stop inside Source parked-car search');}
    else assert(complete(),'ordinary car stopped outside genuine Fetch delivery');
    return{stage,goal,steps,queries,wait,rows,point:[s.game.car.x,s.game.car.y]};
  }finally{mark(`fetch-road-${stage}`,{...s,courier_route:{stage,segment,best,stalled,cursor,steps,queries,last_way:way?{...routeSummary(way),points:way.points,stations:way.stations}:null}});}
}
const sameKey=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
function ownedMissionCar(s,key,{occupied=true}={}){
  const id=key?.City,p=s.player_vehicle;assert(id&&p?.controlled&&sameKey(p.id,id),'actual selected parked lease not controlled');
  assert.equal(p.kind,s.game.car.class);if(occupied)assert(s.game.driving&&!s.game.boarding.play&&p.phase==='Seated','selected car is not fully seated');
  const rigid=s.physics?.r2?.owned_four_wheel;assert(rigid&&sameKey(rigid.id,id)&&rigid.body_handle,'selected car lacks actual sole R2 body');
  return JSON.stringify(key);
}
export async function observeFetch({call,step,shot,mark,recordRoute,recordWalkRoute,nearestFrontDoor,originalCarGap,parkedUnion=false}){
  let s=await call({op:'status'}),m=mission(s);const body=originalHatch(s);assert.equal(m.state,'idle');assert.equal(m.progress.fetch_done,0);
  const before={money:s.progress.money,progress:structuredClone(m.progress),projection:structuredClone(projection(s))};
  const command=async action=>{const r=await call({op:'mission',action});assert.equal(r.mission_consumed,true,`ordinary ${action} refused`);return r;};
  s=await command('job');assert.equal(mission(s).id,'courier');s=await command('another');assert.equal(mission(s).id,'tour');
  const me=[s.game.car.x,s.game.car.y];s=await command('another');m=mission(s);assert.equal(m.id,'fetch');assert.equal(m.state,'offer');
  const plan=structuredClone(m.plan);sourcePlan(plan,me);mark('fetch-source-pinned-offer',s);await shot('fetch-offer','third');
  s=await command('job');m=mission(s);assert(m.state==='on'&&m.step===0&&m.steps===3&&m.dialog.active);const run=m.run;
  for(let n=1;n<=2;n++){const clock=s.progress.clock;s=await shot(`fetch-brief-${n}`,'third');assert(s.progress.clock>clock&&!s.game.paused&&mission(s).dialog.active);s=await command('next');}

  let selectedKey=null;
  const targetBody=v=>{const b=v.taxi_mission.marked_car;assert(b&&sameKey(b.key,selectedKey),"actual marked Source car lookup unavailable");return b;};
  const witness=(v,options={})=>parkedUnion&&v.player_vehicle?.controlled?ownedMissionCar(v,selectedKey,options):originalHatch(v,options);
  const ratios=[],boundaries={},holds={steps:0,elapsed:0,first:null,last:null};
  const guard=v=>{if(!parkedUnion||!v.player_vehicle.controlled)assert.equal(originalHatch(v,{occupied:false}),body);else witness(v,{occupied:false});const q=mission(v);assert(q.id==='fetch'&&q.state==='on'&&q.run===run&&q.step===1,'Source Fetch ended during ordinary walk/entry');
    if(q.fetch.mark!==null){if(parkedUnion){assert(selectedKey&&sameKey(q.fetch.mark,selectedKey));targetBody(v);}else assert.equal(q.fetch.mark,'Foreground','Source marked another genuine car; do not filter/retarget');}};
  const onStep=(a,b,count)=>{const x=mission(a),y=mission(b);if(!parkedUnion||!b.player_vehicle.controlled)assert.equal(originalHatch(b,{occupied:false}),body);else witness(b,{occupied:false});
    if(x.state==='on'&&x.run===run&&x.fetch.hold==='spawn_posts_unavailable'&&y.state==='on'&&y.step===x.step){
      assert(x.step===1&&finite(x.left)&&finite(y.left));const elapsed=b.progress.clock-a.progress.clock;
      assert(elapsed>0&&Math.abs(elapsed-count/60)<1e-6&&Math.abs(x.left-y.left-elapsed)<1e-6,'unsupported spawn froze/extended Source time');
      holds.steps+=count;holds.elapsed+=elapsed;holds.first??={clock:a.progress.clock,left:x.left};holds.last={clock:b.progress.clock,left:y.left};
    }
    if(y.fetch.mark!==null){if(parkedUnion){selectedKey??=structuredClone(y.fetch.mark);assert(sameKey(y.fetch.mark,selectedKey));}else assert.equal(y.fetch.mark,'Foreground','closer actual car was selected; no native admission filtering');}
    if(!x.fetch.mark&&y.fetch.mark){assert.equal(count,1);assert(x.step===1||parkedUnion&&x.step===0);assert.equal(y.step,1);assert.equal(y.cargo,null);
      const c=parkedUnion?targetBody(b).car:b.game.car,me=b.game.driving?[b.game.car.x,b.game.car.y]:[b.game.walker.x,b.game.walker.y];
      if(parkedUnion){assert(y.fetch.selected_parked&&y.fetch.selected_order>0&&targetBody(b).logical_parked,'this route must select a genuine logical Registry owner');}else assert(!b.game.driving);
      assert(Math.hypot(me[0]-c.x,me[1]-c.y)>25);assert(Math.hypot(c.x-plan.from.x,c.y-plan.from.y)<45);
      boundaries.mark={clock:b.progress.clock,key:y.fetch.mark,point:[c.x,c.y],walker:[b.game.walker.x,b.game.walker.y],logical_parked:parkedUnion,order:y.fetch.selected_order};}
    if(!x.cargo&&y.cargo){assert.equal(count,1);assert(sameKey(y.cargo,parkedUnion?selectedKey:'Foreground'));assert.equal(x.step,1);assert.equal(y.step,2);assert(b.game.driving);
      ratios.push(Math.max(0,x.left-1/60)/plan.pickup_limit);boundaries.pickup={clock:b.progress.clock,key:y.cargo,point:[b.game.car.x,b.game.car.y]};}
    if(y.progress.fetch_done===before.progress.fetch_done+1&&x.progress.fetch_done===before.progress.fetch_done){assert.equal(count,1);assert.equal(x.step,2);assert(sameKey(x.cargo,parkedUnion?selectedKey:'Foreground'));
      assert(gap(b,[plan.to.x,plan.to.y])<=15&&speed(b)<=1.2&&b.game.driving);ratios.push(Math.max(0,x.left-1/60)/plan.dropoff_limit);
      boundaries.delivery={clock:b.progress.clock,key:x.cargo,damage:b.game.car.damage,point:[b.game.car.x,b.game.car.y]};}
  };
  const advance=async(input,count=1)=>{const a=await call({op:'status'}),b=await step(input,count);onStep(a,b,count);return b;};
  s=await advance({},1);assert.equal(mission(s).step,1);
  const context={call,step:advance,shot,mark,recordRoute,recordWalkRoute};
  // drive() itself reports each step, so use the raw step there exactly once.
  const approach=await drive({...context,step,onStep},{run,stage:1,goal:[plan.from.x,plan.from.y],stopDistance:35,endpointGap:30});
  s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await advance({},1);
  assert(!s.game.driving&&!s.game.boarding.play,'actual timed exit blocked');guard(s);
  const parked={point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,body,damage:s.game.car.damage};if(!parkedUnion)assert(parked.damage<30,'actual Hatch no longer Source-eligible');
  const detour=await leaveParkedConnector(context,{goal:[plan.from.x,plan.from.y],guard});
  const outgoing=parkedUnion&&mission(await call({op:'status'})).fetch.mark!==null?{performed:false,reason:'actual Source mark already published'}:await walkSourceRoute(context,{goal:[plan.from.x,plan.from.y],label:'fetch-mark-existing-hatch',endpointGap:4,guard,
    qualifyWay:parkedUnion?undefined:qualifyMarkExcursion,arrived:v=>mission(v).fetch.mark!==null});
  assert(boundaries.mark,'actual Source mark publication absent');
  s=await call({op:'status'});const selectedCar=parkedUnion?targetBody(s).car:null,door=nearestFrontDoor(s,selectedCar);
  const returning=await walkSourceRoute(context,{goal:door,label:'fetch-return-marked-hatch',endpointGap:.4,guard,arrived:v=>originalCarGap(v,parkedUnion?targetBody(v).car:null)<=1.8});
  await call({op:'view',view:'eye'});s=await advance({},1);guard(s);
  const matrix=s.hatch_pose?.model,eye=s.camera.eye,w=s.game.walker;if(!parkedUnion)assert(matrix?.length===4&&matrix.flat().every(finite));
  // Actual retained rigid model, model-space body center height .7m. No mix of
  // absolute world Y and relative pedestrian Eye height.
  const marked=parkedUnion?targetBody(s):null;
  const target=parkedUnion?[marked.car.x,marked.support.height+marked.car.interaction_geometry.height*.5,-marked.car.y]:[matrix[3][0]+matrix[1][0]*.7,matrix[3][1]+matrix[1][1]*.7,matrix[3][2]+matrix[1][2]*.7];
  const pitch=Math.atan2(target[1]-eye[1],Math.hypot(target[0]-eye[0],target[2]-eye[2]));assert(pitch>=-.8&&pitch<=.2);
  s=await shot('fetch-real-marked-hatch-pedestrian-eye','eye',{yaw:wrap(Math.atan2(-target[2]-w.y,target[0]-w.x)-w.h),pitch});guard(s);
  await shot('fetch-real-marked-hatch-top','overhead');s=await call({op:'interact'});
  for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await advance({},1);
  witness(s);assert(boundaries.pickup);assert(sameKey(mission(s).cargo,parkedUnion?selectedKey:'Foreground'));
  const delivery=await drive({...context,step,onStep},{run,stage:2,goal:[plan.to.x,plan.to.y],stopDistance:12,endpointGap:10,witness});
  s=await call({op:'status'});assert(boundaries.delivery);assert.equal(witness(s),parkedUnion?JSON.stringify(selectedKey):body);
  const reward=payout(s,before,plan,ratios,boundaries.delivery.damage);mark('fetch-real-damage-adjusted-payout',s);
  await shot('fetch-delivered-same-hatch-third','third');await shot('fetch-delivered-same-hatch-top','overhead');
  return{completed:true,run,plan,before,body,selected_key:selectedKey,logical_parked:parkedUnion,selected_source_order:boundaries.mark?.order,approach,parked,detour,outgoing,returning,delivery,boundaries,spawn_holds:holds,
    spawning_qualified:false,source_existing_car_only:true,body_retained_after_delivery:true,...reward};
}
export async function selfTest(){parkedTest();const p={recipe:'fetch',from:{name:'A',x:300,y:0},to:{name:'B',x:1300,y:0},pay:560,bonus:220,pickup_limit:231,dropoff_limit:277};sourcePlan(p,[0,0]);
  const progress={done:0,courier_done:0,tour_done:0,fetch_done:1,failed:0,earned:390},m={state:'idle',id:null,plan:null,cargo:null,epoch:1,sequence:2,fault:null,last_error:null,awaiting_receipt:false,dialog:{active:false},passenger:{reserved:false},fetch:{mark:null},progress};
  const s={pause_menu:{scene_epoch:1},progress:{money:10390},taxi_mission:{requested:true,available:true,ready:true,unavailable:null,runtime:m,progress:{...progress,sequence:2,dirty:true,taxis:7,couriers:-3,pubs:6}}};
  const proof=payout(s,{money:10000,progress:{...progress,fetch_done:0,earned:0},projection:{taxis:7,couriers:-3,pubs:2}},p,[.5,.5],60);assert.equal(proof.base,280);assert.equal(proof.paid,390);
  assertSaved({money:10390,jobs:{done:{fetch:1},failed:0,earned:390},rep:{taxis:7,couriers:-3,pubs:6}},proof.expected);
  assert.throws(()=>assertPersisted({...s,game:{},progress:{money:10500}},proof.expected));assert.throws(()=>sourcePlan({...p,pay:570},[0,0]));
}
