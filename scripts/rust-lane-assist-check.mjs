// Ordinary W+Shift/A/D inputs. Native Source assistance, not this observer, steers.
import assert from 'node:assert/strict';
import {readFileSync,statSync} from 'node:fs';
import {join} from 'node:path';
import {createHash} from 'node:crypto';
import {nearestFrontDoor,originalCarGap} from './rust-courier-smoke.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {originalHatch,routeControl} from './rust-courier-route.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {alignOrdinary,incomingCursor} from './rust-metro-check.mjs';
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy),clamp=n=>Math.max(-.5,Math.min(.5,n));
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function sourceLane(data){const file=join(data,'tiles/52_61.json');assert(statSync(file).size<=512*1024);const raw=readFileSync(file),tile=JSON.parse(raw);
  assert(tile.i===52&&tile.j===61);const rows=tile.drive.filter(e=>e.id==='25674673>25674684>0');assert.equal(rows.length,1);
  const edge=rows[0];assert(edge.oneway&&edge.pts.length>=2&&edge.pts.length<=8192&&edge.pts.every(p=>p.length===2&&p.every(Number.isFinite)));
  return{file:'tiles/52_61.json',sha256:createHash('sha256').update(raw).digest('hex'),edge};}
export function assist(s,input){const a=s.lane_assist;assert(a?.profile==='source_physical_lane_assist');assert.equal(a.satnav_preference,false);assert.equal(a.body,s.player_vehicle.key);
  assert(a.active&&a.hold===null&&a.edge&&a.output,'actual Source lane was not acquired');const r=a.controls;assert.equal(r.body,a.body);
  assert.equal(r.requested.run,true);assert.equal(r.requested.throttle,input.throttle??0);assert.equal(r.requested.steer,input.steer??0);assert.equal(r.requested.handbrake,input.handbrake??false);
  assert.equal(r.filtered.throttle,r.requested.throttle);assert.equal(r.filtered.handbrake,r.requested.handbrake);assert.equal(r.filtered.run,true);
  assert.equal(r.filtered.aim,null);assert.equal(r.filtered.steer,a.output.steer);assert.equal(r.filtered.cap,a.output.limit_kmh/3.6);
  assert(Number.isFinite(a.output.steer)&&Math.abs(a.output.steer)<=1&&a.output.cap===r.filtered.cap&&a.output.work<=100000&&a.output.candidates<=4096&&a.output.transitions<=64);
  assert(a.retained_bytes>0&&a.retained_bytes<8192);return a;
}
export async function observeLaneAssist(c,{data}){const {call,step,mark,shot,recover,recordRoute,recordWalkRoute}=c;let s=await call({op:'status'});const money=s.progress.money,source=sourceLane(data),goal=source.edge.pts.at(-1),rows=[];
  const door=nearestFrontDoor(s);await walkSourceRoute(c,{goal:door,label:'assist-original-door',endpointGap:1.5,arrived:v=>Math.hypot(v.game.walker.x-door[0],v.game.walker.y-door[1])<.45,guard:v=>assert(!v.game.driving)});
  s=await call({op:'status'});assert(originalCarGap(s)<=1.8);s=await call({op:'interact'});for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);const body=originalHatch(s);
  let queries=0;async function query(){const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});assert.equal(s.progress.clock,clock);const way=usableWay(s,goal,10);recordRoute(s.drive_route);queries++;return way;}
  let way=await query();const p=source.edge.pts,heading=Math.atan2(p[1][1]-p[0][1],p[1][0]-p[0][0]);
  if(Math.abs(wrap(heading-s.game.car.h))>Math.PI/2){({s}=await alignOrdinary(s,heading,p[0],{advance:step,mark,ordinal:'assist'}));way=await query();}
  const start=[s.game.car.x,s.game.car.y];let steps=0;
  // Only ordinary manual steering while Source's real local acquisition refuses.
  // No road-to-body connector, pose, heading, edge or readiness is injected.
  while(!s.lane_assist?.active&&steps<1800){if(s.navigation.revision!==way.revision)way=await query();const at=incomingCursor(s,way),control=routeControl(s,at.segment,way.points,1,true);
    assert(!control.reached,'actual initial road ended before assist acquisition');s=await step({...control.input,run:true},1);steps++;originalHatch(s);assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])<30,'assist acquisition left its bounded actual approach');}
  assert(s.lane_assist?.active,`Source acquisition unavailable ${JSON.stringify(s.lane_assist)}`);assert.equal(s.lane_assist.edge.id,source.edge.id,'a different initial Source lane was acquired');
  const initial=s.lane_assist.edge;let input={run:true,steer:1,handbrake:true};s=await step(input,1);assert.equal(assist(s,input).output.intent,1);mark('assist-source-left-latched',s);
  await shot('assist-active-third','third',{run:true});await shot('assist-active-eye','eye',{run:true});await shot('assist-active-top','overhead',{run:true});
  s=await call({op:'status'});const began=Date.now();let next=null,transition=null,best=[s.game.car.x,s.game.car.y],stalled=0;
  for(let n=0;n<7200;n++){assert(Date.now()-began<120000,'bounded ordinary assisted junction');input={run:true,throttle:clamp((3-speed(s))*.8)};s=await step(input,1);steps++;assert.equal(originalHatch(s),body);assert(!s.game.paused&&s.ground_ready&&!s.blocked);const a=assist(s,input);
    if(n%30===0){if(rows.length===96)rows.shift();rows.push({steps,point:[s.game.car.x,s.game.car.y],speed:speed(s),edge:a.edge,next:a.next,output:a.output,input});}
    if(Math.hypot(s.game.car.x-best[0],s.game.car.y-best[1])>.1){best=[s.game.car.x,s.game.car.y];stalled=0;}else stalled++;assert(stalled<600,'ordinary assisted car obstructed');
    if(a.edge.serial===initial.serial){assert.equal(a.output.intent,1,'ordinary A release lost the Source junction intent');if(a.next){next??=a.next;assert.equal(a.next.serial,next.serial,'Source junction choice changed without new player intent');}}
    else {assert(next&&a.edge.serial===next.serial,'assistance did not take its real retained junction');assert.equal(a.output.intent,0);transition={edge:a.edge,point:[s.game.car.x,s.game.car.y],steps};break;}
  }
  assert(transition,'no actual Source edge handover observed');mark('assist-real-junction',{...s,lane_approach:{source,initial,next,transition,rows,queries,steps}});
  for(let n=0;n<180;n++)s=await step({run:true,handbrake:true},1);assert(speed(s)<.1,'ordinary assisted Hatch did not stop');s=await recover(s);assist(s,{run:true,handbrake:true});
  input={steer:.17,handbrake:true};s=await step(input,1);const released=s.lane_assist;assert(!released.active&&released.body===null&&released.retained_bytes===0);assert.equal(released.controls.filtered.steer,.17);assert.equal(released.controls.filtered.cap,null);mark('assist-manual-release',s);
  s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(!s.game.driving&&!s.game.boarding.play);assert.equal(s.progress.money,money);await shot('assist-source-foot-eye','eye');
  return{completed:true,expected_money:money,source,body,initial,next,transition,queries,steps,rows,collisions:s.game.collisions,damage:s.game.car.damage};
}
export function selfTest(data){const s=sourceLane(data);assert(s.edge.pts.at(-1)[1]<s.edge.pts[0][1]);assert.equal(s.edge.name,'Zborovská');return s;}
