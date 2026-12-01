// Practical source-control checkpoint, not a fare-completion or visual-actor proof.
// Used only by the owned-child rust-sedan-smoke runner; this module launches nothing.
import assert from 'node:assert/strict';
import {approachPickup,selfTest as routeSelfTest} from './rust-taxi-route-check.mjs';
import {observeFullFare,projection,selfTest as fareSelfTest} from './rust-taxi-fare-check.mjs';
const key=id=>`${id?.slot}:${id?.generation}`;
const finite=(v,label)=>assert(Number.isFinite(v),`invalid actual mission ${label}`);
export function mission(s){
  const outer=s.taxi_mission;
  assert(outer?.requested&&outer.available&&outer.ready,`actual Taxi consumers unavailable: ${JSON.stringify(outer)}`);
  assert.equal(outer.unavailable,null);
  const m=outer.runtime;
  assert.equal(m?.profile,'native_known_source_taxi_runtime');
  assert.equal(m.epoch,s.pause_menu.scene_epoch,'foreign mission scene');
  assert(Number.isSafeInteger(m.sequence)&&m.sequence>=0);
  assert(['idle','offer','on'].includes(m.state));
  assert.equal(m.fault,null,`mission fault: ${JSON.stringify(m.fault)}`);
  assert.equal(m.last_error,null,`mission refusal: ${JSON.stringify(m.last_error)}`);
  assert.equal(m.awaiting_receipt,false,'real mission receipt was not consumed');
  for(const field of ['done','failed','earned'])finite(m.progress?.[field],field);
  assert.equal(m.passenger?.profile,'native_known_source_mission_passenger');assert.equal(m.passenger.fault,null);
  if(m.state!=='idle'){
    assert(m.plan&&m.plan.from&&m.plan.to,'actual Source plan missing');
    for(const place of [m.plan.from,m.plan.to]){assert(typeof place.name==='string'&&place.name.length>0);finite(place.x,'place.x');finite(place.y,'place.y');}
    for(const field of ['pay','bonus','pickup_limit','dropoff_limit'])finite(m.plan[field],field);
  }
  return m;
}
export function waitingPerson(s,{requireDraw=false}={}){
  const m=mission(s),p=m.passenger,c=s.crowd?.state;
  assert.equal(m.state,'on');assert.equal(m.step,1);assert.equal(m.steps,3);assert.equal(m.dialog.active,false);
  assert(p.reserved&&p.run===m.run&&p.pickup_person,'genuine waiting passenger lease absent');
  assert.equal(p.pending,null);assert.equal(p.hold,null);assert.equal(p.spawned,1);assert.equal(p.retired,0);assert.equal(m.cargo,null);
  assert(c&&c.fault===null&&c.mission.reserved&&key(c.mission.active)===key(p.pickup_person));
  const people=c.poses.filter(who=>key(who.id)===key(p.pickup_person));assert.equal(people.length,1);
  const who=people[0];assert(!who.held,'waiting actor support is held');
  assert.equal(who.state,'flee','actual Source waiting intent missing');
  assert(!(who.appearance.group===1&&who.appearance.person===0),'ambient actor substituted for passenger');
  assert.notEqual(key(who.id),key(s.player_vehicle.id),'passenger aliases controlled car');
  finite(who.height,'passenger floor');assert(who.transform?.origin?.every(Number.isFinite));
  assert(who.appearance.look.hex.length===4&&who.appearance.look.hex.every(h=>Number.isInteger(h)&&h>=0&&h<=0xffffff));
  assert(p.stand?.length===2&&p.stand.every(Number.isFinite));
  assert(Math.hypot(who.x-p.stand[0],who.y-p.stand[1])<3.05,'waiting actor is away from its actual Source stand');
  const pictures=s.extra_people;
  assert(pictures?.requested&&pictures.gpu_ready&&pictures.state?.ready,'independent real all-Look bank unavailable');
  assert(pictures.state.people>=1&&pictures.state.visible>=1,'real extra-Crowd CPU packet absent');
  if(requireDraw)assert(pictures.render?.visible>=1,'actual extra-Crowd submission absent after capture');
  return who;
}
export function releasedPerson(s,run,who){
  const m=mission(s),p=m.passenger,release=p.last_release,c=s.crowd.state;
  assert.equal(m.state,'idle');assert.equal(p.reserved,false);assert.equal(p.pickup_person,null);
  assert.equal(c.mission.reserved,false);assert.equal(c.mission.active,null);
  assert(release?.exists&&release.run===run&&key(release.person)===key(who.id),'actual release callback witness missing');
  assert.equal(release.state,'flee');assert.equal(release.time,0,'Source waiting release time was not zero');
  assert.equal(p.spawned,1);assert.equal(p.retired,0,'give-up incorrectly retired the waiting actor');
  const retained=c.poses.filter(p=>key(p.id)===key(who.id));assert.equal(retained.length,1,'waiting person lease lost or duplicated');
  assert.deepEqual(retained[0].appearance,who.appearance,'released person Look/identity was replaced');
  assert(['flee','rejoin','walk'].includes(retained[0].state),'released person did not remain ordinary Crowd');
  return release;
}
export async function observeTaxiOffer({call,step,shot,mark,initialClock,recordRoute,fullFare=false}){
  async function command(action){
    const result=await call({op:'mission',action});
    assert.equal(result.mission_consumed,true,`ordinary mission ${action} refused: ${JSON.stringify(result.error??result.taxi_mission)}`);
    return result;
  }
  let s=await call({op:'status'}),m=mission(s);
  assert.equal(m.state,'idle');assert.equal(m.progress.done,0,'use actual first-time Taxi source progress; do not patch jobs');
  const before={money:s.progress.money,progress:structuredClone(m.progress),...(fullFare?{projection:structuredClone(projection(s))}:{})},baselineIds=s.crowd.state.poses.map(p=>key(p.id));
  const unchanged=state=>{assert.equal(state.progress.money,before.money,'offer/cancel paid or charged money');assert.deepEqual(mission(state).progress,before.progress,'offer/cancel changed source job progress');};
  for(let n=0;n<240&&m.state!=='offer';n+=6){
    if(s.progress.clock-initialClock<=2.4)assert.equal(m.state,'idle','automatic offer arrived before the Source role timer');
    s=await step({},6);m=mission(s);
  }
  assert.equal(m.state,'offer',`no real autooffer after advancing Clock: ${JSON.stringify(s.taxi_mission)}`);
  assert(s.progress.clock-initialClock>2.5,'automatic offer bypassed Source >2.5s role time');
  const autoElapsed=s.progress.clock-initialClock,firstPlan=structuredClone(m.plan);
  s=await shot('taxi-auto-offer','third');m=mission(s);assert(m.offer_left>0&&m.offer_left<20);unchanged(s);
  const beforeK={clock:s.progress.clock,sequence:m.sequence};
  s=await command('another');m=mission(s);
  assert.equal(m.state,'offer');assert.equal(m.offer_left,20);assert(m.sequence>beforeK.sequence);assert.equal(s.progress.clock,beforeK.clock);unchanged(s);
  const replacement=structuredClone(m.plan); // A genuine Source reroll may legally choose the same plan.
  s=await shot('taxi-k-replacement','third');
  s=await command('job');m=mission(s);
  assert.equal(m.state,'on');assert.equal(m.step,0);assert.equal(m.steps,3);assert(m.run>0&&m.dialog.active&&m.dialog.run===m.run&&m.dialog.line===1);
  assert(m.passenger.reserved&&m.current_line?.text);const run=m.run,firstText=m.current_line.text,firstClock=s.progress.clock;
  s=await shot('taxi-briefing-line1','third',{preserveView:true});m=mission(s);
  assert(s.progress.clock>firstClock&&!s.game.paused,'briefing froze the ordinary world');assert(m.dialog.active&&m.dialog.line===1&&m.current_line.text===firstText);
  s=await command('next');m=mission(s);
  assert(m.dialog.active&&m.dialog.run===run&&m.dialog.line===2&&m.current_line?.text);const secondClock=s.progress.clock,secondText=m.current_line.text;
  s=await shot('taxi-briefing-line2','third',{preserveView:true});m=mission(s);
  assert(s.progress.clock>secondClock&&!s.game.paused);assert(m.dialog.active&&m.dialog.line===2&&m.current_line.text===secondText);
  s=await command('next');assert.equal(mission(s).dialog.active,false);
  // Source schedules pickup on its next ordinary update after the real dialog.
  s=await step({},1);assert.equal(mission(s).step,1);
  if(fullFare){
    const fare=await observeFullFare({call,step,shot,mark,mission,recordRoute},{before,run,plan:replacement,baselineIds,waitingPerson});
    await call({op:'view',view:'third'});
    return {...fare,auto_offer_elapsed:autoElapsed,first_plan:firstPlan,replacement_plan:replacement};
  }
  const approach=await approachPickup({call,step,mark,mission,recordRoute});
  s=await call({op:'status'});
  let pendingRecorded=false;
  for(let n=0;n<1200&&!mission(s).passenger.pickup_person;n+=6){
    s=await step({},6);m=mission(s);assert.equal(m.state,'on','real pickup failed before waiting actor');
    if(m.passenger.hold&&!pendingRecorded){mark('taxi-actual-passenger-pending',s);pendingRecorded=true;}
  }
  const who=structuredClone(waitingPerson(s));assert(!baselineIds.includes(key(who.id)),'mission reused an existing person');
  mark('taxi-genuine-waiting-person',s);unchanged(s);
  s=await shot('taxi-waiting-person-cohort-top','overhead');waitingPerson(s,{requireDraw:true});
  assert(s.capture_draw.simple_person_draws>0&&s.capture_draw.simple_person_instances>0,'waiting cohort was not submitted');
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);
  const paused={clock:s.progress.clock,car:s.game.car,passenger:structuredClone(s.crowd.state.poses.find(p=>key(p.id)===key(who.id))),left:mission(s).left};
  s=await step({},120);assert.equal(s.progress.clock,paused.clock);assert.deepEqual(s.game.car,paused.car);assert.equal(mission(s).left,paused.left);
  assert.deepEqual(s.crowd.state.poses.find(p=>key(p.id)===key(who.id)),paused.passenger,'pause moved the actual waiting person');
  s=await call({op:'pause_menu',action:'close'});mark('taxi-pause-retained-source-passenger',s);
  s=await command('job');m=mission(s);assert.equal(m.state,'on');assert.equal(m.sure,4);mark('taxi-source-give-up-warning',s);
  s=await command('job');const release=structuredClone(releasedPerson(s,run,who));unchanged(s);mark('taxi-source-waiting-person-released',s);
  s=await step({},6);releasedPerson(s,run,who);unchanged(s);
  // Restore the caller's street-view invariant before its ordinary timed E path.
  s=await call({op:'view',view:'third'});
  return {scope:'autooffer-K-J-two-briefing-advances-ordinary-route-approach-genuine-waiting-person-source-giveup',auto_offer_elapsed:autoElapsed,first_plan:firstPlan,replacement_plan:replacement,run,approach,person:who,source_release:release,before,after:{money:s.progress.money,progress:mission(s).progress},full_fare_completed:false,actual_passenger_pixels_reviewed:false};
}
export async function selfTest(){
  await routeSelfTest();
  fareSelfTest();
  // Observer DTO tests, not fabricated runtime/source callback evidence.
  const person={id:{slot:3,generation:2},appearance:{group:1,person:1,choice:1,look:{hex:[1,2,3,4],sleeves:false}},state:'flee',height:2,x:5,y:0,transform:{origin:[5,0,2]},held:false};
  const m={profile:'native_known_source_taxi_runtime',epoch:7,sequence:4,awaiting_receipt:false,state:'on',run:1,step:1,steps:3,cargo:null,progress:{done:0,failed:0,earned:0},plan:{from:{name:'A',x:5,y:0},to:{name:'B',x:10,y:0},pay:60,bonus:80,pickup_limit:90,dropoff_limit:120},dialog:{active:false},passenger:{profile:'native_known_source_mission_passenger',reserved:true,run:1,pickup_person:person.id,pending:null,hold:null,spawned:1,retired:0,stand:[5,0],fault:null},fault:null,last_error:null};
  const s={taxi_mission:{requested:true,available:true,ready:true,unavailable:null,runtime:m},pause_menu:{scene_epoch:7},player_vehicle:{id:{slot:0,generation:1}},crowd:{state:{poses:[person],fault:null,mission:{reserved:true,active:person.id}}},extra_people:{requested:true,gpu_ready:true,state:{ready:true,people:1,visible:1},render:{visible:1}}};
  assert.equal(waitingPerson(s),person);
  const pendingDraw=structuredClone(s);pendingDraw.extra_people.render.visible=0;assert.equal(waitingPerson(pendingDraw),pendingDraw.crowd.state.poses[0]);assert.throws(()=>waitingPerson(pendingDraw,{requireDraw:true}));
  const missing=structuredClone(s);delete missing.taxi_mission.runtime;assert.throws(()=>mission(missing));
  const bad=structuredClone(s);bad.taxi_mission.runtime.last_error={kind:'unready',reason:'actual support missing'};assert.throws(()=>mission(bad));
  const foreign=structuredClone(s);foreign.taxi_mission.runtime.epoch++;assert.throws(()=>mission(foreign));
  const alias=structuredClone(s);alias.crowd.state.poses[0].id=alias.player_vehicle.id;alias.taxi_mission.runtime.passenger.pickup_person=alias.player_vehicle.id;alias.crowd.state.mission.active=alias.player_vehicle.id;assert.throws(()=>waitingPerson(alias));
  const released=structuredClone(s),r=released.taxi_mission.runtime;r.state='idle';r.passenger.reserved=false;r.passenger.pickup_person=null;r.passenger.last_release={run:1,person:person.id,exists:true,state:'flee',time:0,point:[5,0]};released.crowd.state.mission={reserved:false,active:null};
  releasedPerson(released,1,person);released.crowd.state.poses[0].state='rejoin';releasedPerson(released,1,person);
  r.passenger.last_release.time=1;assert.throws(()=>releasedPerson(released,1,person));
  r.passenger.last_release.time=0;released.crowd.state.poses=[];assert.throws(()=>releasedPerson(released,1,person));
}
