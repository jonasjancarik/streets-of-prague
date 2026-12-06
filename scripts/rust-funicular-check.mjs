// Actual cable/station observer for Root's combined candidate. No actor, clock,
// money, geometry or position writes; all actions are ordinary controls.
import assert from 'node:assert/strict';
import {sourceDetailPolicy,detailShots} from './rust-source-detail-reach.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {trafficDetours} from './rust-bus-traffic-walk.mjs';
import {doorstepDetours} from './rust-rapier-underpass-tree-walk.mjs';
import {currentLanding} from './rust-bus-passenger-check.mjs';
export const UJEZD=[-4441.987885196978,2558.2000007986417];
// The real549m/59point route exceeds the courier's default120sim-second budget.
// Admit once from its qualified actual Way; never relax collision/stall/wall guards.
export function funicularWalkingAllowance(way,consumed=0){
 assert(Number.isFinite(way.length)&&way.length>0&&Number.isFinite(way.start_gap)&&way.start_gap>=0&&way.points?.length>=2);
 const minimum_speed=2.5,point_settle_seconds=way.points.length*.15,settle_seconds=10;
 const max_steps=Math.max(7200,consumed+Math.ceil(60*((way.length+way.start_gap)/minimum_speed+point_settle_seconds+settle_seconds)));
 assert(max_steps<=18000,'actual funicular approach exceeds finite300sim-second allowance');
 return{profile:'funicular_actual_first_way',max_steps,first_way_length:way.length,start_gap:way.start_gap,points:way.points.length,minimum_speed,point_settle_seconds,settle_seconds,hard_max_steps:18000};
}

export function funicular(s){const f=s.funicular;assert(f?.requested&&f.ready&&!f.error&&!f.gpu_error,JSON.stringify(f));assert.equal(f.profile,'native_known_actual_source_funiculars');assert.equal(f.epoch,s.pause_menu.scene_epoch);assert(f.cars?.length===3&&f.lines?.length===2&&f.runtime.poses.length===3&&f.render?.bytes<=4*1024*1024);assert(f.cars.every((c,id)=>c.id===id));if(f.rail?.requested&&f.active){const body=s.physics?.r2?.rail_readbacks?.find(b=>b.key.epoch===f.epoch&&b.key.car===f.runtime.rider&&b.key.part===0),pose=f.runtime.poses[f.runtime.rider];assert(body,'actual active car must own a same-epoch Rapier body');assert(Math.hypot(body.matrix[3][0]-pose.point[0],body.matrix[3][1]-pose.height,body.matrix[3][2]+pose.point[1])<.03,'Source target and actual rigid body must agree');assert(s.physics.aggregate_owner_record_reservation_bytes<=s.physics.owner_record_reservation_bytes);}return f;}
export function seated(s,id){const f=funicular(s),p=f.runtime.poses[id],floor=f.standing;assert(f.active&&f.runtime.rider===id&&!s.game.driving&&!s.game.boarding.play);assert(p.visible&&floor&&Number.isInteger(floor.floor)&&floor.floor>=0&&floor.floor<8&&floor.headroom>=1.75&&floor.corners?.length===4&&floor.corners.flat().every(Number.isFinite),'actual cabin geometry must supply a standing volume');assert(s.game.walker.x===floor.point[0]&&s.game.walker.y===floor.point[1],'same clock-owned car floor must own the attachment');assert(Math.hypot(floor.point[0]-p.point[0],floor.point[1]-p.point[1])<10&&Math.abs(floor.height-p.height)<5,'authenticated cabin bounds');assert(Math.abs(s.game.walker.vx-p.velocity[0]*f.runtime.scale)<1e-8&&Math.abs(s.game.walker.vy-p.velocity[1]*f.runtime.scale)<1e-8);return p;}
export async function observeFunicular({call,step,mark,shot,recordWalkRoute,pauseResume=async s=>s,stationPassages=false}){
 shot=detailShots(shot,'funicular',50,undefined);
 let s=await call({op:'status'});funicular(s);sourceDetailPolicy(s,'funicular',50,undefined);assert(!s.game.driving&&!s.funicular.active);
 const cars=trafficDetours(),steps=doorstepDetours(),onObstruction=async c=>await cars.onObstruction(c)||await steps.onObstruction(c);
 await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:UJEZD,label:'funicular-ujezd-south',endpointGap:.5,onObstruction,stepAllowance:funicularWalkingAllowance,
  arrived:s=>Math.hypot(s.game.walker.x-UJEZD[0],s.game.walker.y-UJEZD[1])<.4,guard:s=>{funicular(s);assert(!s.funicular.active);}});
 s=await call({op:'status'});let waiting=0;
 while(s.funicular.near===null||s.funicular.cars[s.funicular.near]?.line!==0||s.funicular.runtime.poses[s.funicular.near]?.stop!==0){assert(waiting<18000,'actual Petřín car did not reach open Újezd station');s=await step({},6);waiting+=6;funicular(s);}
 const id=s.funicular.near,money=s.progress.money;mark('funicular-actual-ujezd-car',s);s=await call({op:'funicular',key:'interact'});assert(s.funicular.active&&s.funicular.runtime.rider===id);s=await step({},1);seated(s,id);
 s=await call({op:'funicular',key:'ticket'});assert.equal(s.progress.money,money-46);assert.equal(s.funicular.pid,null);s=await shot('funicular-boarded-third','third');await shot('funicular-boarded-eye','eye');await shot('funicular-boarded-top','overhead');s=await call({op:'status'});s=await pauseResume(s);
 const before=structuredClone(s.funicular.time),clock=s.progress.clock;let frames=0,movingE=false,midPaused=false;
 while(true){const p=seated(s,id);assert.equal(s.progress.money,money-46);if(p.stop===2)break;assert(frames<14400,'real Petřín endpoint not reached');if(p.stop===null&&!movingE){const rider=s.funicular.runtime.rider;s=await call({op:'funicular',key:'interact'});assert(s.funicular.active&&s.funicular.runtime.rider===rider,'E while moving must remain on the actual car');movingE=true;}if(p.stop===1)midPaused=true;s=await step({run:true},6);frames+=6;}
 assert(movingE&&s.progress.clock>clock);assert(s.funicular.time.world_steps-before.world_steps>s.funicular.time.real_frames-before.real_frames,'Shift must scale the one common world clock');const posed=s.funicular.runtime.poses[id];assert(Math.hypot(posed.point[0]+4924.72,posed.point[1]-2484.92)<1e-6);s=await call({op:'funicular',key:'interact'});assert(!s.funicular.active);s=await step({},1);
 const f=funicular(s),l=f.last_landing;assert(l?.car===id&&l.line===0&&l.stop===2);assert.equal(f.runtime.boardings,1);assert.equal(f.runtime.alightings,1);currentLanding(s,l,1);assert(Math.hypot(l.exit[0]-l.point[0],l.exit[1]-l.point[1])<=60+1e-8);assert.equal(s.progress.money,money-46);mark('funicular-ordinary-supported-petrin-alighting',s);await shot('funicular-petrin-eye','eye');await shot('funicular-petrin-top','overhead');
 if(stationPassages){
  assert(s.passages?.material_ready&&!s.passages.material_error,'actual Source passage material must be ready');
  const tile=s.passages.tiles?.find(t=>t.ticket?.tile?.[0]===49&&t.ticket?.tile?.[1]===62);assert(tile?.source_ground&&tile.source.ready&&tile.source.parents>0&&tile.source.lining_triangles>0,'same real station tile must publish the complete passage');
  assert.deepEqual(l.exit,l.point,'original Source side exit now lands on the genuine platform');assert(s.game.walker_support.gz>145&&s.game.walker_support.gz<146,'actual platform support, not down-bank fallback');
  await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:[-4922.48,2474.01],label:'funicular-petrin-actual-passage-out',endpointGap:.5,onObstruction,arrived:s=>Math.hypot(s.game.walker.x+4922.48,s.game.walker.y-2474.01)<.4,guard:s=>{funicular(s);assert(!s.funicular.active);}});
  s=await call({op:'status'});mark('funicular-petrin-passage-ordinary-walkout',s);await shot('funicular-petrin-passage-out-eye','eye');await shot('funicular-petrin-passage-out-top','overhead');
 }
 return{completed:true,car:id,line:0,station:2,station_passage_walkout:stationPassages,waiting_real_ticks:waiting,ride_real_ticks:frames,expected_money:money-46,landing:l,mid_station_observed:midPaused,inherited_car1_middle_stop_limit:true,rail_r2_contacts_qualified:false,audio_output_qualified:false};
}
export function selfTest(){const poses=Array.from({length:3},()=>({point:[1,2],height:0,velocity:[0,0],visible:true})),s={pause_menu:{scene_epoch:3},game:{driving:false,boarding:{play:null},walker:{x:1,y:2,vx:0,vy:0}},funicular:{requested:true,ready:true,profile:'native_known_actual_source_funiculars',epoch:3,standing:{floor:0,point:[1,2],height:.5,headroom:2,corners:[[0,.5,-1],[2,.5,-1],[2,.5,-3],[0,.5,-3]]},cars:[{id:0},{id:1},{id:2}],lines:[{},{}],runtime:{poses,rider:1,scale:1},render:{bytes:1500000},active:true}};seated(s,1);assert.throws(()=>seated(s,0));const wrong=structuredClone(s);wrong.funicular.epoch++;assert.throws(()=>funicular(wrong));const moved=structuredClone(s);moved.game.walker.x++;assert.throws(()=>seated(moved,1));const roof=structuredClone(s);roof.funicular.standing.headroom=1;assert.throws(()=>seated(roof,1));}
if(process.argv[1]?.endsWith('rust-funicular-check.mjs')&&process.argv.includes('--self-test')){selfTest();console.log('Funicular actual clock-owner/station observer contracts passed; no device.');}
