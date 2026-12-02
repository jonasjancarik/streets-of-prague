// Actual patrol/crime/arrest observer. Only ordinary player input is submitted.
import assert from 'node:assert/strict';
import {nearestFrontDoor,originalCarGap} from './rust-courier-smoke.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {originalHatch} from './rust-courier-route.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {incomingCursor,alignOrdinary} from './rust-metro-check.mjs';
import {routeProgress} from './rust-tour-check.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
export function police(s){const p=s.police;assert(p?.requested&&p.initialized&&p.assets_ready&&p.gpu_ready,'actual police resources unavailable');
  assert.equal(p.error,null);assert.equal(p.gpu_error,null);assert.equal(p.runtime?.profile,'native_known_one_star_police');assert.equal(p.runtime.fault,null);assert.equal(p.arrest.fault,null);
  assert(p.runtime.stars<=1,'this profile cannot qualify higher-star consumers');return p;}
export function pinned(s,id){const p=police(s),rows=[...p.runtime.patrols,...p.runtime.cars],found=rows.filter(c=>key(c.id)===key(id));
  assert.equal(found.length,1,'pinned actual patrol retired, duplicated or changed owner');return found[0];}
// Source speeding checks sees(...,60): full dim leaves27m; rear cap30m.
// A24m route endpoint allowance leaves room for the existing2m pursuit stop.
// It is only an approach certificate. The retained real Notice remains required.
export function observationWay(s,goal){return usableWay(s,goal,24);}
// Additions cannot revoke these actual graph edges. A real receipt retirement
// advances retired_revision; old binaries conservatively use global revision.
export function routeOwnership(s){return s.navigation.retired_revision??s.navigation.revision;}
// A nonzero Source steering velocity with unchanged real XY is a static-axis
// refusal, not arrest progress. This never changes the Source reach/grip rule.
export function officerTrap(s,id,previous,count){
  const o=s.police?.runtime?.officers.find(o=>key(o.id)===key(id));
  if(!o||s.police.arrest.active||o.held||o.down>0||o.grip>0||o.out>0||speed(s)>.1||Math.hypot(...o.velocity)<.5||Math.hypot(o.point[0]-s.game.car.x,o.point[1]-s.game.car.y)>8)return null;
  const point=o.point,car=[s.game.car.x,s.game.car.y];
  const same=previous&&Math.hypot(point[0]-previous.point[0],point[1]-previous.point[1])<.12&&Math.hypot(car[0]-previous.car[0],car[1]-previous.car[1])<.12;
  return{point:same?previous.point:[...point],car:same?previous.car:car,ticks:same?previous.ticks+count:0};
}
async function repositionForOfficer(c,s,{body,officer,goal}){
  const {call,step,mark,recordRoute}=c,rows=[],routes=[],start=[s.game.car.x,s.game.car.y],collisions=s.game.collisions,damage=s.game.car.damage;
  let way=null,ownership=null,segment=1,ticks=0,stalled=0,best=[...start];
  try{while(!s.police.arrest.active){
    assert(ticks<1200,'bounded ordinary officer reposition exhausted');
    assert.equal(originalHatch(s),body);assert(s.police.runtime.officers.some(o=>key(o.id)===key(officer)),'same officer lease was lost during reposition');
    assert(s.ground_ready&&Number.isFinite(s.game.car_support.gz),'reposition actual support unavailable');assert.equal(s.police.runtime.hold,null);
    assert(s.game.car.damage-damage<=8&&s.game.collisions-collisions<=120,'ordinary reposition contact bound exceeded');
    if(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])>=8)break;
    if(!way||ownership!==routeOwnership(s)){
      const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});assert.equal(s.progress.clock,clock);
      routes.push(recordRoute(s.drive_route));assert(routes.length<=12,'reposition metadata/query bound');
      if(['missing','unready'].includes(s.drive_route?.state)){assert(!s.route_navigation?.error,'reposition real metadata refused');s=await step({handbrake:true},6);ticks+=6;await sleep(10);continue;}
      way=observationWay(s,goal);ownership=routeOwnership(s);segment=incomingCursor(s,way).segment;
    }
    const cursor=routeProgress(s,way,segment);segment=cursor.segment;assert(cursor.cross_track<18,'ordinary reposition left real road corridor');
    const control=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:1.2,turnSpeed:.7,arrival:1,earlyCornerBrake:true});
    if(control.reached){segment++;if(segment>=way.points.length)break;continue;}
    s=await step(control.input,1);ticks++;
    if(Math.hypot(s.game.car.x-best[0],s.game.car.y-best[1])>.1){best=[s.game.car.x,s.game.car.y];stalled=0;}else stalled++;
    assert(stalled<300,'ordinary officer reposition obstructed');
    if(ticks%15===0){if(rows.length===64)rows.shift();rows.push({ticks,point:best,speed:speed(s),input:control.input,cursor,officer:s.police.runtime.officers.find(o=>key(o.id)===key(officer))?.point,collisions:s.game.collisions,damage:s.game.car.damage});}
  }
  while(!s.police.arrest.active&&speed(s)>.1){assert(ticks<1500,'ordinary reposition braking bound');s=await step({handbrake:true},1);ticks++;}
  return{s,ticks};
  }finally{mark('police-ordinary-reposition',{...s,police_reposition:{officer,goal,start,ticks,routes,rows,collisions_before:collisions,damage_before:damage}});}
}
export async function observePolice(c){const {call,step,mark,shot,recover,recordRoute}=c;let s=await call({op:'status'});const money=s.progress.money;
  const door=nearestFrontDoor(s);await walkSourceRoute(c,{goal:door,label:'police-original-door',endpointGap:1.5,arrived:v=>Math.hypot(v.game.walker.x-door[0],v.game.walker.y-door[1])<.45,guard:v=>assert(!v.game.driving)});
  s=await call({op:'status'});assert(originalCarGap(s)<=1.8);s=await call({op:'interact'});for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);const body=originalHatch(s);
  let wait=0;const until=Date.now()+60000;while(!s.police?.initialized||!s.police.gpu_ready||!s.police.runtime.patrols.length){assert(Date.now()<until&&wait<3600,`genuine patrol admission unavailable: ${JSON.stringify(s.police)}`);assert(!s.police.error&&!s.police.gpu_error);s=await step({handbrake:true},6);wait+=6;await sleep(10);}
  const first=structuredClone(police(s).runtime.patrols[0]),id=first.id,rows=[],routes=[];assert(Number.isSafeInteger(id.slot)&&Number.isSafeInteger(id.generation));mark('police-natural-patrol-pinned',s);
  let way,wayOwnership=null,segment=1,goal=null,queries=0,steps=0,stalled=0,best=[s.game.car.x,s.game.car.y],aligned=false;
  const chaseUntil=Date.now()+180000;
  try{while(police(s).runtime.stars===0){assert(Date.now()<chaseUntil&&steps<18000,'bounded genuine crime approach exhausted');assert.equal(originalHatch(s),body);const target=pinned(s,id),at=[target.x,target.y];
    if(!way||wayOwnership!==routeOwnership(s)||Math.hypot(at[0]-goal[0],at[1]-goal[1])>25||segment===way.points.length){
      assert(queries<256,'bounded moving-patrol directions exhausted');goal=at;const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});assert.equal(s.progress.clock,clock);queries++;routes.push(recordRoute(s.drive_route));
      if(['missing','unready'].includes(s.drive_route?.state)){assert(!s.route_navigation?.error,'real metadata union refused');s=await step({handbrake:true},6);steps+=6;await sleep(10);way=null;continue;}
      way=observationWay(s,goal);wayOwnership=routeOwnership(s);segment=incomingCursor(s,way).segment;
      if(!aligned){const a=way.points[segment-1],b=way.points[segment],h=Math.atan2(b[1]-a[1],b[0]-a[0]);if(Math.abs(wrap(h-s.game.car.h))>Math.PI/2){({s}=await alignOrdinary(s,h,a,{advance:step,mark,ordinal:'police'}));way=null;aligned=true;continue;}aligned=true;}
    }
    const cursor=routeProgress(s,way,segment);segment=cursor.segment;assert(cursor.cross_track<18,'ordinary police approach left actual road corridor');
    const control=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:22,turnSpeed:4,arrival:2,earlyCornerBrake:true});if(control.reached){segment++;continue;}
    const near=Math.hypot(s.game.car.x-at[0],s.game.car.y-at[1])<100,count=cruiseStepCount(s,way.points[segment],control.input,near?1:6);
    s=await step(control.input,count);steps+=count;if(Math.hypot(s.game.car.x-best[0],s.game.car.y-best[1])>.1){best=[s.game.car.x,s.game.car.y];stalled=0;}else stalled+=count;
    assert(stalled<600,'ordinary police approach obstructed');if(rows.length===96)rows.shift();if(steps%30<count)rows.push({steps,point:[s.game.car.x,s.game.car.y],speed:speed(s),input:control.input,target:at,cursor,notice:s.police.runtime.last_notice});
  }}finally{mark('police-crime-approach-summary',{...s,police_approach:{id,first,body,queries,steps,routes,rows}});}
  const notice=structuredClone(police(s).runtime.last_notice);assert(notice&&notice.sequence>0&&notice.stamp!==null&&notice.heat>=1,'no actual ordered crime/speeding producer receipt');mark('police-actual-crime',s);
  // Remaining inside the genuine car is required for Source kept/confiscation.
  // Arresting on foot must never confiscate a separately parked original.
  let stopped=0;while(!s.police.arrest.active&&speed(s)>.1&&stopped<600){s=await step({handbrake:true},1);stopped++;}assert(speed(s)<.1||s.police.arrest.active,'ordinary Hatch did not stop');
  let elapsed=0,recovered=false,officer=null,trap=null,reposition=null;const phases=[];const arrestUntil=Date.now()+150000;
  while(s.police.arrest.busted===0||s.police.arrest.active){assert(Date.now()<arrestUntil&&elapsed<10800,'real officer/arrest arrival did not complete');const p=police(s);
    if(p.runtime.officers.length&&!officer){officer=structuredClone(p.runtime.officers[0]);assert.deepEqual(officer.look,{hex:[0x1f3a68,0x1a2438,0xe3b99a,0x15233f],sleeves:true});await shot('police-officer-third','third');await shot('police-officer-top','overhead');s=await call({op:'status'});}
    if(p.arrest.active&&!recovered){assert(p.arrest.kept!==null,'occupied arrest did not retain the actual body');s=await recover(s);recovered=true;}
    if(phases.at(-1)?.phase!==s.police.arrest.phase){phases.push({phase:s.police.arrest.phase,clock:s.progress.clock,point:[s.game.walker.x,s.game.walker.y],kept:s.police.arrest.kept});mark(`police-arrest-${s.police.arrest.phase??'arrival'}`,s);}
    const count=s.police.arrest.active?1:6;
    if(officer&&!s.police.arrest.active){trap=officerTrap(s,officer.id,trap,count);if(trap?.ticks>=300){assert(!reposition,'same static officer trap persists after one ordinary reposition');mark('police-sustained-static-trap',{...s,police_trap:trap});reposition=await repositionForOfficer(c,s,{body,officer:officer.id,goal:notice.point});s=reposition.s;elapsed+=reposition.ticks;trap=null;continue;}}
    s=await step({handbrake:true},count);elapsed+=count;
  }
  const end=police(s);assert(officer&&recovered,'actual officer/recovery path was not observed');assert.equal(end.arrest.busted,1);assert(end.arrest.last_jump>=10800&&end.arrest.last_jump<28800);assert.equal(end.runtime.heat,0);assert(!s.game.driving&&!s.game.boarding.play);assert.equal(end.body_presence.original,false,'same-lifetime actual kept Original was not retired');assert.equal(end.body_presence.current,false);assert.equal(s.progress.money,money,'unconnected inspector fine was invented');
  assert(Math.hypot(s.game.walker.x-end.arrest.cell[0],s.game.walker.y-end.arrest.cell[1])<150,'arrival did not use the actual supported Source cell');await shot('police-cell-third','third');await shot('police-cell-eye','eye');await shot('police-cell-top','overhead');
  return{completed:true,expected_money:money,body,patrol:first,notice,officer,phases,source_time_jump:end.arrest.last_jump,wait,approach_steps:steps,stopped,arrest_steps:elapsed,reposition:reposition&&{steps:reposition.ticks},collisions:s.game.collisions,damage:s.game.car.damage,escape_qualified:false,audio_output_checked:false};
}
export function selfTest(){
  const trapped={game:{car:{x:-4401.774401925359,y:1408.911441698038,vx:0,vy:0}},police:{arrest:{active:false},runtime:{officers:[{id:{slot:41,generation:1},point:[-4404.172524533875,1406.5229795659939],velocity:[3.7140173418047167,-3.7673614110987295],held:false,down:0,grip:0,out:0}]}}};
  let t=officerTrap(trapped,{slot:41,generation:1},null,6);for(let n=0;n<50;n++)t=officerTrap(trapped,{slot:41,generation:1},t,6);assert.equal(t.ticks,300);assert.equal(officerTrap(trapped,{slot:41,generation:2},t,6),null);
  const moving=structuredClone(trapped);moving.police.runtime.officers[0].point[0]+=.2;assert.equal(officerTrap(moving,{slot:41,generation:1},t,6).ticks,0);moving.police.runtime.officers[0].held=true;assert.equal(officerTrap(moving,{slot:41,generation:1},t,6),null);
  assert.equal(routeOwnership({navigation:{revision:32,retired_revision:25}}),25);assert.equal(routeOwnership({navigation:{revision:32}}),32);const id={slot:4,generation:2};const s={police:{requested:true,initialized:true,assets_ready:true,gpu_ready:true,error:null,gpu_error:null,runtime:{profile:'native_known_one_star_police',fault:null,stars:1,patrols:[{id}],cars:[]},arrest:{fault:null}}};const from=[-4180.5638246811095,1950.507127638516,-1.5284817172003458],goal=[-4314.84377204589,1909.6211624427747];
  // The actual failed drive-12, unchanged (14 points, two real edge IDs).
  const w={"edges":[{"bridge":false,"id":"25674993>25674997>0","level":null,"serial":44,"speed":9,"tunnel":false},{"bridge":false,"id":"25674997>25674996>0","level":null,"serial":38,"speed":9,"tunnel":false}],"from":[-4180.5638246811095,1950.507127638516,-1.5284817172003458],"gap":11.24188744525047,"goal":[-4314.84377204589,1909.6211624427747],"length":137.56407740628563,"levels":[0,0,0,0,0,0,0,0,0,0,0,0,0,0],"points":[[-4180.563325734042,1950.5071483982524],[-4180.35,1945.38],[-4180.309722032976,1944.2951800881453],[-4180.355362497693,1942.6308269471358],[-4180.622144908331,1941.1353575681808],[-4181.110069264891,1939.8087719512798],[-4181.819135567372,1938.6510700964327],[-4182.7493438157735,1937.6622520036399],[-4183.900694010097,1936.842317672901],[-4185.273186150342,1936.1912671042162],[-4186.866820236508,1935.7091002975856],[-4187.42,1935.58],[-4293.85,1912.46],[-4303.76,1911.5]],"reached":true,"revision":35,"state":"ready","stations":[0,5.131584410930575,6.2171517998034,7.882130607478704,9.40120977527021,10.814680530783827,12.172269793422032,13.529859056059784,14.943329811573841,16.462408979365172,18.127387787040334,18.69543244864181,127.60768749829202,137.56407740628563],"turns":[{"at":6.2171517998034,"kind":"right","onto":"Pavla Švandy ze Semčic"}]};
  const route={drive_route:w,navigation:{revision:35},game:{car:{x:from[0],y:from[1],h:from[2]},car_support:{level:0}}};
  assert.equal(observationWay(route,goal),w);assert.throws(()=>usableWay(route,goal,10));assert.throws(()=>observationWay({...route,drive_route:{...w,gap:24.001}},goal));assert.throws(()=>observationWay({...route,drive_route:{...w,reached:false}},goal));
  assert.equal(pinned(s,id).id,id);assert.throws(()=>pinned(s,{slot:4,generation:3}));assert.throws(()=>pinned({...s,police:{...s.police,runtime:{...s.police.runtime,cars:[{id}]}}},id));}
