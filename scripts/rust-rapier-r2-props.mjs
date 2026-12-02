// Genuine mapped bin; ordinary controls and the SAME R2 Scene only.
import assert from'node:assert/strict';
import{pursuit}from'./rust-driving-controls.mjs';
import{retreatInput}from'./rust-rapier-r1-check.mjs';
import{trunkReceipt,trunkCapture,approachRoadTrunk}from'./rust-rapier-r2-trunks.mjs';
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
export function propCollector(){
 const records=[],quietTail=[],groups=new Map();let sequence=-1,fingerprint=null,observed=0,quiet=0;
 return{records,inspect(v){
  const seq=v.physics.scene.steps,rows=v.physics.r2.prop_impacts.last;
  assert(Number.isSafeInteger(seq)&&seq>=sequence&&rows.length<=32,'invalid bounded prop batch');
  const encoded=JSON.stringify(rows);assert(Buffer.byteLength(encoded)<=64*1024,'prop batch byte bound');
  if(seq===sequence){assert.equal(encoded,fingerprint,'sealed same-step prop batch changed');return;}
  sequence=seq;fingerprint=encoded;const seen=new Set();
  for(const r of rows){checkPropReceipt(v,r);assert(!seen.has(r.row),'duplicate per-row solved receipt');seen.add(r.row);
   const key=r.row+':'+r.rule;let g=groups.get(key);
   if(!g){assert(groups.size<96,'prop row/rule aggregate bound');g={row:r.row,rule:r.rule,count:0,damage:0,notices:0,maximum_closing:0,first_sequence:seq,last_sequence:seq};groups.set(key,g);}
   g.count++;g.damage+=r.damage;g.notices+=Number(Boolean(r.notice));g.maximum_closing=Math.max(g.maximum_closing,r.closing_speed);g.last_sequence=seq;observed++;
   const sample={sequence:seq,...structuredClone(r)},isQuiet=r.rule!=='detachment'&&!r.notice&&r.damage===0&&r.dent_force===0;
   if(isQuiet){quiet++;if(quietTail.length===16)quietTail.shift();quietTail.push(sample);}
   // Preserve the first confirmed detachment/interesting records. A legitimate
   // long quiet contact does not become an artificial gameplay refusal.
   if(records.length<128&&(!isQuiet||quiet<=16))records.push(sample);
  }
 },snapshot(){return{observed_receipts:observed,quiet_receipts:quiet,groups:[...groups.values()],quiet_tail:structuredClone(quietTail),record_limit:128,quiet_tail_limit:16,
  scope:'sampled sealed batches; native cumulative counters include capture/batched steps too'};}};
}
export async function observeProps({call,step,shot,mark,guard,drive,source,trunkCheck=false}){
 let s=await call({op:'status'});guard(s);assert(s.game.driving&&!s.game.boarding.play);
 assert.equal(s.physics.knocks,0,'unexpected prior prop contact');
 const row=source.contact_row,target=source.rows.find(r=>r.row===row)?.point;assert(target&&source.contact_reverse_point);
 const start={steps:s.physics.scene.steps,damage:s.game.car.damage,collisions:s.game.collisions,audio:s.audio.crashes.observed,contacts:s.physics.r2.prop_impacts.contacts};
 const collector=propCollector(),records=collector.records;
 function inspect(v){guard(v);const sequence=v.physics.scene.steps;
  assert.equal(v.audio.r2_props.last_scene_sequence,sequence,'same-step prop batch did not reach actual audio consumer');
  collector.inspect(v);
 }
 try{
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
 let trunkApproach=null;
 s=await call({op:'status'});const retreatFrom=[s.game.car.x,s.game.car.y];let retreatSteps=0,retreatDistance=0;
 while(!separated(s)&&retreatSteps<900){const c=s.game.car;s=await step(retreatInput(s,retreatFrom,from),1);inspect(s);retreatSteps++;retreatDistance+=Math.hypot(s.game.car.x-c.x,s.game.car.y-c.y);}
 assert(separated(s),'ordinary retreat did not clear the actual detached bin');
 for(let n=0;n<360&&Math.hypot(s.game.car.vx,s.game.car.vy)>.1;n++){s=await step({handbrake:true},1);inspect(s);}
 assert(Math.hypot(s.game.car.vx,s.game.car.vy)<.1&&separated(s));
 s=await step({handbrake:true},600);guard(s);
 assert(s.physics.poses.filter(p=>p.detached).every(p=>p.sleeping&&!p.proxy_contact),'genuine separated prop did not naturally sleep');
 for(const view of['third','overhead']){const c=await shot('r2-bin-rest-'+view,view);guard(c);assert(c.capture_draw.furniture_bin_draws>0);}
 s=await call({op:'status'});mark('r2-bin-natural-rest-before-any-trunk-approach',s);
 const trunkPictures=[];
 if(trunkCheck){
  trunks=trunkReceipt(s);
  if(!trunks){trunkApproach=await approachRoadTrunk({call,step,inspect,mark,drive,source});s=trunkApproach.status;}
  for(const view of['third','overhead']){const c=await shot('r2-trunk-contact-'+view,view);guard(c);trunks=trunkReceipt(c,{required:true});trunkPictures.push(trunkCapture(c));}
  trunks.damage_threshold_met=trunks.contact.damage>0;mark('r2-genuine-canonical-mature-trunk-contact',await call({op:'status'}));
 }
 s=await call({op:'status'});mark('r2-bin-natural-rest',s);
 return{status:s,receipt:{row,accepted,audio,records,contact_summary:collector.snapshot(),native_contact_total:s.physics.r2.prop_impacts.contacts,trunks:trunkCheck?{...trunks,pictures:trunkPictures,approach:trunkApproach?.receipt??null}:null,retreat:{steps:retreatSteps,distance:retreatDistance},start,end:{steps:s.physics.scene.steps,damage:s.game.car.damage,collisions:s.game.collisions,audio:s.audio.crashes.observed},audible_threshold_met:Boolean(accepted.notice),same_scene:true,source_scalar_collision_return:0,moving_prop_live_contact_qualified:false,visible_dent_shader_qualified:false,spill_qualified:false,audio_output_measured:false,visual_review_required:true}};
 }catch(error){const detail=collector.snapshot();error.stack=(error.stack??String(error))+"\nBounded prop contact summary: "+JSON.stringify(detail);error.prop_contact_summary=detail;throw error;}
}
export function selfTest(){
 const r={row:905,home:[2,1],source_digest:Array(32).fill(7),rule:'detachment',point:[1,2,3],normal:[1,0,0],impulse_to_prop:[100,0,0],closing_speed:3.673,fixing_speed:3.673,damage:3.673*.05*.5*.85,dent_force:3.673*.05,heard:3.673*.3,notice:null};
 const s={game:{car:{physical_spec:{mass:1100}}},physics:{home:[2,1],home_rows:[905],r2:{prop_impact_notices:true,prop_impacts:{profile:'source_bin_rules_solved_cuboid_pairs',pending:false}}}};
 checkPropReceipt(s,r);
 const collector=propCollector();s.physics.scene={steps:1};s.physics.r2.prop_impacts.last=[r];collector.inspect(s);
 const quiet={...r,rule:'detached_body',closing_speed:.04185,fixing_speed:null,damage:0,dent_force:0,heard:.012555,notice:null};
 for(let n=2;n<=401;n++){s.physics.scene.steps=n;s.physics.r2.prop_impacts.last=[quiet];collector.inspect(s);}
 const summary=collector.snapshot();assert.equal(summary.observed_receipts,401);assert.equal(summary.quiet_receipts,400);assert.equal(summary.quiet_tail.length,16);assert.equal(collector.records.length,17);assert.equal(collector.records[0].rule,'detachment');collector.inspect(s);assert.equal(collector.snapshot().observed_receipts,401);
 for(const mutate of[r=>r.notice={by_prop:false,mass:1100,speed:r.heard},r=>r.impulse_to_prop=[0,0,0],r=>r.row=906,r=>r.damage=1]){const bad=structuredClone(r);mutate(bad);assert.throws(()=>checkPropReceipt(s,bad));}
}
