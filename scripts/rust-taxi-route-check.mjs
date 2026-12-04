// Bounded external test-driver feedback, not runtime autopilot or actor movement.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
const key=id=>`${id?.slot}:${id?.generation}`;
const gap=(s,point)=>Math.hypot(s.game.car.x-point[0],s.game.car.y-point[1]);
const eventTurn=ms=>new Promise(resolve=>setTimeout(resolve,ms));
export function routeReadiness(s,target){
  if(!Object.hasOwn(s,'route_navigation'))return 'legacy';
  const n=s.route_navigation;
  assert(n&&typeof n.requested==='boolean'&&typeof n.ready==='boolean'&&typeof n.preparing==='boolean','invalid explicit route metadata status');
  assert.equal(n.error,null,`route metadata blocked: ${JSON.stringify(n)}`);
  if(!n.requested)return 'pending';
  assert(n.from?.length===2&&n.from.every(Number.isFinite)&&n.goal?.length===2&&n.goal.every(Number.isFinite),'invalid actual route metadata endpoints');
  assert(target?.length===2&&target.every(Number.isFinite),'actual mission route target absent');
  // The actual waiter can move between redraws. A different fare leg must not
  // borrow the previous goal's ready receipts. Root's corridor padding is500m.
  if(Math.hypot(n.goal[0]-target[0],n.goal[1]-target[1])>50)return 'pending';
  if(n.ready)return 'ready';
  assert(n.preparing,`route metadata blocked without pending work: ${JSON.stringify(n)}`);
  return 'pending';
}
async function awaitNavigation(c,counts){
  const started=Date.now();
  try{
    while(!c.completed()){
      c.guard();
      const state=routeReadiness(c.current(),c.target());
      if(state!=='pending')return state;
      assert(counts.polls<1200&&counts.steps+c.count<=7200&&counts.wall_ms+Date.now()-started<60000,'bounded route metadata readiness wait exhausted');
      if(!counts.first){counts.first=c.current().route_navigation;c.pending();}
      counts.polls++;counts.steps+=c.count;
      await c.advance({handbrake:true},c.count);
      await c.yieldTurn(10); // Let actual IO/user events run; this is not game time.
      await c.refresh();
      counts.last=c.current().route_navigation;
    }
    return 'completed';
  }finally{counts.wall_ms+=Date.now()-started;}
}
export function usableWay(s,goal,maxEndpointGap=90){
  const way=s.drive_route;
  assert.equal(way?.state,'ready',`actual directions unavailable: ${JSON.stringify(way)}`);
  assert.equal(way.reached,true,'source directions are explicitly partial');
  assert(Number.isSafeInteger(way.revision)&&way.revision===s.navigation.revision,'stale actual directions');
  assert.deepEqual(way.goal,goal);assert.deepEqual(way.from,[s.game.car.x,s.game.car.y,s.game.car.h]);
  assert(Number.isFinite(way.gap)&&way.gap<=maxEndpointGap,'actual drivable endpoint cannot reach the requested Source approach region');
  assert(way.points?.length>=2&&way.points.length<=8192&&way.points.every(p=>p.length===2&&p.every(Number.isFinite)));
  assert(way.stations?.length===way.points.length&&way.stations.every(Number.isFinite)&&way.stations[0]===0);
  assert(way.levels?.length===way.points.length&&way.levels.every(Number.isInteger));
  assert(way.edges?.length>=1&&way.edges.length<=1024&&way.edges.every(e=>typeof e.id==='string'&&Number.isFinite(e.speed)&&e.speed>0));
  assert.equal(way.levels[0],s.game.car_support.level??0,'source directions begin on another layer');
  for(let i=1;i<way.points.length;i++)assert(way.stations[i]>way.stations[i-1],'degenerate source directions segment');
  assert.equal(way.length,way.stations.at(-1));
  return way;
}
function profile(car){
  const wheelbase=car.axles?.front-car.axles?.rear,radius=car.physical_spec?.radius;
  assert(Number.isFinite(wheelbase)&&wheelbase>.1&&wheelbase<10&&Number.isFinite(radius)&&radius>0,'actual Physical steering profile unavailable');
  return {wheelbase,radius,cruise:6,turnSpeed:2,arrival:2};
}
function progress(s,way,segment){
  const a=way.points[segment-1],b=way.points[segment],c=s.game.car;
  const dx=b[0]-a[0],dy=b[1]-a[1],t=Math.max(0,Math.min(1,((c.x-a[0])*dx+(c.y-a[1])*dy)/(dx*dx+dy*dy)));
  return way.stations[segment-1]+t*(way.stations[segment]-way.stations[segment-1]);
}
export async function driveApproach({call,step,mark,mission,recordRoute=way=>{const raw=Buffer.from(JSON.stringify(way));assert(raw.length<=2*1024*1024,'actual directions evidence not bounded');return{bytes:raw.length,sha256:createHash('sha256').update(raw).digest('hex')};},onStep=()=>{}},options={}){
  let s=await call({op:'status'}),m=mission(s);
  const {goal=[m.plan.from.x,m.plan.from.y],stage=1,stopDistance=100,maxEndpointGap=90,arrivalRange=110,cruise=6,turnSpeed=2,earlyCornerBrake=false,arrival=2,batchLimit=6,maxSteps=12000,label='pickup',completed=()=>false}=options;
  assert(goal.length===2&&goal.every(Number.isFinite)&&[1,2].includes(stage));
  assert(maxEndpointGap>=0&&maxEndpointGap<stopDistance&&stopDistance<arrivalRange&&arrivalRange<=110);
  assert(cruise>0&&cruise<=9&&turnSpeed>0&&turnSpeed<=3&&arrival>0&&arrival<=2&&Number.isInteger(batchLimit)&&batchLimit>=1&&batchLimit<=6);
  assert(Number.isInteger(maxSteps)&&maxSteps>0&&maxSteps<=36000);
  const id=key(s.player_vehicle.id),run=m.run;
  const before={point:[s.game.car.x,s.game.car.y],clock:s.progress.clock};
  const directions=[];let way,segment=1,steps=0,queries=0,sinceProgress=0,best=-Infinity,pendingRecorded=false;
  const readiness={polls:0,steps:0,wall_ms:0,first:null,last:null};
  const until=Date.now()+120000;
  async function advance(input,count){const before=s;s=await step(input,count);steps+=count;onStep(before,s,count);}
  function guard(){
    assert(Date.now()<until&&steps<maxSteps,`bounded ordinary ${label} approach exhausted at ${s.game.car.x},${s.game.car.y}`);
    assert(s.game.driving&&!s.game.paused&&!s.game.boarding.play&&key(s.player_vehicle.id)===id,'approach lost actual active Taxi lease');
    m=mission(s);assert(m.state==='on'&&m.run===run&&m.step===stage,`actual ${label} ended before arrival`);
  }
  while(gap(s,goal)>stopDistance&&!completed(s)){
    guard();
    if(!way||s.navigation.revision!==way.revision){
      const gate=await awaitNavigation({current:()=>s,target:()=>mission(s).target,completed:()=>completed(s),guard,advance,count:stopDistance<20?1:6,
        refresh:async()=>{s=await call({op:'status'});},yieldTurn:eventTurn,pending:()=>mark(`taxi-${label}-route-metadata-pending`,s)},readiness);
      if(gate==='completed')break;
      assert(queries<256,'bounded authoritative directions query budget exhausted');
      const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});queries++;
      assert.equal(s.progress.clock,clock,'read-only directions advanced the game clock');
      const served=routeReadiness(s,mission(s).target);
      if(served==='pending'){way=undefined;continue;}
      if(s.drive_route?.state==='missing'){
        assert.equal(served,'legacy',`ready route metadata still lacks an authoritative receipt: ${JSON.stringify(s.drive_route)}`);
        if(!pendingRecorded){mark('taxi-actual-directions-receipt-pending',s);pendingRecorded=true;}
        // Available source time still advances while genuine data is preparing;
        // fixedStepper alone handles actual ground/preparing admission holds.
        await advance({handbrake:true},6);continue;
      }
      way=usableWay(s,goal,maxEndpointGap);segment=1;
      assert(directions.length<256,'bounded actual directions summaries exhausted');
      const saved=recordRoute(way,directions.length);assert(saved?.sha256&&saved.bytes<=2*1024*1024,'actual directions evidence not bounded');
      directions.push({revision:way.revision,from:way.from,goal:way.goal,reached:way.reached,gap:way.gap,length:way.length,points:way.points.length,edges:way.edges.length,...saved});
      best=progress(s,way,segment);sinceProgress=0;
      if(directions.length===1)mark(`taxi-${label}-actual-source-directions`,s);
    }
    assert(segment<way.points.length,`source route ended outside pickup approach: ${gap(s,goal)}m`);
    const close=stopDistance<20&&gap(s,goal)<30;
    const control=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{...profile(s.game.car),cruise:close?1:cruise,turnSpeed:close?1:turnSpeed,arrival,earlyCornerBrake});
    if(control.reached){segment++;continue;}
    const count=cruiseStepCount(s,way.points[segment],control.input,close?1:batchLimit);
    await advance(control.input,count);
    const station=progress(s,way,segment);
    if(station>best+.1){best=station;sinceProgress=0;}else sinceProgress+=count;
    assert(sinceProgress<600,'ordinary Physical route approach is obstructed');
  }
  const braking=stopDistance<20?1:6;
  for(let n=0;n<180&&(n<24||Math.hypot(s.game.car.vx,s.game.car.vy)>.1);n+=braking)await advance({handbrake:true},braking);
  assert((completed(s)||gap(s,goal)<arrivalRange)&&Math.hypot(s.game.car.vx,s.game.car.vy)<.2,`actual stopped car did not enter Source ${label} range`);
  mark(`taxi-driven-inside-source-${label}-range`,s);
  return {before,after:{point:[s.game.car.x,s.game.car.y],clock:s.progress.clock},queries,steps,metadata_wait:readiness,directions,arrival_range:arrivalRange,actual_distance:gap(s,goal),runtime_movement_injected:false};
}
export async function approachPickup(context){return {...await driveApproach(context),source_spawn_range:110};}
export async function selfTest(){
  const car={x:0,y:0,h:0,vx:3,vy:0,axles:{front:1.406,rear:-1.222},physical_spec:{radius:6.27}};
  const s={game:{driving:true,paused:false,boarding:{play:null},car,car_support:{level:null}},navigation:{revision:1},drive_route:{state:'ready',revision:1,from:[0,0,0],goal:[200,0],reached:true,gap:0,length:200,points:[[0,0],[200,0]],stations:[0,200],levels:[0,0],edges:[{id:'actual-format',speed:9}]}};
  assert.equal(usableWay(s,[200,0]),s.drive_route);
  for(const field of ['reached','revision','gap']){const bad=structuredClone(s);bad.drive_route[field]=field==='reached'?false:999;assert.throws(()=>usableWay(bad,[200,0]));}
  const missing=structuredClone(s);missing.drive_route={state:'missing',tile:[1,0]};assert.throws(()=>usableWay(missing,[200,0]));
  const control=pursuit(s,1,[0,0],s.drive_route.points,profile(car));assert(Number.isFinite(control.input.steer)&&control.input.throttle>0);
  assert.equal(profile(car).wheelbase,1.406-(-1.222));assert.equal(profile(car).radius,6.27);
  const moving=structuredClone(s);moving.game.car.x=20;assert.equal(progress(moving,s.drive_route,1),20);
  const offLayer=structuredClone(s);offLayer.drive_route.levels[0]=1;assert.throws(()=>usableWay(offLayer,[200,0]));
  const fast=structuredClone(s);fast.game.car.vx=9;
  const straight=pursuit(fast,1,[0,0],[[0,0],[100,0]],{...profile(car),cruise:9,turnSpeed:3,earlyCornerBrake:true});
  const bend=pursuit(fast,1,[0,0],[[0,0],[10,0],[10,100]],{...profile(car),cruise:9,turnSpeed:3,earlyCornerBrake:true});
  assert.equal(straight.input.throttle,0);assert(bend.input.throttle<0,'ordinary feedback must brake ahead of an actual corner');
  assert.equal(routeReadiness(s,[1000,0]),'legacy');
  const ready={requested:true,ready:true,preparing:false,error:null,from:[0,0],goal:[1000,0],planner:{},metadata:{}};
  assert.equal(routeReadiness({route_navigation:ready},[1049,0]),'ready');
  assert.equal(routeReadiness({route_navigation:ready},[2000,0]),'pending','old pickup readiness must not authorize delivery');
  for(const n of [null,{...ready,error:'real IO failure'},{...ready,ready:false}])assert.throws(()=>routeReadiness({route_navigation:n},[1000,0]));
  let state={route_navigation:{...ready,goal:[0,0]},progress:{clock:10}},poll=0;
  const counts={polls:0,steps:0,wall_ms:0,first:null,last:null},inputs=[],turns=[];
  const wait={current:()=>state,target:()=>[1000,0],completed:()=>false,guard:()=>{},count:6,pending:()=>{},
    advance:async(input,count)=>{inputs.push({input,count});state.progress.clock+=count/60;},yieldTurn:async ms=>{turns.push(ms);},
    refresh:async()=>{poll++;state={...state,route_navigation:poll===1?{...ready,requested:false,goal:null,from:null}:poll===2?{...ready,ready:false,preparing:true}:ready};}};
  assert.equal(await awaitNavigation(wait,counts),'ready');assert.equal(counts.polls,3);assert.equal(counts.steps,18);
  assert(Math.abs(state.progress.clock-10.3)<1e-12);assert.deepEqual(turns,[10,10,10]);
  assert(inputs.every(v=>v.count===6&&v.input.handbrake===true),'metadata waiting must use ordinary fixed steps');
  state.route_navigation={...ready,ready:false,preparing:true};poll=2;
  const close={polls:0,steps:0,wall_ms:0,first:null,last:null};
  assert.equal(await awaitNavigation({...wait,count:1},close),'ready');assert.equal(close.steps,1);assert.equal(inputs.at(-1).count,1);
  const exhausted={...counts,polls:1200};state.route_navigation={...ready,ready:false,preparing:true};
  await assert.rejects(awaitNavigation(wait,exhausted),/readiness wait exhausted/);
}
