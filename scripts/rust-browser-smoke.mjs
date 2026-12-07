import {observeBus,SOURCE_BUS_START} from './rust-browser-bus-check.mjs';
import {observeMetro} from './rust-browser-metro-check.mjs';
import {observeHelp} from './rust-browser-help-check.mjs';
// Actual browser correctness, not a frame-time benchmark or an XR receipt.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,writeFileSync,statSync} from 'node:fs';
import {createRequire} from 'node:module';
import {resolve,join} from 'node:path';
import {checkIn} from './game-lock.mjs';
import {saveOccupied,observeSourceSaves} from './rust-browser-source-save-check.mjs';
import {observeTouch} from './rust-browser-touch-check.mjs';
import {observeZoom} from './rust-browser-zoom-check.mjs';
import {observeSettings,observeDrivingPost,observeSharpness,observePopulation} from './rust-browser-settings-check.mjs';
import {beginSavedVan,observeVanReturn,beginSavedRoad,observeRoadReturn} from './rust-browser-saved-van-check.mjs';
import {observeTraffic,observePolice,observeFatalRecovery,preflightPeople,approachSourceOriginal} from './rust-browser-traffic-check.mjs';
import {mist,spray,observeWetSpray,umbrellas,observeSourceWorld,sourceWorldStart,preparePrecipitation,observePrecipitation} from './rust-browser-source-world-check.mjs';
import {installXRProbe,observeXR} from './rust-browser-xr-check.mjs';
import {observeNavigation} from './rust-browser-navigation-check.mjs';
import {radioFailureBaseline,radioFailureObserved} from './rust-browser-radio-receipt.mjs';
const root=resolve(import.meta.dirname,'..'),args=process.argv.slice(2);
const helpLanguage=args.find(a=>a.startsWith('--lang='))?.slice(7);assert(!helpLanguage||['en','cs'].includes(helpLanguage),'--lang=en or cs');
assert(args.every(a=>a==='--fatal-check'||a==='--bus'||a==='--metro'||a==='--metro-inspector'||a==='--help-check'||a.startsWith('--lang=')||a==='--loose-life-check'||a==='--traffic'||a==='--navigation'||a==='--police'||a==='--spray'||a==='--precipitation'||a==='--owned-van'||a==='--rapier'||a==='--detailed'||a==='--materials'||a==='--source-world'||a==='--xr'||a==='--webgl2'||a==='--source-saves'||a==='--recovery'||a==='--audio'||a==='--radio'||a==='--context-loss'||a==='--gamepad'||a==='--touch'||a==='--zoom'||a==='--haptics'||a==='--settings'||a==='--sharpness'||a==='--textures'||a==='--population'||/^--(?:assets|port|owned|mist|area|start|stop-bank-cache)=.+$/.test(a)));

assert(!args.includes('--textures')||['--settings','--materials','--source-world'].every(a=>args.includes(a)),'next-start textures use actual Source image/Settings owners');
assert(!args.includes('--sharpness')||['--settings','--materials','--source-world'].every(a=>args.includes(a)),'Sharpness uses actual Source target/Settings owners');
assert(!args.includes('--population')||args.includes('--traffic'),'People and Moving cars use the actual Source City; Quality opens for that owner alone');
assert(!args.includes('--loose-life-check')||args.includes('--traffic')&&args.includes('--recovery')&&!args.includes('--police'),'loose absence recovery extends the existing ordinary traffic/Source-fresh route');
assert(!args.includes('--police')||args.includes('--traffic'),'Police uses the genuine shared traffic profile');
assert(!args.includes('--navigation')||args.includes('--traffic'),'Source directions route on the actual City roads of the traffic profile');
assert(!args.includes('--navigation')||!['--gamepad','--touch','--xr','--haptics'].some(a=>args.includes(a)),'navigation observer uses the bounded ordinary keyboard/pointer route');
assert(!args.includes('--traffic')||['--source-world','--materials','--detailed','--rapier'].every(a=>args.includes(a)),'traffic requires the actual joint Source profile');
assert(!args.includes('--spray')||args.includes('--precipitation'),'spray extends the existing real precipitation route');
assert(!args.includes('--precipitation')||['--source-world','--materials'].every(a=>args.includes(a)),'precipitation requires the actual Source HDR weather consumer');
assert(!args.includes('--owned-van')||!['--gamepad','--touch','--xr','--haptics'].some(a=>args.includes(a)),'saved Van observer uses the bounded ordinary keyboard route; device combinations remain their separate existing checks');
assert(!args.includes('--owned-van')||['--source-world','--materials','--detailed','--rapier'].every(a=>args.includes(a)),'saved Van requires actual joint Source profile');
assert(!args.includes('--rapier')||args.includes('--source-world'),'Rapier authority requires actual streamed Source support');
assert(!args.includes('--detailed')||args.includes('--materials'),'detailed actors require the connected Source material consumer');
assert(!args.includes('--materials')||args.includes('--source-world'),'Source materials require the actual streamed Source profile');
assert(!args.includes('--materials')||!args.includes('--xr'),'off-axis Source material XR remains a required separate consumer');
assert(!args.includes('--context-loss')||args.includes('--webgl2'),'real context-loss check requires WebGL2');
assert(!args.includes('--radio')||['--audio','--source-world'].every(a=>args.includes(a)),'car radio needs the started Source sound graph');
const opt=k=>args.find(a=>a.startsWith('--'+k+'='))?.slice(k.length+3);
assert(!args.includes('--fatal-check')||args.includes('--traffic')&&args.includes('--recovery')&&!args.includes('--police')&&!args.includes('--metro'),'fatal extends the existing real occupied-cycle route');
const metroCheck=args.includes('--metro'),busCheck=args.includes('--bus');
assert(!args.includes('--metro-inspector')||metroCheck,'inspector extends the actual Metro trip');
assert(!metroCheck||['--traffic','--source-saves','--recovery'].every(a=>args.includes(a)),'Metro uses actual Source Crowd/Police/save/recovery owners');
assert(!busCheck||!metroCheck&&['--traffic','--source-saves','--recovery'].every(a=>args.includes(a)),'scheduled Bus uses actual Source passenger/save/recovery owners');
if(busCheck){
 assert(opt('stop-bank-cache'),'scheduled Bus requires the existing versioned --stop-bank-cache qualification mount');
 const bank=resolve(opt('stop-bank-cache'));
 assert.equal(statSync(join(bank,'stop-bank-v2.json')).size,1_603_150,'actual complete Source stop manifest');
 assert.equal(statSync(join(bank,'stop-images-v2.bin')).size,168_768_496,'actual range-only image bank; no eager read');
}
const area=opt('area')||(metroCheck||busCheck?'praha':'ujezd'),linkedStart=opt('start')||(busCheck?SOURCE_BUS_START:metroCheck?'14.40939590476323,50.090805001610875':sourceWorldStart(args,area));
assert(!metroCheck||area==='praha','actual Ujezd catalogue has no Metro entrances');assert(['ujezd','praha'].includes(area),'actual Source browser area');assert(area==='ujezd'||args.includes('--traffic'),'Praha prerequisite uses actual complete Source traffic');
assert(!busCheck||area==='praha','the genuine176 stop qualification uses the Praha Source catalogue');
const mistMode=opt('mist');assert(!mistMode||mistMode==='volume','actual Source mist mode');assert(!mistMode||args.includes('--precipitation'),'volume mist uses the existing real weather route');
const ordinary=opt('owned');assert(!ordinary||['hatch','suv','estate','pickup','taxi','sedan','coupe','bus','minibus'].includes(ordinary),'class requires actual additional prepared model/lifecycle');
assert(!ordinary||!args.includes('--owned-van'),'select one saved road scenario');
assert(!ordinary||['--source-world','--materials','--detailed','--rapier'].every(a=>args.includes(a)),'ordinary road bodies require joint Source profile');
assert(!ordinary||!['--gamepad','--touch','--xr','--haptics'].some(a=>args.includes(a)),'selected road observer uses bounded ordinary keyboard flow');
const assets=resolve(opt('assets')||join(root,'public')),port=Number(opt('port')||8175);
assert(Number.isInteger(port)&&port>0&&port<65536);
const backend=args.includes('--webgl2')?'webgl2':'webgpu';
const out=join(root,'docs/evidence/rust-browser-smoke',Date.now()+'-'+process.pid);mkdirSync(out,{recursive:true});
const result={passed:false,backend,correctness_only:true,performance_qualified:false,audio_qualified:false,source_saves_connected:false,visual_review_required:true,errors:[],trace:[]};
const pinned=['rust/browser/pkg/sop_web_bg.wasm','rust/browser/pkg/sop_web.js','rust/browser/host.mjs','rust/browser/fixed-steps.mjs','rust/browser/keyboard-help.mjs','scripts/rust-browser-help-check.mjs','rust/browser/audio.mjs','rust/browser/radio.mjs','rust/browser/touch.mjs','rust/browser/xr.mjs','rust/browser/haptics.mjs','rust/browser/haptic-feedback.mjs','rust/browser/index.html','scripts/rust-browser-smoke.mjs','scripts/rust-browser-source-save-check.mjs'];
if(busCheck)pinned.push('scripts/rust-browser-bus-check.mjs','rust/browser/bus.mjs','rust/crates/sop-web/src/host/bus.rs','rust/crates/sop-web/src/scheduled_bus.rs','rust/crates/sop-web/src/source/buses.rs');
if(metroCheck)pinned.push('scripts/rust-browser-metro-check.mjs','rust/browser/metro.mjs','rust/crates/sop-web/src/metro.rs','rust/crates/sop-web/src/metro/network.rs','rust/crates/sop-web/src/source/metro.rs','rust/crates/sop-web/src/host/metro.rs','rust/crates/sop-world/src/metro_network.rs','rust/crates/sop-native/src/native_metro_trip.rs','rust/crates/sop-native/src/native_inspector.rs','rust/crates/sop-render/src/metro_markers.rs','rust/crates/sop-render/src/metro_ride.rs');
if(args.includes('--fatal-check'))pinned.push('rust/crates/sop-web/src/recovery.rs','rust/crates/sop-web/src/source/recovery.rs','rust/crates/sop-native/src/recovery.rs','rust/crates/sop-native/src/native_onfoot_arrival.rs');
if(args.includes('--loose-life-check'))pinned.push('rust/crates/sop-web/src/traffic/life.rs','rust/crates/sop-web/src/detailed.rs','rust/crates/sop-app/src/road/native_motion_loose_life.rs','rust/crates/sop-app/src/road/native_player_retirement.rs');
if(args.includes('--traffic'))pinned.push('scripts/rust-browser-traffic-check.mjs','rust/crates/sop-web/src/traffic.rs','rust/crates/sop-web/src/traffic/take.rs','rust/crates/sop-web/src/traffic/step.rs','rust/crates/sop-web/src/traffic/prepare.rs','rust/crates/sop-web/src/traffic/assets.rs','rust/crates/sop-web/src/traffic/picture.rs','rust/crates/sop-web/src/traffic/roads.rs','rust/crates/sop-web/src/traffic/ridden.rs','rust/crates/sop-web/src/source/grounds.rs','rust/crates/sop-native/src/native_traffic.rs','rust/crates/sop-native/src/native_traffic_take.rs','rust/crates/sop-native/src/native_crowd.rs');
if(args.includes('--source-world'))pinned.push('scripts/rust-browser-source-world-check.mjs','scripts/rust-driving-controls.mjs','scripts/rust-driving-recovery.mjs');
if(args.includes('--navigation'))pinned.push('scripts/rust-browser-navigation-check.mjs','rust/crates/sop-web/src/directions.rs','rust/crates/sop-web/src/minimap.rs','rust/crates/sop-web/src/traffic/roads/police_navigation.rs','rust/crates/sop-native/src/native_satnav.rs','rust/crates/sop-native/src/native_mission_route.rs','rust/crates/sop-native/src/native_mission_walk.rs','rust/crates/sop-native/src/native_navigation_line.rs','rust/crates/sop-native/src/native_minimap.rs','rust/crates/sop-native/src/native_lane_assist.rs','rust/crates/sop-core/src/satnav.rs','rust/crates/sop-core/src/indicators.rs','rust/crates/sop-core/src/lane_assist.rs','rust/crates/sop-render/src/navigation_route.rs','rust/crates/sop-render/src/navigation_indicators.rs','rust/crates/sop-render/src/navigation_indicators.wgsl','rust/shaders/navigation_route.wgsl','src/prague.json','rust/crates/sop-web/src/place_search.rs','rust/crates/sop-native/src/native_map_search/data.rs','rust/crates/sop-native/src/native_map_search.rs','src/dev.ts');
if(args.includes('--population'))pinned.push('rust/crates/sop-web/src/traffic/population.rs','rust/crates/sop-web/src/traffic/boot.rs','rust/crates/sop-web/src/traffic/people.rs','rust/crates/sop-app/src/settings/population.rs','rust/crates/sop-core/src/crowd/population.rs');
if(args.includes('--textures'))pinned.push('rust/crates/sop-render/src/texture_resolution.rs','rust/crates/sop-web/src/textures.rs');
if(args.includes('--sharpness'))pinned.push('rust/crates/sop-render/src/render_resolution.rs','rust/crates/sop-render/src/render_resolution/credit.rs','rust/crates/sop-web/src/resolution.rs','rust/crates/sop-web/Cargo.toml');
if(args.includes('--materials'))pinned.push('rust/crates/sop-render/src/source_post.rs','rust/crates/sop-render/src/source_post/frame.rs','rust/shaders/source_post.wgsl','rust/crates/sop-web/src/gpu.rs','rust/crates/sop-web/src/post.rs','rust/crates/sop-web/src/settings.rs','scripts/rust-browser-settings-check.mjs');
if(args.includes('--precipitation'))pinned.push('scripts/rust-browser-source-world-check.mjs','rust/crates/sop-app/src/precipitation_cover.rs','rust/crates/sop-render/src/precipitation.rs','rust/shaders/precipitation.wgsl','rust/crates/sop-web/src/weather.rs','rust/crates/sop-web/src/roof.rs','rust/crates/sop-web/src/source/roofs.rs','src/spray.ts','rust/crates/sop-world/src/spray.rs','rust/crates/sop-render/src/spray.rs','rust/crates/sop-render/src/spray.wgsl','rust/crates/sop-web/src/spray.rs','rust/crates/sop-web/src/mist.rs','rust/crates/sop-render/src/source_viewpoint.rs','rust/crates/sop-render/src/mist_sheets.rs','rust/shaders/mist_sheets.wgsl');
if(mistMode)pinned.push('src/localmist.ts','src/webgpu/localmist.ts','rust/crates/sop-world/src/local_mist.rs','rust/crates/sop-world/src/bounded/weather_projection.rs','rust/crates/sop-render/src/local_mist.rs','rust/shaders/local_mist.wgsl','rust/crates/sop-web/src/mist_volume.rs','rust/crates/sop-web/src/source/weather_grounds.rs','rust/crates/sop-web/src/source/job.rs');
if(args.includes('--owned-van')||ordinary)pinned.push('scripts/rust-browser-saved-van-check.mjs','scripts/rust-sedan-smoke.mjs','rust/assets/near-traffic-v1.json','rust/assets/near-traffic-v1.bin.gz','rust/crates/sop-app/src/road/native_player_vehicle.rs','rust/crates/sop-app/src/road/native_player_cabin.rs','rust/crates/sop-app/src/road/native_motion.rs','rust/crates/sop-app/src/persistence/four_wheel.rs','rust/crates/sop-web/src/van.rs','rust/crates/sop-web/src/session.rs','rust/crates/sop-render/src/road_pose.rs','rust/crates/sop-render/src/capabilities.rs','rust/crates/sop-render/src/lib.rs','rust/crates/sop-render/src/city_cars/near.rs');
if(args.includes('--audio'))pinned.push('public/audio/bump-door.m4a','public/audio/footfalls.wav',...['crash-car-1','crash-car-2','crash-car-3','crash-mid','crash-heavy','crash-metal','crash-plastic','bump-1','bump-2','bump-3','body-1','body-2'].map(n=>'public/audio/'+n+'.m4a'),'rust/crates/sop-web/src/audio.rs','rust/crates/sop-web/src/foreground_audio.rs','rust/crates/sop-web/src/foreground_audio/crash.rs','rust/crates/sop-web/src/foreground_audio/recordings.rs','rust/crates/sop-native/src/audio/foreground.rs','rust/crates/sop-native/src/audio/crash/control.rs','rust/crates/sop-native/src/audio/crash/dsp.rs','rust/crates/sop-native/src/audio/crash/recipe.rs','rust/crates/sop-world/src/sound_surface/tyre.rs',
 ...['crowd','crowd2','traffic','night','blackbird','garden','morning'].map(n=>'public/audio/amb-'+n+'.m4a'),'rust/crates/sop-web/src/world_audio.rs','rust/crates/sop-web/src/settings.rs','rust/crates/sop-web/src/foreground_audio/mixer.rs','rust/crates/sop-native/src/audio/weather.rs','rust/crates/sop-native/src/audio/mixer/queue.rs',
 'rust/crates/sop-native/src/audio/ambience/targets.rs','rust/crates/sop-world/src/ambience_spatial.rs','rust/crates/sop-app/src/sound_settings.rs',
 'rust/crates/sop-app/src/weather_settings.rs','rust/crates/sop-core/src/weather.rs','rust/crates/sop-web/src/session.rs');
if(args.includes('--audio'))pinned.push('rust/crates/sop-web/src/foreground_audio/horns.rs','rust/crates/sop-web/src/foreground_audio/player_horn.rs','rust/crates/sop-native/src/audio/horn.rs','rust/crates/sop-native/src/audio/oneshot/filter.rs','rust/crates/sop-native/src/audio/wave.rs','rust/crates/sop-app/src/gamepad.rs');
if(args.includes('--audio')&&args.includes('--traffic'))pinned.push('rust/crates/sop-web/src/traffic_audio.rs','rust/crates/sop-native/src/audio/passing.rs','rust/crates/sop-native/src/audio/wave.rs',
 'rust/crates/sop-web/src/foreground_audio/horns.rs','rust/crates/sop-native/src/audio/honk.rs','rust/crates/sop-native/src/audio/toot.rs','rust/crates/sop-native/src/audio/horn.rs','rust/crates/sop-native/src/audio/oneshot/filter.rs');
if(['sedan','coupe'].includes(ordinary))pinned.push('rust/assets/formed-road-v1.json','rust/assets/formed-'+ordinary+'-v1.bin.gz','rust/crates/sop-web/src/formed.rs','rust/crates/sop-world/src/models/formed_'+ordinary+'.rs');
if(['bus','minibus'].includes(ordinary))pinned.push('rust/assets/bus-service-v1.json','rust/assets/bus-service-v1.bin.gz','public/car-drivers.glb','rust/crates/sop-web/src/owned_bus.rs','rust/crates/sop-world/src/models/bus_service.rs','rust/crates/sop-render/src/bus_service.rs','rust/crates/sop-render/src/bus_service.wgsl','rust/crates/sop-render/src/city_cars.rs','rust/crates/sop-render/src/city_cars/near.rs','rust/crates/sop-web/src/source.rs');
if(args.includes('--radio'))pinned.push('rust/browser/radio-settings.mjs','rust/crates/sop-web/src/radio.rs','rust/crates/sop-app/src/sound/radio.rs','rust/crates/sop-app/src/persistence/radio_preferences.rs','rust/crates/sop-native/src/saves/radio.rs','rust/crates/sop-web/src/settings.rs');
const hash=b=>createHash('sha256').update(b).digest('hex');
result.inputs=Object.fromEntries(pinned.map(p=>{const b=readFileSync(join(root,p));return[p,{bytes:b.length,sha256:hash(b)}];}));
// The Source world's footfall density, served from the asset root.
if(args.includes('--audio')&&args.includes('--source-world'))for(const p of ['data/'+area+'_now/footfall.json','data/'+area+'_now/footfall.png']){const b=readFileSync(join(assets,p));result.inputs['assets:'+p]={bytes:b.length,sha256:hash(b)};}
const sleep=ms=>new Promise(r=>setTimeout(r,ms));let slot,server,browser;
// Foreground audio on REAL animation frames (the audio clock is the page's
// running context; scripted step bursts defer engine control by design).
const both=page=>page.evaluate(()=>({s:__rust.status(),a:__rust.audioStatus(),h:__rust.hapticsStatus()}));
async function observeEngine(page,record){
 const b=await both(page);await page.evaluate(()=>__rust.resume());
 // The preceding route/weather witness may end stationary. Build the actual
 // moving engine witness through ordinary input, never a velocity/pose write.
 if(Math.hypot(b.s.game.car.vx,b.s.game.car.vy)<1){
  let moving=b.s;await page.keyboard.down('ArrowUp');
  try{for(let n=0;n<60&&Math.hypot(moving.game.car.vx,moving.game.car.vy)<1;n++){await page.waitForTimeout(50);moving=await page.evaluate(()=>__rust.status());}}
  finally{await page.keyboard.up('ArrowUp');}
  record('engine-ordinary-moving-precondition',moving);
  assert(Math.hypot(moving.game.car.vx,moving.game.car.vy)>=1,'ordinary engine witness could not move the actual car');
 }
 await page.waitForTimeout(700);
 const l=await both(page);await page.evaluate(()=>__rust.step(1));record('engine-real-frames',l.s);
 const s=l.s.audio.synth,f=s.foreground;assert(l.s.game.driving&&f.actor,'engine check needs the occupied car');
 assert(f.submissions>b.s.audio.synth.foreground.submissions&&/^Queued/.test(f.last),'one Sound.update per real frame: '+f.last);
 assert(f.actor.speed>0&&f.drive.rpm>0,'drivetrain readback from actual speed');
 assert(s.blocks>b.s.audio.synth.blocks&&l.a.foreground.blocks>b.a.foreground.blocks,'Rust engine/tyre/crash blocks did not reach Web Audio');
 for(const k of ['queue_full','voice_full','invalid','unsupported'])assert.equal(f.stats[k],0,'foreground '+k);
 assert(s.retained_bytes<=s.cpu_charge&&s.cpu_charge===s.invoice,'synth storage must be prepaid from the Source cache');
 assert(l.a.foreground.blocks_in_flight<=8&&l.a.foreground.pool<=8&&!l.a.error,JSON.stringify(l.a.foreground));
 // Source surfaceT/surfaceUnder at the occupied car from the resident tiles'
 // own street receipts (shared TyreLatch), refreshed on real frames. Three
 // states: a known material (Source has no empty result: off-street is
 // pavement), a typed error, or unknown. After a query, unknown without an
 // error arises only when the shared latch forgets its value because the
 // resident street receipts changed (revision). It then waits for its next
 // 0.2 s query, and Sound.update carries no material (never asphalt). Wait
 // on real frames, bounded, for that query; unknown is never a material.
 let t=l.s.audio.tyre,unknown=null;
 assert(t&&t.source==='tile_street_receipts'&&t.queries>(b.s.audio.tyre?.queries??0),'Source tyre material did not refresh on real frames: '+JSON.stringify(t));
 assert.equal(t.error,null,'Source tyre material query failed: '+JSON.stringify(t));
 if(t.surface===null){
  assert(t.revision!==null&&t.tiles>0&&t.refresh_in>=0&&t.refresh_in<=0.2,'unknown tyre material is not a receipt-change forget awaiting its query: '+JSON.stringify(t));
  assert.equal(f.last,'Queued { tyres_ready: false }','unknown tyre material must reach Sound.update as no material');
  unknown={tyre:t,last:f.last};let a;
  await page.evaluate(()=>__rust.resume());
  for(let n=0;n<40&&!(t.surface&&t.queries>unknown.tyre.queries);n++){
   await page.waitForTimeout(50);a=await page.evaluate(()=>__rust.status().audio);t=a.tyre;
   assert.equal(t.error,null,'Source tyre material query failed after a receipt change: '+JSON.stringify({unknown,now:t}));
  }
  assert(t.surface&&t.queries>unknown.tyre.queries,'tyre material stayed unknown for 2 s of real frames after a receipt change: '+JSON.stringify({unknown,now:t}));
  assert.equal(a.synth.foreground.last,'Queued { tyres_ready: true }','Sound.update must carry the resolved Source material');
 }else assert.equal(f.last,'Queued { tyres_ready: true }','Sound.update must carry the Source material');
 assert(['asphalt','setts','pavers','pavement'].includes(t.surface)&&t.tiles>0,'tyre material must come from resident street receipts: '+JSON.stringify(t));
 // A real keyboard handbrake turn on real frames: the actual lateral slip
 // drives the Source squeal, delivered as PCM on the tyre channel.
 const sb=await both(page);let slip=0,during=t;
 // The preceding fixed-step snapshot cancelled animation frames. Resume the
 // real frame loop before ordinary keys can produce the handbrake turn.
 await page.evaluate(()=>__rust.resume());
 await page.keyboard.down('ArrowUp');await page.waitForTimeout(1500);await page.keyboard.down('ArrowLeft');await page.keyboard.down('Space');
 for(let n=0;n<12;n++){await page.waitForTimeout(100);const a=await page.evaluate(()=>__rust.status().audio);slip=Math.max(slip,a.synth.foreground.actor?.slip||0);if(a.tyre.surface)during=a.tyre;}
 for(const k of ['Space','ArrowLeft','ArrowUp'])await page.keyboard.up(k);await page.waitForTimeout(300);
 const sl=await both(page);await page.evaluate(()=>__rust.step(1));record('tyre-slide-real-frames',sl.s);
 const squealObserved=slip>2.5;
 // Physical heavy vehicles can stop before developing 2.5 m/s lateral slip.
 // Their real subthreshold turn must stay quiet; it cannot qualify positive
 // squeal delivery. Require PCM when this actual manoeuvre crosses the rule.
 if(squealObserved)assert(sl.a.foreground.tyreBlocks>sb.a.foreground.tyreBlocks&&sl.a.foreground.tyrePeak>0,'Source squeal PCM did not reach the tyre channel: '+JSON.stringify(sl.a.foreground));
 else assert.equal(sl.a.foreground.tyreBlocks,sb.a.foreground.tyreBlocks,'subthreshold turn produced squeal PCM');
 assert(sl.s.audio.tyre.queries>t.queries,'surfaceT kept refreshing while sliding');
 return {weather:l.s.weather.kind,wet:l.s.progress.weather.conditions.wet,phase:'after_source_route_and_requested_wet_witness',kind:f.actor.kind,vmax:f.actor.vmax,speed:f.actor.speed,rpm:f.drive.rpm,gear:f.drive.gear,submissions:f.submissions-b.s.audio.synth.foreground.submissions,deferred:f.deferred,
  blocks:l.a.foreground.blocks-b.a.foreground.blocks,underruns:l.a.foreground.underruns,render_avg_ms:l.a.foreground.renderAvgMs,render_max_ms:l.a.foreground.renderMax,
  cpu_charge:s.cpu_charge,crash_recordings:l.a.crash,tyre:{material:t,unknown_before_material:unknown,during_slide:during,after:sl.s.audio.tyre,max_slip:slip,
   squeal_blocks:sl.a.foreground.tyreBlocks-sb.a.foreground.tyreBlocks,tyre_peak:sl.a.foreground.tyrePeak,positive_squeal_qualified:squealObserved}};
}
// The player's own horn on REAL frames (Source main.ts honk: Q held ->
// Sound.horn with the actual controlled body's kind): the same native horn.rs
// Control and DSP, mono into horns channels 8/9 beside the traffic toots. A
// bicycle rings once per press; the bell is checked only when the controlled
// body actually is a Bike, otherwise recorded as not available.
async function observeHorn(page,record){
 // Finish the deliberate tyre manoeuvre before sounding the stationary horn.
 // Otherwise its real-frame coast can hit a wall during this unrelated check.
 await page.evaluate(()=>__rust.resume());await page.keyboard.down('Space');let stopped;
 try{for(let n=0;n<120;n++){await page.waitForTimeout(100);stopped=await page.evaluate(()=>__rust.status());if(Math.hypot(stopped.game.car.vx,stopped.game.car.vy)<.25)break;}}
 finally{await page.keyboard.up('Space');}
 record('player-horn-ordinary-braked',stopped);
 assert(Math.hypot(stopped.game.car.vx,stopped.game.car.vy)<.25,'ordinary handbrake did not stop the actual car before horn sampling');
 // Source's existing device adapter rate-limits feedback to120ms.
 await page.evaluate(()=>__rust.resume());await page.waitForTimeout(150);
 const b=await both(page);
 await page.keyboard.down('KeyQ');await page.waitForTimeout(500);const d=await both(page);
 await page.keyboard.up('KeyQ');await page.waitForTimeout(400);const u=await both(page);
 const p0=b.s.audio.player_horn,pd=d.s.audio.player_horn,pu=u.s.audio.player_horn,v0=b.s.audio.synth.player_horn,vd=d.s.audio.synth.player_horn,vu=u.s.audio.synth.player_horn;
 assert(d.s.game.driving&&pd.ready,'horn check needs the occupied vehicle and the prepared synth: '+JSON.stringify(pd));
 const bell=pd.kind==='Bike';
 assert(pd.held&&pd.presses===p0.presses+1&&pd.last===`Queued { bell: ${bell} }`,'ordinary Q press did not reach the Source horn: '+JSON.stringify({before:p0,down:pd}));
 assert.equal(d.s.horn_gameplay.presses,b.s.horn_gameplay.presses+1,'same ordinary Q gameplay press');
 assert(d.s.horn_gameplay.pulses>b.s.horn_gameplay.pulses,'accepted Source tail did not advance held horn');
 if(b.h.on&&b.h.playing)assert(d.h.events>b.h.events,'ordinary Q press did not reach existing haptic tick adapter');
 assert(!pu.held&&pu.releases===pd.releases+1&&pu.last==='Queued { bell: false }','ordinary Q release did not release the Source horn: '+JSON.stringify(pu));
 assert.equal(vu.calls,v0.calls+2,'one Horn.set per Q edge');
 assert(vd.dsp_frames>v0.dsp_frames&&vd.sounding_frames>v0.sounding_frames&&vd.peak>0,'player horn DSP must sound on the synth clock: '+JSON.stringify({before:v0,down:vd}));
 assert(d.a.foreground.hornBlocks>b.a.foreground.hornBlocks&&d.a.foreground.hornPeak>0,'player horn PCM must reach the horns bus: '+JSON.stringify(d.a.foreground));
 for(const k of ['queue_full','bell_full'])assert.equal(vu.stats[k],0,'player horn '+k);
 assert.equal(vu.retained_bytes,vu.bound_bytes,'player horn retained storage equals its static invoice');
 // Muted: Source Sound.horn only releases; a press starts nothing.
 await page.keyboard.press('KeyM');await page.keyboard.down('KeyQ');await page.waitForTimeout(150);const m=await both(page);await page.keyboard.up('KeyQ');await page.keyboard.press('KeyM');
 assert(!m.a.on&&m.s.audio.player_horn.last==='Unchanged','muted Q must not start the horn: '+JSON.stringify(m.s.audio.player_horn));
 assert(m.s.horn_gameplay.pulses>u.s.horn_gameplay.pulses&&m.s.horn_gameplay.held,'muting sound removed horn gameplay');
 const after=await page.evaluate(()=>__rust.step(1));record('player-horn-real-frames',after);
 assert(!after.audio.player_horn.held,'horn still held after release');
 assert(!after.horn_gameplay.held,'gameplay horn still held after release');
 return {weather:d.s.weather.kind,wet:d.s.progress.weather.conditions.wet,phase:'after_source_route_and_requested_wet_witness',kind:pd.kind,bell:bell?'rung':'not available: controlled body is '+pd.kind,presses:pu.presses-p0.presses,releases:pu.releases-p0.releases,
  sounding_frames:vd.sounding_frames-v0.sounding_frames,peak:vd.peak,page:{blocks:d.a.foreground.hornBlocks-b.a.foreground.hornBlocks,peak:d.a.foreground.hornPeak},
  retained_bytes:vu.retained_bytes,muted_last:m.s.audio.player_horn.last};
}
async function observeFeet(page,record){
 await page.evaluate(async ()=>{__rust.pause(false);__rust.view('eye');await __rust.step(1);});
 const b=await both(page);await page.evaluate(()=>__rust.resume());
 await page.keyboard.down('KeyW');await page.waitForTimeout(900);await page.keyboard.press('Space');await page.waitForTimeout(900);await page.keyboard.up('KeyW');await page.waitForTimeout(250);
 const l=await both(page);await page.evaluate(()=>__rust.step(1));record('eye-walk-real-frames',l.s);
 const feet=l.s.audio.feet,added=feet.calls-b.s.audio.feet.calls;
 assert(l.s.first_person.contacts>b.s.first_person.contacts&&added>0,'actual eye-view gait contacts did not reach footfalls');
 const recent=feet.recent.slice(-Math.min(added,feet.recent.length));
 // Refusals are only real Source reasons (missing receipt/shelter/exposure), never malformed input.
 assert(recent.every(r=>r.delivery!=='Invalid'&&(r.delivery!=='MissingFooting'||r.world_error)),JSON.stringify(recent));
 const played=recent.filter(r=>r.delivery==='recipe').length;assert(played>0&&l.a.played>b.a.played,'no footfall recipe reached Web Audio: '+JSON.stringify(recent.slice(-4)));
 // Muted: the gait still advances; no footfall call (native audio_clock.on()).
 await page.keyboard.press('KeyM');const m=await both(page);await page.evaluate(()=>__rust.resume());
 await page.keyboard.down('KeyW');await page.waitForTimeout(700);await page.keyboard.up('KeyW');
 const mu=await both(page);await page.evaluate(()=>__rust.step(1));
 assert(mu.s.first_person.contacts>m.s.first_person.contacts&&mu.s.audio.feet.calls===m.s.audio.feet.calls&&mu.a.voices===0,'muted gait must advance without footfall calls');
 await page.keyboard.press('KeyM');await page.evaluate(async ()=>{__rust.view('third');await __rust.step(1);});
 return {contacts:l.s.first_person.contacts-b.s.first_person.contacts,calls:added,recipes:played,landings:recent.filter(r=>r.kind==='land').length,
  footing:[...new Set(recent.map(r=>r.footing||r.world_error))],shelter:feet.shelter,shelter_error:feet.shelter_error,muted_contacts:mu.s.first_person.contacts-m.s.first_person.contacts};
}
// Source world/weather audio and Settings > Sound on REAL frames: the city
// Ambience inputs/targets from the resident tiles and the Source clock, the
// seven recorded loops the page plays, WeatherSound from the live Weather,
// the paid ledger, the stored mix/ANC/sound rows and the pause hold.
async function observeWorld(page,record){
 await page.evaluate(()=>{__rust.pause(false);__rust.resume();});
 await page.waitForFunction(()=>{const a=__rust.audioStatus().world,s=__rust.status().audio.world;return a.loops===7&&s.density.ready&&s.attached||a.error||a.refused||a.density.error||s.density.error;},null,{timeout:60000});
 const b=await both(page);
 assert(b.a.world.loops===7&&!b.a.world.error&&!b.a.world.refused,'Source ambience loops: '+JSON.stringify(b.a.world));
 assert.deepEqual(b.a.world.frames,[2205000,1764000,1984500,2205000,2646000,1124550,1984500],'decoded loops must be the qualified Source lengths');
 assert.equal(b.a.world.decoded_bytes,111308400);
 await page.waitForTimeout(1500);
 const l=await both(page);await page.evaluate(()=>__rust.step(1));record('world-real-frames',l.s);
 const w=l.s.audio.world,f=w.last_frame,p=l.s.progress;
 assert(w.calls>b.s.audio.world.calls&&w.last_submission==='Queued'&&!w.input_error,'Ambience update per real frame: '+JSON.stringify(w));
 assert(w.queries>0&&w.cached&&f&&f.busy>=0&&f.busy<=1&&f.aloft===0&&f.season,'Source busyT inputs: '+JSON.stringify(w));
 // Ujezd holds no motorway/trunk/primary/secondary street: Source roadNoise is 0.
 assert.equal(f.road,0);
 assert(Math.abs(f.hour-(p.clock%86400)/3600)<.01&&f.rain===p.weather.conditions.rain&&f.snow===p.weather.conditions.snow,'Ambience uses the Source clock and Weather');
 assert(l.a.world.applied>b.a.world.applied&&l.a.world.sequence===w.sequence,'page applied the latest Rust targets');
 const loud=w.targets.gains.reduce((a,v)=>a+v,0);assert(loud>0&&l.a.world.gains.reduce((a,v)=>a+v,0)>0,'city loops must move toward non-silent Source targets');
 // WeatherSound from the live Weather (still the start's Source fixed Clear here).
 const ws=l.s.audio.synth.weather;assert(ws.submissions>b.s.audio.synth.weather.submissions&&/^Queued/.test(ws.last)&&!l.s.audio.weather.input_error,'WeatherSound per real frame: '+JSON.stringify(ws));
 for(const k of ['queue_full','thunder_full','invalid'])assert.equal(ws.stats[k],0,'weather '+k);
 const clear=p.weather.conditions.rain===0&&p.weather.conditions.snow===0;
 if(clear)assert.equal(l.a.foreground.weatherPeak,0,'clear Weather must leave the weather bus silent');else assert(l.a.foreground.weatherPeak>0);
 // One permanent synth loan plus the paid density.
 const s=l.s.audio.synth;assert(s.retained_bytes<=s.cpu_charge&&s.cpu_charge===s.invoice);
 if(args.includes('--traffic')){
  assert.equal(w.density.owner,'SourceJob');assert.equal(w.density.cpu_charge,0,'borrowed Footfall must not be double-debited to audio');
  assert(w.density.owner_cpu_charge>=w.density.retained_bytes&&w.density.owner_cpu_charge===l.s.streaming.footfall.owner.cpu_bytes,'the shared raster must retain its actual SourceJob credit');
 }else assert(w.density.cpu_charge>=w.density.retained_bytes);
 assert.equal(l.s.audio.ledger.total,s.cpu_charge+w.density.cpu_charge,JSON.stringify(l.s.audio.ledger));
 // Source passing traffic (with --traffic) on real frames: every actual
 // Traffic agent and nothing else (no detached loose car), known only after
 // the genuine constructors; the nearest four within 60 m rendered by the
 // shared passing DSP into the traffic bus; bikes silent; mute holds it.
 let traffic=null,horns=null;
 if(args.includes('--traffic')){
  const tb=await both(page);await page.waitForTimeout(1000);
  let tl;for(let n=0;n<10;n++){tl=await both(page);if(tl.s.audio.traffic.sources===tl.s.streaming.traffic?.actors.length)break;await page.waitForTimeout(50);}
  record('traffic-audio-real-frames',tl.s);
  const t=tl.s.audio.traffic,v=tl.s.audio.synth.traffic,c=tl.s.streaming.traffic;
  assert(c?.runtime.initial_complete&&t.known&&t.calls>tb.s.audio.traffic.calls&&/^Submitted\(Queued/.test(t.last),'passing traffic per real frame: '+JSON.stringify(t));
  assert.equal(t.sources,c.actors.length,'passing traffic hears every actual Traffic agent and nothing else');
  const k=t.kinds;assert.equal(k.car+k.electric+k.heavy+k.moto+k.bike,t.sources);
  assert.equal(k.bike,c.actors.filter(a=>/Bike/.test(a.two_wheel||'')).length,'Bike kind from the actual body');
  assert(v.submissions>tb.s.audio.synth.traffic.submissions&&v.dsp_frames>tb.s.audio.synth.traffic.dsp_frames,'passing DSP must run on the synth clock: '+JSON.stringify(v));
  for(const key of ['queue_full','invalid','incomplete'])assert.equal(v.stats[key],0,'passing '+key);
  assert(t.invalid===0&&t.scratch_bytes>0&&tl.s.audio.synth.traffic_scratch_bytes===t.scratch_bytes,JSON.stringify(t));
  const heard=t.max_heard>0;
  if(heard)assert(v.peak>0&&v.sounding_frames>0&&tl.a.foreground.trafficPeak>0&&tl.a.foreground.trafficBlocks>0,'heard cars must reach the traffic bus: '+JSON.stringify({v,page:tl.a.foreground}));
  // Source traffic horns and bicycle bells: consumed once per ACCEPTED step
  // (not per render frame) by the shared native honk policy with the paid
  // origin index; every observed honk has exactly one receipt; admitted toots
  // render on channels 8/9 into the horns bus. A natural honk is not forced:
  // none is recorded as `silent_because_no_natural_honk`.
  const hb=tl.s.audio.horns,hs=await page.evaluate(()=>__rust.step(30)),hp=await page.evaluate(()=>__rust.audioStatus());
  const h=hs.audio.horns,hv=hs.audio.synth.horns,ht=h.honks.total;
  assert(h.steps>hb.steps&&h.last==='Delivered'&&h.index_bytes===h.index_bound&&hs.audio.synth.honk_index_bytes===h.index_bytes,'horns consume accepted steps on the synth: '+JSON.stringify(h));
  assert(h.stamp&&(!hb.stamp||h.stamp[0]>hb.stamp[0]||h.stamp[1]>hb.stamp[1]),'stamp advances with the actual City epoch/step sequence: '+JSON.stringify({before:hb.stamp,after:h.stamp}));
  assert.equal(h.honks.refused_steps,0,'actual steps stay within the native origin/event bounds');
  assert.equal(ht.observed,ht.queued+ht.inactive+ht.out_of_range+ht.unsupported+ht.missing_origin+ht.full+ht.invalid+ht.no_device,'every observed honk has exactly one receipt: '+JSON.stringify(ht));
  for(const key of ['queue_full','invalid'])assert.equal(hv.stats[key],0,'toot '+key);
  assert.equal(hv.retained_bytes,hv.bound_bytes,'toot retained storage equals its static invoice');
  if(hv.sounding_frames>0)assert(hp.foreground.hornPeak>0&&hp.foreground.hornBlocks>0,'rendered toots must reach the horns bus: '+JSON.stringify({hv,page:hp.foreground}));
  horns={steps:h.steps-hb.steps,honks:ht,duplicate_steps:h.honks.duplicate_steps,admitted:hv.stats.admitted,tails_full:hv.stats.tails_full,peak:hv.peak,
   page:{blocks:hp.foreground.hornBlocks,peak:hp.foreground.hornPeak},retained_bytes:hv.retained_bytes,index_bytes:h.index_bytes,silent_because_no_natural_honk:ht.observed===0};
  await page.keyboard.press('m');const m=await page.evaluate(()=>__rust.step(2));
  assert.equal(m.audio.traffic.last,'Submitted(Held)','muted passing traffic must hold');
  await page.keyboard.press('m');assert((await page.evaluate(()=>__rust.audioStatus())).on);
  traffic={sources:t.sources,kinds:k,nearest_m:t.nearest_m,max_heard:t.max_heard,silent_because_far:!heard,submissions:v.submissions-tb.s.audio.synth.traffic.submissions,
   deferred:v.deferred,peak:v.peak,page:{blocks:tl.a.foreground.trafficBlocks,peak:tl.a.foreground.trafficPeak},retained_bytes:v.retained_bytes,scratch_bytes:t.scratch_bytes,horns};
 }
 // Settings > Sound: keyboard rows, pointer chips, stored Source keys.
 await page.evaluate(()=>__rust.pause(true));let st=await page.evaluate(()=>__rust.settings.open());
 st=await page.evaluate(()=>__rust.settings.page('sound'));
 assert.equal(st.items.page,'Sound');assert.equal(st.items.rows.length,12);assert.equal(await page.evaluate(()=>localStorage.getItem('settingsTab')),'sound');
 assert.equal(st.items.status,'SOUND OUTPUT READY');const radioOwner=(await page.evaluate(()=>__rust.status().radio)).owner==='installed';
 assert.equal(st.items.rows[1].editable,radioOwner,'Car radio is editable exactly while the radio owner exists');assert.equal(!!st.items.rows[1].note,!radioOwner);
 assert(await page.locator('#settings-sound').isVisible()&&await page.locator('#settings-tab-sound').getAttribute('aria-selected')==='true');
 // Traffic around you is fed only by an actual passing update (installed);
 // otherwise unavailable with its note. Horns/sirens and trams have no
 // browser producer. Muted is the stored sound/mix, not a missing producer.
 const tr=st.sound.traffic,fed=st.sound.supports.fed;
 assert.equal(tr.producer==='installed',/^Submitted\(/.test(tr.last),JSON.stringify(tr));
 assert.equal(fed[2],tr.producer==='installed');assert.equal(!st.items.rows[5].note,fed[2],'Traffic note follows the actual passing producer');
 if(args.includes('--traffic'))assert.equal(tr.producer,'installed','the passing voices feed Traffic around you: '+JSON.stringify(tr));
 // Horns and sirens is never complete here (no siren voice): the group stays
 // unfed; its note names exactly the parts that play (your horn/bell, traffic
 // horns and bells) while either is installed.
 const hn=st.sound.horns,partial=/PLAY HERE - NO (?:TRAFFIC HORNS OR )?SIRENS YET$/.test(st.items.rows[6].note||'');
 assert(!fed[4]&&st.items.rows[7].note,'Trams remain a separate required producer');
 if(args.includes('--traffic')){assert(fed[3]&&hn.producer==='installed'&&hn.sirens==='installed'&&!st.items.rows[6].note,'same installed Source siren bank');}else{
 assert.equal(hn.sirens,'required');assert.equal(hn.producer==='partial',hn.horns_and_bells==='installed'||hn.player_horn==='installed');
 assert.equal(hn.player_horn,'installed','the prepared synth installs your horn');
 assert.equal(/^YOUR HORN/.test(st.items.rows[6].note||''),true,'the note names your horn: '+st.items.rows[6].note);
 assert.equal(partial,hn.producer==='partial','Horns note follows the actual horn producer: '+JSON.stringify({hn,note:st.items.rows[6].note}));
 if(args.includes('--traffic'))assert.equal(hn.producer,'partial','accepted traffic steps feed horns and bells: '+JSON.stringify(hn));
 }
 assert.equal(hn.muted,!st.sound.on||st.sound.volumes[3]===0);
 assert.equal(tr.muted,st.sound.volumes[2]===0);
 for(let n=0;n<8;n++)st=await page.evaluate(()=>__rust.settings.key('down'));
 assert.equal(st.sound.selected,'mix.city');
 const city=st.sound.volumes[5];st=await page.evaluate(()=>__rust.settings.key('right'));
 assert.equal(st.sound.volumes[5],Math.min(2,Math.round(city*20+1)/20));assert.equal(JSON.parse(await page.evaluate(()=>localStorage.getItem('mix'))).city,st.sound.volumes[5]);
 assert.equal((await page.evaluate(()=>__rust.audioStatus())).mix.volumes.city,st.sound.volumes[5]);
 st=await page.evaluate(()=>__rust.settings.key('left'));assert.equal(st.sound.volumes[5],city);
 await page.locator('#settings-sound [data-row="anc"] button[data-value="on"]').click();
 assert.equal(await page.evaluate(()=>localStorage.getItem('anc')),'on');assert((await page.evaluate(()=>__rust.audioStatus())).mix.anc);
 await page.locator('#settings-sound [data-row="anc"] button[data-value="off"]').click();assert.equal(await page.evaluate(()=>localStorage.getItem('anc')),'off');
 st=await page.evaluate(()=>__rust.settings.sound('sound','off'));assert(!st.sound.on&&!(await page.evaluate(()=>__rust.audioStatus())).on);assert.equal(await page.evaluate(()=>localStorage.getItem('sound')),'off');
 assert(st.sound.traffic.muted&&st.sound.traffic.producer===tr.producer,'sound off mutes Traffic without removing its producer');
 st=await page.evaluate(()=>__rust.settings.sound('sound','on'));assert(st.sound.on);
 // Settings > Game > Weather (Source settings.ts row) by ordinary keys: the
 // one Core Weather becomes fixed Rain, gradually, and waits for play.
 const before=(await page.evaluate(()=>__rust.status())).progress.weather;
 st=await page.evaluate(()=>__rust.settings.page('game'));
 assert.equal(st.items.page,'Game');assert.equal(await page.evaluate(()=>localStorage.getItem('settingsTab')),'game');
 assert(await page.locator('#settings-rows').isVisible()&&await page.locator('#settings-tab-game').getAttribute('aria-selected')==='true');
 assert.equal(st.items.rows[0].row,'Weather');assert.equal(st.weather.choice,'clear','browser start keeps the Source fixed Clear default');
 for(const k of ['right','right'])st=await page.evaluate(k=>__rust.settings.key(k),k);
 assert.equal(st.weather.choice,'rain');assert(st.weather.fixed&&!st.weather.live&&st.items.rows[0].value==='Rain',JSON.stringify(st.weather));
 assert.equal(st.items.message,(await page.evaluate(()=>__rust.status())).source_materials.requested?'SAVED WITH THE GAME':'FALLING RAIN AND SNOW ARE NOT SHOWN YET','weather consumer gate must be truthful');
 const chosen=await page.evaluate(()=>__rust.step(30));
 assert.deepEqual(chosen.progress.weather.conditions,before.conditions,'a paused choice is gradual and waits for play');
 st=await page.evaluate(()=>__rust.settings.page('main'));assert.notEqual(st.items.page,'Sound');assert.equal(await page.evaluate(()=>localStorage.getItem('settingsTab')),'controls');
 st=await page.evaluate(()=>__rust.settings.back());assert(!st.open,'Escape on the main rows closes Settings and resumes play');
 await page.evaluate(()=>__rust.pause(true));
 // Pause holds the context (Source sound.hold): loops and clock frozen.
 await page.waitForFunction(()=>__rust.audioStatus().state==='suspended',null,{timeout:5000});
 const h0=await page.evaluate(()=>__rust.audioStatus().context.time);await page.waitForTimeout(300);
 assert.equal(await page.evaluate(()=>__rust.audioStatus().context.time),h0,'held context time advanced');
 await page.evaluate(()=>{__rust.pause(false);__rust.resume();});
 await page.waitForFunction(()=>__rust.audioStatus().state==='running',null,{timeout:5000});
 await page.evaluate(()=>__rust.step(1));
 const rain=await observeRain(page,record);
 return {rain,traffic,density:w.density,cached:w.cached,last_frame:f,targets:w.targets,submissions:w.calls-b.s.audio.world.calls,page_loops:{frames:l.a.world.frames,offsets:l.a.world.offsets,gains:l.a.world.gains,cutoffs:l.a.world.cutoffs,applied:l.a.world.applied-b.a.world.applied},
  weather:{conditions:p.weather.conditions,submissions:ws.submissions-b.s.audio.synth.weather.submissions,peak:l.a.foreground.weatherPeak,silent_because_clear:clear},ledger:l.s.audio.ledger,
  settings:{mix_city_step:true,anc_chip:true,sound_row:true,tabs:true,weather_row:true},hold:{suspended:true,time:h0}};
}
// The ordinary Settings choice (fixed Rain) on REAL frames: the session's one
// Weather step ramps the Source conditions; the same conditions reach
// WeatherSound PCM and the Ambience; pause holds them; mute holds the graph;
// the player then chooses Clear again through the same row.
// Car radio (sop-web radio.rs, the shared Source controller, and radio.mjs)
// on ordinary input and real frames with MOCKED station endpoints: Playwright
// answers every station URL with a local Source recording (CORS allowed) and
// one station with 404, and aborts any other non-local request, so no station
// or other network is reached. Media decoding/buffering is the browser's own.
// Every other --audio run aborts the station URLs: no live stream is requested.
const STATIONS=[...readFileSync(join(root,'rust/crates/sop-app/src/sound/radio.rs'),'utf8').matchAll(/name: "([^"]+)",\s*url: "([^"]+)"/g)].map(m=>({name:m[1],url:m[2]}));
async function mockStations(page,owned){
 assert.equal(STATIONS.length,10,'authentic station table');
 if(!args.includes('--radio')){result.radio_mock={aborted:[]};await page.route(url=>STATIONS.some(s=>s.url===url.href),route=>{result.radio_mock.aborted.push(route.request().url());return route.abort();});return;}
 const wav=readFileSync(join(assets,'audio/footfalls.wav')),failing=STATIONS[2].url;result.radio_mock={recording:'audio/footfalls.wav',sha256:hash(wav),failing,requests:[]};
 const local=new URL(owned).origin;
 await page.route(url=>url.origin!==local,route=>{const url=route.request().url(),station=STATIONS.find(s=>s.url===url);
  result.radio_mock.requests.push(url);
  if(!station)return route.abort();
  if(url===failing)return route.fulfill({status:404,headers:{'access-control-allow-origin':'*'},body:''});
  return route.fulfill({status:200,headers:{'content-type':'audio/wav','access-control-allow-origin':'*'},body:wav});});
}
async function observeRadio(page,record){
 const rs=()=>page.evaluate(()=>({r:__rust.status().radio,p:__rust.radio.status(),m:document.querySelector('#message').textContent}));
 const until=async(test,label)=>{for(let i=0;i<150;i++){await page.evaluate(()=>__rust.step(2));const v=await rs();if(test(v))return v;await page.waitForTimeout(20);}throw Error('radio '+label+': '+JSON.stringify(await rs()));};
 let v=await until(v=>v.r.owner==='installed'&&v.p.context===v.r.context&&v.r.owner_key!=null&&v.r.want,'owner in the occupied car');
 record('radio-owner',v.r);assert.equal(v.r.cpu_charge,v.r.invoice);assert(v.r.retained_bytes<=v.r.cpu_charge);
 // Ordinary controls: the HUD's station list, then R (next, with a banner).
 const picked=await page.evaluate(()=>__rust.radio.command('pick',0));assert(picked.applied&&picked.index===0);
 v=await until(v=>v.r.station_index===0&&v.p.streams.some(s=>s.index===0&&s.level===1)&&v.r.stats.playing>0&&!v.r.loading_static,'mocked station 0 playing');
 assert(await page.locator('#radio').isVisible(),'radio controls hidden in the car');
 await page.keyboard.press('r');
 v=await until(v=>v.r.station_index===1&&v.r.stats.playing>1,'R tuned the next station');assert.equal(v.m,STATIONS[1].name);
 const closed=v.p.stats.closed;
 // A failing endpoint: the Source banner, once, and no resurrection.
 const failureBefore=await rs();
 const failedPick=await page.evaluate(()=>__rust.radio.command('pick',2));assert(failedPick.applied&&failedPick.index===2);
 const failureReceipt=radioFailureBaseline(failureBefore,await rs(),2);
 v=await until(v=>radioFailureObserved(v,failureReceipt),'current owned 404 station failure');assert(v.m.includes(STATIONS[2].name));
 const stale=v.r.stats.stale_media;
 // Settings > Sound > Car radio is the owner's: off, then on (Source writes `radio`).
 await page.evaluate(()=>__rust.settings.open());await page.evaluate(()=>__rust.settings.page('sound'));
 let st=await page.evaluate(()=>__rust.settings.state());const row=st.items.rows.find(r=>r.id==='radio');assert(row.editable&&!row.note,JSON.stringify(row));
 st=await page.evaluate(()=>__rust.settings.sound('radio','off'));assert.equal(st.sound.radio,false);assert.equal(await page.evaluate(()=>localStorage.getItem('radio')),'off');
 v=await until(v=>v.r.streams.length===0&&v.p.streams.length===0&&!v.r.want,'paused/off closes every stream');
 st=await page.evaluate(()=>__rust.settings.sound('radio','on'));assert.equal(await page.evaluate(()=>localStorage.getItem('radio')),'on');
 // Genuine Source station exclusions/distribution via the Sound disclosure.
 // All endpoints remain mocked; edits must not consume gameplay RNG/time.
 const policyBefore=await page.evaluate(()=>({game:__rust.status().game,draws:__rust.randomDraws()}));
 await page.keyboard.press('r');
 assert(await page.locator('[data-radio-policy]').evaluate(el=>el.open),'R opens Radio settings while paused');
 const policy=await page.evaluate(()=>__rust.settings.radio('allowed',0,0));
 assert.equal(policy.radio_policy.allowed[0],false);
 assert((JSON.parse(await page.evaluate(()=>localStorage.getItem('radio-preferences')))).blocked.includes('wave'));
 const audience=await page.evaluate(()=>__rust.settings.radio('distribution',0,1));
 assert.equal(audience.radio_policy.distribution,'audience');
 assert.equal((JSON.parse(await page.evaluate(()=>localStorage.getItem('radio-preferences')))).distribution,'audience');
 assert.deepEqual(await page.evaluate(()=>({game:__rust.status().game,draws:__rust.randomDraws()})),policyBefore,'policy changed gameplay clock/seed');
 await page.evaluate(()=>__rust.settings.radio('allowed',0,1));await page.evaluate(()=>__rust.settings.radio('distribution',0,0));
 await page.evaluate(()=>__rust.settings.back());assert(await page.evaluate(()=>__rust.settings.shown()),'back from radio disclosure keeps Settings paused');
 await page.evaluate(()=>__rust.settings.close());
 v=await until(v=>v.r.want&&v.r.owner_key!=null,'resumed owner');
 assert(v.p.stats.closed>closed);assert(v.r.stats.stale_media>=stale);
 // Source save: car.radio is the occupied car's actual station.
 const raw=await page.evaluate(()=>__rust.saveSlot('hand:7001',1700000000001));assert.equal(JSON.parse(raw).car.radio,v.r.station_index);
 assert(result.radio_mock.requests.every(u=>STATIONS.some(s=>s.url===u)),'only mocked station endpoints were requested');
 return {owner:v.r,page:v.p,saved_station:v.r.station_index,mocked_requests:result.radio_mock.requests.length,live_service:false};
}
async function observeRain(page,record){
 const r0=await both(page);
 // Advance the actual fixed 1/60 Core Weather, not a wall-clock wait for
 // cloud to reach 0.8. Bursts defer audio by design; real frames below must
 // still deliver the resulting rain PCM through the ordinary output graph.
 for(let n=0;n<3;n++)await page.evaluate(()=>__rust.step(600));
 assert((await both(page)).s.progress.weather.conditions.rain>.1,'ordinary fixed-step rain ramp did not advance');
 await page.evaluate(()=>__rust.resume());
 await page.waitForTimeout(1000);
 const r=await both(page);await page.evaluate(()=>__rust.step(1));record('weather-rain-real-frames',r.s);
 const c=r.s.progress.weather.conditions,ws=r.s.audio.synth.weather;
 assert(r.s.weather.kind==='rain'&&r.s.weather.fixed&&c.cloud>.8&&c.rain>.1&&c.storm===0,'Source rain ramp: '+JSON.stringify(c));
 assert.equal(r.s.weather.lightning_draws,r0.s.weather.lightning_draws,'rain without a storm draws no lightning');
 assert(ws.submissions>r0.s.audio.synth.weather.submissions&&/^Queued/.test(ws.last)&&!r.s.audio.weather.input_error,'WeatherSound per real frame: '+JSON.stringify(ws));
 for(const k of ['queue_full','thunder_full','invalid'])assert.equal(ws.stats[k],0,'weather '+k);
 assert(r.a.foreground.weatherBlocks>r0.a.foreground.weatherBlocks&&r.a.foreground.weatherPeak>0,'rain PCM must reach the weather bus: '+JSON.stringify(r.a.foreground));
 assert.equal(r.s.audio.world.last_frame.rain,c.rain,'Ambience reads the same Weather');
 // Pause: no simulation step, so no Weather step.
 await page.evaluate(()=>__rust.pause(true));const p0=(await page.evaluate(()=>__rust.status())).progress.weather;
 const p1=(await page.evaluate(()=>__rust.step(60))).progress.weather;assert.deepEqual(p1,p0,'pause advanced Weather');
 // Mute (ordinary M): the Weather keeps stepping, the graph holds.
 await page.evaluate(()=>__rust.pause(false));await page.keyboard.press('m');
 const m=await page.evaluate(()=>__rust.step(2));assert.equal(m.audio.synth.weather.last,'Held','muted WeatherSound must hold');assert(m.progress.weather.conditions.rain>=c.rain);
 await page.keyboard.press('m');assert((await page.evaluate(()=>__rust.audioStatus())).on);
 // Back to the start's fixed Clear through the same ordinary row.
 await page.evaluate(()=>__rust.pause(true));await page.evaluate(()=>__rust.settings.open());
 let st=await page.evaluate(()=>__rust.settings.page('game'));
 for(const k of ['left','left'])st=await page.evaluate(k=>__rust.settings.key(k),k);
 assert.equal(st.weather.choice,'clear');st=await page.evaluate(()=>__rust.settings.page('main'));
 st=await page.evaluate(()=>__rust.settings.back());assert(!st.open);
 await page.evaluate(async ()=>{__rust.pause(false);await __rust.step(1);});
 return {conditions:c,choice:'rain',weather:r.s.weather,submissions:ws.submissions-r0.s.audio.synth.weather.submissions,
  weather_blocks:r.a.foreground.weatherBlocks-r0.a.foreground.weatherBlocks,peak:r.a.foreground.weatherPeak,pause_held:true,mute_held:true,restored:'clear'};
}
try{
 slot=await checkIn('bench','Rust browser '+backend+' ordinary walking/driving');await slot.take();
 server=spawn(process.execPath,[join(root,'scripts/rust-browser-host.mjs'),'--assets='+assets,'--port='+port,...(opt('stop-bank-cache')?['--stop-bank-cache='+resolve(opt('stop-bank-cache'))]:[])],{cwd:root,windowsHide:true,stdio:['ignore','pipe','pipe']});
 let log='';server.stdout.on('data',x=>log+=x);server.stderr.on('data',x=>log+=x);
 const owned='http://127.0.0.1:'+port+'/rust-host/index.html';
 for(let n=0;n<100&&!log.includes(owned)&&server.exitCode===null;n++)await sleep(30);
 assert(log.includes(owned)&&server.exitCode===null,'owned local asset server did not start: '+log);
 const {chromium}=createRequire(import.meta.url)('playwright');
 browser=await chromium.launch({channel:'chrome',headless:true});result.browser_version=browser.version();
 const page=await browser.newPage({viewport:{width:960,height:640},deviceScaleFactor:args.includes('--sharpness')?2:1});
 result.failed_requests=[];
 page.on('response',r=>{if(r.status()>=400)result.failed_requests.push({status:r.status(),url:r.url()});});
 if(args.includes('--xr'))await installXRProbe(page);
 result.optional_asset_misses=[];result.console_404_count=0;
 page.on('pageerror',e=>result.errors.push(e.stack));page.on('console',m=>{if(m.type()==='error'){if(m.text()==='Failed to load resource: the server responded with a status of 404 (Not Found)')result.console_404_count++;else result.errors.push(m.text());}});
 if(args.includes('--audio'))await mockStations(page,owned);
 const started=Date.now();await page.goto(owned+'?area='+area+(linkedStart?'&start='+encodeURIComponent(linkedStart):'')+'&backend='+backend+(helpLanguage?'&lang='+helpLanguage:'')+(args.includes('--touch')?'&touch':'')+(args.includes('--source-world')?'&world=source':'')+(args.includes('--materials')?'&materials=source':'')+(mistMode?'&mist='+mistMode:'')+(args.includes('--detailed')?'&actors=detailed':'')+(args.includes('--rapier')?'&physics=rapier':'')+(args.includes('--traffic')?'&traffic=source':'')+(args.includes('--owned-van')?'&owned=van':ordinary?'&owned='+(['sedan','coupe','bus','minibus'].includes(ordinary)?ordinary:'ordinary'):''),{waitUntil:'domcontentloaded'});
 await page.waitForFunction(()=>globalThis.__rust||(!document.querySelector('#message').hidden&&!document.querySelector('#message').textContent.includes('Loading')),null,{timeout:120000});
 assert(await page.evaluate(()=>!!globalThis.__rust),await page.locator('#message').textContent());
 // The complete Source constructor/scatter can need several genuine tile jobs
 // before its first accepted picture. Keep the small-profile deadline, and use
 // the existing bounded cold-readiness window for the complete Traffic cohort.
 await page.waitForFunction(()=>__rust.status().frames>0||!document.querySelector('#graphics').hidden,null,{timeout:args.includes('--traffic')?120000:15000});
 assert(await page.evaluate(()=>__rust.status().frames>0),await page.locator('#message').textContent());
 result.cold_host_wall_ms=Date.now()-started;result.prepared_wasm_memory_bytes=await page.evaluate(()=>__rust.memoryBytes());
 result.adapter=await page.evaluate(async backend=>{if(backend==='webgpu'){const a=await navigator.gpu?.requestAdapter();return a?{vendor:a.info.vendor,architecture:a.info.architecture,device:a.info.device,description:a.info.description,isFallbackAdapter:a.info.isFallbackAdapter}:null;}
  const gl=document.createElement('canvas').getContext('webgl2');if(!gl)return null;const e=gl.getExtension('WEBGL_debug_renderer_info');const info={vendor:gl.getParameter(e?e.UNMASKED_VENDOR_WEBGL:gl.VENDOR),renderer:gl.getParameter(e?e.UNMASKED_RENDERER_WEBGL:gl.RENDERER)};gl.getExtension('WEBGL_lose_context')?.loseContext();return info;},backend);
 const record=(label,state)=>{result.trace.push({label,state});return state;};
 // A genuine Source tick may hold AFTER its sole solve while the retained
 // population tail loads support. Observe its completed barrier, rather than
 // asserting against an arbitrary intermediate render frame.
 let cold=await page.evaluate(()=>__rust.step(1));const sealDeadline=Date.now()+120000;
 while(cold.streaming?.physics?.r2?.pending_contacts||cold.streaming?.traffic?.held){
  assert(Date.now()<sealDeadline,'cold Source step did not finish its actual tail: '+JSON.stringify({traffic:cold.streaming?.traffic?.wait,physics:cold.streaming?.physics?.wait}));
  assert(await page.locator('#graphics').isHidden(),await page.locator('#message').textContent());
  await page.waitForTimeout(12);cold=await page.evaluate(()=>__rust.step(1));
 }
 const first=record('cold',cold);if(args.includes('--source-world'))assert.equal(first.streaming.area,area);if(args.includes('--rapier')){assert(first.streaming.physics?.requested&&first.streaming.physics.r2.original_present,'actual shared Original Hatch Scene absent');assert.equal(first.streaming.physics.r2.pending_contacts,false);}if(args.includes('--materials')){assert(first.source_materials.requested&&first.source_materials.ready);assert.equal(first.source_materials.actor_contract,args.includes('--detailed')?'detailed':'portable_canonical');if(args.includes('--detailed'))assert(first.source_materials.detailed_gpu_ready&&first.source_materials.detailed.pose_ready);}assert.equal(first.handling,'physical');assert.equal(first.backend,backend);assert(first.frames>0);
 if(ordinary||args.includes('--owned-van')){assert.equal(first.source_materials.road_transport,backend==='webgl2'?'rgba32uint':'storage');assert.equal(first.source_materials.road_pose_texture_bytes>0,backend==='webgl2');}
 if(args.includes('--traffic')){
  const stock=first.streaming.traffic.startup_stock;
  assert(stock?.ready&&stock.constructor_draws[1]-stock.constructor_draws[0]===2&&stock.constructor_draws[2]-stock.constructor_draws[1]===1,'actual Hatch then Bike constructor draws');
  result.source_people_inputs=preflightPeople(root,stock.foot,stock.target,null,area);
  assert.equal(stock.selected.edge,result.source_people_inputs.startup_street.edge);
  stock.selected.pose.forEach((v,i)=>assert(Math.abs(v-result.source_people_inputs.startup_street.pose[i])<.003,'actual Source startup street pose'));
  const c=first.streaming.traffic,p=c?.crowd?.source;
  assert(c?.runtime.initial_complete&&c.arrival?.ready&&p?.initialized&&!p.scatter_pending,'Source people/traffic must finish genuine constructors before first picture');
  assert.equal(p.constructed,2400);assert(c.crowd.ambient===p.wanted&&p.wanted>=40&&p.wanted<=1200,'actual Source demand/room must not be silently clipped');
  assert.equal(p.wanted,result.source_people_inputs.wanted,'real Source startup field/edge occurrences must determine population');
  const audio=await page.evaluate(()=>__rust.audioStatus());assert.equal(audio.context.time,null,'initial Crowd must not require an AudioContext gesture');
  assert(first.streaming.footfall.ready&&first.audio.world.density.ready,'Crowd and ambience share the admitted Source raster before audio starts');
  result.pedestrian_cold={constructed:p.constructed,wanted:p.wanted,source_footfall:first.streaming.footfall,no_audio_gesture:true};
 }
 if(busCheck){result.bus=await observeBus(page,out,record,{backend});}else if(metroCheck){result.metro=await observeMetro(page,out,record,{backend,inspector:args.includes('--metro-inspector')});}else{
 const pad=async(buttons=0,triggers=[0,0])=>page.evaluate(({buttons,triggers})=>{globalThis.__padProbe={connected:true,mapping:'standard',axes:[0,0,0,0],buttons:Array.from({length:17},(_,i)=>({pressed:!!(buttons&(1<<i)),value:i===6?triggers[0]:i===7?triggers[1]:Number(!!(buttons&(1<<i)))}))};},{buttons,triggers});
 if(args.includes('--gamepad')){
  // Substitute only the device's ordinary input readings, never Game/world state.
  await page.evaluate(()=>Object.defineProperty(navigator,'getGamepads',{configurable:true,value:()=>[null,globalThis.__padProbe||null]}));
  await pad();await page.evaluate(()=>__rust.step(1));
 }
 if(args.includes('--audio')){
  assert.equal((await page.evaluate(()=>__rust.audioStatus())).state,'uninitialized','sound started before trusted input');
  await page.keyboard.press('x');
  await page.waitForFunction(()=>{const a=__rust.audioStatus();return a.ready&&a.state==='running'||a.error;},null,{timeout:15000});
  const a=await page.evaluate(()=>__rust.audioStatus());assert(a.ready&&a.state==='running'&&!a.error,JSON.stringify(a));result.audio_activation=a;
 }
 if(args.includes('--help-check'))result.keyboard_help=[await observeHelp(page,out,'cold',helpLanguage)];
 const walked=record('ordinary-walk',await page.evaluate(()=>__rust.step(60,{throttle:1})));assert(walked.game.distance_walked>first.game.distance_walked+.5);
 if(args.includes('--audio')){
  const f=(await page.evaluate(()=>__rust.audioStatus())).foreground;
  // Source profiles prepay the shared graph from the tile cache; the base B1
  // profile has no such cache and reports the explicit gate.
  if(args.includes('--source-world'))assert(f.prepare?.ok&&f.layout?.rate===44100&&f.layout.channels===10,JSON.stringify(f));else assert(/Source tile cache/.test(f.prepare?.error||''),JSON.stringify(f));
  result.audio_prepare=f;
 }
 if(args.includes('--traffic'))await approachSourceOriginal(page,record);else record('approach-car',await page.evaluate(async ()=>{await __rust.step(24,{throttle:1});return __rust.step(20);}));
 if(args.includes('--gamepad'))await pad(1<<2);else assert(await page.evaluate(()=>__rust.interact()),'ordinary E did not select the real car');
 const entered=record('entered',await page.evaluate(()=>__rust.step(180)));assert(entered.game.driving);
 if(args.includes('--help-check'))result.keyboard_help.push(await observeHelp(page,out,'occupied',helpLanguage));
 if(args.includes('--traffic')){const raw=await page.evaluate(()=>__rust.saveSlot('hand:1700000000000',1700000000000));const car=JSON.parse(raw).car;assert(car&&car.type==='hatch');assert.equal(car.paint,entered.streaming.physics.owned.original_paint);assert.equal(car.variant,entered.game.car.variant.name);result.source_original={constructor:entered.streaming.traffic.startup_stock,captured:car};}
 if(args.includes('--gamepad')){assert(!entered.game.boarding.play,'held X repeated entry');await pad();}
 // Source directions on the actual City roads; ends driving the same car, map closed, unpaused.
 if(args.includes('--navigation'))result.navigation=await observeNavigation(page,out,record);
 if(args.includes('--audio')){
  const a=await page.evaluate(()=>__rust.audioStatus());assert(entered.audio.door_events>0&&entered.audio.recipes>0&&a.played>0,'actual shared door-shut event did not reach Web Audio');assert(a.voices<=a.capacity&&!a.error);result.audio_entry=a;
  const held=await page.evaluate(()=>{__rust.pause(true);return __rust.status();});
  const ha=await page.evaluate(()=>__rust.audioStatus());assert.equal(ha.voices,0,'pause retained sounding voices');assert.equal(ha.foreground.blocks_in_flight,0,'pause retained scheduled engine blocks');
  const heldAfter=await page.evaluate(()=>__rust.step(60));assert.deepEqual(heldAfter.game,held.game);
  if(held.audio.synth){assert(heldAfter.audio.synth.held,'synth not held while paused');assert.equal(heldAfter.audio.synth.frame,held.audio.synth.frame,'pause advanced the audio clock');}
  await page.evaluate(()=>__rust.pause(false));
 }
 if(args.includes('--radio'))result.radio=await observeRadio(page,record);
 if(args.includes('--gamepad')){
  // Source activates a resumed pad on a pressed button/full trigger, then keeps
  // its analogue value as pressure eases below the device's pressed threshold.
  await pad(1<<7,[0,1]);await page.evaluate(()=>__rust.step(1));await pad(0,[0,.4]);
 }
 if(args.includes('--owned-van'))result.saved_van=await beginSavedVan(page,out,record);
 if(ordinary)result.saved_ordinary=await beginSavedRoad(page,out,record,ordinary);
 const routeDamageBeforeDrive=args.includes('--source-world')?await page.evaluate(()=>__rust.status().game.car.damage):null;
 const driven=record('driven',await page.evaluate(pad=>__rust.step(120,pad?{}:{throttle:.4}),args.includes('--gamepad')));assert(driven.game.distance_driven>entered.game.distance_driven+1);
 if(args.includes('--settings')&&args.includes('--materials')&&!ordinary&&!args.includes('--owned-van')&&!args.includes('--traffic'))result.motion_blur=await observeDrivingPost(page,out,record);
 if(args.includes('--source-world')){
  const routeStart=record('source-world-ordinary-start',await page.evaluate(()=>__rust.status()));
  assert.equal(routeStart.game.car.damage,routeDamageBeforeDrive,'preceding controls damaged the current car before the Source boundary route');
  assert([routeStart.game.car.x,routeStart.game.car.y,routeStart.game.car.h].every(Number.isFinite),'Source route needs a genuine finite current pose');
  result.source_world=await observeSourceWorld(page,out,record);
 }
 // Keep the existing Clear driving route as its own workload, then exercise
 // Rain through ordinary controls and subsequent save/recovery. The combined
 // wet-turn failure1796483663639-26140 remains separate vehicle evidence.
 if(args.includes('--precipitation')){result.precipitation_begin=await preparePrecipitation(page,record);if(args.includes('--spray'))result.tyre_spray=await observeWetSpray(page,out,record);}
 // The deliberate tyre slide is a separate real-input workload. Run it only
 // after the street route and moving wet-spray witness; never use
 // its post-slide pose as a fresh forward-only route starting condition.
 if(args.includes('--audio')&&args.includes('--source-world')){result.audio_engine=await observeEngine(page,record);result.audio_horn=await observeHorn(page,record);}
 if(args.includes('--haptics')){
  // Substitute only optional device endpoints; shared Rust produces the real
  // driven impact. Keep one unresolved effect so pause/disable must cancel it.
  await page.evaluate(()=>{
   globalThis.__hapticProbe={effects:[],resets:0,phone:[]};
   const actuator={effects:['dual-rumble'],playEffect:(kind,params)=>{__hapticProbe.effects.push({kind,...params});return new Promise(()=>{});},reset:()=>{__hapticProbe.resets++;return Promise.resolve();}};
   const neutral={connected:true,mapping:'standard',axes:[0,0,0,0],buttons:Array.from({length:17},()=>({pressed:false,value:0}))};
   Object.defineProperty(navigator,'getGamepads',{configurable:true,value:()=>{const p=globalThis.__padProbe||neutral;p.vibrationActuator=actuator;return[p];}});
   Object.defineProperty(navigator,'vibrate',{configurable:true,value:pattern=>{__hapticProbe.phone.push(pattern);return true;}});
  });
  if(args.includes('--gamepad'))await pad();
  const baseline=await page.evaluate(()=>__rust.hapticsStatus());assert(baseline.on&&baseline.playing);
  let impact;
  for(let n=0;n<150;n++){
   impact=await page.evaluate(async ()=>({state:await __rust.step(12,{throttle:1}),haptics:__rust.hapticsStatus(),device:__hapticProbe}));
   if(impact.haptics.events>baseline.events)break;
  }
  assert(impact.haptics.events>baseline.events&&impact.device.effects.length>0,'ordinary controlled impact did not reach browser haptics');
  assert(impact.state.game.driving&&impact.state.game.collisions>driven.game.collisions,'feedback must come from an actual controlled collision');
  if(args.includes('--audio')&&args.includes('--source-world')){
   // The same actual Core notification reaches the shared Source crash control.
   const c=impact.state.audio.crashes;assert(c.observed>driven.audio.crashes.observed,'actual controlled impact did not reach crash audio');
   assert(c.recent.every(r=>!/^Rejected|^SlotsFull|no_synth/.test(r.delivery)),JSON.stringify(c.recent));result.audio_contact=c.recent.slice(-4);
  }
  assert(impact.device.effects.every(e=>e.kind==='dual-rumble'&&e.duration>0&&e.duration<=200&&e.strongMagnitude>0&&e.strongMagnitude<=1));
  await page.evaluate(()=>__rust.pause(true));const pausedFeedback=await page.evaluate(()=>({status:__rust.hapticsStatus(),resets:__hapticProbe.resets}));
  assert(!pausedFeedback.status.playing&&pausedFeedback.status.devices.pending===0&&pausedFeedback.resets>0,'pause retained actual host effect ownership');
  await page.locator('#haptics').click();assert.equal(await page.locator('#haptics').getAttribute('aria-pressed'),'false');
  assert.equal(await page.evaluate(()=>localStorage.getItem('haptics')),'off');
  await page.locator('#haptics').click();await page.evaluate(async ()=>{__rust.pause(false);await __rust.step(1);});
  result.haptics={impact:record('actual-impact-feedback',impact.state),device:impact.device,pause:pausedFeedback,hardware_qualified:false,scope:'Real shared Rust driven collision through actual browser host; synthetic optional phone/standard-device endpoints, pause cancellation and persisted preference. Physical phone/controller/XR/legacy pulse remain unqualified.'};
 }
 if(args.includes('--gamepad'))await pad(1);
 const braked=record('braked',await page.evaluate(pad=>__rust.step(180,pad?{}:{brake:true}),args.includes('--gamepad')));assert(Math.hypot(braked.game.car.vx,braked.game.car.vy)<.5);
 const carSave=args.includes('--source-saves')?await saveOccupied(page):null;
 if(args.includes('--gamepad'))await pad(1<<2);else assert(await page.evaluate(()=>__rust.interact()));let exited=record('exited',await page.evaluate(()=>__rust.step(180)));assert(!exited.game.driving&&!exited.game.boarding.play);
 if(args.includes('--precipitation'))result.precipitation=await observePrecipitation(page,out,record);
 if(args.includes('--gamepad')){await pad();result.controller_scope='Synthetic standard device readings through actual browser polling and shared native/Rust input: X entry/hold/exit, RT driving, A handbrake. Hardware, haptics, touch and XR remain unqualified.';result.controller_hardware_qualified=false;}
 if(args.includes('--audio')){
  const baseline=await page.evaluate(()=>({game:__rust.status().game,audio:__rust.audioStatus()}));await page.keyboard.press('m');
  const muted=await page.evaluate(()=>({game:__rust.status().game,audio:__rust.audioStatus()}));assert(!muted.audio.on&&muted.audio.voices===0);assert.deepEqual(muted.game,baseline.game);assert.equal(await page.locator('#sound').getAttribute('aria-pressed'),'false');
  assert.equal(await page.evaluate(()=>localStorage.getItem('sound')),'off','M must store the Source sound preference');
  if(baseline.audio.foreground.prepare?.ok){const ms=await page.evaluate(()=>__rust.step(2));assert(!ms.audio.synth.gate.on&&ms.audio.synth.foreground.last==='Held','muted Sound.update must not drive the graph');}
  await page.keyboard.press('m');assert((await page.evaluate(()=>__rust.audioStatus())).on);assert.equal(await page.evaluate(()=>localStorage.getItem('sound')),'');
  result.audio_mute_controls=true;result.audio_scope='Trusted activation; actual shared door, eye-view footfall/landing recipes; Source engine/drivetrain/tyre graph and crash control/recipes/DSP rendered by Rust into prepaid blocks on real frames; pause hold, mute and stored Source sound preference; Source tyre material (surfaceT/surfaceUnder) from the resident tiles\' street receipts and squeal PCM from a real handbrake slide. Source city Ambience (shared targets/inputs from the resident tiles, footfall density and Source clock; seven recorded loops played by the page at Rust offsets) and WeatherSound (shared DSP on the one session-stepped Core Weather: silent under the start\'s fixed Clear, rain PCM after the ordinary Settings > Game > Weather choice, held by pause and mute); Settings > Sound rows (sound, ANC, nine-bus mixer; Car radio read-only), stored Source keys, context hold.'+(args.includes('--traffic')?' Source passing traffic (shared native passing DSP on the actual Traffic agents, nearest four within 60 m, into the traffic bus; held by mute).':'')+' Your own held Q horn (the bell only when actually riding a bicycle) through the shared native horn.rs into the horns bus.'+(args.includes('--traffic')?'':' Traffic horns,')+' Sirens, tram/passenger/radio audio'+(args.includes('--traffic')?'':', passing traffic without --traffic')+', falling rain/snow particles, local mist, umbrellas and spray, a heard thunderstorm strike,hardware loudness and performance remain required.';
 }
 if(args.includes('--owned-van')){const returned=await observeVanReturn(page,out,record);result.saved_van={...result.saved_van,...returned.receipt};exited=returned.exited;}
 if(ordinary){const returned=await observeRoadReturn(page,out,record,ordinary);result.saved_ordinary={...result.saved_ordinary,...returned.receipt};exited=returned.exited;}
 if(carSave){result.source_saves=await observeSourceSaves(page,carSave,braked,exited);result.source_saves_connected=true;}
 if(args.includes('--traffic'))result.traffic=args.includes('--police')?await observePolice(page,out,record):await observeTraffic(page,out,record);
 if(args.includes('--fatal-check'))result.fatal_recovery=await observeFatalRecovery(page,out,record,{backend});
 if(args.includes('--audio')&&args.includes('--source-world')){result.audio_feet=await observeFeet(page,record);result.audio_world=await observeWorld(page,record);const st=await page.evaluate(()=>__rust.status());result.audio_epoch=st.audio.epoch;if(carSave)assert(st.audio.epoch>1,'Source load must start a new audio epoch');result.audio_crashes={observed:st.audio.crashes.observed,recent:st.audio.crashes.recent.slice(-4),synth:st.audio.synth.crash};}
 // The Source save observer deliberately finishes on foot in a fresh scene.
 // Reload the actual occupied slot capture so road recovery qualifies a real
 // current body/model, not merely an installed empty family after that reset.
 if((ordinary||args.includes('--owned-van'))&&args.includes('--recovery')&&carSave){await page.evaluate(raw=>__rust.importSource(raw),carSave);record('saved-road-restored-before-recovery',await page.evaluate(()=>__rust.step(1)));}
 for(const view of ['eye','third','overhead']){await page.evaluate(async v=>{__rust.view(v);await __rust.step(1);},view);await page.screenshot({path:join(out,view+'.png')});}
 if((ordinary||args.includes('--owned-van'))&&args.includes('--recovery')){
  const live=await page.evaluate(()=>{__rust.view('third');return __rust.step(1);});
  assert(live.streaming.physics.owned?.live&&live.streaming.physics.r2.owned_four_wheel,'road recovery requires actual current owner/body');
  if(['bus','minibus'].includes(ordinary))assert(live.source_materials.bus?.actors===1&&live.source_materials.bus.instances>0,'actual bus recovery picture missing');
  if(['sedan','coupe'].includes(ordinary))assert(live.source_materials.formed[ordinary].ready&&live.source_materials.formed[ordinary].instances>0,'formed recovery must begin with the actual current picture');
 }
 if(args.includes('--gamepad')){
  await page.evaluate(()=>window.dispatchEvent(new Event('blur')));await pad(1<<2);
  await page.evaluate(()=>__rust.step(1));await page.evaluate(()=>__rust.pause(false));
  const held=await page.evaluate(()=>__rust.step(2));assert(!held.game.driving&&!held.game.boarding.play,'background-held controller X fired on resume');
  await pad();await page.evaluate(()=>__rust.step(1));await page.evaluate(()=>__rust.pause(true));result.controller_focus_latch=true;
 }
 if(args.includes('--recovery')&&(await page.evaluate(()=>__rust.status())).umbrellas?.requested)result.umbrella_recovery_inputs=await preparePrecipitation(page,record);
 if(args.includes('--loose-life-check')){
  const s=record('Source-fresh-genuine-Original-absence',await page.evaluate(()=>__rust.status()));
  assert(s.streaming.physics.owned.original_present===false&&s.streaming.traffic.stock.omitted,'the real Source stock did not omit Original at this actual fresh arrival; no forced absence: '+JSON.stringify(s.streaming.traffic.stock));
  assert(s.source_materials.detailed.original_present===false&&s.streaming.physics.r2.original_present===false);
  result.loose_source_absence={stock:s.streaming.traffic.stock,scene_epoch:s.streaming.physics.epoch,scope:'genuine Source5m omission at the existing saved-cycle fresh arrival; shared immutable Hatch bank retained'};
 }
 const before=await page.evaluate(()=>{__rust.pause(true);return __rust.status();});const after=record('paused-held',await page.evaluate(()=>__rust.step(120,{throttle:1})));assert.deepEqual(after.game,before.game);
 assert.deepEqual(after.progress,before.progress,'pause changed Source clock/wallet/health');
 if(args.includes('--rapier'))assert.deepEqual(after.streaming.physics,before.streaming.physics,'pause advanced/replaced the CPU Scene');
 if(args.includes('--recovery')){
  const savedBefore=await page.evaluate(()=>__rust.exportSource(1700000000007));
  await page.evaluate(()=>__rust.destroyDevice());
  await page.waitForFunction(backend=>{const g=__rust.status().graphics;return backend==='webgpu'?g.callback_observed:g.destroyed_by_host&&g.lost;},backend,{timeout:10000});
  result.loss_observation=(await page.evaluate(()=>__rust.status())).graphics;
  await page.evaluate(async()=>await __rust.recoverGraphics());
  const recreated=record('paused-device-recreated',await page.evaluate(()=>__rust.step(1)));
  assert(recreated.graphics.ready&&!recreated.graphics.lost);assert.equal(recreated.graphics.generation,before.graphics.generation+1);
  if(recreated.streaming){assert.equal(recreated.streaming.actor_gpu_loan,recreated.streaming.actor_gpu_bytes+recreated.streaming.actor_queue_bytes);assert.equal(recreated.streaming.actor_queue_bytes,before.streaming.actor_queue_bytes,'recovery changed the actual same actor packet bank');assert(!recreated.streaming.actor_queue_pending,'recovery step returned before actor Queue completion');}
  assert.deepEqual(recreated.game,before.game);assert.deepEqual(recreated.progress,before.progress);
  if(args.includes('--loose-life-check')){
   assert(recreated.source_materials.detailed_gpu_ready&&recreated.source_materials.detailed.original_present===false);
   assert.equal(recreated.source_materials.detailed.pose_ready,false,'absent Original got a fabricated pose');
   assert.equal(recreated.streaming.physics.owned.original_present,false);
   assert.equal(recreated.streaming.physics.r2.original_present,false);
   result.loose_source_absence.same_scene_recovery=true;
  }
  if(before.mist){const a=mist(before),b=mist(recreated,true);assert.deepEqual(b,a,"paused recovery changed Source mist view/phase/owner/loan");result.mist_recovered=b;}
  if(before.spray?.requested){const a=spray(before),b=spray(recreated);assert.equal(b.hash,a.hash);assert.equal(b.epoch,a.epoch);assert.equal(b.time,a.time);assert.equal(b.sequence,a.sequence);assert.equal(b.cpu,a.cpu);result.spray_recovered=b;}
  if(before.umbrellas?.requested){const a=umbrellas(before,true),b=umbrellas(recreated,true);assert.equal(b.hash,a.hash);assert.equal(b.epoch,a.epoch);assert.equal(b.cpu,a.cpu);result.umbrellas_recovered=b;}
  if(args.includes('--rapier'))assert.deepEqual(recreated.streaming.physics,before.streaming.physics,'GPU recovery changed the actual CPU Scene/epoch/body');
  if(ordinary||args.includes('--owned-van')){assert(recreated.saved_road_gpu_ready,'same current road GPU bank absent after recovery');assert.equal(recreated.source_materials.road_transport,before.source_materials.road_transport);assert.equal(recreated.source_materials.road_pose_texture_bytes,before.source_materials.road_pose_texture_bytes);}
  if(['bus','minibus'].includes(ordinary))assert(recreated.source_materials.bus?.actors===1&&recreated.source_materials.bus.instances>0&&recreated.source_materials.bus.resident_caption_sets===0,'actual same empty bus picture absent after recovery');
  if(['sedan','coupe'].includes(ordinary))assert(recreated.source_materials.formed[ordinary].ready&&recreated.source_materials.formed[ordinary].instances>0,'same actual formed picture absent after recovery');
  assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000007)),savedBefore,'GPU recovery changed authoritative Source capture');
  await page.screenshot({path:join(out,'paused-recovered.png')});result.device_destroy_recovery=true;
 }
 if(args.includes('--context-loss')){
  const held=await page.evaluate(()=>({state:__rust.status(),save:__rust.exportSource(1700000000009),context:__rust.contextStatus()}));
  await page.evaluate(()=>{
   const gl=document.querySelector('#game').getContext('webgl2'),ext=gl?.getExtension('WEBGL_lose_context');if(!ext)throw Error('Actual canvas context-loss extension unavailable');
   globalThis.__contextProbe={ext,prevented:false};document.querySelector('#game').addEventListener('webglcontextlost',event=>{__contextProbe.prevented=event.defaultPrevented;},{once:true});ext.loseContext();
  });
  await page.waitForFunction(()=>__rust.contextStatus().lost,null,{timeout:10000});
  assert(await page.evaluate(()=>__contextProbe.prevented),'context loss did not opt into browser restoration');
  assert(await page.evaluate(async ()=>{try{await __rust.step(1,{throttle:1});return false;}catch{return true;}}),'lost context allowed movement');
  assert.deepEqual((await page.evaluate(()=>__rust.status())).game,held.state.game);
  {const a=await page.evaluate(()=>__rust.audioStatus());assert.equal(a.voices,0);assert.equal(a.foreground.blocks_in_flight,0,'graphics loss retained engine blocks');}
  await page.evaluate(()=>__contextProbe.ext.restoreContext());
  await page.waitForFunction(generation=>{const c=__rust.contextStatus();return !c.lost&&!c.recovering&&__rust.status().graphics.generation===generation+1;},held.state.graphics.generation,{timeout:20000});
  const restored=record('actual-context-restored',await page.evaluate(()=>__rust.step(1)));
  assert(restored.graphics.ready);assert.deepEqual(restored.game,held.state.game);assert.deepEqual(restored.progress,held.state.progress);
  assert.equal(await page.evaluate(()=>__rust.exportSource(1700000000009)),held.save,'actual context recovery changed Source capture');
  const context=await page.evaluate(()=>__rust.contextStatus());assert.equal(context.losses,held.context.losses+1);assert.equal(context.restores,held.context.restores+1);result.actual_context_recovery=context;
  await page.screenshot({path:join(out,'actual-context-recovered.png')});
 }
 await page.setViewportSize({width:760,height:600});await page.waitForFunction(()=>!__rust.contextStatus().resizing&&!__rust.contextStatus().recovering,null,{timeout:15000});await page.waitForTimeout(100);const resized=await page.evaluate(()=>__rust.status());const ratio=await page.evaluate(()=>devicePixelRatio);assert.equal(resized.width,Math.min(4096,Math.round(760*ratio)));assert.equal(resized.height,Math.min(4096,Math.round(600*ratio)));
 if(args.includes('--touch'))result.touch=await observeTouch(page,out,record);
 if(args.includes('--zoom'))result.zoom=await observeZoom(page,out,record);
 if(args.includes('--sharpness'))result.sharpness=await observeSharpness(page,out,record);
 if(args.includes('--population'))result.population=await observePopulation(page,out,record);
 if(args.includes('--settings'))result.settings=await observeSettings(page,out,record,{textures:args.includes('--textures')});
 if(args.includes('--xr'))result.xr=await observeXR(page,out,record);
 }
 for(const [p,receipt]of Object.entries(result.inputs))assert.equal(hash(readFileSync(join(root,p))),receipt.sha256,'host input changed: '+p);
 // TileSources::fetch and passages::fetch explicitly use read_optional. Missing
 // passage overlays keep coarse collision blocked; they do not supply fake cuts.
 // Authenticate only those exact local absences. Every required/other HTTP error
 // and every shader/runtime console error still fails this bounded route.
 for(const request of result.failed_requests){
  // The radio check's one deliberately failing MOCKED station endpoint.
  if(args.includes('--radio')&&request.status===404&&request.url===result.radio_mock?.failing){(result.radio_mock.expected_404??=[]).push(request);continue;}
  const url=new URL(request.url),optional=args.includes('--source-world')&&url.origin===new URL(owned).origin&&new RegExp('^/data/'+area+'_now/(?:landmarks\\.json|tiles/\\d+_\\d+\\.passages\\.json\\.gz)$').test(url.pathname);
  assert(request.status===404&&optional&&!existsSync(join(assets,url.pathname.slice(1))),JSON.stringify(request));
  result.optional_asset_misses.push({...request,scope:url.pathname.endsWith('landmarks.json')?'no authored replacement catalogue':'coarse blocked; passage overlay unavailable'});
 }
 assert(result.console_404_count<=result.optional_asset_misses.length+(result.radio_mock?.expected_404?.length??0),'unattributed HTTP404 console error');
 assert(!result.errors.length,result.errors.join('\n'));result.passed=true;result.server_log=log;
}catch(error){result.error=error.stack;
 // Preserve the actual host admission reason at a failure; the last drawn
 // state can predate an asynchronous resize or context-recovery transaction.
 try{result.failure_host=await browser?.contexts()[0]?.pages()[0]?.evaluate(()=>({context:globalThis.__rust?.contextStatus(),state:globalThis.__rust?.status(),graphics:globalThis.__rust?.status()?.graphics,message:document.querySelector('#message')?.textContent}));}catch{/* Keep the original error if the page itself is gone. */}
}
finally{await browser?.close();if(server){server.kill();await sleep(100);}slot?.out();writeFileSync(join(out,'result.json'),JSON.stringify(result,null,2));}
console.log(JSON.stringify({passed:result.passed,backend,out,error:result.error,adapter:result.adapter}));if(!result.passed)process.exitCode=1;
