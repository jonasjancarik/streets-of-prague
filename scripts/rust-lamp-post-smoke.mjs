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
import {nearestFrontDoor} from './rust-courier-smoke.mjs';
import {pursuit} from './rust-driving-controls.mjs';
import {walkSourceRoute} from './rust-courier-walk.mjs';
import {seedNoonSave} from './rust-smoke-noon.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {checkControlsHelp} from './rust-controls-help-check.mjs';
import {selectWeather,weatherCapture,waitWeather} from './rust-weather-check.mjs';
import {bannerAt} from '../src/lampBanners.ts';
const root=resolve(import.meta.dirname,'..'),sleep=ms=>new Promise(r=>setTimeout(r,ms)),hash=b=>createHash('sha256').update(b).digest('hex'),wrap=h=>Math.atan2(Math.sin(h),Math.cos(h));
const read=(p,max=8*1024*1024)=>{assert(statSync(p).size<=max);return readFileSync(p);};
const json=(p,v)=>{const s=JSON.stringify(v,null,2);assert(Buffer.byteLength(s)<=16*1024*1024);writeFileSync(p,s);};
// Same shared ordinary-input controller; reverse never changes observed state.
export function lampPursuit(s,from,to,reverse){
 return pursuit(s,0,from,[to],{cruise:14,turnSpeed:8,arrival:.05,earlyCornerBrake:true,reverse});
}
export function audit(banners=false){
 const data=join(root,'public/data/ujezd_now'),tile=JSON.parse(read(join(data,'tiles/2_1.json'))),raw=gunzipSync(read(join(data,'lamps.bin.gz')),{maxOutputLength:3*1024*1024}),n=raw.readUInt32LE(0);assert.equal(n,1302);assert.equal(raw.length,4+n*9);
 const id=banners?1150:1085,point=[raw.readFloatLE(4+id*8),raw.readFloatLE(8+id*8)];assert.equal(raw[4+n*8+id],0);
 const road=tile.drive.find(e=>e.id===(banners?'25674662>25674673>0':'25674684>25674988>0')),link=tile.drive.find(e=>e.id===(banners?'298867577>25674662>0':'25674673>25674684>0')),walk=tile.walk.find(e=>e.id===(banners?'3735951445>13095006320>0':'8916155336>8916155339>0'));assert(road&&link&&walk);assert.equal(road.name,'Zborovská');assert([road,link,walk].every(e=>!e.bridge&&!e.tunnel&&!(e.level??0)));const cold=banners?[-1.91,-155.23]:[1.24,-244.6];assert(road.pts.some(p=>p[0]===cold[0]&&p[1]===cold[1]));
 const a=walk.pts[0],b=walk.pts.at(-1),d=b.map((p,i)=>p-a[i]),wanted=[point[0],point[1]-(banners?10:0)],t=((wanted[0]-a[0])*d[0]+(wanted[1]-a[1])*d[1])/(d[0]**2+d[1]**2),foot=a.map((p,i)=>p+t*d[i]);assert(t>0&&t<1&&Math.hypot(wanted[0]-foot[0],wanted[1]-foot[1])<3);
 const drive={road_edges:[road.id,link.id],points:banners?[cold,[-2.4,-147.98],[-3.73,-105],[-4.02,-95.91],point]:[cold,[0.34,-217.46],[0.06,-209.74],[-0.4,-197],[-0.7,-192],point]},files=['index.json','street-furniture.json','lamps.bin.gz','lit.bin.gz','tiles/2_1.json','tiles/2_1.height.bin.gz','tiles/2_1.ipr.bin.gz','tiles/2_1.tin.bin.gz','tiles/2_1.levels.bin.gz'];
 if(banners)assert.equal(bannerAt(...point),2);
 return{banners,banner_design:banners?2:null,area:'ujezd',tile:[2,1],id,point,head:7.5,cold,road:foot,edge:walk.id,drive,expected:{tough:5,give:.2,mass:150},inputs:Object.fromEntries(files.map(p=>{if(!existsSync(join(data,p))){assert(/\.(tin|levels)\.bin\.gz$/.test(p),'required Source input absent');return[p,{absent:true}];}const b=read(join(data,p));return[p,{bytes:b.length,sha256:hash(b)}];})),scope:`Actual Source Zborovská lamp${id}, ordinary foot standing views and real R2 car handoff to150kg, own model/glow/pool outage, same authority/current-pose TPV/Eye/top and paused GPU recovery. The optional --banners route requires genuine cloth/artwork removal too; Source save does not persist loose lamps, muted audio output and performance remain unqualified.`};
}
export async function main(args=process.argv.slice(2)){
 assert(args.every(a=>a.startsWith('--binary=')||a==='--banners'||a==='--umbrellas'||a==='--weather-lamps'||a.startsWith('--lamp-shadows=')||a==='--shadows'||a==='--controls-help'||a==='--open-credits'||a==='--mist'));assert(!args.includes('--open-credits')||args.includes('--controls-help'),'opening credits requires the explicit help check');const lampLevel=args.find(a=>a.startsWith('--lamp-shadows='))?.slice(15);if(lampLevel!==undefined)assert(/^[0-3]$/.test(lampLevel),'bounded Source lamp shadow level');const umbrellas=args.includes('--umbrellas');assert(!umbrellas||args.includes('--weather-lamps'),'umbrellas extend the existing Source rain/snow route');const weatherLamps=args.includes('--weather-lamps'),shadows=args.includes('--shadows'),source=audit(args.includes('--banners')||weatherLamps||shadows||lampLevel!==undefined),binary=resolve(root,args.find(a=>a.startsWith('--binary='))?.slice(9)??'rust/target/release/sop-native.exe'),binaryHash=hash(read(binary,512*1024*1024));
 const out=join(root,'docs/evidence/rust-lamp-posts',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);const lease=await checkIn('bench','Actual Source lamp post and current-pose recovery');
 let child,done,port,confirmed=false,exited=false,log='',last,error,passed=false,deadline;const trace=[],pictures=[];let driving=null,nightSeed=null,controlsHelp=null,mistPictures=null,weatherLampPictures=null;
 const body=s=>s.physics.lamp_posts?.active?.find(t=>t.source.origin?.survey?.row===source.id);
 const hit=s=>body(s)?.detached?body(s):null;
 const valid=s=>{assert.equal(s.handling,'physical');assert(!s.error&&!s.failure&&!s.physics.error&&!s.physics.scene?.fault);assert(s.ground_ready&&!s.blocked&&!s.camera_blocked&&s.presentation_error===null&&!s.tile_errors?.length);assert(!s.street_lamps?.source_error&&!s.street_lamps?.view_error,JSON.stringify(s.street_lamps));last=s;return s;};
 const call=async c=>{assert(confirmed&&!exited&&Date.now()<deadline,'bounded owned child');return send(c,port);};const fixed=fixedStepper({call,validate:valid,fast:true}),step=fixed.step;
 const mark=(label,s=last)=>{assert(trace.length<32);trace.push({label,game:s.game,physics:s.physics.lamp_posts,lamps:s.street_lamps,audio:s.audio.crashes,graphics:s.graphics});};
 async function waitFor(test,label){const end=Date.now()+90000;while(Date.now()<end){const s=await call({op:'status'});last=s;if(s.game&&test(s))return valid(s);await sleep(30);}throw Error('bounded real standing readiness: '+label);}
 // Genuine Core WalkingWay connectors keep the real trees/bench/parked-car
 // geometry in the approach. The authored footway has a tree beside it.
 let walkLeg=0,walkReceipts=0,walkBytes=0;
 const recordWalkRoute=r=>{const b=Buffer.from(JSON.stringify(r));assert(walkReceipts<64&&b.length<2*1024*1024&&walkBytes+b.length<=8*1024*1024);walkBytes+=b.length;const file='source-walk-'+walkReceipts+++'.json';writeFileSync(join(out,file),b);return{path:file,bytes:b.length,sha256:hash(b)};};
 async function walk(point,tolerance=.2){assert(walkLeg<(source.banners?3:2));await walkSourceRoute({call,step,mark,recordWalkRoute},{goal:point,goalLevel:0,label:'standing-'+walkLeg++,endpointGap:.25,arrived:s=>Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])<tolerance,guard:valid});return call({op:'status'});}
 async function shot(label,view,target){let s=await call({op:'status'});const overlay=s.controls_help?.open;if(!overlay){await call({op:'view',view});s=await step({handbrake:last.game.driving},12);}if(!overlay&&view!=='overhead'){const p=s.game.driving?s.game.car:s.game.walker;await call({op:'orbit',yaw:wrap(Math.atan2(-target[2]-p.y,target[0]-p.x)-p.h),pitch:Math.atan2(target[1]-s.camera.eye[1],Math.hypot(target[0]-s.camera.eye[0],target[2]-s.camera.eye[2]))});await step({handbrake:s.game.driving},12);}if(shadows)await waitFor(s=>s.sun_shadows?.gpu?.active&&s.sun_shadows.gpu.coverage_ready&&s.sun_shadows?.coverage?.current_epoch&&s.sun_shadows.coverage.coverage_ready,'current Source caster footprint and directional map');if(lampLevel!==undefined)await waitFor(s=>s.street_lamps?.shadow_blocks?.prepared&&s.street_lamps.shadow_blocks.epoch===s.physics.epoch&&s.street_lamps.render?.shadow_level===Number(lampLevel)&&s.street_lamps.render.shadow_uploaded_sequence>0&&(shadows||Number(lampLevel)===0||s.street_lamps.shadow_blocks.blocks>0),'current Source lamp block/pool epoch and actual upload');if(Number(lampLevel)===3&&view!=='overhead'&&!shadows)await waitFor(s=>s.street_lamps.render.ultra_available&&s.street_lamps.render.ultra_active&&s.street_lamps.render.ultra_depth_passes>0,'actual current posed Ultra lamp depth slots');if(view!=='overhead'&&(s.weather_fx?.conditions?.rain>.01||s.weather_fx?.conditions?.snow>.01))await waitWeather({call},s.weather_fx.kind);const path=join(out,label+'.png');valid(await call({op:'capture',path}));const raw=JSON.parse(read(join(out,label+'.json')));assert(raw.capture_draw.street_lamp_draws>0,'actual Source lamp draw missing');if(source.banners&&label.startsWith('lamp-standing'))assert(raw.capture_draw.street_banner_instances>0,'actual Source banner draw missing');if(label.startsWith('lamp-fallen')||label.includes('recovered'))assert(raw.capture_draw.street_lamp_post_actors>0,'actual retained lamp actor draw missing');if(shadows){assert(raw.sun_shadows.gpu.coverage_ready&&raw.sun_shadows.coverage.coverage_ready);assert(raw.sun_shadows.gpu.world_draws>0&&raw.sun_shadows.gpu.actor_draws>0,'actual current world/actor depth casters');assert.equal(raw.sun_shadows.gpu.size,2048);}if(Number(lampLevel)===3){assert.equal(raw.street_lamps.render.ultra_atlas_width,6144,'actual full three2048 atlas');if(view!=='overhead'&&!shadows)assert(raw.street_lamps.render.ultra_active&&raw.street_lamps.render.ultra_depth_passes>0,'current posed depth map missing');}assert(read(path).length>1000);pictures.push({label,camera:raw.camera,draw:raw.capture_draw,body:body(raw),lamps:raw.street_lamps,sun_shadows:raw.sun_shadows});return raw;}
 try{
  await lease.take();deadline=Date.now()+300000;
  async function stop(){await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(exited&&!error);}
  async function launchChild(resume){confirmed=false;exited=false;const server=createServer();await new Promise(r=>server.listen(0,'127.0.0.1',r));port=server.address().port;await new Promise(r=>server.close(r));
  const launch=[...(umbrellas?['--traffic','--crowd']:[]),...(lampLevel===undefined?[]:['--lamp-shadows',lampLevel]),'--stream','--source-atmosphere','--rapier-r1','--rapier-r2','--scripted','--mute','--test-render-hz','5','--diagnostics','basic','--tile','2_1',...(resume?['--resume',resume]:['--at='+source.cold.join(',')]),'--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--width','960','--height','640'];
  child=spawn(binary,launch,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});done=new Promise(r=>{child.once('error',e=>{error=e;exited=true;r();});child.once('close',(code,signal)=>{exited=true;if(code!==0&&!error)error=Error('native exit '+code+'/'+signal);r();});});for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>4*1024*1024){error=Error('owned log bound');child.kill();}else log+=b;});
  const end=Date.now()+20000;while(Date.now()<end&&!confirmed){assert(!exited,log);confirmed=confirmsPort(log,port);if(!confirmed)await sleep(30);}assert(confirmed,'owned native port');
  let s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.ground_ready&&s.physics.ready&&s.physics.r2_ready&&s.street_lamps?.gpu_ready&&s.street_lamps?.frame_input_ready,'cold Source/Scene/draw');assert(!s.game.driving);return s;}
  let s=await launchChild();
  if(shadows){nightSeed=await seedNoonSave({out,profile,call,stop});s=await launchChild('hand:1');assert(Math.abs(s.progress.clock-43200)<2,'actual Source noon input');}
  if(!shadows&&!(s.street_lamps.render.on>.5)){
    const validator=await sourceValidator();nightSeed=await seedNoonSave({out,profile,call,stop});
    const file=join(profile,'kv-'+Buffer.from('save:hand:1').toString('hex')+'.json'),before=read(file),data=JSON.parse(before),old=structuredClone(data);data.clock=79200;const other=structuredClone(data);delete other.clock;delete old.clock;assert.deepEqual(other,old);assert(validator.upgrade(data),'Source rejects clock-only night input');const after=Buffer.from(JSON.stringify(data));writeFileSync(file,after);nightSeed={...nightSeed,clock:79200,patched_fields:['clock'],noon_sha256:hash(before),after_sha256:hash(after),source_validator_sha256:validator.sha256};json(join(out,'night-source-save-seed.json'),nightSeed);
    s=await launchChild('hand:1');assert(Math.abs(s.progress.clock-79200)<2);assert(Math.hypot(s.game.walker.x-nightSeed.actor_position[0],s.game.walker.y-nightSeed.actor_position[1])<.001);
  }
  assert(shadows||s.street_lamps.render.on>.5,'actual Source night input');mark('actual-cold-lamp-source',s);
  await walk(source.road);s=await waitFor(s=>s.street_lamps?.nearest?.some(p=>p?.id===source.id&&!p.down)&&(shadows||s.street_lamps?.render?.on>.005),'actual Source lamp row and draw owner');const sample=s.street_lamps.nearest.find(p=>p?.id===source.id);const target=[source.point[0],sample.z+source.head/2,-source.point[1]];
  if(source.banners){assert.equal(sample.banner_design,source.banner_design);assert(s.street_lamps.banners?.instances>0);}
  for(const view of ['third','eye','overhead'])await shot('lamp-standing-'+view,view,target);
  if(args.includes('--controls-help'))controlsHelp=await checkControlsHelp({call,step,shot:(label,view)=>shot(label,view,target),mark},'foot',{languages:true,openCredits:args.includes('--open-credits')});
  if(weatherLamps){
    assert(!shadows,'Source particle lamplight requires the genuine night input');weatherLampPictures=[];
    const checkUmbrella=raw=>{const u=raw.weather_fx.umbrellas,g=raw.weather_fx.umbrella_gpu;assert(u?.current_owner&&!u.error&&g?.ready&&g.current_owner&&g.flushed===g.token,'actual Source umbrella owner/upload not current');assert.equal(g.count,u.count);assert.equal(raw.capture_draw.umbrella_instances,u.count);assert.equal(raw.capture_draw.umbrella_draws,Number(u.count>0));assert(u.capacity>=u.count&&g.capacity===u.capacity);return u;};
    const recoverWeather=async kind=>{
      s=await call({op:'pause_menu',action:'toggle'});assert(s.game.paused);const held={game:s.game,progress:s.progress,time:s.weather_fx.time,...(umbrellas?{rows:s.weather_fx.umbrellas.rows_hash}:{})},generation=s.graphics.generation;await call({op:'gpu_destroy'});
      s=await waitFor(s=>s.ready&&s.graphics.ready&&!s.graphics.initializing&&s.graphics.generation>generation&&s.physics.ready&&s.ground_ready&&s.street_lamps.frame_input_ready&&s.weather_fx.ready&&!s.weather_fx.pending&&(!umbrellas||(s.weather_fx.umbrellas?.current_owner&&s.weather_fx.umbrella_gpu?.current_owner&&s.weather_fx.umbrella_gpu.flushed===s.weather_fx.umbrella_gpu.token)),'same actual weather/umbrella recovery');
      assert.deepEqual({game:s.game,progress:s.progress,time:s.weather_fx.time,...(umbrellas?{rows:s.weather_fx.umbrellas.rows_hash}:{})},held,'GPU recovery changed paused weather/umbrella source');const raw=await shot('weather-'+kind+'-paused-recovered-eye','eye',target);if(umbrellas)checkUmbrella(raw);weatherLampPictures.push(weatherCapture(raw,kind,'eye'));mark('actual-'+kind+'-weather-recovery',last);if(kind==='rain')await call({op:'pause_menu',action:'close'});
    };
    for(const kind of ['rain','snow']){
      s=await selectWeather({call,step,shot:(label,view='eye')=>shot(label,view,target)},kind);
      for(let n=0;n<(kind==='rain'?60:100);n++)s=await step({},60);
      assert(s.progress.weather.conditions[kind]>.9&&s.street_lamps.render.on>.5,'actual night Source weather/lamp inputs');
      for(const view of ['third','eye','overhead']){const current=umbrellas&&kind==='rain'?await call({op:'status'}):null;const focus=current?.weather_fx.umbrellas?.closest?.canopy??target;if(umbrellas&&kind==='rain'){assert(current.weather_fx.umbrellas.closest,'actual current umbrella subject absent');}const raw=await shot('weather-lamp-'+kind+'-'+view,view,focus);assert(raw.weather_fx.particle_lamplight&&raw.street_lamps.render.on>.5);weatherLampPictures.push(weatherCapture(raw,kind,view));if(umbrellas){const u=checkUmbrella(raw);if(kind==='rain')assert(u.count>0,'actual rainy current Crowd has no umbrellas');else assert.equal(u.count,0,'snow alone must not create Source umbrellas');}}
      if(umbrellas&&kind==='rain')await recoverWeather('rain');
    }
    if(!umbrellas)await recoverWeather('snow');
    await stop();assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;console.log('Passed ordinary Source particle lamp views; review '+out);return;
  }
  await call({op:'view',view:'eye'});s=await walk(nearestFrontDoor(await call({op:'status'})),.5);s=await call({op:'interact'});for(let n=0;n<360&&(!s.game.driving||s.game.boarding.play);n++)s=await step({},1);assert(s.game.driving&&!s.game.boarding.play,'ordinary actual Hatch entry');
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
  await call({op:'shutdown'});await Promise.race([done,sleep(15000).then(()=>{throw Error('owned shutdown timeout');})]);assert(!error&&!/panicked|uncaptured GPU error/i.test(log));passed=true;
 }catch(e){error=e;}finally{
  if(child&&!exited){if(confirmed)try{await send({op:'shutdown'},port);}catch{}await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
  assert.equal(hash(read(binary,512*1024*1024)),binaryHash);writeFileSync(join(out,'native.log'),log);if(last)json(join(out,'last.json'),last);json(join(out,'result.json'),{passed:passed&&!error,source,umbrellas,weather_lamps:weatherLampPictures,lamp_contact_exercised:!weatherLamps,profile_scope:weatherLamps?'Actual Source1150 ordinary approach, rain/snow lamp-lit TPV/Eye/overhead and paused weather recovery; contact lifecycle reused separately':source.scope,lamp_shadow_level:lampLevel===undefined?null:Number(lampLevel),ultra_posed_depth_exercised:Number(lampLevel)===3&&!shadows,ultra_appearance_qualified:false,sun_shadows:shadows,noon_source_save_seed:shadows?nightSeed:null,night_source_save_seed:shadows?null:nightSeed,binary,binary_sha256:binaryHash,trace,pictures,controls_help:controlsHelp,mist:mistPictures,driving,fixed_steps:fixed.stats,cleanup_observed:exited,visual_review_required:true,performance_qualified:false,audio_device_qualified:false,audio_output:{qualified:false,reason:'Muted accelerated run: real typed Post mapping/Source contact retained; actual audio output remains a separate checkpoint'},error:error?.stack??null});lease.out();
 }if(error)throw error;console.log('Passed ordinary Source lamp post; review '+out);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){if(process.argv.includes('--self-test'))console.log(JSON.stringify(audit(process.argv.includes('--banners')||process.argv.includes('--weather-lamps')||process.argv.includes('--shadows')||process.argv.some(a=>a.startsWith('--lamp-shadows=')))));else await main();}
