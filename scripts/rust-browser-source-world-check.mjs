// Actual ordinary shared-Core route, not a second movement implementation.
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import {pursuit} from './rust-driving-controls.mjs';
import {rememberDrivePose,recoverDriving} from './rust-driving-recovery.mjs';
import {preflightPeople} from './rust-browser-traffic-check.mjs';
import {resolve} from 'node:path';
// Ordinary Source geographic start on most Legií, westbound into Vítězná.
// The original southern start's accepted 2_1→2_2 prefix remains historical
// evidence; this fixture exercises 3_2→2_2 before the same complete 2_3 route.
// Exact Source transverse-Mercator inverse of local[145,-20], no live pose edit.
export const SOURCE_WORLD_START='14.409025854176603,50.08132017574143';
export function sourceWorldStart(args,area){
 return area==='ujezd'&&args.includes('--source-world')&&args.includes('--traffic')
  &&!args.some(a=>a==='--bus'||a==='--metro'||a==='--owned-van'||a.startsWith('--owned=')||a.startsWith('--start='))?SOURCE_WORLD_START:undefined;
}
// Actual shared Source atlas and accepted area word, no new world lookup.
export function carEnvironment(state){
 if(!state.source_materials?.requested||state.source_materials.actor_contract!=='detailed')return null;
 const e=state.car_environment,r=e?.renderer;assert(r?.strips_loaded&&r.shared_with_displays&&r.staged,'actual shared car strips/frame absent');
 assert.equal(r.texture_bytes,4893340);assert.equal(r.buffer_bytes,16);assert.equal(r.control[0],1);
 assert.equal(r.control[1],String(state.game.view).toLowerCase()==='overhead'?0:1);
 const conditions=state.progress.weather.conditions;
 assert(Math.abs(r.control[2]-conditions.wet)<1e-6&&Math.abs(r.control[3]-conditions.cover)<1e-6,'car environment did not hear actual weather');
 const areas=e.foreground?.areas??e.traffic;assert(areas&&areas.centre&&areas.districts_file!=='loading','actual map area reader not acknowledged');
 const owned=state.streaming.physics?.owned;
 const word=owned?.id?owned.source_area:state.source_materials.detailed.source_area;
 assert(Array.isArray(word)&&word.length===2&&Number.isInteger(word[0])&&word[0]>=0&&word[0]<256&&Number.isInteger(word[1])&&word[1]>=0&&word[1]<7,'accepted body area word absent');
 if(areas.districts_file==='absent'&&!areas.error)assert([4,6].includes(word[1]),'authentic absent districts require river/country, not strip0');
 assert(areas.areas.kinds[word[1]]>0,'accepted pose area missing from the same picture classifier');
 return {word,original:areas.original_hatch,control:r.control,texture_bytes:r.texture_bytes,foreground_cpu:e.foreground?.cpu_bytes??0};
}
// Minimap + Source CPU ledger on every observed frame of the actual route:
// storage within its paid loans, the ledger closed by named owners, the
// accepted map shown, and each resource deferral attributed to a job loan.
export function lifecycle(){
 const life={observed:0,deferred_with_job:0,deferred_without_job:0,max_deferrals:0,max_picture:0,min_headroom:Infinity,max_gpu:0,audio:false};
 life.audit=state=>{
  const l=state.cpu_ledger,m=state.minimap?.picture;life.observed++;
  if(l){assert.equal(l.unattributed_cpu,0,'Source CPU ledger not closed by named owners: '+JSON.stringify({owners:l.owners,temporary:l.temporary_cpu}));assert(l.used<=l.limit);life.min_headroom=Math.min(life.min_headroom,l.headroom);}
  // Foreground audio stays available and billed by its own loans.
  const a=state.audio;
  if(l&&a){assert.equal(l.owners.foreground_audio,a.synth?.cpu_charge??0,'ledger foreground audio loan');assert.equal(l.owners.tyre_query,a.tyre?.cpu_charge??0,'ledger tyre query loan');assert.equal(l.owners.ambience_density,a.ledger?.density??0,'ledger ambience density loan');if(a.ledger)assert.equal(l.owners.foreground_audio+l.owners.tyre_query+l.owners.ambience_density,a.ledger.total,'all audio loans counted once');}
  if(a?.synth){assert(!a.synth_error,'foreground audio failed on the route: '+a.synth_error);life.audio=true;}
  if(l&&state.radio){assert.equal(l.owners.car_radio,state.radio.cpu_charge??0,'ledger car radio actual loan');assert(state.radio.retained_bytes<=(state.radio.cpu_charge??0),'radio retained storage exceeds its paid owner');}
  // GPU: pages + every same-cache loan within the cap; the bus caption arrays
  // owe no Queue copy only while no caption slot was ever filled.
  const s=state.streaming;
  if(s){assert(s.counts.gpu_bytes+s.standing_gpu_bytes<=s.gpu_limit,'Source GPU above its cap: '+refusal(state));life.max_gpu=Math.max(life.max_gpu,s.counts.gpu_bytes+s.standing_gpu_bytes);
   if(s.actor_queue_free_gpu>0)assert.equal(state.source_materials?.bus?.resident_caption_sets??0,0,'bus caption written without its Queue copy');}
  if(!m)return;
  assert(m.picture_charge>=m.picture_cpu_bytes&&m.cpu_charge>=m.header_cpu_bytes,'minimap storage above its paid loans: '+JSON.stringify(m));
  assert(m.picture_cpu_bytes<=m.picture_bound,'minimap picture above its bound');
  if(l){assert.equal(l.owners.minimap_picture,m.picture_charge,'ledger minimap picture loan');assert.equal(l.owners.minimap_header,m.cpu_charge,'ledger minimap header loan');}
  assert(!m.error&&!m.draw_error,'minimap failure: '+(m.error||m.draw_error));
  if(m.state.ready&&state.minimap.enabled&&state.minimap.capable)assert(m.placement,'accepted minimap hidden');
  if(m.state.last==='deferred'){if(state.streaming.source_job_pending)life.deferred_with_job++;else life.deferred_without_job++;}
  life.max_deferrals=Math.max(life.max_deferrals,m.state.deferrals);life.max_picture=Math.max(life.max_picture,m.picture_cpu_bytes);
 };
 return life;
}
const refusal=s=>JSON.stringify({car:[s.game.car.x,s.game.car.y],physics_wait:s.streaming.physics?.wait,cold_wait:s.streaming.physics_cold_wait,gpu_wait:s.streaming.gpu_wait,page_upload:s.streaming.page_upload,cpu_headroom:s.cpu_ledger?.headroom,job:s.cpu_ledger?.job_active,job_preemptions:s.streaming.job_preemptions,upload_preemptions:s.streaming.upload_preemptions,residents:s.cpu_ledger?.residents,owners:s.cpu_ledger?.owners,standing_gpu:s.streaming.standing_gpu_bytes,page_queue_held:s.streaming.page_queue_held_bytes});
// Source tile of a point (the served index.json origin/tile, as Coverage::at);
// Read the wrapper's actual shared data directory when configured; a normal
// checkout keeps its original local public/data default. Missing input refuses.
let index;
export const tileOf=([x,y])=>{index??=JSON.parse(readFileSync(process.env.SOP_TEST_UJEZD_DATA?join(resolve(process.env.SOP_TEST_UJEZD_DATA),'index.json'):new URL('../public/data/ujezd_now/index.json',import.meta.url),'utf8'));return [Math.floor((x+index.origin[0])/index.tile),Math.floor((y+index.origin[1])/index.tile)].join('_');};
const playable=(s,tile)=>s.streaming.resident_tickets.some(r=>r.ticket.tile.join('_')===tile&&['coarse','fine'].includes(r.readiness));
// The same geographic endpoint and mandatory tiles. The control path itself is
// generated by Source DriveGraph lanes/Route junctions, never raw road centres.
export const SOURCE_WORLD_GOAL=[-91.2,312.8];
// A Bus held by a named Source wait (job/cook, GPU page, colliders/ground)
// is waiting, not stuck: allowed for a bounded time, then reported.
// (The body's hold is physics.wait; cold/GPU waits name its cause.)
const waiting=s=>!!(s.streaming.physics?.wait||s.streaming.physics_cold_wait||s.streaming.gpu_wait?.required||s.streaming.traffic?.wait);
async function driveLeg(page,state,life,points,record){
 const geometry=state.game.car,wheelbase=geometry.axles?geometry.axles.front-geometry.axles.rear:6,radius=geometry.physical_spec?.radius??11;
 const start=[state.game.car.x,state.game.car.y],first=state.fixed_steps,until=Date.now()+240000;
 const tiles=[tileOf(start)],waits={calls:0,longest:0},stuck={calls:0},trail=[],recoveries=[];let segment=0,calls=0,run=0,last=start;
 rememberDrivePose(trail,state);
 const audit=s=>{assert.equal(s.streaming.counts.failed,0,'Source page failed during ordinary driving');life.audit(s);const tile=tileOf([s.game.car.x,s.game.car.y]);if(tile!==tiles.at(-1)){assert(playable(s,tile),'Vehicle entered '+tile+' before its page was playable: '+refusal(s));tiles.push(tile);}};
 while(segment<points.length){
  // The declared final arrival is4m, including a Bus that has safely reached
  // the endpoint area without placing its centre on the sharp source node.
  if(segment===points.length-1&&Math.hypot(state.game.car.x-points[segment][0],state.game.car.y-points[segment][1])<4){segment++;continue;}
  const bounded=Date.now()<until&&calls++<1200&&state.fixed_steps-first<24000;
  assert(bounded,'bounded Source ordinary driving route exhausted at segment '+segment+'/'+points.length+': '+refusal(state));
  // The shared Hatch driver's6m horizon turns too late for this genuine Bus
  // radius. Plan ordinary steering over its actual turning scale instead.
  const ctl=pursuit(state,segment,start,points,{wheelbase,radius,lookahead:Math.max(6,radius*1.1),cruise:5,turnSpeed:1.5,arrival:4,earlyCornerBrake:true});
  if(ctl.reached){segment++;continue;}
  // Use this existing ordinary street route, without steering toward people.
  // A real walker well inside Source's ahead-circle is the muted-horn witness.
  const c=state.game.car,centre=[c.x+Math.cos(c.h)*8,c.y+Math.sin(c.h)*8];
  const ahead=state.streaming.traffic?.crowd?.poses.find(p=>['walk','rejoin','hold'].includes(p.state)&&Math.hypot(p.x-centre[0],p.y-centre[1])<6);
  if(ahead&&!life.horn_reaction&&!state.streaming.traffic.held){
   const before=state.horn_gameplay,sound=(await page.evaluate(()=>__rust.audioStatus())).on;
   if(sound)await page.keyboard.press('KeyM');
   await page.keyboard.down('KeyQ');
   try{state=await page.evaluate(input=>__rust.step(1,input),ctl.input);}finally{await page.keyboard.up('KeyQ');if(sound)await page.keyboard.press('KeyM');}
   if(state.horn_gameplay.people>before.people){
    assert(state.horn_gameplay.pulses>before.pulses&&state.horn_gameplay.presses===before.presses+1,'muted horn did not reach actual accepted Source tail');
    life.horn_reaction={person:ahead.id,point:[ahead.x,ahead.y],level:ahead.level,people:state.horn_gameplay.people-before.people,muted:true};
    record('Source-muted-horn-real-pedestrian-reaction',state);
   }
  }
  state=await page.evaluate(input=>__rust.step(10,input),ctl.input);
  assert.equal(state.streaming.counts.failed,0,'Source page failed on the 2_3 route: '+refusal(state));
  life.audit(state);
  const here=[state.game.car.x,state.game.car.y],tile=tileOf(here);
  if(tile!==tiles.at(-1)){assert(playable(state,tile),'Bus entered '+tile+' before its page was playable: '+refusal(state));tiles.push(tile);}
  const moved=Math.hypot(here[0]-last[0],here[1]-last[1]);last=here;rememberDrivePose(trail,state);
  if(moved<.05){if(waiting(state)){waits.calls++;run++;waits.longest=Math.max(waits.longest,run);stuck.calls=0;}else{stuck.calls++;run=0;}}else{run=0;stuck.calls=0;}
  // A real loose car can obstruct a valid road. Try ordinary controls over a
  // recent actual clear pose; never remove traffic or enlarge the route bound.
  if(stuck.calls>=18){
   if(recoveries.length>=3){record('source-driving-recovery-exhausted',state);assert.fail('observer-recovery-blocked: three bounded ordinary retreats exhausted at segment '+segment);}
   try{
    const recovered=await recoverDriving({state,trail,geometry:{wheelbase,radius},playable:p=>playable(state,tileOf(p)),waiting,withinBudget:s=>Date.now()<until&&calls++<1200&&s.fixed_steps-first+10<=24000,
     step:async input=>(state=await page.evaluate(input=>__rust.step(10,input),input)),audit});
    state=recovered.state;recoveries.push(recovered.receipt);record('source-driving-recovery',{...state,observer_recovery:{...recovered.receipt,actual_trail:trail.map(p=>p.slice())}});
    last=[state.game.car.x,state.game.car.y];rememberDrivePose(trail,state);stuck.calls=0;
    if(recovered.receipt.outcome==='source-wait'){waits.calls++;run++;waits.longest=Math.max(waits.longest,run);}else{run=0;}
   }catch(error){record('source-driving-recovery-refused',{...state,observer_recovery:{...error.recovery,classification:error.classification??'game-regression',message:error.message,actual_trail:trail.map(p=>p.slice())}});throw error;}
  }
  // A named wait longer than ~40 s of game time is reported as the refusal.
  assert(run<240,'Bus held by a Source wait for too long: '+refusal(state));
  await page.waitForTimeout(1);
 }
 return {state,tiles,waits,recoveries,fixed_steps:state.fixed_steps-first};
}
export async function observeSourceWorld(page,out,record){
 const first=await page.evaluate(()=>__rust.status());
 const life=lifecycle();life.audit(first);
 assert.equal(first.streaming?.profile,'source_ground_streaming');
 assert(first.game.driving,'Source boundary route starts after genuine E boarding');
 if(first.streaming.area==='praha'){
  // The actual Praha startup/arrival prerequisite. The established Ujezd
  // boundary/Bus route below retains its own qualification and coordinates.
  const before=await page.evaluate(()=>({state:__rust.status(),raw:__rust.exportSource(1700000000008)}));
  assert.equal(JSON.parse(before.raw).area,'praha');
  await page.evaluate(raw=>__rust.importSource(raw),before.raw);
  let state=await page.evaluate(()=>__rust.status());life.audit(state);
  assert.equal(state.streaming.physics.epoch,before.state.streaming.physics.epoch+1);
  assert.equal(state.streaming.physics.scene.steps,0);
  assert(Math.hypot(state.game.car.x-before.state.game.car.x,state.game.car.y-before.state.game.car.y)<.003,'Praha geographic Source save round trip');
  const after=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000008))),saved=JSON.parse(before.raw);
  for(const field of ['at','area','v','clock','money','health','heat','car','jobs','rep','weather','street'])assert.deepEqual(after[field],saved[field],'Praha Source field '+field);
  await page.evaluate(()=>__rust.pause(true));
  for(const view of ['eye','third','overhead']){
   state=record('source-praha-'+view,await page.evaluate(async view=>{__rust.view(view);return __rust.step(1);},view));life.audit(state);
   assert.equal(state.progress.clock,before.state.progress.clock,'paused Praha view advanced Source clock');
   await page.screenshot({path:join(out,'source-praha-'+view+'.png')});
  }
  await page.evaluate(()=>{__rust.view('third');__rust.pause(false);});
  const {audit,...minimap_lifecycle}=life;
  return{source_praha_startup_and_saved_arrival:true,station_trip_qualified:false,ordinary_boundary:null,minimap_lifecycle,retained:state.streaming,cpu_ledger:state.cpu_ledger,device_appearance_review_required:true};
 }

 let state=first,entry=null;
 if(first.streaming.traffic?.startup_stock?.ready){
  const stock=first.streaming.traffic.startup_stock,plan=preflightPeople(resolve(import.meta.dirname,'..'),stock.foot,stock.target,[first.game.car.x,first.game.car.y,first.game.car.h]).drive_route;
  record('source-stock-actual-directed-entry-plan',{...first,source_stock_route:plan});
  entry=await driveLeg(page,state,life,plan.points,record);state=entry.state;
 }else{
 const until=Date.now()+90000;
 let calls=0;
 const start=[first.game.car.x,first.game.car.y],points=[[start[0],-35]];
 while(state.game.car.y<=-45){
  const bounded=Date.now()<until&&calls++<240&&state.fixed_steps-first.fixed_steps<2400;
  if(!bounded)record('source-north-route-bound',state);
  assert(bounded,'bounded ordinary Source north route did not cross the real tile boundary: '+refusal(state));
  const driven=pursuit(state,0,start,points,{cruise:5,turnSpeed:3});
  assert(!driven.reached,'north target completed before the real boundary');
  state=await page.evaluate(input=>__rust.step(30,input),driven.input);
  assert.equal(state.streaming.counts.failed,0,JSON.stringify(state.streaming));
  life.audit(state);
  await page.waitForTimeout(1); // Actual fetch/build completions can publish.
 }

 }
 const ordinaryBoundary=tileOf([first.game.car.x,first.game.car.y])+' -> '+tileOf([state.game.car.x,state.game.car.y]);
 record('source-'+ordinaryBoundary.replace(' -> ','-to-')+'-ordinary-drive',state);
 if(first.streaming.physics?.requested){
  const a=first.streaming.physics,b=state.streaming.physics;
  assert(!b.r2.pending_contacts,'real Source road readback not acknowledged');
  const owned=a.owned?.controlled!=null?a.owned:null;assert.equal(b.owned?.controlled!=null,!!owned);if(owned){assert(b.r2.owned_four_wheel&&b.owned.live);assert.equal(b.r2.owned_four_wheel.class,a.r2.owned_four_wheel.class);assert.deepEqual(b.owned.id,owned.id);assert.equal(b.r2.original_present,b.owned.original_present);}else{assert(b.r2.original_present);}
  assert.equal(b.epoch,a.epoch,'tile streaming replaced the CPU Scene');
  assert.deepEqual(owned?b.r2.owned_four_wheel.body_handle:b.r2.body_handle,owned?a.r2.owned_four_wheel.body_handle:a.r2.body_handle,'tile crossing duplicated/replaced actual body');
  assert.equal(b.scene.steps-a.scene.steps,state.fixed_steps-first.fixed_steps,'multiple/no Scene steps per shared Game step');
  assert(b.scene.chunks>=1&&b.scene.props===0,'bounded Original road profile created foreign props');
 }

 if(state.source_materials.requested){
  assert(state.source_materials.ready,'Source HDR target not current');
  carEnvironment(state);
  assert(state.source_materials.draws.world_draws>0,'actual Source world not drawn through HDR');
  if(state.source_materials.actor_contract==='detailed'){assert(state.source_materials.detailed_gpu_ready&&state.source_materials.detailed.pose_ready,'actual detailed Source actor bank not ready');assert(state.source_materials.detailed.registration>=100000&&state.source_materials.detailed.registration<=999999,'formed Source registration lost');}
  assert(state.streaming.material_gpu_charge>0,'Source material owner missing its prepaid GPU invoice');
  // Decoded pixels live only until the acknowledged preparation (slice 10).
  assert.equal(state.streaming.material_pixels,'released_after_gpu_ack','Source material pixels retained beside the GPU textures');
  assert.equal(state.streaming.material_cpu_bytes,0);assert(state.streaming.material_decodes>=1);
  if(state.cpu_ledger)assert.equal(state.cpu_ledger.owners.materials,0,'ledger still bills released material pixels');
 }
 assert(state.game.distance_driven>first.game.distance_driven+90);
 assert(state.streaming.resident_tickets.some(r=>r.ticket.tile[0]===2&&r.ticket.tile[1]===2&&['coarse','fine'].includes(r.readiness)),'actual destination page never became playable: '+refusal(state));
 // The minimap after the crossing: an accepted picture that includes the
 // crossed tile's streets, built after the 2_2 job returned its loan (Source
 // 2 s cadence; optional prefetch yields one look to a deferred rebuild).
 let settled=state;
 // Not pending = the accepted picture's learnt set is the current resident set (incl. 2_2).
 const done=s=>!s.minimap?.picture||!s.minimap.enabled||!s.minimap.capable||s.minimap.picture.state.ready&&!s.minimap.picture.state.pending&&s.minimap.picture.state.known_tiles>=1;
 for(let i=0;i<40&&!done(settled);i++){settled=await page.evaluate(()=>__rust.step(15,{brake:true}));life.audit(settled);await page.waitForTimeout(1);}
 record('source-2_2-minimap-settled',settled);
 assert(done(settled),'minimap never accepted a picture with the crossed tile: '+JSON.stringify(settled.minimap?.picture?.state)+' '+refusal(settled));
 state=settled;
 // Continue the SAME body on real streets into 2_3 (via 1_2/1_3): every
 // entered tile playable first, waits named, the minimap settling again.
 const c=state.game.car,at=[c.x,c.y],continuation=preflightPeople(resolve(import.meta.dirname,'..'),at,at,[...at,c.h],'ujezd',{point:SOURCE_WORLD_GOAL,heading:0,main:['bus','minibus','coach'].includes(c.class)}).drive_route;
 assert(continuation&&continuation.points.length<=4000,'bounded actual Source continuation route');
 const plannedTiles=[...new Set(continuation.points.map(tileOf))];assert(['1_2','1_3','2_3'].every(t=>plannedTiles.includes(t)),'actual directed Source route does not cross the required pages');
 const half=c.interaction_geometry.width/2;assert(Number.isFinite(half)&&half>0);
 const clearance=continuation.edges.map(e=>({id:e.id,right:e.driving_width/2-e.lane_offset-half,left:e.driving_width/2+e.lane_offset-half}));
 assert(clearance.every(e=>e.left>0&&e.right>0),'actual car does not fit the Source lane widths');
 record('source-stock-actual-directed-continuation-plan',{...state,source_stock_route:{...continuation,planned_tiles:plannedTiles,body:{class:c.class,length:c.interaction_geometry.length,width:c.interaction_geometry.width,axles:c.axles},lane_clearance:clearance}});
 const leg=await driveLeg(page,state,life,continuation.points,record);state=leg.state;
 record('source-2_2-to-2_3-bus-route',state);
 if(first.streaming.traffic)assert(life.horn_reaction,'ordinary Source route did not demonstrate a genuine reachable pedestrian horn reaction');
 assert.equal(tileOf([state.game.car.x,state.game.car.y]),'2_3','route did not end in 2_3');
 assert(['1_2','1_3','2_3'].every(t=>leg.tiles.includes(t)),'route skipped a streamed boundary: '+leg.tiles.join(' -> '));
 if(first.streaming.physics?.requested){const a=first.streaming.physics,b=state.streaming.physics,owned=a.owned?.controlled!=null?a.owned:null;assert.equal(b.epoch,a.epoch,'2_3 route replaced the CPU Scene');assert.deepEqual(owned?b.r2.owned_four_wheel.body_handle:b.r2.body_handle,owned?a.r2.owned_four_wheel.body_handle:a.r2.body_handle,'2_3 route replaced the actual body');}
 for(let i=0;i<40&&!done(state);i++){state=await page.evaluate(()=>__rust.step(15,{brake:true}));life.audit(state);await page.waitForTimeout(1);}
 record('source-2_3-minimap-settled',state);
 assert(done(state),'minimap never accepted a picture in 2_3: '+JSON.stringify(state.minimap?.picture?.state)+' '+refusal(state));
 await page.evaluate(()=>__rust.view('third'));await page.evaluate(()=>__rust.step(1));
 await page.screenshot({path:join(out,'source-2_3-hellichova-third.png')});
 // Full Source adapters keep authoritative pose/clock fields through an actual
 // asynchronous indexed-support preparation. No new save schema is introduced.
 // The picture above steps once. Compare to the actual synchronous export
 // boundary, not the earlier route status of a still-moving Bus.
 const captured=await page.evaluate(()=>({state:__rust.status(),raw:__rust.exportSource(1700000000008)}));
 const raw=captured.raw,savedState=captured.state;
 await page.evaluate(async raw=>{await __rust.importSource(raw);},raw);
 const restored=await page.evaluate(()=>__rust.status());
 assert(restored.game.driving);
 if(savedState.streaming.physics?.requested){assert.equal(restored.streaming.physics.epoch,savedState.streaming.physics.epoch+1,'Source reload did not publish new candidate Scene');assert.equal(restored.streaming.physics.scene.steps,0,'reload advanced candidate before ordinary input');assert(restored.streaming.physics.owned?.controlled!=null?restored.streaming.physics.r2.owned_four_wheel:restored.streaming.physics.r2.original_present);}
 assert(Math.hypot(restored.game.car.x-savedState.game.car.x,restored.game.car.y-savedState.game.car.y)<.003,'Source geographic save roundtrip exceeded the existing 3mm placement allowance');
 const after=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000008))),before=JSON.parse(raw);
 for(const field of ['at','area','v','clock','money','health','heat','car','jobs','rep','weather','street'])assert.deepEqual(after[field],before[field],'Source streamed save changed '+field);
 await page.evaluate(()=>__rust.view('third'));await page.evaluate(()=>__rust.step(1));
 await page.screenshot({path:join(out,'source-north-boundary-third.png')});
 if(state.source_materials.actor_contract==='detailed'){
  const before=await page.evaluate(()=>__rust.status()),wasPaused=before.game.paused;
  await page.evaluate(()=>__rust.pause(true));
  for(const view of ['eye','third','overhead']){
   const picture=record('source-car-environment-'+view,await page.evaluate(v=>{__rust.view(v);return __rust.step(1);},view));carEnvironment(picture);
   assert.equal(picture.progress.clock,before.progress.clock,'car environment view advanced clock');
   assert.equal(picture.game.car.x,before.game.car.x);assert.equal(picture.game.car.y,before.game.car.y);
   await page.screenshot({path:join(out,'source-car-environment-'+view+'.png')});
  }
  await page.evaluate(p=>{__rust.view('third');__rust.pause(p);},wasPaused);
 }

 const {audit,...minimap_lifecycle}=life;
 return {source_ground_route:true,ordinary_boundary:ordinaryBoundary,source_stock_entry:entry&&{tiles:entry.tiles,waits:entry.waits,fixed_steps:entry.fixed_steps},bus_route_2_3:{tiles:leg.tiles,waits:leg.waits,fixed_steps:leg.fixed_steps,job_preemptions:state.streaming.job_preemptions,upload_preemptions:state.streaming.upload_preemptions,page_queue_window:state.streaming.page_queue_window},fixed_steps:state.fixed_steps-first.fixed_steps,retained:state.streaming,cpu_ledger:state.cpu_ledger,minimap_lifecycle,minimap:state.minimap?.picture?.state,full_native_parity:false,device_appearance_review_required:true};
}

// Existing boundary route extension: ordinary Game > Weather chips only.
async function chooseWeather(page,choice){
 await page.evaluate(()=>{__rust.pause(true);__rust.settings.open();});
 let st=await page.evaluate(()=>__rust.settings.page('game'));
 for(let n=0;n<7&&st.weather.choice!==choice;n++)st=await page.evaluate(()=>__rust.settings.key('right'));
 assert.equal(st.weather.choice,choice);assert(st.weather.fixed&&!st.weather.live);
 assert.equal(st.items.message,'SAVED WITH THE GAME');
 await page.evaluate(()=>{__rust.settings.page('main');__rust.settings.back();__rust.pause(false);});
 return st;
}
async function weatherReady(page,kind,record){
 await page.evaluate(()=>{__rust.view('third');__rust.resume();});
 try{await page.waitForFunction(kind=>{const s=__rust.status(),w=s.weather.precipitation,m=s.mist,v=s.mist_volume;const effect=!m?.weather_detail||s.progress.weather.conditions.mist<=.01||(s.mist_mode==='volume'?v?.current_owner&&v.source_current&&!v.pending&&v.banks>0&&v.gpu.token===v.gpu.flushed&&s.source_materials.draws.local_mist_banks===v.banks:m.current_owner&&!m.pending&&m.sheets>0);return w?.gpu_ready&&w.source_coverage_ready&&!w.pending&&w.cover[3]===1&&s.weather.kind===kind&&(kind==='rain'?w.rain_instances:w.snow_instances)>0&&effect;},kind,{timeout:90000});}
 catch(error){record('source-'+kind+'-readiness-timeout',await page.evaluate(()=>__rust.status()));throw error;}
 const state=await page.evaluate(()=>{__rust.pause(true);return __rust.step(1);});
 assert(!state.streaming.precipitation_roofs.error,JSON.stringify(state.streaming.precipitation_roofs));
 assert(state.streaming.counts.cpu_bytes<=state.streaming.cpu_limit);
 assert(state.streaming.counts.gpu_bytes+state.streaming.counts.external_gpu_bytes<=state.streaming.gpu_limit);
 assert.equal(state.cpu_ledger.unattributed_cpu,0,'all donor/kernel/preparation loans must have named current owners');
 return state;
}
export async function preparePrecipitation(page,record){
 await chooseWeather(page,'rain');
 for(let n=0;n<3;n++)await page.evaluate(()=>__rust.step(600));
 const rain=await weatherReady(page,'rain',record);record('source-rain-cover-and-particles',rain);
 if(rain.umbrellas?.requested){
  await page.evaluate(()=>__rust.resume());
  try{await page.waitForFunction(()=>{const s=__rust.status(),u=s.umbrellas;return u?.picture?.current_owner&&u.renderer?.count>0&&u.renderer.token===u.renderer.flushed&&s.source_materials.draws.umbrella_instances>0;},null,{timeout:30000});}
  catch(error){record('source-rain-umbrella-readiness-timeout',await page.evaluate(()=>__rust.status()));throw error;}
  record('source-rain-umbrellas-ready',await page.evaluate(()=>{__rust.pause(true);return __rust.step(1);}));
 }

 const held=rain.weather.precipitation;
 const after=await page.evaluate(()=>__rust.step(30));
 assert.equal(after.weather.precipitation.time,held.time,'paused visual phase advanced');
 assert.equal(after.weather.precipitation.cover_generation,held.cover_generation);
 await page.evaluate(()=>__rust.pause(false));
 return {kind:'rain',cover:held,roof_donors:rain.streaming.precipitation_roofs,cpu:rain.cpu_ledger};
}
// Existing wet-driving/Rain/recovery family; no position, actor or Weather injection.
// Existing weather family: authentic default sheets, independent of rain roof cover.
export function mist(state,retained=false){
 if(state.mist_mode==='volume'){
  const v=state.mist_volume,m=state.mist;assert(v?.implemented&&v.gpu.sampled_depth_available,'actual volume/depth kit unavailable');
  assert.equal(v.gpu.samples,1);assert.equal(v.gpu.gpu_allowance_bytes,735032);assert.equal(state.cpu_ledger.owners.mist_volume_picture,v.cpu_bytes);assert(state.cpu_ledger.owners.mist_volume_renderer>210912);
  if(m.weather_detail&&state.progress.weather.conditions.mist>.01){
   assert(v.current_owner&&(!v.pending||retained)&&v.banks>0&&v.banks<=169,'actual complete Source banks not accepted');if(!retained)assert(v.source_current);
   assert.equal(v.banks,(2*v.key[2]+1)**2);assert.equal(v.gpu.banks,v.banks);assert.equal(v.gpu.token,v.gpu.flushed);assert.equal(state.source_materials.draws.local_mist_banks,v.banks);assert(state.source_materials.draws.local_mist_draws>0);assert.equal(m.sheets,0,'volume must replace default sheets');
  }else assert.equal(state.source_materials.draws.local_mist_banks,0,'WEATHER_DETAIL off retains haze without volume draws');
  return {mode:'volume',key:v.key,banks:v.banks,hash:v.rows_hash,epoch:v.epoch,phase:state.weather.precipitation.time,cpu:v.cpu_bytes};
 }
 const m=state.mist;if(!m)return null;
 assert(m.implemented&&!m.volume_implemented&&m.mode==='sheets');
 assert.equal(state.cpu_ledger.owners.mist,m.cpu_bytes);assert.equal(m.gpu_added_bytes,0);assert.equal(m.queue_added_bytes,0);assert.equal(m.existing_uniform_bytes,48);assert.equal(m.existing_frame_queue_bytes,240);
 const amount=state.progress.weather.conditions.mist;
 if(m.weather_detail&&amount>.01){
  assert(m.current_owner&&(!m.pending||retained)&&m.recipe,'genuine Source mist view/floor not accepted');
  assert(m.recipe.point.every(Number.isFinite)&&m.recipe.radius>0);assert.equal(m.recipe.time,state.weather.precipitation.time);
  assert.equal(m.sheets,Math.max(3,Math.min(7,Math.round(7*Math.min(1,amount/.4)))));assert(state.source_materials.draws.mist_draws>0);
 }else assert.equal(m.sheets,0,'Source WEATHER_DETAIL off must retain haze without bank draws');
 return {recipe:m.recipe,detail:m.weather_detail,sheets:m.sheets,cpu:m.cpu_bytes};
}
async function observeDefaultMist(page,out,record){
 await chooseWeather(page,'mist');for(let n=0;n<3;n++)await page.evaluate(()=>__rust.step(600));
 await page.evaluate(()=>{__rust.view('third');__rust.resume();});
 try{await page.waitForFunction(()=>{const s=__rust.status(),m=s.mist;const v=s.mist_volume;return s.weather.kind==='mist'&&s.progress.weather.conditions.mist>.4&&m&&(!m.weather_detail||(s.mist_mode==='volume'?v?.current_owner&&v.source_current&&!v.pending&&v.banks>0&&v.gpu.token===v.gpu.flushed&&s.source_materials.draws.local_mist_banks===v.banks:!m.pending&&m.current_owner&&m.sheets===7));},null,{timeout:90000});}
 catch(error){record('source-mist-readiness-timeout',await page.evaluate(()=>__rust.status()));throw error;}
 const baseline=record('source-default-mist',await page.evaluate(()=>{__rust.pause(true);return __rust.step(1);}));const held=mist(baseline);
 const raw=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000013)));assert.equal(raw.weather.kind,'mist');assert.equal(raw.weather.fixed,true);
 for(const view of ['third','eye','overhead']){
  const s=await page.evaluate(view=>{__rust.view(view);return __rust.step(1);},view);const m=mist(s);assert.equal(s.weather.precipitation.time,baseline.weather.precipitation.time);assert.equal(m.recipe?.time,held.recipe?.time);if(m.mode==='volume')assert.equal(m.phase,held.phase);
  await page.screenshot({path:join(out,'source-mist-'+view+'.png')});
 }
 await page.evaluate(()=>{__rust.view('third');__rust.pause(false);return __rust.step(1);});return held;
}
export function spray(state,positive=false){
 const u=state.spray;if(!u?.requested)return null;
 const p=u.picture,r=u.renderer;assert(p&&r&&r.current_owner,'actual spray ring/device owner absent');
 assert.equal(r.token,r.flushed,'spray Queue must flush at the common render boundary');
 assert.equal(r.epoch,p.epoch);assert.equal(p.capacity,2048);assert.equal(r.gpu_retained,229568);assert.equal(r.gpu_allowance,344352);
 assert.equal(p.time,state.weather.precipitation.time,'spray must use the existing accepted cosmetic clock');
 assert.equal(state.cpu_ledger.owners.spray,p.cpu_bytes);assert(state.cpu_ledger.owners.spray_renderer>114688);
 if(state.backend==='webgl2')assert(r.vertex_instances,'actual GL2 must use the exact vertex transport');
 if(positive){assert(p.emitted>0&&p.live>0&&r.count===4096,'genuine wet-moving tyre particles absent');assert(state.source_materials.draws.spray_draws>0&&state.source_materials.draws.spray_drops===4096,'actual retained ring was not drawn');}
 return {hash:p.hash,epoch:p.epoch,time:p.time,sequence:p.sequence,emitted:p.emitted,live:p.live,cpu:p.cpu_bytes,transport:r.vertex_instances?'vertex28':'storage28'};
}
export async function observeWetSpray(page,out,record){
 let state=await page.evaluate(()=>__rust.status());if(!state.spray?.requested||!state.game.driving)return null;
 const before=state.spray.picture.emitted;await page.evaluate(()=>{__rust.view('third');__rust.pause(false);});
 // The already occupied car on the existing route; a bounded straight ordinary
 // throttle witness, never a new lifecycle, fabricated velocity or actor.
 for(let n=0;n<20;n++){
  state=await page.evaluate(()=>__rust.step(12,{throttle:.4}));
  if(Math.hypot(state.game.car.vx,state.game.car.vy)>=4&&state.spray.picture.emitted>before&&state.spray.picture.live>0)break;
 }
 assert(Math.hypot(state.game.car.vx,state.game.car.vy)>=4&&state.spray.picture.emitted>before,'ordinary current car did not produce Source wet-speed spray');
 state=record('source-wet-driving-spray',await page.evaluate(()=>{__rust.pause(true);return __rust.step(1);}));const held=spray(state,true);
 for(const view of ['third','eye','overhead']){
  const projected=await page.evaluate(view=>{__rust.view(view);return __rust.step(1);},view);
  const current=spray(projected,true);assert.equal(current.hash,held.hash);assert.equal(current.time,held.time);assert.equal(current.sequence,held.sequence);
  await page.screenshot({path:join(out,'source-tyre-spray-'+view+'.png')});
 }
 await page.evaluate(()=>{__rust.view('third');__rust.pause(false);});return held;
}
export function umbrellas(state,positive=false){
 const u=state.umbrellas;if(!u?.requested)return null;
 const r=u.renderer,p=u.picture;assert(r?.ready&&p?.current_owner&&r.current_owner,'actual Source umbrella owner not published');
 assert.equal(r.token,r.flushed,'actual umbrella Queue not acknowledged by draw boundary');assert.equal(r.count,p.count);assert.equal(r.capacity,p.capacity);
 assert.equal(r.gpu_retained,r.capacity*160+1728);assert(p.cpu_bytes>0&&state.cpu_ledger.owners.umbrellas===p.cpu_bytes);
 if(positive)assert(r.count>0&&state.source_materials.draws.umbrella_instances>0,'genuine current Crowd rain umbrellas absent');
 return {hash:p.rows_hash,count:p.count,capacity:p.capacity,epoch:p.epoch,cpu:p.cpu_bytes,rendered:state.source_materials.draws.umbrella_instances,held_casters:p.held_casters};
}
export async function observePrecipitation(page,out,record){
 assert(!(await page.evaluate(()=>__rust.status())).game.driving,'weather views use the ordinary exited pedestrian');
 const rain=await weatherReady(page,'rain',record);record('source-boundary-rain-ready',rain);
 if(rain.umbrellas?.requested)umbrellas(rain,true);

 for(const view of ['third','eye','overhead']){
  await page.evaluate(async view=>{__rust.view(view);await __rust.step(1);},view);
  const s=await page.evaluate(()=>__rust.status());assert(s.source_materials.draws.rain_instances>0);umbrellas(s,true);
  await page.screenshot({path:join(out,'source-rain-'+view+'.png')});
 }
 await chooseWeather(page,'snow');
 for(let n=0;n<3;n++)await page.evaluate(()=>__rust.step(600));
 const snow=await weatherReady(page,'snow',record);record('source-snow-cover-and-particles',snow);
 if(snow.umbrellas?.requested){umbrellas(snow);if(snow.progress.weather.conditions.rain<=0.2)assert.equal(snow.umbrellas.renderer.count,0,"Source does not raise umbrellas from snow alone");}
 const exported=JSON.parse(await page.evaluate(()=>__rust.exportSource(1700000000012)));
 assert.equal(exported.weather.kind,'snow');assert.equal(exported.weather.fixed,true);
 for(const view of ['third','eye','overhead']){
  await page.evaluate(async view=>{__rust.view(view);await __rust.step(1);},view);
  const s=await page.evaluate(()=>__rust.status());assert(s.source_materials.draws.snow_instances>0);
  await page.screenshot({path:join(out,'source-snow-'+view+'.png')});
 }

 const default_mist=await observeDefaultMist(page,out,record);
 // Weather screenshots intentionally hold play; release that ordinary pause before the next gameplay phase.
 await page.evaluate(()=>{__rust.view('third');__rust.pause(false);return __rust.step(1);});
 return {rain:rain.weather.precipitation,snow:snow.weather.precipitation,roof_donors:snow.streaming.precipitation_roofs,cpu:snow.cpu_ledger,views:['third','eye','overhead'],default_mist,remaining_volume_mist:snow.mist_mode!=='volume',umbrella_source_family_requested:!!rain.umbrellas?.requested,remaining_volume_mist_and_guide_override:true,appearance_review_required:true};
}
