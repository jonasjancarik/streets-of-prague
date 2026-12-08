// Read actual nearby bodies on the existing route. No actor, input or RNG mutation.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {actorKey} from './rust-smoke-cycles.mjs';
const key=id=>actorKey({id}),same=(a,b)=>a&&b&&key(a)===key(b);
const namedIds=Object.freeze({suv:'suv',estate:'estate',coupe:'flat6',pickup:'v8',taxi:'taxi'});
const roadProfiles=JSON.parse(readFileSync(new URL('../rust/tests/fixtures/vehicles.json',import.meta.url))).profiles.filter(p=>p.body_style==='default'&&(['hatch','sedan','van'].includes(p.class)||Object.hasOwn(namedIds,p.class)&&p.variant!==null));
const profiles=roadProfiles.filter(p=>p.class==='sedan');
assert.equal(roadProfiles.filter(p=>p.class==='van').length,1,'actual Source base Van catalogue changed');
assert.equal(profiles.length,15,'actual Source Sedan catalogue changed');
assert.deepEqual(Object.fromEntries(Object.keys(namedIds).map(c=>[c,roadProfiles.filter(p=>p.class===c).length])),{suv:15,estate:15,coupe:1,pickup:1,taxi:18},'canonical admitted ordinary Source profiles changed');
export const sourceSedanProfile=p=>(p.class===undefined||p.class==='sedan')&&Object.hasOwn(p,'variant')?profiles.find(q=>q.variant===null?p.variant===null:q.variant.id===p.variant?.id&&q.variant.name===p.variant?.name):undefined;
export const sourceRoadProfile=p=>Object.hasOwn(p,'variant')?roadProfiles.find(q=>q.class===p.class&&(q.variant===null?p.variant===null:q.variant.id===p.variant?.id&&q.variant.name===p.variant?.name)):undefined;
export function sedanState(s,node,profile,previous=null){assert.equal(profile.class,'sedan');return roadState(s,node,profile,previous);}
export function roadState(s,node,profile,previous=null){
 assert(roadProfiles.includes(profile),'unadmitted nearby Source profile');
 if(node.class!==undefined)assert.equal(node.class,profile.class);
 const p=s.physics,r=p.r2,m=node.readback;
 assert(node.id&&m?.kind===profile.class&&m.owner===p.epoch&&m.sequence===p.scene.steps);
 assert.equal(m.wheel_count,4);assert(Math.abs(m.mass-profile.spec.mass)<1e-8,'actual road-car mass differs from Source');
 assert(node.body_handle.length===2&&node.body_handle.every(Number.isSafeInteger));
 assert(!r.proxies.some(v=>same(v.key?.Car,node.id)),'Road car also has kinematic authority');
 for(const name of ['linear_velocity','angular_velocity'])assert(m[name].length===3&&m[name].every(Number.isFinite));
 for(const name of ['wheel_rotation','wheel_steering','suspension_length'])assert(m[name].length===4&&m[name].every(Number.isFinite));
 assert(m.wheel_contact.length===4&&m.wheel_contact.every(v=>typeof v==='boolean'));
 assert(m.model.length===4&&m.model.every(v=>v.length===4&&v.every(Number.isFinite)));
 const pose=[...(s.traffic?.poses??[]),...(s.motion?.poses??[])].find(v=>same(v.id,node.id)),player=s.player_vehicle;
 let pictureOwner='motion_or_traffic',retirementSequence=null;
 if(same(player?.id,node.id)){
  // GetIn moves the actual Car/lease into Game BEFORE driving becomes true.
  // The same finite controller can still be in the nearby slot until the next
  // ordinary synchronization. Its picture now belongs to the genuine player
  // family; absence from Motion is not absence of that body or its picture.
  assert(!pose,'player road car also has an AI/loose picture owner');
  assert(p.scene.epoch===p.epoch&&player.appearance_ready&&!player.legacy_solver&&player.kind===profile.class,'actual player road-car epoch/profile/authority missing');
  const phase=player.phase,play=s.game.boarding?.play;
  assert(phase==='Entering'&&play?.kind==='in'||phase==='Exiting'&&play?.kind==='out'||phase==='Seated'&&s.game.driving,'actual player road-car transition absent');
  const car=s.game.car;assert(sourceRoadProfile({...car,variant:car.variant??null})===profile,'actual player car changed its canonical Source profile');
  assert(car.origin?.length===3&&car.axes?.length===3&&car.physical_spec?.mass===m.mass,'actual player physical pose absent');
  assert(Math.hypot(car.origin[0]-m.model[3][0],car.origin[1]+m.model[3][2],car.origin[2]-m.model[3][1])<1e-7,'player picture moved the actual finite car');
  // Transform::render_matrix_f64 uses columns forward, up, minus-left.
  const axes=[car.axes[0],car.axes[2],car.axes[1].map(v=>-v)];
  for(let i=0;i<3;i++)assert(Math.hypot(axes[i][0]-m.model[i][0],axes[i][2]-m.model[i][1],axes[i][1]+m.model[i][2])<1e-7,'player picture axes differ from actual finite car');
  if(profile.class==='hatch'&&same(s.source_hatch?.id,node.id)){
   const h=s.source_hatch;assert(h.binding_ready&&(!Object.hasOwn(h,'picture_id')||same(h.picture_id,node.id))&&s.hatch_active&&s.hatch_pose_ready,'actual Source Hatch secondary picture missing');
   assert(!player.presentation?.packet_ready&&player.presentation?.id===null,'Source Hatch also has a generic picture owner');pictureOwner='source_hatch_player';
  }else{
   const v=player.presentation;assert(v?.packet_ready&&same(v.id,node.id)&&v.epoch===p.epoch&&v.role===phase.toLowerCase()&&!v.pending_return,'actual controlled road-car picture missing');
   assert(v.external_wheels?.length===4&&v.external_wheels.every(w=>w.length===4&&w.every(Number.isFinite)),'actual controlled external wheel picture missing');pictureOwner='controlled_player';
  }
 }else if(!pose&&s.traffic?.state?.retired_source_ids?.some(id=>same(id,node.id))){
  // Source removes a gone Agent AFTER this frame's finite-body readback.
  // The next R2 prepare consumes this exact production retirement witness.
  // It is not a missing-picture exemption for a still-live or unknown actor.
  assert(p.ready&&p.r2_ready&&!p.error&&p.scene.epoch===p.epoch&&r.pending_contacts===false,'retired road car is not a completed actual Scene frame');
  assert(s.traffic.state.steps===m.sequence&&s.motion?.loose_life?.sequence===m.sequence,'Source retirement has another completed frame');
  assert(previous&&same(previous.id,node.id)&&previous.readback.owner===m.owner&&previous.readback.sequence<=m.sequence&&previous.body_handle.every((v,i)=>v===node.body_handle[i]),'retirement lacks its previous actual finite body');
  assert(!s.traffic.state.profiles?.some(v=>same(v.id,node.id))&&!player?.loose_cabins?.some(v=>same(v.id,node.id))&&!same(player?.presentation?.id,node.id)&&!same(s.source_hatch?.id,node.id),'retired road car still has a live logical or picture owner');
  if(previous.picture_owner==='source_retired_pending_physics')assert(previous.source_retirement_sequence===m.sequence,'retired finite body survived another physics step');
  pictureOwner='source_retired_pending_physics';retirementSequence=m.sequence;
 }else{
  assert(pose?.class===profile.class,'genuine finite road-car picture/owner missing');
  assert(Math.hypot(pose.x-m.model[3][0],pose.y+m.model[3][2])<1e-7,'AI or loose update moved solved road car');
  const picture=pose.wheel_picture;assert(picture&&!picture.physical&&picture.external?.owner===p.epoch&&picture.external.sequence===p.scene.steps);
  for(const name of ['wheel_rotation','wheel_steering','suspension_length','wheel_contact'])assert.deepEqual(picture.external[name],m[name]);
 }
 const handback=s.player_vehicle?.loose_cabins?.find(v=>same(v.id,node.id))?.source_parked_handback??null;
 if(previous){
  assert.equal(previous.readback.owner,m.owner);assert(same(previous.id,node.id));
  if(node.body_handle.some((v,i)=>v!==previous.body_handle[i])){
   // Rapier handles are local allocations, not Source car identity. The SAME
   // leased car may settle, return to its logical tile and re-enter physics.
   // Accept only the real completed handback recorded by that owner, never
   // infer one from a disappearing row or a changed pointer.
   assert(handback&&Number.isSafeInteger(handback.epoch)&&handback.epoch===p.epoch
    &&Number.isSafeInteger(handback.sequence)&&handback.sequence>=previous.readback.sequence&&handback.sequence<=m.sequence
    &&(handback.epoch!==previous.source_parked_handback?.epoch||handback.sequence!==previous.source_parked_handback?.sequence),
   `same full ID replaced its finite body without a new Source handback: ${JSON.stringify({id:node.id,epoch:p.epoch,previous,current:node,source_parked_handback:handback})}`);
  }
 }
 return {...structuredClone(node),picture_owner:pictureOwner,source_retirement_sequence:retirementSequence,source_parked_handback:structuredClone(handback)};
}
export function sedanCollector(){return roadCollector('sedan');}
export function hatchCollector(){return roadCollector('hatch');}
export function vanCollector(){return roadCollector('van');}
export function namedRoadCollector(){return roadCollector(Object.keys(namedIds));}
export function ordinaryCollector(){return roadCollector(['hatch','sedan','van',...Object.keys(namedIds)]);}
function roadCollector(kind){
 const kinds=Array.isArray(kind)?kind:[kind];
 let epoch=null,capacity=null,admissions=0,frames=0,contacts=0,intrinsic=0,handbacks=0,failure=null;const retained=new Map(),samples=[];
 return {inspect(s){
  if(!s.physics?.r2)return;
  const p=s.physics,r=p.r2;
  if(epoch===null)epoch=p.epoch;assert.equal(p.epoch,epoch,'collector cannot span Scene lifetimes');
  const envelope=r.local_envelope,limit=envelope?.road_peers;
  assert(envelope?.global_city_union==='required_open'&&(
   envelope.scope==='city_car_union_sparse_contacts_full_scheduled_rail_reserved_services'&&envelope.sparse_contacts===true&&limit===1024
   ||['local_road_police_inspector','local_road_police_inspector_full_scheduled_rail_reserved_services'].includes(envelope.scope)&&limit===32
  ),'unrecognized actual R2 peer capacity');
  if(capacity===null)capacity=limit;assert.equal(limit,capacity,'same Scene changed its prepaid peer capacity');
  const cohort=[...(r.nearby_four_wheel??r.nearby_sedans??[]),...(r.ridden_bikes??[])];
  assert(cohort.length<=limit,'actual physical peer cohort exceeds its prepaid capacity');
  const ids=new Set();for(const n of cohort){assert(Number.isSafeInteger(n.id?.slot)&&n.id.slot>=0&&Number.isSafeInteger(n.id?.generation)&&n.id.generation>0,'actual peer full ID unavailable');const k=key(n.id);assert(!ids.has(k),'duplicate actual physical peer full ID');ids.add(k);}
  const nodes=kind==='sedan'?(r.nearby_sedans??[]):(r.nearby_four_wheel??[]).filter(n=>kinds.includes(n.readback?.kind));
  assert(nodes.length<=limit);
  const live=new Set();
  for(const node of nodes){
   const id=key(node.id);live.add(id);const old=retained.get(id);
   // Cold Source parked bodies can enter Motion without ever being Traffic.
   // Their actual full-ID cabin supplies the same canonical class/variant.
   const loose=same(s.player_vehicle?.id,node.id)?s.game.car:s.player_vehicle?.loose_cabins?.find(v=>same(v.id,node.id))?.car;
   const descriptor=s.traffic?.state?.profiles?.find(v=>same(v.id,node.id))
    // ChassisWire omits variant:None, unlike Traffic's explicit null field.
    ??(loose?{...loose,variant:loose.variant??null}:undefined);
   const profile=descriptor?(kind==='sedan'?sourceSedanProfile(descriptor):sourceRoadProfile(descriptor)):old?.profile;
   assert(profile,'authentic actual road-car profile was not observed before transfer');
   if(old)assert.equal(profile,old.profile,'same Source identity changed its canonical profile');
   let value;try{value=roadState(s,node,profile,old?.node);}catch(error){
    failure??={id:node.id,epoch:p.epoch,sequence:p.scene.steps,previous:old?.node??null,current:structuredClone(node),source_parked_handback:structuredClone(s.player_vehicle?.loose_cabins?.find(v=>same(v.id,node.id))?.source_parked_handback??null),error:error.message};throw error;
   }
   if(old&&node.body_handle.some((v,i)=>v!==old.node.body_handle[i]))handbacks++;
   if(!old){admissions++;if(samples.length<32)samples.push({id:node.id,class:profile.class,variant:profile.variant,mass:profile.spec.mass,drive:profile.spec.drive,sequence:p.scene.steps});}
   retained.set(id,{node:value,profile});frames++;
   contacts+=r.contacts.filter(c=>c.already_solved&&(same(c.key?.Car,node.id)||same(c.source,node.id))).length;
   intrinsic+=r.npc_prop_impacts.intrinsic?.filter(e=>same(e.body,node.id)).length??0;
  }
  for(const id of retained.keys())if(!live.has(id))retained.delete(id);
  assert(retained.size<=limit);
 },summary(){return {admissions,body_capacity:capacity,retained_bodies:retained.size,sampled_frames:frames,sampled_solved_contacts:contacts,sampled_intrinsic_notices:intrinsic,authenticated_parked_handbacks:handbacks,failure,samples,
   scope:`read-only genuine nearby ${kinds.join('/')} bodies on the selected ordinary route; sampled contacts are not unique event totals`,
   finite_body_observed:frames>0,contact_observed:contacts>0,ordinary_takeover_qualified:false,audio_output_measured:false,performance_qualified:false};}};
}
export function selfTest(){
 const id={slot:4,generation:1},profile=profiles.find(p=>p.variant?.id==='diesel');
 const m={kind:'sedan',owner:7,sequence:9,wheel_count:4,mass:profile.spec.mass,linear_velocity:[1,0,0],angular_velocity:[0,0,0],wheel_rotation:[1,2,3,4],wheel_steering:[0,0,0,0],suspension_length:[.2,.2,.2,.2],wheel_contact:[true,true,true,true],model:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[1,2,-3,1]]};
 const node={id,body_handle:[4,1],readback:m},s={physics:{epoch:7,scene:{steps:9},r2:{local_envelope:{scope:'local_road_police_inspector',road_peers:32,global_city_union:'required_open'},nearby_sedans:[node],proxies:[],contacts:[],npc_prop_impacts:{intrinsic:[]}}},traffic:{state:{profiles:[{id,variant:profile.variant}]},poses:[{id,class:'sedan',x:1,y:3,wheel_picture:{physical:false,external:m}}]}};
 const previous=sedanState(s,node,profile);sedanState(s,node,profile,previous);
 const gone=structuredClone(s);gone.physics.ready=true;gone.physics.r2_ready=true;gone.physics.scene.epoch=7;gone.physics.r2.pending_contacts=false;gone.traffic.poses=[];gone.traffic.state={steps:9,profiles:[],retired_source_ids:[id]};gone.motion={poses:[],loose_life:{sequence:9}};
 const retiring=sedanState(gone,gone.physics.r2.nearby_sedans[0],profile,previous);assert.equal(retiring.picture_owner,'source_retired_pending_physics');sedanState(gone,gone.physics.r2.nearby_sedans[0],profile,retiring);
 for(const change of [s=>s.traffic.state.retired_source_ids[0]={slot:id.slot,generation:2},s=>s.traffic.state.steps--,s=>s.motion.loose_life.sequence--,s=>s.physics.scene.epoch++,s=>s.physics.r2.pending_contacts=true,s=>s.player_vehicle={loose_cabins:[{id}]},s=>s.traffic.state.profiles=[{id}],s=>s.player_vehicle={presentation:{id}}]){const bad=structuredClone(gone);change(bad);assert.throws(()=>sedanState(bad,bad.physics.r2.nearby_sedans[0],profile,previous));}
 assert.throws(()=>sedanState(gone,gone.physics.r2.nearby_sedans[0],profile),'retired unknown body has no prior actual owner');
 const lingering=structuredClone(gone);lingering.physics.scene.steps++;lingering.traffic.state.steps++;lingering.motion.loose_life.sequence++;lingering.physics.r2.nearby_sedans[0].readback.sequence++;assert.throws(()=>sedanState(lingering,lingering.physics.r2.nearby_sedans[0],profile,retiring),/survived another physics step/);
 const returned=structuredClone(s),rn=returned.physics.r2.nearby_sedans[0];rn.body_handle=[8,3];rn.readback.sequence=11;returned.physics.scene.steps=11;
 returned.player_vehicle={loose_cabins:[{id:{...id},car:{class:'sedan',variant:profile.variant},source_parked_handback:{epoch:7,sequence:9}}]};
 const accepted=sedanState(returned,rn,profile,previous);assert.deepEqual(accepted.source_parked_handback,{epoch:7,sequence:9});
 const returns=sedanCollector();returns.inspect(s);returns.inspect(returned);assert.equal(returns.summary().authenticated_parked_handbacks,1);
 for(const change of [s=>delete s.player_vehicle,s=>s.player_vehicle.loose_cabins[0].id.generation++,s=>s.player_vehicle.loose_cabins[0].source_parked_handback.epoch++,s=>s.player_vehicle.loose_cabins[0].source_parked_handback.sequence=8,s=>s.player_vehicle.loose_cabins[0].source_parked_handback.sequence=12]){
  const bad=structuredClone(returned);change(bad);const checked=sedanCollector();checked.inspect(s);assert.throws(()=>checked.inspect(bad),/without a new Source handback/);assert.deepEqual(checked.summary().failure.previous.body_handle,[4,1]);assert.deepEqual(checked.summary().failure.current.body_handle,[8,3]);
 }
 const repeated=structuredClone(returned);repeated.physics.r2.nearby_sedans[0].body_handle=[9,4];assert.throws(()=>sedanState(repeated,repeated.physics.r2.nearby_sedans[0],profile,accepted),/without a new Source handback/);
 const collector=sedanCollector();collector.inspect(s);collector.inspect(s);assert.equal(collector.summary().admissions,1);
 for(const change of [s=>s.physics.r2.local_envelope.road_peers++,s=>s.physics.r2.local_envelope.global_city_union='truncated',s=>s.physics.r2.nearby_sedans.push(s.physics.r2.nearby_sedans[0])]){const bad=structuredClone(s);change(bad);assert.throws(()=>sedanCollector().inspect(bad));}
 for(const change of [s=>s.physics.r2.proxies.push({key:{Car:id}}),s=>s.physics.r2.nearby_sedans[0].readback.mass=90,s=>s.traffic.poses[0].x++,s=>s.traffic.poses[0].wheel_picture.physical=true]){
  const bad=structuredClone(s);change(bad);assert.throws(()=>sedanState(bad,bad.physics.r2.nearby_sedans[0],profile));
 }
 const van=roadProfiles.find(p=>p.class==='van'),v=structuredClone(s);
 v.physics.r2.nearby_sedans=[];v.physics.r2.nearby_four_wheel=[structuredClone(node)];
 const vn=v.physics.r2.nearby_four_wheel[0];vn.class='van';vn.readback.kind='van';vn.readback.mass=van.spec.mass;
 v.traffic.poses[0].class='van';v.traffic.poses[0].wheel_picture.external=vn.readback;
 v.traffic.state.profiles[0]={id,class:'van',variant:null};
 roadState(v,vn,van);const vans=vanCollector();vans.inspect(v);vans.inspect(v);assert.equal(vans.summary().admissions,1);
 const cold=structuredClone(v);cold.traffic.state.profiles=[];cold.player_vehicle={loose_cabins:[{id:{...id},car:{class:'van',body_style:'default'}}]};
 const parked=vanCollector();parked.inspect(cold);assert.equal(parked.summary().admissions,1,'real base Van Car omits variant:None');
 for(const change of [s=>s.player_vehicle.loose_cabins[0].id.generation++,s=>s.player_vehicle.loose_cabins[0].car.variant={id:'invented',name:'invented'},s=>s.player_vehicle.loose_cabins=[]]){const bad=structuredClone(cold);change(bad);assert.throws(()=>vanCollector().inspect(bad),/authentic actual road-car profile/);}
 const sedans=sedanCollector();sedans.inspect(v);assert.equal(sedans.summary().admissions,0);assert.throws(()=>sedanState(v,vn,van));
 assert.equal(sourceRoadProfile({class:'van',variant:{id:'van',name:'invented'}}),undefined);
 for(const kind of Object.keys(namedIds)){
  const profile=roadProfiles.find(p=>p.class===kind),n=structuredClone(v),node=n.physics.r2.nearby_four_wheel[0];
  node.class=kind;node.readback.kind=kind;node.readback.mass=profile.spec.mass;
  n.traffic.poses[0].class=kind;n.traffic.poses[0].wheel_picture.external=node.readback;
  n.traffic.state.profiles[0]={id,class:kind,variant:profile.variant};
  const named=namedRoadCollector();named.inspect(n);named.inspect(n);assert.equal(named.summary().admissions,1);assert.equal(named.summary().samples[0].class,kind);
  assert.equal(sourceRoadProfile({class:kind,variant:null}),undefined);
 }
 assert(sourceRoadProfile({class:'hatch',variant:null}));
 assert.equal(roadProfiles.filter(p=>p.class==='hatch').length,14);
 assert.equal(sourceRoadProfile({class:'hatch',variant:{id:'hatch',name:'invented'}}),undefined);
 assert.equal(sourceRoadProfile({class:'bus',variant:null}),undefined);
 assert.equal(sourceRoadProfile({class:'minibus',variant:null}),undefined);
 assert.equal(sourceRoadProfile({class:'taxi',variant:{id:'taxi',name:'Rivière|X'} }),undefined);
 assert.equal(sourceSedanProfile({class:'van',variant:null}),undefined);
}
