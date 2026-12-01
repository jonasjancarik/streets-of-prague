// Ordinary-input Source Tour observer. No actor, route, money or movement owner.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import ts from 'typescript';
import proj4 from 'proj4';
import {originalHatch,routeControl,routeDirection,routeSummary} from './rust-courier-route.mjs';
import {routeReadiness,usableWay} from './rust-taxi-route-check.mjs';
import {cruiseStepCount} from './rust-driving-controls.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const finite=x=>typeof x==='number'&&Number.isFinite(x);
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const gap=(s,p)=>Math.hypot(s.game.car.x-p[0],s.game.car.y-p[1]);
const normalize=n=>Math.max(-100,Math.min(100,Math.round(n)));
export function mission(s,{ready=true}={}){
  const o=s.taxi_mission,m=o?.runtime;assert(o?.requested&&o.available&&o.unavailable===null&&m);
  if(ready)assert(o.ready,'actual shared people/mission consumers unavailable');
  assert.equal(m.epoch,s.pause_menu.scene_epoch);assert(Number.isSafeInteger(m.sequence)&&m.sequence>=0);
  assert.equal(m.fault,null);assert.equal(m.last_error,null);assert.equal(m.awaiting_receipt,false);
  for(const n of ['done','courier_done','tour_done','failed','earned'])assert(finite(m.progress[n]),`actual ${n} absent`);
  if(m.state!=='idle')assert(['courier','tour'].includes(m.id),'observer selected an unrelated definition');
  return m;
}
function projection(s){const m=mission(s,{ready:false}),p=s.taxi_mission.progress;
  assert.equal(p.sequence,m.sequence);
  for(const n of ['done','courier_done','tour_done','failed','earned','taxis','couriers','pubs'])assert(finite(p[n]),`actual projection ${n} absent`);
  return p;
}
export function assertPersisted(s,e){const m=mission(s,{ready:false}),p=projection(s);
  assert.equal(m.state,'idle');assert.equal(m.id,null);assert.equal(m.plan,null);assert.equal(m.cargo,null);
  assert.equal(m.passenger.reserved,false);assert.equal(m.dialog.active,false);
  for(const n of ['done','courier_done','tour_done','failed','earned'])assert.equal(m.progress[n],e[n],`runtime ${n} lost/replayed`);
  for(const n of ['done','courier_done','tour_done','failed','earned','taxis','couriers','pubs'])assert.equal(p[n],e[n],`projection ${n} lost/replayed`);
  assert.equal(s.progress.money,e.money);
}
export function assertSaved(s,e){assert.equal(s.money,e.money);assert.equal(s.jobs.done.tour,e.tour_done);
  assert.equal(s.jobs.done.taxi??0,e.done);assert.equal(s.jobs.done.courier??0,e.courier_done);
  assert.equal(s.jobs.failed,e.failed);assert.equal(s.jobs.earned,e.earned);
  for(const n of ['taxis','couriers','pubs'])assert.equal(s.rep[n]??0,e[n]);
}
async function reference(index){
  const raw=readFileSync(new URL('../src/jobs.ts',import.meta.url),'utf8'),ast=ts.createSourceFile('jobs.ts',raw,ts.ScriptTarget.Latest,true);
  const declarations=ast.statements.flatMap(n=>ts.isVariableStatement(n)?n.declarationList.declarations.filter(d=>d.name.getText(ast)==='SIGHTS').map(d=>'const '+d.getText(ast)+';'):ts.isFunctionDeclaration(n)&&n.name?.text==='round'?[n.getText(ast)]:[]).join('\n');
  const js=ts.transpileModule('const apart=(a,b)=>Math.hypot(a.x-b.x,a.y-b.y);\n'+declarations+'\nexport {SIGHTS,round};',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
  const source=await import(`data:text/javascript;base64,${Buffer.from(js).toString('base64')}`);
  const [w,s,e,n]=index.bbox_wgs84,crs=`+proj=tmerc +lat_0=${(s+n)/2} +lon_0=${(w+e)/2} +k=1 +datum=WGS84 +units=m`;
  const sights=source.SIGHTS.filter(([,lon,lat])=>lon>w&&lon<e&&lat>s&&lat<n).map(([name,lon,lat])=>{const [x,y]=proj4('EPSG:4326',crs,[lon,lat]);return{name,x,y};});
  return {sights,round:source.round};
}
export function sourcePlan(plan,me,ref){assert.equal(plan.recipe,'tour');assert.deepEqual(plan.from,plan.to);assert.equal(plan.sights.length,3);
  const expected=ref.round(plan.from,ref.sights,3,2600);assert.equal(expected.length,3);
  for(let i=0;i<3;i++){const a=plan.sights[i],b=expected[i];assert.equal(a.name,b.name);assert(Math.hypot(a.x-b.x,a.y-b.y)<.003,'Source sight projection/order changed');}
  let d=0,at=plan.from;for(const p of [...plan.sights,plan.from]){d+=Math.hypot(p.x-at.x,p.y-at.y);at=p;}
  assert.equal(plan.pay,950);assert.equal(plan.bonus,200);
  assert.equal(plan.pickup_limit,Math.round(90+Math.hypot(me[0]-plan.from.x,me[1]-plan.from.y)*1.3/5));
  assert.equal(plan.dropoff_limit,Math.round(180+d*1.3/5));return d;
}
export function payout(s,before,plan,ratios){assert.equal(ratios.length,2);assert(ratios.every(x=>finite(x)&&x>=0&&x<=1));
  const paid=Math.round(plan.pay+plan.bonus*(ratios[0]+ratios[1])/2),expected={...before.progress,
    tour_done:before.progress.tour_done+1,earned:before.progress.earned+paid,
    taxis:normalize(before.projection.taxis+3),couriers:normalize(before.projection.couriers-1.5),pubs:before.projection.pubs,money:before.money+paid};
  assertPersisted(s,expected);assert(s.taxi_mission.progress.dirty);return{paid,ratios,expected};
}
// Follow only the same authored polyline's local6m lookahead. Junction curves
// can contain a tiny backwards cusp; a single segment's t may never reach .98
// even while ordinary pursuit is moving along the following source segments.
// This advances external driver bookkeeping, never a body or Source job gate.
export function routeProgress(s,way,segment){
  assert(Number.isInteger(segment)&&segment>0&&segment<way.points.length);
  const c=s.game.car,frontier=way.stations[segment]+6;let best=null,fallback;
  for(let i=segment,n=0;i<way.points.length&&way.stations[i-1]<=frontier&&n<64;i++,n++){
    const a=way.points[i-1],b=way.points[i],dx=b[0]-a[0],dy=b[1]-a[1],den=dx*dx+dy*dy;if(den===0)continue;
    const t=Math.max(0,Math.min(1,((c.x-a[0])*dx+(c.y-a[1])*dy)/den));
    const station=way.stations[i-1]+t*(way.stations[i]-way.stations[i-1]),cross_track=Math.hypot(c.x-a[0]-dx*t,c.y-a[1]-dy*t);
    const at={segment:i,station,cross_track,corridor:cross_track<=7};fallback??=at;
    if(i>segment&&station>frontier)continue;
    if(at.corridor&&(!best||cross_track<best.cross_track||cross_track===best.cross_track&&station>=best.station))best=at;
  }
  assert(best||fallback,'actual Tour path has no nonzero local segment');return best??fallback;
}
async function driveLeg({call,step,mark,recordRoute,onStep},{stage,run,approach=null}){
  let s=await call({op:'status'}),m=mission(s),way,cursor,segment=1,direction=0,stopping=false,steps=0,queries=0,best=0,stalled=0;
  const body=originalHatch(s),until=Date.now()+180000,rows=[],wait={polls:0,steps:0,wall_ms:0};
  const complete=()=>{m=mission(s);return m.state!=='on'||m.run!==run||m.step!==stage;};
  const goal=()=>{const p=mission(s).target;assert(p?.length===2&&p.every(finite),'actual current step.at absent');return p;};
  const guard=()=>{assert(Date.now()<until&&steps<36000,'bounded Tour ordinary approach exhausted');assert.equal(originalHatch(s),body);assert(!s.game.paused);assert(!complete(),'actual Tour ended before requested step');};
  async function advance(input,count){const before=s;s=await step(input,count);steps+=count;onStep(before,s,count);}
  try{while(!complete()){
    guard();const p=goal(),d=gap(s,p),pass=stage>=2&&stage<=4,precision=d<(pass?110:200);
    if(approach!==null&&d<=approach){for(let n=0;n<240&&speed(s)>.1&&!complete();n++)await advance({handbrake:true},1);break;}
    if(d<(pass?89:stage===1?8:13)){await advance({handbrake:true},1);continue;}
    if(!way||s.navigation.revision!==way.revision||Math.hypot(way.goal[0]-p[0],way.goal[1]-p[1])>3){
      const began=Date.now();try{while(routeReadiness(s,goal())==='pending'&&!complete()){
        guard();assert(wait.polls<1200&&wait.steps<7200&&wait.wall_ms+Date.now()-began<60000,'Tour real metadata wait exhausted');
        const count=precision?1:6;wait.polls++;wait.steps+=count;await advance({handbrake:true},count);await sleep(10);s=await call({op:'status'});
      }}finally{wait.wall_ms+=Date.now()-began;}
      if(complete())break;assert(queries<256,'Tour actual directions query bound');
      const target=goal(),clock=s.progress.clock;s=await call({op:'drive_route',x:target[0],y:target[1]});queries++;
      const stored=recordRoute(s.drive_route);rows.push({...routeSummary(s.drive_route),...stored});
      assert.equal(s.progress.clock,clock,'read-only route moved Source time');
      if(routeReadiness(s,goal())==='pending'){way=undefined;continue;}
      way=usableWay(s,target,approach!==null?approach-2:pass?88:stage===1?7:11);segment=1;
      const chosen=routeDirection(s,way.points),c=s.game.car,along=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);
      stopping=(direction!==0&&chosen!==direction&&speed(s)>.1)||chosen*along<-.1;direction=chosen;cursor=routeProgress(s,way,segment);segment=cursor.segment;best=cursor.station;stalled=0;
    }
    assert(segment<way.points.length,`actual road endpoint remains outside Source step (${gap(s,goal())}m); no off-road waypoint`);
    if(stopping){await advance({handbrake:true},1);stopping=speed(s)>.1;continue;}
    cursor=routeProgress(s,way,segment);segment=cursor.segment;
    const control=routeControl(s,segment,way.points,direction,d<30&&!pass);
    if(control.reached){segment++;continue;}
    const count=cruiseStepCount(s,way.points[segment],control.input,precision?1:6);
    await advance(control.input,count);cursor=routeProgress(s,way,segment);segment=cursor.segment;const at=cursor.station;
    if(at>best+.1){best=at;stalled=0;}else stalled+=count;
    assert(stalled<600,`ordinary Tour Physical approach obstructed: ${JSON.stringify({segment,best,stalled,cursor,point:[s.game.car.x,s.game.car.y],speed:speed(s)})}`);
  }
  mark(`tour-step-${stage}-route`,s);return{stage,approach,point:[s.game.car.x,s.game.car.y],steps,queries,wait,directions:rows};
  }finally{mark(`tour-step-${stage}-route-diagnostics`,{...s,courier_route:{stage,run,segment,best,stalled,cursor,steps,queries,last_way:way?{...routeSummary(way),points:way.points,stations:way.stations}:null}}); }
}
export async function observeTour({call,step,shot,mark,recordRoute,reviewTourist,index}){
  const ref=await reference(index);assert.equal(ref.sights.length,13,'this first ordinary Tour profile requires real full Praha');
  let s=await call({op:'status'}),m=mission(s);originalHatch(s);assert.equal(s.game.view,'third');assert.equal(m.state,'idle');assert.equal(m.progress.tour_done,0);
  assert(s.mission_places.sights_ready&&s.mission_places.sights===13,'complete actual Source sight owner unavailable');
  const before={money:s.progress.money,progress:structuredClone(m.progress),projection:structuredClone(projection(s))};
  const command=async action=>{const r=await call({op:'mission',action});assert.equal(r.mission_consumed,true,`ordinary ${action} refused`);return r;};
  s=await command('job');assert.equal(mission(s).id,'courier','Source no-needs turn0 changed');
  const me=[s.game.car.x,s.game.car.y];s=await command('another');m=mission(s);assert.equal(m.id,'tour');assert.equal(m.state,'offer');
  const plan=structuredClone(m.plan),distance=sourcePlan(plan,me,ref);mark('tour-source-offer',s);await shot('tour-offer','third');
  s=await command('job');m=mission(s);assert(m.state==='on'&&m.steps===6&&m.step===0&&m.dialog.active);const run=m.run;
  for(let line=1;line<=2;line++){const clock=s.progress.clock;s=await shot(`tour-brief-${line}`,'third');assert(s.progress.clock>clock&&!s.game.paused&&mission(s).dialog.active);s=await command('next');}
  assert(!mission(s).dialog.active);s=await step({},1);assert.equal(mission(s).step,1);
  const boundaries={passes:[]},ratios=[];
  const onStep=(a,b,count)=>{const x=mission(a),y=mission(b);
    if(!x.cargo&&y.cargo){assert.equal(count,1);assert.equal(y.cargo,'Foreground');assert.equal(originalHatch(b),originalHatch(a));assert(x.run===run&&x.step===1&&y.step===2);
      ratios.push(Math.max(0,(x.left-1/60)/plan.pickup_limit));boundaries.pickup={clock:b.progress.clock,key:y.cargo,person:x.passenger.pickup_person,passenger:y.passenger};}
    if(x.step>=2&&x.step<=4&&y.step!==x.step){assert.equal(count,1);assert.equal(x.cargo,'Foreground');const p=plan.sights[x.step-2],d=Math.hypot(y.me[0]-p.x,y.me[1]-p.y);assert(d<90);assert.equal(x.left,null);boundaries.passes.push({ordinal:x.step-1,name:p.name,clock:b.progress.clock,point:y.me,gap:d,key:x.cargo});}
    if(y.progress.tour_done===before.progress.tour_done+1&&x.progress.tour_done===before.progress.tour_done){assert.equal(count,1);assert(x.step===5&&x.cargo==='Foreground');
      ratios.push(Math.max(0,(x.left-1/60)/plan.dropoff_limit));const old=new Set(a.crowd.state.poses.map(p=>key(p.id))),fresh=b.crowd.state.poses.filter(p=>!old.has(key(p.id))&&gap(b,[p.x,p.y])<3);
      assert.equal(y.passenger.retired,1);assert([1,2].includes(y.passenger.spawned));
      if(y.passenger.spawned===2){assert.equal(fresh.length,1);assert.equal(fresh[0].state,'flee');assert.notEqual(key(fresh[0].id),key(boundaries.waiter.id));}
      const at=x.tour.meeting??[plan.from.x,plan.from.y];assert(Math.hypot(y.me[0]-at[0],y.me[1]-at[1])<=14&&y.car_speed<=1.2);
      boundaries.dropoff={clock:b.progress.clock,point:[b.game.car.x,b.game.car.y],meeting:at,person:fresh[0]??null,branch:y.passenger.spawned===2?'actual-new-source-person':'source-both-sides-blocked'};
    }
  };
  const context={call,step,mark,recordRoute,onStep};
  const visibility=await driveLeg(context,{stage:1,run,approach:18});s=await call({op:'status'});m=mission(s);
  assert(m.passenger.pickup_person&&m.state==='on'&&m.step===1);const who=s.crowd.state.poses.find(p=>key(p.id)===key(m.passenger.pickup_person));assert(who&&!who.held&&who.state==='flee');boundaries.waiter=structuredClone(who);
  const review=await reviewTourist(who,{guard:v=>{const q=mission(v);assert(q.id==='tour'&&q.state==='on'&&q.run===run&&q.step===1);}});
  await call({op:'view',view:'third'});const pickup=await driveLeg(context,{stage:1,run});assert(boundaries.pickup);
  s=await call({op:'status'});assert(!s.crowd.state.poses.some(p=>key(p.id)===key(who.id)),'retired waiter remains live');
  const passes=[];for(let stage=2;stage<=4;stage++)passes.push(await driveLeg(context,{stage,run}));assert.equal(boundaries.passes.length,3);
  const returned=await driveLeg(context,{stage:5,run});assert(boundaries.dropoff);
  s=await call({op:'status'});const reward=payout(s,before,plan,ratios);mark('tour-source-payout',s);await shot('tour-paid-third','third');await shot('tour-paid-top','overhead');
  return {completed:true,run,plan,distance,before,visibility,review,pickup,passes,returned,boundaries,...reward,dropoff_visual_coverage:!!boundaries.dropoff.person};
}
export async function selfTest(){const m={state:'idle',id:null,plan:null,cargo:null,epoch:1,sequence:2,fault:null,last_error:null,awaiting_receipt:false,dialog:{active:false},passenger:{reserved:false},progress:{done:0,courier_done:0,tour_done:1,failed:0,earned:1050}};
  const s={pause_menu:{scene_epoch:1},progress:{money:11050},taxi_mission:{requested:true,available:true,ready:true,unavailable:null,runtime:m,progress:{...m.progress,sequence:2,dirty:true,taxis:3,couriers:-1,pubs:0}}};
  const proof=payout(s,{money:10000,progress:{done:0,courier_done:0,tour_done:0,failed:0,earned:0},projection:{taxis:0,couriers:0,pubs:0}},{pay:950,bonus:200},[.5,.5]);assert.equal(proof.paid,1050);
  assertSaved({money:11050,jobs:{done:{tour:1},failed:0,earned:1050},rep:{taxis:3,couriers:-1}},proof.expected);
  const bad=structuredClone(s);bad.taxi_mission.progress.couriers=-2;assert.throws(()=>assertPersisted(bad,proof.expected));
  const ref=await reference({bbox_wgs84:[14.2244,49.9419,14.7068,50.1774]});assert.equal(ref.sights.length,13);
  // Actual matched105-point Rudolfinum route from failed1796143276763-19344,
  // source stations199.735..209.116. Pure observer query; no actor injection.
  const points=[[-3600.8419339853,3127.861022550239],[-3600.810246047495,3128.41682915581],[-3600.931003146533,3128.4721899821475],[-3601.2042052824127,3128.027105029253],[-3600.66,3129.11],[-3597.5342014681833,3135.3251658453137]];
  const stations=[0];for(let i=1;i<points.length;i++)stations.push(stations[i-1]+Math.hypot(points[i][0]-points[i-1][0],points[i][1]-points[i-1][1]));
  const way={points,stations},at=p=>({game:{car:{x:p[0],y:p[1]}}});
  const next=routeProgress(at(points[4]),way,3);assert.equal(next.segment,5);assert.equal(next.station,stations[4]);
  const outside=routeProgress(at([-3570,3129]),way,3);assert.equal(outside.segment,3);assert.equal(outside.corridor,false,'distant/parallel lane must not advance cursor');
  const final=routeProgress(at(points.at(-1)),way,points.length-1);assert.equal(final.segment,points.length-1,'final endpoint is still ordinary pursuit/Source territory');
  const tooFar=routeProgress(at([-3586.67587887842,3160.5220634492985]),way,3);assert.equal(tooFar.segment,3,'cannot jump34m from a stale cusp cursor');
}
