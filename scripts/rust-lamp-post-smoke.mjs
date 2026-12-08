// Root owns the serialized Native/GPU run. Self-test reads actual Source only.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,statSync,existsSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {createServer} from 'node:net';
import {spawn} from 'node:child_process';
import {gunzipSync} from 'node:zlib';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper} from './rust-fixed-steps.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
import {nearestFrontDoor,projection} from './rust-courier-smoke.mjs';
import proj4 from 'proj4';
import {posedReceiverInputs,checkPosedReceiver,checkFacadeRecovery,facadeTransitionHold} from './rust-posed-receiver-check.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {seedNoonSave} from './rust-smoke-noon.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {acceptedRenderSamples,checkLightFx,manualQualitySourceRows,sourceGpuProfile} from './rust-first-person-check.mjs';
import {graphicsInput,writeGraphicsInput,verifyGraphicsInput} from './rust-rapier-praha-smoke.mjs';
import {lampFrameOwner,lampFrameReadyWhenCurrent} from './rust-street-lamp-smoke.mjs';
import {checkControlsHelp} from './rust-controls-help-check.mjs';
import {checkRemainingWeather,selectWeather,weatherCapture,waitWeather} from './rust-weather-check.mjs';
import {bannerAt} from '../src/lampBanners.ts';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const read=(p,max=8*1024*1024)=>{assert(statSync(p).size<=max);return readFileSync(p);};
const json=(p,v)=>{const s=JSON.stringify(v,null,2);assert(Buffer.byteLength(s)<=16*1024*1024);writeFileSync(p,s);};
const QUALITY=manualQualitySourceRows(read(join(root,'src/graphics.ts'),128*1024).toString('utf8'));
export function validateLampState(s){
 assert.equal(s.handling,'physical');assert(!s.error&&!s.failure&&!s.physics.error&&!s.physics.scene?.fault);
 const ready={ground_ready:s.ground_ready,blocked:s.blocked,camera_blocked:s.camera_blocked,presentation_error:s.presentation_error,tile_errors:s.tile_errors};
 assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_error===null&&!s.tile_errors?.length,'actual lamp walking support/camera: '+JSON.stringify(ready));
 assert(!s.street_lamps?.source_error&&!s.street_lamps?.view_error,JSON.stringify(s.street_lamps));return s;
}
// Current-view pages or Source builtUp metadata may refine after readiness. This is
// read-only admission before walking, not a counted/omitted simulation step.
export async function readyLampWalkingReply(s,waitFor){
 if(s.ground_ready)return s;
 const owner=x=>({epoch:x.physics.epoch,map:x.physics.map_scope,elapsed:x.game.elapsed,clock:x.progress.clock,money:x.progress.money,driving:x.game.driving,boarding:x.game.boarding,walker:[x.game.walker.x,x.game.walker.y,x.game.walker.h,x.game.walker.z,x.game.walker.vx,x.game.walker.vy]});
 const held=owner(s);
 const ready=next=>{
  assert.deepEqual(owner(next),held,'read-only lamp walking admission changed actual actor/Clock/Scene');
  assert.equal(next.handling,'physical');assert(!next.error&&!next.failure&&!next.physics.error&&!next.physics.scene?.fault);
  assert(Number.isFinite(next.ground)&&!next.blocked&&!next.camera_blocked&&next.presentation_error===null&&!next.tile_errors?.length);
  assert(!next.street_lamps?.source_error&&!next.street_lamps?.view_error);
  assert(next.physics.ready&&next.physics.r2_ready&&!next.physics.held_source_prefix,'lamp walking admission lost actual R2 owner');
  if(next.ground_ready){assert.equal(next.streaming.required_missing,0,'lamp walking required pages still missing');return true;}
  if(next.streaming.required_missing>0){
   assert(next.physics.io?.cpu_admission?.coarse_pending?.some(p=>p.required&&p.gpu_requested&&p.gpu_reserved_bytes>0&&p.upload_part!==null),'lamp walking hold lacks actual paid required-page upload');
  }else{
   // The existing Native capture path names this same completed-frame gate:
   // a graph publication invalidates builtUp until its next same-map refresh.
   const c=next.country_density,r=next.physics.io?.cpu_admission?.required_render_gpu;
   assert(c?.profile==='source_owned_building_area'&&c.ready===false&&c.pending===0&&c.wait===null,'lamp walking hold is not Source building-area metadata revision');
   assert(Number.isSafeInteger(next.navigation?.revision)&&next.navigation.revision>=0&&!next.navigation.errors?.length&&next.streaming.failed===0&&!next.physics.io?.upgrade?.error,'lamp walking metadata publication failed');
   assert(r?.ready&&r.current_packets_ready&&!r.unknown_packets&&!r.scene_cpu_pending,'lamp walking metadata hold lacks current required support/render owners');
  }
  return false;
 };
 ready(s);return waitFor(ready,'current Source walking view/metadata publication');
}
export async function waitForLampState(call,validate,test,label,observed=()=>{},end=Date.now()+90000){
 while(Date.now()<end){
  const s=await call({op:'status'});observed(s);
  if(s.game&&test(s)){
   // A current effect/camera alone is not complete Source readiness. Reuse
   // the same named admission join as walking, within this original deadline.
   const current=await readyLampWalkingReply(s,(ready,why)=>waitForLampState(call,validate,next=>test(next)&&ready(next),why,observed,end));
   return validate(current);
  }
  await sleep(30);
 }
 throw Error('bounded real standing readiness: '+label);
}
export function lampGraphicsInput(args){const choice=graphicsInput(args);assert(choice===null||choice==='high','lamp carrier fixed input is canonical High');return choice;}
export function lampStepBudget(args){const values=args.filter(a=>a.startsWith('--test-step-budget-ms='));assert(values.length<=1,'one explicit scripted batch budget');const value=values.length?Number(values[0].split('=')[1]):null;assert(value===null||Number.isInteger(value)&&value>=25&&value<=250,'scripted batch budget25..250ms');return value===null?[]:['--test-step-budget-ms',String(value)];}
// The synchronous Capture reply owns Progress; the drawn sidecar owns actual
// Game/weather/Scene/draw data. Never fill this join from a later Status.
export function lampWeatherCaptureReply(reply,draw){
 assert(reply?.progress&&Number.isFinite(reply.progress.clock)&&Number.isFinite(reply.progress.season),'actual Capture progress required');
 assert(!reply.error&&!reply.failure&&!reply.physics?.error&&!draw.physics?.error&&!draw.physics?.scene?.fault&&!reply.physics?.scene?.fault,'faulted Capture owner');
 assert.deepEqual(draw.game,reply.game,'Capture reply and drawn Game differ');
 assert.deepEqual(draw.weather_fx.conditions,reply.weather_fx.conditions,'Capture reply and drawn weather differ');
 assert.equal(draw.weather_fx.time,reply.weather_fx.time,'Capture reply and drawn weather time differ');
 assert.deepEqual(reply.progress.weather.conditions,draw.weather_fx.conditions,'Capture progress weather differs from drawn event');
 assert.equal(reply.progress.weather.kind,draw.weather_fx.kind,'Capture progress weather kind differs');assert.equal(reply.progress.weather.fixed,draw.weather_fx.fixed,'Capture progress weather policy differs');
 assert(!reply.physics.r2?.pending_contacts&&!draw.physics.r2?.pending_contacts,'Capture contacts are pending');
 assert.equal(draw.physics.epoch,reply.physics.epoch,'Capture reply and drawn epoch differ');
 assert.equal(draw.physics.scene.epoch,draw.physics.epoch,'drawn Scene has foreign epoch');
 assert.equal(reply.physics.scene.epoch,draw.physics.scene.epoch,'Capture reply and drawn Scene differ');
 assert.equal(draw.physics.scene.steps,reply.physics.scene.steps,'Capture reply and drawn Scene steps differ');
 assert(!reply.weather_fx.pending&&!draw.weather_fx.pending,'Capture weather preparation pending');
 if(draw.progress)assert.deepEqual(draw.progress,reply.progress,'drawn Progress differs from Capture reply');
 return{...draw,progress:draw.progress??reply.progress};
}
export function lampFacadeCaptureReply(reply,draw){
 const joined=lampWeatherCaptureReply(reply,draw),g=reply.graphics;
 assert(g&&Number.isSafeInteger(g.generation)&&g.ready&&!g.initializing&&!g.last_fault&&!g.observed_lost,'actual Capture device owner required');
 assert.deepEqual(facadeTransitionHold(joined),facadeTransitionHold(reply),'Capture drawn gameplay/actors/Scene/RNG differ from synchronous reply');
 for(const field of ['close_facades','window_material'])assert.deepEqual(draw[field],reply[field],'Capture current '+field+' owner differs');
 for(const field of ['source_inputs','current_shadow_quality','stored'])assert.deepEqual(draw.settings.graphics[field],reply.settings.graphics[field],'Capture accepted '+field+' differs');
 assert.deepEqual(draw.settings.graphics.resolution.current_credit,reply.settings.graphics.resolution.current_credit,'Capture target credit differs');
 assert.deepEqual(draw.foot_shade.cpu.tiles,reply.foot_shade.cpu.tiles,'Capture shade tile owners differ');
 return{...joined,graphics:g};
}
export function lampWeatherRunningReady(s){return lampFrameReadyWhenCurrent(s);}
export async function beginLampWeatherFrame({call,step,waitFor}){
 const s=await call({op:'status'});assert(!s.game.paused&&!s.game.driving&&!s.game.boarding.play,'first weather frame requires ordinary running Foot');
 await step({},1);return waitFor(lampWeatherRunningReady,'first actual running R2 lamp contact/readback frame');
}
export function lampWeatherMoreInputs(profile,validator,index,point){
 const file=join(profile,'kv-'+Buffer.from('save:auto').toString('hex')+'.json'),raw=read(file,1024*1024),seed=validator.upgrade(JSON.parse(raw));
 assert(seed&&seed.area==='ujezd'&&seed.car===null&&seed.ticket===null&&[seed.lat,seed.lon,seed.heading,seed.clock,seed.season].every(Number.isFinite),'genuine Source Ujezd Foot auto required');
 const position=proj4('EPSG:4326',projection(index),[seed.lon,seed.lat]);assert(Math.hypot(position[0]-point[0],position[1]-point[1])<40,'genuine Source Foot is outside actual1150 weather scene');
 return{raw,seed,position,proof:{slot:'auto',path:file,bytes:raw.length,sha256:hash(raw),patched_fields:[],source_validator_sha256:validator.sha256,position,clock:seed.clock,season:seed.season}};
}
export function lampWeatherKinds(args){const values=args.filter(a=>a.startsWith('--weather-only='));assert(values.length<=1,'one existing weather branch');const kind=values[0]?.split('=')[1];assert(kind===undefined||kind==='rain'||kind==='snow');return kind?[kind]:['rain','snow'];}
const roofSubject=raw=>(raw.facades?.tiles??[]).find(t=>t.ticket.tile[0]===2&&t.ticket.tile[1]===1&&t.current_owner&&['coarse','fine'].includes(t.readiness)&&t.source_shell?.roof_clutter?.triangles>0);
export function lampChimneyFrameReady(s){const w=s.weather_fx,c=w?.chimney_smoke,f=c?.frame;return Boolean(f?.current_owner&&f.epoch===s.physics?.epoch&&f.flushed===f.token&&f.amount>.01&&f.time===Math.fround(w.time)&&c.prepared_puffs>0&&c.closest);}
export function lampWeatherSettled(s,kind,{umbrellas=false,chimneys=false,roofClutter=false}={}){
 const w=s.weather_fx,u=w?.umbrellas,g=w?.umbrella_gpu,c=w?.chimney_smoke,f=c?.frame,r=roofSubject(s)?.source_shell?.roof_clutter;
 if(!w?.ready||!w.fixed||w.kind!==kind||w.conditions[kind]<=.9||w.pending||w.cover?.[3]!==1||!s.physics?.r2_ready||!(s.street_lamps?.render?.on>.5))return false;
 if(umbrellas&&(!u?.current_owner||u.error||!g?.ready||!g.current_owner||g.flushed!==g.token||g.count!==u.count||g.capacity!==u.capacity||(kind==='rain'?!(u.count>0&&u.closest):u.count!==0)))return false;
 if(roofClutter&&(!s.window_material?.ready||!r||![r.aerials,r.pots,r.dormers,r.slope_chimneys].every(n=>n>0)))return false;
 if(chimneys&&kind==='snow'&&(!f?.current_owner||f.flushed!==f.token||f.epoch!==s.physics.epoch||!(f.amount>.01)||!(c.prepared_puffs>0)||!c.closest))return false;
 return true;
}
export function lampWeatherFocus(s,kind,view,{umbrellas=false,chimneys=false,roofClutter=false}={},fallback){
 // The roof used to win this choice even when the real umbrella subject was
 // available. Street rain views now look at that actual current held canopy.
 if(umbrellas&&kind==='rain'&&view!=='overhead'){const u=s.weather_fx.umbrellas;assert(u?.current_owner&&u.closest,'actual current umbrella subject absent');assert(u.closest.canopy?.length===3&&u.closest.canopy.every(Number.isFinite),'finite actual canopy subject');return u.closest.canopy;}
 const roof=roofClutter?roofSubject(s)?.source_shell?.roof_clutter?.sample:null,plume=chimneys&&kind==='snow'?s.weather_fx.chimney_smoke?.closest?.point:null;
 if(plume&&view==='eye')return plume.map((v,i)=>v+(i===1?2:0));
 return roof??(plume?plume.map((v,i)=>v+(i===1?2:0)):fallback);
}
// Current resources and source epochs, not a startup AA/map-size assumption.
// Explicit lamp3 is a SourceCustom visit override; it does not claim Ultra.
export function lampQualityResources(s,{choice=null,lampLevel=null,shadows=false,view='third'}={}){
 const samples=acceptedRenderSamples(s),g=s.settings.graphics,q=g.current_shadow_quality,l=s.street_lamps;
 if(choice!==null)verifyGraphicsInput(s,choice);
 const tier=g.source_inputs.tier,row=QUALITY[tier];assert(row,'actual accepted Source tier');
 assert(g.shadow_resource_ready&&q,'actual accepted shadow resources unavailable');
 if(g.view.choice==='custom'){
  // Custom retains its explicit Source inputs; the tier label is only the
  // session Auto tier and does not replace those accepted map dimensions.
  assert.equal(g.stored.choice,'custom');const c=JSON.parse(g.stored.custom),i=g.source_inputs;
  assert.equal(q.sun_size,c.shadowSize,'sun map differs from stored Source Custom');assert.equal(q.sun_size,i.shadow_size);
  assert.equal(q.lamp_size,c.lampMap,'lamp map differs from stored Source Custom');assert.equal(q.lamp_size,i.lamp_map);
  assert.equal(q.lamp_level,c.cars);assert.equal(q.lamp_level,i.cars);
  assert.equal(q.soft,c.softShadows);assert.equal(q.soft,i.soft_shadows);assert.equal(q.sun_blur,c.shadowBlur);assert.equal(q.sun_blur,i.shadow_blur);
  assert.equal(q.sun_every_frame,c.sunEveryFrame);assert.equal(q.sun_every_frame,i.sun_every_frame);
 }else{
  assert.equal(q.sun_size,row.shadowSize,'sun map differs from accepted Source tier');
  if(g.view.choice!=='auto')assert.equal(q.lamp_size,row.lampMap,'lamp map differs from accepted Source tier');
 }
 assert.equal(q.sun_size,g.view.shadows.sun_size);assert.equal(q.lamp_size,g.view.shadows.lamp_size);assert.equal(q.lamp_level,g.view.shadows.lamp_level);
 assert.deepEqual(g.shadow_resource_sizes,[q.sun_size,q.lamp_size],'current sun/lamp resources differ from accepted quality');
 assert.deepEqual(g.posed_lamp_resource_extent,q.lamp_level>=3?[6144,2048,1]:[1,1,1],'current posed atlas resource owner');
 if(lampLevel!==null)assert.equal(q.lamp_level,Number(lampLevel),'explicit SourceCustom lamp level not applied');
 const frame=lampFrameOwner(s);assert.equal(l.shadow_blocks.source_truncated,0,'complete Source caster packet truncated');
 assert.equal(l.render.shadow_source_truncated,0,'published caster packet truncated');
 assert.equal(l.render.shadow_level,q.lamp_level,'receiver/caster quality mismatch');
 const admission=s.physics.io?.cpu_admission,profile=sourceGpuProfile(admission),stream=s.streaming;
 assert(Number.isSafeInteger(admission.gpu_limit_bytes)&&stream.gpu_bytes<=admission.gpu_limit_bytes,'current page GPU invoice exceeds admitted capacity');
 assert(stream.gpu_bytes+stream.external_gpu_bytes<=profile.bytes,'current page/external GPU owners exceed Native profile');
 assert(admission.required_render_gpu?.ready&&admission.required_render_gpu.current_packets_ready,'current required render owners unavailable');
 const sun=s.sun_shadows?.gpu;
 if(shadows){assert(sun?.active&&sun.coverage_ready&&sun.owner_epoch===s.physics.epoch&&s.sun_shadows.coverage?.current_owner&&s.sun_shadows.coverage.current_epoch&&s.sun_shadows.coverage.coverage_ready,'current Source sun caster coverage');assert.equal(sun.size,q.sun_size,'current directional map size');assert(sun.world_draws>0&&sun.actor_draws>0,'actual current world/actor depth casters');assert(sun.gpu_bytes>0&&sun.gpu_bytes<=sun.gpu_allowance_bytes,'paid current directional map');}
 if(q.lamp_level===3&&view!=='overhead'&&!shadows){assert(l.render.ultra_available&&l.render.ultra_active&&l.render.ultra_depth_passes>0,'actual current posed depth pass');assert.equal(l.render.ultra_atlas_width,6144);assert(l.shadow_blocks.ultra_slots?.length===3&&l.shadow_blocks.ultra_slots.some(([key,weight])=>key!==null&&weight>0),'actual selected Source lamp slot');for(const[,weight]of l.shadow_blocks.ultra_slots)assert(Number.isFinite(weight)&&weight>=0&&weight<=1,'finite Source lamp fade');}
 if(s.capture_draw){assert.equal(s.capture_samples,samples,'capture AA differs from current paid target');assert(s.capture_draw.street_lamp_draws>0,'actual Source lamp receiver draw');}
 return{choice:g.view.choice,tier,samples,shadow:q,posed_extent:g.posed_lamp_resource_extent,lamp_visit_override:lampLevel===null?null:Number(lampLevel),profile,frame,posed_depth_exercised:q.lamp_level===3&&view!=='overhead'&&!shadows};
}
// Same shared ordinary-input controller; reverse never changes observed state.
export function lampPursuit(s,from,to,reverse){
 return pursuit(s,0,from,[to],{cruise:14,turnSpeed:8,arrival:.05,earlyCornerBrake:true,reverse});
}
export function audit(banners=false,sourceRoot=root){
 const data=join(sourceRoot,'public/data/ujezd_now'),tile=JSON.parse(read(join(data,'tiles/2_1.json'))),raw=gunzipSync(read(join(data,'lamps.bin.gz')),{maxOutputLength:3*1024*1024}),n=raw.readUInt32LE(0);assert.equal(n,1302);assert.equal(raw.length,4+n*9);
 const id=banners?1150:1085,point=[raw.readFloatLE(4+id*8),raw.readFloatLE(8+id*8)];assert.equal(raw[4+n*8+id],0);
 const road=tile.drive.find(e=>e.id===(banners?'25674662>25674673>0':'25674684>25674988>0')),link=tile.drive.find(e=>e.id===(banners?'298867577>25674662>0':'25674673>25674684>0')),walk=tile.walk.find(e=>e.id===(banners?'3735951445>13095006320>0':'8916155336>8916155339>0'));assert(road&&link&&walk);assert.equal(road.name,'Zborovská');assert([road,link,walk].every(e=>!e.bridge&&!e.tunnel&&!(e.level??0)));const cold=banners?[-1.91,-155.23]:[1.24,-244.6];assert(road.pts.some(p=>p[0]===cold[0]&&p[1]===cold[1]));
 const a=walk.pts[0],b=walk.pts.at(-1),d=b.map((p,i)=>p-a[i]),wanted=[point[0],point[1]-(banners?10:0)],t=((wanted[0]-a[0])*d[0]+(wanted[1]-a[1])*d[1])/(d[0]**2+d[1]**2),foot=a.map((p,i)=>p+t*d[i]);assert(t>0&&t<1&&Math.hypot(wanted[0]-foot[0],wanted[1]-foot[1])<3);
 const drive={road_edges:[road.id,link.id],points:banners?[cold,[-2.4,-147.98],[-3.73,-105],[-4.02,-95.91],point]:[cold,[0.34,-217.46],[0.06,-209.74],[-0.4,-197],[-0.7,-192],point]},files=['index.json','street-furniture.json','lamps.bin.gz','lit.bin.gz','tiles/2_1.json','tiles/2_1.height.bin.gz','tiles/2_1.ipr.bin.gz','tiles/2_1.tin.bin.gz','tiles/2_1.levels.bin.gz'];
 if(banners)assert.equal(bannerAt(...point),2);
 return{banners,banner_design:banners?2:null,area:'ujezd',tile:[2,1],id,point,head:7.5,cold,road:foot,edge:walk.id,drive,expected:{tough:5,give:.2,mass:150},inputs:Object.fromEntries(files.map(p=>{if(!existsSync(join(data,p))){assert(/\.(tin|levels)\.bin\.gz$/.test(p),'required Source input absent');return[p,{absent:true}];}const b=read(join(data,p));return[p,{bytes:b.length,sha256:hash(b)}];})),scope:`Actual Source Zborovská lamp${id}, ordinary foot standing views and real R2 car handoff to150kg, own model/glow/pool outage, same authority/current-pose TPV/Eye/top and paused GPU recovery. The optional --banners route requires genuine cloth/artwork removal too; Source save does not persist loose lamps, muted audio output and performance remain unqualified.`};
}
export async function main(args=process.argv.slice(2)){
 const flashOnly=args.includes('--weather-flash-only'),weatherMore=args.includes('--weather-more'),weatherProfile=args.find(a=>a.startsWith('--weather-profile='))?.slice(18);
 const receiverSun=args.includes('--receiver-sun-size=512')?512:null;
 const receiverTransition=args.includes('--receiver-transition-only'),receiverRecovery=args.includes('--receiver-recovery-only'),receiver=args.includes('--posed-receiver-check'),receiverProfile=args.find(a=>a.startsWith('--receiver-profile='))?.slice(19),receiverCamera=args.find(a=>a.startsWith('--receiver-camera='))?.slice(18);
 const fixedGraphics=lampGraphicsInput(args),stepBudget=lampStepBudget(args),weatherKinds=lampWeatherKinds(args);assert(args.every(a=>a==='--weather-flash-only'||a==='--weather-more'||a.startsWith('--weather-profile=')||a==='--graphics=high'||a==='--receiver-transition-only'||a==='--receiver-recovery-only'||a==='--posed-receiver-check'||a==='--receiver-sun-size=512'||a.startsWith('--receiver-profile=')||a.startsWith('--receiver-camera=')||a.startsWith('--test-step-budget-ms=')||a.startsWith('--weather-only=')||a.startsWith('--binary=')||a==='--banners'||a==='--castle-horizon'||a==='--light-fx'||a==='--umbrellas'||a==='--chimneys'||a==='--roof-clutter'||a==='--weather-lamps'||a.startsWith('--lamp-shadows=')||a==='--shadows'||a==='--controls-help'||a==='--open-credits'||a==='--open-newsletter'||a==='--mist'));assert(!args.includes('--open-credits')||args.includes('--controls-help'),'opening credits requires the explicit help check');assert(!args.includes('--open-newsletter')||args.includes('--controls-help'),'opening the hosted newsletter requires the explicit help check');assert(!(args.includes('--open-credits')&&args.includes('--open-newsletter')),'choose one explicit browser-launch check per run');const lampLevel=args.find(a=>a.startsWith('--lamp-shadows='))?.slice(15);if(lampLevel!==undefined)assert(/^[0-3]$/.test(lampLevel),'bounded Source lamp shadow level');const roofClutter=args.includes('--roof-clutter');assert(!roofClutter||args.includes('--weather-lamps'),'roof clutter extends the actual weather street route');const chimneys=args.includes('--chimneys');assert(!chimneys||args.includes('--weather-lamps'),'chimneys extend the existing winter weather route');const umbrellas=args.includes('--umbrellas');assert(!umbrellas||args.includes('--weather-lamps'),'umbrellas extend the existing Source rain/snow route');const castle=args.includes('--castle-horizon');assert(!castle||!args.some(a=>['--weather-lamps','--banners','--light-fx','--mist','--controls-help'].includes(a)),'castle extends one existing clear noon/night route');const lightFx=args.includes('--light-fx'),weatherLamps=args.includes('--weather-lamps'),shadows=args.includes('--shadows'),source=audit(args.includes('--banners')||lightFx||weatherLamps||shadows||lampLevel!==undefined),binary=resolve(root,args.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
 assert(!flashOnly||weatherMore,'flash-only uses the bounded weather-more continuation');
 assert(weatherMore?weatherProfile&&fixedGraphics==='high'&&lampLevel==='2'&&weatherLamps&&!receiver&&!shadows&&!castle&&!lightFx&&!chimneys&&!roofClutter&&!args.includes('--controls-help')&&!args.some(a=>a.startsWith('--weather-only=')):!weatherProfile,'focused weather-more requires genuine Foot profile/canonicalHigh lamp2 and existing weather scene');
 assert(!args.some(a=>a.startsWith('--weather-only='))||weatherLamps,'weather-only uses existing weather scene');assert(!lightFx||!weatherLamps&&!shadows,'LightFx extends the existing ordinary night contact route');
 assert(receiver?receiverProfile&&receiverCamera&&fixedGraphics==='high'&&lampLevel===((receiverRecovery||receiverTransition)?'2':'3')&&weatherLamps&&!shadows&&!castle&&!lightFx&&!args.includes('--controls-help'):!receiverProfile&&!receiverCamera&&receiverSun===null,'paused receiver diagnostic requires genuine profile/camera and canonical High lamp3 weather family inputs');
 assert(!receiverTransition||receiver&&!receiverRecovery&&receiverSun===null,'camera transition uses only the genuine saved Foot receiver scene');
 assert(!receiverRecovery||receiver&&receiverSun===null,'same-view recovery uses only the genuine saved Foot receiver scene');
 const moreInputs=weatherMore?lampWeatherMoreInputs(resolve(weatherProfile),await sourceValidator(),JSON.parse(read(join(root,'public/data/ujezd_now/index.json'))),source.point):null;
 let receiverInputs=null;if(receiver){receiverInputs=posedReceiverInputs(resolve(receiverProfile),resolve(receiverCamera),await sourceValidator());const index=JSON.parse(read(join(root,'public/data/ujezd_now/index.json')));receiverInputs.position=proj4('EPSG:4326',projection(index),[receiverInputs.seed.lon,receiverInputs.seed.lat]);assert(Math.hypot(receiverInputs.position[0]-source.point[0],receiverInputs.position[1]-source.point[1])<40,'genuine saved Foot is outside actual1150 receiver scene');}
 if(castle)source.castle_assets=Object.fromEntries(['hradcany-horizon.glb','hradcany-lights.webp'].map(p=>{const b=read(join(root,'public',p));return[p,{bytes:b.length,sha256:hash(b)}];}));
 const out=join(root,'docs/evidence/rust-lamp-posts',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);const graphicsInputProof=writeGraphicsInput(profile,fixedGraphics);if(receiverInputs||moreInputs){const input=receiverInputs??moreInputs;const file=join(profile,'kv-'+Buffer.from('save:auto').toString('hex')+'.json');writeFileSync(file,input.raw);assert.equal(hash(read(file)),input.proof.sha256,'Source auto copy changed bytes');json(join(out,weatherMore?'source-weather-seed.json':'source-receiver-seed.json'),input.proof);}const lease=await checkIn('bench','Actual Source lamp post and current-pose recovery');
 let child,done,port,confirmed=false,exited=false,log='',last,error,passed=false,deadline,validationFailure=null;const trace=[],pictures=[];let driving=null,nightSeed=null,controlsHelp=null,mistPictures=null,weatherLampPictures=null,weatherSettle=[],chimneyRecovery=false,lightFxReceipt=null,receiverReceipt=null,weatherMoreReceipt=null;
 const body=s=>s.physics.lamp_posts?.active?.find(t=>t.source.origin?.survey?.row===source.id);
 const hit=s=>body(s)?.detached?body(s):null;
 const rememberRejection=(s,error)=>{if(!validationFailure){validationFailure={file:'first-rejected.json',error:error.stack};try{json(join(out,validationFailure.file),s);const b=read(join(out,validationFailure.file),16*1024*1024);validationFailure.bytes=b.length;validationFailure.sha256=hash(b);}catch(writeError){validationFailure.write_error=String(writeError);}}};
 const valid=s=>{try{validateLampState(s);}catch(error){rememberRejection(s,error);throw error;}last=s;return s;};
 const call=async c=>{assert(confirmed&&!exited&&Date.now()<deadline,'bounded owned child');const reply=await send(c,port);if(receiverTransition)last=reply;return reply;};const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
 const mark=(label,s=last)=>{assert(trace.length<32);trace.push({label,game:s.game,physics:s.physics.lamp_posts,lamps:s.street_lamps,audio:s.audio.crashes,graphics:s.graphics});};
 async function waitFor(test,label){try{return await waitForLampState(call,valid,test,label,s=>last=s);}catch(error){if(last)rememberRejection(last,error);throw error;}}
 // Genuine Core WalkingWay connectors keep the real trees/bench/parked-car
 // geometry in the approach. The authored footway has a tree beside it.
 let walkLeg=0,walkReceipts=0,walkBytes=0;
 const recordWalkRoute=r=>{const b=Buffer.from(JSON.stringify(r));assert(walkReceipts<64&&b.length<2*1024*1024&&walkBytes+b.length<=8*1024*1024);walkBytes+=b.length;const file='source-walk-'+walkReceipts+++'.json';writeFileSync(join(out,file),b);return{path:file,bytes:b.length,sha256:hash(b)};};
 const walkingCall=async c=>{let s=await call(c);if(!['status','view','orbit'].includes(c.op))return s;try{return await readyLampWalkingReply(s,(test,label)=>waitFor(next=>{s=next;return test(next);},label));}catch(error){rememberRejection(s,error);throw error;}};
 async function walk(point,tolerance=.2){assert(walkLeg<(source.banners?3:2));await walkSourceRoute({call:walkingCall,step,mark,recordWalkRoute},{goal:point,goalLevel:0,label:'standing-'+walkLeg++,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<tolerance,guard:valid});return call({op:'status'});}
 async function shot(label,view,target){let s=await call({op:'status'});const overlay=s.controls_help?.open;if(!overlay){await call({op:'view',view});s=await step({handbrake:last.game.driving},12);}if(!overlay&&target&&view!=='overhead'){const p=s.game.driving?s.game.car:s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({handbrake:s.game.driving},12);}if(shadows)await waitFor(s=>s.sun_shadows?.gpu?.active&&s.sun_shadows.gpu.coverage_ready&&s.sun_shadows?.coverage?.current_epoch&&s.sun_shadows.coverage.coverage_ready,'current Source caster footprint and directional map');if(lampLevel!==undefined)await waitFor(s=>s.street_lamps?.shadow_blocks?.prepared&&s.street_lamps.shadow_blocks.epoch===s.physics.epoch&&s.street_lamps.render?.shadow_level===Number(lampLevel)&&s.street_lamps.render.shadow_uploaded_sequence>0&&(shadows||Number(lampLevel)===0||s.street_lamps.shadow_blocks.blocks>0),'current Source lamp block/pool epoch and actual upload');if(Number(lampLevel)===3&&view!=='overhead'&&!shadows)await waitFor(s=>s.street_lamps.render.ultra_available&&s.street_lamps.render.ultra_active&&s.street_lamps.render.ultra_depth_passes>0,'actual current posed Ultra lamp depth slots');if(view!=='overhead'&&(s.weather_fx?.conditions?.rain>.01||s.weather_fx?.conditions?.snow>.01))await waitWeather({call},s.weather_fx.kind);await waitFor(q=>q.physics?.r2_ready&&q.settings?.graphics?.shadow_resource_ready&&q.street_lamps?.frame_input_ready&&lampFrameReadyWhenCurrent(q),'complete current R2/light/accepted resource frame');if(chimneys&&s.weather_fx?.kind==='snow'&&s.weather_fx.conditions.snow>.9)await waitFor(lampChimneyFrameReady,'actual current rendered chimney weather frame');const path=join(out,label+'.png');const captureReply=valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,label+'.json')));const resources=lampQualityResources(raw,{choice:lightFx?null:fixedGraphics,lampLevel,shadows,view});assert(raw.capture_draw.street_lamp_draws>0,'actual Source lamp draw missing');if(source.banners&&label.startsWith('lamp-standing'))assert(raw.capture_draw.street_banner_instances>0,'actual Source banner draw missing');if(!weatherLamps&&(label.startsWith('lamp-fallen')||label.includes('recovered')))assert(raw.capture_draw.street_lamp_post_actors>0,'actual retained lamp actor draw missing');if(shadows){assert(raw.sun_shadows.gpu.coverage_ready&&raw.sun_shadows.coverage.coverage_ready);assert(raw.sun_shadows.gpu.world_draws>0&&raw.sun_shadows.gpu.actor_draws>0,'actual current world/actor depth casters');assert.equal(raw.sun_shadows.gpu.size,resources.shadow.sun_size);}if(Number(lampLevel)===3){assert.equal(raw.street_lamps.render.ultra_atlas_width,6144,'actual full three2048 atlas');if(view!=='overhead'&&!shadows)assert(raw.street_lamps.render.ultra_active&&raw.street_lamps.render.ultra_depth_passes>0,'current posed depth map missing');}assert(read(path).length>1000);const picture=weatherMore?lampWeatherCaptureReply(captureReply,raw):raw;pictures.push({label,resources,aim:target,camera:raw.camera,draw:raw.capture_draw,body:body(raw),lamps:raw.street_lamps,sun_shadows:raw.sun_shadows,...(weatherMore?{capture_progress:picture.progress,capture_scene:{epoch:picture.physics.epoch,steps:picture.physics.scene.steps}}:{})});return picture;}
 try{
  await lease.take();deadline=Date.now()+300000;
  async function stop(){await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(exited&&!error);}
  async function launchChild(resume){confirmed=false;exited=false;const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));port=server.address().port;await new Promise(r=>server.close(r));
  const launch=[...(umbrellas?['--traffic','--crowd']:[]),...(lampLevel===undefined||receiver?[]:['--lamp-shadows',lampLevel]),'--stream','--source-atmosphere','--rapier-r1','--rapier-r2','--scripted','--mute',...stepBudget,'--test-render-hz','5','--diagnostics','basic','--tile','2_1',...(resume?['--resume',resume]:['--at='+source.cold.join(',')]),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];
  child=spawn(binary,launch,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});done=new Promise(r=>{child.once('error',e=>{error=e;exited=true;r();});child.once('close',(code,signal)=>{exited=true;if(code!==0&&!error)error=Error('native exit '+code+'/'+signal);r();});});for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>4*1024*1024){error=Error('owned log bound');child.kill();}else log+=b;});
  const end=Date.now()+20000;while(Date.now()<end&&!confirmed){assert(!exited,log);confirmed=confirmsPort(log,port);if(!confirmed)await sleep(30);}assert(confirmed,'owned native port');
  let s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.ground_ready&&s.physics.ready&&s.physics.r2_ready&&s.street_lamps?.gpu_ready&&s.street_lamps?.frame_input_ready,'cold Source/Scene/draw');assert(!s.game.driving);verifyGraphicsInput(s,fixedGraphics);if(graphicsInputProof)graphicsInputProof.observed_choice=s.settings.graphics.stored.choice;return s;}
  let s=await launchChild(receiver||weatherMore?'auto':undefined);
  if(weatherMore){
   assert(Math.abs(s.progress.clock-moreInputs.seed.clock)<.001,'cold resume changed genuine Source clock');assert(Math.hypot(s.game.walker.x-moreInputs.position[0],s.game.walker.y-moreInputs.position[1])<.01,'cold resume changed genuine Foot geography');
   s=await beginLampWeatherFrame({call,step,waitFor});mark('actual-first-running-R2-lamp-frame',s);
   weatherMoreReceipt=await checkRemainingWeather({call,step,shot:(label,view='eye')=>shot(label,view,null),mark,stopWhenSettled:true,flashOnly,
    recreate:()=>waitFor(q=>q.ready&&q.graphics.ready&&!q.graphics.initializing&&q.physics.ready&&q.physics.r2_ready&&q.weather_fx.ready&&!q.weather_fx.pending&&lampFrameReadyWhenCurrent(q),'actual paused storm/light GPU reconstruction')});
   mark('actual-weather-more-complete',await call({op:'status'}));await stop();assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;return;
  }
  if(receiver){
   assert(Math.abs(s.progress.clock-receiverInputs.seed.clock)<.001,'cold resume changed Source held clock');assert(Math.hypot(s.game.walker.x-receiverInputs.position[0],s.game.walker.y-receiverInputs.position[1])<.01,'cold resume changed genuine Source Foot geography');
   const capture=async(label,level)=>{await waitFor(q=>q.physics?.r2_ready&&q.settings?.graphics?.shadow_resource_ready&&q.street_lamps?.frame_input_ready&&lampFrameReadyWhenCurrent(q),'complete current paused receiver frame');const path=join(out,label+'.png');const reply=valid(await call({op:'capture',path}));if(receiverTransition)json(join(out,label+'-command.json'),reply);const raw=JSON.parse(read(join(out,label+'.json'),16*1024*1024)),resources=lampQualityResources(raw,{lampLevel:level,shadows:!receiverRecovery&&!receiverTransition,view:raw.game.view});if(level===3){assert(raw.street_lamps.render.ultra_active&&raw.street_lamps.render.ultra_depth_passes>0,'actual posed3 depth pass missing');resources.posed_depth_exercised=true;}assert(raw.game.paused&&!raw.game.driving);assert(read(path).length>1000);pictures.push({label,resources,camera:raw.camera,draw:raw.capture_draw,lamps:raw.street_lamps,sun_shadows:raw.sun_shadows,...(receiverTransition?{capture_progress:reply.progress}:{})});return receiverTransition?lampFacadeCaptureReply(reply,raw):raw;};
   receiverReceipt=receiverRecovery||receiverTransition?await checkFacadeRecovery({call,step,waitFor,capture,inputs:receiverInputs,transition:receiverTransition}):await checkPosedReceiver({call,step,waitFor,capture,inputs:receiverInputs,profile,sunSize:receiverSun});mark(receiverTransition?'actual-Third-Overhead-Third-facade-fallback':receiverRecovery?'actual-same-Third-facade-recovery':'actual-paused-SourceCustom-lamp3-to2');await stop();assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;return;
  }
  if(shadows){nightSeed=await seedNoonSave({out,profile,call,stop});s=await launchChild('hand:1');assert(Math.abs(s.progress.clock-43200)<2,'actual Source noon input');}
  if(!shadows&&!(s.street_lamps.render.on>.5)){
    const validator=await sourceValidator();nightSeed=await seedNoonSave({out,profile,call,stop});
    const file=join(profile,'kv-'+Buffer.from('save:hand:1').toString('hex')+'.json'),before=read(file),data=JSON.parse(before),old=structuredClone(data);data.clock=79200;const other=structuredClone(data);delete other.clock;delete old.clock;assert.deepEqual(other,old);assert(validator.upgrade(data),'Source rejects clock-only night input');const after=Buffer.from(JSON.stringify(data));writeFileSync(file,after);nightSeed={...nightSeed,clock:79200,patched_fields:['clock'],noon_sha256:hash(before),after_sha256:hash(after),source_validator_sha256:validator.sha256};json(join(out,'night-source-save-seed.json'),nightSeed);
    s=await launchChild('hand:1');assert(Math.abs(s.progress.clock-79200)<2);assert(Math.hypot(s.game.walker.x-nightSeed.actor_position[0],s.game.walker.y-nightSeed.actor_position[1])<.001);
  }
  assert(shadows||s.street_lamps.render.on>.5,'actual Source night input');mark('actual-cold-lamp-source',s);
  await walk(source.road);s=await waitFor(s=>s.street_lamps?.nearest?.some(p=>p?.id===source.id&&!p.down)&&(shadows||s.street_lamps?.render?.on>.005),'actual Source lamp row and draw owner');const sample=s.street_lamps.nearest.find(p=>p?.id===source.id);const target=[source.point[0],sample.z+source.head/2,-source.point[1]];
  if(source.banners){assert.equal(sample.banner_design,source.banner_design);assert(s.street_lamps.banners?.instances>0);}
  if(castle){
   const gpu=q=>q.castle_horizon?.render;
   s=await waitFor(q=>gpu(q)?.ready&&gpu(q).map_current&&gpu(q).source_region,'authenticated CastleHorizon current map/kit');
   assert.deepEqual(gpu(s).image_sizes[0],[2048,1024],'GLTF image must stay full at every texture policy');assert.deepEqual(gpu(s).image_sizes[1],s.settings.graphics.texture_resolution.active==='Half'?[512,256]:[1024,512]);
   const origin=gpu(s).origin,aim=[origin[0],origin[1]+85,origin[2]];assert(origin.every(Number.isFinite));
   const castleShot=async(label,view)=>{await call({op:'view',view});let q=await step({},12);if(view!=='overhead'){const actor=q.game.driving?q.game.car:q.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-aim[2]-actor.y,aim[0]-actor.x)-actor.h),pitch:Math.atan2(aim[1]-q.camera.eye[1],Math.hypot(aim[0]-q.camera.eye[0],aim[2]-q.camera.eye[2]))});q=await step({},12);q=await waitFor(q=>gpu(q)?.ready&&gpu(q).picture.visible,'real castle facing/weather/distance');}const path=join(out,label+'.png');await call({op:'capture',path});const raw=JSON.parse(read(join(out,label+'.json')));const c=gpu(raw);assert(c.ready&&c.map_current&&!c.caster&&!c.mirrored);if(view==='overhead'){assert.equal(raw.capture_draw.castle_view_draws,0);assert.equal(raw.capture_draw.castle_light_draws,0);}else{assert(raw.capture_draw.castle_view_draws>0);assert(c.picture.distance>785&&c.picture.distance<2200);if(shadows){assert.equal(raw.capture_draw.castle_light_draws,0);}else{assert(raw.capture_draw.castle_light_draws>0,'genuine pre-midnight Source floodlight photograph missing');}}assert(read(path).length>1000);pictures.push({label,camera:raw.camera,draw:raw.capture_draw,castle:raw.castle_horizon});return raw;};
   for(const view of ['third','eye','overhead'])await castleShot('castle-'+(shadows?'noon-':'night-')+view,view);
   await castleShot('castle-before-recovery-eye','eye');s=await call({op:'pause_menu',action:'toggle'});const held={clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps},before=gpu(s),generation=s.graphics.generation;assert(s.game.paused);await call({op:'gpu_destroy'});
   s=await waitFor(q=>q.ready&&q.graphics.ready&&!q.graphics.initializing&&q.graphics.generation>generation&&gpu(q)?.ready&&gpu(q).picture.visible,'castle paid paused GPU reconstruction');assert.deepEqual({clock:s.progress.clock,game:s.game,steps:s.physics.scene.steps},held);assert.deepEqual(gpu(s).origin,before.origin);assert.deepEqual(gpu(s).image_sizes,before.image_sizes);assert.deepEqual(gpu(s).picture,before.picture);await castleShot('castle-recovered-eye','eye');mark('castle-authentic-map-views-recovery');
  }else{
  for(const view of ['third','eye','overhead'])await shot('lamp-standing-'+view,view,target);
  if(args.includes('--controls-help'))controlsHelp=await checkControlsHelp({call,step,shot:(label,view)=>shot(label,view,target),mark},'foot',{languages:true,openCredits:args.includes('--open-credits'),openNewsletter:args.includes('--open-newsletter')});
  if(weatherLamps){
    assert(!shadows,'Source particle lamplight requires the genuine night input');weatherLampPictures=[];
    const checkUmbrella=raw=>{const u=raw.weather_fx.umbrellas,g=raw.weather_fx.umbrella_gpu;assert(u?.current_owner&&!u.error&&g?.ready&&g.current_owner&&g.flushed===g.token,'actual Source umbrella owner/upload not current');assert.equal(g.count,u.count);assert.equal(raw.capture_draw.umbrella_instances,u.count);assert.equal(raw.capture_draw.umbrella_draws,Number(u.count>0));assert(u.capacity>=u.count&&g.capacity===u.capacity);return u;};
    const checkRoof=raw=>{const row=roofSubject(raw),r=row?.source_shell?.roof_clutter;assert(row&&raw.window_material.ready&&r.aerials>0&&r.pots>0&&r.dormers>0&&r.slope_chimneys>0,'complete current Source roof-clutter context absent');assert(raw.capture_draw.roof_clutter_draws>0&&raw.capture_draw.roof_clutter_triangles>0,'current Source roof-clutter draw absent');return{tile:row.ticket.tile,recipe:r};};
    const checkChimney=raw=>{const c=raw.weather_fx.chimney_smoke,f=c?.frame;assert(lampChimneyFrameReady(raw),'actual Source chimney weather owner/time absent');assert(c.prepared_puffs>0&&c.closest&&raw.capture_draw.chimney_draws>0&&raw.capture_draw.chimney_puffs>0,'actual current chimney draw absent');return{time:f.time,amount:f.amount,point:c.closest.point,digest:c.closest.digest};};
    const recoverWeather=async kind=>{
      s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const heldRoof=roofClutter&&roofSubject(s)?{tile:roofSubject(s).ticket.tile,recipe:roofSubject(s).source_shell.roof_clutter}:null;const held={game:s.game,progress:s.progress,time:s.weather_fx.time,...(umbrellas?{rows:s.weather_fx.umbrellas.rows_hash}:{})},heldChimney=chimneys&&s.weather_fx.chimney_smoke?.frame?.amount>.01?{point:s.weather_fx.chimney_smoke.closest?.point,digest:s.weather_fx.chimney_smoke.closest?.digest}:null,generation=s.graphics.generation;if(roofClutter)assert(heldRoof,'actual Source roof publication missing at pause');await call({op:'gpu_destroy'});
      s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.physics.ready&&s.ground_ready&&s.street_lamps.frame_input_ready&&s.weather_fx.ready&&!s.weather_fx.pending&&(!umbrellas||(s.weather_fx.umbrellas?.current_owner&&s.weather_fx.umbrella_gpu?.current_owner&&s.weather_fx.umbrella_gpu.flushed===s.weather_fx.umbrella_gpu.token)),'same actual weather/umbrella recovery');
      assert.deepEqual({game:s.game,progress:s.progress,time:s.weather_fx.time,...(umbrellas?{rows:s.weather_fx.umbrellas.rows_hash}:{})},held,'GPU recovery changed paused weather/umbrella source');const focus=heldChimney?.point?heldChimney.point.map((v,i)=>v+(i===1?2:0)):target;const raw=await shot('weather-'+kind+'-paused-recovered-eye','eye',focus);if(umbrellas)checkUmbrella(raw);if(heldRoof)assert.deepEqual(checkRoof(raw),heldRoof,'GPU recovery changed retained Source roof recipe');if(heldChimney){const c=checkChimney(raw);assert.deepEqual({point:c.point,digest:c.digest},heldChimney);chimneyRecovery=true;}weatherLampPictures.push(weatherCapture(raw,kind,'eye'));mark('actual-'+kind+'-weather-recovery',last);if(kind==='rain')await call({op:'pause_menu',action:'close'});
    };
    for(const kind of weatherKinds){
      s=await selectWeather({call,step,shot:(label,view='eye')=>shot(label,view,target)},kind);
      const limit=kind==='rain'?3600:6000;let settledSteps=0;
      while(!lampWeatherSettled(s,kind,{umbrellas,chimneys,roofClutter})){assert(settledSteps<limit,'actual required weather did not converge within existing simulation bound');const count=Math.min(60,limit-settledSteps);s=await step({},count);settledSteps+=count;}
      weatherSettle.push({kind,completed_steps:settledSteps,simulation_limit:limit,time:s.weather_fx.time,conditions:s.weather_fx.conditions,scene_steps:s.physics.scene.steps});
      assert(s.progress.weather.conditions[kind]>.9&&s.street_lamps.render.on>.5,'actual night Source weather/lamp inputs');
      for(const view of ['third','eye','overhead']){const current=(umbrellas&&kind==='rain'||chimneys&&kind==='snow'||roofClutter)?await call({op:'status'}):null;const focus=lampWeatherFocus(current,kind,view,{umbrellas,chimneys,roofClutter},target);if(umbrellas&&kind==='rain'){assert(current.weather_fx.umbrellas.closest,'actual current umbrella subject absent');}const raw=await shot('weather-lamp-'+kind+'-'+view,view,focus);assert(raw.weather_fx.particle_lamplight&&raw.street_lamps.render.on>.5);weatherLampPictures.push(weatherCapture(raw,kind,view));if(roofClutter)checkRoof(raw);if(chimneys&&kind==='snow')checkChimney(raw);if(umbrellas){const u=checkUmbrella(raw);if(kind==='rain')assert(u.count>0,'actual rainy current Crowd has no umbrellas');else assert.equal(u.count,0,'snow alone must not create Source umbrellas');}}
      if(kind==='rain'&&(umbrellas||!weatherKinds.includes('snow')))await recoverWeather('rain');
    }
    if(weatherKinds.includes('snow')&&(!weatherKinds.includes('rain')||!umbrellas||chimneys&&!chimneyRecovery))await recoverWeather('snow');
    await stop();assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;console.log('Passed ordinary Source particle lamp views; review '+out);return;
  }
  await call({op:'view',view:'eye'});s=await walk(nearestFrontDoor(await call({op:'status'})),.5);s=await call({op:'interact'});for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(s.game.driving&&!s.game.boarding.play,'ordinary actual Hatch entry');
  if(lightFx){const c=s.game.car,focus=[c.x,c.origin[2]+.8,-c.y];lightFxReceipt=await checkLightFx({call,profile,shot:(label,view)=>shot(label,view,focus)});s=await call({op:'status'});mark('actual-lightfx-settings-recovery',s);}
  const points=source.drive.points,start=[s.game.car.x,s.game.car.y];assert(Math.hypot(start[0]-source.cold[0],start[1]-source.cold[1])<20,'actual cold parked car is outside genuine road setup');
  const heading=Math.atan2(points[1][1]-start[1],points[1][0]-start[0]),reverse=Math.cos(heading-s.game.car.h)<0;let segment=1,stalled=0,best=Infinity,transitionHandle;
  driving={edges:source.drive.road_edges,points,reverse,start,samples:[],closest:Infinity,peak_speed:0};
  let knocked=false;for(let n=0;n<3600;n++){
   while(segment<points.length-1&&Math.hypot(s.game.car.x-points[segment][0],s.game.car.y-points[segment][1])<4){segment++;best=Infinity;stalled=0;}
   if(body(s)&&!body(s).detached)transitionHandle=body(s).body_handle;
   const from=segment===1?start:points[segment-1],ctl=lampPursuit(s,from,points[segment],reverse);s=await step(ctl.input??{throttle:reverse?-1:1},1);
   const c=s.game.car,d=Math.hypot(c.x-points[segment][0],c.y-points[segment][1]);driving.closest=Math.min(driving.closest,Math.hypot(c.x-source.point[0],c.y-source.point[1]));driving.peak_speed=Math.max(driving.peak_speed,Math.hypot(c.vx,c.vy));if(n%60===0&&driving.samples.length<64)driving.samples.push({step:n,segment,input:ctl.input,position:[c.x,c.y],heading:c.h,velocity:[c.vx,c.vy],damage:c.damage,lamp:body(s)});
   if(hit(s)){knocked=true;break;}if(d<best-.03){best=d;stalled=0;}else stalled++;assert(stalled<300,'actual authored Zborovská lamp approach is obstructed');
  }
  assert(knocked,`ordinary actual R2 car did not detach Source lamp${source.id}`);assert(transitionHandle,'actual Source standing authority absent before contact');assert.deepEqual(body(s).body_handle,transitionHandle,'same sole body across detachment');assert.equal(s.physics.lamp_posts.mass,150);assert.equal(s.physics.lamp_posts.give,.2);assert(s.game.car.damage>0);await step({handbrake:true},90);s=await waitFor(s=>s.street_lamps?.nearest?.some(p=>p?.id===source.id&&p.down),'same actual lamp own model/glow/pool outage');assert.equal(s.audio.device,false);if(source.banners)assert.equal(s.street_lamps.nearest.find(p=>p?.id===source.id).banner_design,null);mark('actual-lamp-solved-contact');
  if(source.banners){
    s=await call({op:'interact'});for(let n=0;n<360&&(s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(!s.game.driving&&!s.game.boarding.play,'ordinary actual driver exit for clear banner/pole views');
    await walk(source.road);s=await call({op:'status'});assert(body(s)?.detached,'same physical lamp retained after ordinary exit/foot approach');assert.deepEqual(body(s).body_handle,transitionHandle,'same sole lamp after ordinary exit/foot approach');
  }
  for(const view of ['third','eye','overhead'])await shot('lamp-fallen-'+view,view,body(s).centre);
  if(args.includes('--mist')){
    s=await selectWeather({call,step,shot:(label,view='eye')=>shot(label,view,body(last).centre)},'mist');
    for(let n=0;n<75;n++)s=await step({},60);assert(s.progress.weather.conditions.mist>.9);mistPictures=[];
    for(const view of ['third','eye','overhead']){const p=await shot('lamp-mist-'+view,view,body(last).centre);mistPictures.push(weatherCapture(p,'mist',view));}mark('actual-mist-banks',last);
  }
  s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held={clock:s.progress.clock,game:s.game,lamp:body(s),steps:s.physics.scene.steps},generation=s.graphics.generation;await call({op:'gpu_destroy'});
  s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.ground_ready&&s.physics.ready&&body(s)?.detached,'same Source lamp pose/ground/frame GPU recreation');assert(s.game.paused);assert.deepEqual({clock:s.progress.clock,game:s.game,lamp:body(s),steps:s.physics.scene.steps},held,'GPU recovery changed paused Source rigid pose/identity');await shot('lamp-paused-recovered-eye','eye',body(s).centre);mark('actual-lamp-retained-pose-recovery');
  }
  await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;
 }catch(e){error=e;}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
  assert.equal(hash(read(binary,512*1024*1024)),binaryHash);writeFileSync(join(out,'native.log'),log);if(last)json(join(out,'last.json'),last);json(join(out,'result.json'),{passed:passed&&!error,source,graphics_input:fixedGraphics,graphics_input_proof:graphicsInputProof,scripted_step_budget_ms:stepBudget.length?Number(stepBudget[1]):25,weather_more:weatherMoreReceipt,weather_flash_only:flashOnly,weather_source_seed:moreInputs?.proof??null,weather_kinds:weatherMore?(flashOnly?['storm']:['mist','auto','storm']):weatherKinds,weather_settle:weatherSettle,castle_horizon:castle,umbrellas,chimneys,roof_clutter:roofClutter,chimney_recovery:chimneyRecovery,weather_lamps:weatherLampPictures,light_fx:lightFxReceipt,posed_receiver:receiverReceipt,facade_same_view_recovery:receiverRecovery,facade_camera_transition:receiverTransition,lamp_contact_exercised:!receiver&&!weatherLamps&&!castle,profile_scope:receiverTransition?'Same paused Third to Overhead to Third actual base Shell fallback then close detail; no GPU loss or weather replay':receiverRecovery?'Same paused Third genuine Source Foot/current-close-wall+shade/material/draw recovery only; overhead LOD transition and weather lifecycle reused separately':weatherMore?'Genuine unchanged R218 Foot continuation: ordinary Mist/Auto-cloudy/Storm/new Source flash, paused views/GPU recovery/decay; accepted rain/snow/wet-drive lifecycles reused; moving actor/ground-relief appearance remains open':receiver?'Paused saved Source Foot two-view lamp3 to2 diagnostic; no weather lifecycle/contact/recovery or all-shadow appearance claim':castle?'Actual Source Hradcany8-view noon/night camera, top exclusion and paused GPU reconstruction; lamp contact and sun-map qualification reused separately':weatherLamps?'Actual Source1150 ordinary approach, selected rain/snow lamp-lit TPV/Eye/overhead and paused weather recovery; contact lifecycle reused separately':source.scope,lamp_shadow_level:lampLevel===undefined?null:Number(lampLevel),ultra_posed_depth_exercised:Number(lampLevel)===3&&!shadows&&!castle,ultra_appearance_qualified:false,sun_shadows:shadows&&!castle,castle_noon_requested:castle&&shadows,noon_source_save_seed:shadows?nightSeed:null,night_source_save_seed:shadows?null:nightSeed,binary,binary_sha256:binaryHash,trace,pictures,controls_help:controlsHelp,mist:mistPictures,driving,fixed_steps:fixed.stats,validation_failure:validationFailure,cleanup_observed:exited,visual_review_required:true,performance_qualified:false,audio_device_qualified:false,audio_output:{qualified:false,reason:'Muted accelerated run: real typed Post mapping/Source contact retained; actual audio output remains a separate checkpoint'},error:error?.stack??null});lease.out();
 }if(error)throw error;console.log('Passed ordinary Source lamp post; review '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(audit(process.argv.includes('--banners')||process.argv.includes('--weather-lamps')||process.argv.includes('--shadows')||process.argv.some(a=>a.startsWith('--lamp-shadows=')))));else await main();}
