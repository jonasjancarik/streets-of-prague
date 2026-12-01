// Ordinary controls only. The caller owns the child, lock, bounded evidence and
// fixed1/60 stepping. No actor, coordinate, clock, rental or motion injection.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {routeProgress} from './rust-tour-check.mjs';
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const clamp=x=>Math.max(-1,Math.min(1,x));
export function book(s){const o=s.shared_bikes,b=o?.runtime;
  assert(o?.requested&&o.source_ready&&o.source_error===null&&b,'actual shared-bike source/book unavailable');
  assert.equal(b.profile,'native_known_source_shared_bikes');assert.equal(b.fault,null);assert.equal(b.return_error,null);
  assert(b.bikes.length<=1024&&b.active.length<=1024&&b.done.length<=1024);
  const ids=b.bikes.map(p=>key(p.id));assert.equal(new Set(ids).size,ids.length,'stock duplicated a live lease');return b;
}
export function active(s,id){const a=book(s).active.filter(r=>key(r.key)===key(id));assert.equal(a.length,1,'pinned actual rental absent/duplicated');return a[0].rental;}
export function mounted(s,id){const p=s.player_vehicle;
  assert(s.game.driving&&!s.game.boarding.play&&p.controlled&&p.kind==='bike'&&key(p.id)===key(id),'lost actual pinned Bike control');
  assert.equal(p.rider.seed,null,'rented stock inherited an NPC visual seed');
  assert(p.parked?.car?.class==='hatch','actual original Hatch was not retained');
  assert(!book(s).bikes.some(p=>key(p.id)===key(id)),'controlled Bike also remains loose');active(s,id);
}
export function pick(s){const b=book(s),w=s.game.walker;
  const candidates=b.bikes.filter(p=>!p.held&&!p.rented&&p.station_id!==null&&Math.hypot(p.x-w.x,p.y-w.y)<250);
  assert(candidates.length,'no genuinely stocked available Bike in initial ready scope; do not spawn, reroll or replace');
  candidates.sort((a,b)=>Math.hypot(a.x-w.x,a.y-w.y)-Math.hypot(b.x-w.x,b.y-w.y));return structuredClone(candidates[0]);
}
export function stock(s,id){const rows=book(s).bikes.filter(p=>key(p.id)===key(id));assert.equal(rows.length,1,'pinned source stock retired or duplicated');assert(!rows[0].held,'pinned stock support unavailable');return rows[0];}
export function bikeEyeAim(s,p){
  assert(s.game.view==='eye'&&!s.game.driving,'switch to actual pedestrian Eye before deriving its lens');
  const w=s.game.walker,e=s.camera?.eye;assert(e?.length===3&&e.every(Number.isFinite)&&Number.isFinite(p.height));
  const dx=p.x-w.x,dy=p.y-w.y,d=Math.hypot(dx,dy),ahead=(e[0]-w.x)*Math.cos(w.h)+(-e[2]-w.y)*Math.sin(w.h);
  assert(Number.isFinite(ahead)&&Math.abs(ahead)<=1&&d-ahead>.15,'actual pedestrian lens/target needs ordinary review space');
  return{yaw:wrap(Math.atan2(dy,dx)-w.h),pitch:Math.max(-.95,Math.min(.3,Math.atan2(p.height+.7-e[1],d-ahead)))};
}
export function bikeEyeProjection(s,p){
  assert(s.game.view==='eye'&&!s.game.driving);const c=s.camera,e=c.eye,f=c.target.map((v,i)=>v-e[i]),L=Math.hypot(...f);assert(L>0);for(let i=0;i<3;i++)f[i]/=L;
  const r=[-f[2],0,f[0]],R=Math.hypot(...r);assert(R>0);for(let i=0;i<3;i++)r[i]/=R;
  const u=[r[1]*f[2]-r[2]*f[1],r[2]*f[0]-r[0]*f[2],r[0]*f[1]-r[1]*f[0]],v=[p.x-e[0],p.height+.7-e[1],-p.y-e[2]];
  const dot=(a,b)=>a.reduce((n,x,i)=>n+x*b[i],0),z=dot(v,f),vertical=Math.atan2(dot(v,u),z),horizontal=Math.atan2(dot(v,r),z),half=c.fov*Math.PI/360;
  assert(z>c.near&&Math.abs(vertical)<half,'actual Bike center is outside captured Eye vertical field');
  // The concrete observer uses960x640; keep its actual horizontal FOV explicit.
  assert(Math.abs(horizontal)<Math.atan(Math.tan(half)*1.5),'actual Bike center is outside captured Eye horizontal field');
  const eyeAbove=s.camera.eye[1]-s.ground-s.game.walker.z-s.game.walker.perch;
  assert(eyeAbove>1.1&&eyeAbove<2.2,'review did not retain actual pedestrian eye height');return{target:[p.x,p.height+.7,-p.y],vertical,horizontal,eye_above_support:eyeAbove};
}
export async function reviewBike({call,step,shot,mark},id,label,{returnForInteraction=true}={}){
  let s=await call({op:'view',view:'eye'});s=await step({},24);let p=stock(s,id);assert(!s.game.driving&&!s.game.boarding.play);
  const from=[s.game.walker.x,s.game.walker.y],dx=p.x-from[0],dy=p.y-from[1];
  await call({op:'orbit',yaw:wrap(Math.atan2(dy,dx)-s.game.walker.h),pitch:0});s=await step({},12);
  let back=0,forward=0,best=0,stalled=0;
  while(Math.hypot(p.x-s.game.walker.x,p.y-s.game.walker.y)<3){
    assert(back<360&&stalled<120,'ordinary Eye backstep obstructed');const before=Math.hypot(p.x-s.game.walker.x,p.y-s.game.walker.y);
    s=await step({throttle:-.4},1);back++;p=stock(s,id);const d=Math.hypot(p.x-s.game.walker.x,p.y-s.game.walker.y);
    if(d>best+.02){best=d;stalled=0;}else stalled++;assert(d>=before-.1,'ordinary backstep moved toward Bike');
  }
  s=await step({},12);p=stock(s,id);const aim=bikeEyeAim(s,p);s=await shot(label,'eye',aim);p=stock(s,id);const projection=bikeEyeProjection(s,p),picture={from,review:[s.game.walker.x,s.game.walker.y],back_steps:back,id,aim,projection};mark(label+'-actual-world-lens',s);
  if(returnForInteraction){
    // Retrace the just-walked clear line with ordinary input, no pose mutation.
    await call({op:'orbit',yaw:wrap(Math.atan2(p.y-s.game.walker.y,p.x-s.game.walker.x)-s.game.walker.h),pitch:0});
    while(Math.hypot(p.x-s.game.walker.x,p.y-s.game.walker.y)>1.45){assert(forward<360,'ordinary return from Eye review obstructed');s=await step({throttle:.4},1);forward++;p=stock(s,id);}
    s=await step({},12);assert(Math.hypot(p.x-s.game.walker.x,p.y-s.game.walker.y)<1.8,'actual review did not return to Source E reach');
  }
  return{...picture,forward_steps:forward};
}
export async function pricing(){const source=readFileSync(new URL('../src/pricing.ts',import.meta.url),'utf8');
  const js=ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  return(await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`)).rentalCost;
}
// External Bike feedback uses low-speed source radius2*1.65. This only produces
// ordinary controls; the actual source TwoWheel controller owns all motion.
export function bikeControl(s,way,segment){const c=s.game.car,p=way.points[segment],v=speed(s),dx=p[0]-c.x,dy=p[1]-c.y,d=Math.hypot(dx,dy);
  const a=wrap(Math.atan2(dy,dx)-c.h),reverse=Math.cos(a)<0,travel=reverse?wrap(a-Math.PI):a;
  const desired=clamp(2*Math.sin(travel)/Math.max(d,2)*3.3)*(reverse?-1:1);
  const target=d<3?.65:1.15,along=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h),direction=reverse?-1:1;
  // Source has a deliberate low-speed rollback regime: pedalling does not
  // overcome a still-negative vf, but nonzero throttle enables slope gravity.
  // Use real neutral braking before changing ordinary travel direction.
  if(direction*along < -1e-9)return bikeStopControl();
  return{throttle:clamp((target-direction*along)*.65)*direction,steer:desired,handbrake:v>1.8};
}
// Source TwoWheel puts a foot down below.5m/s only with neutral throttle.
// A nonzero opposite pedal still enables slope gravity or walking backwards.
export function bikeStopControl(){return{handbrake:true};}
function nearestStation(feed,system,p){let best=Infinity,at;for(const row of feed.stations)if(row[2]===system){const d=Math.hypot(row[0]-p[0],row[1]-p[1]);if(d<best){best=d;at=row;}}return{distance:best,row:at};}
// A source edge may span the entire off-station interval without an interior
// vertex. Cut only on that edge's measured polyline, at bounded2m stations. The
// witness binds the external stopping point to the unchanged real route; this
// never fabricates a road/access proof or changes the Source25m return rule.
export function offStationPrefix(way,feed,system){
  assert(way.points?.length>=2&&way.points.length<=8192&&way.stations?.length===way.points.length);
  assert(feed.stations?.length<=4096&&Number.isInteger(system));
  let segment=1;
  for(let station=40;station<Math.min(110,way.stations.at(-1));station+=2){
    while(way.stations[segment]<station)segment++;
    const a=way.points[segment-1],b=way.points[segment],span=way.stations[segment]-way.stations[segment-1];
    assert(Number.isFinite(span)&&span>0,'actual source edge has invalid length');
    const t=(station-way.stations[segment-1])/span;
    assert(t>=0&&t<=1);const point=a.map((v,n)=>v+(b[n]-v)*t),nearest=nearestStation(feed,system,point);
    if(nearest.distance>30){
      const points=way.points.slice(0,segment),stations=way.stations.slice(0,segment);
      points.push(point);stations.push(station);
      return{points,stations,length:station,cut:{segment,t,station,point,nearest_station:nearest.row?.[4],nearest_distance:nearest.distance}};
    }
  }
  throw Error('actual route contains no bounded off-station stopping point');
}
export async function observeSharedBikes(c,feed){
  const {call,step,mark,shot,recordWalkRoute,recordRoute,recover}=c;
  const cost=await pricing();let s=await call({op:'status'});assert(!s.game.driving);const money=s.progress.money;
  for(let n=0;n<1200&&(!s.shared_bikes?.ready||!s.shared_bikes.runtime?.bikes.some(p=>!p.held&&!p.rented));n+=30)s=await step({},30);
  const selected=pick(s),id=selected.id,system=selected.system,origin=feed.stations.find(r=>r[2]===system&&r[4]===selected.station_id);
  assert(origin&&feed.systems[system].colour===selected.paint,'actual stock provenance/paint disagrees with source input');
  const initial={bike:selected,near_stations:book(s).near_stations,stock_count:book(s).bikes.length,money,clock:s.progress.clock};mark('shared-bike-pin-actual-stock',s);
  const guard=v=>{assert(!v.game.driving);stock(v,id);assert.equal(book(v).active.length,0);};
  const approach=await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:[selected.x,selected.y],label:'shared-bike-stock',endpointGap:1.5,
    arrived:v=>Math.hypot(v.game.walker.x-stock(v,id).x,v.game.walker.y-stock(v,id).y)<1.5,guard});
  s=await call({op:'interact'});mounted(s,id);assert.equal(active(s,id).from,selected.station_id);assert.equal(active(s,id).paid,cost(feed.systems[system].plans[0],0));
  assert.equal(s.progress.money,money-active(s,id).paid);mark('shared-bike-source-rent',s);await shot('shared-bike-mounted-third','third');await shot('shared-bike-mounted-top','overhead');await call({op:'view',view:'third'});
  // Ask the real read-only router toward a real same-system rack. Select only
  // a measured source-polyline station outside every return radius. Long edges
  // need interior sampling; the source query, goal and actor stay unchanged.
  const targets=feed.stations.filter(r=>r[2]===system&&Math.hypot(r[0]-selected.x,r[1]-selected.y)>65&&Math.hypot(r[0]-selected.x,r[1]-selected.y)<190)
    .sort((a,b)=>Math.hypot(a[0]-selected.x,a[1]-selected.y)-Math.hypot(b[0]-selected.x,b[1]-selected.y));
  assert(targets.length,'no bounded real same-system destination rack');const target=targets[0],goal=target.slice(0,2);let way;
  for(let n=0;n<80;n++){s=await call({op:'drive_route',x:goal[0],y:goal[1]});recordRoute(s.drive_route);
    if(s.drive_route?.state==='ready'){way=usableWay(s,goal,30);break;}assert(['missing','unready'].includes(s.drive_route?.state),'actual route refused');s=await step({handbrake:true},6);}
  assert(way,'actual local driving metadata unavailable; no invented route');
  assert(Math.hypot(way.points[0][0]-s.game.car.x,way.points[0][1]-s.game.car.y)<8,'actual road start is beyond bounded Bike access');
  const outbound=offStationPrefix(way,feed,system);
  async function ride(route,label){let segment=1,steps=0,best=-Infinity,stalled=0,input,cursor;const start=Date.now(),controls=[];
    s=await call({op:'status'});await call({op:'view',view:'third'});
    function sample(){const c=s.game.car;assert(controls.length<192,'bounded Bike control diagnostics');controls.push({step:steps,segment,cursor,input,point:[c.x,c.y],heading:c.h,velocity:[c.vx,c.vy],forward:c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h),speed:speed(s),clock:s.progress.clock});}
    try{
      while(Math.hypot(s.game.car.x-route.points.at(-1)[0],s.game.car.y-route.points.at(-1)[1])>1){
        assert(steps<18000&&Date.now()-start<180000,'bounded ordinary Bike route exhausted');mounted(s,id);
        cursor=routeProgress(s,route,segment);segment=cursor.segment;
        if(Math.hypot(s.game.car.x-route.points[segment][0],s.game.car.y-route.points[segment][1])<.9&&segment<route.points.length-1)segment++;
        input=bikeControl(s,route,segment);if(steps<12||steps%120===0)sample();
        s=await step(input,1);steps++;
        cursor=routeProgress(s,route,segment);segment=cursor.segment;
        if(cursor.station>best+.08){best=cursor.station;stalled=0;}else stalled++;
        assert(stalled<600,'ordinary shared Bike route obstructed');
      }
      for(let n=0;n<360&&speed(s)>.08;n++)s=await step(bikeStopControl(),1);
      assert(speed(s)<.1,'ordinary Bike did not stop');mark(label,s);return{steps,point:[s.game.car.x,s.game.car.y],clock:s.progress.clock};
    }finally{sample();mark(label+'-control-summary',{...s,shared_bike_route:{label,steps,segment,best,stalled,cursor,input,route:{points:route.points,stations:route.stations},controls}});}
  }
  const out=await ride(outbound,'shared-bike-ordinary-offstation-ride');assert(nearestStation(feed,system,[s.game.car.x,s.game.car.y]).distance>25);
  s=await call({op:'interact'});assert(!s.game.driving);const parked=stock(s,id);assert.equal(parked.station_id,null);assert.equal(book(s).done.length,0);const retained=structuredClone(active(s,id));mark('shared-bike-offstation-leave',s);
  const offstationReview=await reviewBike(c,id,'shared-bike-offstation-pedestrian-eye');
  s=await call({op:'interact'});mounted(s,id);assert.equal(active(s,id).since,retained.since);assert(active(s,id).seconds>=retained.seconds&&active(s,id).paid>=retained.paid);mark('shared-bike-same-lease-remount',s);
  s=await recover(s,id);mounted(s,id);
  // Reverse the ACTUAL traversed source road, at ordinary low-speed controls.
  // No road direction or route output is changed in the game/query.
  const points=[...outbound.points].reverse(),stations=[0];for(let i=1;i<points.length;i++)stations.push(stations[i-1]+Math.hypot(points[i][0]-points[i-1][0],points[i][1]-points[i-1][1]));
  const back=await ride({points,stations},'shared-bike-ordinary-return-road');
  assert(nearestStation(feed,system,[s.game.car.x,s.game.car.y]).distance<25,'actual road stop cannot return within Source station radius');
  const before=structuredClone(active(s,id));s=await call({op:'interact'});assert(!s.game.driving);assert(!book(s).active.some(r=>key(r.key)===key(id)));assert.equal(book(s).done.length,1);
  const done=book(s).done[0],returned=stock(s,id);assert(done.to&&returned.station_id===done.to&&done.from===selected.station_id);assert(done.seconds>=before.seconds&&done.paid>=before.paid);
  assert.equal(done.paid,cost(feed.systems[system].plans[0],done.seconds/60));assert.equal(s.progress.money,money-done.paid);mark('shared-bike-source-return-wallet',s);
  const returnReview=await reviewBike(c,id,'shared-bike-return-pedestrian-eye',{returnForInteraction:false});await shot('shared-bike-return-top','overhead');
  return{completed:true,initial,approach,offstation_review:offstationReview,return_review:returnReview,outbound:out,return:back,source_path_points:outbound.points.length,source_path_cut:outbound.cut,system,id,done:structuredClone(done),expected_money:money-done.paid,source_interval_cost:done.paid};
}
async function sourceStopCheck(){
  // Execute actual source modules, without importing car.ts's model/render path.
  const compile=p=>ts.transpileModule(readFileSync(new URL('../src/'+p,import.meta.url),'utf8'),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  const url=code=>'data:text/javascript;base64,'+Buffer.from(code).toString('base64');
  const tune=url(compile('driveTune.ts')),wheel=compile('twoWheel.ts');assert(wheel.includes("'./driveTune.ts'"));
  const {TwoWheel}=await import(url(wheel.replaceAll("'./driveTune.ts'",JSON.stringify(tune)))),{drivingSpec}=await import(tune);
  const car=readFileSync(new URL('../src/car.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('car.ts',car,ts.ScriptTarget.Latest,true);let literal;
  function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(ast)==='TYPES')literal=n.initializer.properties.find(p=>p.name?.getText(ast)==='bike').initializer.getText(ast);ts.forEachChild(n,visit);}visit(ast);assert(literal);
  const spec=Function('return '+literal)(),S=drivingSpec(spec);
  function stop(old){const c={x:0,y:0,h:0,w:0,vx:-.293,vy:0,braking:false,skidFront:0,skidBack:0,lean:0,pedaling:false},w=new TwoWheel();let steps=0;
    for(;steps<360&&Math.hypot(c.vx,c.vy)>.08;steps++){const ctl=old?{handbrake:true,throttle:-Math.sign(c.vx)*.3}:bikeStopControl();ctl.steer=0;ctl.throttle??=0;
      assert.equal(w.step(c,spec,S,ctl,ctl.throttle,1,.02,1/60),null);}
    return{steps,speed:Math.hypot(c.vx,c.vy)};
  }
  // Focused Source control-branch check, not an actual-world height claim.
  assert(stop(true).speed>.1,'fixture must retain the nonzero-throttle slope trap');const result=stop(false);assert(result.steps<360&&result.speed<.08,'neutral ordinary braking must permit Source foot-down stop');
  // Actual remount can retain a small opposite vf. The external ordinary driver
  // must first let the real controller stop it, rather than pedal indefinitely
  // in Source's intentional downhill rollback branch.
  const c={x:0,y:0,h:0,w:0,vx:-.0014,vy:0,braking:false,skidFront:0,skidBack:0,lean:0,pedaling:false},w=new TwoWheel(),way={points:[[0,0],[10,0]]};let neutral=0,pedalled=0;
  for(let n=0;n<180;n++){const ctl=bikeControl({game:{car:c}},way,1);if(ctl.throttle===undefined)neutral++;else if(ctl.throttle>0)pedalled++;
    assert.equal(w.step(c,spec,S,{steer:0,...ctl},ctl.throttle??0,1,.02,1/60),null);c.x+=c.vx/60;c.y+=c.vy/60;}
  assert(neutral>0&&pedalled>0&&c.vx>.2,'actual Source rollback never transitioned through neutral to forward riding');
}
export async function selfTest(){await sourceStopCheck();const cost=await pricing();assert.equal(cost({price:0,per_min_pricing:[{start:0,interval:1,rate:1}]},0),1);assert.equal(cost({price:0,per_min_pricing:[{start:0,interval:1,rate:1}]},1.01),2);
  // Actual high-world-ground receipt: old relative-height subtraction aimed up.
  const eye={game:{view:'eye',driving:false,walker:{x:-4193.379583925849,y:2170.7528359716566,h:.8786244468020872,z:0,perch:0}},ground:12.264481973804834,camera:{eye:[-4193.1881880723095,13.864481973804834,-2170.983850332476]}};
  const bike={x:-4192.702226970582,y:2171.569845146713,height:12.120409069707392},aim=bikeEyeAim(eye,bike);assert(aim.pitch<-.7,'high world ground must not turn a below-eye Bike into an up-look');
  const lifted=structuredClone(eye);lifted.camera.eye[1]+=100;assert(Math.abs(bikeEyeAim(lifted,{...bike,height:bike.height+100}).pitch-aim.pitch)<1e-12,'absolute ground translation changed framing');
  const framed=structuredClone(eye);const yaw=framed.game.walker.h+aim.yaw,cp=Math.cos(aim.pitch);framed.camera={...framed.camera,fov:55,near:.2,target:[framed.camera.eye[0]+Math.cos(yaw)*cp,framed.camera.eye[1]+Math.sin(aim.pitch),framed.camera.eye[2]-Math.sin(yaw)*cp]};bikeEyeProjection(framed,bike);
  const sky=structuredClone(framed);sky.camera.target[1]=sky.camera.eye[1]+1;assert.throws(()=>bikeEyeProjection(sky,bike),/vertical field/);
  assert.throws(()=>bikeEyeAim({...eye,game:{...eye.game,view:'overhead'}},bike),/switch to actual/);
  const row={id:{slot:3,generation:2},x:2,y:0,held:false,rented:false,station_id:'actual'},base={game:{walker:{x:0,y:0}},shared_bikes:{requested:true,source_ready:true,source_error:null,runtime:{profile:'native_known_source_shared_bikes',fault:null,return_error:null,bikes:[row],active:[],done:[]}}};
  assert.deepEqual(pick(base),row);assert.throws(()=>pick({...base,shared_bikes:{...base.shared_bikes,runtime:{...base.shared_bikes.runtime,bikes:[{...row,held:true}]}}}));
  assert.throws(()=>book({...base,shared_bikes:{...base.shared_bikes,runtime:{...base.shared_bikes.runtime,bikes:[row,row]}}}));
  // Exact four-vertex route from failed live receipt1796150879967-33004.
  // Its long second edge crosses free space although neither endpoint is free.
  const actual={points:[[-4193.987688628345,2211.378355601443],[-4193.22,2187.43],[-4189.57,2116.54],[-4188.892651436106,2101.471085035336]],stations:[0,23.960656957672796,94.94456076691667,110.02869147734503]};
  const feed=JSON.parse(readFileSync(new URL('../public/data/praha_now/bikes.json',import.meta.url)));
  assert(actual.points.filter((p,i)=>i>0&&actual.stations[i]>38&&actual.stations[i]<110&&nearestStation(feed,1,p).distance>30).length===0,'fixture no longer demonstrates the vertex-only refusal');
  const cut=offStationPrefix(actual,feed,1);assert.equal(cut.cut.segment,2);assert.equal(cut.cut.station,40);assert(cut.cut.t>0&&cut.cut.t<1&&cut.cut.nearest_distance>40);
  assert.deepEqual(cut.points.slice(0,-1),actual.points.slice(0,2));assert.equal(cut.stations.at(-1),cut.length);
  const [a,b]=actual.points.slice(1,3),q=cut.points.at(-1);assert(Math.abs((q[0]-a[0])*(b[1]-a[1])-(q[1]-a[1])*(b[0]-a[0]))<1e-8,'cut left the actual source segment');
  assert.throws(()=>offStationPrefix({points:[[0,0],[100,0]],stations:[0,100]},{stations:Array.from({length:11},(_,i)=>[i*10,0,1,1,'real-'+i])},1),/no bounded/,'no actual off-station interval must still refuse');
  assert.throws(()=>offStationPrefix({points:[[0,0],[40,0]],stations:[0,40]},{stations:[]},1),/no bounded/,'do not extrapolate beyond a short actual route');
  const control=bikeControl({game:{car:{x:0,y:0,h:0,vx:0,vy:0}}},{points:[[0,0],[10,0]]},1);assert(control.throttle>0&&control.steer===0);assert(bikeControl({game:{car:{x:0,y:0,h:Math.PI,vx:0,vy:0}}},{points:[[0,0],[10,0]]},1).throttle<0);
}
