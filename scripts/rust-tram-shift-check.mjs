// Optional part of the existing ordinary T15 driver route. No placement,
// schedule/clock/door-count injection: J and the actual W/S/X consumers only.
import assert from 'node:assert/strict';
const job=s=>{const m=s.taxi_mission?.runtime;assert(s.taxi_mission?.ready&&m&&!m.fault,'actual mission host required');return m;};
export async function beginTramShift({call,step,mark,shot,dialogShot=false}){
 let s=await call({op:'status'}),m=job(s);
 const before={money:s.progress.money,done:m.progress.tram_done,taxi_done:m.progress.done,earned:m.progress.earned,failed:m.progress.failed,standing:structuredClone(s.taxi_mission.progress),progress:structuredClone(m.progress),hud_rejections:s.hud?.state?.rejections};
 assert(Number.isFinite(before.done),'actual Source tram counter unavailable');
 if(m.state==='idle'){s=await call({op:'mission',action:'job'});m=job(s);}
 assert(m.state==='offer'&&m.id==='tram','ordinary driven Tram must select Tram shift');
 assert.equal(m.plan.pay,0);assert.equal(m.plan.bonus,0);assert.equal(m.plan.pickup_limit,240);
 mark('tram-shift-source-offer',s);await shot('tram-shift-offer-eye','eye');
 s=await call({op:'mission',action:'job'});m=job(s);
 let dialog=null;
 if(dialogShot){
  assert(Number.isSafeInteger(before.hud_rejections)&&before.hud_rejections>=0,'actual HUD rejection counter required');
  assert.equal(before.done,0,'card check requires a genuine first Source briefing');
  assert(m.dialog.active&&m.current_line?.who==='conductor','real conductor dialog must precede Next');
  s=await shot('tram-shift-conductor-dialog-eye','eye');m=job(s);
  assert(m.dialog.active&&m.current_line?.who==='conductor','capture must not advance the dialog');
  assert(s.taxi_mission.portrait.text_published||s.hud?.state?.rows===14,'real dialog text must replace the cab card');
  dialog={runtime:structuredClone(m),portrait:structuredClone(s.taxi_mission.portrait),hud:structuredClone(s.hud),clock:s.progress.clock};
  // Click the published text (including the top-left fallback during upload).
  // The first line must stay live until pointerup. No extra simulation step.
  const hud=s.hud.state;
  assert(hud.vertices>0&&hud.rows>0&&hud.columns>0);
  const [l,t,r,b]=hud.panel??[10,10,10+2*(hud.columns*6+4),10+2*(hud.rows*10+3)];
  const x=(l+r)/2,y=(t+b)/2;
  const line=m.dialog.line;
  for(const kind of ['move','press','release']){
   s=await call({op:'pointer',kind,...(kind==='move'?{x,y}:{})});
   assert(!s.error);m=job(s);
   assert.equal(s.progress.clock,dialog.clock);
   assert.equal(m.run,dialog.runtime.run);
   if(kind!=='move')assert.equal(s.pointer_consumed,true);
   if(kind==='release')assert(m.dialog.active&&m.dialog.line===line+1,'one click must advance one conductor line');
   else assert.equal(m.dialog.line,line);
  }
  dialog.pointer={x,y,line,next:m.dialog.line};
 }
 for(let n=0;m.dialog.active;n++){assert(n<3,'bounded genuine conductor briefing');assert.equal(m.current_line.who,'conductor');s=await call({op:'mission',action:'next'});m=job(s);}
 s=await step({},1);m=job(s);assert(m.state==='on'&&m.id==='tram'&&m.tram_shift.served===0);assert.equal(m.tram_vehicle,s.trams.runtime.vehicle);
 return{before,stops:[],paid:0,run:m.run,dialog};
}
// Bounded feedback acceptance only. Never substitute this for five real stops.
export async function checkTramShiftCard(context,check){
 const {call,mark,shot}=context,state=await beginTramShift({...context,dialogShot:true});
 let s=await shot('tram-shift-live-card-eye','eye'),m=job(s);check(s);
 assert(m.state==='on'&&m.id==='tram'&&!m.dialog.active&&m.tram_shift.served===0);
 assert.equal(m.run,state.run);assert.equal(m.pay,0);assert.equal(s.hud?.state?.rows,17,'all9 cab rows plus actual8-row mission card');
 assert(s.hud.state.rebuilds>state.dialog.hud.state.rebuilds,'live card must replace dialog text');
 const unchanged=s=>{const m=job(s);assert.equal(s.progress.money,state.before.money);assert.deepEqual(m.progress,state.before.progress);assert.deepEqual(s.taxi_mission.progress,state.before.standing);assert.equal(s.hud.state.rejections,state.before.hud_rejections,'job feedback rejected by HUD budget');};
 unchanged(s);const active={runtime:structuredClone(m),hud:structuredClone(s.hud),clock:s.progress.clock};
 mark('tram-shift-card-active',s);
 s=await call({op:'mission',action:'job'});m=job(s);check(s);unchanged(s);assert(m.state==='on'&&m.sure>0,'first ordinary J must warn');
 s=await call({op:'mission',action:'job'});m=job(s);check(s);unchanged(s);assert(m.state==='idle'&&m.id===null&&!m.dialog.active&&m.note_left>0,'second ordinary J must cancel with its actual note');
 mark('tram-shift-card-cancelled',s);
 return{card_check_completed:true,route_completed:false,stops_served:0,run:state.run,before:state.before,dialog:state.dialog,active,cancelled:{runtime:structuredClone(m),hud:structuredClone(s.hud),clock:s.progress.clock},cancellation_commands:['job','job'],paid:0,save_qualified:false};
}
export function observeTramShift(state,s){
 const m=job(s),done=m.progress.tram_done===state.before.done+1,served=done?5:m.tram_shift?.served;
 assert.equal(m.progress.failed,state.before.failed,'ordinary shift failed');
 assert.equal(m.progress.done,state.before.taxi_done,'Tram shift must not increment the Taxi counter');
 assert.equal(m.progress.tram_done,state.before.done+(done?1:0),'one completed Source Tram shift');
 if(served>state.stops.length){assert.equal(served,state.stops.length+1,'observe every actual door-close boundary');
  const p=s.trams.runtime.passengers;assert(!p.doors);assert(typeof p.at==='string'&&p.at.length&&!state.stops.some(stop=>stop.name===p.at),'Source shift needs a distinct next named stop');assert([p.on,p.off].every(v=>Number.isSafeInteger(v)&&v>=0),'actual closed-wave passenger counts');const pay=60+6*(p.on+p.off);state.paid+=pay;state.stops.push({name:p.at,on:p.on,off:p.off,pay,clock:s.progress.clock,left:m.left});
 }
 if(!done){assert.equal(m.id,'tram');assert.equal(m.run,state.run);assert.equal(m.pay,state.paid);assert.equal(s.progress.money,state.before.money);assert.equal(m.progress.earned,state.before.earned);}
 else{assert.equal(s.progress.money,state.before.money+state.paid);assert.equal(m.progress.earned,state.before.earned+state.paid);for(const field of['taxis','couriers','pubs'])assert.equal(s.taxi_mission.progress[field],state.before.standing[field]);}
 return done;
}
// No other opening is possible until the next ordinary door command.
export function doorBatch(opened,wave,remaining){
 const count=Math.min(opened?18:1,2400-wave,remaining);
 assert(count>0,'tram door or shift tick budget exhausted');
 return count;
}

export function manualInput(target,p,speed) {
 const at=!!target&&p.at===target;
 const next=target&&p.next?.name===target?p.next:null;
 // Source samples in 10 m steps. Brake for a sign even when the next
 // sample still reads ten metres. Do not stop short of the 9 m door zone.
 const desired=at?0:next?Math.max(1.5,Math.min(13.5,Math.sqrt(2.6*Math.max(0,next.distance-4)))):13.5;
 const throttle=at||speed>desired+.15?-1:speed<desired-.15?1:0;
 const count=at?6:next&&next.distance<=90?9:24;
 return {throttle,count};
}

export function selfTestShift(){
 assert.equal(doorBatch(false,0,500),1);
 assert.equal(doorBatch(true,2,500),18);
 assert.equal(doorBatch(true,2399,500),1);
 assert.equal(doorBatch(true,100,4),4);
 assert.throws(()=>doorBatch(true,100,0));
 for(const distance of [0,10,20,90,100,350]){
  const p={at:null,next:{name:'A',distance}};
  assert.equal(manualInput('A',p,0).throttle,1);
  assert.equal(manualInput('A',p,15).throttle,-1);
  assert.equal(manualInput('A',{...p,at:'A'},1).throttle,-1);
  assert.equal(manualInput(null,p,0).throttle,1);
 }
 const state={before:{money:9954,done:0,taxi_done:2,earned:100,failed:1,standing:{taxis:0,couriers:1,pubs:2}},stops:[],paid:0,run:7};
 const s={progress:{money:9954,clock:43200},taxi_mission:{ready:true,progress:{taxis:0,couriers:1,pubs:2},runtime:{id:'tram',run:7,pay:0,left:240,tram_shift:{served:0},progress:{tram_done:0,done:2,earned:100,failed:1}}},trams:{runtime:{passengers:{doors:false,at:'first',on:3,off:2}}}};
 for(let n=0;n<5;n++){s.trams.runtime.passengers.at=`stop${n}`;s.taxi_mission.runtime.tram_shift.served=n+1;s.taxi_mission.runtime.pay=90*(n+1);if(n===4){s.taxi_mission.runtime.progress.tram_done++;s.taxi_mission.runtime.progress.earned+=450;s.progress.money+=450;}assert.equal(observeTramShift(state,s),n===4);}
 assert.equal(state.paid,450);assert.equal(state.stops.length,5);
 const wrong=structuredClone(s);wrong.taxi_mission.runtime.progress.done++;assert.throws(()=>observeTramShift(state,wrong),/Taxi counter/);
 const extra=structuredClone(s);extra.taxi_mission.runtime.progress.tram_done++;assert.throws(()=>observeTramShift(state,extra),/one completed Source/);
 const pending={...state,before:{...state.before,done:1,money:s.progress.money,earned:s.taxi_mission.runtime.progress.earned},stops:[],paid:0};
 const open=structuredClone(s);open.taxi_mission.runtime.progress.tram_done=1;open.taxi_mission.runtime.tram_shift.served=1;open.taxi_mission.runtime.pay=90;open.trams.runtime.passengers.doors=true;assert.throws(()=>observeTramShift(pending,open));
 const repeated=structuredClone(open);repeated.trams.runtime.passengers.doors=false;repeated.taxi_mission.runtime.tram_shift.served=2;assert.throws(()=>observeTramShift({...pending,stops:[{name:repeated.trams.runtime.passengers.at}]},repeated),/distinct next named stop/);
 const revisited=structuredClone(repeated);revisited.taxi_mission.runtime.tram_shift.served=3;assert.throws(()=>observeTramShift({...pending,stops:[{name:revisited.trams.runtime.passengers.at},{name:'another real stop'}]},revisited),/distinct next named stop/);
}
export async function finishTramShift(context,state,id){
 const{call,step,mark,shot}=context;let s=await call({op:'status'}),ticks=0;
 for(;!observeTramShift(state,s);){
  assert(ticks<72000,'Source five-stop/240s deadlines did not complete');
  const r=s.trams.runtime,a=r.actors.find(a=>a.id===id);assert(a&&r.driving&&r.vehicle===id,'same real manual tram required');
  const m=job(s),target=m.tram_shift.next,p=r.passengers;
  if(target&&p.at===target&&a.speed<.25){
   s=await call({op:'tram',key:'doors'});let opened=false,wave=0;
   do{
    opened ||= !!s.trams.runtime.passengers.doors;
    const batch=doorBatch(opened,wave,72000-ticks);
    s=await step({},batch);ticks+=batch;wave+=batch;
    assert(wave<2400,'actual Source door wave did not finish');
    observeTramShift(state,s);
   }while(!opened||s.trams.runtime.passengers.doors||s.trams.runtime.passengers.open_capacity_wait);
   mark('tram-shift-stop-'+state.stops.length,s);continue;
  }
  // Follow the existing actual track. The Source stop-ahead reader supplies
  // distance; this is ordinary braking input, never a velocity/pose setter.
  const input=manualInput(target,p,a.speed);
  const count=Math.min(input.count,72000-ticks);
  s=await step({throttle:input.throttle},count);ticks+=count;
 }
 assert.equal(state.stops.length,5);mark('tram-shift-source-done',s);await shot('tram-shift-complete-eye','eye');await shot('tram-shift-complete-top','overhead');
 return{s,receipt:{completed:true,run:state.run,stops:state.stops,paid:state.paid,done:job(s).progress.tram_done,earned:job(s).progress.earned,taxi_done:job(s).progress.done,continuation_steps:ticks,active_job_persisted:false}};
}
