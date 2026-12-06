// Ordinary P2 passenger controls against the actual whole ferry owner.
import assert from 'node:assert/strict';
import {sourceDetailPolicy,detailShots} from './rust-source-detail-reach.mjs';
export const P2_SHORE=[-5008.19366093741,7034.125356250363];
export const P2_START=[P2_SHORE[0],P2_SHORE[1]+5];
export function ferry(s){
 const f=s.ferry;assert(f?.requested&&f.ready&&!f.error&&!f.gpu_error,JSON.stringify(f));
 assert.equal(f.profile,'actual_source_ferries');assert.equal(f.epoch,s.pause_menu.scene_epoch);
 assert(f.lines?.length===5&&f.lines[1].ref==='P2'&&f.lines[1].allYear&&f.poses?.length===5);
 assert(f.render&&f.render.bytes<=4*1024*1024);assert(!s.game.driving&&!s.game.boarding.play);
 return f;
}
export function seated(s){
 const f=ferry(s),id=f.rider,p=f.poses.find(([n])=>n===id)?.[1],floor=f.standing;
 assert(f.active&&id===1&&p&&floor&&floor.headroom>=1.75&&floor.corners?.length===4);
 assert.equal(floor.height,p.z+1.1);assert.deepEqual(floor.point,[p.x,p.y]);
 assert.equal(s.game.walker.x,p.x);assert.equal(s.game.walker.y,p.y);
 assert(Math.abs(s.game.walker.vx-p.vx*f.scale)<1e-8&&Math.abs(s.game.walker.vy-p.vy*f.scale)<1e-8);
 return p;
}
export function p2Clock(line){
 assert(line.ref==='P2'&&line.allYear&&line.legs.length===1);
 let length=0;for(let i=1;i<line.legs[0].length;i++){const a=line.legs[0][i-1],b=line.legs[0][i];length+=Math.hypot(b[0]-a[0],b[1]-a[1]);}
 assert(Math.abs(length-164.201888143903)<1e-6,'use actual P2 course');
 const period=2*(75+length/2.4+2.4/.25),start=line.hours[0]*3600;
 return start+Math.floor((43200-start)/period)*period+5;
}
export function checkStock(s){if(s.startup_stock){assert(s.startup_stock.committed&&s.startup_stock.foot);assert.equal(s.startup_stock.epoch,s.pause_menu.scene_epoch);if(s.startup_stock.hatch_constructor_draws){const a=s.startup_stock.hatch_constructor_draws,b=s.startup_stock.starter.constructor_draws;assert(a.length===2&&a[1]-a[0]===2,'Source startup Hatch needs paint then weighted engine');assert(b?.length===2&&b[0]===a[1]&&b[1]-b[0]===1,'Source Bike must immediately follow actual Hatch constructor');assert(/^#[0-9a-f]{6}$/i.test(s.startup_stock.hatch_paint));}assert.equal(s.police.body_presence.original,!s.startup_stock.omitted,'whole-scene stock follows actual Source constructor/omission');}else assert.equal(s.police.body_presence.original,true,'legacy whole-scene Source startup stock');}
export function sourceRestoreData(actual,saved){assert(actual&&Number.isFinite(actual.at)&&actual.at>=saved.at);const{at:actualAt,...a}=actual,{at:savedAt,...b}=saved;assert.deepEqual(a,b,'menu autosave changed Source data beyond its new capture timestamp');}
export async function observeFerry({call,step,mark,shot,pauseResume,saveMidRide}){
 shot=detailShots(shot,'ferry',50,undefined);
 let s=await call({op:'status'});ferry(s);sourceDetailPolicy(s,'ferry',50,undefined);
 // This authored bank has no isolated-tile WalkingWay. Use the same Eye
 // orbit/throttle pattern as the existing local-obstacle helper, with actual
 // surface probes; never fabricate a Way or navigation/access certificate.
 const approach={kind:'ordinary five-metre bank walk; no WalkingWay certificate',from:[s.game.walker.x,s.game.walker.y],goal:P2_SHORE,surface_queries:0,steps:0};
 for(let n=0;n<=20;n++){const q=[P2_START[0],P2_START[1]+(P2_SHORE[1]-P2_START[1])*n/20];for(const d of [[0,0],[.3,0],[-.3,0],[0,.3],[0,-.3]]){const g=await call({op:'surface',x:q[0]+d[0],y:q[1]+d[1],level:0});assert(g.ready&&g.water===false&&g.cell!==255,'real P2 bank footprint unavailable');approach.surface_queries++;}}
 await call({op:'view',view:'eye'});let best=Infinity,stalled=0;
 while(Math.hypot(s.game.walker.x-P2_SHORE[0],s.game.walker.y-P2_SHORE[1])>.2){ferry(s);assert(!s.ferry.active&&s.game.walker_support.level===0&&!s.game.walker.flight&&s.game.walker.down<=0);const w=s.game.walker,d=Math.hypot(w.x-P2_SHORE[0],w.y-P2_SHORE[1]);assert(approach.steps<600&&stalled<180,'bounded ordinary P2 bank walk obstructed');const h=Math.atan2(P2_SHORE[1]-w.y,P2_SHORE[0]-w.x)-w.h;await call({op:'orbit',yaw:Math.atan2(Math.sin(h),Math.cos(h)),pitch:0});s=await step({throttle:Math.min(.4,d*1.5/3.6)},1);approach.steps++;if(d<best-.02){best=d;stalled=0;}else stalled++;}
 s=await step({},1);mark('ferry-p2-ordinary-bank-approach',{...s,courier_walk:approach});
 s=await call({op:'status'});let waiting=0;
 while(s.ferry.near!==1){assert(waiting<18000,'actual P2 not at reachable landing');s=await step({},6);waiting+=6;ferry(s);}
 assert.equal(s.ferry.poses[1][1].stop,0);const money=s.progress.money;
 s=await call({op:'ferry',key:'interact'});assert(s.ferry.active&&s.ferry.rider===1);
 s=await step({},1);seated(s);s=await call({op:'ferry',key:'ticket'});assert.equal(s.progress.money,money-46);assert.equal(s.ferry.pid,null);
 await shot('ferry-p2-deck-third','third');await shot('ferry-p2-deck-eye','eye');await shot('ferry-p2-deck-top','overhead');
 s=await call({op:'status'});const clock=s.progress.clock,before=structuredClone(s.ferry.time);let frames=0,movingE=false,mid=false;
 while(seated(s).stop!==1){const p=seated(s);assert.equal(s.progress.money,money-46);assert(frames<14400,'real P2 opposite landing not reached');
  if(p.stop===null&&!movingE){s=await call({op:'ferry',key:'interact'});assert(s.ferry.active&&s.ferry.rider===1,'moving E must preserve actual ferry');movingE=true;}
  if(p.stop===null&&!mid&&Math.hypot(p.x+5010.8,p.y-7023.7)>40){await shot('ferry-p2-crossing-eye','eye');s=await call({op:'status'});seated(s);await saveMidRide(money-46);s=await pauseResume(s);seated(s);mid=true;}
  s=await step({run:true},6);frames+=6;
 }
 assert(mid&&movingE&&s.progress.clock>clock);assert(s.ferry.time.world_steps-before.world_steps>s.ferry.time.real_frames-before.real_frames,'Shift must scale the shared clock');
 s=await call({op:'ferry',key:'interact'});assert(!s.ferry.active);s=await step({},1);
 const l=ferry(s).last_landing;assert(l?.ferry===1&&l.stop===1&&l.point.every(Number.isFinite));assert(Math.hypot(l.point[0]+4850.3,l.point[1]-6973.7)<=30.01);
 assert(s.ground_ready&&!s.blocked&&!s.game.walker.flight);assert.equal(s.progress.money,money-46);
 mark('ferry-p2-source-bank-alighting',s);await shot('ferry-p2-podhori-eye','eye');await shot('ferry-p2-podhori-top','overhead');
 return{completed:true,ferry:1,line:'P2',day:338,waiting_real_ticks:waiting,ride_real_ticks:frames,expected_money:money-46,landing:l,mid_ride_source_save:true,source_restore_uses_nearest_walkable_150m:true,performance_qualified:false,audio_output_checked:false};
}
export function selfTest(){const line={ref:'P2',allYear:true,hours:[5.47,22],legs:[[[0,0],[164.201888143903,0]]]};assert(p2Clock(line)>42800&&p2Clock(line)<=43205);assert.deepEqual(P2_START,[P2_SHORE[0],P2_SHORE[1]+5]);assert.throws(()=>p2Clock({...line,allYear:false}));const saved={at:1,lon:14,lat:50,car:null,clock:43200};sourceRestoreData({...saved,at:2},saved);assert.throws(()=>sourceRestoreData({...saved,at:2,lon:15},saved));const state={startup_stock:{committed:true,foot:true,epoch:3,omitted:true},pause_menu:{scene_epoch:3},police:{body_presence:{original:false}}};checkStock(state);assert.throws(()=>checkStock({...state,police:{body_presence:{original:true}}}));}

