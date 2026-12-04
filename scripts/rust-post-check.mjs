// Source High/Ultra postprocessing on the ordinary night/wet driving route
// (rust-street-lamp-smoke.mjs --headlights --post). Weather is chosen through
// the actual pause-menu row; nothing is injected. Each capture must have gone
// through the post chain (bloom passes, post output, display-space HUD after
// it) with motion blur exactly where Source main.ts allows it.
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
const smoothstep = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
// src/main.ts: POST.blur = inCar && eyeStreet && motionBlurOn() ? (full ? 1 : smoothstep(|sp|, 6, 17)) : 0.
export function blurShare(s, settings) {
  if (!(s.game.driving && s.game.view !== 'overhead' && settings.motion_blur)) return 0;
  return settings.blur_full ? 1 : smoothstep(6, 17, Math.hypot(s.game.car.vx, s.game.car.vy));
}

export function postPicture(s, label) {
  const post = s.shared_lighting?.post, d = s.capture_draw;
  assert(post && d, 'capture lacks post status/draw receipt');
  const settings = post.settings;
  assert(settings.glow && settings.ao_level === 0, 'ordinary High post settings');
  assert(post.renderer && post.renderer.ambient_shading.startsWith('unavailable'), 'post owner absent / AO claimed');
  assert.equal(post.target_ready, true, 'window target lacks bloom chain');
  const [w, h] = s.shared_lighting.hdr_extent;
  assert.equal(post.target_bytes, bloomBytes(w, h), 'retained bloom bytes');
  assert.equal(s.capture_post_texture_bytes, bloomBytes(w, h), 'capture target bloom bytes');
  assert.equal(d.post_output, 1, 'picture did not go through post output');
  assert.equal(d.post_passes, 12, 'high pass + 10 separable blurs + composite');
  const share = blurShare(s, settings);
  assert.equal(d.post_motion_blur, share > 0.001 ? 1 : 0, `motion blur gating at ${label}`);
  return {label, view: s.game.view, driving: s.game.driving, speed: Math.hypot(s.game.car.vx, s.game.car.vy),
    blur_share: share, motion_blur: d.post_motion_blur, passes: d.post_passes, target_bytes: post.target_bytes,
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
export function postShots(shot) {
  const receipts = [];
  const wrapped = async (label, view) => {
    const s = await shot(label, view);
    receipts.push(postPicture(s, label));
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
  const draw = {post_output: 1, post_passes: 12, post_motion_blur: 0};
  const s = {game: {driving: false, view: 'third', car: {vx: 0, vy: 0}}, capture_draw: draw, capture_post_texture_bytes: bloomBytes(960, 640),
    shared_lighting: {hdr_extent: [960, 640], post: {settings: {glow: true, ao_level: 0, motion_blur: true, blur_full: false}, renderer: {ambient_shading: 'unavailable: x'}, target_ready: true, target_bytes: bloomBytes(960, 640)}}};
  postPicture(s, 'self');
  assert.throws(() => postPicture({...s, capture_draw: {...draw, post_output: 0}}, 'plain'));
  assert.throws(() => postPicture({...s, capture_draw: {...draw, post_motion_blur: 1}}, 'stray blur'));
  return {bloom_960x640: bloomBytes(960, 640)};
}
