// Source High/Ultra postprocessing on the ordinary night/wet driving route
// (rust-street-lamp-smoke.mjs --headlights --post). Weather is chosen through
// the actual pause-menu row; nothing is injected. Each capture must have gone
// through the post chain (bloom passes, post output, display-space HUD after
// it) with motion blur exactly where Source main.ts allows it. With the opt-in
// `ao` level (Source Custom ambient shading, `?ao`), every picture must also
// have drawn the GTAO pass and the shaded colour, with its half-size target.
// With the opt-in `mirror` (Source Full mirror, `?reflections=mirror`), every
// wet picture must have drawn the reflected MIRROR_LAYER pass into its own
// half-size target and the ground must have read it (src/mirror.ts).
import assert from 'node:assert/strict';
import {selectWeather} from './rust-weather-check.mjs';

// src/webgpu/post.ts / three BloomNode: quarter size, five halving mips, Rgba16Float.
export function bloomBytes(width, height) {
  let x = Math.floor(width * 0.25), y = Math.floor(height * 0.25), first = 0, sum = 0;
  for (let i = 0; i < 5; i++) {
    const t = Math.max(1, x) * Math.max(1, y);
    if (i === 0) first = t;
    sum += t; x = Math.floor(x / 2); y = Math.floor(y / 2);
  }
  return (first + 2 * sum) * 8;
}
// Three GTAONode at Source's resolutionScale 0.5: Math.round per side, R8Unorm.
export const aoBytes = (width, height) => Math.max(1, Math.round(width * 0.5)) * Math.max(1, Math.round(height * 0.5));
// src/mirror.ts drawPlane: Math.round(size * .5) per side; the native mirror is
// drawn with the scene's own pipelines: resolved Rgba16Float + samples x (Rgba16Float + Depth32Float).
export const mirrorExtent = (width, height) => [Math.max(1, Math.round(width * 0.5)), Math.max(1, Math.round(height * 0.5))];
export function mirrorBytes(width, height, samples = 4) {
  const [w, h] = mirrorExtent(width, height);
  return w * h * (samples === 1 ? 12 : 8 + samples * 12);
}
// Source renderMirror: MIRROR = MIRROR_ON && weather.now.wet > 0.02.
export function mirrorPicture(s, label) {
  const m = s.shared_lighting?.mirror, d = s.capture_draw;
  assert(m && d, `capture lacks mirror status/draw receipt at ${label}`);
  assert(m.reflections === 'mirror' && m.mirror_on && m.ground_hook, `Full mirror chosen with the ground hook at ${label}`);
  assert(m.renderer_ready && m.target_ready && m.renderer?.samples, `mirror owner/target at ${label}`);
  const [w, h] = s.shared_lighting.hdr_extent;
  assert.deepEqual(m.target_extent, mirrorExtent(w, h), 'half drawing-buffer mirror');
  assert.equal(m.target_bytes, mirrorBytes(w, h, m.renderer.samples), 'retained mirror bytes');
  const wet = s.progress?.weather?.conditions?.wet ?? 0;
  const due = wet > 0.02;
  assert.equal(d.mirror_passes ?? 0, due ? 1 : 0, `mirror pass gated by the wet ground at ${label}`);
  if (due) {
    assert(Number.isFinite(m.plane) && m.drawn, `mirror plane under the view at ${label}`);
    assert((d.ground_mirror_binds ?? 0) > 0, `ground read the drawn mirror at ${label}`);
    assert((d.mirror_triangles ?? 0) > 0, `mirrored layer drew nothing at ${label}`);
    // Typed facade kits only through the reflected StoneTransforms (never the scene's).
    assert((d.mirror_typed_facade_draws ?? 0) <= (d.mirror_facade_draws ?? 0), `typed facade draws within facade draws at ${label}`);
  } else assert.equal(d.ground_mirror_binds ?? 0, 0, 'dry ground keeps the sky only');
  // Source SeatedDrivers use the SAME authenticated ranges in main and wet
  // mirror. No additional gather or invented occupant is needed for the check.
  const drivers=m.renderer.driver_instances;
  assert(Number.isSafeInteger(drivers)&&drivers>=0,'submitted mirror-driver counter missing');
  assert.equal(drivers,due?(d.near_city_driver_instances??0):0,'wet mirror omitted/duplicated accepted seated-driver rows');
  // Retained with the owner: reflected StoneTransforms 320 B + signal View 80 B.
  assert.equal(m.renderer.family_uniform_bytes, 400, `mirror family uniforms at ${label}`);
  return {label, wet, plane: m.plane, passes: d.mirror_passes ?? 0, facade_draws: d.mirror_facade_draws ?? 0, culled: d.mirror_culled ?? 0,
    typed_facade_draws: d.mirror_typed_facade_draws ?? 0, signal_heads: d.mirror_signal_heads ?? 0, lamp_glows: d.mirror_lamp_glows ?? 0,
    driver_instances:drivers,cycle_instances: d.mirror_cycle_instances ?? 0, family_binds_made: m.renderer.family_binds_made ?? 0,
    triangles: d.mirror_triangles ?? 0, ground_binds: d.ground_mirror_binds ?? 0, target_bytes: m.target_bytes};
}
// Source streaks.ts ("Lights reflect", the default reflections): STREAKS_ON = look &&
// reflections === 'lights'; update() makes none while WET < .03 || LAMP_ON < .03, else
// a quad a lit light near the view, staged for exactly the camera drawn.
export const STREAK_BYTES = 4096 * 48 + 16;
export function streakPicture(s, label, mirror = false) {
  const st = s.shared_lighting?.streaks, d = s.capture_draw;
  assert(st && d, `capture lacks streak status/draw receipt at ${label}`);
  assert.equal(st.lights_on, !mirror, `Lights reflect follows the reflections setting at ${label}`);
  assert(st.renderer_ready && st.renderer, `streak bank at ${label}`);
  assert.equal(st.renderer.gpu_bytes, STREAK_BYTES, 'retained streak bank bytes');
  assert.equal(st.error ?? null, null, `streak staging error at ${label}: ${st.error}`);
  const due = st.lights_on && st.wet >= 0.03 && st.lamp_on >= 0.03;
  assert.equal(st.gated, due, `Source streak gate at ${label}`);
  const g = st.renderer.gather;
  assert.equal(g.offered, g.drawn + g.unlit + g.far + g.low + g.pending + g.capped, `every offered light accounted at ${label}`);
  assert.equal(st.renderer.staged, g.drawn);
  if (due) {
    assert(g.offered > 0, `no lit lights offered on the wet night at ${label}`);
    assert.equal(d.streaks ?? 0, g.drawn, `the staged streaks drawn for this camera at ${label}`);
    assert(g.drawn > 0 && (d.streak_draws ?? 0) === 1, `wet night streaks drawn at ${label}`);
  } else assert.equal(d.streaks ?? 0, 0, `streaks drawn outside Source's gate at ${label}`);
  return {label, wet: st.wet, lamp_on: st.lamp_on, gated: st.gated, drawn: d.streaks ?? 0, gather: g, stale: st.renderer.stale};
}
// src/mirror.ts renderRiverMirror (main.ts riverLevel): the river models
// (boat hulls, ferries and their pontoons, parapet lamps) from the camera
// reflected in the bank plane, read by the open water (water.ts waterShine).
// Drawn unless reflections are 'none', while the water drew, the banks are
// near (strength > .05, street view only) and the camera is .08 above the
// plane. A capture always draws its own picture; longest side 320 px (High)
// in the water's one 320x320 sink; the owner's 4x colour + depth beside it.
export const RIVER_SINK_BYTES = 320 * 320 * 8;
export const riverOwnerBytes = (samples = 4) => 320 * 320 * (samples === 1 ? 4 : samples * 12);
export function riverExtent(width, height) {
  const scale = Math.min(0.5, 320 / Math.max(1, width, height));
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}
// `slabs`: the camera stands on a bridge over the river, so the river pass
// must meet that bridge's slab chunks (surface.ts l.slab on RIVER_MODEL_LAYER,
// World role BridgeSlab), each drawn or culled by the river camera's own
// frustum. Whether they land in the picture depends on the view (a planar
// mirror shows mostly what lies beyond); the drawn count is reported.
export function riverPicture(s, label, {expect = null, slabs: wantSlabs = false} = {}) {
  const r = s.shared_lighting?.river_mirror, d = s.capture_draw;
  assert(r && d, `capture lacks river mirror status/draw receipt at ${label}`);
  const passes = d.river_mirror_passes ?? 0, view = s.game?.view;
  assert(passes === 0 || passes === 1, `one river picture at most at ${label}`);
  assert.equal(d.river_mirror_reused ?? 0, 0, `a capture draws its own river picture at ${label}`);
  const none = r.reflections === 'none';
  assert.equal(r.wanted, !none, `river owner follows the reflections setting at ${label}`);
  if (!none) {
    assert(r.owner_ready && r.renderer_ready && r.renderer, `river owner and water sink at ${label}`);
    assert.equal(r.renderer.sink, 320);
    assert.equal(r.renderer.texture_bytes, riverOwnerBytes(r.renderer.samples), `retained river owner bytes at ${label}`);
  }
  if (none || view === 'overhead') assert.equal(passes, 0, `no river picture ${none ? "with reflections 'none'" : 'from above'} at ${label}`);
  const boats = d.river_mirror_boat_draws ?? 0, ferries = d.river_mirror_ferry_draws ?? 0, lamps = d.river_mirror_lamp_draws ?? 0, triangles = d.river_mirror_triangles ?? 0;
  const slabs = d.river_mirror_slab_draws ?? 0, slabsCulled = d.river_mirror_slab_culled ?? 0, arches = d.river_mirror_arch_draws ?? 0;
  const draws = boats + ferries + lamps + slabs + arches;
  if (!passes) assert.equal(draws + slabsCulled + triangles, 0, `river family draws without the pass at ${label}`);
  else assert.equal(triangles > 0, draws > 0, `river triangles follow its draws at ${label}`);
  if (expect !== null) assert.equal(passes, expect ? 1 : 0, `river mirror at ${label}: level ${r.level}, bank ${JSON.stringify(r.bank)}, water drawn ${r.water_drawn}, decided ${r.decided}`);
  if (passes) assert(String(r.families?.slabs ?? '').startsWith('ready'), `bridge slab family ready at ${label}`);
  if (wantSlabs && passes) assert(slabs + slabsCulled > 0, `bridge slab chunks reach the river pass at ${label}: ${slabs} drawn, ${slabsCulled} culled by the river camera`);
  // The Charles Bridge statues still lack their native producer.
  assert.equal(r.complete_family, false);
  return {label, view, passes, boats, ferries, lamps, slabs, slabs_culled: slabsCulled, arches, triangles, level: r.level ?? null, bank: r.bank ?? null, water_drawn: r.water_drawn, decided: r.decided, draws: r.draws, reuses: r.reuses};
}
// Source car environment atlas (reflections.ts strips read by car.ts/vehicles.ts
// carCoat): STRIPS_ON = wantStrips(look) && loaded; the cars' 16 B frame is
// [strips on, CAR_STREET (not overhead), uWet, uSnow (weather cover)], staged for
// the picture drawn. The strips are the one canonical reflections.webp texture
// (1024x896, 11 sRGB levels) the facade displays share. Each body's kind of
// area (kindAt: district, water within 40 m, 8 km from the Old Town Square)
// is kept until it moves 25 m.
export const CAR_STRIP_BYTES = 4893340;
export const CAR_KINDS = ['oldtown', 'tenements', 'estate', 'villas', 'river', 'park', 'country'];
export function carEnvironmentPicture(s, label) {
  const ce = s.shared_lighting?.car_environment, r = ce?.renderer, a = ce?.areas;
  assert(ce && r && a, `capture lacks car environment status at ${label}`);
  assert.equal(r.strips_loaded, true, `the cars' strips are in at ${label}`);
  assert.equal(r.shared_with_displays, true, `one strips texture shared with the displays at ${label}`);
  assert.equal(r.texture_bytes, CAR_STRIP_BYTES, `strips texture bytes at ${label}`);
  assert.equal(r.buffer_bytes, 16);
  assert(r.staged, `car environment staged for the picture at ${label}`);
  assert.equal(a.stage_error ?? null, null, `car environment staging error at ${label}: ${a.stage_error}`);
  assert.equal(a.error ?? null, null, `district reader error at ${label}: ${a.error}`);
  const c = s.progress?.weather?.conditions, street = s.game?.view !== 'overhead';
  assert(c, `weather conditions at ${label}`);
  const [on, view, wet, snow] = r.control;
  assert.equal(on, 1, `STRIPS_ON at ${label}`);
  assert.equal(view, street ? 1 : 0, `CAR_STREET follows the view at ${label}`);
  assert(Math.abs(wet - Math.min(1, Math.max(0, c.wet))) < 1e-6 && Math.abs(snow - Math.min(1, Math.max(0, c.cover))) < 1e-6, `car wet/snow follow the weather at ${label}`);
  assert(Array.isArray(a.centre), `Old Town Square centre at ${label}`);
  assert(['present', 'absent'].includes(a.districts_file), `districts.json read at ${label}: ${a.districts_file}`);
  if (a.districts_file === 'absent') assert.equal(a.districts, 0);
  else assert(a.districts > 0, `districts decoded at ${label}`);
  const kinds = a.areas.kinds;
  assert.equal(kinds.length, CAR_KINDS.length);
  assert(a.original_hatch === null || CAR_KINDS.includes(a.original_hatch), `Original Hatch kind at ${label}`);
  const asked = kinds.reduce((x, y) => x + y, 0);
  assert(asked <= a.areas.bodies && a.areas.looked_up + a.areas.reused >= asked, `every body this picture has a kind at ${label}`);
  // Without districts.json Source finds no district: only riverbank or country.
  if (a.districts_file === 'absent') assert.equal(asked, kinds[4] + kinds[6], `no district kinds without districts.json at ${label}`);
  return {label, street, wet, snow, uploads: r.uploads, districts: a.districts_file, original_hatch: a.original_hatch,
    kinds: Object.fromEntries(CAR_KINDS.map((k, i) => [k, kinds[i]]).filter(([, n]) => n))};
}
// Source post.ts ?ao: on -> medium (2), 1|2|3 as given.
export const aoLevelOf = (ao) => (ao == null ? 0 : ao === 'on' ? 2 : Number(ao));
const smoothstep = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
// src/main.ts: POST.blur = inCar && eyeStreet && motionBlurOn() ? (full ? 1 : smoothstep(|sp|, 6, 17)) : 0.
export function blurShare(s, settings) {
  if (!(s.game.driving && s.game.view !== 'overhead' && settings.motion_blur)) return 0;
  return settings.blur_full ? 1 : smoothstep(6, 17, Math.hypot(s.game.car.vx, s.game.car.vy));
}

export function postPicture(s, label, ao = null) {
  const post = s.shared_lighting?.post, d = s.capture_draw, level = aoLevelOf(ao);
  assert(post && d, 'capture lacks post status/draw receipt');
  const settings = post.settings;
  assert(settings.glow && settings.ao_level === level, 'ordinary High post settings (with the asked ambient level)');
  assert(post.renderer, 'post owner absent');
  assert(post.renderer.ambient_shading.startsWith(level ? 'prepared' : 'not prepared'), `ambient owner state at ${label}`);
  assert.equal(post.target_ready, true, 'window target lacks bloom chain');
  const [w, h] = s.shared_lighting.hdr_extent;
  const bytes = bloomBytes(w, h) + (level ? aoBytes(w, h) : 0);
  assert.equal(post.target_bytes, bytes, 'retained bloom (+GTAO) bytes');
  assert.equal(s.capture_post_texture_bytes, bytes, 'capture target bloom (+GTAO) bytes');
  assert.equal(d.post_output, 1, 'picture did not go through post output');
  assert.equal(d.post_ambient ?? 0, level ? 1 : 0, `ambient shading drawn at ${label}`);
  assert.equal(d.post_passes, 12 + (level ? 1 : 0), 'high pass + 10 separable blurs + composite (+ GTAO)');
  if (level) {
    const a = post.ambient;
    assert(a && a.wanted_level === level && a.renderer_ready && a.target_ready && a.drawn, `ambient status at ${label}`);
    assert.deepEqual(a.extent, [Math.round(w * 0.5), Math.round(h * 0.5)]);
    assert.equal(a.target_bytes, aoBytes(w, h));
    assert(post.renderer.ambient && post.renderer.ambient.samples === 12 && post.renderer.ambient.radius === 1.5, 'Source GTAO settings');
  } else assert(!post.ambient?.drawn, 'ambient shading drawn while Source default is off');
  const share = blurShare(s, settings);
  assert.equal(d.post_motion_blur, share > 0.001 ? 1 : 0, `motion blur gating at ${label}`);
  return {label, view: s.game.view, driving: s.game.driving, speed: Math.hypot(s.game.car.vx, s.game.car.vy),
    blur_share: share, motion_blur: d.post_motion_blur, passes: d.post_passes, target_bytes: post.target_bytes, ambient: d.post_ambient ?? 0,
    wet: s.progress?.weather?.conditions?.wet ?? null};
}

// Positive ordinary-speed case, not --motion-blur=full or a fabricated ring.
export function wetMotionPicture(s,label,ao=null){
 const post=postPicture(s,label,ao),w=s.weather_fx,p=w?.spray,g=w?.spray_gpu,d=s.capture_draw;
 assert(post.speed>=6.5&&post.speed<=8&&post.blur_share>.001&&post.motion_blur===1,'ordinary current-speed motion blur did not draw');
 assert(!s.shared_lighting.post.settings.blur_full,'positive blur must follow real speed');
 assert(w.ready&&!w.pending&&w.conditions.wet>.4&&w.conditions.rain>.9,'actual wet-road Source weather required');
 assert(p?.current_owner&&p.epoch===s.physics.epoch&&!p.error&&p.emitted>0&&p.live>0&&p.emitters>0,'actual current live tyre-spray ring missing');
 assert(p.cpu_bytes>0&&p.cpu_bytes<=p.cpu_credit+(p.logical_credit??0),'retained spray CPU owners not funded');
 assert(g?.current_owner&&g.epoch===p.epoch&&g.sequence===p.sequence&&g.flushed===g.token,'spray current ring/render upload join');
 assert(g.gpu_retained>0&&g.gpu_retained<=g.gpu_allowance&&g.count===4096,'bounded paid spray bank');
 assert.equal(d.spray_draws,1);assert.equal(d.spray_drops,g.count,'complete actual Source particle bank draw');
 return{post,spray:{epoch:p.epoch,time:p.time,sequence:p.sequence,emitted:p.emitted,live:p.live,rows_hash:p.rows_hash,cpu_bytes:p.cpu_bytes,cpu_credit:p.cpu_credit,logical_credit:p.logical_credit,gpu_retained:g.gpu_retained,gpu_allowance:g.gpu_allowance,token:g.token,flushed:g.flushed,draws:d.spray_draws,drops:d.spray_drops}};
}

// Ordinary rain through the pause menu, then wait for wet streets (Source weather.now.wet).
export async function chooseRain({call, step, shot}) {
  let s = await call({op: 'status'});
  assert(!s.game.driving && !s.game.paused, 'rain is chosen on foot before the drive');
  s = await selectWeather({call, step, shot}, 'rain');
  for (let i = 0; i < 60 && !(s.progress.weather.conditions.wet > 0.4); i++) s = await step({}, 60);
  assert(s.progress.weather.conditions.rain > 0.9 && s.progress.weather.conditions.wet > 0.4, 'ordinary rain did not wet the street');
  return {rain: s.progress.weather.conditions.rain, wet: s.progress.weather.conditions.wet, clock: s.progress.clock};
}

// Wraps the scenario's capture so every picture is checked through the post chain.
export function postShots(shot, {ao = null, mirror = false} = {}) {
  const receipts = [], mirrors = [], streaks = [], cars = [];
  const wrapped = async (label, view) => {
    const s = await shot(label, view);
    receipts.push(postPicture(s, label, ao));
    if (mirror) mirrors.push(mirrorPicture(s, label));
    else assert.equal(s.capture_draw?.mirror_passes ?? 0, 0, 'mirror drawn without the Full mirror setting');
    streaks.push(streakPicture(s, label, mirror));
    cars.push(carEnvironmentPicture(s, label));
    return s;
  };
  return {shot: wrapped, receipts, mirrors, streaks, cars};
}

export function selfTest() {
  assert.equal(bloomBytes(1280, 800), (64000 + 2 * (64000 + 16000 + 4000 + 1000 + 240)) * 8);
  assert.equal(bloomBytes(960, 640), (38400 + 2 * (38400 + 9600 + 2400 + 600 + 150)) * 8);
  const on = {motion_blur: true, blur_full: false};
  const car = (v, view = 'third') => ({game: {driving: true, view, car: {vx: v, vy: 0}}});
  assert.equal(blurShare(car(20), on), 1);
  assert.equal(blurShare(car(5), on), 0);
  assert.equal(blurShare(car(20, 'overhead'), on), 0);
  assert.equal(blurShare({game: {driving: false, view: 'eye', car: {vx: 20, vy: 0}}}, on), 0);
  assert.equal(blurShare(car(0), {motion_blur: true, blur_full: true}), 1);
  assert.equal(blurShare(car(20), {motion_blur: false, blur_full: true}), 0);
  const draw = {post_output: 1, post_passes: 12, post_motion_blur: 0, post_ambient: 0};
  const s = {game: {driving: false, view: 'third', car: {vx: 0, vy: 0}}, capture_draw: draw, capture_post_texture_bytes: bloomBytes(960, 640),
    shared_lighting: {hdr_extent: [960, 640], post: {settings: {glow: true, ao_level: 0, motion_blur: true, blur_full: false}, renderer: {ambient_shading: 'not prepared (x)', ambient: null}, target_ready: true, target_bytes: bloomBytes(960, 640), ambient: {wanted_level: 0, drawn: false}}}};
  postPicture(s, 'self');
  assert.throws(() => postPicture({...s, capture_draw: {...draw, post_output: 0}}, 'plain'));
  assert.throws(() => postPicture({...s, capture_draw: {...draw, post_motion_blur: 1}}, 'stray blur'));
  assert.throws(() => postPicture({...s, capture_draw: {...draw, post_ambient: 1}}, 'stray shading'));
  assert.equal(aoBytes(960, 640), 480 * 320);
  assert.equal(aoBytes(1281, 801), 641 * 401);
  const bytes = bloomBytes(960, 640) + aoBytes(960, 640);
  const ao = {...s, capture_draw: {...draw, post_passes: 13, post_ambient: 1}, capture_post_texture_bytes: bytes,
    shared_lighting: {hdr_extent: [960, 640], post: {...s.shared_lighting.post, settings: {...s.shared_lighting.post.settings, ao_level: 2}, target_bytes: bytes,
      renderer: {ambient_shading: 'prepared: x', ambient: {samples: 12, radius: 1.5}},
      ambient: {wanted_level: 2, renderer_ready: true, target_ready: true, drawn: true, extent: [480, 320], target_bytes: aoBytes(960, 640)}}}};
  postPicture(ao, 'self-ao', 'on');
  assert.throws(() => postPicture(ao, 'level mismatch', '3'));
  assert.throws(() => postPicture({...ao, capture_draw: {...ao.capture_draw, post_ambient: 0}}, 'missing shading', 'on'));
  assert.throws(() => postPicture(s, 'not drawn', '2'));
  assert.deepEqual(mirrorExtent(960, 640), [480, 320]);
  assert.deepEqual(mirrorExtent(1, 1), [1, 1]);
  assert.equal(mirrorBytes(960, 640), 480 * 320 * 56);
  assert.equal(mirrorBytes(1920, 1080), 29030400);
  const mirrorState = {reflections: 'mirror', mirror_on: true, ground_hook: true, renderer_ready: true,
    renderer: {samples: 4, family_uniform_bytes: 400, family_binds_made: 2, driver_instances:3}, target_ready: true,
    target_extent: [480, 320], target_bytes: mirrorBytes(960, 640), plane: 212.3, drawn: true};
  const wet = {...s, progress: {weather: {conditions: {wet: 0.6}}}, shared_lighting: {...s.shared_lighting, mirror: mirrorState},
    capture_draw: {...draw, mirror_passes: 1, ground_mirror_binds: 4, mirror_triangles: 90000, mirror_facade_draws: 30,
      mirror_typed_facade_draws: 24, mirror_signal_heads: 3, mirror_lamp_glows: 12, mirror_cycle_instances: 1, near_city_driver_instances:3}};
  const seen = mirrorPicture(wet, 'self-mirror');
  assert.equal(seen.typed_facade_draws, 24);assert.equal(seen.driver_instances,3);
  assert.throws(()=>mirrorPicture({...wet,capture_draw:{...wet.capture_draw,near_city_driver_instances:4}},'missing driver row'));
  assert.throws(() => mirrorPicture({...wet, capture_draw: {...wet.capture_draw, mirror_typed_facade_draws: 31}}, 'typed beyond drawn'));
  assert.throws(() => mirrorPicture({...wet, shared_lighting: {...wet.shared_lighting, mirror: {...mirrorState, renderer: {samples: 4}}}}, 'family uniforms'));
  assert.throws(() => mirrorPicture({...wet, capture_draw: {...wet.capture_draw, mirror_passes: 0}}, 'missing mirror'));
  assert.throws(() => mirrorPicture({...wet, capture_draw: {...wet.capture_draw, ground_mirror_binds: 0}}, 'unread mirror'));
  assert.throws(() => mirrorPicture({...wet, shared_lighting: {...wet.shared_lighting, mirror: {...mirrorState, target_bytes: 1}}}, 'bytes'));
  const dry = {...wet,shared_lighting:{...wet.shared_lighting,mirror:{...mirrorState,renderer:{...mirrorState.renderer,driver_instances:0}}}, progress: {weather: {conditions: {wet: 0.02}}}, capture_draw: {...draw, mirror_passes: 0, ground_mirror_binds: 0}};
  mirrorPicture(dry, 'self-dry');
  assert.throws(() => mirrorPicture({...dry, capture_draw: {...dry.capture_draw, mirror_passes: 1}}, 'dry mirror'));
  const gather = {offered: 40, drawn: 22, unlit: 2, far: 10, low: 5, pending: 1, capped: 0};
  const lit = {...s, shared_lighting: {...s.shared_lighting, streaks: {lights_on: true, wet: 0.6, lamp_on: 1, gated: true, renderer_ready: true, error: null,
    renderer: {gpu_bytes: STREAK_BYTES, staged: 22, gather, stale: 0}}}, capture_draw: {...draw, streaks: 22, streak_draws: 1}};
  assert.equal(streakPicture(lit, 'self-streaks').drawn, 22);
  assert.throws(() => streakPicture({...lit, capture_draw: {...draw, streaks: 0}}, 'missing streaks'));
  assert.throws(() => streakPicture(lit, 'mirror chosen', true));
  assert.throws(() => streakPicture({...lit, shared_lighting: {...lit.shared_lighting, streaks: {...lit.shared_lighting.streaks, renderer: {...lit.shared_lighting.streaks.renderer, gather: {...gather, far: 9}}}}}, 'unaccounted'));
  const day = {...lit, shared_lighting: {...lit.shared_lighting, streaks: {...lit.shared_lighting.streaks, lamp_on: 0, gated: false,
    renderer: {gpu_bytes: STREAK_BYTES, staged: 0, gather: {offered: 0, drawn: 0, unlit: 0, far: 0, low: 0, pending: 0, capped: 0}, stale: 0}}}, capture_draw: draw};
  streakPicture(day, 'self-day');
  assert.throws(() => streakPicture({...day, capture_draw: {...draw, streaks: 3}}, 'day streaks'));
  const off = {...day, shared_lighting: {...day.shared_lighting, streaks: {...day.shared_lighting.streaks, lights_on: false, lamp_on: 1}}};
  streakPicture(off, 'self-mirror-chosen', true);
  assert.deepEqual(riverExtent(1920, 1080), [320, 180]);
  assert.deepEqual(riverExtent(960, 640), [320, 213]);
  assert.deepEqual(riverExtent(600, 400), [300, 200]);
  assert.equal(riverOwnerBytes(), 4915200);
  const riverState = {reflections: 'lights', wanted: true, owner_ready: true, renderer_ready: true, renderer: {samples: 4, sink: 320, texture_bytes: riverOwnerBytes()},
    water_drawn: true, level: 190.12, bank: [190.4, 190.5, 0.3, 1], decided: 'draw', draws: 9, reuses: 0, complete_family: false,
    families: {slabs: 'ready: surface.ts l.slab'}};
  const quay = {...s, game: {...s.game, view: 'eye'}, shared_lighting: {...s.shared_lighting, river_mirror: riverState},
    capture_draw: {...draw, river_mirror_passes: 1, river_mirror_boat_draws: 3, river_mirror_ferry_draws: 0, river_mirror_lamp_draws: 2, river_mirror_slab_draws: 4, river_mirror_slab_culled: 7, river_mirror_triangles: 5400}};
  assert.equal(riverPicture(quay, 'self-river', {expect: true}).boats, 3);
  assert.equal(riverPicture(quay, 'self-river-bridge', {expect: true, slabs: true}).slabs, 4);
  assert.equal(riverPicture({...quay, capture_draw: {...quay.capture_draw, river_mirror_slab_draws: 0}}, 'self-bridge-all-culled', {slabs: true}).slabs_culled, 7);
  assert.throws(() => riverPicture({...quay, capture_draw: {...quay.capture_draw, river_mirror_slab_draws: 0, river_mirror_slab_culled: 0}}, 'bridge without slabs', {slabs: true}));
  assert.throws(() => riverPicture({...quay, capture_draw: {...draw, river_mirror_slab_culled: 2}}, 'slabs culled without a pass'));
  assert.throws(() => riverPicture({...quay, shared_lighting: {...quay.shared_lighting, river_mirror: {...riverState, families: {slabs: 'missing'}}}}, 'slab family missing'));
  const slabOnly = {...quay, capture_draw: {...draw, river_mirror_passes: 1, river_mirror_slab_draws: 2, river_mirror_triangles: 900}};
  assert.equal(riverPicture(slabOnly, 'self-river-slabs-only', {slabs: true}).triangles, 900);
  assert.throws(() => riverPicture({...quay, capture_draw: {...quay.capture_draw, river_mirror_reused: 1}}, 'capture reused'));
  assert.throws(() => riverPicture({...quay, game: {...quay.game, view: 'overhead'}}, 'river from above'));
  assert.throws(() => riverPicture({...quay, capture_draw: {...quay.capture_draw, river_mirror_triangles: 0}}, 'draws without triangles'));
  assert.throws(() => riverPicture({...quay, capture_draw: {...draw}}, 'missing river', {expect: true}));
  assert.throws(() => riverPicture({...quay, shared_lighting: {...quay.shared_lighting, river_mirror: {...riverState, renderer: {...riverState.renderer, texture_bytes: 1}}}}, 'owner bytes'));
  riverPicture({...quay, game: {...quay.game, view: 'overhead'}, capture_draw: draw}, 'self-river-top', {expect: false});
  riverPicture({...quay, shared_lighting: {...quay.shared_lighting, river_mirror: {reflections: 'none', wanted: false, complete_family: false}}, capture_draw: draw}, 'self-river-none');
  const carState = {renderer: {strips_loaded: true, shared_with_displays: true, texture_bytes: CAR_STRIP_BYTES, buffer_bytes: 16, staged: true, uploads: 3, control: [1, 1, 0.6000000238418579, 0]},
    areas: {centre: [-740.2, -1047.9], districts: 112, districts_file: 'present', error: null, stage_error: null, original_hatch: 'oldtown',
      areas: {bodies: 9, looked_up: 1, reused: 8, kinds: [5, 2, 0, 0, 1, 0, 0]}}};
  const parked = {...s, game: {...s.game, view: 'third'}, progress: {weather: {conditions: {wet: 0.6, cover: 0}}}, shared_lighting: {...s.shared_lighting, car_environment: carState}};
  assert.deepEqual(carEnvironmentPicture(parked, 'self-cars').kinds, {oldtown: 5, tenements: 2, river: 1});
  assert.throws(() => carEnvironmentPicture({...parked, game: {...parked.game, view: 'overhead'}}, 'street flag from above'));
  assert.throws(() => carEnvironmentPicture({...parked, progress: {weather: {conditions: {wet: 0.1, cover: 0}}}}, 'stale wet'));
  assert.throws(() => carEnvironmentPicture({...parked, shared_lighting: {...parked.shared_lighting, car_environment: {...carState, renderer: {...carState.renderer, strips_loaded: false}}}}, 'no strips'));
  assert.throws(() => carEnvironmentPicture({...parked, shared_lighting: {...parked.shared_lighting, car_environment: {...carState, renderer: {...carState.renderer, shared_with_displays: false}}}}, 'second strips copy'));
  const country = {...carState, areas: {...carState.areas, districts: 0, districts_file: 'absent', original_hatch: 'country', areas: {bodies: 3, looked_up: 3, reused: 0, kinds: [0, 0, 0, 0, 1, 0, 2]}}};
  carEnvironmentPicture({...parked, shared_lighting: {...parked.shared_lighting, car_environment: country}}, 'self-cars-no-districts');
  assert.throws(() => carEnvironmentPicture({...parked, shared_lighting: {...parked.shared_lighting, car_environment: {...country, areas: {...country.areas, areas: {...country.areas.areas, kinds: [1, 0, 0, 0, 1, 0, 1]}}}}}, 'district kind without districts'));
  return {car_strips: CAR_STRIP_BYTES, bloom_960x640: bloomBytes(960, 640), ao_960x640: aoBytes(960, 640), mirror_960x640: mirrorBytes(960, 640), streak_bank: STREAK_BYTES, river_owner: riverOwnerBytes(), river_sink: RIVER_SINK_BYTES};
}
