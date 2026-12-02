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
export function selfTest(){
 const ticket={tile:[52,61],generation:1};
 const r={epoch:2,sequence:4,ticket,ordinal:5,source_digest:Array(32).fill(7),point:[1,2,-3],normal:[1,0,0],impulse:[900,0,0],closing_speed:4.5,damage:1.275};
 const s={physics:{epoch:2,installed:[ticket],scene:{steps:5,owned_bytes:300000,shape_reservation_bytes:32492544},trunks:{profile:'canonical_mature_broadleaf_lower_stems',wait:null,capacity:2,active:[{ticket,ordinal:5}],shape_bytes:22640,records_bytes:5000,shared_model_counted_by:'App.standing_source',shared_model_bytes:700420,last_wall:r}},
  standing_trees:{model_cpu_bytes:700420},game:{car:{damage:1.275,physical_spec:{mass:1100}},view:'third'},
  capture_draw:{standing_tree_instances:1,standing_tree_draws:1},audio:{car_key:2,crashes:{recent:[{epoch:2,kind:'wall',a:2,b:null,point:[1,3],speed:4.5,mass:1100}]}}};
 trunkCapture(s);
 for(const change of[
  s=>s.physics.trunks.last_wall.epoch++,s=>s.physics.trunks.last_wall.impulse=[0,0,0],s=>s.physics.trunks.last_wall.ticket={...ticket,generation:2},
  s=>s.audio.crashes.recent=[],s=>s.physics.trunks.last_wall.damage=0,s=>s.capture_draw.standing_tree_instances=0,
 ]){const bad=structuredClone(s);change(bad);assert.throws(()=>trunkCapture(bad));}
}
