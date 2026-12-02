// Observe real NPC/bin outcomes on the selected ordinary scenario; never place actors.
import assert from 'node:assert/strict';
import {roadState,sourceRoadProfile,sourceSedanProfile} from './rust-rapier-r2-sedans.mjs';
import {riddenState} from './rust-rapier-r2-ridden-check.mjs';
import {actorKey} from './rust-smoke-cycles.mjs';
const key=id=>actorKey({id}),near=(a,b)=>Math.abs(a-b)<1e-9;
export function checkNpcOutcome(s,stamp,sourceProfile=null){
 const p=s.physics,e=stamp.event,r=e.contact,n=p.r2.npc_prop_impacts;
 const nodes=p.r2.nearby_four_wheel??p.r2.nearby_sedans??[];
 const node=[...p.r2.ridden_bikes,...nodes].find(b=>key(b.id)===key(r.body));
 const descriptor=s.traffic?.state?.profiles?.find(v=>key(v.id)===key(r.body))??{};
 sourceProfile??=sourceRoadProfile(descriptor)??sourceSedanProfile(descriptor);
 const kind=node?.readback.kind??sourceProfile?.class??(r.notice?.mass===260?'moto':r.notice?.mass>260?'sedan':'bike');
 assert(['bike','moto','sedan','van'].includes(kind));const road=kind==='sedan'||kind==='van';
 const mass=road?(sourceProfile?.spec.mass??node?.readback.mass??r.notice?.mass):(kind==='moto'?260:90);
 const toughness=road?sourceProfile?.toughness:n[kind==='moto'?'source_moto_toughness':'source_bike_toughness'];
 assert(p.r2.npc_prop_gameplay_notices&&n.profile==='source_npc_bin_rules_same_scene'&&!n.pending);
 assert(stamp.epoch===p.epoch&&Number.isSafeInteger(stamp.sequence)&&stamp.sequence>0&&stamp.sequence<=p.scene.steps);
 assert(r.body&&Number.isSafeInteger(r.body.slot)&&Number.isSafeInteger(r.body.generation));
 assert.deepEqual(r.home,p.home);assert(p.home_rows.includes(r.row));
 assert(r.source_digest.length===32&&r.source_digest.every(v=>Number.isInteger(v)&&v>=0&&v<=255));
 for(const a of ['point','normal','impulse_to_prop'])assert(r[a].length===3&&r[a].every(Number.isFinite));
 assert(Math.hypot(...r.impulse_to_prop)>0&&Number.isFinite(r.closing_speed)&&r.closing_speed>=0);
 assert([e.damage_before,e.damage_after,r.damage].every(v=>Number.isFinite(v)&&v>=0)&&near(e.damage_after-e.damage_before,r.damage));
 if(r.rule==='detachment'){
  assert(r.fixing_speed>2.5&&near(r.damage,r.fixing_speed*.05*.5*.85)&&near(r.dent_force,r.fixing_speed*.05));
  assert(near(r.heard,r.fixing_speed*.3));assert.equal(Boolean(r.notice),r.heard>=1.2);
  if(r.notice)assert(!r.notice.by_prop&&r.notice.mass===mass&&near(r.notice.speed,r.heard));
 }else if(r.rule==='detached_body'){
  assert.equal(r.damage,0);assert(near(r.dent_force,r.closing_speed>3?r.closing_speed*Math.sqrt(25/150):0));assert(near(r.heard,r.closing_speed*.3));
  if(r.notice)assert(r.notice.by_prop&&r.notice.mass===25&&r.heard>=1.2&&near(r.notice.speed,r.heard));
 }else{assert.equal(r.rule,'standing_wall');if(toughness!==undefined)assert(Number.isFinite(toughness)&&toughness>=0&&near(r.damage,Math.max(0,r.closing_speed-toughness)*.85));assert(r.closing_speed>1.2&&r.notice&&!r.notice.by_prop&&r.notice.mass===mass&&near(r.notice.speed,r.closing_speed));}
 assert(s.audio.r2_props.last_scene_sequence>=stamp.sequence,'sealed NPC outcomes not drained through actual audio consumer');
 const live=Boolean(node)&&(!road||Boolean(sourceProfile));
 return{stamp:structuredClone(stamp),finite_mass:live?(road?roadState(s,node,sourceProfile):riddenState(s,r.body)):null,owner_observed:live};
}
export function npcPropCollector(){
 let sequence=0,epoch=null,observed=0,qualified=0,last=null;const atSequence=new Map(),samples=[],groups=new Map(),roadProfiles=new Map();
 return{inspect(s){
  const p=s.physics;if(!p?.r2||!p.scene.steps)return;
  if(epoch===null)epoch=p.epoch;assert.equal(p.epoch,epoch,'NPC collector cannot cross Scene epochs');
  for(const node of p.r2.nearby_four_wheel??p.r2.nearby_sedans??[]){const descriptor=s.traffic?.state?.profiles?.find(v=>key(v.id)===key(node.id));if(descriptor)roadProfiles.set(key(node.id),sourceRoadProfile(descriptor)??sourceSedanProfile(descriptor));}
  for(const id of roadProfiles.keys())if(!(p.r2.nearby_four_wheel??p.r2.nearby_sedans??[]).some(v=>key(v.id)===id)&&key(p.r2.npc_prop_impacts.last_semantic?.event.contact.body??{})!==id)roadProfiles.delete(id);assert(roadProfiles.size<=33);
  const n=p.r2.npc_prop_impacts;assert(p.r2.npc_prop_gameplay_notices&&n&&!n.pending,'NPC prop consumer unavailable');
  const entries=n.semantic.map(event=>({epoch:p.epoch,sequence:p.scene.steps,event}));if(n.last_semantic)entries.push(n.last_semantic);
  entries.sort((a,b)=>a.sequence-b.sequence);
  for(const stamp of entries){if(stamp.sequence<sequence)continue;if(stamp.sequence>sequence){atSequence.clear();sequence=stamp.sequence;}
   const r=stamp.event.contact,id=key(r.body)+':'+r.row+':'+r.rule,encoded=JSON.stringify(stamp);
   if(atSequence.has(id)){assert.equal(atSequence.get(id),encoded,'same solved outcome changed during polling');continue;}
   assert(atSequence.size<96);atSequence.set(id,encoded);
   const proof=checkNpcOutcome(s,stamp,roadProfiles.get(key(stamp.event.contact.body)));observed++;qualified+=Number(proof.owner_observed);last=proof;
   if(samples.length<96)samples.push(proof);
   const group=r.row+':'+r.rule;let g=groups.get(group);if(!g){assert(groups.size<96);g={row:r.row,rule:r.rule,sampled:0,damage:0};groups.set(group,g);}g.sampled++;g.damage+=r.damage;
  }
 },summary(){return{observed_outcomes:observed,qualified_live_owner_outcomes:qualified,contact_qualified:qualified>0,not_observed:observed===0,
  not_qualified_reason:qualified>0?null:observed?'live_dynamic_owner_not_observed':'no_npc_bin_outcome_on_selected_route',
  scope:'sampled genuine full-ID NPC/bin outcomes on the selected ordinary route; no added lifecycle, placement or population reroll',
  sample_limit:96,samples,groups:[...groups.values()],last,audio_output_measured:false,visual_review_required:qualified>0};}};
}
export function selfTest(){
 const id={slot:4,generation:1},model=Array.from({length:4},(_,i)=>Array.from({length:4},(_,j)=>Number(i===j)));
 const motion={owner:7,sequence:11,mass:90,wheel_count:2,linear_velocity:[1,0,0],angular_velocity:[0,0,0],wheel_rotation:[1,2,0,0],wheel_steering:[0,0,0,0],suspension_length:[0,0,0,0],wheel_contact:[true,true,false,false],model};
 const r={body:id,row:905,home:[2,1],source_digest:Array(32).fill(7),rule:'detachment',first_fixed_response:true,point:[1,2,3],normal:[1,0,0],impulse_to_prop:[1,0,0],closing_speed:6,fixing_speed:6,damage:.1275,dent_force:.3,heard:1.8,notice:{by_prop:false,speed:1.8,mass:90}};
 const event={contact:r,damage_before:0,damage_after:.1275},stamp={epoch:7,sequence:11,event};
 const s={physics:{epoch:7,home:[2,1],home_rows:[905],scene:{steps:11},r2:{npc_prop_gameplay_notices:true,npc_prop_impacts:{profile:'source_npc_bin_rules_same_scene',pending:false,semantic:[event],last_semantic:stamp},proxies:[],ridden_bikes:[{id,body_handle:[4,1],readback:motion}]}},audio:{r2_props:{last_scene_sequence:11}}};
 const c=npcPropCollector();c.inspect(s);c.inspect(s);assert.equal(c.summary().observed_outcomes,1);assert(c.summary().contact_qualified);
 const later=structuredClone(s);later.physics.scene.steps=12;later.physics.r2.ridden_bikes[0].readback.sequence=12;later.physics.r2.npc_prop_impacts.semantic=[];later.audio.r2_props.last_scene_sequence=12;c.inspect(later);assert.equal(c.summary().observed_outcomes,1);
 for(const mutate of [s=>s.physics.r2.npc_prop_impacts.last_semantic.epoch=8,s=>s.physics.r2.proxies.push({key:{Car:id}}),s=>s.physics.r2.npc_prop_impacts.last_semantic.event.damage_after=1]){const bad=structuredClone(s);mutate(bad);assert.throws(()=>checkNpcOutcome(bad,bad.physics.r2.npc_prop_impacts.last_semantic));}
 assert(npcPropCollector().summary().not_observed);
 const v=structuredClone(s),node=v.physics.r2.ridden_bikes[0];
 node.readback.kind='van';node.readback.mass=2200;node.readback.wheel_count=4;
 v.physics.r2.ridden_bikes=[];v.physics.r2.nearby_four_wheel=[node];
 v.traffic={state:{profiles:[{id,class:'van',variant:null}]},poses:[{id,class:'van',x:0,y:0,wheel_picture:{physical:false,external:node.readback}}]};
 v.physics.r2.npc_prop_impacts.last_semantic.event.contact.notice.mass=2200;
 const vans=npcPropCollector();vans.inspect(v);assert(vans.summary().contact_qualified);assert.equal(vans.summary().last.finite_mass.readback.kind,'van');

}
