// Actual canonical mature-stem contacts during the existing bin encounter.
// No extra route, body, placement, movement, solver or event command.
import assert from'node:assert/strict';
const same=(a,b)=>a?.generation===b?.generation&&a?.tile?.[0]===b?.tile?.[0]&&a?.tile?.[1]===b?.tile?.[1];
const finite=(a,n)=>Array.isArray(a)&&a.length===n&&a.every(Number.isFinite);
export function trunkReceipt(s,{required=false}={}){
 const p=s.physics,t=p?.trunks;
 assert(t?.profile==='canonical_mature_broadleaf_lower_stems'&&!t.wait,'actual mature-trunk bank unavailable');
 assert.equal(t.capacity,2);assert(t.active.length<=2&&t.shape_bytes===t.active.length*22640);
 assert(t.records_bytes<16*1024&&p.scene.owned_bytes<=1024*1024&&p.scene.shape_reservation_bytes<=63*1024*1024);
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
  canonical_lower_stem:true,falling:false,upper_wood:false,destruction:false,audio_output_measured:false};
}
export function trunkCapture(s){
 const r=trunkReceipt(s,{required:true});
 assert(s.capture_draw.standing_tree_instances>0&&s.capture_draw.standing_tree_draws>0,'actual standing picture absent');
 return{...r,draw:s.capture_draw,view:s.game.view,visual_review_required:true};
}
// Observer target selection only, not a path/access certificate. The one live
// Scene remains authoritative for support, clearance and actual wood contacts.
export function nudgeTarget(s){
 const c=s.game.car,g=c.interaction_geometry;
 assert(s.game.driving&&!s.game.boarding.play&&finite([c.x,c.y,c.h],3));
 assert(g?.length>0&&g.width>.3&&Math.hypot(c.vx,c.vy)<=2.2,'trunk nudge requires an actual low-speed occupied body');
 trunkReceipt(s);
 const forward=[Math.cos(c.h),Math.sin(c.h)],side=[-forward[1],forward[0]];
 const candidates=s.physics.trunks.active.map(t=>{
  assert(finite(t.root,3)&&s.physics.installed.some(ticket=>same(ticket,t.ticket)),'active stem source owner unavailable');
  const delta=[t.root[0]-c.x,t.root[2]-c.y],along=delta[0]*forward[0]+delta[1]*forward[1],lateral=delta[0]*side[0]+delta[1]*side[1];
  return{ticket:structuredClone(t.ticket),ordinal:t.ordinal,root:[...t.root],yearly:t.yearly,along,lateral,nose_gap:along-g.length/2};
 }).filter(t=>t.nose_gap>=-.05&&t.nose_gap<=1&&Math.abs(t.lateral)<=g.width/2-.15)
 .sort((a,b)=>a.nose_gap-b.nose_gap||a.ordinal-b.ordinal);
 assert(candidates.length,'no genuine active lower stem in the bounded straight nudge corridor');
 return candidates[0];
}
export async function nudgeTrunkContact({call,step,inspect,mark}){
 let s=await call({op:'status'});inspect(s);
 const existing=trunkReceipt(s);if(existing)return{status:s,receipt:{needed:false,contact:existing.contact}};
 const target=nudgeTarget(s),start={point:[s.game.car.x,s.game.car.y],steps:s.physics.scene.steps,epoch:s.physics.epoch};
 const bounds={ticks:360,travel:1.2,speed:2.2,cap:1.8,wall_ms:15000};
 let ticks=0,travel=0,maximumSpeed=Math.hypot(s.game.car.vx,s.game.car.vy),lastInput=null;
 const until=Date.now()+bounds.wall_ms,samples=[];
 try{
  while(ticks<bounds.ticks&&travel<bounds.travel&&Date.now()<until){
   assert.equal(s.physics.epoch,start.epoch,'trunk nudge Scene replaced');
   assert(s.physics.trunks.active.some(t=>t.ordinal===target.ordinal&&same(t.ticket,target.ticket)&&t.root.every((v,i)=>v===target.root[i])),'selected actual stem owner/pose changed');
   const before=[s.game.car.x,s.game.car.y],speed=Math.hypot(s.game.car.vx,s.game.car.vy);
   assert(speed<=bounds.speed,'ordinary trunk approach exceeded its measured speed bound');
   lastInput=speed>=bounds.cap?{handbrake:true}:{throttle:.65,steer:0,cap:bounds.cap};
   s=await step(lastInput,1);inspect(s);ticks++;
   travel+=Math.hypot(s.game.car.x-before[0],s.game.car.y-before[1]);
   maximumSpeed=Math.max(maximumSpeed,Math.hypot(s.game.car.vx,s.game.car.vy));
   assert(maximumSpeed<=bounds.speed&&travel<=bounds.travel+bounds.speed/60+.001,'ordinary trunk nudge exceeded its finite movement bounds');
   if(ticks%12===1){if(samples.length===16)samples.shift();samples.push({ticks,point:[s.game.car.x,s.game.car.y],speed:Math.hypot(s.game.car.vx,s.game.car.vy),input:lastInput});}
   const contact=trunkReceipt(s);
   if(contact){
    assert(s.physics.trunks.active.some(t=>t.ordinal===contact.contact.ordinal&&same(t.ticket,contact.contact.ticket)),'solved Wall did not name an actual active stem');
    mark('r2-ordinary-low-speed-trunk-nudge',s);
    return{status:s,receipt:{needed:true,target,start,bounds,ticks,travel,maximum_speed:maximumSpeed,samples,contact:contact.contact,
     ordinary_controls:true,clearance_certificate:false,damage_threshold_met:contact.contact.damage>0}};
   }
  }
  assert.fail('bounded ordinary trunk nudge produced no genuine Source Wall receipt');
 }catch(error){
  const partial={target,start,bounds,ticks,travel,maximum_speed:maximumSpeed,last_input:lastInput,samples,
   end:{point:[s.game.car.x,s.game.car.y],heading:s.game.car.h,velocity:[s.game.car.vx,s.game.car.vy],trunks:s.physics.trunks}};
  const detail='\nActual bounded trunk nudge: '+JSON.stringify(partial);error.stack=(error.stack??String(error))+detail;error.trunk_nudge=partial;throw error;
 }
}
export function selfTest(){
 const ticket={tile:[52,61],generation:1};
 const r={epoch:2,sequence:4,ticket,ordinal:5,source_digest:Array(32).fill(7),point:[1,2,-3],normal:[1,0,0],impulse:[900,0,0],closing_speed:4.5,damage:1.275};
 const s={physics:{epoch:2,installed:[ticket],scene:{steps:5,owned_bytes:300000,shape_reservation_bytes:32492544},trunks:{profile:'canonical_mature_broadleaf_lower_stems',wait:null,capacity:2,active:[{ticket,ordinal:5}],shape_bytes:22640,records_bytes:5000,shared_model_counted_by:'App.standing_source',shared_model_bytes:700420,last_wall:r}},
  standing_trees:{model_cpu_bytes:700420},game:{car:{damage:1.275,physical_spec:{mass:1100}},view:'third'},
  capture_draw:{standing_tree_instances:1,standing_tree_draws:1},audio:{car_key:2,crashes:{recent:[{epoch:2,kind:'wall',a:2,b:null,point:[1,3],speed:4.5,mass:1100}]}}};
 trunkCapture(s);
 const approach=structuredClone(s);approach.game.driving=true;approach.game.boarding={play:null};
 approach.game.car={...approach.game.car,x:-4115.526098250042,y:2225.485276825129,h:.25970926827525154,vx:-.10589608757771563,vy:-.028325973145976353,interaction_geometry:{length:3.9,width:1.75}};
 approach.physics.trunks.last_wall=null;
 approach.physics.trunks.active=[{ticket,ordinal:5,root:[-4113.10009765625,20.146202087402344,2225.199951171875],yearly:1128.41064453125},{ticket,ordinal:36,root:[-4113,19.085227966308594,2226.199951171875],yearly:1132.131103515625}];approach.physics.trunks.shape_bytes=45280;
 const target=nudgeTarget(approach);assert.equal(target.ordinal,36);assert(target.nose_gap>.67&&target.nose_gap<.68&&Math.abs(target.lateral)<.05);
 for(const change of[s=>s.game.car.vx=2.3,s=>s.game.car.h+=Math.PI,s=>s.physics.trunks.active[1].root[2]+=3]){const bad=structuredClone(approach);change(bad);assert.throws(()=>nudgeTarget(bad));}
 for(const change of[
  s=>s.physics.trunks.last_wall.epoch++,s=>s.physics.trunks.last_wall.impulse=[0,0,0],s=>s.physics.trunks.last_wall.ticket={...ticket,generation:2},
  s=>s.audio.crashes.recent=[],s=>s.physics.trunks.last_wall.damage=0,s=>s.capture_draw.standing_tree_instances=0,
 ]){const bad=structuredClone(s);change(bad);assert.throws(()=>trunkCapture(bad));}
}
