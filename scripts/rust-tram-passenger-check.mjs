// Ordinary Source tram service/ride observer. No actor, schedule or clock injection.
import assert from 'node:assert/strict';
import {walkSourceRoute} from './rust-courier-walk.mjs';
export const STOP=[-4364.306406795208,2322.3117727721074];
export const NEXT=[-4380.737711616551,2728.916337569068];
export function tram(s){const t=s.trams;assert(t?.requested&&t.ready&&t.runtime,'actual scheduled service unavailable');assert.equal(t.profile,'native_known_praha_line_14_ref_15');assert(!t.error&&!t.gpu_error&&!t.runtime.fault);assert.equal(t.runtime.epoch,s.pause_menu.scene_epoch);assert(t.runtime.actors.length>0&&t.runtime.actors.length<=12);assert.equal(new Set(t.runtime.actors.map(a=>a.id)).size,t.runtime.actors.length);return t;}
export function passenger(s,id){const t=tram(s),r=t.runtime;assert(r.active&&r.vehicle===id);const a=r.actors.find(a=>a.id===id);assert(a?.rider&&a.parts.length===3&&a.parts.every(p=>[p.x,p.y,p.angle].every(Number.isFinite)));assert(!s.game.driving&&!s.game.boarding.play);assert(Math.hypot(s.game.walker.x-a.parts[1].x,s.game.walker.y-a.parts[1].y)<1e-6,'seat must use SAME actual middle rail part');return a;}
export async function observeTram({call,step,mark,shot,recover,recordWalkRoute}){
 let s=await call({op:'status'});tram(s);const initial={clock:s.progress.clock,money:s.progress.money,original:s.police.body_presence.original};assert(!s.game.driving&&initial.original);
 await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:STOP,label:'tram-platform',endpointGap:10,arrived:s=>Math.hypot(s.game.walker.x-STOP[0],s.game.walker.y-STOP[1])<10,guard:s=>{tram(s);assert(!s.trams.runtime.active);}});
 s=await call({op:'status'});let ticks=0;const waiting=[];
 while(s.trams.boardable===null){assert(ticks<7200,'genuine scheduled tram did not become boardable');const r=tram(s).runtime;
   if(r.board?.name==='Újezd'&&r.board.platform==='B'&&r.board.rows.some(q=>q.mine&&q.here)){
     const row=r.board.rows.find(q=>q.mine&&q.here),a=r.actors.find(a=>a.id===row.tram);assert(a&&a.dwell>0,'actual platform row must name a real dwelling tram');
     const p=a.parts[0],goal=[p.x+Math.sin(p.angle)*2.5,p.y-Math.cos(p.angle)*2.5];
     await walkSourceRoute({call,step,mark,recordWalkRoute},{goal,label:'tram-door',endpointGap:3,arrived:s=>s.trams.boardable!==null,guard:s=>{tram(s);assert(!s.trams.runtime.active);}});s=await call({op:'status'});
   }else{s=await step({handbrake:true},6);ticks+=6;}
   if(waiting.length<64&&ticks%120===0)waiting.push({ticks,clock:s.progress.clock,board:s.trams.runtime.board,time:s.trams.time});
 }
 const id=s.trams.boardable,actor=s.trams.runtime.actors.find(a=>a.id===id);assert(actor&&actor.pictured&&actor.dwell>0);mark('actual-scheduled-tram-pinned',{...s,tram_wait:{ticks,waiting,id,kind:actor.kind}});
 const before=s.progress.money;s=await call({op:'tram',key:'interact'});assert(tram(s).runtime.active,'new boarding requires genuine inspector/person capacity');s=await step({},1);passenger(s,id);
 s=await call({op:'tram',key:'ticket'});assert.equal(s.progress.money,before-46);assert.equal(s.trams.runtime.pid,null);assert(s.trams.runtime.active);await shot('tram-boarded-third','third');await shot('tram-seated-eye','eye');
 s=await call({op:'tram',key:'next'});const destination=s.trams.runtime.destination;assert(Number.isInteger(destination));const picked=s.trams.runtime.actors.find(a=>a.id===id);assert(destination!==picked.halt,'ordinary next must skip the boarding platform');
 s=await recover(s);let rideTicks=0,worldStart=s.trams.time.world_steps,realStart=s.trams.time.real_frames;const ride=[];
 while(s.trams.runtime.active){assert(rideTicks<7200,'real scheduled ride did not reach selected next stop');const a=passenger(s,id);assert.equal(s.trams.runtime.destination,destination);assert(s.progress.money===before-46);assert(!s.police.active);s=await step({run:true},6);rideTicks+=6;if(ride.length<64&&rideTicks%120===0)ride.push({ticks:rideTicks,clock:s.progress.clock,station:a.station,speed:a.speed,halt:a.halt,time:s.trams.time,hold:s.trams.hold});}
 assert(s.trams.time.world_steps-worldStart>s.trams.time.real_frames-realStart,'ordinary Shift must advance all genuine fixed world substeps');assert(!s.game.driving&&!s.game.boarding.play&&s.ground_ready&&!s.blocked);assert.equal(s.trams.runtime.alightings,1);assert.equal(s.trams.runtime.boardings,1);assert.equal(s.progress.money,before-46);assert(s.trams.runtime.actors.some(a=>a.id===id&&!a.rider));assert(Math.hypot(s.game.walker.x-NEXT[0],s.game.walker.y-NEXT[1])<45,'alight must use the actual next platform district');
 mark('real-tram-supported-arrival',{...s,tram_ride:{id,kind:actor.kind,destination,rideTicks,ride,waiting}});await shot('tram-arrival-eye','eye');await shot('tram-arrival-top','overhead');return{completed:true,id,kind:actor.kind,destination,waiting_real_ticks:ticks,ride_real_ticks:rideTicks,expected_money:before-46,initial,arrival:[s.game.walker.x,s.game.walker.y],other_lines_qualified:false,audio_output_qualified:false};
}
export function selfTest(){const s={pause_menu:{scene_epoch:3},game:{driving:false,boarding:{play:null},walker:{x:1,y:2}},trams:{requested:true,ready:true,profile:'native_known_praha_line_14_ref_15',error:null,gpu_error:null,runtime:{epoch:3,fault:null,active:true,vehicle:17,actors:[{id:17,rider:true,parts:[{x:0,y:0,angle:0},{x:1,y:2,angle:0},{x:3,y:4,angle:0}]}]}}};assert.equal(passenger(s,17).id,17);assert.throws(()=>passenger(s,18));const foreign=structuredClone(s);foreign.trams.runtime.epoch++;assert.throws(()=>tram(foreign));}
