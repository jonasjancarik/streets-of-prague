// Actual source-compatible empty four-wheel lifecycle. Runs are Root's serialized GPU
// work; --self-test is CPU-only. No synthetic NPC vacancy, spawn or teleport.
import assert from 'node:assert/strict';
import {heavyRoad,heavyProfile,heavyEye,heavyCapture,selfTestHeavy} from './rust-heavy-road-check.mjs';
import {startupStockPlan,validateStartupStock,checkStartupInputs,selfTest as startupStockSelfTest} from './rust-startup-stock-check.mjs';
import {validateOwnedCarR2,ownedRoadIdentity,selfTest as vanR2SelfTest} from './rust-rapier-r2-van-check.mjs';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,statSync,writeFileSync,renameSync} from 'node:fs';
import {createServer} from 'node:net';
import {dirname,join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import proj4 from 'proj4';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {command as send} from './rust-control.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {checkIn} from './game-lock.mjs';
import {observeTaxiOffer,mission as taxiMission,selfTest as taxiOfferSelfTest} from './rust-taxi-offer-check.mjs';
import {assertPersisted as assertFarePersisted,assertSaved as assertFareSaved} from './rust-taxi-fare-check.mjs';
import {sourceRestoreData} from './rust-ferry-check.mjs';
import {ordinaryCollector,sourceRoadProfile,roadState} from './rust-rapier-r2-sedans.mjs';
import {authenticateInitialFacadeCache} from './rust-facade-cache-auth.mjs';
import {districtPlan,observeDistrict,converged as districtSourcesReady,selfTest as districtSelfTest} from './rust-district-route-check.mjs';
import {storeTracePhysics,readCaptureStatus} from './rust-rapier-praha-smoke.mjs';
import {acceptedRenderSamples} from './rust-first-person-check.mjs';
export {acceptedRenderSamples} from './rust-first-person-check.mjs';
const root=resolve(import.meta.dirname,'..');
export const NAME='Schade|Avanta|1.4 T';
export const SOURCE_NAMES=Object.freeze({hatch:'Nordwerk|Vento|1.6',sedan:NAME,van:null,suv:'Schade|Vexa|1.5 T',estate:'Schade|Avanta Kombi|1.4 T',coupe:'Kronberg|Silhouette|3.0 S',pickup:'Prairie|Rancher|5.0 V8',taxi:'Schade|Avanta|1.5 T',truck:null,artic:null,garbage:null});
const NEAR_CLASS=Object.freeze({hatch:0,sedan:1,suv:2,van:3,coupe:4,estate:5,taxi:6,pickup:7});
const SOURCE_ENGINE_IDS=Object.freeze({sedan:'sedan',suv:'suv',estate:'estate',coupe:'flat6',pickup:'v8',taxi:'taxi'});
export const TAXI_PAINT='#e9c62f';
const hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const option=n=>process.argv.slice(2).find(a=>a.startsWith(`--${n}=`))?.slice(n.length+3);
const savePath=(p,s)=>join(p,`kv-${Buffer.from(`save:${s}`).toString('hex')}.json`);
const key=id=>`${id?.slot}:${id?.generation}`;
const wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const speed=s=>Math.hypot(s.game.car.vx,s.game.car.vy);
function read(p,max){const s=statSync(p);assert(s.isFile()&&s.size<=max,`bounded input missing/too large: ${p}`);return readFileSync(p);}
function json(p,v){const text=JSON.stringify(v,null,2);assert(Buffer.byteLength(text)<16*1024*1024);writeFileSync(p,text);}
// Keep the first scenario failure independently of later shutdown/receipt I/O.
// A secondary artifact failure must never replace that original exception.
export function recordSmokeFailure(out,name,error,original){
  try{json(join(out,name+'.json'),{error:error?.stack??String(error)});}catch(writeError){console.error(`Could not preserve ${name}: ${writeError.message}`);}
  return original??error;
}
export function storeOwnedTracePhysics(out,index,physics){
  assert(Number.isInteger(index)&&index>=0&&index<80,'existing owned trace bound');
  // The existing fare carrier permits80 marks. Preserve the shared writer's
  // 64-file segment limit without enlarging records or discarding later marks.
  const segment=Math.floor(index/64),directory=segment?join(out,'trace-'+segment):out;
  if(segment)mkdirSync(directory,{recursive:true});
  const record=storeTracePhysics(directory,index%64,physics);
  return segment&&record?{...record,file:'trace-'+segment+'/'+record.file}:record;
}
export function ownedPlayerReceipt(out,index,player,capture){
  assert(Number.isInteger(index)&&index>=0&&index<80,'existing owned trace bound');
  if(player===undefined)return {};
  let record;
  if(capture){
    assert(/^[a-z0-9-]+\.json$/.test(capture),'local immutable capture record required');
    const raw=read(join(out,capture),16*1024*1024);
    assert.deepEqual(JSON.parse(raw).player_vehicle,player,'capture does not contain this actual player owner');
    record={file:capture,bytes:raw.length,sha256:hash(raw),field:'player_vehicle'};
  }else{
    const file='trace-player-'+String(index).padStart(2,'0')+'.json',raw=JSON.stringify(player,null,2);
    assert(Buffer.byteLength(raw)<16*1024*1024,'bounded actual player owner');writeFileSync(join(out,file),raw,{flag:'wx'});
    record={file,bytes:Buffer.byteLength(raw),sha256:hash(raw)};
  }
  // Keep the readable active owner, with the COMPLETE growing cabin roster in
  // its immutable record. The roster is evidence, not repeated report payload.
  const {loose_cabins,...summary}=player;
  return {player_vehicle:{...summary,loose_cabins_count:loose_cabins?.length??0},player_vehicle_record:record};
}
const SOURCE_PROFILES=JSON.parse(readFileSync(new URL('../rust/tests/fixtures/vehicles.json',import.meta.url))).profiles;
export function sourceVariant(vehicle,name=SOURCE_NAMES[vehicle]){
 if(heavyRoad(vehicle)){assert.equal(name,null);return heavyProfile(vehicle);}
 const p=SOURCE_PROFILES.find(p=>p.class===vehicle&&p.body_style==='default'&&(name===null?p.variant===null:p.variant?.name===name));assert(p&&sourceRoadProfile(p),'requested Source profile is not admitted');return p;
}
export function nearCabinEye(raw,vehicle){if(heavyRoad(vehicle))return heavyEye(vehicle);assert.equal(raw.subarray(0,8).toString(),'SOPNEAR1');const m=JSON.parse(raw.subarray(64,64+raw.readUInt32LE(12))),l=m.bodies.find(b=>b.class===vehicle)?.cabin_layout;assert(l?.length>=12&&l.every(Number.isFinite));return[l[9]-.06,Math.min(l[3]+.205+.74,l[5]-.1),-l[10]];}
export function deriveSeed(seed,vehicle='sedan',area='ujezd',sourceName=SOURCE_NAMES[vehicle],constructorChoice=false){
  if(constructorChoice)assert(['hatch','suv','estate','taxi','coupe','pickup'].includes(vehicle)&&sourceName===null,'only actual Source null-constructor families');else sourceVariant(vehicle,sourceName);
  assert(Object.hasOwn(SOURCE_NAMES,vehicle),'unsupported owned vehicle');
  assert.equal(seed.v,2);assert.equal(seed.area,area,'supply a genuine save from the selected map');assert.equal(seed.car,null,'supply a genuine on-foot seed');
  if(area==='ujezd')assert.equal(seed.clock,43200,'supply genuine noon seed; no clock patch');
  else assert(Number.isFinite(seed.clock)&&seed.clock>=0&&seed.clock<604800,'genuine Source week clock required');
  assert.equal(seed.heat,0);assert.deepEqual(seed.weather,{kind:'clear',fixed:true});
  return deriveCarFields(seed,vehicle,sourceName);
}
// Browser fixtures derive only car identity/heading from the same authentic
// Source descriptor, facing north along the existing2_1 ->2_2 route.
// The actual live map, position, clock and opaque fields
// remain untouched; native noon-seed qualification above remains unchanged.
export function deriveBrowserVan(seed){
  sourceVariant('van',null);assert.equal(seed.v,2);assert.equal(seed.area,'ujezd');assert.equal(seed.car,null);
  assert(Number.isFinite(seed.clock)&&seed.clock>=0&&seed.clock<604800);
  assert.equal(seed.heat,0);assert.deepEqual(seed.weather,{kind:'clear',fixed:true});
  return deriveCarFields(seed,'van',null,0);
}
// Same actual descriptor factory for the already prepared ordinary browser kit.
export const BROWSER_ORDINARY_NAMES=Object.freeze({hatch:SOURCE_NAMES.hatch,suv:SOURCE_NAMES.suv,estate:SOURCE_NAMES.estate,pickup:SOURCE_NAMES.pickup,taxi:SOURCE_NAMES.taxi,sedan:SOURCE_NAMES.sedan,coupe:SOURCE_NAMES.coupe});
export function deriveBrowserOrdinary(seed,vehicle){
  assert(Object.hasOwn(BROWSER_ORDINARY_NAMES,vehicle),'browser class needs its real additional consumer');
  const name=BROWSER_ORDINARY_NAMES[vehicle];sourceVariant(vehicle,name);
  assert.equal(seed.v,2);assert.equal(seed.area,'ujezd');assert.equal(seed.car,null);
  assert(Number.isFinite(seed.clock)&&seed.clock>=0&&seed.clock<604800);
  assert.equal(seed.heat,0);assert.deepEqual(seed.weather,{kind:'clear',fixed:true});
  return deriveCarFields(seed,vehicle,name,0);
}
export const SOURCE_BUS_PAINT='#c8102e';
export function deriveBrowserBus(seed,vehicle){
  assert(['bus','minibus'].includes(vehicle),'actual saved Source bus class required');
  assert.equal(seed.v,2);assert.equal(seed.area,'ujezd');assert.equal(seed.car,null);
  assert(Number.isFinite(seed.clock)&&seed.clock>=0&&seed.clock<604800);
  assert.equal(seed.heat,0);assert.deepEqual(seed.weather,{kind:'clear',fixed:true});
  const result=deriveCarFields(seed,vehicle,null,0);result.car.paint=SOURCE_BUS_PAINT;return result;
}
function deriveCarFields(seed,vehicle,sourceName,heading=180){
  const result={...structuredClone(seed),car:{type:vehicle,paint:vehicle==='taxi'?TAXI_PAINT:vehicle==='garbage'?'#e8701e':'#12AbEF',variant:sourceName,damage:0,broken:0,blows:[],ram:false,radio:3},heading};
  if(vehicle!=='sedan')delete result.car.ram;
  const unowned=s=>{const c=structuredClone(s);delete c.car;delete c.heading;return c;};
  assert.deepEqual(unowned(result),unowned(seed),'seed changed fields besides source car/heading');return result;
}
export function validateSeated(s,vehicle='sedan',sourceName=SOURCE_NAMES[vehicle]){
  const expected=sourceVariant(vehicle,sourceName).variant;
  const p=s.player_vehicle,c=s.game.car;
  assert(s.game.driving&&p?.controlled&&p.phase==='Seated','actual seated owner unavailable');
  assert.equal(p.kind,vehicle);assert.equal(c.class,vehicle);assert(!c.two,'four-wheel body substituted a cycle');
  if(vehicle==='taxi')assert.equal(p.paint,TAXI_PAINT,'Source Taxi forced paint was not retained');
  if(expected===null)assert(c.variant==null,'base profile acquired an invented variant');else{assert.equal(c.variant?.name,expected.name);assert.equal(c.variant?.id,expected.id);}
  assert(p.id&&Number.isInteger(p.id.slot)&&p.id.generation>0&&Number.isSafeInteger(p.key)&&p.key>2,'real City lease absent');
  assert(p.appearance_ready&&p.parked?.car.class==='hatch','real SELF/original Hatch absent');
  if(p.restored_radio){assert.equal(p.restored_radio.key,p.key,'restored station belongs to another body');assert.equal(p.restored_radio.station,3);assert.equal(p.restored_station_for_active_body,3);}
  for(const a of [...(s.traffic?.poses??[]),...(s.motion?.poses??[])])assert.notEqual(key(a.id),key(p.id),'controlled ID also published as AI/loose body');
  return p;
}
export function validateSeatedCapture(s,vehicle,view,sourceName=SOURCE_NAMES[vehicle]){
  const p=validateSeated(s,vehicle,sourceName),v=p.presentation,d=s.capture_draw;
  if(vehicle==='hatch'&&s.source_hatch){
    // Restored Source Hatch uses the paid ReadyHatch.secondary binding. Its
    // renderer ID exists ONLY after that exact secondary pose is ready; the
    // primary hatch_pose belongs to Original and is not this body's picture.
    assert.equal(s.game.view,view,'Source Hatch capture used another actual camera view');
    const h=s.source_hatch,proof=validateOwnedCarR2(s,'hatch'),owned=s.physics.r2.owned_four_wheel;
    assert(proof&&key(proof.id)===key(p.id)&&s.physics.scene.epoch===s.physics.epoch,'Source Hatch physical epoch/full ID absent');
    assert(h.binding_ready&&h.id&&key(h.id)===key(p.id),'Source Hatch actual secondary binding/full ID absent');
    if(Object.hasOwn(h,'picture_id'))assert(h.picture_id&&key(h.picture_id)===key(p.id),'Source Hatch renderer picture differs from its lease');
    assert(s.hatch_active&&s.hatch_pose_ready,'actual formed Hatch/Original resources unavailable');
    assert(!v?.packet_ready&&v?.id===null&&v?.role===null,'Source Hatch also has a generic controlled picture owner');
    assert.equal(s.capture_samples,acceptedRenderSamples(s));assert(d?.actor_draws>=(view==='eye'?1:2)&&d.triangles>0,'actual formed Source actor draw report missing');
    assert(owned.readback.model.flat().every(Number.isFinite));
    const c=s.cockpit;assert(c&&!c.refusal&&!c.render.original_hatch,'Source Hatch selected another cabin owner');
    if(view==='eye')assert(c.profile==='NativeCockpit'&&key(c.render.city)===key(p.id)&&c.render.self_hidden&&c.hide_self&&c.hide_own_glazing,'Source Hatch eye view lacks its exact cabin mask');
    else assert(c.render.city===null&&!c.render.self_hidden,'Source Hatch cabin mask survived an exterior view');
    return{renderer:'ReadyHatch.secondary',id:p.id,epoch:proof.epoch,sequence:proof.sequence,view,aggregate_actor_draws:d.actor_draws,triangles:d.triangles,scope:'actual same-ID ready secondary binding and physical pose; Source NativeDetailed submits its opaque/glazing passes, aggregate draw report and PNG retained for visibility review'};
  }
  assert(v?.packet_ready&&key(v.id)===key(p.id)&&v.role==='seated','actual controlled packet association absent');
  if(view==='overhead'){assert.equal(v.near,false);assert(d.city_car_instances>0);}else{assert(v.near&&d.near_city_car_instances>0&&s.near_traffic.render.class_counts[NEAR_CLASS[vehicle]]>0,'actual source close vehicle cohort absent');}
  return{renderer:'controlled_near_city',id:p.id,epoch:v.epoch,view};
}
export function captureMetadataHold(status,frame,expected){
  if(status.physics?.ready===false||status.physics?.r2_ready===false)return captureRetirementHold(status,frame,expected);
  if(status.ground_ready)return null;
  // can_tick includes the Source builtUp owner at the CURRENT graph revision.
  // A metadata callback can invalidate that gate after a completed fixed step
  // while real collision/render support remains present. Only this named case
  // may prepare again; a missing floor, body, draw or terminal fault still fails.
  assert.equal(status.error,undefined);assert(status.blocked===false&&Number.isFinite(status.ground),'actual capture floor unavailable');
  const c=status.country_density,p=status.physics,r=p?.r2;
  assert(c?.profile==='source_owned_building_area'&&c.ready===false&&c.pending===0&&c.wait===null,'ground is unavailable for another actual reason');
  assert(!status.tile_errors?.length&&!status.presentation_error&&!p.error&&!p.scene.fault&&!p.io?.upgrade?.error,'actual capture Source/physics failure');
  assert(p.ready&&p.r2_ready&&!p.r2_consumer_wait&&!p.held_source_prefix&&status.streaming?.required_missing===0&&status.streaming.failed===0,'actual capture physical/support source is not ready');
  assert(status.navigation?.revision>=0&&!status.navigation.errors?.length,'actual metadata revision failed');
  assert.equal(p.epoch,expected.epoch);assert.deepEqual(status.player_vehicle.id,expected.id);assert.equal(status.game.view,expected.view);assert.deepEqual(frame.game,status.game);
  assert(frame.physics?.epoch===p.epoch&&frame.physics.scene.steps===p.scene.steps&&frame.physics.ready&&frame.physics.r2_ready&&frame.presentation_frame_ready,'actual draw and physics frame differ');
  assert(frame.capture_samples===acceptedRenderSamples(frame)&&frame.capture_draw?.actor_draws>0,'actual preparing frame was not drawn with its accepted Source AA');
  if(expected.seated){if(heavyRoad(expected.vehicle))heavyCapture({...status,...frame},expected.vehicle,expected.view,true);else validateSeatedCapture({...status,...frame},expected.vehicle,expected.view,expected.sourceName);}
  const b=r?.owned_four_wheel?.readback??r?.readback;assert(b?.motion.owner===p.epoch&&b.motion.sequence===p.scene.steps&&b.motion.wheel_contact.length===4&&b.motion.wheel_contact.every(Boolean),'actual capture wheel support is absent');
  const required=p.io.cpu_admission.required_render_gpu;assert(required.ready&&required.current_packets_ready&&!required.unknown_packets&&!required.scene_cpu_pending,'actual required render/support packets are unavailable');
  return{reason:'source_building_area_metadata_revision',epoch:p.epoch,sequence:p.scene.steps,revision:status.navigation.revision,id:expected.id,view:expected.view};
}
export function captureRetirementHold(status,frame,expected){
  // Semantic tile retirement invalidates surviving support AFTER an ordinary
  // completed step. Only the next real synchronize may make that owner ready;
  // keep this preparing picture separate instead of validating it as ready.
  const p=status.physics,r=p?.r2,u=p?.io?.upgrade;
  assert(p?.requested&&p.compiled&&p.r2_requested&&p.ready===false&&p.r2_ready===false,'another actual capture physics hold');
  assert(p.io.source_retirement_ready===false&&u?.wait==='Source parked semantic retirement acknowledgement'&&!u.pending&&!u.preparing,'capture lacks the actual retirement acknowledgement hold');
  assert.equal(status.error,undefined);assert(status.ground_ready&&!status.blocked&&Number.isFinite(status.ground),'actual retirement capture floor unavailable');
  assert(!p.error&&!p.scene.fault&&!u.error&&!status.presentation_error&&!status.tile_errors?.length&&!status.motion?.fault&&!status.cycles?.error,'actual retirement capture owner failed');
  assert(!p.held_source_prefix&&!p.r2_consumer_wait&&!p.support_unready&&!r?.pending_contacts&&!r?.pending_knock_confirmation,'another physical/contact authority is pending');
  assert.equal(p.epoch,expected.epoch);assert.equal(p.scene.epoch,p.epoch);assert.equal(p.scene.steps,expected.sequence);
  assert.deepEqual(status.player_vehicle.id,expected.id);assert.equal(status.game.view,expected.view);assert.deepEqual(frame.game,status.game);
  const fp=frame.physics;assert(fp?.epoch===p.epoch&&fp.scene.epoch===p.epoch&&fp.scene.steps===p.scene.steps&&fp.ready===false&&fp.r2_ready===false&&fp.io.source_retirement_ready===false&&fp.io.upgrade.wait===u.wait&&!fp.error&&!fp.scene.fault&&!fp.io.upgrade.error,'preparing capture has another physical owner/phase');
  assert(status.presentation_frame_ready&&frame.presentation_frame_ready&&frame.capture_draw?.actor_draws>0,'actual retirement picture unavailable');
  assert.equal(frame.capture_samples,acceptedRenderSamples(frame));
  const required=p.io.cpu_admission.required_render_gpu;assert(status.streaming.required_missing===0&&status.streaming.failed===0&&required.ready&&required.current_packets_ready&&!required.unknown_packets&&!required.scene_cpu_pending,'required capture/support packets unavailable');
  const id=expected.ownedId;assert(id&&Number.isSafeInteger(id.slot)&&id.generation>0,'same-Scene observed road-car identity absent');
  const hosted=key(status.player_vehicle.id)===key(id),car=hosted?status.game.car:status.player_vehicle.loose_cabins?.find(c=>key(c.id)===key(id))?.car;
  const profile=car&&sourceRoadProfile({...car,variant:car.variant??null});assert(profile&&profile.class===expected.vehicle,'actual retained Source car/lease absent');
  let motion,body,model;
  if(hosted){validateSeated(status,expected.vehicle,expected.sourceName);const owned=r.owned_four_wheel;assert(owned&&key(owned.id)===key(id)&&owned.class===expected.vehicle,'same occupied finite controller absent');body=owned.body_handle;motion=owned.readback?.motion;model=owned.readback?.model;assert(Math.hypot(car.x-owned.readback.position[0],car.y-owned.readback.position[1])<1e-8,'occupied finite pose differs');assert(!r.proxies.some(v=>v.key?.Car&&key(v.key.Car)===key(id)),'second retained physical authority');}
  else{const node=r.nearby_four_wheel?.find(n=>key(n.id)===key(id));assert(node,'same returned finite controller absent');roadState(status,node,profile);body=node.body_handle;motion=node.readback;model=node.readback.model;}
  assert(motion?.owner===p.epoch&&motion.sequence===p.scene.steps&&motion.wheel_count===4&&motion.wheel_contact.length===4&&motion.wheel_contact.every(Boolean),'actual retained road-car wheel support absent');
  assert(Array.isArray(model)&&model.length===4&&model.every(row=>row.length===4&&row.every(Number.isFinite)),'actual finite model unavailable');
  // Owned motion keeps its model beside motion; nearby readback is flat.
  const captured=hosted?fp.r2?.owned_four_wheel:fp.r2?.nearby_four_wheel?.find(n=>key(n.id)===key(id)),cm=hosted?captured?.readback?.motion:captured?.readback,cmodel=hosted?captured?.readback?.model:cm?.model;
  assert(captured&&key(captured.id)===key(id)&&captured.class===expected.vehicle&&captured.body_handle.every((v,i)=>v===body[i])&&cm?.owner===p.epoch&&cm.sequence===p.scene.steps&&Array.isArray(cmodel)&&cmodel.length===4&&cmodel.every((row,i)=>row.length===4&&row.every((v,j)=>v===model[i][j]))&&cm.wheel_contact.every(Boolean),'preparing draw has another actual finite body/readback');
  return{reason:'source_parking_retirement_support',epoch:p.epoch,sequence:p.scene.steps,id,view:expected.view};
}
export function interactionRetirementHold(s,expected){
  const p=s.physics,r=p?.r2,u=p?.io?.upgrade,play=s.game.boarding.play;
  assert.equal(s.error,undefined);assert(p?.requested&&p.compiled&&p.r2_requested&&p.ready===false&&p.r2_ready===false&&p.io.source_retirement_ready===false&&u?.wait==='Source parked semantic retirement acknowledgement'&&!u.pending&&!u.preparing,'another actual interaction readiness hold');
  assert(!p.error&&!p.scene.fault&&!u.error&&!s.presentation_error&&!s.tile_errors?.length&&!s.motion?.fault&&!s.cycles?.error&&!p.held_source_prefix&&!p.r2_consumer_wait&&!p.support_unready&&!r.pending_contacts&&!r.pending_knock_confirmation,'actual interaction owner/contact failure');
  assert.equal(p.epoch,expected.epoch);assert.equal(p.scene.epoch,p.epoch);assert.equal(p.scene.steps,expected.sequence);assert.equal(s.game.elapsed,expected.elapsed);
  assert(['in','out'].includes(expected.kind)&&play?.kind===expected.kind&&play.t===0&&s.player_vehicle.phase===(expected.kind==='in'?'Entering':'Exiting')&&s.game.driving===(expected.kind==='out'),'ordinary E did not start its genuine timed phase');
  assert.equal(key(s.player_vehicle.id),key(expected.id));assert(s.player_vehicle.appearance_ready&&!s.player_vehicle.legacy_solver&&s.player_vehicle.kind===expected.vehicle,'actual Source transition lease absent');
  const required=p.io.cpu_admission.required_render_gpu;assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground)&&s.presentation_frame_ready&&s.streaming.required_missing===0&&s.streaming.failed===0&&required.ready&&required.current_packets_ready&&!required.unknown_packets&&!required.scene_cpu_pending,'actual transition support/picture unavailable');
  const profile=sourceRoadProfile({...s.game.car,variant:s.game.car.variant??null});assert(profile?.class===expected.vehicle,'actual Source transition profile absent');
  const owned=r.owned_four_wheel&&key(r.owned_four_wheel.id)===key(expected.id)?r.owned_four_wheel:null,near=r.nearby_four_wheel?.find(n=>key(n.id)===key(expected.id));assert(!!owned!==!!near,'same transition has missing or double finite authority');
  // These are two real status shapes for the same finite controller, not a
  // substitute body or a projection of a different logical boarding phase.
  const node=owned?{...owned,readback:owned.body}:near;assert.deepEqual(node.body_handle,expected.body);roadState(s,node,profile);assert(node.readback.wheel_contact.every(Boolean),'actual transition wheel support absent');
  return{reason:'source_parking_retirement_support',epoch:p.epoch,sequence:p.scene.steps,id:expected.id,body:node.body_handle,kind:expected.kind,elapsed:s.game.elapsed};
}
// Aggregate family observations, never a per-ID GPU visibility proof.
export function validateFormedCapture(s,vehicle,view,expectedSamples=4){
  assert(['sedan','coupe'].includes(vehicle),'no formed observer for this family');
  const f=s.near_traffic?.[`formed_${vehicle}`],d=s.capture_draw;
  assert(f?.ready&&f.owns_source&&!f.gpu_error&&!f.cache_error,`complete formed ${vehicle} family not ready`);
  if(vehicle==='sedan'){
    if(view==='overhead')assert.equal(d.formed_sedan_draws,0,'formed close body leaked into overhead');
    else assert(d.formed_sedan_draws>0&&d.formed_sedan_instances>0,'complete coachwork/glazing was not drawn');
    return f;
  }
  assert.equal(f.gpu_error,null);assert.equal(f.cache_error,null);
  assert.equal(f.gpu_bytes,2317368,'actual Coupe geometry/weather resources absent');
  assert(Number.isSafeInteger(f.prepared_cpu_bytes)&&f.prepared_cpu_bytes>0&&f.prepared_cpu_bytes<=16*1024*1024);
  assert(Number.isSafeInteger(f.renderer_cpu_bytes)&&f.renderer_cpu_bytes>0);
  const r=f.status;assert(r&&Number.isInteger(f.instances)&&f.instances>=0&&f.instances<=1024);
  assert.equal(r.instances,f.instances);assert([1,4].includes(expectedSamples));assert.equal(r.samples,expectedSamples);assert.equal(r.profile,'NativeSunHemi');
  assert.equal(r.source_profile,'BaseLightingAtmosphereNoPost');assert(r.shared_registration_bytes>0);
  if(view==='overhead'){
    assert.equal(r.active,false);assert.equal(f.instances,0);assert.equal(d.formed_coupe_draws,0);assert.equal(d.formed_coupe_instances,0);
  }else{
    assert(r.active&&f.instances>0,'formed Coupe cohort was not published');
    assert.equal(f.instances,s.near_traffic.render.class_counts[4]);
    if(view==='eye'&&s.cockpit?.render?.city){assert(d.formed_coupe_draws>=1&&d.formed_coupe_draws<=3,'actual opaque plus other cars glazing spans required');}else assert.equal(d.formed_coupe_draws,2,'actual opaque and glazing submissions required');
    assert.equal(d.formed_coupe_instances,f.instances);assert(d.near_city_car_instances>=f.instances);
  }
  return f;
}
export function coupePlateGeometry(raw){
  assert(raw.length>=64&&raw.length<=16*1024*1024&&raw.toString('ascii',0,8)==='SOPCOUP1');
  const meta=raw.readUInt32LE(12),n=raw.readUInt32LE(16);
  assert.equal(raw.readUInt32LE(8),1);assert(meta<=256*1024);assert.equal(n,33578);
  assert.equal(raw.readUInt32LE(20),142824);assert.equal(raw.readUInt32LE(24),52);
  assert.equal(raw.readUInt32LE(28),2317352);assert.equal(raw.length,64+meta+2317352);
  assert.equal(hash(raw.subarray(64)),raw.subarray(32,64).toString('hex'));
  const provenance=JSON.parse(raw.subarray(64,64+meta)),payload=raw.subarray(64+meta);
  assert.equal(provenance.coupe_sha256,'6a29aa769b7fea7c302947a6150f52ce84db6b9608943c1d6d4f5556e280ae26');
  assert.equal(hash(payload),'eb7e283161d5595742b08c2c16d80ff53e6d118b7a8ba0f4efc8865b790a5b79');
  const sides=[{sum:[0,0,0],count:0},{sum:[0,0,0],count:0}];
  for(let i=0;i<n;i++){
    const at=i*52,tag=payload.readFloatLE(at+44);if(tag<5||tag>11)continue;
    const xyz=[0,4,8].map(o=>payload.readFloatLE(at+o));assert(xyz.every(Number.isFinite));
    const side=sides[xyz[0]>0?0:1];side.count++;xyz.forEach((v,k)=>side.sum[k]+=v);
  }
  sides.forEach(v=>assert.equal(v.count,28,'actual front/rear registration geometry missing'));
  return {front:sides[0].sum.map(v=>v/28),rear:sides[1].sum.map(v=>v/28),bounds:provenance.bounds};
}
export function plateMap(transform,p){
  assert(transform?.origin?.length===3&&transform.axes?.length===3);
  const result=transform.origin.map((o,k)=>o+transform.axes[0][k]*p[0]+transform.axes[2][k]*p[1]-transform.axes[1][k]*p[2]);
  assert(result.every(Number.isFinite));return result;
}
// Select between two around-body alternatives; this is not a navigation planner.
export function segmentHitsCar(a,b,car,margin=.35){
  const f=[Math.cos(car.h),Math.sin(car.h)],l=[Math.sin(car.h),-Math.cos(car.h)];
  const xy=p=>[f[0]*(p[0]-car.x)+f[1]*(p[1]-car.y),l[0]*(p[0]-car.x)+l[1]*(p[1]-car.y)];
  const start=xy(a),end=xy(b),half=[car.interaction_geometry.length/2+margin,car.interaction_geometry.width/2+margin];
  assert(half.every(v=>Number.isFinite(v)&&v>margin));let lo=0,hi=1;
  for(let k=0;k<2;k++){
    const delta=end[k]-start[k];if(Math.abs(delta)<1e-12){if(Math.abs(start[k])>half[k])return false;continue;}
    let x=(-half[k]-start[k])/delta,y=(half[k]-start[k])/delta;if(x>y)[x,y]=[y,x];lo=Math.max(lo,x);hi=Math.min(hi,y);if(lo>hi)return false;
  }
  return true;
}
const testSeed=()=>({v:2,area:'ujezd',at:1,car:null,clock:43200,heading:0,lat:50.079845779217706,lon:14.407037721644969,street:null,money:400,ticket:null,health:100,heat:0,weather:{kind:'clear',fixed:true},jobs:{done:{},failed:0,earned:0},rep:{},future:{keep:'\ud800'}});
export async function selfTestHatch(){
  const seed=testSeed(),before=JSON.stringify(seed),validator=await sourceValidator();
  const named=deriveSeed(seed,'hatch');assert.equal(named.car.variant,SOURCE_NAMES.hatch);assert.equal(JSON.stringify(seed),before);
  assert(validator.upgrade(named));assert(!('ram'in named.car));
  const dto=(id,name)=>({game:{driving:true,car:{class:'hatch',variant:{id,name}}},player_vehicle:{controlled:true,phase:'Seated',kind:'hatch',id:{slot:1,generation:1},key:4294967300,appearance_ready:true,parked:{car:{class:'hatch'}}}});
  validateSeated(dto('hatch',SOURCE_NAMES.hatch),'hatch');
  assert.throws(()=>validateSeated(dto('diesel',SOURCE_NAMES.hatch),'hatch'));
  assert.throws(()=>validateSeated(dto('hatch','Schade|Alva|1.0 T'),'hatch'));
  const absent=dto('hatch',SOURCE_NAMES.hatch);absent.game.car.variant=null;assert.throws(()=>validateSeated(absent,'hatch'));
  const {loadModels,carModule:C}=await import('./offline-city.mjs');await loadModels();
  let draws=0;const actual=new C.Car('hatch',()=>{draws++;return .5},1,-179,.7,'#12AbEF');assert.equal(draws,2);
  const choice=actual.modelName,variant=actual.variant,spec=actual.spec,mass=actual.mass;sourceVariant('hatch',choice);
  actual.setVariant(null);assert.equal(actual.modelName,choice);assert.equal(actual.variant,variant);assert.equal(actual.spec,spec);assert.equal(actual.mass,mass);assert.equal(draws,2,'setVariant(null) must not reroll');
  const request=deriveSeed(seed,'hatch','ujezd',null,true),requestRaw=JSON.stringify(request);assert(validator.upgrade(request));
  const saved={...structuredClone(request),car:{...request.car,variant:actual.modelName}};assert(validator.upgrade(saved));
  for(const load of ['menu','cold']){
    let restoredDraws=0;const restored=new C.Car(saved.car.type,()=>{restoredDraws++;return .99},1,-179,.7,saved.car.paint);
    restored.setVariant(saved.car.variant);assert.equal(restoredDraws,2,load+' constructor draw count');assert.equal(restored.modelName,choice);assert.equal(restored.variant.id,variant.id);validateSeated(dto(restored.variant.id,restored.modelName),'hatch',choice);
  }
  assert.equal(JSON.stringify(request),requestRaw,'selected-load auto retains the original null request');
  actual.setVariant(SOURCE_NAMES.hatch);assert.equal(actual.modelName,SOURCE_NAMES.hatch);assert.equal(actual.variant.id,'hatch');assert.equal(draws,2);
  assert.equal(JSON.stringify(seed),before);return{default:SOURCE_NAMES.hatch,constructor:choice,draws};
}
export async function selfTest(){vanR2SelfTest();await startupStockSelfTest();
  await taxiOfferSelfTest();await selfTestHatch();
  const seed=testSeed();
  const before=JSON.stringify(seed),d=deriveSeed(seed);assert.equal(JSON.stringify(seed),before);assert.equal(d.car.variant,NAME);assert.equal(d.future.keep,'\ud800');
  assert((await sourceValidator()).upgrade(d),'actual save.ts rejects named Sedan seed');
  for(const kind of ['hatch','suv','estate','taxi','coupe','pickup']){const c=deriveSeed(seed,kind,'ujezd',null,true);assert.equal(c.car.variant,null);assert((await sourceValidator()).upgrade(c),'actual save.ts rejects constructor request');}
  const van=deriveSeed(seed,'van');assert.equal(van.car.variant,null);assert(!('ram'in van.car));assert((await sourceValidator()).upgrade(van),'actual save.ts rejects base Van seed');
  const suv=deriveSeed(seed,'suv');assert.equal(suv.car.variant,SOURCE_NAMES.suv);assert(!('ram'in suv.car));assert((await sourceValidator()).upgrade(suv),'actual save.ts rejects named SUV seed');
  const missing=structuredClone(van);delete missing.car.variant;assert(!(await sourceValidator()).upgrade(missing),'actual source requires variant:null');
  assert.throws(()=>deriveSeed({...seed,clock:0}));assert.throws(()=>deriveSeed({...seed,car:{}}));
  const s={game:{driving:true,car:{class:'sedan',variant:{id:'sedan',name:NAME}}},player_vehicle:{controlled:true,phase:'Seated',kind:'sedan',id:{slot:1,generation:1},key:4294967300,appearance_ready:true,parked:{car:{class:'hatch'}}}};
  validateSeated(s);assert.throws(()=>validateSeated({...s,game:{...s.game,car:{class:'hatch'}}}));assert.throws(()=>validateSeated({...s,motion:{poses:[{id:s.player_vehicle.id}]}}));
  validateSeated({...s,game:{driving:true,car:{class:'van',variant:null}},player_vehicle:{...s.player_vehicle,kind:'van'}},'van');
  const actualSuv={...s,game:{driving:true,car:{class:'suv',variant:{id:'suv',name:SOURCE_NAMES.suv}}},player_vehicle:{...s.player_vehicle,kind:'suv'}};
  validateSeated(actualSuv,'suv');
  assert.throws(()=>validateSeated({...actualSuv,game:{driving:true,car:{class:'suv',variant:null}}},'suv'));
  assert.throws(()=>validateSeated({...actualSuv,game:{driving:true,car:{class:'suv',variant:{id:'diesel',name:SOURCE_NAMES.suv}}}},'suv'));
  const estate=deriveSeed(seed,'estate');assert.equal(estate.car.variant,SOURCE_NAMES.estate);assert(!('ram'in estate.car));assert((await sourceValidator()).upgrade(estate),'actual save.ts rejects named Estate seed');
  const actualEstate={...s,game:{driving:true,car:{class:'estate',variant:{id:'estate',name:SOURCE_NAMES.estate}}},player_vehicle:{...s.player_vehicle,kind:'estate'}};
  validateSeated(actualEstate,'estate');assert.throws(()=>validateSeated({...actualEstate,game:{driving:true,car:{class:'estate',variant:null}}},'estate'));assert.throws(()=>validateSeated({...actualEstate,game:{driving:true,car:{class:'estate',variant:{id:'diesel',name:SOURCE_NAMES.estate}}}},'estate'));
  const coupe=deriveSeed(seed,'coupe');assert.equal(coupe.car.variant,SOURCE_NAMES.coupe);assert(!('ram'in coupe.car));assert((await sourceValidator()).upgrade(coupe),'actual save.ts rejects named Coupe seed');
  const actualCoupe={...s,game:{driving:true,car:{class:'coupe',variant:{id:'flat6',name:SOURCE_NAMES.coupe}}},player_vehicle:{...s.player_vehicle,kind:'coupe'}};
  validateSeated(actualCoupe,'coupe');assert.throws(()=>validateSeated({...actualCoupe,game:{driving:true,car:{class:'coupe',variant:{id:'coupe',name:SOURCE_NAMES.coupe}}}},'coupe'));assert.throws(()=>validateSeated({...actualCoupe,game:{driving:true,car:{class:'coupe',variant:null}}},'coupe'));assert.equal(NEAR_CLASS.coupe,4);
  const pickup=deriveSeed(seed,'pickup');assert.equal(pickup.car.variant,SOURCE_NAMES.pickup);assert(!('ram'in pickup.car));assert((await sourceValidator()).upgrade(pickup),'actual save.ts rejects named Pickup seed');
  const actualPickup={...s,game:{driving:true,car:{class:'pickup',variant:{id:'v8',name:SOURCE_NAMES.pickup}}},player_vehicle:{...s.player_vehicle,kind:'pickup'}};
  validateSeated(actualPickup,'pickup');assert.throws(()=>validateSeated({...actualPickup,game:{driving:true,car:{class:'pickup',variant:{id:'pickup',name:SOURCE_NAMES.pickup}}}},'pickup'));assert.throws(()=>validateSeated({...actualPickup,game:{driving:true,car:{class:'pickup',variant:null}}},'pickup'));assert.equal(NEAR_CLASS.pickup,7);
  const taxi=deriveSeed(seed,'taxi');assert.equal(taxi.car.variant,SOURCE_NAMES.taxi);assert.equal(taxi.car.paint,TAXI_PAINT);assert(!('ram'in taxi.car)&&!('box'in taxi.car));assert((await sourceValidator()).upgrade(taxi),'actual save.ts rejects named yellow Taxi seed');
  const actualTaxi={...s,game:{driving:true,car:{class:'taxi',variant:{id:'taxi',name:SOURCE_NAMES.taxi}}},player_vehicle:{...s.player_vehicle,kind:'taxi',paint:TAXI_PAINT}};
  validateSeated(actualTaxi,'taxi');assert.equal(NEAR_CLASS.taxi,6);
  assert.throws(()=>validateSeated({...actualTaxi,player_vehicle:{...actualTaxi.player_vehicle,paint:'#12AbEF'}},'taxi'));
  assert.throws(()=>validateSeated({...actualTaxi,game:{driving:true,car:{class:'taxi',variant:{id:'sedan',name:SOURCE_NAMES.taxi}}}},'taxi'));
  assert.throws(()=>validateSeated({...actualTaxi,game:{driving:true,car:{class:'taxi',variant:null}}},'taxi'));
  assert.throws(()=>validateFormedCapture({},'taxi','third'));
  const missingTaxiPaint=structuredClone(taxi);delete missingTaxiPaint.car.paint;assert(!(await sourceValidator()).upgrade(missingTaxiPaint));
  // Execute the original constructor with a deliberately different requested
  // colour: Source TYPES.taxi, not the test seed, must force the yellow paint.
  const {loadModels,carModule:C}=await import('./offline-city.mjs');await loadModels();let draws=0;
  const sourceTaxi=new C.Car('taxi',()=>{draws++;return .5},1,-179,.7,'#12AbEF');sourceTaxi.setVariant(SOURCE_NAMES.taxi);
  assert.equal(draws,2);assert.equal(sourceTaxi.paint,TAXI_PAINT);assert.equal(sourceTaxi.variant.id,'taxi');
  assert.equal([sourceTaxi.variant.make,sourceTaxi.variant.model,sourceTaxi.variant.engine].join('|'),SOURCE_NAMES.taxi);
  assert.equal(sourceTaxi.ram,undefined);assert.equal(sourceTaxi.courier,undefined);
  assert.equal(NEAR_CLASS.suv,2);assert.equal(NEAR_CLASS.estate,5);assert.equal(NAME,SOURCE_NAMES.sedan);
  const formed={near_traffic:{formed_coupe:{ready:true,owns_source:true,gpu_error:null,cache_error:null,gpu_bytes:2317368,prepared_cpu_bytes:2394540,renderer_cpu_bytes:256,instances:1,status:{active:true,instances:1,samples:4,profile:'NativeSunHemi',source_profile:'BaseLightingAtmosphereNoPost',shared_registration_bytes:4096}},render:{class_counts:[0,0,0,0,1]}},capture_draw:{formed_coupe_draws:2,formed_coupe_instances:1,near_city_car_instances:1}};
  validateFormedCapture(formed,'coupe','eye');validateFormedCapture(formed,'coupe','third');
  for(const field of ['ready','owns_source']){const bad=structuredClone(formed);bad.near_traffic.formed_coupe[field]=false;assert.throws(()=>validateFormedCapture(bad,'coupe','eye'));}
  for(const field of ['cache_error','gpu_error']){const bad=structuredClone(formed);bad.near_traffic.formed_coupe[field]='real failure';assert.throws(()=>validateFormedCapture(bad,'coupe','eye'));}
  const missingStatus=structuredClone(formed);delete missingStatus.near_traffic.formed_coupe.status;assert.throws(()=>validateFormedCapture(missingStatus,'coupe','third'));
  const top=structuredClone(formed);Object.assign(top.near_traffic.formed_coupe,{instances:0});Object.assign(top.near_traffic.formed_coupe.status,{active:false,instances:0});Object.assign(top.capture_draw,{formed_coupe_draws:0,formed_coupe_instances:0});validateFormedCapture(top,'coupe','overhead');
  top.capture_draw.formed_coupe_draws=2;assert.throws(()=>validateFormedCapture(top,'coupe','overhead'));
  const incomplete=structuredClone(formed);incomplete.capture_draw.formed_coupe_draws=1;assert.throws(()=>validateFormedCapture(incomplete,'coupe','third'));
  validateFormedCapture({near_traffic:{formed_sedan:{ready:true,owns_source:true}},capture_draw:{formed_sedan_draws:2,formed_sedan_instances:1}},'sedan','third');
  validateFormedCapture({near_traffic:{formed_sedan:{ready:true,owns_source:true}},capture_draw:{formed_sedan_draws:0}},'sedan','overhead');
  assert.deepEqual(plateMap({origin:[2,3,4],axes:[[1,0,0],[0,1,0],[0,0,1]]},[5,6,7]),[7,-4,10]);
  const hatch={x:1,y:-179,h:Math.PI/2,interaction_geometry:{length:3.9,width:1.75}};
  assert(segmentHitsCar([.9,-190],[.9,-176],hatch),'west return path must notice actual original Hatch');
  assert(!segmentHitsCar([4.6,-190],[4.6,-176],hatch),'east alternative incorrectly blocked');
  assert(segmentHitsCar([1,-179],[1,-179],hatch));assert(!segmentHitsCar([4,-179],[4,-179],hatch));
  assert.throws(()=>coupePlateGeometry(Buffer.alloc(64)));
}
async function main(){
  const vehicle=option('vehicle')??'sedan';assert(Object.hasOwn(SOURCE_NAMES,vehicle));
  const constructorChoice=process.argv.includes('--source-constructor');assert(!constructorChoice||!option('source-variant'),'choose named OR Source constructor');let sourceName=constructorChoice?null:option('source-variant')??SOURCE_NAMES[vehicle];if(!constructorChoice)sourceVariant(vehicle,sourceName);let nearby=ordinaryCollector(),nearbyEpoch=null,ownedR2Identity=null;const nearbyScenes=[];
  const departureCheck=process.argv.includes('--departure-check'),districtCheck=departureCheck||process.argv.includes('--district-check');let districtReceipt=null;
  assert(!departureCheck||!process.argv.includes('--district-check'),'choose the bounded departure OR complete district check');
  const r2Check=process.argv.includes('--rapier-r2-check');assert(!r2Check||Object.hasOwn(SOURCE_NAMES,vehicle),'actual admitted owned road vehicle required');
  assert(!districtCheck||(r2Check&&vehicle==='hatch'),'district journey uses the existing real R2 owned Hatch');
  const startupCheck=process.argv.includes('--startup-stock-check');assert(!startupCheck||r2Check,'geographic startup observer requires the actual R2 lifecycle');
  const formedCheck=process.argv.includes('--formed-check');
  const cockpitCheck=process.argv.includes('--cockpit-check');
  const taxiFareCheck=process.argv.includes('--taxi-fare-check'),taxiOfferCheck=process.argv.includes('--taxi-mission-check');
  assert(!(taxiFareCheck&&taxiOfferCheck),'select offer/give-up OR full fare');
  const taxiMissionCheck=taxiOfferCheck||taxiFareCheck;
  assert(!taxiMissionCheck||vehicle==='taxi','Taxi mission observer requires the genuine owned Taxi');
  assert(!formedCheck||['sedan','coupe'].includes(vehicle),'formed observer supports Sedan and Coupe only');
  assert(!cockpitCheck||Object.hasOwn(SOURCE_NAMES,vehicle),'selected body has no genuine prepared cockpit');
  assert(process.argv.slice(2).every(a=>a==='--district-check'||a==='--departure-check'||a==='--source-constructor'||a==='--rapier-r2-check'||a==='--startup-stock-check'||a==='--formed-check'||a==='--cockpit-check'||a==='--taxi-mission-check'||a==='--taxi-fare-check'||/^--(?:seed-profile|seed-slot|near-traffic-cache|facade-cache|binary|vehicle|source-variant|data|test-step-budget-ms)=/.test(a)),'unsupported argument; fixed fast correctness only');
  const budgetOptions=process.argv.slice(2).filter(a=>a.startsWith('--test-step-budget-ms='));assert(budgetOptions.length<=1,'one explicit scripted batch budget');
  const stepBudget=budgetOptions.length?Number(budgetOptions[0].split('=')[1]):null;assert(stepBudget===null||Number.isInteger(stepBudget)&&stepBudget>=25&&stepBudget<=250,'scripted batch budget25..250ms');
  assert(option('seed-profile')&&option('near-traffic-cache'),'--seed-profile=DIR and --near-traffic-cache=FILE required');
  const seedProfile=resolve(root,option('seed-profile')),seedSlot=option('seed-slot')??'hand:1';assert(/^hand:\d+$/.test(seedSlot));
  const data=resolve(root,option('data')??'public/data/ujezd_now');
  const indexRaw=read(join(data,'index.json'),4*1024*1024),index=JSON.parse(indexRaw);
  const district=districtCheck?districtPlan(data,index):null;
  assert(!r2Check||startupCheck||index.area==='ujezd','different-map R2 requires --startup-stock-check genuine Source admission proof');
  const seedRaw=read(savePath(seedProfile,seedSlot),1024*1024),seedHash=hash(seedRaw),seed=JSON.parse(seedRaw),derived=deriveSeed(seed,vehicle,index.area,sourceName,constructorChoice);
  if(taxiMissionCheck)assert.equal(seed.jobs.done.taxi??0,0,'first-time briefing requires genuine zero Taxi completions; no source progress patch');
  const validator=await sourceValidator();assert(validator.upgrade(derived));
  const dataInputs=Object.fromEntries(['index.json','lines.json','signals.json'].map(name=>{const bytes=name==='index.json'?indexRaw:read(join(data,name),4*1024*1024);return[name,{bytes:bytes.length,sha256:hash(bytes)}];}));
  const referenceRaw=read(join(root,'public/data/ujezd_now/index.json'),4*1024*1024),reference=JSON.parse(referenceRaw);
  const project=i=>`+proj=tmerc +lat_0=${(i.bbox_wgs84[1]+i.bbox_wgs84[3])/2} +lon_0=${(i.bbox_wgs84[0]+i.bbox_wgs84[2])/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`;
  const projection=project(index);
  const local=d=>proj4('EPSG:4326',projection,[d.lon,d.lat]),initial=local(seed);
  const original=proj4('EPSG:4326',project(reference),[seed.lon,seed.lat]);
  let startupPlan=startupCheck?await startupStockPlan(data,index,initial):null;
  const startupPlans=[];
  async function startupForSaved(d,label){if(!startupCheck)return;assert(startupPlans.length<4);startupPlan=await startupStockPlan(data,index,local(d));checkStartupInputs(startupPlan,data);startupPlans.push({label,plan:startupPlan});}
  assert(Math.hypot(original[0]-2.7,original[1]+184)<.003,'supply known-safe actual geographic Újezd foot seed; selected map does not change it');
  const facadeCache=option('facade-cache')?resolve(root,option('facade-cache')):null;
  const facadeProof=facadeCache&&index.area!=='ujezd'?authenticateInitialFacadeCache({directory:facadeCache,data,indexRaw,point:initial}):null;
  const binary=resolve(root,option('binary')??`rust/target/release/sop-native${process.platform==='win32'?'.exe':''}`),binaryHash=hash(read(binary,512*1024*1024));
  const near=resolve(root,option('near-traffic-cache')),nearRaw=read(near,32*1024*1024),nearHash=hash(nearRaw),expectedEye=vehicle==='sedan'?[.165,1.28,-.4368]:vehicle==='hatch'?[-.04,1.28,-.42]:nearCabinEye(nearRaw,vehicle);
  const coupeCache=formedCheck&&vehicle==='coupe'?join(dirname(near),'formed-coupe-v1.bin'):null;
  const coupeRaw=coupeCache?read(coupeCache,16*1024*1024):null,plateGeometry=coupeRaw?coupePlateGeometry(coupeRaw):null,coupeHash=coupeRaw?hash(coupeRaw):null;
  const out=join(root,'docs/evidence/rust-'+vehicle+'-smoke',`${Date.now()}-${process.pid}`);assert(!existsSync(out));mkdirSync(out,{recursive:true});
  const profile=join(out,'profile');mkdirSync(profile);const derivedRaw=JSON.stringify(derived),derivedHash=hash(derivedRaw);writeFileSync(savePath(profile,'hand:1'),derivedRaw,{flag:'wx'});
  const runs=[],trace=[],captures=[],preparingCaptures=[],preparingActions=[];let active,last,error,passed=false,deadline,aborted=false,registrationExpected,taxiOfferEvidence;
  const signals=['SIGINT','SIGTERM','SIGHUP'],before=new Map(signals.map(s=>[s,process.listeners(s)]));
  const lease=await checkIn('bench',`Exclusive native source ${vehicle} save/empty-cabin lifecycle correctness (no timing)`);
  for(const signal of signals)for(const listener of process.listeners(signal))if(!before.get(signal).includes(listener))process.removeListener(signal,listener);
  const interrupt=()=>{aborted=true;if(active&&!active.exited)active.child.kill();if(!deadline){json(join(out,'result.json'),{passed:false,error:'Interrupted waiting for exclusive device; no child launched'});lease.out();process.exit(130);}};
  for(const signal of signals)process.on(signal,interrupt);
  function bounded(){assert(!aborted,'owned smoke interrupted');assert(Date.now()<deadline,'whole smoke deadline');assert(!active?.overflow,'owned log exceeded4MiB');}
  async function call(command){bounded();assert(active?.confirmed&&!active.exited,'only confirmed owned child may receive commands');const s=await send(command,active.port);if(s.game&&!s.brief_wait)last=s;return s;}
  function valid(s,checkMission=true){bounded();if(constructorChoice&&sourceName===null&&s.player_vehicle?.phase==='Seated'){sourceName=s.game.car.variant?.name;assert(typeof sourceName==='string','Source constructor must choose a real named variant');sourceVariant(vehicle,sourceName);}if(r2Check&&s.physics?.r2){if(nearbyEpoch!==s.physics.epoch){if(nearbyEpoch!==null)nearbyScenes.push(nearby.summary());nearby=ordinaryCollector();nearbyEpoch=s.physics.epoch;}nearby.inspect(s);}assert.equal(s.handling,'physical');assert(s.ground_ready&&!s.blocked&&Number.isFinite(s.ground),'actual support unavailable');assert(!s.camera_blocked&&s.follow_camera?.error===null);assert.equal(s.presentation_error,null);assert(!s.tile_errors?.length);assert(s.detailed_avatar.gpu_ready);acceptedRenderSamples(s);if(s.player_vehicle?.phase==='Seated')validateSeated(s,vehicle,sourceName);if(taxiMissionCheck&&checkMission)taxiMission(s);if(r2Check){ownedR2Identity=ownedRoadIdentity(s,ownedR2Identity);validateOwnedCarR2(s,vehicle,ownedR2Identity.id);}if(startupCheck)validateStartupStock(s,startupPlan);return s;}
  // Hatch contributes at most27 markers:12 captures,4 readiness,4 saves,2 entry results,5 actions. District adds8 checkpoints+10 views;45 stays below the existing external trace writer's64-slot bound.
  function mark(label,s=last,capturedPlayer){assert(trace.length<(districtCheck?27+district.additional_trace_marks:taxiFareCheck?80:56));trace.push({label,run:active.number,physics:r2Check?storeOwnedTracePhysics(out,trace.length,s.physics):undefined,startup_stock:startupCheck?s.startup_stock:undefined,game:s.game,...(capturedPlayer??ownedPlayerReceipt(out,trace.length,s.player_vehicle)),clock:s.progress.clock,graphics:s.graphics,save:s.save,formed:formedCheck?s.near_traffic?.[`formed_${vehicle}`]:undefined,taxi_mission:taxiMissionCheck?s.taxi_mission:undefined,crowd:taxiMissionCheck?s.crowd:undefined,extra_people:taxiMissionCheck?s.extra_people:undefined});}
  const fixed=fixedStepper({call,validate:valid,fast:true,briefWhenWaiting:true}),step=fixed.step;
  async function interactTimed(kind,id){
    const before=last;let s=await call({op:'interact'});const phase=kind==='in'?'Entering':'Exiting';
    assert(s.player_vehicle.phase===phase&&s.game.boarding.play?.kind===kind&&s.game.boarding.play.t===0&&key(s.player_vehicle.id)===id,'ordinary E timed transition/full ID absent');
    if(r2Check&&(!s.physics.ready||!s.physics.r2_ready)){
      const actualId=s.player_vehicle.id,prior=before.physics.r2.owned_four_wheel&&key(before.physics.r2.owned_four_wheel.id)===id?before.physics.r2.owned_four_wheel:before.physics.r2.nearby_four_wheel?.find(n=>key(n.id)===id);
      const hold=interactionRetirementHold(s,{kind,id:actualId,vehicle,epoch:before.physics.epoch,sequence:before.physics.scene.steps,elapsed:before.game.elapsed,body:prior?.body_handle});assert(preparingActions.length<2,'bounded initial E transition readiness');preparingActions.push(hold);
      s=await step({},1);assert(s.player_vehicle.phase===phase&&s.game.boarding.play?.kind===kind&&key(s.player_vehicle.id)===id&&s.physics.epoch===hold.epoch&&s.physics.scene.steps===hold.sequence+1&&Math.abs(s.game.elapsed-hold.elapsed-1/60)<1e-8,'one ordinary readiness step changed timed transition identity/clock');
    }
    return valid(s);
  }
  // Scripted traffic initializes on the first ordinary step, not status polling.
  // Preserve the exact cold save clock here; every stepped state checks full readiness.
  // Optional distant tiles can remain budget-refused on the full Prague map.
  // Required support, ownership and the actual R2 readiness are checked here
  // and by valid(); waiting for every wanted tile would prevent the first tick.
  async function ready(label,{requiredSource=false}={}){const until=Date.now()+90000;while(Date.now()<until){assert(!active.exited,active.log);const s=await call({op:'status'});if(r2Check)assert(!s.physics?.error&&!s.physics?.scene?.fault,'actual physics preparation failed');if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&(!r2Check||s.physics?.ready)&&!s.streaming.pending_jobs&&s.streaming.required_missing===0&&!s.save.busy&&(!taxiMissionCheck||s.taxi_mission?.available===true)&&(!requiredSource||districtSourcesReady(s))){valid(s,false);validateSeated(s,vehicle,sourceName);mark(label,s);return s;}await sleep(30);}throw Error(`owned readiness timeout: ${label}`);}
  async function startChild(slot,label){
    ownedR2Identity=null;
    if(startupCheck){const d=validator.upgrade(JSON.parse(read(savePath(profile,slot),1024*1024)));assert(d&&d.car,'actual Source occupied save required');await startupForSaved(d,label);}
    if(facadeProof)assert.deepEqual(authenticateInitialFacadeCache({directory:facadeCache,data,indexRaw,point:initial}),facadeProof,'authenticated facade inputs/cache changed before launch');
    bounded();assert(!active);assert.equal(hash(read(binary,512*1024*1024)),binaryHash);assert.equal(hash(read(near,32*1024*1024)),nearHash);if(coupeCache)assert.equal(hash(read(coupeCache,16*1024*1024)),coupeHash);
    const server=createServer();await new Promise((r,j)=>{server.once('error',j);server.listen(0,'127.0.0.1',r);});const port=server.address().port;await new Promise((r,j)=>server.close(e=>e?j(e):r()));
    const args=['--stream','--traffic',...(districtCheck?['--crowd','--cycles','--police']:[]),...(r2Check?['--rapier-r1','--rapier-r2']:[]),...(vehicle==='taxi'?['--crowd']:[]),'--near-traffic-cache',near,'--source-atmosphere','--scripted','--mute','--test-render-hz','5',...(stepBudget===null?[]:['--test-step-budget-ms',String(stepBudget)]),'--diagnostics','basic','--data',data,'--assets',join(root,'public'),'--save-dir',profile,'--resume',slot,'--test-port',String(port),'--width','960','--height','640',...(facadeCache?['--facade-cache',facadeCache]:[])];
    const child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_app=error,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
    const a=active={child,args,port,number:runs.length,exited:false,confirmed:false,log:''};runs.push(a);
    a.done=new Promise(r=>{child.on('error',e=>{a.exited=true;r({error:String(e)});});child.on('exit',(code,signal)=>{a.exited=true;r({code,signal});});});
    const append=b=>{if(a.log.length+b.length>4*1024*1024){a.overflow=true;child.kill();}else a.log+=b;};child.stdout.on('data',append);child.stderr.on('data',append);a.timer=setTimeout(()=>{a.timeout=true;child.kill();},districtCheck?district.wall_allowance_ms+300000:300000);
    const until=Date.now()+20000;while(Date.now()<until){assert(!a.exited,a.log);if(a.log.replace(/\x1b\[[0-9;]*m/g,'').split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){a.confirmed=true;break;}await sleep(30);}assert(a.confirmed,'owned dynamic API port not confirmed');return ready(label);
  }
  async function retire(){const a=active;await call({op:'shutdown'});const until=Date.now()+20000;while(!a.exited&&Date.now()<until)await sleep(30);assert(a.exited,'clean owned save/exit timed out');const result=await a.done;assert.equal(result.code,0,a.log);assert(!a.timeout&&!/panicked|uncaptured GPU error/i.test(a.log));clearTimeout(a.timer);active=null;}
  async function shot(label,view,{seated=true,aim,preserveView=false}={}){
    if(!preserveView){await call({op:'view',view});await call({op:'orbit',yaw:aim?.yaw??0,pitch:aim?.pitch??0});}else assert(!aim,'dialog capture must preserve current actual view');let s=await step({},24);
    let expected={epoch:s.physics?.epoch,sequence:s.physics?.scene?.steps,id:structuredClone(s.player_vehicle.id),ownedId:ownedR2Identity?.id,view:s.game.view,vehicle,sourceName,seated};let accepted=false;
    for(let attempt=0;attempt<4;attempt++){
      const status=await call({op:'capture',path:join(out,`${label}.png`)}),m=readCaptureStatus(join(out,`${label}.json`));
      const pending=r2Check?captureMetadataHold(status,m,expected):null;
      if(pending){
        const name=label+(pending.reason==='source_parking_retirement_support'?'-support-preparing-':'-metadata-preparing-')+attempt;for(const extension of['.png','.json']){const target=join(out,name+extension);assert(!existsSync(target));renameSync(join(out,label+extension),target);}
        preparingCaptures.push({label,attempt,picture:name+'.png',status:name+'.json',...pending});
        assert(attempt<3&&preparingCaptures.length<=32,'Source capture readiness did not converge');
        s=await step({handbrake:!!s.game.driving},1);expected={...expected,sequence:s.physics.scene.steps};continue;
      }
      valid(status);assert.deepEqual(m.game,status.game);const owner=p=>{const{presentation,...owned}=p;return owned;};assert.deepEqual(owner(m.player_vehicle),owner(status.player_vehicle));s={...status,...m};accepted=true;break;
    }
    assert(accepted,'actual Source capture never became ready');
    assert.equal(s.capture_samples,acceptedRenderSamples(s));const d=s.capture_draw;assert(d&&s.near_traffic.ready,'actual source body display unavailable');let association=null;

    if(cockpitCheck){
      const active=seated&&view==='eye',c=s.cockpit;
      assert.equal(c?.profile,active?'NativeCockpit':null,'cockpit selection does not match actual seated view');
      assert.equal(c.render.self_hidden,active);
      assert.equal(c.render.original_hatch,false,'Sedan camera selected the parked original Hatch');
      if(active){if(heavyRoad(vehicle))assert.equal(c.render.heavy,s.player_vehicle.id.generation*4294967296+s.player_vehicle.id.slot+3);else assert.equal(key(c.render.city),key(s.player_vehicle.id));assert.equal(s.camera.fov,55);assert.equal(s.camera.near,.055);assert(c.hide_self&&c.hide_own_glazing&&!c.refusal);assert(c.local_eye.every((v,i)=>Math.abs(v-expectedEye[i])<1e-6),'actual Source VR-seat anchor changed');}
      else assert.equal(c.render.city,null,'city cockpit mask survived another view or exit');
    }
    if(formedCheck)validateFormedCapture(s,vehicle,view,acceptedRenderSamples(s));
    if(heavyRoad(vehicle)){heavyCapture(s,vehicle,view,seated);if(seated)validateSeated(s,vehicle,sourceName);}
    else if(seated)association=validateSeatedCapture(s,vehicle,view,sourceName);
    else {assert(!s.game.driving&&!s.player_vehicle.controlled);assert(view==='eye'||(formedCheck&&vehicle==='coupe'),'extra foot views are scoped to formed Coupe review');if(view==='eye'){const h=s.camera.eye[1]-s.game.walker_support.gz;assert(h>=1.45&&h<=1.95,'not actual pedestrian eye height');}}
    const capturedPlayer=ownedPlayerReceipt(out,trace.length,s.player_vehicle,label+'.json');
    assert(read(join(out,`${label}.png`),8*1024*1024).length>1000);captures.push({label,run:active.number,view,packet_association:association,eye_policy:seated&&view==='eye'?'ordinary current driving camera':'actual requested view',...capturedPlayer,formed:formedCheck?s.near_traffic?.[`formed_${vehicle}`]:undefined,camera:s.camera,walker:seated?undefined:s.game.walker,expected_registration:plateGeometry?(seated?s.player_vehicle.presentation.registration:registrationExpected):undefined,taxi_mission:taxiMissionCheck?s.taxi_mission:undefined,extra_people:taxiMissionCheck?s.extra_people:undefined,draw:d});mark(label,s,capturedPlayer);return s;
  }
  function cabin(s,id){return s.player_vehicle?.loose_cabins?.find(c=>key(c.id)===id);}
  async function waitFoot(id,label){let s=last;for(let n=0;n<360&&(s.game.driving||s.player_vehicle.id);n+=6)s=await step({},6);valid(s);assert(!s.game.driving&&!s.game.boarding.play&&!s.player_vehicle.id,'actual timed exit did not return body');assert.equal(s.game.car.class,'hatch');assert.equal(s.player_vehicle.key,s.pause_menu.scene_epoch*2**32+2);assert.equal(s.player_vehicle.restored_station_for_active_body,null,'original Hatch inherited the other body station');const c=cabin(s,id);assert(c?.empty&&c.car?.class===vehicle,'same genuinely empty leased four-wheel body missing');mark(label,s);return s;}
  async function waitSeat(id,label){let s=last;for(let n=0;n<420&&!s.game.driving;n+=6)s=await step({},6);validateSeated(s,vehicle,sourceName);assert.equal(key(s.player_vehicle.id),id,'entry minted/replaced real body identity');assert(!s.game.boarding.play);mark(label,s);return s;}
  async function stopBody(){let s=await step({handbrake:true},24);for(let n=0;n<180&&speed(s)>.04;n+=6)s=await step({handbrake:true},6);assert(speed(s)<.05,'actual Sedan did not stop');return s;}
  async function walkTo(point){
    let s=last;
    for(let n=0;n<600;n+=6){
      const dx=point[0]-s.game.walker.x,dy=point[1]-s.game.walker.y;
      if(Math.hypot(dx,dy)<.18)break;
      await call({op:'orbit',yaw:wrap(Math.atan2(dy,dx)-s.game.walker.h),pitch:0});
      s=await step({throttle:.65},6);
    }
    s=await step({},24);valid(s);
    assert(Math.hypot(point[0]-s.game.walker.x,point[1]-s.game.walker.y)<.3,`ordinary walking could not reach review point ${JSON.stringify(point)} from ${JSON.stringify([s.game.walker.x,s.game.walker.y])}`);
    return s;
  }
  async function reviewCoupePlates(id,returnPoint){
    const car=cabin(last,id)?.car,pose=last.motion.poses.find(p=>key(p.id)===id),parked=last.player_vehicle.parked?.car??last.game.car;
    assert(car?.class==='coupe'&&pose?.transform&&parked?.class==='hatch');
    const f=[Math.cos(car.h),Math.sin(car.h)],left=[Math.sin(car.h),-Math.cos(car.h)];
    const frontPlate=plateMap(pose.transform,plateGeometry.front),rearPlate=plateMap(pose.transform,plateGeometry.rear);
    const front=frontPlate.slice(0,2).map((v,i)=>v+f[i]*2.6),rear=rearPlate.slice(0,2).map((v,i)=>v-f[i]*2.6);
    const margin=Math.max(car.interaction_geometry.width/2+.9,Math.max(...plateGeometry.bounds.map(v=>Math.abs(v[2])))+.65);
    const offset=(p,side)=>p.map((v,i)=>v+left[i]*margin*side);
    const initialSide=(returnPoint[0]-car.x)*left[0]+(returnPoint[1]-car.y)*left[1]>=0?1:-1;
    const first=offset(front,initialSide);
    const alternatives=[initialSide,-initialSide].map(side=>[front,offset(front,side),offset(rear,side),rear]);
    const path=alternatives.find(p=>p.slice(1).every((v,i)=>!segmentHitsCar(p[i],v,parked)&&!segmentHitsCar(p[i],v,car)));
    assert(path,'both ordinary plate-review paths intersect actual parked body footprints');
    await walkTo(first);await walkTo(front);
    async function plateShot(label,plate){
      const s=last,dx=plate[0]-s.game.walker.x,dy=plate[1]-s.game.walker.y;
      await shot(label,'eye',{seated:false,aim:{yaw:wrap(Math.atan2(dy,dx)-s.game.walker.h),pitch:Math.max(-1.1,Math.min(.1,Math.atan2(plate[2]-s.camera.eye[1],Math.hypot(dx,dy))))}});
    }
    await plateShot('registration-front-pedestrian-eye',frontPlate);
    const look=()=>{const w=last.game.walker;return {yaw:wrap(Math.atan2(car.y-w.y,car.x-w.x)-w.h),pitch:0};};
    await shot('registration-front-third','third',{seated:false,aim:look()});
    await shot('registration-normal-top','overhead',{seated:false,aim:look()});
    await call({op:'view',view:'eye'});for(const point of path.slice(1))await walkTo(point);
    await plateShot('registration-rear-pedestrian-eye',rearPlate);
    assert(Math.hypot(cabin(last,id).car.x-car.x,cabin(last,id).car.y-car.y)<.1,'actual reviewed Coupe moved away from its source plate anchors');
    for(const point of path.slice(0,-1).reverse())await walkTo(point);
    await walkTo(first);await walkTo(returnPoint);await call({op:'view',view:'third'});
  }
  async function save({onFoot=false}={}){const available=Date.now()+15000;let s;do{s=await call({op:'status'});if(!s.save.busy)break;await sleep(30);}while(Date.now()<available);assert(!s.save.busy,'prior writer did not drain');const prior=s.save.completed;await call({op:'save'});const until=Date.now()+15000;do{s=await call({op:'status'});if(!s.save.busy&&s.save.completed>prior)break;await sleep(30);}while(Date.now()<until);assert(!s.save.busy&&s.save.completed>prior);assert(/^hand:\d+$/.test(s.save.last_slot)&&s.save.last_slot!=='hand:1');const raw=read(savePath(profile,s.save.last_slot),1024*1024),d=validator.upgrade(JSON.parse(raw));assert(d,'source save.ts rejected actual native capture');if(taxiFareCheck){assertFarePersisted(s,taxiOfferEvidence.expected);assertFareSaved(d,taxiOfferEvidence.expected);}const actor=onFoot?s.game.walker:s.game.car;if(onFoot){assert(!s.game.driving&&['Entering','Exiting'].includes(s.player_vehicle.phase));assert.equal(d.car,null,'timed entry incorrectly saved pending body as occupied');}else{assert(s.game.driving);assert.equal(d.car.type,vehicle);assert.equal(d.car.variant,sourceName);assert.equal(d.car.paint,s.player_vehicle.paint);assert.equal(d.car.damage,s.game.car.damage);assert.equal(d.car.radio,3,'known logical station disappeared without an audio device');assert.equal(d.car.broken,s.vehicle_damage.broken);assert.deepEqual(d.car.blows,s.vehicle_damage.blows,'saved ordinary blows differ from the actual body');assert(!d.car.ram&&!('box'in d.car));if(vehicle!=='sedan')assert(!('ram'in JSON.parse(raw).car),'capture added ram absent from the source non-Sedan');}assert(Math.hypot(...local(d).map((v,i)=>v-[actor.x,actor.y][i]))<.003);assert(Math.abs(wrap((90-d.heading)*Math.PI/180-actor.h))<1e-8);mark(onFoot?'source-boarding-foot-saved':'source-occupied-saved',s);return{slot:s.save.last_slot,raw,data:d,sha256:hash(raw)};}
  async function menuLoad(saved){await startupForSaved(saved.data,'menu-reloaded');let s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused&&s.pause_menu.state.open);for(let i=0;i<5&&s.pause_menu.state.selected!==2;i++)s=await call({op:'pause_menu',action:'down'});assert.equal(s.pause_menu.state.selected,2);await call({op:'pause_menu',action:'activate'});const until=Date.now()+15000;do{s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');assert(s.saved_games.state.entries<=64);for(let i=0;i<s.saved_games.state.entries&&s.saved_games.state.selected_slot!==saved.slot;i++)s=await call({op:'saved_games',action:'down'});assert.equal(s.saved_games.state.selected_slot,saved.slot);const epoch=s.pause_menu.scene_epoch;s=await call({op:'saved_games',action:'activate'});assert(s.saved_games.state.confirming&&!s.restoring);await call({op:'saved_games',action:'activate'});s=await ready('menu-reloaded');assert.equal(s.pause_menu.scene_epoch,epoch+1);assert.equal(s.progress.clock,saved.data.clock);sourceRestoreData(JSON.parse(read(savePath(profile,'auto'),1024*1024)),JSON.parse(saved.raw));assert.equal(hash(read(savePath(profile,saved.slot),1024*1024)),saved.sha256,'load rewrote the manual Source slot');return s;}
  const routeRecords=[];
  function recordRoute(way){
    const raw=JSON.stringify(way),bytes=Buffer.byteLength(raw),index=routeRecords.length;assert(index<256&&bytes<=2*1024*1024);
    const file=index<8?`${districtCheck?'district':'taxi'}-directions-${index}.json`:null;if(file)writeFileSync(join(out,file),raw,{flag:'wx'});
    const receipt={index,file,stored:file!==null,bytes,sha256:hash(raw),revision:way.revision,from:way.from,goal:way.goal,reached:way.reached,gap:way.gap,length:way.length,points:way.points.length,edges:way.edges.length};
    routeRecords.push(receipt);return receipt;
  }
  try{
    await lease.take();deadline=Date.now()+600000+(departureCheck?0:district?.wall_allowance_ms??0);
    let s=await startChild('hand:1','source-quick-cold-seat');assert(!s.game.boarding.play,'cold source resume was wrongly timed');assert.equal(s.progress.clock,derived.clock);assert.equal(s.player_vehicle.restored_radio?.station,3,'actual restored logical radio field absent');assert(Math.hypot(s.game.car.x-initial[0],s.game.car.y-initial[1])<.003);const id=key(s.player_vehicle.id),parked=structuredClone(s.player_vehicle.parked.car);if(plateGeometry){registrationExpected=s.player_vehicle.presentation.registration;assert(Number.isInteger(registrationExpected)&&registrationExpected>=100000&&registrationExpected<=999999,'actual registration identity unavailable');}
    if(constructorChoice){const selected=validator.upgrade(JSON.parse(read(savePath(profile,'auto'),1024*1024)));assert(selected&&selected.car.variant===null,'selected-load auto must retain the original Source constructor request');mark('source-constructor-actual-choice-original-auto',s);}
    if(departureCheck){
     try{districtReceipt=await observeDistrict({call,step,shot,mark,valid,recordRoute,plan:district,departureOnly:true,readySource:()=>ready('original-departure-support-ready',{requiredSource:true})});}catch(error){districtReceipt=error.district??null;throw error;}
     await shot('original-departure-third','third');await shot('original-departure-top','overhead');await retire();passed=true;
    }else{
    await shot('cold-third','third');await shot('cold-eye','eye');if(cockpitCheck)await shot('dashboard-eye','eye',{aim:{yaw:0,pitch:-.45}});await shot('cold-top','overhead');await call({op:'view',view:'third'});
    if(taxiMissionCheck)taxiOfferEvidence=await observeTaxiOffer({call,step,shot,mark,initialClock:derived.clock,recordRoute,fullFare:taxiFareCheck});
    s=await interactTimed('out',id);assert(s.game.driving&&s.game.boarding.play?.kind==='out'&&s.player_vehicle.phase==='Exiting','ordinary E exit was quick/substituted');assert.equal(key(s.player_vehicle.id),id);mark('actual-timed-exit-begun',s);await save();for(let n=0;n<18&&s.game.driving;n++)s=await step({},1);assert(!s.game.driving&&s.game.boarding.play?.phase==='rise'&&s.player_vehicle.phase==='Exiting','source left must precede completed rise');await save({onFoot:true});s=await waitFoot(id,'actual-same-id-vacant');if(!r2Check)assert(Math.hypot(s.game.car.x-parked.x,s.game.car.y-parked.y)<.01,'original Hatch replaced');else assert.equal(s.game.car.class,'hatch','actual original body lost on return');s=await call({op:'view',view:'eye'});s=await step({throttle:-.8},60);const empty=cabin(s,id).car,drawn=s.motion.poses.find(p=>key(p.id)===id);assert(drawn?.transform?.origin,'actual returned body transform missing');const reviewReturn=[s.game.walker.x,s.game.walker.y];if(plateGeometry){await reviewCoupePlates(id,reviewReturn);s=last;}else if(vehicle!=="sedan"&&!heavyRoad(vehicle)&&!taxiMissionCheck)s=await walkTo([s.game.walker.x,empty.y-6]);const dx=empty.x-s.game.walker.x,dy=empty.y-s.game.walker.y;await shot('pedestrian-eye-empty-'+vehicle,'eye',{seated:false,aim:{yaw:wrap(Math.atan2(dy,dx)-s.game.walker.h),pitch:Math.max(-1.1,Math.min(.1,Math.atan2(drawn.transform.origin[2]+.8-s.camera.eye[1],Math.max(.1,Math.hypot(dx,dy)))))}});await call({op:'view',view:'third'});if(vehicle!=="sedan"&&!heavyRoad(vehicle)&&!plateGeometry&&!taxiMissionCheck)s=await walkTo(reviewReturn);
    s=await interactTimed('in',id);assert(!s.game.driving&&s.game.boarding.play?.kind==='in'&&s.player_vehicle.phase==='Entering','ordinary E entry skipped source transition');assert.equal(key(s.player_vehicle.id),id);mark('actual-entering-before-cancel',s);await save({onFoot:true});
    s=await call({op:'interact'});assert(!s.game.driving&&!s.game.boarding.play&&!s.player_vehicle.id,'cancel failed to return whole owner');assert(cabin(s,id)?.empty,'cancel lost real vacant body');mark('actual-entry-cancelled',s);
    await step({throttle:-.2},6);s=await call({op:'interact'});assert(s.player_vehicle.phase==='Entering'&&!s.game.driving);s=await waitSeat(id,'timed-same-id-remounted');if(plateGeometry)assert.equal(s.player_vehicle.presentation.registration,registrationExpected,'ordinary remount lost same-ID plate history');await shot('remounted-third','third');
    // The accepted owned lifecycle keeps its short Physical probe. District
    // departs the actual remount pose; a blind forward probe can box its nose.
    if(!districtCheck){
    const origin=[s.game.car.x,s.game.car.y];for(let n=0;n<240&&Math.hypot(s.game.car.x-origin[0],s.game.car.y-origin[1])<3;n+=4)s=await step({throttle:.25},4);assert(speed(s)>.2&&Math.hypot(s.game.car.x-origin[0],s.game.car.y-origin[1])>=3,'Physical throttle produced no motion');assert(s.game.car.travel.length===4&&s.game.car.travel.every(Number.isFinite),'actual suspension deflections absent/nonfinite');const h=s.game.car.h;s=await step({throttle:.1,steer:.12},12);assert(Math.abs(wrap(s.game.car.h-h))>1e-5,'Physical steering produced no yaw');s=await stopBody();assert(Math.hypot(s.game.car.x-origin[0],s.game.car.y-origin[1])<9);await shot('physical-driven-third','third');
    }
    if(districtCheck){try{districtReceipt=await observeDistrict({call,step,shot,mark,valid,recordRoute,plan:district});}catch(error){districtReceipt=error.district??null;throw error;}}
    s=await call({op:'pause_menu',action:'toggle'});const frozen={car:s.game.car,clock:s.progress.clock,id:s.player_vehicle.id};s=await step({throttle:1},120);assert.deepEqual({car:s.game.car,clock:s.progress.clock,id:s.player_vehicle.id},frozen,'pause changed retained body/clock');await call({op:'pause_menu',action:'close'});mark('pause-retained',s);
    const saved=await save();if(vehicle!=='sedan')assert(!('ram'in JSON.parse(saved.raw).car),'native non-Sedan capture added an optional field absent from source');s=await menuLoad(saved);if(taxiFareCheck)assertFarePersisted(s,taxiOfferEvidence.expected);await shot('menu-reloaded-third','third');s=await call({op:'status'});const gen=s.graphics.generation,kept={car:s.game.car,id:s.player_vehicle.id,parked:s.player_vehicle.parked,clock:s.progress.clock,registration:s.player_vehicle.presentation.registration};await call({op:'gpu_destroy'});s=await ready('gpu-recreated');if(taxiFareCheck)assertFarePersisted(s,taxiOfferEvidence.expected);assert(s.graphics.generation>gen&&s.graphics.last_fault.callback.reason==='Destroyed');assert.deepEqual({car:s.game.car,id:s.player_vehicle.id,parked:s.player_vehicle.parked,clock:s.progress.clock,registration:s.player_vehicle.presentation.registration},kept,'GPU reset changed CPU owner/visual history');await shot('gpu-recreated-third','third');await retire();
    s=await startChild(saved.slot,'fresh-source-quick-seat');if(taxiFareCheck)assertFarePersisted(s,taxiOfferEvidence.expected);assert.equal(s.progress.clock,saved.data.clock);assert(!s.game.boarding.play);assert.equal(s.player_vehicle.paint,saved.data.car.paint);assert(Math.hypot(...local(saved.data).map((v,i)=>v-[s.game.car.x,s.game.car.y][i]))<.003);await shot('fresh-third','third');await shot('fresh-eye','eye');await shot('fresh-top','overhead');await retire();assert.equal(hash(read(savePath(profile,'hand:1'),1024*1024)),derivedHash);assert.equal(hash(read(savePath(profile,saved.slot),1024*1024)),saved.sha256);passed=true;
    }
  }catch(e){error=recordSmokeFailure(out,'original-error',e);if(active?.confirmed&&!active.exited)try{await call({op:'status'});}catch{/* Keep the original refusal and last full owner picture. */}}
  finally{
    try{
      for(const a of runs)clearTimeout(a.timer);if(active&&!active.exited){if(active.confirmed)try{await send({op:'shutdown'},active.port);}catch{}await Promise.race([active.done,sleep(3000)]);if(!active.exited){active.child.kill();await Promise.race([active.done,sleep(3000)]);}}
      if(coupeCache&&hash(read(coupeCache,16*1024*1024))!==coupeHash){error??=Error('formed Coupe cache changed');passed=false;}
      if(hash(read(savePath(seedProfile,seedSlot),1024*1024))!==seedHash){error??=Error('supplied seed profile changed');passed=false;}
      passed=passed&&!error&&!aborted&&runs.every(a=>a.exited);for(const a of runs)writeFileSync(join(out,`native-${a.number}.log`),a.log);json(join(out,'last.json'),{last,trace});
      json(join(out,'result.json'),{passed,vehicle,district:districtReceipt,district_check:districtCheck&&!departureCheck,departure_check:departureCheck,district_helper_sha256:districtCheck?hash(read(new URL('./rust-district-route-check.mjs',import.meta.url),64*1024)):undefined,source_constructor:constructorChoice,source_variant:sourceName,nearby_ordinary:[...nearbyScenes,nearby.summary()],startup_stock_check:startupCheck,startup_plans:startupPlans,rapier_r2_check:r2Check,r2_scope:r2Check?'genuine Source-admitted '+vehicle+' and parked original, one Scene; ordinary E/entry/cancel/remount/short drive/pause/GPU/logical save/menu/fresh; geographic startup qualified only with explicit source proof':undefined,cockpit_check:cockpitCheck,formed_check:formedCheck,formed_profile:formedCheck?'NativeSunHemi':null,correctness_only:true,performance_qualified:false,audio_output_checked:false,visual_review_required:true,taxi_mission_check:taxiOfferCheck,taxi_fare_check:taxiFareCheck,taxi_offer_checkpoint:taxiOfferEvidence,taxi_directions:taxiMissionCheck?routeRecords:undefined,taxi_offer_helper_sha256:taxiMissionCheck?hash(read(new URL('./rust-taxi-offer-check.mjs',import.meta.url),64*1024)):undefined,taxi_route_helper_sha256:taxiMissionCheck?hash(read(new URL('./rust-taxi-route-check.mjs',import.meta.url),64*1024)):undefined,driving_controls_sha256:taxiMissionCheck?hash(read(new URL('./rust-driving-controls.mjs',import.meta.url),64*1024)):undefined,taxi_fare_helper_sha256:taxiFareCheck?hash(read(new URL('./rust-taxi-fare-check.mjs',import.meta.url),64*1024)):undefined,taxi_mission_qualified:false,scope:departureCheck?'original owned Hatch ordinary departure only; no full district, lifecycle, save or recovery acceptance':'source-valid actual owned four-wheel restore, genuine vacancy and ordinary timed E/cancel/same-ID remount, short Physical drive, source save/menu/fresh and GPU; complete coachwork/glazing required only with formed_check; aggregate draws plus actual packet identity, no per-ID GPU visibility claim; no theft/NPC vacancy/forced constructor selection',binary,binary_sha256:binaryHash,near_cache:near,near_sha256:nearHash,formed_cache:coupeCache,formed_cache_sha256:coupeHash,registration_geometry:plateGeometry,registration_review:plateGeometry?'actual source glyph anchors; front/rear eye plus third/normal top PNGs require human readability review':null,facade_cache_proof:facadeProof,facade_auth_helper_sha256:facadeProof?hash(read(new URL('./rust-facade-cache-auth.mjs',import.meta.url),64*1024)):undefined,data,data_area:index.area,data_built:index.built,data_inputs:dataInputs,data_manifest_sha256:hash(JSON.stringify(dataInputs)),projection,initial_local:initial,index_sha256:hash(indexRaw),seed_reference_index_sha256:hash(referenceRaw),harness_sha256:hash(read(new URL(import.meta.url),128*1024)),save_source_sha256:validator.sha256,seed_profile:seedProfile,seed_slot:seedSlot,seed_sha256:seedHash,derived_sha256:derivedHash,patched_fields:['car','heading'],fixed_steps:fixed.stats,preparing_captures:preparingCaptures,preparing_actions:preparingActions,captures,trace,runs:runs.map(a=>({number:a.number,pid:a.child.pid,args:a.args,cleanup_observed:a.exited})),interrupted:aborted,error:error?.stack??null});
    }catch(artifactError){passed=false;error=recordSmokeFailure(out,'artifact-error',artifactError,error);}
    finally{for(const signal of signals)process.removeListener(signal,interrupt);lease.out();}
  }
  if(error)throw error;assert(passed,'owned child cleanup incomplete');console.log(`Passed source native ${vehicle} ${departureCheck?'original departure':'lifecycle'} smoke: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test')){districtSelfTest();selfTestHeavy();await selfTest();console.log('Owned four-wheel source seed/status CPU self-test passed (no game/device).');}else await main();}
