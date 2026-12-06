// Actual patrol/crime/arrest observer. Only ordinary player input is submitted.
import assert from 'node:assert/strict';
import {originalDentsProof} from './rust-police-owned.mjs';
import {nearestFrontDoor,originalCarGap} from './rust-courier-smoke.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {originalHatch} from './rust-courier-route.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {incomingCursor,incomingDirection,alignOrdinary} from './rust-metro-check.mjs';
import {routeProgress} from './rust-tour-check.mjs';
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
// Read the same Source ordinal and full lease used by policy and skin bounds.
// Draw ownership is checked only on a fresh capture, never a stale UI frame.
export function policeUniforms(s,draw=false){
  const p=s.police;if(!p?.initialized||!p.gpu_ready)return[];
  const officers=p.runtime.officers,roles=p.render.officer_roles;
  assert.equal(roles.length,2,'both actual police donors must be prepared');
  const rows=officers.map(o=>{
    assert(Number.isSafeInteger(o.avatar_id)&&o.avatar_id>=0);
    assert.equal(o.uniform_role,o.avatar_id%2,'police role must follow Source avatarId, not City parity');
    return{id:o.id,avatar_id:o.avatar_id,role:o.uniform_role,drawn:false};
  });
  if(draw){
    let total=0;const ids=new Set();
    for(let role=0;role<2;role++){
      const full=p.runtime.profile==='source_police_full_primary_capacity';assert.equal(roles[role].capacity,full?1024:8);total+=roles[role].visible;
      const actual=full?p.full_source_officers?.ids?.[role]:roles[role].ids.slice(0,roles[role].visible);assert(Array.isArray(actual),'complete full-ID officer picture receipt missing');assert.equal(actual.length,roles[role].visible);
      for(const id of actual){
        assert(!ids.has(id),'officer drawn by duplicate role banks');ids.add(id);
        const row=rows.find(o=>o.id.generation*2**32+o.id.slot+3===id);
        assert(row,'drawn police lease is not a current officer');assert.equal(row.role,role);row.drawn=true;
      }
    }
    assert(total<=officers.length,'role banks invented officers beyond the real owner');if(p.runtime.profile!=='source_police_full_primary_capacity')assert(total<=8);
  }
  return rows;
}
export function police(s){const p=s.police;assert(p?.requested&&p.initialized&&p.assets_ready&&p.gpu_ready,'actual police resources unavailable');
  assert.equal(p.error,null);assert.equal(p.gpu_error,null);assert(['native_known_one_star_police','native_known_two_star_police','native_known_three_star_police','source_police_full_primary_capacity'].includes(p.runtime?.profile));assert.equal(p.runtime.fault,null);assert.equal(p.arrest.fault,null);
  assert(p.runtime.stars<=(p.runtime.max_supported_stars??1),'unsupported police response tier');return p;}
function pinnedOwner(s,id){const p=police(s),rows=[
  ...p.runtime.patrols.map(row=>({row,owner:'patrol'})),...p.runtime.cars.map(row=>({row,owner:'chase'})),
  ...(s.motion?.poses??[]).map(row=>({row,owner:'loose'}))
].filter(({row})=>key(row.id)===key(id));
  assert.equal(rows.length,1,'pinned actual police ID retired, duplicated or changed generation');
  const found=rows[0];if(found.owner==='loose'){assert.equal(found.row.class,'police','same ID cannot change vehicle class');assert.equal(found.row.loose,true);}
  return found;
}
export function pinned(s,id){const found=pinnedOwner(s,id);assert.notEqual(found.owner,'loose','loose police pin requires an actual Source handoff witness');return found.row;}
const liveryPaint={silver:'#c9ced2',city:'#e9ebe7'};
const linearHex=hex=>[1,3,5].map(i=>{const c=parseInt(hex.slice(i,i+2),16)/255;return c<=.04045?c/12.92:((c+.055)/1.055)**2.4;});
// A Source NPC may shunt a patrol into the same loose car without committing
// a player crime. Keep its exact identity and require the actual release event.
export function patrolPin(first,initialOwner='patrol'){
  assert(['patrol','chase'].includes(initialOwner));
  const id=structuredClone(first.id),body=structuredClone(first.key),handoffs=[];
  assert(Number.isSafeInteger(id.slot)&&id.slot>=0&&id.slot<=0xffffffff&&Number.isSafeInteger(id.generation)&&id.generation>0&&id.generation<=0xffffffff);
  assert(liveryPaint[body?.livery]&&typeof body.ram==='boolean','actual canonical police body key');
  let owner=initialOwner,registration=null;
  function read(s){
    const found=pinnedOwner(s,id),row=found.row;
    if(found.owner==='loose'){
      assert.equal(s.motion.fault,null,'actual loose police owner fault');
      const paint=linearHex(liveryPaint[body.livery]);assert(Array.isArray(row.paint)&&row.paint.length===4);
      assert(paint.every((v,i)=>Number.isFinite(row.paint[i])&&Math.abs(v-row.paint[i])<1e-6)&&row.paint[3]===1,'same police body livery');
    }else{assert.deepEqual(row.key,body,'same canonical police body key');}
    const plate=(s.police.render?.cars?.plates??[]).filter(p=>p&&key(p.id)===key(id));assert(plate.length<=1,'duplicate actual police registration owner');
    if(plate.length){const value=plate[0].registration;assert(Number.isInteger(value)&&value>=100000&&value<=999999);if(registration!==null)assert.equal(value,registration,'same police body registration changed');registration=value;}
    if(found.owner!==owner){
      assert(handoffs.length<8,'bounded actual patrol ownership changes');
      let witness;
      if(found.owner==='loose'){
        const nativeKey='City(CityActorId { slot: '+id.slot+', generation: '+id.generation+' })';
        witness=(s.motion?.events??[]).find(e=>(key(e.detached)===key(id)&&e.b===nativeKey&&e.kinematic_b===false||key(e.detached_source)===key(id)&&e.a===nativeKey&&e.kinematic_a===false)
          &&Number.isFinite(e.hit)&&e.hit>3.5&&Number.isFinite(e.mass)&&e.mass>0&&e.point?.length===2&&e.point.every(Number.isFinite));
        assert(witness,'same loose police requires its actual Source detachment contact');
      }else{
        assert.equal(owner,'patrol','unexpected police ownership return');assert.equal(found.owner,'chase');
        witness=(s.police.runtime.events??[]).find(e=>e.kind==='enlisted'&&key(e.car)===key(id));
        assert(witness,'same chase police requires actual Source enlistment');
      }
      handoffs.push({from:owner,to:found.owner,id,body,witness:structuredClone(witness),stamp:s.police.runtime.stamp});owner=found.owner;
    }
    return row;
  }
  return {read,handoffs,id,body,get owner(){return owner;},get police_registration(){return registration??'not_exposed_by_native_status';}};
}
// Read-only evidence on the existing ordinary police route; no actor selection,
// movement, time or RNG is changed to manufacture a finite police encounter.
export function finitePoliceProof(){
  const seen=new Map();
  function read(s){
    if(!s.physics?.r2_requested)return;
    const r=s.physics.r2;if(!r?.active)return;
    const rows=r.nearby_four_wheel.filter(p=>p.class==='police'),stamp=s.police?.runtime?.r2_motion;
    for(const id of s.police?.runtime?.response_setup?.block?.cars??[])blocks.add(`${s.physics.epoch}/${key(id)}`);
    assert.equal(new Set(rows.map(p=>key(p.id))).size,rows.length,'duplicate finite police full ID');
    for(const row of rows){
      const m=row.readback,k=key(row.id),scope=`${m?.owner}/${k}`;assert.equal(m?.kind,'police');assert(m.mass===1500||m.mass===2400&&blocks.has(scope),'police mass lacks same-ID Source block owner');assert.equal(m.wheel_count,4);
      assert.equal(m.owner,s.physics.epoch);assert.equal(m.sequence,s.physics.scene.steps);
      assert([m.model,m.linear_velocity,m.angular_velocity,m.wheel_rotation,m.wheel_steering,m.suspension_length].every(a=>Array.isArray(a)&&a.flat().every(Number.isFinite)));
      assert.equal(m.wheel_rotation.length,4);assert.equal(m.wheel_contact.length,4);assert(!r.proxies.some(p=>key(p.key?.Car)===k),'finite police also has a legacy proxy');
      if(!seen.has(scope)){assert(seen.size<16,'bounded actual finite police evidence');seen.set(scope,{id:row.id,owner:m.owner,first_sequence:m.sequence,first_body:row.body_handle,ai:false,drawn:false,registration:null});}
      const proof=seen.get(scope);proof.last_sequence=m.sequence;
      if(stamp?.owner===m.owner&&stamp.sequence===m.sequence&&stamp.ids.some(id=>id&&key(id)===k)){
        const ai=stamp.next_controls.filter(v=>key(v.id)===k);assert(ai.length<=1);if(ai.length){assert.equal(ai[0].legacy_solver,false,'Source AI kept a second live solver');proof.ai=true;}
      }
      // Traffic owns a real patrol before enlistment into Chase. Its same-ID
      // external wheel stamp is the sole-solver witness for that phase.
      const traffic=(s.traffic?.poses??[]).filter(p=>key(p.id)===k);
      if(traffic.length){
        assert.equal(traffic.length,1);const p=traffic[0],w=p.wheel_picture;
        if(p.class==='police'&&p.loose===false&&(s.police.runtime.patrols??[]).some(p=>key(p.id)===k)
          &&!(s.police.runtime.cars??[]).some(p=>key(p.id)===k)&&!(s.motion?.poses??[]).some(p=>key(p.id)===k)){
          assert.equal(w?.physical,false,'Traffic patrol retained a second live solver');
          assert.equal(w?.external?.owner,m.owner);assert.equal(w.external.sequence,m.sequence);
          proof.ai=true;
        }
      }
      const plates=(s.police.render?.cars?.plates??[]).filter(p=>p&&key(p.id)===k);assert(plates.length<=1);
      if(plates.length){const p=plates[0];assert(Number.isInteger(p.registration)&&p.registration>=100000&&p.registration<=999999);if(proof.registration!==null)assert.equal(p.registration,proof.registration);proof.registration=p.registration;proof.drawn||=p.external===true;}
    }
  }
  function finish(required){const rows=[...seen.values()];if(required)assert(rows.some(p=>p.ai&&p.drawn&&p.registration!==null),'existing real police route did not exercise AI-owned finite chassis and actual wheel draw');return rows;}
  return{read,finish};
}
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
async function observeTwoStarPit(c,s){
  const {call,step,mark,recordRoute}=c,car=s.game.car;
  // The actual crime can occur southbound near the end of Zborovska. Starting
  // with a northbound goal immediately plans a short runway and sharp return bend,
  // while the genuine Source PIT timer still needs 2–5 seconds at speed. Ask the
  // SAME real planner for forward continuation first; it still authenticates
  // every route/endpoint. No actor, map, RNG or policy value is changed.
  const forward=[car.x+Math.cos(car.h)*200,car.y+Math.sin(car.h)*200];
  const goals=[forward,[-4193.7,2208],[-4188.7,2097]],routes=[],rows=[],phases=[];
  const start={point:[car.x,car.y],heading:car.h,speed:speed(s),collisions:s.game.collisions,damage:car.damage};
  let goalIndex=0;
  let way=null,ownership=null,segment=1,ticks=0,hit=false,contact=null;const deadline=Date.now()+180000;
  try{while(!hit||!contact){
    const p=police(s);assert(p.runtime.max_supported_stars>=2);assert.equal(p.runtime.stars,2,'two-star pursuit lost its real Source heat before PIT');
    assert(!p.arrest.active&&s.game.driving,'two-star pursuit stopped before the actual maneuver');assert(Date.now()<deadline&&ticks<5400,'bounded ordinary PIT encounter not observed');
    for(const car of p.runtime.cars){const state=car.pit;if(state?.attempt){const phase=state.attempt.phase;if(phases.at(-1)?.phase!==phase||key(phases.at(-1)?.id)!==key(car.id)){assert(phases.length<128,'bounded actual PIT phase receipts');phases.push({id:car.id,phase,ticks,point:[car.x,car.y]});}if(state.hit_phases>0)hit=true;}}
    if(hit){const current=s.physics.r2.contacts.find(r=>r.already_solved&&r.source===null&&r.key?.Car&&p.runtime.cars.some(car=>key(car.id)===key(r.key.Car)&&car.pit?.hit_phases>0)&&Math.hypot(...r.impulse)>0);if(current)contact=structuredClone(current);}
    if(hit&&contact)break;
    if(!way||ownership!==routeOwnership(s)||segment>=way.points.length){const goal=goals[goalIndex],clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});assert.equal(s.progress.clock,clock,'read-only PIT directions advanced Source clock');routes.push(recordRoute(s.drive_route));assert(routes.length<=24,'bounded actual PIT corridor route queries');
      if(['missing','unready'].includes(s.drive_route?.state)){assert(!s.route_navigation?.error);s=await step({},1);ticks++;await sleep(10);continue;}
      way=observationWay(s,goal);ownership=routeOwnership(s);segment=incomingCursor(s,way).segment;goalIndex=(goalIndex+1)%goals.length;}
    const cursor=routeProgress(s,way,segment);segment=cursor.segment;assert(cursor.cross_track<18,'ordinary PIT driver left the actual road corridor');
    const ctl=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:12,turnSpeed:3.5,arrival:2,earlyCornerBrake:true});if(ctl.reached){segment++;continue;}
    s=await step(ctl.input,1);ticks++;if(ticks%30===0){if(rows.length===96)rows.shift();rows.push({ticks,point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,speed:speed(s),input:ctl.input,cursor,heat:s.police.runtime.heat,collisions:s.game.collisions,damage:s.game.car.damage,cars:s.police.runtime.cars.map(car=>({id:car.id,point:[car.x,car.y],heading:car.h,speed:car.speed,pit:car.pit,next_controls:s.police.runtime.r2_motion?.next_controls.find(c=>key(c.id)===key(car.id))??null}))});}
  }
  assert(phases.some(p=>p.phase==='line')&&phases.some(p=>p.phase==='hit'));return{s,proof:{ticks,phases,contact,routes}};
  }finally{mark('police-two-star-pit-summary',{...s,police_pit:{start,goals,ticks,phases,hit,contact,routes,rows}});}
}
// Source Car.worldSamples over the actual straight reverse sweep, all within
// already-required current Scene tiles. This chooses no pose or destination.
export function policeReversePlan(s,index){
  originalHatch(s);assert(s.game.driving&&!s.game.boarding.play&&!s.game.paused);
  assert(s.physics?.ready&&s.physics.r2_ready&&!s.physics.held_source_prefix&&!s.physics.scene?.fault,'reverse requires actual current Scene');
  const c=s.game.car,{length,width}=c.interaction_geometry,level=s.game.car_support.level;
  assert(Number.isInteger(level)&&[length,width].every(v=>Number.isFinite(v)&&v>0));
  const cs=Math.cos(c.h),sn=Math.sin(c.h),required=new Set(s.physics.required.map(t=>t.join('_')));
  const samples=[[1,1],[1,-1],[-1,1],[-1,-1],[1,0],[-1,0],[0,1],[0,-1],[.5,1],[.5,-1],[-.5,1],[-.5,-1]];
  const points=[];
  for(let distance=0;distance<=5;distance+=.5){
    const x=c.x-cs*distance,y=c.y-sn*distance;
    for(const [a,b]of samples){const along=a*length/2,side=b*width/2,point=[x+cs*along-sn*side,y+sn*along+cs*side];
      const tile=point.map((v,i)=>Math.floor((v+index.origin[i])/index.tile));
      assert(required.has(tile.join('_')),'reverse sweep escaped actual required Scene support');
      points.push({point,tile});
    }
  }
  return{distance:5,level,heading:c.h,start:[c.x,c.y],points};
}
export async function observePolice(c,{twoStars=false,trafficBackoff=false,stopAfterCrime=false,responseStars=twoStars?2:1}={}){const {call,step:advance,mark,shot:capture,recover,recordRoute}=c;let pin=null,trackPin=false;const finite=finitePoliceProof(),uniforms=new Map();
  const readUniforms=(s,draw=false)=>{for(const row of policeUniforms(s,draw)){const k=`${s.physics?.epoch}/${row.avatar_id}/${key(row.id)}`,old=uniforms.get(k);assert(uniforms.size<64||old,'bounded actual police uniform receipts');uniforms.set(k,{...row,drawn:row.drawn||!!old?.drawn});}};
  const shot=async(...args)=>{const value=await capture(...args);readUniforms(value,true);return value;};
  const step=async(input,count)=>{const value=await advance(input,count);if(trackPin)pin.read(value);finite.read(value);readUniforms(value);return value;};let s=await call({op:'status'});const money=s.progress.money,requireFinite=!!s.physics?.r2_requested;
  let body;
  for(let attempt=0;attempt<3&&!body;attempt++){
   const door=nearestFrontDoor(s);await walkSourceRoute(c,{goal:door,label:'police-original-door-'+attempt,endpointGap:1.5,arrived:v=>Math.hypot(v.game.walker.x-door[0],v.game.walker.y-door[1])<.45,guard:v=>assert(!v.game.driving)});
   s=await call({op:'status'});assert(originalCarGap(s)<=1.8);s=await call({op:'interact'});
   for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);
   if(s.game.driving&&!s.game.boarding.play)body=originalHatch(s);else{assert(!s.game.boarding.play,'ordinary entry still active after bounded wait');mark('police-moving-door-entry-retry-'+attempt,s);}
  }
  assert(body,'ordinary entry could not catch the moving Original Hatch');const initialBody=body;
  if(c.takePolice&&s.startup_stock?.hatch_constructor_draws){s=await shot('source-original-hatch-eye','eye');assert.equal(s.cockpit.refusal,null);assert.equal(s.cockpit.body,'OriginalHatch');assert(s.cockpit.hide_self&&s.cockpit.hide_own_glazing&&s.game.car.variant?.name);assert.equal(s.player_vehicle.paint,s.startup_stock.hatch_paint);const paint=s.startup_stock.hatch_paint;const linear=[1,3,5].map(i=>{const v=parseInt(paint.slice(i,i+2),16)/255;return v<.04045?v/12.92:((v+.055)/1.055)**2.4;});assert(linear.every((v,i)=>Math.abs(v-s.hatch_pose.paint[i])<1e-6),'Original picture does not use actual Source paint');s=await call({op:'view',view:'third'});}
  assert([1,2,3,4,5].includes(responseStars)&&(!stopAfterCrime||twoStars));let wait=0;const until=Date.now()+60000;while(!s.police?.initialized||!s.police.gpu_ready||!s.police.runtime.patrols.length){assert(Date.now()<until&&wait<3600,`genuine patrol admission unavailable: ${JSON.stringify(s.police)}`);assert(!s.police.error&&!s.police.gpu_error);s=await step({handbrake:true},6);wait+=6;await sleep(10);}
  const first=structuredClone(police(s).runtime.patrols[0]),id=first.id,rows=[],routes=[];assert(Number.isSafeInteger(id.slot)&&Number.isSafeInteger(id.generation));mark('police-natural-patrol-pinned',s);pin=patrolPin(first);pin.read(s);trackPin=true;
  let way,wayOwnership=null,segment=1,goal=null,queries=0,steps=0,stalled=0,hitCopNotice=null,best=[s.game.car.x,s.game.car.y],aligned=false,localApproach=false;const backoffs=[],alignments=[];
  async function reverseJam(){
    const pairs=s.physics.r2.contacts.filter(v=>v.source===null&&v.key?.Car&&v.already_solved&&v.impulse.some(i=>i!==0)).map(v=>structuredClone(v.key.Car));
    if(!pairs.length||speed(s)>.25)return false;
    const plan=policeReversePlan(s,c.index),tiles=new Set(plan.points.map(p=>p.tile.join('_')));
    const installed=p=>p.installed.filter(t=>tiles.has(t.tile.join('_')));
    const held={game:structuredClone(s.game),clock:s.progress.clock,epoch:s.physics.epoch,steps:s.physics.scene.steps,installed:structuredClone(installed(s.physics))};
    const record={ids:pairs,plan:{...plan,points:undefined},queries:0,ticks:0,rows:[],refusal:null,finish:null};backoffs.push(record);
    // Same twelve Source samples, including front/rear/side midpoints; no
    // missing cell, bridge level or height becomes fabricated clear ground.
    for(const {point}of plan.points){
      const p=await call({op:'surface',x:point[0],y:point[1],level:plan.level});record.queries++;
      if(!(p.ready&&p.level===plan.level&&p.cell===0&&Number.isFinite(p.height)&&p.water===false)){
        record.refusal={point,surface:p};return false;
      }
    }
    s=await call({op:'status'});assert.deepEqual(s.game,held.game,'read-only reverse support preflight moved actual actor/clock');assert.equal(s.physics.epoch,held.epoch);assert.equal(s.physics.scene.steps,held.steps);assert.deepEqual(installed(s.physics),held.installed,'reverse support Source ticket changed during preflight');
    const desired=backoffs.length===1?3:4.5,cs=Math.cos(plan.heading),sn=Math.sin(plan.heading);
    const move=async input=>{s=await step(input,1);record.ticks++;assert.equal(originalHatch(s),body);assert(s.game.driving&&!s.police.arrest.active&&s.physics.epoch===held.epoch,'ordinary reverse lost original ownership/Source phase');
      const dx=s.game.car.x-plan.start[0],dy=s.game.car.y-plan.start[1];assert(Math.hypot(dx,dy)<=5,'ordinary reverse exceeded verified5m sweep');assert(Math.abs(-sn*dx+cs*dy)<.3&&Math.abs(wrap(s.game.car.h-plan.heading))<.1,'ordinary reverse left its verified straight corridor');
      if(record.ticks%30===0)record.rows.push({ticks:record.ticks,input,point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,speed:speed(s),damage:s.game.car.damage,clock:s.progress.clock});
    };
    for(let n=0;n<360;n++){
      const car=s.game.car,back=-(car.x-plan.start[0])*cs-(car.y-plan.start[1])*sn;if(back>=desired)break;
      const forward=car.vx*cs+car.vy*sn,target=-Math.min(1.5,Math.max(.35,(desired-back)*1.5));
      await move({throttle:Math.max(-.6,Math.min(.6,(target-forward)*1.2)),steer:0});
    }
    for(let n=0;n<120&&speed(s)>.1;n++)await move({handbrake:true});
    record.finish={point:[s.game.car.x,s.game.car.y],speed:speed(s),damage:s.game.car.damage,clock:s.progress.clock};
    assert(Math.hypot(s.game.car.x-plan.start[0],s.game.car.y-plan.start[1])>=2.5&&speed(s)<.1,'ordinary verified reverse remained obstructed');
    return true;
  }
  const chaseUntil=Date.now()+180000;
  try{while(police(s).runtime.stars<responseStars){assert(Date.now()<chaseUntil&&steps<18000,'bounded genuine crime approach exhausted');assert.equal(originalHatch(s),body);let target=pin.read(s);
    if(responseStars>=3&&pin.owner==='loose'){
      // A detached chassis cannot produce another actual Source HitCop. Select
      // only a current Traffic/Police authority, retaining every prior full-ID handoff.
      const p=police(s).runtime,eligible=[...p.patrols,...p.cars.filter(v=>v.crew&&!v.calm&&!v.wrecked)];
      const next=eligible.toSorted((a,b)=>Math.hypot(a.x-s.game.car.x,a.y-s.game.car.y)-Math.hypot(b.x-s.game.car.x,b.y-s.game.car.y))[0];
      assert(next,'no current Source police owner can produce the next ordinary contact');
      mark('police-source-law-target-changed',s);pin=patrolPin(next,p.cars.some(v=>key(v.id)===key(next.id))?'chase':'patrol');target=pin.read(s);way=null;wayOwnership=null;
    }
    const at=[target.x,target.y];
    if(!way||wayOwnership!==routeOwnership(s)||Math.hypot(at[0]-goal[0],at[1]-goal[1])>25||segment===way.points.length){
      assert(queries<256,'bounded moving-patrol directions exhausted');goal=at;const clock=s.progress.clock;s=await call({op:'drive_route',x:goal[0],y:goal[1]});assert.equal(s.progress.clock,clock);queries++;routes.push(recordRoute(s.drive_route));
      if(['missing','unready'].includes(s.drive_route?.state)){assert(!s.route_navigation?.error,'real metadata union refused');s=await step({handbrake:true},6);steps+=6;await sleep(10);way=null;continue;}
      way=observationWay(s,goal);wayOwnership=routeOwnership(s);const incoming=incomingCursor(s,way);segment=incoming.segment;localApproach=false;
      // A moving law target can reverse the authentic route after the first
      // handoff. Do the same ordinary lane maneuver before forward pursuit
      // leaves its7m local corridor; never widen that corridor or move a body.
      if(responseStars>=3){const handoff=incomingDirection(s,way,incoming);
        if(handoff.direction===-1){assert(alignments.length<3,'bounded tier-three road realignments exhausted');
          for(let n=0;n<240&&speed(s)>.1;n++){s=await step({handbrake:true},1);steps++;}
          assert(speed(s)<.1,'ordinary route-handoff stop incomplete');
          const turned=await alignOrdinary(s,handoff.heading,incoming.point,{advance:step,mark,ordinal:`police-requery-${alignments.length}`,shortestTurn:true});
          s=turned.s;steps+=turned.result.steps;alignments.push(turned.result);way=null;aligned=true;continue;
        }
      }
      if(!aligned){const a=way.points[segment-1],b=way.points[segment],h=Math.atan2(b[1]-a[1],b[0]-a[0]);if(Math.abs(wrap(h-s.game.car.h))>Math.PI/2){({s}=await alignOrdinary(s,h,a,{advance:step,mark,ordinal:'police'}));way=null;aligned=true;continue;}aligned=true;}
    }
    const cursor=routeProgress(s,way,segment);segment=cursor.segment;assert(localApproach?Math.hypot(s.game.car.x-way.points.at(-1)[0],s.game.car.y-way.points.at(-1)[1])<27:cursor.cross_track<18,'ordinary police approach left actual road/local endpoint corridor');
    let control=localApproach?pursuit(s,0,[s.game.car.x,s.game.car.y],[at],{cruise:6,turnSpeed:2,arrival:.05}):pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:22,turnSpeed:4,arrival:2,earlyCornerBrake:true});
    if(control.reached){
      if(!twoStars){segment++;continue;}
      // Road directions end at their authenticated projection, not necessarily
      // at a moving patrol. Finish that bounded local approach with ordinary
      // controls over the still-required real Scene, rather than issuing the
      // identical read-only query repeatedly without a Source tick.
      if(segment===way.points.length-1){
        localApproach=true;
        if(Math.hypot(s.game.car.x-at[0],s.game.car.y-at[1])>27){way=null;s=await step({handbrake:true},1);steps++;continue;}
        assert(!s.physics?.r2_requested||s.physics.ready&&!s.physics.scene?.fault,'local patrol approach lacks actual Scene support');
        control=Math.hypot(s.game.car.x-at[0],s.game.car.y-at[1])>.05?pursuit(s,0,[s.game.car.x,s.game.car.y],[at],{cruise:6,turnSpeed:2,arrival:.05}):{input:{handbrake:true}};
      }else{segment++;continue;}
    }
    const near=Math.hypot(s.game.car.x-at[0],s.game.car.y-at[1])<100,count=cruiseStepCount(s,way.points[segment],control.input,near?1:6);
    s=await step(control.input,count);steps+=count;if(s.police.runtime.last_notice?.crime==='hit_cop')hitCopNotice=structuredClone(s.police.runtime.last_notice);if(Math.hypot(s.game.car.x-best[0],s.game.car.y-best[1])>.1){best=[s.game.car.x,s.game.car.y];stalled=0;}else stalled+=count;
    if(trafficBackoff&&stalled>=180&&backoffs.length<2&&await reverseJam()){
      steps+=backoffs.at(-1).ticks;stalled=0;best=[s.game.car.x,s.game.car.y];way=null;wayOwnership=null;localApproach=false;
    }
    assert(stalled<600,'ordinary police approach obstructed');if(rows.length===96)rows.shift();if(steps%30<count)rows.push({steps,point:[s.game.car.x,s.game.car.y],speed:speed(s),input:control.input,target:at,cursor,notice:s.police.runtime.last_notice});
  }}finally{trackPin=false;mark('police-crime-approach-summary',{...s,police_approach:{id,first,body,queries,steps,routes,rows,backoffs,alignments,owner_handoffs:pin.handoffs,police_registration:pin.police_registration}});}
  const notice=structuredClone(police(s).runtime.last_notice);assert(notice&&notice.sequence>0&&notice.stamp!==null&&notice.heat>=1,'no actual ordered crime/speeding producer receipt');mark('police-actual-crime',s);
  if(stopAfterCrime){assert(twoStars&&hitCopNotice,'higher response starts only at a real ordinary hitCop');return{s,body,initial_body:initialBody,notice,hit_cop:hitCopNotice,patrol:first,approach_steps:steps,expected_money:money};}
  let tierTwo=null;if(twoStars){assert.equal(police(s).runtime.stars,2);assert(hitCopNotice?.sequence>0,'two stars require a genuine ordered ordinary hitCop receipt');assert(police(s).runtime.heat>=4&&police(s).runtime.heat<9);const result=await observeTwoStarPit({...c,step},s);s=result.s;tierTwo=result.proof;if(c.checkpointWanted){s=await c.checkpointWanted(s);const door=nearestFrontDoor(s);await walkSourceRoute({...c,step},{goal:door,label:'two-star-restored-original-door',endpointGap:1.5,arrived:v=>Math.hypot(v.game.walker.x-door[0],v.game.walker.y-door[1])<.45,guard:v=>assert(!v.game.driving)});s=await call({op:'interact'});for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(s.game.driving);const restoredBody=originalHatch(s);assert.equal(restoredBody,body+2**32,'wanted reload must retain the Original role in exactly the next scene');body=restoredBody;}}
  // Remaining inside the genuine car is required for Source kept/confiscation.
  // Arresting on foot must never confiscate a separately parked original.
  let stopped=0;while(!s.police.arrest.active&&speed(s)>.1&&stopped<600){s=await step({handbrake:true},1);stopped++;}assert(speed(s)<.1||s.police.arrest.active,'ordinary Hatch did not stop');
  let elapsed=0,recovered=false,officer=null,trap=null,reposition=null;const phases=[];const arrestUntil=Date.now()+150000;
  while(s.police.arrest.busted===0||s.police.arrest.active){assert(Date.now()<arrestUntil&&elapsed<10800,'real officer/arrest arrival did not complete');const p=police(s);
    if(p.runtime.officers.length&&!officer){officer=structuredClone(p.runtime.officers[0]);assert.deepEqual(officer.look,{hex:[0x1f3a68,0x1a2438,0xe3b99a,0x15233f],sleeves:true});await shot('police-officer-third','third');await shot('police-officer-top','overhead');s=await call({op:'status'});if(c.takePolice){if(s.hatch_pose?.dents){const proof=originalDentsProof(s);mark('source-original-retained-blow-picture',s);if(proof.blows){s=await shot('source-original-dented-eye','eye');originalDentsProof(s);assert.equal(s.cockpit.refusal,null);}}return c.takePolice(c,s,officer);}}
    if(p.arrest.active&&!recovered){assert(p.arrest.kept!==null,'occupied arrest did not retain the actual body');s=await recover(s);recovered=true;}
    if(phases.at(-1)?.phase!==s.police.arrest.phase){phases.push({phase:s.police.arrest.phase,clock:s.progress.clock,point:[s.game.walker.x,s.game.walker.y],kept:s.police.arrest.kept});mark(`police-arrest-${s.police.arrest.phase??'arrival'}`,s);}
    const count=s.police.arrest.active?1:6;
    if(officer&&!s.police.arrest.active){trap=officerTrap(s,officer.id,trap,count);if(trap?.ticks>=300){assert(!reposition,'same static officer trap persists after one ordinary reposition');mark('police-sustained-static-trap',{...s,police_trap:trap});reposition=await repositionForOfficer(c,s,{body,officer:officer.id,goal:notice.point});s=reposition.s;elapsed+=reposition.ticks;trap=null;continue;}}
    s=await step({handbrake:true},count);elapsed+=count;
  }
  const end=police(s);assert(officer&&recovered,'actual officer/recovery path was not observed');assert.equal(end.arrest.busted,1);assert(end.arrest.last_jump>=10800&&end.arrest.last_jump<28800);assert.equal(end.runtime.heat,0);assert(!s.game.driving&&!s.game.boarding.play);assert.equal(end.body_presence.original,false,'same-lifetime actual kept Original was not retired');assert.equal(end.body_presence.current,false);assert.equal(s.progress.money,money,'unconnected inspector fine was invented');
  assert(Math.hypot(s.game.walker.x-end.arrest.cell[0],s.game.walker.y-end.arrest.cell[1])<150,'arrival did not use the actual supported Source cell');await shot('police-cell-third','third');await shot('police-cell-eye','eye');await shot('police-cell-top','overhead');
  const uniformRows=[...uniforms.values()];
  return{completed:true,expected_money:money,body,initial_body:initialBody,patrol:first,patrol_owner_handoffs:pin.handoffs,police_registration:pin.police_registration,finite_police:finite.finish(requireFinite),uniforms:uniformRows,both_uniform_subjects_drawn:[0,1].every(role=>uniformRows.some(o=>o.role===role&&o.drawn)),two_star_pit:tierTwo,two_star_contact:hitCopNotice,notice,officer,phases,source_time_jump:end.arrest.last_jump,wait,approach_steps:steps,stopped,arrest_steps:elapsed,reposition:reposition&&{steps:reposition.ticks},collisions:s.game.collisions,damage:s.game.car.damage,escape_qualified:false,audio_output_checked:false};
}
export function selfTest(){patrolPinSelfTest();finitePoliceSelfTest();
  const uniform={police:{initialized:true,gpu_ready:true,runtime:{officers:[{id:{slot:2,generation:1},avatar_id:1,uniform_role:1}]},render:{officer_roles:[{capacity:8,visible:0,ids:[]},{capacity:8,visible:1,ids:[2**32+5]}]}}};
  assert(policeUniforms(uniform,true)[0].drawn);
  for(const change of [s=>s.police.runtime.officers[0].uniform_role=0,s=>s.police.render.officer_roles[1].ids[0]++,s=>{s.police.render.officer_roles[0].visible=1;s.police.render.officer_roles[0].ids=[2**32+5];}]){const bad=structuredClone(uniform);change(bad);assert.throws(()=>policeUniforms(bad,true));}
  const tier={police:{requested:true,initialized:true,assets_ready:true,gpu_ready:true,error:null,gpu_error:null,runtime:{profile:'native_known_two_star_police',max_supported_stars:2,fault:null,stars:2},arrest:{fault:null}}};assert.equal(police(tier).runtime.stars,2);tier.police.runtime.stars=3;assert.throws(()=>police(tier));
  const trapped={game:{car:{x:-4401.774401925359,y:1408.911441698038,vx:0,vy:0}},police:{arrest:{active:false},runtime:{officers:[{id:{slot:41,generation:1},point:[-4404.172524533875,1406.5229795659939],velocity:[3.7140173418047167,-3.7673614110987295],held:false,down:0,grip:0,out:0}]}}};
  let t=officerTrap(trapped,{slot:41,generation:1},null,6);for(let n=0;n<50;n++)t=officerTrap(trapped,{slot:41,generation:1},t,6);assert.equal(t.ticks,300);assert.equal(officerTrap(trapped,{slot:41,generation:2},t,6),null);
  const moving=structuredClone(trapped);moving.police.runtime.officers[0].point[0]+=.2;assert.equal(officerTrap(moving,{slot:41,generation:1},t,6).ticks,0);moving.police.runtime.officers[0].held=true;assert.equal(officerTrap(moving,{slot:41,generation:1},t,6),null);
  assert.equal(routeOwnership({navigation:{revision:32,retired_revision:25}}),25);assert.equal(routeOwnership({navigation:{revision:32}}),32);const id={slot:4,generation:2};const s={police:{requested:true,initialized:true,assets_ready:true,gpu_ready:true,error:null,gpu_error:null,runtime:{profile:'native_known_one_star_police',fault:null,stars:1,patrols:[{id}],cars:[]},arrest:{fault:null}}};const from=[-4180.5638246811095,1950.507127638516,-1.5284817172003458],goal=[-4314.84377204589,1909.6211624427747];
  // The actual failed drive-12, unchanged (14 points, two real edge IDs).
  const w={"edges":[{"bridge":false,"id":"25674993>25674997>0","level":null,"serial":44,"speed":9,"tunnel":false},{"bridge":false,"id":"25674997>25674996>0","level":null,"serial":38,"speed":9,"tunnel":false}],"from":[-4180.5638246811095,1950.507127638516,-1.5284817172003458],"gap":11.24188744525047,"goal":[-4314.84377204589,1909.6211624427747],"length":137.56407740628563,"levels":[0,0,0,0,0,0,0,0,0,0,0,0,0,0],"points":[[-4180.563325734042,1950.5071483982524],[-4180.35,1945.38],[-4180.309722032976,1944.2951800881453],[-4180.355362497693,1942.6308269471358],[-4180.622144908331,1941.1353575681808],[-4181.110069264891,1939.8087719512798],[-4181.819135567372,1938.6510700964327],[-4182.7493438157735,1937.6622520036399],[-4183.900694010097,1936.842317672901],[-4185.273186150342,1936.1912671042162],[-4186.866820236508,1935.7091002975856],[-4187.42,1935.58],[-4293.85,1912.46],[-4303.76,1911.5]],"reached":true,"revision":35,"state":"ready","stations":[0,5.131584410930575,6.2171517998034,7.882130607478704,9.40120977527021,10.814680530783827,12.172269793422032,13.529859056059784,14.943329811573841,16.462408979365172,18.127387787040334,18.69543244864181,127.60768749829202,137.56407740628563],"turns":[{"at":6.2171517998034,"kind":"right","onto":"Pavla Švandy ze Semčic"}]};
  const route={drive_route:w,navigation:{revision:35},game:{car:{x:from[0],y:from[1],h:from[2]},car_support:{level:0}}};
  assert.equal(observationWay(route,goal),w);assert.throws(()=>usableWay(route,goal,10));assert.throws(()=>observationWay({...route,drive_route:{...w,gap:24.001}},goal));assert.throws(()=>observationWay({...route,drive_route:{...w,reached:false}},goal));
  assert.equal(pinned(s,id).id,id);assert.throws(()=>pinned(s,{slot:4,generation:3}));assert.throws(()=>pinned({...s,police:{...s.police,runtime:{...s.police.runtime,cars:[{id}]}}},id));}

function patrolPinSelfTest(){
  const id={slot:4,generation:2},body={livery:'silver',ram:false};
  const first={id,key:body,x:1,y:2,h:0};
  const base={police:{requested:true,initialized:true,assets_ready:true,gpu_ready:true,error:null,gpu_error:null,
    runtime:{profile:'native_known_one_star_police',fault:null,stars:0,stamp:1,patrols:[first],cars:[],events:[]},arrest:{fault:null}},motion:{fault:null,poses:[],events:[]}};
  const event={a:'City(CityActorId { slot: 25, generation: 1 })',b:'City(CityActorId { slot: 4, generation: 2 })',detached:id,detached_source:null,kinematic_a:false,kinematic_b:false,hit:8.13,mass:1500,point:[1,2]};
  const loose=structuredClone(base);loose.police.runtime.patrols=[];loose.police.runtime.stamp=2;
  loose.motion.poses=[{...first,id:structuredClone(id),key:undefined,class:'police',loose:true,paint:[...linearHex(liveryPaint.silver),1]}];loose.motion.events=[structuredClone(event)];
  const pin=patrolPin(first);assert.equal(pin.read(base).id.slot,4);assert.equal(pin.read(loose).id.generation,2);assert.equal(pin.handoffs.length,1);
  const later=structuredClone(loose);later.motion.events=[];pin.read(later);assert.equal(pin.handoffs.length,1,'same Source handoff must be consumed once');
  assert.throws(()=>pinned(loose,id));
  for(const change of [s=>{s.motion.events=[];},s=>{s.motion.events[0].detached.generation++;},s=>{s.motion.events[0].kinematic_b=true;},s=>{s.motion.events[0].hit=3.5;},s=>{s.motion.poses[0].class='sedan';},s=>{s.motion.poses[0].paint[0]=0;},s=>{s.police.runtime.patrols=[first];},s=>{s.motion.poses[0].id.generation++;}]){
    const bad=structuredClone(loose);change(bad);assert.throws(()=>patrolPin(first).read(bad));
  }
  const chase=structuredClone(base);chase.police.runtime.patrols=[];chase.police.runtime.cars=[first];chase.police.runtime.events=[{kind:'enlisted',car:id}];
  assert.equal(patrolPin(first).read(chase).id.slot,4);
  chase.police.runtime.events=[];assert.throws(()=>patrolPin(first).read(chase));
}

function finitePoliceSelfTest(){
  const id={slot:4,generation:2},model=[[1,0,0,0],[0,1,0,0],[0,0,1,0],[1,2,3,1]];
  const s={physics:{r2_requested:true,epoch:2,scene:{steps:3},r2:{active:true,proxies:[],nearby_four_wheel:[{id,class:'police',body_handle:[1,1],readback:{kind:'police',mass:1500,wheel_count:4,owner:2,sequence:3,model,linear_velocity:[1,2,3],angular_velocity:[.1,.2,.3],wheel_rotation:[1,2,3,4],wheel_steering:[.1,.1,0,0],suspension_length:[.2,.2,.2,.2],wheel_contact:[true,true,true,true]}}]}},police:{runtime:{r2_motion:{owner:2,sequence:3,ids:[id],next_controls:[{id,legacy_solver:false,controls:{throttle:1}}]}},render:{cars:{plates:[{id,registration:123456,external:true}]}}}};
  const proof=finitePoliceProof();proof.read(s);proof.read(s);assert.equal(proof.finish(true).length,1);assert.throws(()=>finitePoliceProof().finish(true));
  for(const change of [s=>s.physics.r2.nearby_four_wheel[0].readback.mass=0,s=>s.physics.r2.nearby_four_wheel[0].readback.owner++,s=>s.physics.r2.proxies.push({key:{Car:id}}),s=>s.police.runtime.r2_motion.next_controls[0].legacy_solver=true]){const bad=structuredClone(s);change(bad);assert.throws(()=>finitePoliceProof().read(bad));}
  const bad=structuredClone(s);bad.police.render.cars.plates[0].registration++;assert.throws(()=>proof.read(bad));
  const undrawn=structuredClone(s);undrawn.police.render.cars.plates[0].external=false;const pending=finitePoliceProof();pending.read(undrawn);assert.throws(()=>pending.finish(true));
  const patrol=structuredClone(s);patrol.police.runtime.r2_motion.next_controls=[];patrol.police.runtime.patrols=[{id}];patrol.police.runtime.cars=[];
  patrol.traffic={poses:[{id,class:'police',loose:false,wheel_picture:{physical:false,external:{owner:2,sequence:3}}}]};
  const trafficProof=finitePoliceProof();trafficProof.read(patrol);assert.equal(trafficProof.finish(true).length,1);
  for(const change of [s=>s.traffic.poses[0].wheel_picture.external.sequence++,s=>s.traffic.poses[0].wheel_picture.physical=true]){const bad=structuredClone(patrol);change(bad);assert.throws(()=>finitePoliceProof().read(bad));}
  const loose=structuredClone(patrol);loose.traffic.poses[0].loose=true;const looseProof=finitePoliceProof();looseProof.read(loose);assert.throws(()=>looseProof.finish(true));
}
