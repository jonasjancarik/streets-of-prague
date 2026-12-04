import {sceneBudget} from './rust-physics-scene-budget.mjs';
// Actual canonical mature-stem contacts during the existing bin encounter.
// No extra route, body, placement, movement, solver or event command.
import assert from'node:assert/strict';
import{pursuit}from'./rust-driving-controls.mjs';
const same=(a,b)=>a?.generation===b?.generation&&a?.tile?.[0]===b?.tile?.[0]&&a?.tile?.[1]===b?.tile?.[1];
const finite=(a,n)=>Array.isArray(a)&&a.length===n&&a.every(Number.isFinite);
export function trunkReceipt(s,{required=false}={}){
 const p=s.physics,t=p?.trunks;
 assert(['canonical_mature_broadleaf_lower_stems','canonical_mature_broadleaf_wood','canonical_broadleaf_wood_source_snap'].includes(t?.profile)&&!t.wait,'actual mature-wood bank unavailable');
 const full=t.profile==='canonical_mature_broadleaf_wood'||t.profile==='canonical_broadleaf_wood_source_snap';
 assert.equal(t.capacity,t.profile==='canonical_broadleaf_wood_source_snap'?16:2);assert(t.active.length<=t.capacity);
 if(full){assert.equal(t.upper_wood,true);assert.equal(t.shape_bytes_per_tree_max,431552);assert(t.active.every(a=>[320896,431552].includes(a.shape_bytes)||(t.source_root_contact&&a.horizontal_source_proxy===true&&[1,2].includes(a.source_kind)&&a.shape_bytes===128)||(t.profile==='canonical_broadleaf_wood_source_snap'&&a.shape_bytes===0&&Number.isFinite(a.fall_s)&&a.fall_s>=0&&a.fall_s<=1.2)));assert.equal(t.shape_bytes,t.active.reduce((n,a)=>n+a.shape_bytes,0));}
 else assert.equal(t.shape_bytes,t.active.length*22640);
 assert(t.records_bytes<16*1024);sceneBudget(p);
 assert.equal(t.shared_model_counted_by,'App.standing_source');
 assert.equal(t.shared_model_bytes,s.standing_trees.model_cpu_bytes,'actual shared canonical model changed');
 const r=t.last_wall;
 if(!r){assert(!required,'no genuine mature-trunk Wall contact observed');return null;}
 assert(r.epoch===p.epoch&&Number.isSafeInteger(r.sequence)&&r.sequence>0&&r.sequence<=p.scene.steps);
 assert(Number.isSafeInteger(r.ordinal)&&r.ordinal>=0&&p.installed.some(ticket=>same(ticket,r.ticket)),'real trunk source owner retired/replaced');
 assert(r.source_digest?.length===32&&r.source_digest.every(v=>Number.isInteger(v)&&v>=0&&v<=255));
 for(const field of['point','normal','impulse'])assert(finite(r[field],3));
 assert(Math.abs(Math.hypot(...r.normal)-1)<1e-6&&Math.hypot(...r.impulse)>0&&r.closing_speed>1.2);
 assert(Math.abs(r.damage-Math.max(0,r.closing_speed-3)*.85)<1e-10&&s.game.car.damage>=r.damage-1e-9);
 const audio=s.audio.crashes.recent.filter(e=>e.epoch===r.epoch&&e.kind==='wall'&&e.a===s.audio.car_key
  &&e.b===null&&Math.hypot(e.point[0]-r.point[0],e.point[1]+r.point[2])<1e-6&&Math.abs(e.speed-r.closing_speed)<1e-9);
 assert.equal(audio.length,1,'same existing Native Wall audio submission absent or duplicated');
 assert.equal(audio[0].mass,s.game.car.physical_spec.mass);
 return{contact:structuredClone(r),audio:structuredClone(audio[0]),active:structuredClone(t.active),shape_bytes:t.shape_bytes,
  canonical_lower_stem:true,falling:false,upper_wood:full,contact_region:'not classified by this existing route observer',destruction:false,audio_output_measured:false};
}
export function trunkCapture(s){
 const r=trunkReceipt(s,{required:true});
 assert(s.capture_draw.standing_tree_instances>0&&s.capture_draw.standing_tree_draws>0,'actual standing picture absent');
 return{...r,draw:s.capture_draw,view:s.game.view,visual_review_required:true};
}
// Real mapped-road staging, followed by bounded local curb controls. Surface
// spots are support/obstruction samples, NOT a path/collider certificate.
export function roadTrunkPlan(source){
 const p=source.trunk_approach;assert(p?.road?.id==='25674694>7874933580>0'&&p.road.level===0&&p.road.points.length===2&&finite(p.tree,2));
 const[a,b]=p.road.points;assert(finite(a,2)&&finite(b,2)&&b[1]>a[1]);
 const atY=p.tree[1]+7,t=(atY-a[1])/(b[1]-a[1]);assert(t>0&&t<1);
 const roadPoint=[a[0]+(b[0]-a[0])*t,atY];
 const join=source.contact_reverse_source?.segment?.[1];assert(finite(join,2));
 assert(Math.hypot(p.tree[0]-roadPoint[0],p.tree[1]-roadPoint[1])<12,'actual local curb approach exceeds scope');
 return{tile:[...p.tile],tree:[...p.tree],road:structuredClone(p.road),road_fraction:t,road_point:roadPoint,join:[...join]};
}
export async function approachRoadTrunk({call,step,inspect,mark,drive,source}){
 let s=await call({op:'status'});inspect(s);
 const existing=trunkReceipt(s);if(existing)return{status:s,receipt:{needed:false,contact:existing.contact}};
 const plan=roadTrunkPlan(source),start={point:[s.game.car.x,s.game.car.y],steps:s.physics.scene.steps,epoch:s.physics.epoch};
 const bounds={ticks:6000,travel:100,local_ticks:1800,local_travel:16,local_speed:2.8,probes:1200,wall_ms:120000};
 const until=Date.now()+bounds.wall_ms,roadTrace=[],curbTrace=[],returnTrace=[],samples=[];
 let last=[s.game.car.x,s.game.car.y],travel=0,localTravel=0,probes=0,localTicks=0,maximumSpeed=0,lastInput=null,selected=null;
 const remember=(path,point)=>{if(!path.length||Math.hypot(point[0]-path.at(-1)[0],point[1]-path.at(-1)[1])>=1){assert(path.length<64,'bounded actual approach trace');path.push([...point]);}};
 async function sample(){
  const c=s.game.car,level=s.game.car_support.level??0;assert.equal(level,0,'road27 actual support left level0');
  const points=[];for(const off of[-c.interaction_geometry.width/2,0,c.interaction_geometry.width/2]){
   assert(++probes<=bounds.probes,'bounded road27 Surface queries');
   const point=[c.x-Math.sin(c.h)*off,c.y+Math.cos(c.h)*off];
   const p=await call({op:'surface',x:point[0],y:point[1],level});points.push({point,ready:p.ready,level:p.level,cell:p.cell,height:p.height});
   assert(p.ready&&p.level===0&&p.cell===0&&Number.isFinite(p.height),'actual road27 center/side support sample obstructed/unready');
  }
  if(samples.length===16)samples.shift();samples.push({steps:s.physics.scene.steps,points});
 }
 async function watch(v,path,local=false){
  s=v;inspect(s);assert.equal(s.physics.epoch,start.epoch);assert(s.game.driving&&!s.game.boarding.play);
  assert(Date.now()<until&&s.physics.scene.steps-start.steps<=bounds.ticks,'bounded road27 controls exhausted');
  const point=[s.game.car.x,s.game.car.y],d=Math.hypot(point[0]-last[0],point[1]-last[1]);travel+=d;if(local)localTravel+=d;last=point;
  assert(travel<=bounds.travel&&localTravel<=bounds.local_travel,'bounded road27 actual travel exhausted');
  assert(!s.physics.poses.some(p=>p.detached&&p.proxy_contact),'actual detached bin obstructs the selected tree approach');
  const prior=path.at(-1);remember(path,point);if(!prior||prior!==path.at(-1))await sample();
 }
 try{
  assert(s.physics.poses.filter(p=>p.detached).every(p=>p.sleeping&&!p.proxy_contact),'bin must naturally settle clear BEFORE the road27 maneuver');
  await drive([plan.join],-1,'r2-trunk-return-to-actual-petrinska',(v)=>watch(v,roadTrace));
  roadTrace.length=0;s=await call({op:'status'});last=[s.game.car.x,s.game.car.y];remember(roadTrace,last);await sample();
  await drive([plan.road_point],1,'r2-trunk-actual-janackovo-stage',(v)=>watch(v,roadTrace));
  s=await call({op:'status'});last=[s.game.car.x,s.game.car.y];remember(roadTrace,last);remember(curbTrace,last);
  const from=[...last];
  while(localTicks<bounds.local_ticks&&Date.now()<until){
   const active=s.physics.trunks.active.find(t=>Math.hypot(t.root[0]-plan.tree[0],t.root[2]-plan.tree[1])<.001&&same(t.ticket,{tile:plan.tile,generation:t.ticket.generation}));
   if(active)selected={ticket:structuredClone(active.ticket),ordinal:active.ordinal,root:[...active.root],yearly:active.yearly};
   const c=s.game.car,speed=Math.hypot(c.vx,c.vy);assert(speed<=bounds.local_speed,'actual road27 curb speed bound');
   const travel={...s,game:{...s.game,car:{...c,h:c.h+Math.PI}}};
   const control=pursuit(travel,0,from,[plan.tree],{wheelbase:c.axles.front-c.axles.rear,radius:c.physical_spec.radius,cruise:1.9,turnSpeed:1.6,arrival:.05});
   assert(!control.reached,'tree center reached without actual solved Wall');lastInput={throttle:-control.input.throttle,steer:-control.input.steer,cap:2};
   s=await step(lastInput,1);localTicks++;await watch(s,curbTrace,true);maximumSpeed=Math.max(maximumSpeed,Math.hypot(s.game.car.vx,s.game.car.vy));assert(maximumSpeed<=bounds.local_speed);
   const receipt=trunkReceipt(s);
   if(receipt){
    const actual=s.physics.trunks.active.find(t=>t.ordinal===receipt.contact.ordinal&&same(t.ticket,receipt.contact.ticket));
    assert(actual&&Math.hypot(actual.root[0]-plan.tree[0],actual.root[2]-plan.tree[1])<.001,'actual Wall named a different tree than the authored road27 target');
    selected={ticket:structuredClone(actual.ticket),ordinal:actual.ordinal,root:[...actual.root],yearly:actual.yearly};
    const picture=await call({op:'view',view:'third'});inspect(picture);mark('r2-genuine-road27-canonical-trunk-contact',s);
    remember(curbTrace,[s.game.car.x,s.game.car.y]);
    // Return along the ACTUAL outgoing trace under ordinary controls. No promised
    // access certificate: the same support/collision owner can still refuse.
    await drive(curbTrace.slice(0,-1).reverse(),1,'r2-trunk-forward-return-on-actual-curb-trace',(v)=>watch(v,returnTrace));
    await drive(roadTrace.slice(0,-1).reverse(),-1,'r2-trunk-reverse-return-on-actual-road-trace',(v)=>watch(v,returnTrace));
    s=await call({op:'status'});inspect(s);assert(s.physics.poses.filter(p=>p.detached).every(p=>p.sleeping&&!p.proxy_contact));
    return{status:s,receipt:{needed:true,plan,selected,start,bounds,local_ticks:localTicks,travel,local_travel:localTravel,maximum_local_speed:maximumSpeed,probes,samples,road_trace:roadTrace,curb_trace:curbTrace,return_trace:returnTrace,contact:receipt.contact,
     ordinary_controls:true,curb_direction:'reverse',clearance_certificate:false,damage_threshold_met:receipt.contact.damage>0}};
   }
  }
  assert.fail('bounded real road27 approach produced no matching solved Wall receipt');
 }catch(error){
  const partial={plan,selected,start,bounds,local_ticks:localTicks,travel,local_travel:localTravel,maximum_local_speed:maximumSpeed,probes,samples,road_trace:roadTrace,curb_trace:curbTrace,return_trace:returnTrace,last_input:lastInput,
   end:{point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,velocity:[s.game.car.vx,s.game.car.vy],trunks:s.physics.trunks}};
  error.stack=(error.stack??String(error))+'\nActual bounded road27 approach: '+JSON.stringify(partial);error.trunk_approach=partial;throw error;
 }
}
export function selfTest(){
 const plan=roadTrunkPlan({trunk_approach:{tile:[52,61],tree:[-4113.2998046875,2235.10009765625],road:{id:'25674694>7874933580>0',name:'Janáčkovo nábřeží',points:[[-4119.27,2219.78],[-4122.64,2316.93]],level:0}},contact_reverse_source:{segment:[[-4183.81,2215.31],[-4124.28,2219.6]]}});
 assert(plan.road_fraction>0&&plan.road_fraction<1);assert.equal(plan.road_point[1],plan.tree[1]+7);assert(plan.road_point[0]<plan.tree[0]-6);
 const ticket={tile:[52,61],generation:1};
 const r={epoch:2,sequence:4,ticket,ordinal:5,source_digest:Array(32).fill(7),point:[1,2,-3],normal:[1,0,0],impulse:[900,0,0],closing_speed:4.5,damage:1.275};
 const s={physics:{reservation_bytes:64*1024*1024,epoch:2,installed:[ticket],scene:{steps:5,owned_bytes:300000,shape_reservation_bytes:32492544},trunks:{profile:'canonical_mature_broadleaf_lower_stems',wait:null,capacity:2,active:[{ticket,ordinal:5}],shape_bytes:22640,records_bytes:5000,shared_model_counted_by:'App.standing_source',shared_model_bytes:700420,last_wall:r}},
  standing_trees:{model_cpu_bytes:700420},game:{car:{damage:1.275,physical_spec:{mass:1100}},view:'third'},
  capture_draw:{standing_tree_instances:1,standing_tree_draws:1},audio:{car_key:2,crashes:{recent:[{epoch:2,kind:'wall',a:2,b:null,point:[1,3],speed:4.5,mass:1100}]}}};
 trunkCapture(s);
 const full=structuredClone(s);Object.assign(full.physics,{reservation_bytes:96*1024*1024,owner_record_reservation_bytes:2*1024*1024,shape_reservation_limit_bytes:94*1024*1024});Object.assign(full.physics.trunks,{profile:'canonical_mature_broadleaf_wood',upper_wood:true,shape_bytes_per_tree_max:431552,shape_bytes:320896});full.physics.trunks.active[0].shape_bytes=320896;assert.equal(trunkCapture(full).upper_wood,true);full.physics.trunks.shape_bytes++;assert.throws(()=>trunkCapture(full));
 for(const change of[
  s=>s.physics.trunks.last_wall.epoch++,s=>s.physics.trunks.last_wall.impulse=[0,0,0],s=>s.physics.trunks.last_wall.ticket={...ticket,generation:2},
  s=>s.audio.crashes.recent=[],s=>s.physics.trunks.last_wall.damage=0,s=>s.capture_draw.standing_tree_instances=0,
 ]){const bad=structuredClone(s);change(bad);assert.throws(()=>trunkCapture(bad));}
}
