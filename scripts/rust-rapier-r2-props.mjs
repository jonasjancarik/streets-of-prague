// Genuine mapped bin; ordinary controls and the SAME R2 Scene only.
import assert from'node:assert/strict';
import{pursuit}from'./rust-driving-controls.mjs';
import{retreatInput}from'./rust-rapier-r1-check.mjs';
import{trunkReceipt,trunkCapture,nudgeTrunkContact}from'./rust-rapier-r2-trunks.mjs';
export function checkPropReceipt(s,r){
 const p=s.physics,f=p.r2?.prop_impacts;
 assert(p.r2.prop_impact_notices&&f?.profile==='source_bin_rules_solved_cuboid_pairs'&&!f.pending,'sealed prop consumer unavailable');
 assert(r.home[0]===p.home[0]&&r.home[1]===p.home[1]&&p.home_rows.includes(r.row));
 assert(r.source_digest.length===32&&r.source_digest.every(v=>Number.isInteger(v)&&v>=0&&v<=255));
 for(const field of['point','normal','impulse_to_prop'])assert(r[field].length===3&&r[field].every(Number.isFinite));
 assert(Math.hypot(...r.impulse_to_prop)>0&&Number.isFinite(r.closing_speed)&&r.closing_speed>=0,'real solved contact evidence missing');
 if(r.rule==='detachment'){
  assert(r.fixing_speed>2.5&&Math.abs(r.damage-r.fixing_speed*.05*.5*.85)<1e-10);
  assert.equal(r.dent_force,r.fixing_speed*.05);assert(Math.abs(r.heard-r.fixing_speed*.3)<1e-10);
  assert.equal(Boolean(r.notice),r.heard>=1.2);
  if(r.notice)assert(!r.notice.by_prop&&r.notice.mass===s.game.car.physical_spec.mass&&r.notice.speed===r.heard);
 }
 return r;
}
const separated=s=>{const c=s.game.car,g=c.interaction_geometry,r=Math.hypot(g.length,g.width)/2+1.25;return s.physics.poses.filter(p=>p.detached).every(p=>!p.proxy_contact&&Math.hypot(c.x-p.model[3][0],c.y+p.model[3][2])>r);};
export async function observeProps({call,step,shot,mark,guard,drive,source,trunkCheck=false}){
 let s=await call({op:'status'});guard(s);assert(s.game.driving&&!s.game.boarding.play);
 assert.equal(s.physics.knocks,0,'unexpected prior prop contact');
 const row=source.contact_row,target=source.rows.find(r=>r.row===row)?.point;assert(target&&source.contact_reverse_point);
 const start={steps:s.physics.scene.steps,damage:s.game.car.damage,collisions:s.game.collisions,audio:s.audio.crashes.observed};
 const records=[],seen=new Set();
 function inspect(v){guard(v);const sequence=v.physics.scene.steps;
  assert.equal(v.audio.r2_props.last_scene_sequence,sequence,'same-step prop batch did not reach actual audio consumer');
  for(const r of v.physics.r2.prop_impacts.last){checkPropReceipt(v,r);const key=sequence+':'+r.row;assert(!seen.has(key),'duplicate per-row solved receipt');seen.add(key);assert(records.length<128,'bounded actual prop receipts exceeded');records.push({sequence,...structuredClone(r)});}
 }
 await drive([source.approach_points[3]],1,'r2-prop-existing-east-street');
 await drive([source.contact_reverse_point],-1,'r2-prop-ordinary-clear-runup');
 s=await call({op:'status'});const from=[s.game.car.x,s.game.car.y];let accepted=null;
 const until=Date.now()+90000;
 for(let n=0;n<1800&&Date.now()<until;n++){
  const c=pursuit(s,0,from,[target],{wheelbase:s.game.car.axles.front-s.game.car.axles.rear,radius:s.game.car.physical_spec.radius,cruise:4.8,turnSpeed:3.8,arrival:.1});
  assert(!c.reached,'actual bin reached without genuine solved detachment');s=await step(c.input,1);inspect(s);
  accepted=records.find(r=>r.row===row&&r.rule==='detachment');if(accepted)break;
 }
 assert(accepted,'ordinary Physical input produced no source-confirmed bin detachment');
 assert(s.physics.last_knocks.some(k=>k.row===row&&k.speed>2.5));
 assert(s.game.car.damage>=start.damage+accepted.damage-1e-9,'actual Original numeric damage missing');
 const audio=s.audio.crashes.recent.filter(e=>e.epoch===s.physics.epoch&&e.kind==='bin'&&Math.hypot(e.point[0]-accepted.point[0],e.point[1]+accepted.point[2])<1e-6&&Math.abs(e.speed-accepted.heard)<1e-9);
 if(accepted.notice){assert.equal(audio.length,1,'genuine Source Bin crash was absent or duplicated');assert.equal(audio[0].a,s.audio.car_key);assert.equal(audio[0].b,null);assert.equal(audio[0].mass,s.game.car.physical_spec.mass);}
 else assert.equal(audio.length,0,'quiet Source knock manufactured an audible event');
 mark('r2-genuine-source-bin-impact',s);const contactPicture=await shot('r2-bin-contact-third','third');
 let trunks=trunkCheck?trunkReceipt(contactPicture):null;
 const trunkNudge=trunkCheck&&!trunks?await nudgeTrunkContact({call,step,inspect,mark}):null;
 s=await call({op:'status'});const retreatFrom=[s.game.car.x,s.game.car.y];let retreatSteps=0,retreatDistance=0;
 while(!separated(s)&&retreatSteps<900){const c=s.game.car;s=await step(retreatInput(s,retreatFrom,from),1);inspect(s);retreatSteps++;retreatDistance+=Math.hypot(s.game.car.x-c.x,s.game.car.y-c.y);}
 assert(separated(s),'ordinary retreat did not clear the actual detached bin');
 for(let n=0;n<360&&Math.hypot(s.game.car.vx,s.game.car.vy)>.1;n++){s=await step({handbrake:true},1);inspect(s);}
 assert(Math.hypot(s.game.car.vx,s.game.car.vy)<.1&&separated(s));
 s=await step({handbrake:true},600);guard(s);
 assert(s.physics.poses.filter(p=>p.detached).every(p=>p.sleeping&&!p.proxy_contact),'genuine separated prop did not naturally sleep');
 const trunkPictures=[];
 for(const view of['third','overhead']){const c=await shot('r2-bin-rest-'+view,view);guard(c);assert(c.capture_draw.furniture_bin_draws>0);if(trunkCheck){trunks=trunkReceipt(c,{required:true});trunkPictures.push(trunkCapture(c));}}
 if(trunkCheck){trunks.damage_threshold_met=trunks.contact.damage>0;mark('r2-genuine-canonical-mature-trunk-contact',await call({op:'status'}));}
 s=await call({op:'status'});mark('r2-bin-natural-rest',s);
 return{status:s,receipt:{row,accepted,audio,records,trunks:trunkCheck?{...trunks,pictures:trunkPictures,nudge:trunkNudge?.receipt??null}:null,retreat:{steps:retreatSteps,distance:retreatDistance},start,end:{steps:s.physics.scene.steps,damage:s.game.car.damage,collisions:s.game.collisions,audio:s.audio.crashes.observed},audible_threshold_met:Boolean(accepted.notice),same_scene:true,source_scalar_collision_return:0,moving_prop_live_contact_qualified:false,visible_dent_shader_qualified:false,spill_qualified:false,audio_output_measured:false,visual_review_required:true}};
}
export function selfTest(){
 const r={row:905,home:[2,1],source_digest:Array(32).fill(7),rule:'detachment',point:[1,2,3],normal:[1,0,0],impulse_to_prop:[100,0,0],closing_speed:3.673,fixing_speed:3.673,damage:3.673*.05*.5*.85,dent_force:3.673*.05,heard:3.673*.3,notice:null};
 const s={game:{car:{physical_spec:{mass:1100}}},physics:{home:[2,1],home_rows:[905],r2:{prop_impact_notices:true,prop_impacts:{profile:'source_bin_rules_solved_cuboid_pairs',pending:false}}}};
 checkPropReceipt(s,r);
 for(const mutate of[r=>r.notice={by_prop:false,mass:1100,speed:r.heard},r=>r.impulse_to_prop=[0,0,0],r=>r.row=906,r=>r.damage=1]){const bad=structuredClone(r);mutate(bad);assert.throws(()=>checkPropReceipt(s,bad));}
}
