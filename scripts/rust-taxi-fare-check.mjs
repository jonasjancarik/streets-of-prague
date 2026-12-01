// Real-control observer only. No launch, runtime mutation or synthetic passenger.
import assert from 'node:assert/strict';
import {driveApproach} from './rust-taxi-route-check.mjs';
const key=id=>`${id?.slot}:${id?.generation}`;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
const distance=(s,p)=>Math.hypot(s.game.car.x-p[0],s.game.car.y-p[1]);
const normalized=n=>Math.max(-100,Math.min(100,Math.floor(n+.5)));
const has=(value,name)=>Object.hasOwn(value??{},name);
function courierBaseline(before){
  const runtime=has(before.progress,'courier_done'),projected=has(before.projection,'courier_done');
  assert.equal(runtime,projected,'incomplete Courier counter capability in the baseline');
  if(!runtime)return{}; // Older binaries expose only the original Taxi fields.
  const value=before.progress.courier_done;
  assert(value===null||Number.isFinite(value)&&value>=0,'invalid baseline Courier counter');
  assert.equal(before.projection.courier_done,value,'baseline Courier counter disagrees with projection');
  return{courier_done:value};
}
export function projection(s){
  const p=s.taxi_mission?.progress,m=s.taxi_mission?.runtime;
  for(const name of ['done','failed','earned','taxis','couriers','pubs'])assert(Number.isFinite(p?.[name]),`actual mission projection ${name} missing`);
  assert.equal(p.sequence,m.sequence,'mission projection did not consume the actual receipt');
  if(has(p,'courier_done')||has(m.progress,'courier_done')){
    assert(has(p,'courier_done')&&has(m.progress,'courier_done'),'incomplete Courier counter capability');
    assert(p.courier_done===null||Number.isFinite(p.courier_done)&&p.courier_done>=0,'invalid projected Courier counter');
    assert.equal(p.courier_done,m.progress.courier_done,'Courier counter projection disagrees with runtime');
  }
  return p;
}
export function cargoBody(s){
  const id=s.taxi_mission.runtime.cargo?.City;
  assert(id&&key(id)===key(s.player_vehicle.id),'cargo is not the same actual controlled City lease');
  return id;
}
export function assertPersisted(s,expected){
  const p=projection(s),m=s.taxi_mission.runtime;
  for(const name of ['done','failed','earned','taxis','couriers','pubs'])assert.equal(p[name],expected[name],`fare projection ${name} changed/lost`);
  for(const name of ['done','failed','earned'])assert.equal(m.progress[name],expected[name],`runtime fare ${name} changed/lost`);
  if(has(expected,'courier_done')){
    assert(has(p,'courier_done')&&has(m.progress,'courier_done'),'Courier counter capability was lost after the fare');
    assert.equal(p.courier_done,expected.courier_done,'Taxi fare changed the Courier counter');
    assert.equal(m.progress.courier_done,expected.courier_done,'runtime Taxi fare changed the Courier counter');
  }
  assert.equal(s.progress.money,expected.money,'actual fare wallet lost/replayed');
}
export function assertSaved(data,expected){
  assert.equal(data.money,expected.money);
  assert.equal(data.jobs.done.taxi,expected.done);assert.equal(data.jobs.failed,expected.failed);assert.equal(data.jobs.earned,expected.earned);
  assert.equal(data.rep.taxis,expected.taxis);assert.equal(data.rep.couriers,expected.couriers);
  if(Number.isFinite(expected.courier_done)){
    // Source treats a missing, never-completed family as zero. A present null,
    // string or changed number is not excused as that absent-key default.
    const saved=has(data.jobs.done,'courier')?data.jobs.done.courier:0;
    assert.equal(saved,expected.courier_done,'source save changed/lost the Courier counter');
  }
}
export function payout(s,before,plan,ratios){
  const m=s.taxi_mission.runtime,p=projection(s),paid=m.progress.earned-before.progress.earned;
  assert.equal(m.state,'idle');assert.equal(m.cargo,null);assert.equal(m.passenger.reserved,false);
  assert(m.note_left>0&&m.note_left<=6,'actual source completion banner boundary missing');
  assert.equal(s.crowd.state.mission.reserved,false);
  assert(Number.isInteger(paid)&&paid>=plan.pay&&paid<=plan.pay+plan.bonus,'actual reward is outside the actual plan');
  assert(ratios.length===2&&ratios.every(v=>Number.isFinite(v)&&v>=0&&v<=1),'both real timed step boundaries required');
  const sourcePaid=Math.floor(plan.pay+plan.bonus*((ratios[0]+ratios[1])/2)+.5);
  assert.equal(paid,sourcePaid,'payout differs from actual Source remaining-time bonus');
  const expected={...courierBaseline(before),done:before.progress.done+1,failed:before.progress.failed,earned:before.progress.earned+paid,
    taxis:normalized(before.projection.taxis+4),couriers:normalized(before.projection.couriers-2),pubs:before.projection.pubs,money:before.money+paid};
  assertPersisted(s,expected);assert(p.dirty,'real completion was not marked for source save');
  return {paid,source_bonus_ratios:ratios,expected};
}
export async function observeFullFare(context,{before,run,plan,baselineIds,waitingPerson}){
  const {call,step,shot,mark,mission,recordRoute}=context;
  const ratios=[],boundaries={};let boardStarted=false;
  function observe(prior,now,count){
    const a=mission(prior),b=mission(now);
    if(!a.cargo&&b.cargo){
      assert.equal(count,1,'cargo boundary must be observed at one actual fixed step');cargoBody(now);
      assert.equal(a.run,run);assert.equal(a.step,1);assert.equal(b.step,2);
      assert(Number.isFinite(a.left)&&a.left>0);
      ratios.push(Math.max(0,(a.left-1/60)/plan.pickup_limit));
      boundaries.pickup={clock:now.progress.clock,point:[now.game.car.x,now.game.car.y],cargo:b.cargo,remaining_before:a.left,passenger:b.passenger};
    }
    if(a.state==='on'&&b.progress.done===before.progress.done+1){
      assert.equal(count,1,'completion boundary must be observed at one actual fixed step');cargoBody(prior);
      assert.equal(a.run,run);assert.equal(a.step,2);
      assert(Number.isFinite(a.left)&&a.left>0);
      ratios.push(Math.max(0,(a.left-1/60)/plan.dropoff_limit));
      const old=new Set(prior.crowd.state.poses.map(p=>key(p.id)));
      const fresh=now.crowd.state.poses.filter(p=>!old.has(key(p.id))&&distance(now,[p.x,p.y])<3);
      assert.equal(b.passenger.retired,1,'actual waiting person was not retired exactly once');
      assert([1,2].includes(b.passenger.spawned),'unexpected mission constructor count');
      if(b.passenger.spawned===2){
        assert.equal(fresh.length,1,'real source dropoff actor absent/ambiguous');
        assert.equal(fresh[0].state,'flee');assert(!fresh[0].held&&Number.isFinite(fresh[0].height));
        assert.notEqual(key(fresh[0].id),key(boundaries.waiter.id),'dropoff reused the retired full person identity');
      }
      boundaries.dropoff={clock:now.progress.clock,point:[now.game.car.x,now.game.car.y],speed:speed(now),remaining_before:a.left,
        person:b.passenger.spawned===2?structuredClone(fresh[0]):null,branch:b.passenger.spawned===2?'actual-new-source-person':'source-completion-without-new-actor'};
      assert(distance(now,[plan.to.x,plan.to.y])<=14&&speed(now)<=1.2,'actual terminal body is outside source dropoff conditions');
      boundaries.reward=payout(now,before,plan,ratios);
    }
  }
  const controlled={...context,onStep:observe},fast={cruise:9,turnSpeed:3,earlyCornerBrake:true};
  // Keep the source visibility boundary, but omit intermediate captures/pause so
  // the source pickup deadline is spent on the actual road journey and boarding.
  const visibility=await driveApproach(controlled,{...fast});
  let s=await call({op:'status'});
  for(let n=0;n<1200&&!mission(s).passenger.pickup_person;n+=6){const prior=s;s=await step({handbrake:true},6);observe(prior,s,6);assert.equal(mission(s).state,'on','source pickup expired before its actor became ready');}
  const who=structuredClone(waitingPerson(s));assert(!baselineIds.includes(key(who.id)));
  boundaries.waiter=who;mark('taxi-fare-real-waiter',s);
  const pickup=await driveApproach(controlled,{...fast,goal:[who.x,who.y],stage:1,stopDistance:8,maxEndpointGap:7,arrivalRange:10,arrival:1,label:'boarding',completed:v=>!!mission(v).cargo});
  s=await call({op:'status'});
  for(let n=0;n<480&&!mission(s).cargo;n++){
    const a=mission(s);assert(a.state==='on'&&a.run===run&&a.step===1,'source pickup ended before real boarding');
    const prior=s;s=await step({handbrake:true},1);observe(prior,s,1);
    if(!boardStarted&&mission(s).passenger.boarding>0){boardStarted=true;mark('taxi-fare-source-approach-started',s);}
  }
  cargoBody(s);assert(boundaries.pickup,'actual pickup boundary not observed');
  assert(!s.crowd.state.poses.some(p=>key(p.id)===key(who.id)),'retired waiting person remains live');
  assert.equal(mission(s).passenger.retired,1);assert.equal(mission(s).passenger.spawned,1);
  mark('taxi-fare-actual-cargo',s);await call({op:'view',view:'third'});
  const delivery=await driveApproach(controlled,{...fast,goal:[plan.to.x,plan.to.y],stage:2,stopDistance:12,maxEndpointGap:10,arrivalRange:14,arrival:1,maxSteps:36000,label:'dropoff',completed:v=>mission(v).progress.done===before.progress.done+1});
  s=await call({op:'status'});
  for(let n=0;n<600&&mission(s).state==='on';n++){const prior=s;s=await step({handbrake:true},1);observe(prior,s,1);}
  assert(boundaries.reward&&boundaries.dropoff,'real fare did not reach actual terminal receipt');
  assertPersisted(s,boundaries.reward.expected);mark('taxi-fare-paid-and-projected',s);
  await shot('taxi-fare-completed-third','third');await shot('taxi-fare-completed-top','overhead');
  return {scope:'ordinary-Physical-pickup-cargo-dropoff-wallet-reputation',run,plan,before,visibility,pickup,delivery,boundaries,
    expected:boundaries.reward.expected,full_fare_completed:true,dropoff_person_pixels_reviewed:false};
}
export function selfTest(){
  const before={money:100,progress:{done:0,failed:0,earned:0},projection:{taxis:99,couriers:-99,pubs:7}};
  const p={sequence:3,dirty:true,done:1,failed:0,earned:120,taxis:100,couriers:-100,pubs:7};
  const s={taxi_mission:{progress:p,runtime:{sequence:3,state:'idle',note_left:6,cargo:null,progress:{done:1,failed:0,earned:120},passenger:{reserved:false}}},progress:{money:220},crowd:{state:{mission:{reserved:false}}},player_vehicle:{id:{slot:4,generation:2}}};
  const proof=payout(s,before,{pay:60,bonus:80},[.75,.75]);assert.equal(proof.paid,120);
  assertSaved({money:220,jobs:{done:{taxi:1},failed:0,earned:120},rep:{taxis:100,couriers:-100}},proof.expected);
  const bad=structuredClone(s);bad.taxi_mission.progress.taxis=99;assert.throws(()=>assertPersisted(bad,proof.expected));
  assert.throws(()=>payout(s,before,{pay:60,bonus:80},[1,1]));
  const cargo=structuredClone(s);cargo.taxi_mission.runtime.cargo={City:{slot:4,generation:2}};cargoBody(cargo);
  cargo.taxi_mission.runtime.cargo.City.generation=3;assert.throws(()=>cargoBody(cargo));
  // Current additive schema: a Taxi fare must leave the owned Courier count
  // untouched across runtime, projection and raw Source save/reload checks.
  for(const count of [0,5]){
    const current=structuredClone(s),baseline=structuredClone(before);
    baseline.progress.courier_done=baseline.projection.courier_done=count;
    current.taxi_mission.progress.courier_done=current.taxi_mission.runtime.progress.courier_done=count;
    current.taxi_mission.runtime.progress.future_counter=99; // Unowned additive field is allowed.
    const proof=payout(current,baseline,{pay:60,bonus:80},[.75,.75]);
    const saved={money:220,jobs:{done:{taxi:1,...(count?{courier:count}:{})},failed:0,earned:120},rep:{taxis:100,couriers:-100}};
    assertSaved(saved,proof.expected);
    const changed=structuredClone(current);
    changed.taxi_mission.progress.courier_done=changed.taxi_mission.runtime.progress.courier_done=count+1;
    assert.throws(()=>assertPersisted(changed,proof.expected));
    const wrongSave=structuredClone(saved);wrongSave.jobs.done.courier=count+1;
    assert.throws(()=>assertSaved(wrongSave,proof.expected));
    wrongSave.jobs.done.courier=null;assert.throws(()=>assertSaved(wrongSave,proof.expected));
    const lost=structuredClone(current);delete lost.taxi_mission.runtime.progress.courier_done;
    assert.throws(()=>assertPersisted(lost,proof.expected));
    const wrongTaxi=structuredClone(current);wrongTaxi.taxi_mission.runtime.progress.failed++;
    assert.throws(()=>assertPersisted(wrongTaxi,proof.expected));
  }
  const unowned=structuredClone(s),unownedBefore=structuredClone(before);
  unownedBefore.progress.courier_done=unownedBefore.projection.courier_done=null;
  unowned.taxi_mission.progress.courier_done=unowned.taxi_mission.runtime.progress.courier_done=null;
  assert.equal(payout(unowned,unownedBefore,{pay:60,bonus:80},[.75,.75]).expected.courier_done,null);
}
