import {routePagesReady} from './rust-route-pages.mjs';
import{auditRoadSigns,checkRoadSigns,roadSignStatus,roadSignCapture}from'./rust-standing-signs-check.mjs';
import{auditRoadPaint,checkRoadPaint,roadPaintStatus,roadPaintCapture}from'./rust-road-paint-check.mjs';
import{auditZebras,checkZebras,zebraStatus,zebraCapture}from'./rust-zebra-check.mjs';
import{auditSportsGround,checkSportsGround,sportsStatus,sportsCapture}from'./rust-sports-ground-check.mjs';
import{auditUtilityCovers,checkUtilityCovers,utilityStatus,utilityCapture}from'./rust-utility-covers-check.mjs';
import{auditMappedFences,checkMappedFences,waitFences,fenceCapture}from'./rust-mapped-fences-check.mjs';
import{auditStaticTram,checkStaticTram,staticTramCapture,waitStaticTram}from'./rust-static-tram-check.mjs';
import{nearestFrontDoor}from'./rust-courier-smoke.mjs';
import{startupStockPlan,checkStartupInputs}from'./rust-startup-stock-check.mjs';
import{bindWeatherPicture,weatherFrameJSON,checkWeather,checkRemainingWeather,weatherStatus,weatherCapture,waitWeather}from'./rust-weather-check.mjs';
import{auditLandUse,landUseStatus,landUseCapture,waitLandUse,groundLandEye}from'./rust-land-use-check.mjs';
// Playable native integration, not a performance or audible-loudness qualification.
// Build the current release first, then: node scripts/rust-route-smoke.mjs
// Optional --binary=PATH. The only launched game is this script's owned child.
// --bins-check adds an ordinary pedestrian inspection to the noon route.
// --fast --fast-control-batch=6 holds only cruise pursuit inputs for <=6 real1/60 steps.
// --self-test-bins checks only source inputs/observer logic, without launching.
import{auditStandingTrees,checkStandingTrees,waitStanding,standingCapture}from'./rust-standing-trees-check.mjs';
import {spawn} from 'node:child_process';
import {mkdirSync, writeFileSync, readFileSync, existsSync, statSync} from 'node:fs';
import {createServer} from 'node:net';
import {createHash} from 'node:crypto';
import {join, resolve} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {fixedStepper,validateReadinessFaults} from './rust-fixed-steps.mjs';
import {auditShopSigns,checkShopSigns,checkShopSignsStatus,checkShopSignsCapture} from './rust-shop-signs-check.mjs';
import {auditPaint,checkPaint,checkPaintStatus,checkPaintCapture} from './rust-paint-check.mjs';
import {auditMetalwork,checkMetalwork,checkMetalworkStatus,checkMetalworkCapture} from './rust-metalwork-check.mjs';
import {auditFinish,checkFinish,checkFinishStatus,checkFinishCapture} from './rust-finish-check.mjs';
import {auditMasonry,checkMasonry,checkMasonryStatus,checkMasonryCapture} from './rust-masonry-check.mjs';
import {auditPavement,checkPavement,checkPavementCapture,waitForPavement} from './rust-pavement-check.mjs';
import{auditPavedGround,checkPavedGround,checkPavedGroundCapture,waitForPavedGround}from'./rust-paved-ground-check.mjs';
import {auditAsphalt,checkAsphalt,checkAsphaltCapture} from './rust-asphalt-check.mjs';
import {auditFootShade,checkFootShade,checkFootShadeCapture,waitForFootShade} from './rust-foot-shade-check.mjs';
import {checkRadio,checkTrafficRadio,enterTrafficRadio,trafficRadioFlags,trafficRadioCommand,trafficRadioReply,zeroRadioGain,validateLiveRadioArguments,selfTestTrafficRadio,selfTestRadioReceipts} from './rust-smoke-radio.mjs';
import {acceptedRenderSamples,checkFirstPerson,retainedFirstPerson,checkGroundSpacing,checkStreetDistance,checkManualQuality} from './rust-first-person-check.mjs';
import {checkStartScreen} from './rust-start-screen-check.mjs';
import {checkPointerSettings} from './rust-ui-pointer-check.mjs';
import {sourceValidator} from './rust-cycle-mount-smoke.mjs';
import {pursuit as drivePursuit,cruiseStepCount} from './rust-driving-controls.mjs';
import {observePhoto,selfTest as selfTestPhoto} from './rust-photo-check.mjs';
import {padStepper,observePadFoot,observePadDriving} from './rust-gamepad-check.mjs';
import {observe as observeR1,audit as auditR1,selfTest as selfTestR1,checkFacadeCapture} from './rust-rapier-r1-check.mjs';

const root = resolve(import.meta.dirname, '..');
validateLiveRadioArguments(process.argv.slice(2)); // Before binary IO, evidence, lock or child.
// CPU-only source/observer checks must not read a binary, acquire a game lock or spawn.
if(process.argv.includes('--self-test-radio-traffic')){selfTestTrafficRadio();await selfTestRadioReceipts();process.exit(0);}
if(process.argv.includes('--self-test-utility-covers')){console.log(JSON.stringify(auditUtilityCovers(root),null,2));process.exit(0);}
if(process.argv.includes('--self-test-mapped-fences')) {console.log(JSON.stringify(auditMappedFences(root),null,2));process.exit(0);}
if(process.argv.includes('--self-test-static-tram')) {console.log(JSON.stringify(auditStaticTram(root),null,2));process.exit(0);}
if(process.argv.includes('--self-test-photo')) {selfTestPhoto();process.exit(0);}
if(process.argv.includes('--self-test-control-batch')) { await selfTestControlBatch(); process.exit(0); }
if(process.argv.includes('--self-test-rapier-r1')) {selfTestR1();process.exit(0);}
if(process.argv.includes('--self-test-bins')) { selfTestBins(); process.exit(0); }
if(process.argv.includes('--self-test-recovery')) { selfTestRecovery(); process.exit(0); }
const option = name => process.argv.slice(2).find(a => a.startsWith(`--${name}=`))?.slice(name.length + 3);
const viewport=option('viewport')??'960x640';
assert(['960x640','1280x800'].includes(viewport),'bounded review viewport must be960x640 or1280x800');
const [viewportWidth,viewportHeight]=viewport.split('x');
const binary = resolve(root, option('binary') ?? `rust/target/release/sop-native${process.platform === 'win32' ? '.exe' : ''}`);
const facadeCache = option('facade-cache');
const deviceLoss = process.argv.includes('--device-loss');
const rapierCheck=process.argv.includes('--rapier-r1-check');
const rapierNeighborCheck=process.argv.includes('--rapier-r1-neighbor-check');
assert(!rapierNeighborCheck||rapierCheck,'--rapier-r1-neighbor-check requires --rapier-r1-check');
const fast = process.argv.includes('--fast')||rapierCheck;
const gamepadCheck=process.argv.includes('--gamepad-check');
assert(!gamepadCheck||fast,'controller practical check requires --fast silent fixed-step mode');
let gamepadReceipt;
const weatherLive=process.argv.includes('--weather-live');const weatherMore=process.argv.includes('--weather-more');assert(!weatherLive||weatherMore,'live check reuses --weather-more');const weatherExpected=weatherMore?'storm':'snow';
const weatherCheck=process.argv.includes('--weather-check')||weatherMore;let weatherReceipt=null;const weatherEvidence=()=>weatherCheck?{receipt:weatherReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-weather-check.mjs',import.meta.url))).digest('hex')}:undefined;
const photoCheck=process.argv.includes('--photo-check');let photoReceipt;
assert(!photoCheck||fast,'Photo correctness requires --fast silent fixed-step mode');
const fastControlBatch = controlBatchOption(process.argv.slice(2));
const cruiseStats={limit:fastControlBatch,control_updates:0,physics_steps:0,rpc_requests:0,simulated_seconds:0,requested_counts:Array(7).fill(0)};
const binaryHash = createHash('sha256').update(readFileSync(binary)).digest('hex');
const radioTrafficCheck=process.argv.includes('--radio-traffic-check');
const radioRetirementTail=process.argv.includes('--radio-retirement-tail');
assert(!radioRetirementTail||radioTrafficCheck,'--radio-retirement-tail extends only --radio-traffic-check');
const radioCheck = process.argv.includes('--radio-check')||radioTrafficCheck;
const radioTrafficCache=option('near-traffic-cache');
assert(!radioTrafficCheck||radioTrafficCache,'--radio-traffic-check requires the authentic --near-traffic-cache');
assert(!radioTrafficCache||radioTrafficCheck,'this carrier uses --near-traffic-cache only for --radio-traffic-check');
if(radioTrafficCache)assert(statSync(resolve(root,radioTrafficCache)).size<=32*1024*1024,'bounded authentic Source car bank');
const radioTrafficInput=radioTrafficCache?{path:resolve(root,radioTrafficCache),bytes:statSync(resolve(root,radioTrafficCache)).size,
  sha256:createHash('sha256').update(readFileSync(resolve(root,radioTrafficCache))).digest('hex')}:null;
const shopSignsCheck=process.argv.includes('--shop-sign-check');
assert(!shopSignsCheck||(facadeCache&&option('seed-profile')),'--shop-sign-check requires genuine noon --seed-profile and --facade-cache');
const shopSignsSource=shopSignsCheck?auditShopSigns(resolve(root,facadeCache)):null;
const shopSignsObserverSha=shopSignsCheck?createHash('sha256').update(readFileSync(new URL('./rust-shop-signs-check.mjs',import.meta.url))).digest('hex'):null;
let shopSignsReceipt=null;
const shopSignsEvidence=()=>shopSignsCheck?{source:shopSignsSource,observer_sha256:shopSignsObserverSha,receipt:shopSignsReceipt}:undefined;
const paintCheck=process.argv.includes('--paint-check');
assert(!paintCheck||(facadeCache&&option('seed-profile')),'--paint-check requires genuine noon --seed-profile and --facade-cache');
const paintSource=paintCheck?auditPaint(resolve(root,facadeCache)):null;
const paintObserverSha=paintCheck?createHash('sha256').update(readFileSync(new URL('./rust-paint-check.mjs',import.meta.url))).digest('hex'):null;
let paintReceipt=null;
const paintEvidence=()=>paintCheck?{source:paintSource,observer_sha256:paintObserverSha,receipt:paintReceipt}:undefined;
const metalworkCheck=process.argv.includes('--metalwork-check');
assert(!metalworkCheck||(facadeCache&&option('seed-profile')),'--metalwork-check requires genuine noon --seed-profile and --facade-cache');
const metalworkSource=metalworkCheck?auditMetalwork(resolve(root,facadeCache)):null;
const metalworkObserverSha=metalworkCheck?createHash('sha256').update(readFileSync(new URL('./rust-metalwork-check.mjs',import.meta.url))).digest('hex'):null;
let metalworkReceipt=null;
const metalworkEvidence=()=>metalworkCheck?{source:metalworkSource,observer_sha256:metalworkObserverSha,receipt:metalworkReceipt}:undefined;
const finishCheck=process.argv.includes('--finish-check');
assert(!finishCheck||(facadeCache&&option('seed-profile')),'--finish-check requires genuine noon --seed-profile and --facade-cache');
const finishSource=finishCheck?auditFinish(resolve(root,facadeCache)):null;
const finishObserverSha=finishCheck?createHash('sha256').update(readFileSync(new URL('./rust-finish-check.mjs',import.meta.url))).digest('hex'):null;
let finishReceipt=null;
const finishEvidence=()=>finishCheck?{source:finishSource,observer_sha256:finishObserverSha,receipt:finishReceipt}:undefined;
const landUseCheck=process.argv.includes('--land-use-check');const landUseSource=landUseCheck?auditLandUse(root):null;let landUseReceipt=null;let landGroundEye=null;const landUseObserverSha=landUseCheck?createHash('sha256').update(readFileSync(new URL('./rust-land-use-check.mjs',import.meta.url))).digest('hex'):null;const landUseEvidence=()=>landUseCheck?{source:landUseSource,observer_sha256:landUseObserverSha,receipt:landUseReceipt}:undefined;
const fencesCheck=process.argv.includes('--mapped-fences-check');const fencesSource=fencesCheck?auditMappedFences(root):null;let fencesReceipt=null;const fencesEvidence=()=>fencesCheck?{source:fencesSource,receipt:fencesReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-mapped-fences-check.mjs',import.meta.url))).digest('hex')}:undefined;
const staticTramCheck=process.argv.includes('--static-tram-check');assert(!staticTramCheck||option('seed-profile'),'--static-tram-check requires genuine noon --seed-profile');const staticTramSource=staticTramCheck?auditStaticTram(root):null;let staticTramReceipt=null;const staticTramEvidence=()=>staticTramCheck?{source:staticTramSource,receipt:staticTramReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-static-tram-check.mjs',import.meta.url))).digest('hex')}:undefined;
const standingCheck=process.argv.includes('--standing-trees-check')||landUseCheck;const standingSource=standingCheck?auditStandingTrees(root):null;let standingReceipt=null;const standingObserverSha=standingCheck?createHash('sha256').update(readFileSync(new URL('./rust-standing-trees-check.mjs',import.meta.url))).digest('hex'):null;const standingEvidence=()=>standingCheck?{source:standingSource,observer_sha256:standingObserverSha,receipt:standingReceipt}:undefined;
const roadSignsCheck=process.argv.includes('--standing-signs-check');assert(!roadSignsCheck||option('seed-profile'),'--standing-signs-check requires actual Home Foot seed');const roadSignsSource=roadSignsCheck?auditRoadSigns(root):null;let roadSignsReceipt=null;const roadSignsEvidence=()=>roadSignsCheck?{source:roadSignsSource,receipt:roadSignsReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-standing-signs-check.mjs',import.meta.url))).digest('hex')}:undefined;
const roadPaintCheck=process.argv.includes('--road-paint-check');assert(!roadPaintCheck||option('seed-profile'),'--road-paint-check requires actual Home Foot seed');const roadPaintSource=roadPaintCheck?auditRoadPaint(root):null;let roadPaintReceipt=null;const roadPaintEvidence=()=>roadPaintCheck?{source:roadPaintSource,receipt:roadPaintReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-road-paint-check.mjs',import.meta.url))).digest('hex')}:undefined;
const zebraCheck=process.argv.includes('--zebra-check');assert(!zebraCheck||option('seed-profile'),'--zebra-check requires genuine Home Foot seed');const zebraSource=zebraCheck?auditZebras(root):null;let zebraReceipt=null;const zebraEvidence=()=>zebraCheck?{source:zebraSource,receipt:zebraReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-zebra-check.mjs',import.meta.url))).digest('hex')}:undefined;
const sportsGroundCheck=process.argv.includes('--sports-ground-check');assert(!sportsGroundCheck||option('seed-profile'),'--sports-ground-check requires genuine Home Foot seed');const sportsSource=sportsGroundCheck?auditSportsGround(root):null;let sportsReceipt=null;const sportsEvidence=()=>sportsGroundCheck?{source:sportsSource,receipt:sportsReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-sports-ground-check.mjs',import.meta.url))).digest('hex')}:undefined;
const utilityCoversCheck=process.argv.includes('--utility-covers-check');assert(!utilityCoversCheck||option('seed-profile'),'--utility-covers-check requires genuine noon --seed-profile');const utilitySource=utilityCoversCheck?auditUtilityCovers(root):null;let utilityReceipt=null;const utilityEvidence=()=>utilityCoversCheck?{source:utilitySource,receipt:utilityReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-utility-covers-check.mjs',import.meta.url))).digest('hex')}:undefined;
const manualQualityCheck=process.argv.includes('--manual-quality-check');let manualQualityReceipt=null;
const groundSpacingCheck=process.argv.includes('--ground-spacing-check');
assert(!groundSpacingCheck||option('seed-profile'),'--ground-spacing-check uses the genuine saved Home Foot');
let groundSpacingReceipt=null;
const streetDistanceCheck=process.argv.includes('--view-distance-check');assert(!streetDistanceCheck||option('seed-profile'),'--view-distance-check requires the genuine saved Home Foot');let streetDistanceReceipt=null;
const streetDistanceSource=streetDistanceCheck?Object.fromEntries(['src/graphics.ts','src/settings.ts','src/tiles.ts','rust/crates/sop-world/src/streaming/street_view.rs','rust/crates/sop-native/src/native_view_distance.rs','rust/crates/sop-native/src/streaming/view_distance.rs','rust/crates/sop-render/src/source_host.rs','rust/crates/sop-render/src/pages.rs','rust/crates/sop-app/src/persistence/graphics.rs','rust/crates/sop-app/src/settings.rs'].map(p=>[p,createHash('sha256').update(readFileSync(join(root,p))).digest('hex')])):undefined;
const streetDistanceEvidence=()=>streetDistanceCheck?{...streetDistanceReceipt,source:streetDistanceSource}:undefined;
const groundSpacingSources=groundSpacingCheck?Object.fromEntries(['src/graphics.ts','src/streetQuality.ts','src/settings.ts','src/tileWorker.ts','rust/crates/sop-app/src/settings.rs','rust/crates/sop-app/src/persistence/graphics.rs','rust/crates/sop-native/src/native_graphics_settings.rs','rust/crates/sop-native/src/streaming/ground_spacing.rs','rust/crates/sop-world/src/ground_quality.rs','rust/crates/sop-world/src/bounded/physics/ground_render.rs'].map(p=>[p,createHash('sha256').update(readFileSync(join(root,p))).digest('hex')])):undefined;
const groundSpacingEvidence=()=>groundSpacingCheck?{...groundSpacingReceipt,source:groundSpacingSources}:undefined;
const pavedGroundCheck=process.argv.includes('--paved-ground-check');
assert(!pavedGroundCheck||option('seed-profile'),'--paved-ground-check requires genuine noon --seed-profile');
const pavedGroundSource=pavedGroundCheck?auditPavedGround(root):null;let pavedGroundReceipt=null;
const pavedGroundObserverSha=pavedGroundCheck?createHash('sha256').update(readFileSync(new URL('./rust-paved-ground-check.mjs',import.meta.url))).digest('hex'):null;
const pavedGroundEvidence=()=>pavedGroundCheck?{source:pavedGroundSource,observer_sha256:pavedGroundObserverSha,receipt:pavedGroundReceipt}:undefined;
const pavementCheck=process.argv.includes('--pavement-check');
assert(!pavementCheck||option('seed-profile'),'--pavement-check requires genuine noon --seed-profile');
const pavementSource=pavementCheck?auditPavement(root):null;
const pavementObserverSha=pavementCheck?createHash('sha256').update(readFileSync(new URL('./rust-pavement-check.mjs',import.meta.url))).digest('hex'):null;
let pavementReceipt=null;
const pavementEvidence=()=>pavementCheck?{source:pavementSource,observer_sha256:pavementObserverSha,receipt:pavementReceipt}:undefined;
const asphaltCheck=process.argv.includes('--asphalt-check');
assert(!asphaltCheck||option('seed-profile'),'--asphalt-check requires genuine noon --seed-profile');
const asphaltSource=asphaltCheck?auditAsphalt(root):null;
const asphaltObserverSha=asphaltCheck?createHash('sha256').update(readFileSync(new URL('./rust-asphalt-check.mjs',import.meta.url))).digest('hex'):null;
let asphaltReceipt=null;
const asphaltEvidence=()=>asphaltCheck?{source:asphaltSource,observer_sha256:asphaltObserverSha,receipt:asphaltReceipt}:undefined;
const footShadeCheck=process.argv.includes('--foot-shade-check');
assert(!footShadeCheck||(facadeCache&&option('seed-profile')),'--foot-shade-check requires genuine noon --seed-profile and --facade-cache');
const footShadeSource=footShadeCheck?auditFootShade(resolve(root,facadeCache)):null;
const footShadeObserverSha=footShadeCheck?createHash('sha256').update(readFileSync(new URL('./rust-foot-shade-check.mjs',import.meta.url))).digest('hex'):null;
let footShadeReceipt=null;
const footShadeEvidence=()=>footShadeCheck?{source:footShadeSource,observer_sha256:footShadeObserverSha,receipt:footShadeReceipt}:undefined;
const masonryCheck=process.argv.includes('--masonry-check');
assert(!masonryCheck||(facadeCache&&option('seed-profile')),'--masonry-check requires genuine noon --seed-profile and --facade-cache');
const masonrySource=masonryCheck?auditMasonry(resolve(root,facadeCache)):null;
const masonryObserverSha=masonryCheck?createHash('sha256').update(readFileSync(new URL('./rust-masonry-check.mjs',import.meta.url))).digest('hex'):null;
let masonryReceipt=null;
const masonryEvidence=()=>masonryCheck?{source:masonrySource,observer_sha256:masonryObserverSha,receipt:masonryReceipt}:undefined;
const firstPersonCheck = process.argv.includes('--first-person-check');
// Opt-in Source start screen after the final exit save: Continue, then a new game.
const startScreenCheck = process.argv.includes('--start-screen-check');
const pointerCheck=process.argv.includes('--pointer-ui');let pointerReceipt;
let startScreenReceipt;
let firstPersonReceipt;
const occupiedRestoreCheck = process.argv.includes('--occupied-restore-check');
const wireCheck = process.argv.includes('--wire-check');
const cockpitCheck = process.argv.includes('--cockpit-check');
const audioRangeCheck = process.argv.includes('--audio-range-check');
assert(!photoCheck||(!rapierCheck&&!radioCheck&&!occupiedRestoreCheck),'--photo-check uses the complete ordinary route branch');
const binsCheck = process.argv.includes('--bins-check');
const menuLang = option('menu-lang');
const seedProfile = option('seed-profile');
// Reuse accepted route evidence when only modal controls/start-screen wiring changed.
const uiOnly = process.argv.includes('--ui-only');
const seedGraphics = process.argv.includes('--seed-graphics');
assert(!seedGraphics || (uiOnly && (firstPersonCheck || manualQualityCheck) && seedProfile),
  '--seed-graphics is an opt-in canonical preference input for the existing saved-foot settings route');
const graphicsInputs = {};
assert(!uiOnly || (fast && seedProfile && (firstPersonCheck || pointerCheck || groundSpacingCheck || streetDistanceCheck || manualQualityCheck)
  && !rapierCheck && !radioCheck && !occupiedRestoreCheck && !gamepadCheck
  && !asphaltCheck && !pavementCheck && !pavedGroundCheck && !standingCheck
  && !fencesCheck && !staticTramCheck && !footShadeCheck && !binsCheck && !weatherCheck),
  '--ui-only requires a genuine noon foot seed, --fast and affected controls; no content/drive acceptance');
assert(!menuLang || menuLang === 'cs', 'this observer supports a canonical Czech menu preference');
assert(!(fast && radioCheck), 'live radio requires real output and wall time');
assert(!(radioCheck && occupiedRestoreCheck), 'select one occupied restore scenario');
assert(!firstPersonCheck||(!radioCheck&&!occupiedRestoreCheck),
  '--first-person-check uses the complete walking/driving route');
assert(!binsCheck || (seedProfile && !radioCheck && !occupiedRestoreCheck),
  '--bins-check requires a genuine noon --seed-profile and the complete route branch');
assert(!rapierCheck||(seedProfile&&!binsCheck&&!radioCheck&&!occupiedRestoreCheck&&!gamepadCheck&&!masonryCheck&&!asphaltCheck&&!pavementCheck&&!pavedGroundCheck&&!standingCheck&&!fencesCheck&&!staticTramCheck&&!footShadeCheck&&!firstPersonCheck&&!wireCheck&&!paintCheck&&!finishCheck&&!metalworkCheck&&!shopSignsCheck),
  "--rapier-r1-check requires a genuine noon seed and its bounded physics branch; authenticated fine facades are optional");
const binReference = binsCheck||rapierCheck ? readBinReference() : null;
const r1Inputs=rapierCheck?auditR1(root,facadeCache?resolve(root,facadeCache):null):null;
const binCaptures = [];
const expectedSamples = Number(option('samples') ?? 4);
const liveSamples = new Set();
function routeSamples(s) {
  const auto = s.settings?.graphics?.view?.choice === 'auto';
  const samples = auto || radioTrafficCheck ? acceptedRenderSamples(s) : expectedSamples;
  if (option('samples') !== undefined) assert.equal(samples, expectedSamples, 'explicit sample count');
  return samples;
}
const out = join(root, 'docs/evidence/rust-playable-route', `${Date.now()}-${process.pid}`);
assert(!existsSync(out), 'fresh evidence only');
mkdirSync(out, {recursive: true});
const profile = join(out, 'profile');
let seedHash;
if(seedProfile) {
  const raw=readFileSync(join(resolve(root,seedProfile),'kv-736176653a68616e643a31.json'));
  assert(raw.length<=1024*1024,'source seed byte bound');
  const seed=(await sourceValidator()).upgrade(JSON.parse(raw));
  assert(seed&&seed.v===2&&seed.area==='ujezd'&&seed.car===null&&seed.clock===43200,
    'supply a genuine noon on-foot Újezd hand:1 seed');
  mkdirSync(profile,{recursive:true});
  writeFileSync(join(profile,'kv-736176653a68616e643a31.json'),raw);
  seedHash=createHash('sha256').update(raw).digest('hex');
  if(seedGraphics)for(const key of ['graphics','graphicsCustom']){
    const name=`kv-${Buffer.from(key).toString('hex')}.json`;
    const input=join(resolve(root,seedProfile),name);
    if(!existsSync(input))continue;
    assert(statSync(input).size<=16*1024,'bounded canonical graphics preference input');
    const value=readFileSync(input);
    writeFileSync(join(profile,name),value);
    graphicsInputs[key]={bytes:value.length,sha256:createHash('sha256').update(value).digest('hex')};
  }
}
const index = JSON.parse(readFileSync(join(root, 'public/data/ujezd_now/index.json')));
const radioStartupPlan=radioTrafficCheck?await startupStockPlan(join(root,'public/data/ujezd_now'),index,[2.7,-184]):null;
let radioStartupReceipt=null;
const tileAt = (x, y) => `${Math.floor((x + index.origin[0]) / index.tile)}_${Math.floor((y + index.origin[1]) / index.tile)}`;
const sleep = ms => new Promise(r => setTimeout(r, ms));
const trace = [], tiles = new Set(), children = [];
let active, last;
const slot = await checkIn('bench', 'Exclusive native playable Prague route correctness (no timing)');
await slot.take();

function record(label, s = last) {
  assert(trace.length < 120, 'bounded milestone trace exhausted');
  trace.push({label, run: active?.number, frame: s.frames, tile: tileAt(...actor(s)),
    game: {driving: s.game.driving, paused: s.game.paused, elapsed: s.game.elapsed,
      walker: [s.game.walker.x, s.game.walker.y, s.game.walker.h],
      car: [s.game.car.x, s.game.car.y, s.game.car.h], speed: speed(s),
      collisions: s.game.collisions, walked: s.game.distance_walked, driven: s.game.distance_driven},
    ground: {ready: s.ground_ready, blocked: s.blocked, height: s.ground},
    follow: s.follow_camera, settings: s.audio_settings, first_person:firstPersonCheck?s.first_person_settings:undefined, audio: {device: s.audio.device,
      on: s.audio_on, context: s.audio_context, foreground: s.audio.foreground_submission},
    preferences: s.audio_preferences, facades: s.facades, stone_material: s.stone_material, wires: s.wires, cockpit:s.cockpit,
    bins: binsCheck||rapierCheck ? s.bins : undefined,
    road_paint:roadPaintCheck?s.road_paint:undefined,road_markings:zebraCheck?s.road_markings:undefined,sports_ground:sportsGroundCheck?s.sports_ground:undefined,land_use_material:sportsGroundCheck?s.land_use_material:undefined,utility_covers:utilityCoversCheck?s.utility_covers:undefined,physics: rapierCheck||utilityCoversCheck?s.physics:undefined, tile_errors:rapierCheck?s.tile_errors:undefined,
    save: s.save, progress: s.progress});
}
const actor = s => s.game.driving ? [s.game.car.x, s.game.car.y] : [s.game.walker.x, s.game.walker.y];
const speed = s => Math.hypot(s.game.car.vx, s.game.car.vy);
function valid(s) {
  if(radioTrafficCheck)validateReadinessFaults(s);
  assert.equal(s.handling, 'physical');
  assert.equal(s.shared_lighting.hdr_samples, routeSamples(s), 'unexpected live HDR sample count');
  liveSamples.add(s.shared_lighting.hdr_samples);
  assert(s.ground_ready, 'active actor ground became unavailable');
  assert(!s.blocked && Number.isFinite(s.ground), 'active actor entered blocked/invalid ground');
  assert(s.follow_camera, 'current native follow-camera diagnostics are required');
  assert.equal(s.follow_camera.error, null, 'native chase camera failed');
  if(!s.photo?.active)assert(!s.camera_blocked, 'native camera entered blocked ground'); // Source free Photo may look over real buildings.
  if(!rapierCheck)assert.equal(s.game.collisions, 0, 'unintended route collision');
  assert(s.detailed_avatar.gpu_ready, 'detailed avatar disappeared');
  if(rapierCheck){
    if(s.physics?.error)assert.fail(`R1: ${s.physics.error}`);
    for(const error of s.tile_errors??[])if(s.physics?.required?.some(t=>t[0]===error.ticket.tile[0]&&t[1]===error.ticket.tile[1]))assert.fail(`required R1 surface failed: ${JSON.stringify(error)}`);
  }else if (s.tile_errors?.length) assert.fail(`streamed tile errors: ${JSON.stringify(s.tile_errors)}`);
  if(binsCheck) checkBinErrors(s);
  const tile = tileAt(...actor(s));
  if (!tiles.has(tile)) { tiles.add(tile); record(`entered-${tile}`, s); }
  return s;
}
async function call(value) {
  assert(active?.confirmed && !active.exited, 'only a confirmed owned child may receive commands');
  last = await send(value, active.port);
  // A zero-step preparation receipt must still surface a real required-source
  // failure immediately; waiting does not authorize hiding it until timeout.
  if(rapierCheck&&last.physics?.io?.upgrade?.error)
    assert.fail(`required R1 capture upgrade failed: ${last.physics.io.upgrade.error}`);
  return last;
}
async function ready(label) {
  const until = Date.now() + 90000;
  while (Date.now() < until) {
    assert(!active.exited, active.log);
    const s = await call({op: 'status'});
    if (s.ready && s.graphics?.ready && !s.graphics.initializing && !s.restoring && s.ground_ready
      && (rapierCheck?s.physics?.ready:routePagesReady(s)) && !s.save.busy
      && (!wireCheck || wireReady(s)) && (!binsCheck || binsReady(s))) {
      valid(s); record(label, s); return s;
    }
    if(binsCheck) checkBinErrors(s);
    if(rapierCheck&&s.physics?.error)throw Error(`R1 preparation failed: ${s.physics.error}`);
    await sleep(50);
  }
  throw Error(`native readiness timeout: ${label}`);
}
function readBinReference() {
  const files={
    index:'public/data/ujezd_now/index.json', catalogue:'public/data/ujezd_now/street-furniture.json',
    survey:'public/data/ujezd_now/lamps.bin.gz', tile:'public/data/ujezd_now/tiles/2_1.json',
    heights:'public/data/ujezd_now/tiles/2_1.height.bin.gz',
    fixed:'rust/assets/furniture-fixed-v1.bin', fixedMeta:'rust/assets/furniture-fixed-v1.json',
    paving:'rust/assets/furniture-paving-v2.bin', pavingMeta:'rust/assets/furniture-paving-v2.json',
    geometry:'rust/assets/furniture-bins-v1.bin.gz', metadata:'rust/assets/furniture-bins-v1.json',
    atlas:'public/furniture-surfaces.webp', observer:'scripts/rust-route-smoke.mjs',
  };
  const raw={};const hashes={};
  for(const [key,path] of Object.entries(files)) {
    const file=join(root,path);assert(statSync(file).size<=16*1024*1024,'bounded source input');
    raw[key]=readFileSync(file);hashes[key]={path,bytes:raw[key].length,sha256:createHash('sha256').update(raw[key]).digest('hex')};
  }
  const source=JSON.parse(raw.catalogue),index=JSON.parse(raw.index),tile=JSON.parse(raw.tile),model=JSON.parse(raw.metadata);
  const fixed=JSON.parse(raw.fixedMeta);
  assert.equal(hashes.fixed.sha256,fixed.sha256);
  assert.equal(hashes.fixed.bytes,190512);
  assert.deepEqual(fixed.meshes.map(m=>[m.kind,m.count,m.stride]),[[13,252,44],[16,2736,44],[18,1224,44],[13,36,36],[16,72,36],[18,36,36]]);
  const paving=JSON.parse(raw.pavingMeta);
  assert.equal(hashes.paving.sha256,paving.sha256);
  assert.equal(hashes.paving.bytes,60144);
  assert.deepEqual(paving.meshes.map(m=>[m.kind,m.count,m.stride]),[[14,72,44],[19,1236,44],[14,36,36],[19,36,36]]);
  assert.equal(source.kinds[0],'bin');assert.equal(model.kind,1);
  assert.deepEqual(model.counts,[3984,108]);assert.deepEqual(model.strides,[44,36]);
  assert.equal(hashes.atlas.sha256,model.atlas.sha256,'actual source atlas changed');
  const expected=[[905,80.6,-206,93],[906,81.3,-214.2,92],[826,-6,-158.8,272]];
  const rows=expected.map(([row,x,y,angle])=>{
    assert.deepEqual(source.points[row],[x,y,0,angle],'actual mapped row changed: re-audit route instead of inventing placement');
    const point=[Math.fround(x),Math.fround(y)],degrees=Math.fround(angle);
    assert.equal(`${Math.floor((point[0]+index.origin[0])/index.tile)}_${Math.floor((point[1]+index.origin[1])/index.tile)}`,'2_1');
    return {row,raw:source.points[row],point,degrees,eligible:row!==826};
  });
  // Current 2_1 has no authored solid replacement. Its real fallback outlines
  // make the road crossing clear; live support/collision checks remain authoritative.
  assert(!Object.hasOwn(tile,'solid'),'source solid policy changed: re-audit this walking corridor');
  const walkingPoint=[78,-211];
  const ring=(p,r)=>{let inside=false;for(let i=0,j=r.length-1;i<r.length;j=i++) {
    const a=r[i],b=r[j];if((a[1]>p[1])!==(b[1]>p[1])&&p[0]<(b[0]-a[0])*(p[1]-a[1])/(b[1]-a[1])+a[0])inside=!inside;
  }return inside;};
  const polygon=(p,r)=>ring(p,r[0])&&!r.slice(1).some(h=>ring(p,h));
  assert(!tile.buildings.some(b=>(b.minh??0)<3&&polygon(walkingPoint,b.rings)),'walking target is in a real building');
  assert(tile.roads.road.some(r=>polygon(walkingPoint,r)),'audited target left the actual road');
  for(const r of rows.filter(r=>r.eligible))assert(tile.roads.pavement.some(p=>polygon(r.point,p)),'actual bin no longer lies on source pavement');
  assert(tile.roads.road.some(p=>polygon(rows[2].point,p)),'rejected spawn row is no longer covered by the source road');
  return {profile:'mapped_bins_only',files:hashes,source_model:model,rows,walking_point:walkingPoint,
    source_wear:1,source_solid_present:false,scope:'source rows/provenance and outline audit; live World support/collision still required'};
}
function checkBinErrors(s) {
  const b=s.bins;
  if(s.ready)assert(b,'--bins-check requires the native bin status contract');
  if(!b)return;
  for(const [where,error] of [['source',b.source_error],['view',b.view_error],['catalogue',b.cpu?.catalogue_error],['gpu',b.gpu?.error]])
    assert(!error,`bins ${where}: ${JSON.stringify(error)}`);
  for(const t of b.cpu?.tiles??[])assert(t.ready&&!t.error,`bins tile receipt failed: ${JSON.stringify(t)}`);
}
function binsReady(s) {
  checkBinErrors(s);const b=s.bins,c=b?.cpu;
  const t=c?.tiles?.find(t=>t.ticket.tile[0]===2&&t.ticket.tile[1]===1);
  return c?.requested&&c.profile==='source_furniture_bins'&&c.catalogue_rows>0&&c.catalogue_bytes>0
    &&t?.ready&&t.rows.includes(905)&&t.rows.includes(906)&&!t.rows.includes(826)
    &&b.source_cpu_bytes>0&&b.gpu?.ready&&b.gpu.bytes===1642836+60144+190512+4096*64&&b.gpu.cpu_bytes>0;
}
function binResources(s) {
  assert(binsReady(s),'authentic bin catalogue, eligible2_1 receipts and source GPU bank not ready');
  const b=s.bins;
  return {source_cpu_bytes:b.source_cpu_bytes,catalogue_rows:b.cpu.catalogue_rows,
    catalogue_bytes:b.cpu.catalogue_bytes,gpu_bytes:b.gpu.bytes,renderer_cpu_bytes:b.gpu.cpu_bytes};
}
function checkBinDraw(s,view,row,samples) {
  binResources(s);const f=s.bins.gpu.frame,d=s.capture_draw;
  assert.equal(s.capture_samples,samples);
  assert(f.visible>0,'actual source bin frame is empty');
  // rows is deliberately only the first eight, not the complete visible ID list.
  // A larger cohort needs image review; do not hot-sort it to satisfy an observer.
  if(f.visible<=8)assert(f.rows.slice(0,f.visible).includes(row),'actual target source row was not in the complete small visible frame');
  assert.equal(f.street,view!=='overhead','source bin LOD does not match the actual camera view');
  assert(d?.furniture_bin_draws>0&&d.furniture_bin_instances===f.visible,'capture did not submit the published bin instances');
  assert.equal(f.fixed_visible.length,3);
  assert.equal(f.fixed_candidates.length,3);
  assert(f.fixed_candidates[2]>=1,'missing actual 2_1 drinking fountain');
  for(const [i,n] of f.fixed_visible.entries())assert(Number.isInteger(n)&&n>=0&&n<=f.fixed_candidates[i]);
  assert.equal(d.furniture_fixed_instances,f.fixed_visible.reduce((total,n)=>total+n,0));
  assert.equal(d.furniture_fixed_draws,f.fixed_visible.filter(n=>n>0).length);
  assert.equal(f.paving_visible.length,2);
  assert(f.paving_candidates[0]>=1 && f.paving_candidates[1]>=28,'missing actual 2_1 paving');
  for(const [i,n] of f.paving_visible.entries()) assert(Number.isInteger(n)&&n>=0&&n<=f.paving_candidates[i]);
  assert.equal(d.furniture_paving_instances,f.paving_visible[0]+f.paving_visible[1]);
  assert.equal(d.furniture_paving_draws,f.paving_visible.filter(n=>n>0).length);
}
function binWalkInput(w,target) {
  // Game::on_foot_controls makes street WASD camera/body-relative strafing.
  // Steer translates sideways; only ordinary look input turns the body.
  const dx=target[0]-w.x,dy=target[1]-w.y,distance=Math.hypot(dx,dy);
  if(distance===0)return {throttle:0,steer:0};
  const speed=Math.min(1.8,distance*1.8),c=Math.cos(w.h),s=Math.sin(w.h);
  const forward=(dx*c+dy*s)*speed/distance,side=(-dx*s+dy*c)*speed/distance;
  // Actual Walker speeds: forward3.6, backward2 and strafe3 m/s.
  return {throttle:forward/(forward>=0?3.6:2),steer:side/3};
}
function selfTestBins() {
  const ref=readBinReference();assert.deepEqual(ref.rows[1].point,[Math.fround(81.3),Math.fround(-214.2)]);
  const s={bins:{source_error:null,view_error:null,source_cpu_bytes:1200000,cpu:{requested:true,profile:'source_furniture_bins',
    catalogue_error:null,catalogue_rows:100,catalogue_bytes:2000,tiles:[{ticket:{tile:[2,1]},ready:true,rows:[905,906]}]},
    gpu:{ready:true,error:null,bytes:2155636,cpu_bytes:340000,frame:{fixed_candidates:[0,0,1],fixed_visible:[0,0,1],paving_candidates:[1,28],paving_visible:[0,5],visible:2,rows:[905,906,0,0,0,0,0,0],street:true}}},
    capture_samples:4,capture_draw:{furniture_bin_draws:1,furniture_bin_instances:2,furniture_fixed_draws:1,furniture_fixed_instances:1,furniture_paving_draws:1,furniture_paving_instances:5}};
  checkBinDraw(s,'eye',906,4);s.bins.gpu.frame.street=false;checkBinDraw(s,'overhead',906,4);
  s.bins.gpu.frame.street=true;assert.throws(()=>checkBinDraw(s,'overhead',906,4));
  s.bins.view_error='actual rejected owner';assert.throws(()=>binsReady(s));s.bins.view_error=null;
  s.bins.cpu.tiles[0].rows.push(826);assert(!binsReady(s));s.bins.cpu.tiles[0].rows.pop();
  s.capture_draw.furniture_bin_instances=1;assert.throws(()=>checkBinDraw(s,'eye',906,4));
  s.capture_draw.furniture_paving_instances=4;assert.throws(()=>checkBinDraw(s,'eye',906,4));
  s.capture_draw.furniture_paving_instances=5;
  s.bins.gpu.frame={...s.bins.gpu.frame,visible:29,rows:[1,2,3,4,5,6,7,8],street:true};
  s.capture_draw.furniture_bin_instances=29;checkBinDraw(s,'eye',906,4);
  for(const h of [-Math.PI,-1,0,1,Math.PI])for(const target of [[3,1],[-3,1],[-3,-1],[0,0]]) {
    const i=binWalkInput({x:0,y:0,h},target);assert(Math.abs(i.steer)<=1&&Math.abs(i.throttle)<=1);
    const forward=i.throttle*(i.throttle>=0?3.6:2),side=i.steer*3;
    const v=[Math.cos(h)*forward-Math.sin(h)*side,Math.sin(h)*forward+Math.cos(h)*side];
    assert(Math.abs(v[0]*target[1]-v[1]*target[0])<1e-12,'street movement must point toward target at every body heading');
    assert(v[0]*target[0]+v[1]*target[1]>=0,'return path must not strafe away from its real door');
  }
  const failed=binWalkInput({x:77.87111242242969,y:-210.40724201715093,h:.0713140001170923},[67.1185774154236,-211.16698911603342]);
  assert(failed.throttle<-.89&&Math.abs(failed.steer)<.01,'actual failed return needs backward walking, not a tank-steering turn');
  console.log('Passed CPU bin source rows, Float32 ownership, real outline audit and draw/status observer checks; no game/GPU launched.');
}
function wireReady(s) {
  const wire=s.wires, cpu=wire?.cpu;
  const row=cpu?.rows?.find(r=>r.ticket.tile[0]===2&&r.ticket.tile[1]===2);
  return wire?.gpu?.ready&&cpu?.profile==='NativeKnown'&&!cpu.pending_jobs
    &&cpu.rows.every(r=>r.permanent||(r.cpu_ready&&r.uploaded))
    &&row?.cpu_ready&&row.uploaded&&row.geometry?.wire_vertices>0&&row.geometry?.standing>0;
}
async function start(extra = []) {
  assert(!active, 'old owned child must retire before reload');
  if(radioStartupPlan)checkStartupInputs(radioStartupPlan,join(root,'public/data/ujezd_now'));
  assert.equal(createHash('sha256').update(readFileSync(binary)).digest('hex'), binaryHash, 'executable changed');
  const reservation = createServer();
  await new Promise((r, j) => { reservation.once('error', j); reservation.listen(0, '127.0.0.1', r); });
  const port = reservation.address().port;
  await new Promise((r, j) => reservation.close(e => e ? j(e) : r()));
  const args = ['--stream', '--source-atmosphere', '--scripted', ...(fast?['--mute','--test-render-hz','5']:[]), '--diagnostics', 'basic',
    '--data', join(root, 'public/data/ujezd_now'), '--assets', join(root, 'public'),
    ...(radioTrafficCheck?trafficRadioFlags(resolve(root,radioTrafficCache)):[]),
    ...((utilityCoversCheck||sportsGroundCheck||zebraCheck||roadPaintCheck)?['--rapier-r1','--rapier-r2']:rapierCheck?['--rapier-r1']:[]),
    '--save-dir', profile, '--test-port', String(port), '--width', viewportWidth, '--height', viewportHeight,
    ...(facadeCache ? ['--facade-cache', resolve(root, facadeCache)] : []),
    ...(seedProfile&&children.length===0?['--resume','hand:1']:[]), ...extra];
  const child = spawn(binary, args, {cwd: root, windowsHide: true,
    env: {...process.env, NO_COLOR: '1', RUST_LOG: 'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
  const a = active = {child, port, args, number: children.length, confirmed: false, exited: false, log: ''};
  children.push(a);
  a.done = new Promise(r => {
    child.on('error', error => { a.exited = true; r({error: String(error)}); });
    child.on('exit', (code, signal) => { a.exited = true; r({code, signal}); });
  });
  child.stdout.on('data', b => a.log += b);
  child.stderr.on('data', b => a.log += b);
  a.timer = setTimeout(() => child.kill(), 600000);
  const until = Date.now() + 20000;
  while (Date.now() < until) {
    assert(!a.exited, a.log);
    const plain = a.log.replace(/\x1b\[[0-9;]*m/g, '');
    if (plain.split('\n').some(l => l.includes('native test API listening') && l.includes(String(port)))) {
      a.confirmed = true; break;
    }
    await sleep(30);
  }
  assert(a.confirmed, 'owned child did not confirm its dynamic API port');
  // The start screen holds startup; rust-start-screen-check.mjs drives its readiness.
  if(extra.includes('--start-screen'))return call({op:'status'});
  let s = await ready(extra.length ? 'reload-ready' : 'cold-ready');
  if(menuLang&&s.pause_menu.state.language!==menuLang) {
    const before={clock:s.progress.clock,elapsed:s.game.elapsed};
    await call({op:'pause_menu',action:'toggle'});
    s=await call({op:'pause_menu',action:'language'}); // Same action as ordinary paused L.
    assert(s.game.paused&&s.pause_menu.state.language===menuLang);
    assert.equal(String(s.pause_menu.state.language_receipt).toLowerCase(),'stored');
    assert.deepEqual({clock:s.progress.clock,elapsed:s.game.elapsed},before,'language choice advanced gameplay');
    assert.equal(readFileSync(join(profile,'kv-6c616e67.json'),'utf8'),menuLang,'canonical language preference not stored');
    await capture('language-choice-cs');
    await call({op:'pause_menu',action:'close'});
    s=await ready('language-selected-through-pause');
    record('ordinary-language-choice-stored',s);
  }
  if(!fast){
    s = await call({op: 'audio_start'}); // Same installed constructor gesture; no --mute.
    assert(s.audio.device && s.audio_context.present && s.audio_context.running,
      `actual audio output unavailable: ${s.audio_context.error}`);
    assert(s.audio.samples.every(Boolean), 'required foreground samples unavailable');
    // Radio rows become available only after this real constructor. Set its
    // ordinary F10 gain before the first scripted audio/gameplay frame.
    if(radioTrafficCheck)s=await zeroRadioGain(call);
  }
  return valid(s);
}
async function stop() {
  const a = active;
  await call({op: 'shutdown'});
  let exitTimer;
  let result;
  try {
    result = await Promise.race([a.done, new Promise((_, reject) => {
      exitTimer = setTimeout(() => reject(Error('final save/exit timed out')), 20000);
    })]);
  } finally { clearTimeout(exitTimer); }
  assert.equal(result.code, 0, a.log);
  assert(!/panicked|uncaptured GPU error/i.test(a.log), a.log);
  clearTimeout(a.timer);
  writeFileSync(join(out, `native-${a.number}.log`), a.log);
  active = null;
}
const fixed=fixedStepper({call:async command=>{const s=await call(radioTrafficCheck?trafficRadioCommand(command):command);return radioTrafficCheck?trafficRadioReply(s):s;},validate:valid,fast});
const steps=fixed.step;
const padFixed=padStepper({call,validate:valid});
function retainedRecoveryOwners(before, after) {
  assert.deepEqual(after.game,before.game,'GPU recreation changed retained Game');
  assert.deepEqual(after.progress,before.progress,'GPU recreation changed retained progress');
  if(before.facades==null) {
    assert.deepEqual(after.facades,before.facades,'GPU recreation changed facade ownership');
    return [];
  }
  const {tiles:oldTiles,...oldMeta}=before.facades;
  const {tiles:newTiles,...newMeta}=after.facades??{};
  assert.deepEqual(newMeta,oldMeta,'GPU recreation changed facade request/error metadata');
  assert(Array.isArray(oldTiles)&&Array.isArray(newTiles));
  assert.equal(newTiles.length,oldTiles.length,'GPU recreation changed facade ticket count');
  return oldTiles.map((oldTile,i)=>{
    const {readiness:oldReady,...oldOwner}=oldTile;
    const {readiness:newReady,...newOwner}=newTiles[i];
    assert.deepEqual(newOwner,oldOwner,'GPU recreation changed facade tickets/resources');
    assert(['collision','coarse','fine'].includes(oldReady)&&['collision','coarse','fine'].includes(newReady),
      'GPU recreation has invalid facade readiness');
    return [oldReady,newReady];
  });
}
function retainedFacadeReady(before, after) {
  const rank={collision:0,coarse:1,fine:2};
  return retainedRecoveryOwners(before,after).every(([oldReady,newReady])=>
    rank[newReady]>=rank[oldReady]);
}
function retainedRecovery(before, after) {
    assert(retainedFacadeReady(before,after),
      'GPU recreation regressed or unexpectedly changed facade readiness');
}
async function awaitRetainedRecovery(before, after) {
  const until=Date.now()+90000;
  // Gameplay coarse readiness can precede optional facade reuploads. Preserve
  // every retained owner/clock check during that real render-only wait.
  while(!retainedFacadeReady(before,after)) {
    assert(Date.now()<until,'retained facade recovery timeout');
    assert(!active.exited,active.log);
    await sleep(50);
    after=await call({op:'status'});
  }
  retainedRecovery(before,after);
  record('recreated-retained-facade-ready',after);
  return after;
}
function selfTestRecovery() {
  const before={game:{elapsed:0},progress:{clock:43200},facades:{requested:true,errors:[],tiles:[
    {ticket:{tile:[2,1],generation:1},readiness:'fine',prepared_cpu_bytes:44104212,facade_gpu_bytes:12403656},
    {ticket:{tile:[2,2],generation:11},readiness:'coarse',prepared_cpu_bytes:44152608,facade_gpu_bytes:12398952},
  ]}};
  const after=structuredClone(before);after.facades.tiles[1].readiness='fine';
  retainedRecovery(before,before);retainedRecovery(before,after);
  assert.throws(()=>retainedRecovery(after,before));
  for(const mutate of [s=>s.game.elapsed++,s=>s.progress.clock++,
    s=>s.facades.tiles[1].ticket.generation++,s=>s.facades.tiles[1].facade_gpu_bytes++,
    s=>s.facades.tiles.push(structuredClone(s.facades.tiles[1])),s=>s.facades.errors.push('failed')]) {
    const bad=structuredClone(after);mutate(bad);assert.throws(()=>retainedRecovery(before,bad));
  }
  const bad=structuredClone(before);bad.facades.tiles[1].readiness='collision';
  assert.equal(retainedFacadeReady(before,bad),false);
  retainedRecovery(bad,after); // A real initially-collision tile may progress too.
  const foreign=structuredClone(bad);foreign.facades.tiles[1].ticket.generation++;
  assert.throws(()=>retainedFacadeReady(before,foreign));
  assert.throws(()=>retainedRecovery(before,bad));
  console.log('Passed CPU recovery ownership and monotonic facade readiness checks; no game/device.');
}
async function menuReload(label) {
  await call({op:'pause_menu',action:'toggle'});
  let s;
  for(let i=0;i<5;i++) {
    s=await call({op:'status'});
    if(s.pause_menu.state.selected===2)break;
    await call({op:'pause_menu',action:'down'});
  }
  await call({op:'pause_menu',action:'activate'});
  const until=Date.now()+15000;
  do { s=await call({op:'status'}); if(s.saved_games.operation==='Idle'&&s.saved_games.state.selected_slot==='hand:1')break; await sleep(30); } while(Date.now()<until);
  assert.equal(s.saved_games.state.selected_slot,'hand:1');
  await call({op:'saved_games',action:'activate'});
  await call({op:'saved_games',action:'activate'});
  s=await ready(label);
  assert.equal(s.pause_menu.state.notice,'Loaded');
  return s;
}
async function capture(name, view) {
  if (view) {
    await call({op: 'view', view});
    await steps({handbrake: true}, 30); // Settle source camera transitions, not just a zero-dt screenshot.
  }
  if(wireCheck) {
    // Changing view can demand new optional rows while the actor is stationary.
    // Drain those real jobs before asserting a stable qualification capture.
    const until=Date.now()+30000;
    let ready=false;
    while(Date.now()<until) {
      const current=await call({op:'status'});
      if(wireReady(current)&&routePagesReady(current)){ready=true;break;}
      await sleep(30);
    }
    assert(ready,'standing wire capture readiness did not converge');
  }
  // Exposure depends on the new camera and can still be preparing after
  // settling it, particularly when capturing an actual paused storm.
  const weatherShot=weatherCheck&&view&&name.startsWith('weather-');
  if(weatherShot&&view!=='overhead'){
    const w=(await call({op:'status'})).weather_fx;
    if(w.conditions.rain>.01||w.conditions.snow>.01)await waitWeather({call},w.kind);
  }
  const binStatus=binsCheck||rapierCheck?valid(await call({op:'status'})):null;
  const sampleState=binStatus??await call({op:'status'});
  const liveAa=sampleState.settings?.graphics?.antialiasing;
  // Edit readiness can be held by recovery uploads; the accepted AA choice
  // still governs every draw and capture while that transaction is unavailable.
  const captureSamples=liveAa?(liveAa.source_samples===0?1:liveAa.source_samples):expectedSamples;
  await call({op: 'capture', path: join(out, `${name}.png`)});
  const rawDraw=JSON.parse(readFileSync(join(out,`${name}.json`)));
  let captured=rawDraw;
  if(weatherShot){
    const after=await call({op:'status'});
    writeFileSync(join(out,`${name}-before.json`),weatherFrameJSON(sampleState));
    writeFileSync(join(out,`${name}-after.json`),weatherFrameJSON(after));
    captured=bindWeatherPicture(sampleState,rawDraw,after);
  }
  assert.equal(captured.capture_samples,captureSamples,'capture used a different accepted HDR sample count');
  if (facadeCache && name==='cold-third') {
    assert(captured.capture_draw.world_stone_draws>0,'prepared stone geometry was not actually drawn');
    assert.equal(captured.capture_draw.world_stone_fallback_draws,0,'stone material unexpectedly used FlatLit');
  }
  if(view==='overhead')assert.equal(captured.capture_draw.world_stone_draws,0,'fine stone leaked into overhead');
  if(wireCheck) {
    assert(wireReady(captured),'standing source wires lost their real prepared tile/GPU owner');
    if(name==='wire-third')assert(captured.capture_draw.tram_wire_draws>0
      &&captured.capture_draw.tram_wire_triangles>0,'route capture has no actual wire draws');
  }
  if(cockpitCheck) {
    const active=view==='eye'&&captured.game.driving,c=captured.cockpit;
    assert.equal(c?.profile,active?'NativeCockpit':null);
    assert.equal(c.render.original_hatch,active);assert.equal(c.render.self_hidden,active);
    assert.equal(c.render.city,null,'original Hatch view selected a city body');
    if(active){assert.equal(captured.camera.fov,55);assert.equal(captured.camera.near,.055);assert(c.hide_self&&c.hide_own_glazing&&!c.refusal);assert(Math.abs(c.local_eye[0]+.04)<1e-6&&Math.abs(c.local_eye[1]-1.28)<1e-6&&Math.abs(c.local_eye[2]+.42)<1e-6,'source Hatch VR-seat anchor changed');}
  }
  if(rapierCheck){
    assert.deepEqual(captured.game,binStatus.game,"R1 draw/status game coherence");
    const observed={...binStatus,...captured};
    checkFacadeCapture(observed,view,name,r1Inputs.facades);
    return observed;
  }
  if(binsCheck) {
    // Capture JSON is a draw record. Bind it to actual live status, rather than
    // passing metadata to valid() and pretending absent gameplay fields exist.
    assert.deepEqual(captured.game,binStatus.game,'bin capture/status gameplay snapshot mismatch');
    const observed={...binStatus,...captured};binResources(observed);
    if(name.startsWith('bins-'))checkBinDraw(observed,view,906,expectedSamples);
    assert(binCaptures.length<32,'bounded bin capture receipts');
    binCaptures.push({name,view,camera:captured.camera,bins:observed.bins,draw:captured.capture_draw,
      target_row:906,target_row_in_sample:observed.bins.gpu.frame.rows.slice(0,Math.min(8,observed.bins.gpu.frame.visible)).includes(906),
      row_sample_complete:observed.bins.gpu.frame.visible<=8,
      actor:actor(binStatus),generation:binStatus.graphics.generation});
    return observed;
  }
  return captured;
}
async function saved(name) {
  await call({op: 'save', slot: name});
  const until = Date.now() + 15000;
  while (Date.now() < until) {
    const s = await call({op: 'status'});
    if (!s.save.busy) {
      assert.equal(s.save.last_slot, name, JSON.stringify(s.save));
      return valid(s);
    }
    await sleep(30);
  }
  throw Error('manual save did not complete');
}
async function menuPreview() {
  let s=await call({op:'pause_menu',action:'toggle'});
  assert(s.game.paused&&s.pause_menu.state.language===menuLang);
  await capture('pause-menu-cs');
  for(let i=0;i<5&&s.pause_menu.state.selected!==2;i++)s=await call({op:'pause_menu',action:'down'});
  assert.equal(s.pause_menu.state.selected,2);
  await call({op:'pause_menu',action:'activate'});
  const until=Date.now()+15000;
  do {s=await call({op:'status'});if(s.saved_games?.state.open&&s.saved_games.operation==='Idle')break;await sleep(30);}while(Date.now()<until);
  assert(s.saved_games?.state.open&&s.saved_games.operation==='Idle');
  assert.equal(s.saved_games.state.language,menuLang);
  assert(s.saved_games.state.entries>0,'actual saved-game summary absent');
  await capture('saved-games-cs');
  await call({op:'saved_games',action:'back'});
  s=await call({op:'pause_menu',action:'close'});
  assert(!s.game.paused&&!s.pause_menu.state.open&&!s.saved_games.state.open);
  record('czech-menus-ordinary-actions',s);
}
// Actual connected directed drive edges: Zborovska S -> Petrinska E ->
// Janackovo N -> Vitezna W -> Zborovska S. The old benchmark rectangle
// crossed the pedestrian steps at Vsehrdova and is retained only as old evidence.
const route = [[0.06,-209.74],[0.34,-217.46],[10.62,-216.71],[70.15,-212.37],
  [75.16,-212.19],[71.71,-115.05],[68.18,-47.98],[67.31,-35.66],
  [66.81,-28.14],[66.7,-26.44],[-3.25,-29.31],[-3.51,-31.21],
  [-5.49,-39.22],[-5.63,-50.81],[-4.02,-95.91],[-2.4,-147.98],
  [-1.91,-155.23],[-1.05,-179]];
const wrap = n => Math.atan2(Math.sin(n),Math.cos(n));
// A Source save can leave the hatch angled out of its space, pointing at
// the first waypoint rather than along the street's southbound axis.
function facesDeparture({x,y,h}, [goalX,goalY]) {
  const bearing = Math.atan2(goalY-y, goalX-x);
  const aligned = angle => Math.abs(Math.atan2(Math.sin(h-angle),Math.cos(h-angle))) < .15;
  return aligned(-Math.PI/2) || aligned(bearing);
}
async function parkingTurn(s) {
  // The ordinary parked hatch faces north on this southbound street. A slow
  // three-point turn changes heading through real Physical controls, not Place.
  const initial=s.game.car.h;
  let turned=0,lastHeading=initial;
  for (const [target,direction,steer] of [[1.2,1,1],[2.5,-1,-1],[Math.PI,1,1]]) {
    for(let frame=0;frame<2400 && turned<target;frame++) {
      const c=s.game.car,forward=c.vx*Math.cos(c.h)+c.vy*Math.sin(c.h);
      s=await steps({throttle:Math.max(-.5,Math.min(.5,(direction*.75-forward)*1.2)),steer});
      turned+=wrap(s.game.car.h-lastHeading);lastHeading=s.game.car.h;
      assert(turned>-.2,'parking steering turned against the planned manoeuvre');
    }
    assert(turned>=target,'bounded Physical parking turn did not reach heading');
    s=await steps({handbrake:true},180);
    // Braking can finish a small part of the turn; keep measuring actual pose.
    turned+=wrap(s.game.car.h-lastHeading);lastHeading=s.game.car.h;
    record(`parking-turn-${direction}-${target.toFixed(2)}`,s);
  }
  assert(Math.abs(wrap(s.game.car.h-(initial+Math.PI)))<.15,'parking manoeuvre did not face south');
  return s;
}

// Only the auto-pursuit cruise callsite uses this limit. Other step callers stay unchanged.
// Host Step.count still runs tick/refresh/autosave/audio each1/60; JS feedback is held,
// so optional batching changes control sampling and does not promise identical poses.
function controlBatchOption(args) {
  const values=args.filter(a=>a.startsWith('--fast-control-batch='));
  assert(values.length<=1&&!args.includes('--fast-control-batch'),'one explicit --fast-control-batch=1..6');
  if(!values.length)return 1;
  assert(args.includes('--fast'),'cruise batching requires --fast (muted fixed-step correctness only)');
  const value=values[0].slice('--fast-control-batch='.length);
  assert(/^[1-6]$/.test(value),'--fast-control-batch must be an integer1..6');
  return Number(value);
}

async function selfTestControlBatch() {
  const hatch={x:-4.165474511992742,y:-185.31965223169158,h:-1.3184369700562866};
  const first=[.06,-209.74];
  assert(facesDeparture(hatch,first));
  assert(facesDeparture({...hatch,h:hatch.h+2*Math.PI},first));
  assert(facesDeparture({...hatch,h:-Math.PI/2},first));
  for(const h of [Math.PI/2,hatch.h+Math.PI,0,Math.PI])
    assert(!facesDeparture({...hatch,h},first));
  assert.equal(controlBatchOption([]),1);
  assert.equal(controlBatchOption(['--fast']),1);
  assert.equal(controlBatchOption(['--fast','--fast-control-batch=6']),6);
  for(const args of [['--fast-control-batch=6'],['--fast','--fast-control-batch'],...['0','7','1.5','NaN'].map(n=>['--fast','--fast-control-batch='+n]),['--fast','--fast-control-batch=6','--fast-control-batch=2']])assert.throws(()=>controlBatchOption(args));
  const s={game:{driving:true,paused:false,boarding:{play:null},car:{x:0,y:0,h:0,vx:3.5,vy:0}}};
  const point=[30,0],control=pursuit(s,0,[0,0],[point]);
  assert.deepEqual(control.input,{throttle:0,steer:0});
  assert.equal(cruiseStepCount(s,point,control.input,6),6);
  assert.equal(cruiseStepCount(s,point,control.input,1),1);
  assert.equal(cruiseStepCount(s,[3.99,0],control.input,6),1);
  assert.equal(cruiseStepCount(s,point,{...control.input,steer:.3},6),1);
  assert.equal(cruiseStepCount(s,point,{...control.input,jump:true},6),1);
  for(const game of [{...s.game,driving:false},{...s.game,paused:true},{...s.game,boarding:{play:{kind:'in'}}}])assert.equal(cruiseStepCount({game},point,control.input,6),1);
  const requested=[],receipts=[{completed:0,reason:'ground'},{completed:2,reason:'yield'},{completed:4,reason:'complete'}];
  const f=fixedStepper({fast:true,validate:v=>v,call:async command=>{
    requested.push(structuredClone(command));const r=receipts.shift();assert(r);
    return {game:{paused:false},batch:{...r,simulation_seconds:r.completed/60}};
  }});
  await f.step(control.input,6);
  assert.deepEqual(requested.map(v=>v.count),[6,6,4]);
  for(const v of requested){assert.equal(v.dt,1/60);assert.deepEqual(v.input,control.input);}
  assert.equal(f.stats.completed,6);assert.equal(f.stats.requests,3);assert.equal(f.stats.readiness_yields,1);
  assert(Math.abs(f.stats.simulated_seconds-.1)<1e-12);assert.equal(receipts.length,0);
  console.log('Cruise batching parser/controller/readiness CPU checks passed (no game/device).');
}

function pursuit(s,segment,start,points=route){return drivePursuit(s,segment,start,points);}

async function walkBinsTo(target,label,{run=false}={}) {
  let s=valid(await call({op:'status'}));assert(!s.game.driving&&!s.game.boarding.play);
  assert(['third','eye'].includes(s.game.view),'bin walk controller requires actual street input semantics');
  let best=Math.hypot(s.game.walker.x-target[0],s.game.walker.y-target[1]),sinceProgress=0;
  for(let i=0;i<1200&&Math.hypot(s.game.walker.x-target[0],s.game.walker.y-target[1])>.25;i++) {
    const remaining=Math.hypot(s.game.walker.x-target[0],s.game.walker.y-target[1]);
    const count=run?Math.max(1,Math.min(12,Math.floor((remaining-.25)/Math.max(7.5,Math.hypot(s.game.walker.vx,s.game.walker.vy))*60))):1;
    s=await steps({...binWalkInput(s.game.walker,target),handbrake:true,...(run?{run:true}:{})},count);
    const distance=Math.hypot(s.game.walker.x-target[0],s.game.walker.y-target[1]);
    if(distance<best-.08){best=distance;sinceProgress=0;}else sinceProgress+=count;
    assert(sinceProgress<240,`${label}: ordinary walking is obstructed; no fallback placement is allowed`);
    assert(!s.game.driving&&!s.game.boarding.play,'bin inspection unexpectedly boarded a vehicle');
  }
  assert(Math.hypot(s.game.walker.x-target[0],s.game.walker.y-target[1])<=.25,`${label}: bounded walk did not arrive`);
  s=await steps({handbrake:true},30);record(label,s);return s;
}
async function turnBinsTo(target) {
  let s=valid(await call({op:'status'}));
  assert(!s.game.driving&&!s.game.boarding.play);
  assert(['third','eye'].includes(s.game.view),'ordinary body-look turn requires a street view');
  const w=s.game.walker,before=[w.x,w.y],error=wrap(Math.atan2(target[1]-w.y,target[0]-w.x)-w.h);
  await call({op:'orbit',yaw:error,pitch:0}); // Same street mouse-look/body-turn path.
  s=await steps({handbrake:true},30);
  assert(Math.hypot(s.game.walker.x-before[0],s.game.walker.y-before[1])<.03,'stationary look translated the Walker');
  assert(Math.abs(wrap(Math.atan2(target[1]-s.game.walker.y,target[0]-s.game.walker.x)-s.game.walker.h))<.02,
    'ordinary on-foot look did not face the authentic target');
  return s;
}
async function inspectMappedBins(s) {
  const resources=binResources(s),walked=s.game.distance_walked;
  for(let i=0;i<240&&speed(s)>.1;i++)s=await steps({handbrake:true});
  s=await steps({handbrake:true},60);assert(speed(s)<.1,'ordinary brake did not stop for bins');
  assert(s.game.car.x>65&&s.game.car.x<77&&s.game.car.y<-207&&s.game.car.y>-219,'bin stop left the actual audited road corridor');
  const parked=[s.game.car.x,s.game.car.y,s.game.car.h];record('bins-braked-on-route',s);
  await capture('bins-road-third','third');await capture('bins-road-top','overhead');
  s=await call({op:'interact'});assert(s.game.boarding.play?.kind==='out','bin inspection must use timed ordinary E exit');
  for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
  assert(!s.game.driving&&!s.game.boarding.play,'ordinary bin-view exit did not complete');
  const exit=[s.game.walker.x,s.game.walker.y];record('bins-actual-exit-anchor',s);
  await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});
  s=await walkBinsTo(binReference.walking_point,'bins-walked-across-real-road');
  await turnBinsTo(binReference.rows.find(r=>r.row===906).point);
  await call({op:'orbit',yaw:0,pitch:-.28});
  await capture('bins-close-third','third');
  s=await capture('bins-pedestrian-eye','eye');
  assert(!s.game.driving&&!s.game.boarding.play,'bin Eye must be a genuine pedestrian view');
  assert(s.camera.eye[1]-s.ground>=1.5&&s.camera.eye[1]-s.ground<=1.95,'bin view is not actual supported pedestrian eye height');
  assert.equal(s.camera.fov,55,'pedestrian Eye lens changed');
  await capture('bins-close-top','overhead');
  await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});
  s=await walkBinsTo(exit,'bins-returned-to-actual-door');
  assert(Math.hypot(s.game.car.x-parked[0],s.game.car.y-parked[1])<.1,'original Hatch moved away during pedestrian inspection');
  await turnBinsTo([s.game.car.x,s.game.car.y]);
  s=await call({op:'interact'});assert(s.game.boarding.play?.kind==='in','ordinary bin-view remount did not start');
  for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
  assert(s.game.driving&&!s.game.boarding.play&&s.game.car.class==='hatch','ordinary original Hatch remount failed');
  assert(s.game.distance_walked-walked>10&&s.game.distance_walked-walked<40,'bin side trip was not a bounded real walk');
  assert.deepEqual(binResources(s),resources,'bin side trip replaced immutable resources');
  await call({op:'orbit',yaw:0,pitch:0});await call({op:'view',view:'third'});
  s=await steps({handbrake:true},30);record('bins-remounted-original-hatch',s);return s;
}

try {
  let s = await start();
  if (uiOnly) {
    assert(!s.game.driving && !s.game.paused, 'UI check needs the genuine saved foot state');
    if (firstPersonCheck) {
      const checked = await checkFirstPerson({call,step:steps,shot:capture,mark:record,profile,deviceLoss});
      s = checked.state; firstPersonReceipt = checked.receipt;
    }
    if(groundSpacingCheck){groundSpacingReceipt=await checkGroundSpacing({call,shot:capture,profile,expectTin:false});s=await call({op:'status'});}
    if(streetDistanceCheck){streetDistanceReceipt=await checkStreetDistance({call,shot:capture,profile});s=await call({op:'status'});}
    if(manualQualityCheck){manualQualityReceipt=await checkManualQuality({call,shot:capture,profile,mark:record,sourceGraphics:readFileSync(join(root,'src/graphics.ts'),'utf8'),sourceIndex:index});s=await call({op:'status'});}
    s = await saved('hand:1');
    if (pointerCheck) {
      pointerReceipt = await checkPointerSettings({call,shot:capture,feedbackPath:join(out,'native-feedback.json')});
      s = await call({op:'status'});
    }
    const exited = s;
    await stop();
    if (startScreenCheck)
      startScreenReceipt = await checkStartScreen({call,start,stop,out,profile,exited,pointerInput:pointerCheck});
    writeFileSync(join(out,'result.json'), JSON.stringify({passed:true,correctness_only:true,
      scope:'Focused real saved-foot controls and Source start screen; accepted driving evidence reused separately',
      performance_qualified:false,audio_output_checked:false,binary,binary_sha256:binaryHash,
      source_seed_sha256:seedHash,source_graphics:graphicsInputs,first_person_check:firstPersonReceipt,
      pointer_ui_check:pointerReceipt,start_screen_check:startScreenReceipt,ground_spacing:groundSpacingEvidence(),street_distance:streetDistanceEvidence(),manual_quality:manualQualityReceipt,
      fixed_steps:fixed.stats,trace},null,2));
    console.log(`Passed focused native controls/start screen: ${out}`);
  } else if(radioTrafficCheck){
    const entered=await enterTrafficRadio({state:s,plan:radioStartupPlan,call,step:steps,walkTo:walkBinsTo,mark:record,validate:valid});
    radioStartupReceipt=entered.start;
    const result=await checkTrafficRadio({call,step:steps,shot:capture,mark:record,walkTo:walkBinsTo,retirement:radioRetirementTail,validate:valid});
    s=result.state;checkStartupInputs(radioStartupPlan,join(root,'public/data/ujezd_now'));await stop();
    writeFileSync(join(out,'result.json'),JSON.stringify({passed:true,correctness_only:true,
      performance_qualified:false,audible_output_qualified:false,binary,binary_sha256:binaryHash,
      scope:'Focused Source start, ordinary same-body entry/exit, full-traffic Warm/fullID/station and pause; optional explicit retirement tail; no generic captures, drive, save or DSP lifecycle',
      radio_traffic:result.receipt,source_start:radioStartupReceipt,source_start_inputs:radioStartupPlan.inputs,near_traffic_input:radioTrafficInput,
      observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-smoke-radio.mjs',import.meta.url))).digest('hex'),fixed_steps:fixed.stats,trace},null,2));
    console.log(`Passed focused native full-traffic radio ownership: ${out}`);
  } else {
  if (facadeCache) {
    assert.equal(s.facades?.errors.length, 0, 'derived facade cache was rejected');
    assert(s.facades.tiles.length >= 2, 'route facade tiles are not resident');
    assert(s.stone_material?.ready && s.stone_material.chunks > 0, 'live stone material is unavailable');
    record('prepared-facades-ready', s);
  }
  assert(!s.game.driving && !s.game.paused);
  {assert.equal(tileAt(...actor(s)), '2_1', 'this route requires actual default Zborovska spawn');
    assert(Math.hypot(s.game.walker.x - 2.7, s.game.walker.y + 184) < .01, 'default walker spawn changed');}
  const sourceStock=seedProfile&&s.startup_stock?.committed&&s.startup_stock.profile==='source_stand_at_start';
  if(sourceStock){const stock=s.startup_stock;if(seedProfile)assert.equal(stock.context,'saved_foot');assert(!stock.omitted&&stock.selected?.edge);const [x,y,h]=stock.selected.pose;assert(Math.hypot(s.game.car.x-x,s.game.car.y-y)<.003&&Math.abs(wrap(s.game.car.h-h))<1e-8,'Original Hatch does not match the actual Source street selection');record('actual-source-street-start',s);}
  else{const hatchStart=seedProfile?[s.game.walker.x-2,s.game.walker.y+5]:[1,-179];assert(Math.hypot(s.game.car.x-hatchStart[0],s.game.car.y-hatchStart[1])<.01,seedProfile?'on-foot restore starter Hatch placement changed':'default hatch spawn changed');}
  if(photoCheck){photoReceipt=await observePhoto({call,capture,record,out,ready});s=await call({op:'status'});}
  if(gamepadCheck){gamepadReceipt=await observePadFoot({call,pad:padFixed.step,capture,record});s=await call({op:'status'});}
  if(asphaltCheck){asphaltReceipt=await checkAsphalt({call,step:steps,shot:capture,mark:record,source:asphaltSource});s=await call({op:'status'});}
  if(pavementCheck){pavementReceipt=await checkPavement({call,step:steps,shot:capture,mark:record,source:pavementSource});s=await call({op:'status'});}
  if(standingCheck){if(landUseCheck)await waitLandUse({call,step:steps});standingReceipt=await checkStandingTrees({call,step:steps,shot:async(name,view)=>{const picture=await capture(name,view);if(landUseCheck){landUseCapture(picture,{groundVisible:!['standing-tree-eye','standing-tree-third'].includes(name)});if(name==='standing-tree-eye')landGroundEye=await groundLandEye({call,step:steps,shot:capture,source:landUseSource});}return picture;},mark:record,out,source:standingSource});s=await call({op:'status'});if(landUseCheck)landUseReceipt={source:landUseSource,ground_eye:landGroundEye,material:landUseStatus(s),visual_review_required:true,precision_parity_claim:false,performance_qualified:false};}
  if(fencesCheck){fencesReceipt=await checkMappedFences({call,step:steps,shot:capture,mark:record,out,source:fencesSource});s=await call({op:'status'});}
  if(staticTramCheck){staticTramReceipt=await checkStaticTram({call,step:steps,shot:capture,mark:record,out,source:staticTramSource});s=await call({op:'status'});}
  if(roadSignsCheck){roadSignsReceipt=await checkRoadSigns({call,step:steps,shot:capture,mark:record,out,source:roadSignsSource});s=await call({op:'status'});}
  if(roadPaintCheck){roadPaintReceipt=await checkRoadPaint({call,step:steps,shot:capture,mark:record,out,source:roadPaintSource});s=await call({op:'status'});}
  if(zebraCheck){zebraReceipt=await checkZebras({call,step:steps,shot:capture,mark:record,out,source:zebraSource});s=await call({op:'status'});}
  if(sportsGroundCheck){sportsReceipt=await checkSportsGround({call,step:steps,shot:capture,mark:record,out,source:sportsSource});s=await call({op:'status'});}
  if(utilityCoversCheck){utilityReceipt=await checkUtilityCovers({call,step:steps,shot:capture,mark:record,out,source:utilitySource});s=await call({op:'status'});}
  if(pavedGroundCheck){pavedGroundReceipt=await checkPavedGround({call,step:steps,shot:capture,mark:record,out,source:pavedGroundSource});s=await call({op:'status'});}
  if(footShadeCheck){footShadeReceipt=await checkFootShade({call,step:steps,shot:capture,mark:record,source:footShadeSource});s=await call({op:'status'});}
  if(masonryCheck){masonryReceipt=await checkMasonry({call,step:steps,shot:capture,mark:record,source:masonrySource});s=await call({op:'status'}); }
  if(metalworkCheck){metalworkReceipt=await checkMetalwork({call,step:steps,shot:capture,mark:record,source:metalworkSource});s=await call({op:'status'});}
  if(finishCheck){finishReceipt=await checkFinish({call,step:steps,shot:capture,mark:record,source:finishSource});s=await call({op:'status'});}
  if(shopSignsCheck){shopSignsReceipt=await checkShopSigns({call,step:steps,shot:capture,mark:record,source:shopSignsSource});s=await call({op:'status'});}
  if(paintCheck){paintReceipt=await checkPaint({call,step:steps,shot:capture,mark:record,source:paintSource});s=await call({op:'status'});}
  await capture('cold-third');
  if(deviceLoss&&!weatherCheck) {
    const before={game:s.game,progress:s.progress,facades:s.facades};
    const binsBefore=binsCheck?binResources(s):null;
    const generation=s.graphics.generation;
    await call({op:'gpu_destroy'});
    s=await ready('recreated-pages-and-material');
    assert.equal(s.graphics.generation,generation+1);
    assert.equal(s.graphics.last_fault.callback.reason,'Destroyed');
    s=await awaitRetainedRecovery(before,s);
    if(pavementCheck)s=await waitForPavement({call,step:steps});
    if(fencesCheck)s=await waitFences({call,step:steps});if(standingCheck)s=await waitStanding({call,step:steps});if(landUseCheck)s=await waitLandUse({call,step:steps});
    if(pavedGroundCheck)s=await waitForPavedGround({call,step:steps});
    if(zebraCheck)zebraStatus(s);if(roadPaintCheck)roadPaintStatus(s);if(roadSignsCheck)roadSignStatus(s);
    if(sportsGroundCheck)sportsStatus(s);
    if(utilityCoversCheck)utilityStatus(s);
    if(footShadeCheck)s=await waitForFootShade({call,step:steps});
    if(masonryCheck)checkMasonryStatus(s);
    if(metalworkCheck)checkMetalworkStatus(s);
    if(finishCheck)checkFinishStatus(s);
    if(paintCheck)checkPaintStatus(s);
    if(shopSignsCheck)checkShopSignsStatus(s);
    if(binsCheck)assert.deepEqual(binResources(s),binsBefore,'device recreation changed retained bin source/bank budgets');
    assert(s.stone_material.ready && (fast || (s.audio.device && s.audio_context.running)));
    if(staticTramCheck)s=await waitStaticTram({call,step:steps});
    const recovered=await capture('recreated-third');
    if(zebraCheck)zebraCapture(recovered,{draw:false});if(roadPaintCheck)roadPaintCapture(recovered);if(roadSignsCheck)roadSignCapture(recovered);
    if(sportsGroundCheck)sportsCapture(recovered,{draw:false});
    if(utilityCoversCheck)utilityCapture(recovered);
    if(staticTramCheck)staticTramCapture(recovered,{draw:false});
    if(fencesCheck)fenceCapture(recovered,{draw:false});
    if(footShadeCheck)checkFootShadeCapture(recovered,'third');
    if(asphaltCheck)checkAsphaltCapture(recovered,asphaltSource);
    if(pavementCheck)checkPavementCapture(recovered);
    if(pavedGroundCheck)checkPavedGroundCapture(recovered);if(standingCheck)standingCapture(recovered,'third');if(landUseCheck)landUseCapture(recovered);
    if(masonryCheck)checkMasonryCapture(recovered,'third');
    if(metalworkCheck)checkMetalworkCapture(recovered,'third');
    if(finishCheck)checkFinishCapture(recovered,'third');
    if(paintCheck)checkPaintCapture(recovered,'third');
    if(shopSignsCheck)checkShopSignsCapture(recovered,'third');
  }
  await capture('cold-eye', 'eye');
  await capture('cold-top', 'overhead');
  await call({op: 'view', view: 'third'});
  s = await steps({}, 30);
  s = sourceStock?await walkBinsTo(nearestFrontDoor(s),'walked-to-actual-source-hatch-door'):await steps({throttle: 1}, 45);
  assert(s.game.distance_walked > 1, 'ordinary walking did not move');
  record('walked-to-hatch', s);
  await capture('walking-third');
  if(rapierCheck&&facadeCache) {
    const eye=await capture('r1-facade-walking-eye','eye');
    assert(!eye.game.driving&&eye.camera.eye[1]-eye.ground>=1.5&&eye.camera.eye[1]-eye.ground<=1.95);
    await capture('r1-facade-walking-top','overhead');
    await call({op:'view',view:'third'});await call({op:'orbit',yaw:0,pitch:0});
  }
  s = gamepadCheck ? await padFixed.step({buttons:1<<2}) : await call({op: 'interact'});
  assert(s.game.boarding.play, 'ordinary interaction skipped timed boarding');
  for (let i = 0; i < 360; i++) {
    s = await steps();
    if (s.game.driving && !s.game.boarding.play) break;
  }
  assert(s.game.driving && !s.game.boarding.play, 'timed hatch entry did not complete');
  record('occupied-physical-hatch', s);
  if(gamepadCheck)s=await padFixed.step({});
  if (rapierCheck) {
    const result=await observeR1({call,step:steps,shot:capture,mark:record,ready,parkingTurn,inspectBins:inspectMappedBins,walkTo:walkBinsTo,turnTo:turnBinsTo,saved,menuReload,source:binReference,facadeProof:r1Inputs.facades,neighborCheck:rapierNeighborCheck});
    await stop();
    writeFileSync(join(out,"result.json"),JSON.stringify({passed:true,correctness_only:true,performance_qualified:false,binary,binary_sha256:binaryHash,source_seed_sha256:seedHash,source:binReference,r1_inputs:r1Inputs,fixed_steps:fixed.stats,r1:result,trace},null,2));
    console.log(`Passed bounded mapped-bin R1 ordinary controls: ${out}`);
  } else if (occupiedRestoreCheck) {
    s=await saved('hand:1');
    const file=slot=>join(profile,`kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
    const raw=readFileSync(file('hand:1'),'utf8'),savedData=JSON.parse(raw);
    const generation=s.graphics.generation;
    function restored(s) {
      assert(s.game.driving&&!s.game.boarding.play,'source restore did not quick-seat before stepping');
      assert.equal(s.progress.clock,savedData.clock,'restore advanced saved time');
      assert.equal(s.game.elapsed,0,'restore required hidden simulation steps');
      assert.equal(s.game.car.class,'hatch');
    }
    s=await menuReload('occupied-menu-load');restored(s);
    assert.equal(s.graphics.generation,generation,'menu restore recreated GPU');
    assert.equal(readFileSync(file('auto'),'utf8'),raw,'menu restore rewrote source save');
    await capture('quick-menu-third','third');record('quick-menu-seated',s);
    await stop();
    s=await start(['--resume','hand:1']);restored(s);
    await capture('quick-process-top','overhead');record('quick-process-seated',s);
    s=await call({op:'interact'});
    assert(s.game.driving&&s.game.boarding.play?.kind==='out','ordinary E exit skipped source timing');
    for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
    assert(!s.game.driving&&!s.game.boarding.play,'ordinary timed exit failed after quick restore');
    await capture('quick-restored-pedestrian-eye','eye');
    await stop();
    writeFileSync(join(out,'result.json'),JSON.stringify({passed:true,correctness_only:true,
      performance_qualified:false,manual_quality:manualQualityReceipt,weather_check:weatherEvidence(),land_use_check:landUseEvidence(),standing_trees_check:standingEvidence(),mapped_fences_check:fencesEvidence(),static_tram_check:staticTramEvidence(),standing_signs_check:roadSignsEvidence(),road_paint_check:roadPaintEvidence(),zebra_check:zebraEvidence(),sports_ground_check:sportsEvidence(),utility_covers_check:utilityEvidence(),paved_ground_check:pavedGroundEvidence(),pavement_check:pavementEvidence(),asphalt_check:asphaltEvidence(),foot_shade_check:footShadeEvidence(),masonry_check:masonryEvidence(),metalwork_check:metalworkEvidence(),finish_check:finishEvidence(),paint_check:paintEvidence(),shop_sign_check:shopSignsEvidence(),audio_output_checked:!fast,fast_correctness:fast,
      scope:'ordinary timed Hatch entry, exact-clock immediate menu/fresh restore, ordinary timed exit and pedestrian Eye',
      binary,binary_sha256:binaryHash,fixed_steps:fixed.stats,trace},null,2));
    console.log(`Passed native immediate occupied restore and ordinary timed exit: ${out}`);
  } else if (radioCheck) {
    const result = await checkRadio({call,step:steps,shot:capture,mark:record,profile});
    s = result.state;
    const station = result.receipt.remembered_station;
    const file = slot => join(profile, `kv-${Buffer.from(`save:${slot}`).toString('hex')}.json`);
    async function radioPlaying(label) {
      const until=Date.now()+30000;
      do {
        s=await steps({handbrake:true});
        const radio=s.audio_preferences.radio;
        assert.equal(radio.native_gate,null,JSON.stringify(radio));
        assert.equal(radio.failed_station,null,JSON.stringify(radio));
        if(radio.consumed_frames>4410&&radio.playing_events>0&&!radio.loading_static)return;
        await sleep(16);
      } while(Date.now()<until);
      assert.fail(`${label}: saved station did not reach actual output`);
    }
    s = await saved('hand:1');
    const raw = readFileSync(file('hand:1'), 'utf8');
    assert.equal(JSON.parse(raw).car.radio, station, 'actual station write missing from occupied save');
    const context = s.audio_preferences.radio.context;
    const generation = s.graphics.generation;
    s=await menuReload('radio-menu-load');
    assert.equal(readFileSync(file('auto'),'utf8'),raw,'menu load changed the exact source document');
    assert.equal(s.graphics.generation,generation,'page-equivalent audio reload recreated the GPU');
    assert.notEqual(s.audio_preferences.radio.context,context,'menu load retained the old radio context');
    assert(s.game.driving&&!s.game.boarding.play,'menu restore must source quick-seat before any simulation step');
    assert.equal(s.progress.clock,JSON.parse(raw).clock,'menu restore advanced the saved clock');
    assert(s.ambience.attached,'loaded Sound lost its immutable ambience bank');
    // The scripted host has not submitted a producer frame yet. Observe quick
    // seating/clock first, then let the actual audio frame bind its saved owner.
    await radioPlaying('menu reload');
    assert.equal(s.audio_preferences.radio_car_station,station);
    assert.equal(s.audio_preferences.radio_station_index,station);
    record('radio-menu-reloaded',s);
    await capture('radio-menu-reloaded','third');
    await stop();
    s=await start(['--resume','hand:1']);
    assert(s.game.driving&&!s.game.boarding.play,'fresh restore must source quick-seat before any simulation step');
    assert.equal(s.progress.clock,JSON.parse(raw).clock,'fresh restore advanced the saved clock');
    await radioPlaying('fresh process resume');
    assert.equal(s.audio_preferences.radio_car_station,station);
    assert.equal(s.audio_preferences.radio_station_index,station);
    await capture('radio-process-resumed','eye');record('radio-process-resumed-real-pcm',s);
    await stop();
    writeFileSync(join(out,'result.json'),JSON.stringify({correctness_only:true,performance_qualified:false,weather_check:weatherEvidence(),land_use_check:landUseEvidence(),standing_trees_check:standingEvidence(),mapped_fences_check:fencesEvidence(),static_tram_check:staticTramEvidence(),standing_signs_check:roadSignsEvidence(),road_paint_check:roadPaintEvidence(),zebra_check:zebraEvidence(),sports_ground_check:sportsEvidence(),utility_covers_check:utilityEvidence(),paved_ground_check:pavedGroundEvidence(),pavement_check:pavementEvidence(),asphalt_check:asphaltEvidence(),foot_shade_check:footShadeEvidence(),masonry_check:masonryEvidence(),metalwork_check:metalworkEvidence(),finish_check:finishEvidence(),paint_check:paintEvidence(),shop_sign_check:shopSignsEvidence(),
      scope:'native real source radio PCM, R/F10, hold/mute, exit/reentry, exact save, menu audio-context recreation and fresh occupied resume',
      binary,binary_sha256:binaryHash,radio:result.receipt,station,trace},null,2));
    console.log(`Passed native real radio controls and saved-station reload: ${out}`);
  } else {
  if(facesDeparture(s.game.car,route[0])){record('actual-source-hatch-already-faces-south',s);}else{s=await parkingTurn(s);}
  if(gamepadCheck){Object.assign(gamepadReceipt,await observePadDriving({call,pad:padFixed.step,record}));s=await call({op:'status'});}
  const routeStart = [s.game.car.x, s.game.car.y];
  let segment = 0, peakSpeed = 0, binsInspected=false, nextDriveReport=0;
  for (let update = 0; update < 24000 && cruiseStats.physics_steps < 24000 && segment < route.length; update++) {
    const control = pursuit(s, segment, routeStart);
    if (control.reached) { record(`waypoint-${segment}`, s); segment++; continue; }
    const count=Math.min(cruiseStepCount(s,route[segment],control.input,fastControlBatch),24000-cruiseStats.physics_steps);
    const before={completed:fixed.stats.completed,requests:fixed.stats.requests,seconds:fixed.stats.simulated_seconds};
    s = await steps(control.input,count);
    cruiseStats.control_updates++;cruiseStats.requested_counts[count]++;
    cruiseStats.physics_steps+=fixed.stats.completed-before.completed;
    cruiseStats.rpc_requests+=fixed.stats.requests-before.requests;
    cruiseStats.simulated_seconds+=fixed.stats.simulated_seconds-before.seconds;
    assert(s.game.driving && !s.game.boarding.play, 'route lost occupied vehicle');
    peakSpeed = Math.max(peakSpeed, speed(s));
    if(binsCheck&&!binsInspected&&segment===3&&s.game.car.x>65.5&&s.game.car.y<-207) {
      s=await inspectMappedBins(s);binsInspected=true;
    }
    if (cruiseStats.physics_steps >= nextDriveReport) { record(`drive-step-${cruiseStats.physics_steps}`, s); console.log(`route ${(cruiseStats.simulated_seconds).toFixed(2)}s: segment ${segment}, ${s.game.car.x.toFixed(1)},${s.game.car.y.toFixed(1)}`); nextDriveReport=600*(Math.floor(cruiseStats.physics_steps/600)+1); }
    if (s.game.car.y > -48 && s.game.car.x > 55 && !existsSync(join(out, 'drive-eye.png'))) {
      if(wireCheck)await capture('wire-third','third');
      await capture('drive-eye', 'eye'); await capture('drive-top', 'overhead');
      if(wireCheck) {
        // The current driving Eye policy still uses the chase camera. Check
        // the new standing geometry from a genuine pedestrian eye as well.
        s=await call({op:'interact'});
        assert(s.game.boarding.play?.kind==='out','ordinary wire-view exit did not start');
        for(let i=0;i<360&&(s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
        assert(!s.game.driving&&!s.game.boarding.play);
        await capture('wire-pedestrian-eye','eye');
        s=await call({op:'status'});
        assert(s.camera.eye[1]-s.ground>=1.45&&s.camera.eye[1]-s.ground<=1.95,'wire view is not actual pedestrian eye height');
        s=await call({op:'interact'});
        assert(s.game.boarding.play?.kind==='in','ordinary wire-view remount did not start');
        for(let i=0;i<360&&(!s.game.driving||s.game.boarding.play);i++)s=await steps({handbrake:true});
        assert(s.game.driving&&!s.game.boarding.play,'wire-view remount did not complete');
      }
      await call({op: 'view', view: 'third'}); s = await steps({}, 30);
    }
  }
  assert.equal(segment, route.length, 'bounded Physical route did not finish');
  if(binsCheck)assert(binsInspected,'route never reached the authentic mapped-bin inspection');
  assert(peakSpeed > 2 && s.game.distance_driven > 450, 'Physical acceleration/traversal did not occur');
  assert(tiles.has('2_1') && tiles.has('2_2'), 'actual actor did not cross tile2_1 -> tile2_2');
  if(!fast){
    assert(s.audio.foreground_submission?.startsWith('Queued'), 'actual car audio input was not admitted');
    assert.equal(s.audio.stats.foreground.invalid, 0);
    assert.equal(s.audio.stats.foreground.unsupported, 0);
  }
  s = await steps({handbrake: true}, 240);
  assert(speed(s) < .3, 'car did not stop for ordinary exit');
  s = await call({op: 'interact'});
  for (let i = 0; i < 360; i++) { s = await steps(); if (!s.game.driving && !s.game.boarding.play) break; }
  assert(!s.game.driving && !s.game.boarding.play, 'ordinary timed exit did not finish');
  s = await steps({}, 60); record('returned-and-exited', s);
  await capture('return-third', 'third');

  if(groundSpacingCheck){groundSpacingReceipt=await checkGroundSpacing({call,shot:capture,profile,expectTin:false});s=await call({op:'status'});}
    if(streetDistanceCheck){streetDistanceReceipt=await checkStreetDistance({call,shot:capture,profile});s=await call({op:'status'});}
  if(manualQualityCheck){manualQualityReceipt=await checkManualQuality({call,shot:capture,profile,mark:record,sourceGraphics:readFileSync(join(root,'src/graphics.ts'),'utf8'),sourceIndex:index});s=await call({op:'status'});}
  if(firstPersonCheck) {
    const checked=await checkFirstPerson({call,step:steps,shot:capture,mark:record,profile,deviceLoss});
    s=checked.state;firstPersonReceipt=checked.receipt;
  }

  if(weatherCheck){weatherReceipt=await (weatherMore?checkRemainingWeather:checkWeather)({call,step:steps,shot:capture,mark:record,live:weatherLive,recreate:deviceLoss?()=>ready('weather-recreated-pages'):null});s=await call({op:'status'});}
  const engineBefore = s.audio_preferences.volumes[0];
  assert(engineBefore >= .05, 'fresh default engine setting cannot decrease by five percent');
  s = await call({op: 'audio_settings', action: 'toggle'}); // Same action as F10, not an independent settings path.
  assert(s.audio_settings.open && s.game.paused && !s.audio_context.running);
  const paused = {pose: actor(s), car: s.game.car, elapsed: s.game.elapsed, clock: s.progress.clock};
  const pausedBins=binsCheck?binResources(s):null;
  s = await steps({throttle: 1}, 30);
  assert.deepEqual({pose: actor(s), car: s.game.car, elapsed: s.game.elapsed, clock: s.progress.clock}, paused, 'settings pause advanced gameplay');
  if(binsCheck)assert.deepEqual(binResources(s),pausedBins,'pause changed retained bin resources');
  await call({op: 'audio_settings', action: 'down'});
  s = await call({op: 'audio_settings', action: 'left'});
  let engineAfter = Math.max(0, engineBefore - .05);
  assert(Math.abs(s.audio_preferences.volumes[0] - engineAfter) < 1e-12);
  assert.equal(s.audio_preferences.last.persistence, 'Stored');
  if(audioRangeCheck) {
    for(let i=0;i<32;i++)s=await call({op:'audio_settings',action:'right'});
    assert.equal(s.audio_preferences.volumes[0],2,'source 200% upper bound unavailable');
    s=await call({op:'audio_settings',action:'left'});
    assert.equal(s.audio_preferences.volumes[0],1.95,'source five-percent step unavailable');
    for(let i=0;i<9;i++)s=await call({op:'audio_settings',action:'left'});
    engineAfter=1.5;
    assert.equal(s.audio_preferences.volumes[0],engineAfter);
    assert.equal(JSON.parse(readFileSync(join(profile,'kv-6d6978.json'),'utf8')).engine,engineAfter);
    assert.deepEqual({pose:actor(s),car:s.game.car,elapsed:s.game.elapsed,clock:s.progress.clock},paused);
  }
  await capture('audio-settings'); record('f10-settings-edited', s);
  s = await call({op: 'audio_settings', action: 'close'});
  assert(!s.audio_settings.open && !s.game.paused && (fast || s.audio_context.running), 'closing settings failed to restore prior pause/clock');
  s = await steps();
  const foot = [...actor(s)];
  s = await saved('hand:1'); record('manual-hand1', s);
  if(menuLang)await menuPreview();
  if(pointerCheck){pointerReceipt=await checkPointerSettings({call,shot:capture,feedbackPath:join(out,'native-feedback.json')});s=await call({op:'status'});}
  let progress = s.progress;
  const savePath = join(profile, `kv-${Buffer.from('save:hand:1').toString('hex')}.json`);
  const savedData = JSON.parse(readFileSync(savePath, 'utf8'));
  assert.equal(savedData.v, 2); assert.equal(savedData.car, null);if(weatherCheck){assert.equal(savedData.weather.kind,weatherExpected);assert.equal(savedData.weather.fixed,true);}
  if(binsCheck||firstPersonCheck||weatherCheck) {
    const resources=binsCheck?binResources(s):null,generation=s.graphics.generation;
    s=await menuReload('bin-world-retained-menu-load');
    if(binsCheck)assert.deepEqual(binResources(s),resources,'menu load changed real map/model/GPU bin owners or budgets');
    assert.equal(s.graphics.generation,generation,'menu load recreated the GPU');
    assert.equal(s.progress.clock,savedData.clock,'menu load advanced the source saved clock');
    assert(Math.hypot(s.game.walker.x-foot[0],s.game.walker.y-foot[1])<.001,'menu load changed saved on-foot geography');
    if(weatherCheck){await call({op:'view',view:'eye'});s=await waitWeather({call},weatherExpected);const p=await capture('weather-'+weatherExpected+'-menu-loaded-eye','eye');weatherReceipt.menu=weatherCapture(p,weatherExpected,'eye');}
    if(firstPersonCheck) {
      retainedFirstPerson(s,firstPersonReceipt,profile);
      progress=s.progress; // The manual slot retains this exact restored Source clock.
      const eye=await capture('first-person-menu-reloaded','eye');
      assert.equal(eye.camera.fov,firstPersonReceipt.fov);
      s=await call({op:'status'});
    } else {
      await capture('menu-reloaded-bin-world','third');progress=s.progress;
    }
  }
  await stop();

  s = await start(['--resume', 'hand:1']);
  if(weatherCheck){weatherStatus(s,weatherExpected);if(!weatherMore)assert.equal(s.progress.weather.conditions.cover,1);assert.equal(s.audio_preferences.volumes[6],weatherReceipt.weather_gain_after);}
  assert(!s.game.driving && !s.game.paused);
  assert(Math.hypot(s.game.walker.x - foot[0], s.game.walker.y - foot[1]) < .001, 'resume changed saved geographic position');
  // Source standAtStart chooses the street heading before on-foot resume;
  // teleportTo preserves it and ignores the saved heading (main.ts746/1898).
  const resumedHeading=s.startup_stock?.committed?s.startup_stock.selected.pose[2]:Math.PI/2;
  assert.equal(s.game.walker.h,resumedHeading);
  for (const field of ['clock', 'money', 'health', 'season']) assert.equal(s.progress[field], progress[field], `resume ${field}`);
  assert(Math.abs(s.audio_preferences.volumes[0] - engineAfter) < 1e-12, 'live Engine edit did not survive process reload');
  if(firstPersonCheck) {
    retainedFirstPerson(s,firstPersonReceipt,profile);
    const eye=await capture('first-person-process-reloaded','eye');
    assert.equal(eye.camera.fov,firstPersonReceipt.fov);
    s=await call({op:'status'});
    record('f11-fresh-process-retained',s);
  }
  if(audioRangeCheck) {
    s=await call({op:'audio_settings',action:'toggle'});
    await call({op:'audio_settings',action:'down'});
    s=await call({op:'audio_settings',action:'right'});
    assert.equal(s.audio_preferences.volumes[0],1.55,'loaded gain above 100% collapsed on Right');
    assert.equal(s.audio_preferences.last.persistence,'Stored');
    await capture('reloaded-audio-range');
    s=await call({op:'audio_settings',action:'close'});
  }
  if(pavementCheck)s=await waitForPavement({call,step:steps});
  if(fencesCheck)s=await waitFences({call,step:steps});if(standingCheck)s=await waitStanding({call,step:steps});if(landUseCheck)s=await waitLandUse({call,step:steps});
    if(pavedGroundCheck)s=await waitForPavedGround({call,step:steps});
    if(zebraCheck)zebraStatus(s);if(roadPaintCheck)roadPaintStatus(s);if(roadSignsCheck)roadSignStatus(s);
    if(sportsGroundCheck)sportsStatus(s);
    if(utilityCoversCheck)utilityStatus(s);
  if(footShadeCheck)s=await waitForFootShade({call,step:steps});
  if(weatherCheck){await call({op:'view',view:'eye'});s=await waitWeather({call},weatherExpected);const p=await capture('weather-'+weatherExpected+'-fresh-eye','eye');weatherReceipt.fresh=weatherCapture(p,weatherExpected,'eye');}
  if(staticTramCheck)s=await waitStaticTram({call,step:steps});
  const resumedThird=await capture('resumed-third', 'third');if(staticTramCheck)staticTramCapture(resumedThird,{draw:false});if(fencesCheck)fenceCapture(resumedThird,{draw:false});if(footShadeCheck)checkFootShadeCapture(resumedThird,'third');if(asphaltCheck)checkAsphaltCapture(resumedThird,asphaltSource);if(pavementCheck)checkPavementCapture(resumedThird);if(pavedGroundCheck)checkPavedGroundCapture(resumedThird);if(standingCheck)standingCapture(resumedThird,'third');if(landUseCheck)landUseCapture(resumedThird);record('resumed-foot-and-settings',s);
  const exited=startScreenCheck?await call({op:'status'}):null;
  await stop();
  if(startScreenCheck)startScreenReceipt=await checkStartScreen({call,start,stop,out,profile,exited,pointerInput:pointerCheck});
  writeFileSync(join(out, 'result.json'), JSON.stringify({correctness_only: true, performance_qualified: false,weather_check:weatherEvidence(),land_use_check:landUseEvidence(),standing_trees_check:standingEvidence(),mapped_fences_check:fencesEvidence(),static_tram_check:staticTramEvidence(),standing_signs_check:roadSignsEvidence(),road_paint_check:roadPaintEvidence(),zebra_check:zebraEvidence(),sports_ground_check:sportsEvidence(),utility_covers_check:utilityEvidence(),paved_ground_check:pavedGroundEvidence(),pavement_check:pavementEvidence(),asphalt_check:asphaltEvidence(),foot_shade_check:footShadeEvidence(),masonry_check:masonryEvidence(),metalwork_check:metalworkEvidence(),finish_check:finishEvidence(),paint_check:paintEvidence(),shop_sign_check:shopSignsEvidence(),
    fast_correctness:fast,audio_output_checked:!fast,fixed_steps:fixed.stats,cruise_control:cruiseStats,control_sampling:fastControlBatch>1?"held cruise input up to0.1s; per-source-step physics/camera; trajectory equivalence not claimed":"per-step pursuit feedback",peak_speed_sampling:"controller status snapshots",audio_range_check:audioRangeCheck,
    scope: 'default cold TPV walk, timed hatch entry/exit, streamed Physical route, shared F10 action, persisted Engine edit and save/resume; no audible or OS-key injection claim',
    binary, binary_sha256: binaryHash, viewport, driving_controls_sha256:createHash('sha256').update(readFileSync(new URL('./rust-driving-controls.mjs',import.meta.url))).digest('hex'), route, source_seed_sha256:seedHash, device_loss:deviceLoss, wire_check:wireCheck, cockpit_check:cockpitCheck, menu_lang:menuLang, hdr_samples:liveSamples.size===1?[...liveSamples][0]:null, observed_hdr_samples:[...liveSamples],
    photo_check:photoCheck?{...photoReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-photo-check.mjs',import.meta.url))).digest('hex')}:undefined,
    first_person_check:firstPersonReceipt,ground_spacing:groundSpacingEvidence(),street_distance:streetDistanceEvidence(),manual_quality:manualQualityReceipt,
    start_screen_check:startScreenReceipt,
    pointer_ui_check:pointerCheck?{...pointerReceipt,observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-ui-pointer-check.mjs',import.meta.url))).digest('hex'),sources:Object.fromEntries(['sop-native/src/native_pointer.rs','sop-native/src/main.rs','sop-native/src/native_pause_menu.rs','sop-native/src/native_audio_settings.rs','sop-native/src/native_first_person_settings.rs','sop-native/src/native_saved_games.rs','sop-native/src/native_save_transfer.rs','sop-native/src/native_controls_help.rs','sop-native/src/native_character_portraits.rs','sop-render/src/hud.rs','sop-render/src/lib.rs','sop-app/src/character.rs','sop-app/src/start.rs','sop-app/src/settings.rs'].map(p=>[p,createHash('sha256').update(readFileSync(join(root,'rust/crates',p))).digest('hex')]))}:undefined,
    gamepad_check:gamepadCheck?{...gamepadReceipt,fixed_steps:padFixed.stats,zoom_observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-overhead-zoom-check.mjs',import.meta.url))).digest('hex'),observer_sha256:createHash('sha256').update(readFileSync(new URL('./rust-gamepad-check.mjs',import.meta.url))).digest('hex')}:undefined,
    bins_check:binsCheck?{source:binReference,captures:binCaptures,inspected:binsInspected,visual_review_required:true}:undefined,
    tiles: [...tiles], peak_speed: peakSpeed,
    engine_before: engineBefore, engine_after: engineAfter, trace}, null, 2));
  console.log(`Passed native playable Prague route, streamed Physical drive, settings and reload: ${out}`);
  }
  }
} catch(error) {
  if(radioTrafficCheck)writeFileSync(join(out,'last.json'),JSON.stringify({last,trace},null,2));
  if(rapierCheck||radioTrafficCheck)writeFileSync(join(out,'result.json'),JSON.stringify({passed:false,correctness_only:true,
    performance_qualified:false,error:String(error?.stack??error),binary,binary_sha256:binaryHash,
    source_seed_sha256:seedHash,r1_inputs:r1Inputs,trace},null,2));
  throw error;
} finally {
  if (active) {
    const a = active;
    if (!a.exited) {
      if (a.confirmed) try { await send({op: 'shutdown'}, a.port); } catch {}
      await Promise.race([a.done, sleep(3000)]);
      if (!a.exited) { a.child.kill(); await Promise.race([a.done, sleep(3000)]); }
    }
  }
  for (const a of children) { clearTimeout(a.timer); writeFileSync(join(out, `native-${a.number}.log`), a.log); }
  writeFileSync(join(out, 'last.json'), JSON.stringify({trace, last,weather_check:weatherEvidence(),land_use_check:landUseEvidence(),standing_trees_check:standingEvidence(),mapped_fences_check:fencesEvidence(),static_tram_check:staticTramEvidence(),standing_signs_check:roadSignsEvidence(),road_paint_check:roadPaintEvidence(),zebra_check:zebraEvidence(),sports_ground_check:sportsEvidence(),utility_covers_check:utilityEvidence(),paved_ground_check:pavedGroundEvidence(),pavement_check:pavementEvidence(),asphalt_check:asphaltEvidence(),foot_shade_check:footShadeEvidence(),masonry_check:masonryEvidence(),metalwork_check:metalworkEvidence(),finish_check:finishEvidence(),paint_check:paintEvidence(),shop_sign_check:shopSignsEvidence(),fixed_steps:fixed.stats,cruise_control:cruiseStats,bins_check:binsCheck?{source:binReference,captures:binCaptures}:undefined}, null, 2));
  if((rapierCheck||radioTrafficCheck)&&existsSync(join(out,'result.json'))) {
    const result=JSON.parse(readFileSync(join(out,'result.json')));
    result.cleanup=children.map(a=>({run:a.number,exited:a.exited}));
    if(children.some(a=>!a.exited)){result.passed=false;result.cleanup_error='owned child exit was not observed';}
    writeFileSync(join(out,'result.json'),JSON.stringify(result,null,2));
  }
  slot.out();
}
