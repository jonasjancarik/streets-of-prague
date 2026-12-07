// Ordinary paid Metro journey. Source road points are only external picked goals;
// every driven/walked leg still requires the live native graph's read-only Way.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {nearestFrontDoor,originalCarGap} from './rust-courier-smoke.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {originalHatch,routeControl,routeDirection,routeSummary} from './rust-courier-route.mjs';
import {routeProgress} from './rust-tour-check.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {cruiseStepCount} from './rust-driving-controls.mjs';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms));
const hash=b=>createHash('sha256').update(b).digest('hex');
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
// Source presentation may ease door angles while street bodies are held.
export function heldBody(car){const {door,...body}=car;return body;}
export const ENTRANCE=[-4022,3466.9],DESTINATION=[-3536.7,3222.4];
// Optional city population can retain an authentic candidate while existing
// riders consume ejection capacity. Status polling cannot advance its owners.
export async function awaitMetroReady({call,step,mark}){let s=await call({op:'status'}),ticks=0;const until=Date.now()+60000,rows=[];
  try{while(!s.metro_trip.ready){assert(!s.metro_trip.error&&!s.metro_trip.fault);assert(!s.game.paused&&!s.game.driving&&!s.game.boarding.play&&!s.metro_trip.active);
    const row={ticks,reason:s.metro_trip.readiness??null,traffic:s.traffic?.state,crowd:s.crowd?.state};
    if(rows.length===64)rows.shift();rows.push(row);
    assert(Date.now()<until&&ticks<3600,`Metro real resources unavailable: ${JSON.stringify({reason:row.reason,pending:row.traffic?.pending,mounted:row.traffic?.mounted_riders,spare:row.crowd?.spare_ejections,ticks})}`);
    s=await step({},6);ticks+=6;await sleep(10);
  }return s;}finally{mark('metro-admission-wait',{...s,metro_admission:{ticks,rows}});}}
export function metro(s){const m=s.metro_trip;assert(m?.requested&&m.source_ready,'actual Metro source unavailable');
  assert.equal(m.profile,'native_known_paid_source_metro');assert.equal(m.fault,null);assert.equal(m.error,null);assert.equal(m.gpu_error,null);
  assert.equal(m.epoch,s.pause_menu.scene_epoch);return m;}
export function ticketFares(s){
 const fares=metro(s).fares;assert(fares&&fares.choices?.length===4,'actual Wallet fare presentation missing');
 assert.equal(fares.default_choice,1,'Source default is the90-minute fare');
 for(const [i,[minutes,price]]of [[30,36],[90,46],[1440,140],[4320,340]].entries()){
  assert.deepEqual(fares.choices[i],{minutes,price,affordable:s.progress.money>=price},'live Source fare '+i);
 }
 return fares;
}
function extraction(file,names){const raw=readFileSync(join(root,file),'utf8'),a=ts.createSourceFile(file,raw,ts.ScriptTarget.Latest,true),found=new Set(),out=[];
  for(const n of a.statements){if(ts.isVariableStatement(n)){const ds=n.declarationList.declarations.filter(d=>names.includes(d.name.getText(a)));for(const d of ds)found.add(d.name.getText(a));if(ds.length)out.push('const '+ds.map(d=>d.getText(a)).join(',')+';');}
    else if((ts.isFunctionDeclaration(n)||ts.isClassDeclaration(n))&&names.includes(n.name?.text)){found.add(n.name.text);out.push(n.getText(a));}}
  assert.deepEqual([...found].sort(),[...names].sort(),`actual Source symbols changed: ${file}`);return out.join('\n');}
const moduleURL=s=>'data:text/javascript;base64,'+Buffer.from(ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText).toString('base64');
// At most128 real metadata tiles,64MiB encoded,20k actual directed edges. No
// collision/height substitutes and no game resource, RNG or actor mutation.
export async function approachGoals(data,index,car){
  const levels=moduleURL(readFileSync(join(root,'src/roadLevels.ts'),'utf8'));
  const network=await import(moduleURL(readFileSync(join(root,'src/network.ts'),'utf8').replace("'./roadLevels.ts'",JSON.stringify(levels))));
  const symbols=['CRUISE','QUICK','U_TURN','TURN','startOn','turnAt','endAng','startAng','turnCost','findWay','lay'];
  const s=`const {Polyline,junctionCurve,junctionTrim,clamp}=N;\n${extraction('src/assist.ts',['project','turnOf'])}\n${extraction('src/pathfinding.ts',['Heap'])}\n${extraction('src/satnav.ts',symbols)}`;
  const source=await import(moduleURL(`import * as N from ${JSON.stringify(moduleURL(readFileSync(join(root,'src/network.ts'),'utf8').replace("'./roadLevels.ts'",JSON.stringify(levels))))};import {levelOnLane} from ${JSON.stringify(levels)};\n${s}`));
  const g=new network.DriveGraph(),inputs=[],available=new Set(index.tiles.map(([i,j])=>`${i}_${j}`));let bytes=0,points=0;
  const tile=(p,k)=>Math.floor((p[k]+index.origin[k])/index.tile),lo=[0,1].map(k=>tile([Math.min(car.x,ENTRANCE[0])-350,Math.min(car.y,ENTRANCE[1])-350],k)),hi=[0,1].map(k=>tile([Math.max(car.x,ENTRANCE[0])+350,Math.max(car.y,ENTRANCE[1])+350],k));
  assert((hi[0]-lo[0]+1)*(hi[1]-lo[1]+1)<=128,'bounded actual approach tile scope');
  for(let i=lo[0];i<=hi[0];i++)for(let j=lo[1];j<=hi[1];j++){assert(available.has(`${i}_${j}`),'real approach metadata is outside this map');const file=`tiles/${i}_${j}.json`,path=join(data,file);assert(statSync(path).size<=512*1024);const raw=readFileSync(path);bytes+=raw.length;assert(bytes<=64*1024*1024);const t=JSON.parse(raw);assert(t.i===i&&t.j===j&&Array.isArray(t.drive));for(const e of t.drive){points+=e.pts.length;assert(points<=1_000_000);}g.add(t.drive);assert(g.edges.length<=20_000);inputs.push({file,bytes:raw.length,sha256:hash(raw)});}
  const near=(x,y,r)=>g.edges.filter(e=>source.project(e.path,x,y).d<=r),way=source.findWay(g,near,car,{x:ENTRANCE[0],y:ENTRANCE[1]});
  assert(way?.reached&&way.line.pts.length>=2&&way.line.pts.length<=8192,'actual Source road connection to Metro unavailable');
  const goals=[];for(let d=150;d<way.line.length;d+=150){const p=way.line.at(d);goals.push([p.x,p.y]);}goals.push(way.line.pts.at(-1));assert(goals.length<=64);
  return{goals,inputs,length:way.line.length,edges:way.edges.map(e=>e.id),endpoint:way.line.pts.at(-1)};
}
// Requeries can start behind the actual car after Source junction trimming.
// Bind to the actual local prefix, never reset blindly onto a tiny first cusp
// or jump to a later loop. The existing7m corridor remains unchanged.
export function incomingCursor(s,way){let best;
  for(let i=1;i<way.points.length&&way.stations[i-1]<=30;i++){
    const a=way.points[i-1],b=way.points[i],dx=b[0]-a[0],dy=b[1]-a[1],den=dx*dx+dy*dy;if(!den)continue;
    const t=Math.max(0,Math.min(1,((s.game.car.x-a[0])*dx+(s.game.car.y-a[1])*dy)/den)),station=way.stations[i-1]+t*(way.stations[i]-way.stations[i-1]),point=[a[0]+dx*t,a[1]+dy*t],cross_track=Math.hypot(s.game.car.x-point[0],s.game.car.y-point[1]);
    if(station<=30&&(!best||cross_track<best.cross_track))best={segment:i,station,cross_track,point,corridor:cross_track<=7};
  }
  assert(best?.corridor,`new native route has no genuine local driving corridor: ${JSON.stringify(best)}`);return best;
}
export function incomingDirection(s,way,cursor){let left=6,point=cursor.point;
  for(let i=cursor.segment;i<way.points.length;i++){const end=way.points[i],d=Math.hypot(end[0]-point[0],end[1]-point[1]);if(d>=left){point=point.map((v,k)=>v+(end[k]-v)*left/d);break;}left-=d;point=end;}
  assert(Math.hypot(point[0]-cursor.point[0],point[1]-cursor.point[1])>1e-8,'actual route has no forward local tangent');
  return{direction:routeDirection(s,[cursor.point,point]),heading:Math.atan2(point[1]-cursor.point[1],point[0]-cursor.point[0])};
}
export async function alignOrdinary(s,heading,first,{advance,mark,ordinal,shortestTurn=false}){
  originalHatch(s);const initial={x:s.game.car.x,y:s.game.car.y,h:s.game.car.h},dx=first[0]-initial.x,dy=first[1]-initial.y;
  // Turn toward the actual lane, rather than into the opposite roadside. This
  // reuses the already-qualified playable-route three-point feedback: ordinary
  // throttle/steer/brake only, with each real1/60 body state observed.
  const side=Math.cos(initial.h)*dy-Math.sin(initial.h)*dx,sign=shortestTurn?Math.sign(wrap(heading-initial.h))||1:Math.abs(side)>.2?Math.sign(side):Math.sign(wrap(heading-initial.h))||1;
  const total=(sign*wrap(heading-initial.h)+Math.PI*2)%(Math.PI*2);assert(total>Math.PI/2&&total<Math.PI*1.25,'bounded initial lane-alignment angle');
  let turned=0,last=initial.h,steps=0;const rows=[];
  async function move(input){const before=s;s=await advance(input,1);steps++;originalHatch(s);assert(!s.game.paused&&s.ground_ready&&!s.blocked);assert(Math.hypot(s.game.car.x-initial.x,s.game.car.y-initial.y)<12,'ordinary alignment left its bounded initial support area');turned+=sign*wrap(s.game.car.h-last);last=s.game.car.h;assert(turned>-.2,'ordinary alignment turned against actual lane');if(rows.length<96&&(steps%30===0||s.game.collisions!==before.game.collisions))rows.push({steps,input,point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,turned,speed:speed(s),collisions:s.game.collisions});}
  for(const [target,direction]of[[total*1.2/Math.PI,1],[total*2.5/Math.PI,-1],[total,1]]){
    let best=turned,stalled=0;for(let n=0;n<2400&&turned<target;n++){
      const car=s.game.car,forward=car.vx*Math.cos(car.h)+car.vy*Math.sin(car.h);
      await move({throttle:Math.max(-.5,Math.min(.5,(direction*.75-forward)*1.2)),steer:sign*direction});
      if(turned>best+.005){best=turned;stalled=0;}else stalled++;assert(stalled<600,'ordinary lane-alignment manoeuvre obstructed');
    }
    assert(turned>=target,'bounded ordinary lane alignment did not turn');
    for(let n=0;n<180;n++)await move({handbrake:true});assert(speed(s)<.1,'ordinary lane-alignment stop incomplete');
  }
  assert(Math.abs(wrap(s.game.car.h-heading))<.15,'ordinary lane alignment did not face the genuine native tangent');
  const result={initial,heading,first,shortestTurn,sign,total,turned,steps,rows,finish:{x:s.game.car.x,y:s.game.car.y,h:s.game.car.h}};mark(`metro-road-${ordinal}-ordinary-alignment`,{...s,metro_approach:result});return{s,result};
}
async function drive(c,goal,ordinal){const {call,step,mark,recordRoute}=c;let s=await call({op:'status'}),way,segment=1,cursor,best=0,stalled=0,steps=0,queries=0,direction=0,stop=false;const began=Date.now(),records=[],controls=[],alignments=[];
  const advance=async(input,count)=>{s=await step(input,count);steps+=count;return s;};
  try{while(true){assert(Date.now()-began<120000&&steps<18000&&queries<256,'bounded ordinary Metro road approach');originalHatch(s);assert(!s.game.paused&&!s.metro_trip.active);
    if(!way||s.navigation.revision!==way.revision){const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});queries++;records.push({...routeSummary(s.drive_route),...recordRoute(s.drive_route)});assert.equal(s.progress.clock,clock);
      if(['missing','unready'].includes(s.drive_route?.state)){s=await step({handbrake:true},6);steps+=6;await sleep(10);continue;}
      way=usableWay(s,goal,12);cursor=incomingCursor(s,way);segment=cursor.segment;const handoff=incomingDirection(s,way,cursor);direction=handoff.direction;
      if(ordinal===0&&direction===-1&&alignments.length===0){const turned=await alignOrdinary(s,handoff.heading,cursor.point,{advance,mark,ordinal});s=turned.s;alignments.push(turned.result);way=undefined;continue;}
      const b=s.game.car;stop=direction*(b.vx*Math.cos(b.h)+b.vy*Math.sin(b.h))<-.1;best=cursor.station;stalled=0;}
    cursor=routeProgress(s,way,segment);segment=cursor.segment;
    if(way.length-cursor.station<1.6&&Math.hypot(s.game.car.x-way.points.at(-1)[0],s.game.car.y-way.points.at(-1)[1])<2){if(speed(s)<.1)break;s=await step({handbrake:true},1);steps++;continue;}
    if(stop){s=await step({handbrake:true},1);steps++;stop=speed(s)>.1;continue;}
    const control=routeControl(s,segment,way.points,direction,way.length-cursor.station<30);if(control.reached){assert(segment+1<way.points.length,'actual road ended before accepted stop');segment++;continue;}
    const count=cruiseStepCount(s,way.points[segment],control.input,way.length-cursor.station<30?1:6);s=await step(control.input,count);steps+=count;
    cursor=routeProgress(s,way,segment);segment=cursor.segment;if(cursor.station>best+.1){best=cursor.station;stalled=0;}else stalled+=count;
    if(steps%60<count){if(controls.length===48)controls.shift();controls.push({steps,segment,direction,cursor,input:control.input,point:[s.game.car.x,s.game.car.y],speed:speed(s),collisions:s.game.collisions});}
    assert(stalled<600,`ordinary Metro approach obstructed ${JSON.stringify({ordinal,cursor,point:[s.game.car.x,s.game.car.y],speed:speed(s)})}`);
  }}finally{mark(`metro-road-${ordinal}`,{...s,metro_approach:{goal,steps,queries,records,cursor,controls,alignments}});}return{goal,steps,queries,records,alignments};}
export async function approachMetro(c,{data,index,approachCheckpoint=null}){const {call,step,mark,shot}=c;let s=await call({op:'status'});assert(!s.game.driving);const money=s.progress.money;
  const foot=(goal,label,arrived,endpointGap=1.5)=>walkSourceRoute(c,{goal,label,arrived,endpointGap,guard:v=>{assert(!v.metro_trip.active);}});
  let source=null;const roads=[];
  if(!approachCheckpoint){
    const door=nearestFrontDoor(s);await foot(door,'metro-original-door',v=>Math.hypot(v.game.walker.x-door[0],v.game.walker.y-door[1])<.45);s=await call({op:'status'});assert(originalCarGap(s)<=1.8);s=await call({op:'interact'});for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);originalHatch(s);
    source=await approachGoals(data,index,s.game.car);mark('metro-pinned-actual-road-goals',{...s,metro_approach:{source}});for(let i=0;i<source.goals.length;i++)roads.push(await drive(c,source.goals[i],i));
    s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
  }else{originalHatch(s,{occupied:false});mark('metro-genuine-foot-checkpoint',s);}
  assert(!s.game.driving&&!s.game.boarding.play);let hatch=structuredClone(s.game.car);const hatchKey=s.player_vehicle.key;
  const rows=s.metro_markers?.placements;assert(Array.isArray(rows),'actual retained entrance placements absent');let entrance=rows.filter(p=>p.placed&&!p.gone&&Math.hypot(p.point[0]-ENTRANCE[0],p.point[1]-ENTRANCE[1])<=31).sort((a,b)=>Math.hypot(a.point[0]-ENTRANCE[0],a.point[1]-ENTRANCE[1])-Math.hypot(b.point[0]-ENTRANCE[0],b.point[1]-ENTRANCE[1]))[0];assert(entrance,'genuine Malostranska entrance placement is unready');
  const walk=await foot(entrance.point,'metro-entrance',v=>Math.hypot(v.game.walker.x-entrance.point[0],v.game.walker.y-entrance.point[1])<3,2.5);await shot('metro-entrance-eye','eye');await shot('metro-entrance-top','overhead');
  return{source,roads,walk,entrance,hatch,hatchKey,money};
}
export async function observeMetro(c,{data,index,approachCheckpoint=null,fareFundsOnly=false}){const {call,step,mark,shot,recordWalkRoute,recover}=c;const approached=await approachMetro(c,{data,index,approachCheckpoint});let {source,roads,walk,entrance,hatch,hatchKey,money}=approached;let s=await call({op:'status'});
  s=await awaitMetroReady(c);const populationBefore={pending:s.traffic?.state?.pending,remaining:s.traffic?.state?.remaining_attempts,initial_complete:s.traffic?.state?.initial_complete};
  s=await call({op:'interact'});assert.equal(metro(s).phase,'ticket');assert.equal(metro(s).from,'Malostranská');const held=structuredClone({car:s.game.car,walker:s.game.walker,clock:s.progress.clock,money:s.progress.money,epoch:s.pause_menu.scene_epoch});
  hatch=structuredClone(held.car);const fares=ticketFares(s);await shot('metro-ticket','overhead');
  if(fareFundsOnly){
   assert(money>=0&&money<36&&!s.progress.ticket,'funds-only uses an explicit poor starting-save fixture, never a runtime edit');
   for(let i=0;i<4;i++){
    s=await call({op:'metro',key:'ticket'+(i+1)});assert.equal(metro(s).phase,'ticket');assert.equal(metro(s).choice,1);
    assert.equal(ticketFares(s).failed_choice,i);assert.equal(s.progress.money,money);assert.equal(s.progress.ticket,null);assert.equal(metro(s).ticket_purchases,0);
    assert.equal(s.progress.clock,held.clock);assert.deepEqual(s.game.walker,held.walker);assert.deepEqual(heldBody(s.game.car),heldBody(held.car));
   }
   mark('metro-actual-insufficient-funds',s);await shot('metro-unaffordable-fares','overhead');await shot('metro-unaffordable-fares-eye','eye');s=await recover(s);
   assert.equal(ticketFares(s).failed_choice,3,'same failed fare retained through actual paused recovery');
   s=await call({op:'metro',key:'back'});assert(!metro(s).active);assert.equal(metro(s).fares.failed_choice,null);assert.equal(s.progress.money,money);assert.equal(s.progress.ticket,null);
   return{completed:true,fare_funds_only:true,expected_money:money,expected_ticket_minutes:null,source,roads,walk,held,fares,clock:s.progress.clock};
  }
  assert(fares.choices[1].affordable,'ordinary paid Metro fixture must afford its default fare');
  s=await call({op:'metro',key:'without'});assert.equal(metro(s).phase,'ticket');assert.equal(s.progress.money,money);assert.equal(metro(s).ticket_purchases,0);
  s=await step({throttle:1,steer:1},60);assert.deepEqual(heldBody(s.game.car),heldBody(held.car));assert.deepEqual(s.game.walker,held.walker);assert.equal(s.progress.clock,held.clock,'ticket menu must hold actual StreetSim');
  s=await call({op:'metro',key:'confirm'});assert.equal(metro(s).phase,'pick');assert.equal(s.progress.money,money-46);assert.equal(metro(s).ticket_purchases,1);s=await call({op:'metro',key:'up'});assert.equal(metro(s).tab,0);assert.equal(metro(s).selected,8);await shot('metro-pick-staromestska','overhead');
  s=await call({op:'metro',key:'confirm'});assert.equal(metro(s).phase,'ride');assert.equal(metro(s).destination,'Staroměstská');const plan=structuredClone(metro(s).trip.steps),rideClock=s.progress.clock;let seenTrain=false;
  for(let n=0;n<1200&&!seenTrain;n+=6){s=await step({},6);const m=metro(s);assert.equal(m.phase,'ride');assert.deepEqual(heldBody(s.game.car),heldBody(held.car));assert.deepEqual(s.game.walker,held.walker);seenTrain=m.render?.train_instances===5&&m.trip.picture.kind==='ride'&&m.trip.r>=1;}
  assert(seenTrain,'actual Source train not observed before bounded wait');await shot('metro-real-train','overhead');assert(s.progress.clock>rideClock);s=await recover(s);assert.equal(metro(s).phase,'ride');
  s=await call({op:'metro',key:'confirm',repeat:true});assert.equal(metro(s).phase,'ride');assert.equal(metro(s).skips,0,'repeat E skipped Source ride');s=await call({op:'metro',key:'confirm'});
  for(let n=0;metro(s).active&&n<3600;n+=6){s=await step({},6);await sleep(10);}assert(!metro(s).active&&metro(s).arrivals===1&&metro(s).skips===1,'actual supported arrival incomplete');assert(!s.game.driving&&!s.game.boarding.play);
  assert.equal(s.pause_menu.scene_epoch,held.epoch);assert.equal(s.player_vehicle.key,hatchKey);assert.deepEqual(heldBody(s.game.car),heldBody(hatch),'Metro replaced/moved the retained original Hatch');assert(Math.hypot(s.game.walker.x-DESTINATION[0],s.game.walker.y-DESTINATION[1])<151);assert.equal(s.progress.money,money-46);assert(metro(s).last_arrival.placed&&metro(s).last_arrival.crowd);mark('metro-source-supported-arrival',s);
  const cancelled=s.traffic?.state?.arrival_population_cancelled;
  if(populationBefore.pending){assert(cancelled?.pending&&cancelled.remaining===populationBefore.remaining,'destination did not release its exact retained population staging');if(!populationBefore.initial_complete)assert(s.traffic.state.initial_cancelled&&!s.traffic.state.initial_complete,'cancelled initial attempts were labelled naturally complete');}
  await shot('metro-arrival-eye','eye');await shot('metro-arrival-top','overhead');return{completed:true,expected_money:money-46,expected_ticket_minutes:90,fares,source,roads,approach_checkpoint:approachCheckpoint,original_road_approach_replayed:!approachCheckpoint,walk,plan,held,hatch,hatch_key:hatchKey,arrival:metro(s).last_arrival,population_before:populationBefore,cancelled_population:cancelled,clock:s.progress.clock};
}
export async function selfTest(){const m={profile:'native_known_paid_source_metro',requested:true,source_ready:true,fault:null,error:null,gpu_error:null,epoch:1};assert.equal(metro({metro_trip:m,pause_menu:{scene_epoch:1}}),m);assert.throws(()=>metro({metro_trip:{...m,fault:'actual'},pause_menu:{scene_epoch:1}}));
  const moneySource=JSON.parse(readFileSync(join(root,'rust/tests/fixtures/clock-money.json')));
  for(const raw of [null,'7.9']){
    const money=moneySource.constructors.find(row=>row.raw===raw).state.balance;
    const fares={default_choice:1,failed_choice:null,choices:moneySource.constants.TICKETS.map(t=>({...t,affordable:money>=t.price}))};
    const state={metro_trip:{...m,fares},pause_menu:{scene_epoch:1},progress:{money}};ticketFares(state);
    assert.throws(()=>ticketFares({...state,metro_trip:{...m,fares:{...fares,choices:fares.choices.map((f,i)=>i===0?{...f,affordable:!f.affordable}:f)}}}));
  }
  let neutral=0,waitReceipt;const waitState={game:{paused:false,driving:false,boarding:{}},metro_trip:{ready:false,active:false,readiness:'traffic_population_pending'},traffic:{state:{pending:{kind:'bike'},mounted_riders:7}},crowd:{state:{spare_ejections:7}}};
  await awaitMetroReady({call:async()=>waitState,step:async(input,count)=>{assert.deepEqual(input,{});assert.equal(count,6);neutral+=count;return{...waitState,metro_trip:{...waitState.metro_trip,ready:neutral===12}};},mark:(_label,value)=>waitReceipt=value.metro_admission});assert.equal(neutral,12);assert.equal(waitReceipt.ticks,12);assert.equal(waitReceipt.rows[0].reason,'traffic_population_pending');
  // Actual failed1796166149358 handoff: a new short opposite-facing curve9m
  // ahead is not an authorized local cursor. Never drive it for600bad steps.
  const failed={game:{car:{x:-4126.9908478411335,y:2396.5886349800585,h:-1.5015888924391192}}},bad={points:[[-4128.503092082485,2405.48061980756],[-4128.407857452982,2405.020410188483],[-4124.174489383392,2403.67835565631]],stations:[0,.4699601346364025,5.168555632282115]};assert.throws(()=>incomingCursor(failed,bad),/no genuine local driving corridor/);
  const current={game:{car:{x:0,y:8,h:Math.PI/2}}},prefix={points:[[0,0],[0,2],[0,20]],stations:[0,2,20]},anchor=incomingCursor(current,prefix);assert.equal(anchor.segment,2);assert.equal(anchor.station,8);assert.equal(incomingDirection(current,prefix,anchor).direction,1);
  const backwards={game:{car:{x:0,y:0,h:Math.PI/2}}},south={points:[[0,0],[0,-30]],stations:[0,30]};assert.equal(incomingDirection(backwards,south,incomingCursor(backwards,south)).direction,-1);
  const data=resolve(process.env.SOP_TEST_PRAHA_DATA??join(root,'public/data/praha_now'));
  const index=JSON.parse(readFileSync(join(data,'index.json')));const p=await approachGoals(data,index,{x:-4191.7086831193865,y:2248.0276864637276,h:0});assert(p.goals.length>1&&p.length>1000&&p.inputs.length<=128);assert(Math.hypot(...p.endpoint.map((v,i)=>v-ENTRANCE[i]))<200);return p;}
