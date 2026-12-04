// Source High/Ultra postprocessing on the ordinary night/wet driving route
// (rust-street-lamp-smoke.mjs --headlights --post). Weather is chosen through
// the actual pause-menu row; nothing is injected. Each capture must have gone
// through the post chain (bloom passes, post output, display-space HUD after
// it) with motion blur exactly where Source main.ts allows it. With the opt-in
// `ao` level (Source Custom ambient shading, `?ao`), every picture must also
// have drawn the GTAO pass and the shaded colour, with its half-size target.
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
export function postShots(shot, {ao = null} = {}) {
  const receipts = [];
  const wrapped = async (label, view) => {
    const s = await shot(label, view);
    receipts.push(postPicture(s, label, ao));
    return s;
  };
  return {shot: wrapped, receipts};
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
  return {bloom_960x640: bloomBytes(960, 640), ao_960x640: aoBytes(960, 640)};
}
