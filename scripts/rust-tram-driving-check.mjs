// Bounded ordinary F/X/Q/W/S/E on the same scheduled Source actor.
import assert from 'node:assert/strict';
import{doorBatch,beginTramShift,observeTramShift,finishTramShift,checkTramShiftCard}from'./rust-tram-shift-check.mjs';
import {passenger,rigidTrams} from './rust-tram-passenger-check.mjs';
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
// Manual qualification defaults to the next actual T15 arrival. The independent all-
// service passenger receipt already checks a different route; don't wait for an
// arbitrary line9 while an authenticated same-kind service is at this platform.
export const manualTarget=(runtime,actor,kind='t15')=>['t15','t3'].includes(kind)&&!!actor&&!!runtime.lines[actor.line]&&actor.kind===kind;
export async function observeTramDriving({call,step,mark,shot,id,before,initial,saveWhileDriving,tramShift=false,shiftCardCheck=false,manualKind='t15'}){
 let s=await call({op:'status'}),actor=passenger(s,id);assert(manualTarget(s.trams.runtime,actor,manualKind),'manual driver must take over the requested scheduled tram kind');
 const original=s.police.body_presence.original,pool={capacity:s.crowd.state.capacity,ordinary:s.crowd.state.ordinary_capacity};let paid=before-46;
 s=await call({op:'tram',key:'takeover'});
 let prepare=0;while(!s.trams.runtime.driving){assert(prepare++<600,'actual F driver/support did not finish');s=await step({},1);passenger(s,id);}
 const driver=s.trams.runtime.last_driver;assert(driver&&s.trams.runtime.takeovers===1);assert.equal(s.trams.runtime.pid,null);
 // F publishes the actual shared person; its retained picture follows the next
 // ordinary Crowd phase. Do not compare the previous phase's pose packet.
 s=await step({},1);assert(same(s.trams.runtime.last_driver,driver));
 assert(s.crowd.state.poses.some(p=>same(p.id,driver)),'the actual displaced driver must own a live shared civilian');
 const check=state=>{const a=passenger(state,id);assert(state.trams.runtime.driving&&state.trams.runtime.manual);assert.equal(state.progress.money,paid);assert.equal(state.police.body_presence.original,original);assert.equal(state.crowd.state.ordinary_capacity,pool.ordinary);assert.equal(state.crowd.state.capacity,pool.capacity);assert.equal(state.crowd.state.fault,null);return a;};
 check(s);mark('actual-'+manualKind.toUpperCase()+'-F-driver',s);
 const third=await shot('tram-driving-third','third');const eye=await shot('tram-driving-eye','eye');check(eye);assert.equal(eye.game.view,'eye');assert(Math.hypot(...eye.camera.eye.map((v,i)=>v-third.camera.eye[i]))>1,'driver Eye must use its actual cab anchor');await shot('tram-driving-top','overhead');
 if(shiftCardCheck){
  const card=await checkTramShiftCard({call,step,mark,shot},check);
  return{completed:false,card_check_completed:card.card_check_completed,route_completed:false,manual_driving:true,kind:actor.kind,id,driver,expected_money:paid,initial,tram_shift_card:card,all_lines_individually_qualified:false,audio_output_qualified:false};
 }
 const shift=tramShift?await beginTramShift({call,step,mark,shot,dialogShot:manualKind==='t3'&&s.taxi_mission?.runtime?.progress.tram_done===0}):null;
 s=await call({op:'tram',key:'doors'});let ticks=0,opened=false;
 do{check(s);opened ||= !!s.trams.runtime.passengers.doors;const batch=shift?doorBatch(opened,ticks,2400-ticks):1;s=await step({},batch);if(shift)observeTramShift(shift,s);ticks+=batch;assert(ticks<2400,'actual X wave did not finish');}while(!opened||s.trams.runtime.passengers.doors||s.trams.runtime.passengers.open_capacity_wait);
 const passengers=s.trams.runtime.passengers;assert(passengers.off>=1&&passengers.off<=7,'the actual Source alighter draw must be consumed');assert.equal(passengers.leaving,0);assert.equal(passengers.pending,false);assert.equal(s.trams.takeover_pending,false);mark('actual-tram-doors-shared-people',s);await shot('tram-driver-door-wave-eye','eye');
 const ring=s.trams.runtime.actors.find(a=>a.id===id).ring??0;s=await call({op:'tram',key:'bell'});assert.equal(s.trams.runtime.actors.find(a=>a.id===id).ring,ring+1);
 const start=check(s).station;let driveTicks=0,turn=null;
 while(check(s).station-start<20){assert(driveTicks<3600,'ordinary manual throttle did not advance20m');const options=s.trams.runtime.manual.options;
  if(turn===null&&options.length>1){turn=options.find(o=>o.turn!==0)?.turn??0;s=await call({op:'tram',key:turn===1?'left':turn===-1?'right':'straight'});assert.equal(s.trams.runtime.manual.preference,turn);}
  s=await step({throttle:1},3);driveTicks+=3;
 }
 let shiftReceipt=null;if(shift){const complete=await finishTramShift({call,step,mark,shot},shift,id);s=complete.s;shiftReceipt=complete.receipt;paid+=shiftReceipt.paid;let resume=0;while(check(s).speed<=.3){assert(resume<600,'ordinary post-shift throttle did not resume');s=await step({throttle:1},3);resume+=3;}}
 check(s);rigidTrams(s,id);const manualSave=await saveWhileDriving(paid);assert.equal(manualSave.data.car,null);assert(!Object.hasOwn(manualSave.data,'tram'));if(shift){assert.equal(manualSave.data.jobs.done.tram,shiftReceipt.done);assert.equal(manualSave.data.jobs.earned,shiftReceipt.earned);assert.equal(manualSave.data.jobs.done.taxi??0,shiftReceipt.taxi_done);}mark('actual-tram-ordinary-track-drive',s);await shot('tram-driving-moving-eye','eye');await shot('tram-driving-moving-top','overhead');
 const rollingSpeed=check(s).speed;assert(rollingSpeed>0.2);s=await call({op:'tram',key:'interact'});assert(!s.trams.runtime.active&&!s.game.driving&&!s.game.boarding.play);const detached=s.trams.runtime.actors.find(a=>a.id===id);assert(detached&&!detached.rider);const old=detached.station;s=await step({},3);const coast=s.trams.runtime.actors.find(a=>a.id===id);assert(coast&&coast.station>old,'rolling E must retain and coast the same actual tram');
 assert.equal(s.progress.money,paid);mark('actual-tram-rolling-E-supported',s);await shot('tram-driver-alighted-eye','eye');await shot('tram-driver-alighted-top','overhead');
 return{completed:true,manual_driving:true,kind:actor.kind,route_reference:s.trams.runtime.lines[actor.line].ref,id,driver,expected_money:paid,initial,arrival:[s.game.walker.x,s.game.walker.y],door_ticks:ticks,alighters:passengers.off,boarded:passengers.on,drive_ticks:driveTicks,chosen_turn:turn,manual_save:manualSave,tram_shift:shiftReceipt,rolling_exit_speed:rollingSpeed,all_lines_individually_qualified:false,audio_output_qualified:false};
}
