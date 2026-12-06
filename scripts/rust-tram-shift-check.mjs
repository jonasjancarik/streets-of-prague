// Optional part of the existing ordinary T15 driver route. No placement,
// schedule/clock/door-count injection: J and the actual W/S/X consumers only.
import assert from 'node:assert/strict';
const job=s=>{const m=s.taxi_mission?.runtime;assert(s.taxi_mission?.ready&&m&&!m.fault,'actual mission host required');return m;};
export async function beginTramShift({call,step,mark,shot}){
 let s=await call({op:'status'}),m=job(s);
 const before={money:s.progress.money,done:m.progress.tram_done,earned:m.progress.earned,failed:m.progress.failed,standing:structuredClone(s.taxi_mission.progress)};
 assert(Number.isFinite(before.done),'actual Source tram counter unavailable');
 if(m.state==='idle'){s=await call({op:'mission',action:'job'});m=job(s);}
 assert(m.state==='offer'&&m.id==='tram','ordinary driven Tram must select Tram shift');
 assert.equal(m.plan.pay,0);assert.equal(m.plan.bonus,0);assert.equal(m.plan.pickup_limit,240);
 mark('tram-shift-source-offer',s);await shot('tram-shift-offer-eye','eye');
 s=await call({op:'mission',action:'job'});m=job(s);
 for(let n=0;m.dialog.active;n++){assert(n<3,'bounded genuine conductor briefing');assert.equal(m.current_line.who,'conductor');s=await call({op:'mission',action:'next'});m=job(s);}
 s=await step({},1);m=job(s);assert(m.state==='on'&&m.id==='tram'&&m.tram_shift.served===0);assert.equal(m.tram_vehicle,s.trams.runtime.vehicle);
 return{before,stops:[],paid:0,run:m.run};
}
export function observeTramShift(state,s){
 const m=job(s),done=m.progress.tram_done===state.before.done+1,served=done?5:m.tram_shift?.served;
 assert.equal(m.progress.failed,state.before.failed,'ordinary shift failed');
 if(served>state.stops.length){assert.equal(served,state.stops.length+1,'observe every actual door-close boundary');
  const p=s.trams.runtime.passengers;assert(!p.doors);const pay=60+6*(p.on+p.off);state.paid+=pay;state.stops.push({name:p.at,on:p.on,off:p.off,pay,clock:s.progress.clock});
 }
 if(!done){assert.equal(m.id,'tram');assert.equal(m.run,state.run);assert.equal(m.pay,state.paid);assert.equal(s.progress.money,state.before.money);}
 else{assert.equal(s.progress.money,state.before.money+state.paid);assert.equal(m.progress.earned,state.before.earned+state.paid);for(const field of['taxis','couriers','pubs'])assert.equal(s.taxi_mission.progress[field],state.before.standing[field]);}
 return done;
}
export async function finishTramShift(context,state,id){
 const{call,step,mark,shot}=context;let s=await call({op:'status'}),ticks=0;
 for(;!observeTramShift(state,s);){
  assert(ticks<72000,'Source five-stop/240s deadlines did not complete');
  const r=s.trams.runtime,a=r.actors.find(a=>a.id===id);assert(a&&r.driving&&r.vehicle===id,'same real manual tram required');
  const m=job(s),target=m.tram_shift.next,p=r.passengers;
  if(target&&p.at===target&&a.speed<.25){
   s=await call({op:'tram',key:'doors'});let opened=false,wave=0;
   do{opened ||= !!s.trams.runtime.passengers.doors;s=await step({},1);ticks++;wave++;assert(wave<2400,'actual Source door wave did not finish');observeTramShift(state,s);}while(!opened||s.trams.runtime.passengers.doors||s.trams.runtime.passengers.open_capacity_wait);
   mark('tram-shift-stop-'+state.stops.length,s);continue;
  }
  // Follow the existing actual track. The Source stop-ahead reader supplies
  // distance; this is ordinary braking input, never a velocity/pose setter.
  const next=target&&p.next?.name===target?p.next:null;
  const desired=next?Math.min(10,Math.sqrt(3.2*Math.max(0,next.distance-1))):10;
  const throttle=a.speed>desired+.15?-1:a.speed<desired-.15?1:0;
  const count=next&&next.distance<45?1:6;
  s=await step({throttle},count);ticks+=count;
 }
 assert.equal(state.stops.length,5);mark('tram-shift-source-done',s);await shot('tram-shift-complete-eye','eye');await shot('tram-shift-complete-top','overhead');
 return{s,receipt:{completed:true,run:state.run,stops:state.stops,paid:state.paid,done:job(s).progress.tram_done,continuation_steps:ticks,active_job_persisted:false}};
}
