// Ordinary Source damage/exit, real brigade response, theft, cannon and save.
import assert from 'node:assert/strict';
import {serviceDents} from './rust-service-dents-check.mjs';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {checkLocalR2} from './rust-rapier-r2-local.mjs';
import {alignOrdinary} from './rust-metro-check.mjs';
import {medicalDriveTargets} from './rust-medical-check.mjs';
import {pursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {usableWay} from './rust-taxi-route-check.mjs';
const same=(a,b)=>a?.slot===b?.slot&&a?.generation===b?.generation;
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
export function fire(s,{ready=false}={}){
 checkLocalR2(s,{ready:ready&&s.physics?.scene?.steps>0});const f=s.fire;
 assert(f?.requested,'actual Source Fire profile absent');
 if(f.render?.body?.buffers>0&&s.car_environment?.renderer?.staged)assert(s.car_environment.renderer.fire_consumer,'Fire material lost the actual shared environment owner');
 assert(!f.error&&!f.gpu_error&&!f.runtime?.fault,'actual Fire owner/assets fault: '+(f.error??f.gpu_error??f.runtime?.fault));
 assert(!s.police?.error&&!s.police?.gpu_error&&!s.police?.runtime?.fault&&!s.police?.arrest?.fault,'required Fire police dependency fault');
 if(f.runtime){assert.equal(f.runtime.profile,'source_fire_brigade');assert(f.runtime.engines.length<=4&&f.runtime.crew.length<=1024);}
 return f;
}
function resources(s){const f=fire(s);assert(f.initialized&&f.assets_ready&&!f.loading&&f.runtime,'actual Fire owner/model preparation incomplete');
 assert(f.render?.body?.buffers>0&&f.render.body.textures>0&&f.render.crew?.buffers>0&&f.render.crew.ids?.length===2,'actual tender/two-role resources absent');return f;}
function owned(s,id){const f=resources(s);assert(same(s.player_vehicle.id,id)&&s.game.car.class==='fire');
 assert(!f.runtime.engines.some(c=>same(c.id,id)),'stolen engine retained a second service authority');
 const body=s.physics.r2.owned_four_wheel;assert(same(body?.id,id)&&body.class==='fire');
 const w=body.readback?.motion;assert(w?.owner===s.physics.epoch&&w.sequence===s.physics.scene.steps&&w.wheel_count===4);
 assert.equal(s.game.car.physical_spec.mass,14000);assert.equal(s.game.car.physical,null);return f;}
async function sourceIgnition(c){
 let s=await c.call({op:'status'});resources(s);const baseline=s.fire.fires.ignitions,epoch=s.physics.epoch;
 // A real fixed-world contact avoids the stochastic moving-patrol chase. This
 // is Mělnická's actual public road and the opposite building's solid segment.
 const tile=JSON.parse(readFileSync(join(c.data,'tiles/52_61.json')));
 const road=tile.drive.find(e=>e.id==='25674673>2100509954>0');
 assert(road?.name==='Mělnická'&&road.pts.some(p=>p[0]===-4196.3&&p[1]===2276.8),'actual Fire run-up road changed');
 const edge=[[-4184.88,2221.96],[-4189.92,2345.69]];
 assert(tile.solid.some(p=>p.some(r=>r.some((v,i)=>samePoint(v,edge[0])&&samePoint(r[(i+1)%r.length],edge[1])))),'actual Fire wall changed');
 let start=[-4230,2274.3],end=[-4185,2277.65],heading=Math.atan2(end[1]-start[1],end[0]-start[0]);
 let cs=Math.cos(heading),sn=Math.sin(heading);const wrap=a=>Math.atan2(Math.sin(a),Math.cos(a));
 let ticks=0;const impacts=[];
 const move=async(input,count=1)=>{s=await c.step(input,count);ticks+=count;fire(s);assert(ticks<18000&&s.physics.epoch===epoch&&s.game.driving&&!s.player_vehicle.id&&!s.police.arrest.active,'ordinary Fire run-up lost Original ownership');return s;};
 for(let n=0;n<300&&speed(s)>.1;n++)await move({handbrake:true});
 let way;for(let n=0;n<600;n++){const q=await c.call({op:'drive_route',x:start[0],y:start[1]});if(q.drive_route.state==='ready'){way=usableWay(q,start,3);break;}await move({handbrake:true},3);}
 assert(way,'actual Mělnická run-up route unavailable');
 let segment=1;const first=way.points[1],h=Math.atan2(first[1]-s.game.car.y,first[0]-s.game.car.x);
 if(Math.abs(wrap(h-s.game.car.h))>Math.PI/2)({s}=await alignOrdinary(s,h,first,{advance:move,mark:c.mark,ordinal:'fire-run-up'}));
 while(segment<way.points.length){const control=pursuit(s,segment,[s.game.car.x,s.game.car.y],way.points,{cruise:4,turnSpeed:1.5,arrival:1.5,earlyCornerBrake:true});if(control.reached){segment++;continue;}await move(control.input,cruiseStepCount(s,way.points[segment],control.input,6));}
 for(let n=0;n<240&&speed(s)>.1;n++)await move({handbrake:true});
 if(Math.abs(wrap(heading-s.game.car.h))>Math.PI/2)({s}=await alignOrdinary(s,heading,start,{advance:move,mark:c.mark,ordinal:'fire-east'}));
 // The three-point turn has real translation. Authenticate the run-up from
 // that actual stopped pose, not the earlier navigation goal.
 start=[s.game.car.x,s.game.car.y];heading=s.game.car.h;cs=Math.cos(heading);sn=Math.sin(heading);
 const wall=[edge[1][0]-edge[0][0],edge[1][1]-edge[0][1]],offset=[edge[0][0]-start[0],edge[0][1]-start[1]],cross=(a,b)=>a[0]*b[1]-a[1]*b[0];
 const denominator=cross([cs,sn],wall),wallDistance=cross(offset,wall)/denominator,wallAlong=cross(offset,[cs,sn])/denominator;
 assert(Number.isFinite(wallDistance)&&wallDistance>20&&wallDistance<60&&wallAlong>0&&wallAlong<1,'real post-turn heading does not meet the authenticated facade');
 end=[start[0]+cs*(wallDistance+2),start[1]+sn*(wallDistance+2)];
 // Authenticate actual ground across the straight body corridor up to the
 // building facade. The intentional terminal wall stays solid and is hit by R2.
 let queries=0;const corridor=[];
 for(let at=0;at<=wallDistance-3;at+=1.5)for(const side of[-1.2,0,1.2]){
  const point=[start[0]+cs*at-sn*side,start[1]+sn*at+cs*side];
  const p=await c.call({op:'surface',x:point[0],y:point[1],level:0});queries++;
  assert(p.ready&&p.level===0&&p.cell===0&&p.water===false&&Number.isFinite(p.height),'actual Fire run-up corridor unavailable');corridor.push(point);
 }
 const noPeople=()=>assert(!s.crowd.state.poses.some(p=>corridor.some(q=>Math.hypot(p.x-q[0],p.y-q[1])<2)),'ordinary Fire run-up awaits a clear public corridor');
 const originalCollisions=s.game.collisions;
 for(let attempt=0;attempt<8&&s.game.car.damage<90;attempt++){
  noPeople();const before={damage:s.game.car.damage,collisions:s.game.collisions};let hit=false;
  for(let n=0;n<1800;n++){
   noPeople();const dx=s.game.car.x-start[0],dy=s.game.car.y-start[1];assert(Math.abs(-sn*dx+cs*dy)<3,'ordinary Fire contact left its real corridor');
   const control=pursuit(s,0,[s.game.car.x,s.game.car.y],[end],{cruise:20,turnSpeed:2,arrival:.05});assert(!control.reached,'actual terminal building produced no contact');await move(control.input,cruiseStepCount(s,end,control.input,6));
   if(s.game.collisions>before.collisions&&s.game.car.damage>before.damage&&speed(s)<1){hit=true;break;}
  }
  assert(hit&&Math.abs(cs*(s.game.car.x-start[0])+sn*(s.game.car.y-start[1])-wallDistance)<4,'actual R2 building contact absent');
  impacts.push({attempt,step:s.physics.scene.steps,point:[s.game.car.x,s.game.car.y],damage:s.game.car.damage,collisions:s.game.collisions});c.mark('fire-source-wall-contact-'+attempt,s);
  if(s.game.car.damage>=90)break;
  // S reverses the same authentic chassis along its verified approach; it does
  // not relocate, repair, replace, add damage or assign a collision receipt.
  for(let n=0;n<1800;n++){
   const dx=s.game.car.x-start[0],dy=s.game.car.y-start[1],along=cs*dx+sn*dy;if(along<=2)break;noPeople();
   assert(Math.abs(-sn*dx+cs*dy)<3&&Math.abs(wrap(s.game.car.h-heading))<Math.PI/2,'ordinary Fire reverse left verified approach');
   const back=Math.max(0,along-6),goal=[start[0]+cs*back,start[1]+sn*back];const control=pursuit(s,0,[s.game.car.x,s.game.car.y],[goal],{reverse:true,cruise:3,turnSpeed:1.2,arrival:.1});await move(control.input??{handbrake:true});
  }
  assert(Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])<5,'ordinary Fire reverse did not return to run-up');
  for(let n=0;n<240&&speed(s)>.1;n++)await move({handbrake:true});
 }
 assert(s.game.car.damage>=90&&s.game.collisions>originalCollisions,'Source Fire needs genuine accumulated collision damage');
 for(let n=0;n<600&&s.fire.fires.ignitions===baseline;n++)await move({handbrake:true});
 const blaze=s.fire.fires.blazes.find(b=>b.key==='Original'&&b.blaze.fuse>=0);assert(blaze&&s.fire.fires.ignitions>baseline,'actual Source ignition absent');
 const receipt={epoch,step:s.physics.scene.steps,point:[s.game.car.x,s.game.car.y],damage:s.game.car.damage,collisions:s.game.collisions,fuse:blaze.blaze.fuse,road:road.id,wall:edge,run_up:{start,heading,wallDistance},queries,impacts,steps:ticks};
 c.mark('fire-real-source-ignition',s);return receipt;
}
function samePoint(a,b){return a?.length===2&&a[0]===b[0]&&a[1]===b[1];}

export async function observeFire(c,validator,options={}){
 const{call,step,shot,mark,walkTo,profile,data:mapData,index}=c;const ignition=await sourceIgnition(c);let s=await call({op:'status'});
 s=await call({op:'interact'});for(let n=0;n<420&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.game.boarding.play,'genuine burning-car exit failed');
 const h=s.game.car.h,exit=[s.game.walker.x,s.game.walker.y];
 s=await walkTo([exit[0]-Math.cos(h)*18,exit[1]-Math.sin(h)*18],'fire-real-blast-clearance');
 let engine=null,ticks=0;
 while(!engine||engine.crew){assert(ticks<10800,'genuine brigade did not reach actual damaged car');s=await step({},6);ticks+=6;resources(s);
  assert(!s.police.arrest.active,'actual police arrested player before Fire observation');
  engine=s.fire.runtime.engines.find(e=>e.target==='Original'&&!e.wrecked&&e.speed<.25);
 }
 const id=structuredClone(engine.id),crew=s.fire.runtime.crew.filter(p=>same(p.car,id));assert.equal(crew.length,3,'actual three-person Fire crew absent');
 assert.deepEqual(crew.map(p=>p.member).sort(),[0,1,2]);const crewIds=crew.map(p=>structuredClone(p.id));
 const door=engine.entry_points.toSorted((a,b)=>Math.hypot(a[0]-s.game.walker.x,a[1]-s.game.walker.y)-Math.hypot(b[0]-s.game.walker.x,b[1]-s.game.walker.y))[0];
 s=await walkTo(door,'fire-real-engine-door');
 for(let n=0;n<3600&&!s.fire.runtime.crew.some(p=>same(p.car,id)&&p.spraying);n++)s=await step({},1);
 assert(s.fire.runtime.crew.some(p=>same(p.car,id)&&p.spraying),'genuine firefighters did not hose the real target');
 await call({op:'pause',value:true});
 for(const view of['third','eye','overhead']){const p=await shot('fire-working-'+view,view);resources(p);
  assert(p.capture_draw.fire_engine_instances>0&&p.capture_draw.fire_person_instances>=3,'actual tender/crew draws missing');
  for(const person of crew){const key=person.id.generation*2**32+person.id.slot+3;assert(p.fire.render.crew.ids[person.member===1?1:0]?.includes(key),'Source member-selected male10/male17 role absent');}}
 const before=await call({op:'status'}),generation=before.graphics.generation;await call({op:'gpu_destroy'});await c.ready('fire-retained-brigade',generation);
 s=await call({op:'status'});resources(s);assert.deepEqual(s.fire.runtime.engines,before.fire.runtime.engines);assert.deepEqual(s.fire.runtime.crew,before.fire.runtime.crew);assert.deepEqual(s.fire.fires,before.fire.fires);
 await call({op:'pause',value:false});mark('fire-real-crew-and-recovery',s);
 s=await call({op:'interact'});assert(same(s.player_vehicle.id,id),'ordinary E selected another actual vehicle');
 for(let n=0;n<420&&(!s.game.driving||s.game.boarding.play);n++)s=await step({handbrake:true},1);owned(s,id);
 assert(crewIds.every(id=>s.fire.runtime.crew.some(p=>same(p.id,id)&&p.chase>0)),'same crew did not react to actual theft');
 const pad=async buttons=>call({op:'pad_step',connected:true,focused:true,axes:[0,0,0,0],buttons,triggers:[0,0],count:1});
 for(const expected of['siren','off','lights']){s=await pad(1<<11);s=await pad(0);assert.equal(owned(s,id).owned.beacon,expected);}
 const tank=s.fire.cannon.tank;for(let n=0;n<30;n++){s=await pad(1<<5);owned(s,id);}s=await pad(0);
 assert(s.fire.cannon.tank<tank&&s.fire.cannon.jet===null,'ordinary held F did not consume and stop real water');
 await shot('fire-owned-third','third');s=await shot('fire-owned-eye','eye');serviceDents(s,s.fire.owned.draw_dents);await shot('fire-owned-overhead','overhead');
 if(options.job)return{ignition,engine:id,crew:crewIds,job:await options.job(c,validator),genuine_brigade_theft_reused:true};
 const drivePreflight=medicalDriveTargets(mapData,index,s);drivePreflight.queries=[];let way;
 for(const {point:goal,edge}of drivePreflight.targets){
  let q;for(let n=0;n<120;n++){q=await call({op:'drive_route',x:goal[0],y:goal[1]});if(['ready','no_route'].includes(q.drive_route.state))break;s=await step({handbrake:true},1);owned(s,id);}
  const r=q.drive_route;drivePreflight.queries.push({goal,edge,state:r.state,reached:r.reached,gap:r.gap,length:r.length});
  if(r.state==='ready'&&r.reached&&r.gap<=3&&r.length>=20&&r.length<=300){way=usableWay(q,goal,3);drivePreflight.selected={goal,edge};break;}
 }
 assert(way,'actual heavy drive directions unavailable: '+JSON.stringify(drivePreflight));const start=[s.game.car.x,s.game.car.y];let segment=1,driven=0;
 while(segment<way.points.length&&driven<3600){const input=pursuit(s,segment,start,way.points,{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,radius:s.game.car.physical_spec.radius,cruise:3.5,turnSpeed:1.2,arrival:2.5,earlyCornerBrake:true});if(input.reached){segment++;continue;}s=await step(input.input,1);driven++;owned(s,id);}
 assert(segment===way.points.length&&Math.hypot(s.game.car.x-start[0],s.game.car.y-start[1])>10,'ordinary heavy R2 drive incomplete');
 for(let n=0;n<300&&speed(s)>.1;n++)s=await step({handbrake:true},1);
 const slot='hand:2',count=s.save.completed;s=await call({op:'save',slot});const until=Date.now()+15000;
 while(s.save.busy||s.save.completed===count){assert(Date.now()<until,'owned Source fire save did not finish');await new Promise(r=>setTimeout(r,20));s=await call({op:'status'});}
 const data=validator.upgrade(JSON.parse(readFileSync(join(profile,'kv-'+Buffer.from('save:'+slot).toString('hex')+'.json'))));
 assert(data?.car?.type==='fire'&&data.car.paint==='#c4161c');assert.equal(data.car.damage,s.game.car.damage);assert(!('crew'in data.car)&&!('id'in data.car)&&!('beacon'in data.car));
 mark('fire-owned-source-save',s);
 // The ordinary saved-games dialog performs the genuine Source-owned restore,
 // including a new lease/Scene epoch. Runtime crew/beacons are not save fields.
 s=await call({op:'pause_menu',action:'toggle'});
 for(let n=0;n<5&&s.pause_menu.state.selected!==2;n++)s=await call({op:'pause_menu',action:'down'});
 assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});
 const listed=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await new Promise(r=>setTimeout(r,20));}while(Date.now()<listed);
 assert(s.saved_games.state.open&&s.saved_games.operation==='Idle');
 for(let n=0;n<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==slot;n++)s=await call({op:'saved_games',action:'down'});
 assert.equal(s.saved_games.state.selected_slot,slot);const epoch=s.pause_menu.scene_epoch;
 await call({op:'saved_games',action:'activate'});await call({op:'saved_games',action:'activate'});s=await c.ready('fire-owned-source-reload');
 assert.equal(s.pause_menu.scene_epoch,epoch+1);const restored=structuredClone(s.player_vehicle.id);assert(restored);
 s=await step({handbrake:true},1);owned(s,restored);assert.equal(s.game.car.damage,data.car.damage);assert.equal(s.fire.owned.beacon,'lights');
 await shot('fire-source-restored-third','third');mark('fire-owned-source-reload',s);
 s=await call({op:'interact'});for(let n=0;n<420&&(s.player_vehicle.id||s.game.boarding.play);n++)s=await step({},1);
 assert(!s.game.driving&&!s.player_vehicle.id);assert(s.player_vehicle.loose_cabins.some(v=>same(v.id,restored)&&v.empty&&v.car.class==='fire'));
 await c.saved('hand:1');await c.menuReload('fire-foot-menu-reload');
 return{ignition,engine:id,crew:crewIds,driven_steps:driven,source_owned_slot:slot,drive_preflight:drivePreflight,forced_encounter:false,all_map_qualified:false,audio_output_qualified:false,visual_review_required:true};
}
