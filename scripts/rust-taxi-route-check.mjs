// Bounded external test-driver feedback, not runtime autopilot or actor movement.
import assert from 'node:assert/strict';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
const key=id=>`${id?.slot}:${id?.generation}`;
const gap=(s,point)=>Math.hypot(s.game.car.x-point[0],s.game.car.y-point[1]);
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
export async function driveApproach({call,step,mark,mission,recordRoute,onStep=()=>{}},options={}){
  let s=await call({op:'status'}),m=mission(s);
  const {goal=[m.plan.from.x,m.plan.from.y],stage=1,stopDistance=100,maxEndpointGap=90,arrivalRange=110,cruise=6,turnSpeed=2,earlyCornerBrake=false,arrival=2,batchLimit=6,maxSteps=12000,label='pickup',completed=()=>false}=options;
  assert(goal.length===2&&goal.every(Number.isFinite)&&[1,2].includes(stage));
  assert(maxEndpointGap>=0&&maxEndpointGap<stopDistance&&stopDistance<arrivalRange&&arrivalRange<=110);
  assert(cruise>0&&cruise<=9&&turnSpeed>0&&turnSpeed<=3&&arrival>0&&arrival<=2&&Number.isInteger(batchLimit)&&batchLimit>=1&&batchLimit<=6);
  assert(Number.isInteger(maxSteps)&&maxSteps>0&&maxSteps<=36000);
  const id=key(s.player_vehicle.id),run=m.run;
  const before={point:[s.game.car.x,s.game.car.y],clock:s.progress.clock};
  const directions=[];let way,segment=1,steps=0,queries=0,sinceProgress=0,best=-Infinity,pendingRecorded=false;
  const until=Date.now()+120000;
  async function advance(input,count){const before=s;s=await step(input,count);steps+=count;onStep(before,s,count);}
  while(gap(s,goal)>stopDistance&&!completed(s)){
    assert(Date.now()<until&&steps<maxSteps&&queries<256,`bounded ordinary ${label} approach exhausted at ${s.game.car.x},${s.game.car.y}`);
    assert(s.game.driving&&!s.game.boarding.play&&key(s.player_vehicle.id)===id,'approach lost actual occupied Taxi lease');
    m=mission(s);assert(m.state==='on'&&m.run===run&&m.step===stage,`actual ${label} ended before arrival`);
    if(!way||s.navigation.revision!==way.revision){
      const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});queries++;
      assert.equal(s.progress.clock,clock,'read-only directions advanced the game clock');
      if(s.drive_route?.state==='missing'){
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
  return {before,after:{point:[s.game.car.x,s.game.car.y],clock:s.progress.clock},queries,steps,directions,arrival_range:arrivalRange,actual_distance:gap(s,goal),runtime_movement_injected:false};
}
export async function approachPickup(context){return {...await driveApproach(context),source_spawn_range:110};}
export function selfTest(){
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
}
