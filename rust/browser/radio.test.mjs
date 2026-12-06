// SYNTHETIC tests: plain objects imitate the AudioContext, <audio> elements,
// the page DOM and the Rust radio owner's effect rows. No browser, network,
// station stream, Wasm build or audio device is exercised; the Rust controller
// rules themselves are covered by sop-app's radio tests.
import test from 'node:test';
import assert from 'node:assert/strict';
import { BrowserRadio, EVENT, ROW } from './radio.mjs';
import { RadioSettings } from './radio-settings.mjs';

let unhandled = 0;
process.on('unhandledRejection', () => { unhandled++; });
const flush = () => new Promise((r) => setImmediate(r));
const CTX = 7;
const STATIONS = Array.from({ length: 10 }, (_, i) => ({ id: 's' + i, name: 'Station ' + i, url: 'https://radio.invalid/' + i }));

function param(value = 0) {
  const p = { value, calls: [] };
  for (const m of ['cancelScheduledValues', 'setTargetAtTime', 'setValueAtTime', 'linearRampToValueAtTime']) p[m] = (...a) => { p.calls.push([m, ...a]); };
  return p;
}
function node(extra = {}) {
  const n = { connected: [], disconnected: 0, connect(t) { n.connected.push(t); return t; }, disconnect() { n.disconnected++; }, ...extra };
  return n;
}
function context() {
  const ctx = {
    currentTime: 1, sampleRate: 44100, state: 'running', made: { gains: [], sources: [], buffers: 0, media: [] },
    createGain() { const g = node({ gain: param(1) }); ctx.made.gains.push(g); return g; },
    createBiquadFilter() { return node({ type: '', frequency: param(), Q: param(), gain: param() }); },
    createMediaElementSource(el) { const s = node({ el }); ctx.made.media.push(s); return s; },
    createBuffer(ch, length) { ctx.made.buffers++; const d = new Float32Array(length); return { length, getChannelData: () => d }; },
    createBufferSource() { const s = node({ buffer: null, loop: false, started: null, stopped: null, start(t) { s.started = t; }, stop(t) { s.stopped = t ?? 'now'; } }); ctx.made.sources.push(s); return s; },
  };
  return ctx;
}
// A mocked media endpoint: nothing is fetched; play() resolves or rejects as told.
class FakeAudio {
  constructor(play) { this.listeners = {}; this.paused = true; this.src = ''; this.loads = 0; this.plays = 0; this.readyState = 0; this.networkState = 0; this.error = null; this.nextPlay = play; }
  addEventListener(type, fn, { signal } = {}) { if (signal?.aborted) return; (this.listeners[type] ??= []).push(fn); signal?.addEventListener('abort', () => { this.listeners[type] = this.listeners[type].filter((f) => f !== fn); }); }
  fire(type) { for (const f of this.listeners[type] || []) f(); }
  play() { this.plays++; const r = this.nextPlay?.(this) ?? Promise.resolve(); if (!(r instanceof Promise)) return r; this.paused = false; return r.catch((e) => { this.paused = true; throw e; }); }
  pause() { const was = this.paused; this.paused = true; if (!was) this.fire('pause'); }
  removeAttribute(k) { if (k === 'src') this.src = ''; }
  load() { this.loads++; }
}
// The Rust radio owner stand-in: records every call and answers with the
// effect rows the test queues, exactly in the wire format radio.rs writes.
function owner({ refuse = false } = {}) {
  const g = {
    calls: [], frames: [], media: [], next: [], nextMedia: [], hud: [false, -1],
    radio_attach(page, time, running) { g.calls.push(['attach', page, time, running]); if (refuse) throw Error('car radio CPU admission'); return JSON.stringify({ context: CTX, stations: STATIONS, noise_bytes: 2 * 44100 * 4, queue: 288 }); },
    radio_detach(page) { g.calls.push(['detach', page]); },
    radio_frame(page, time, dt, running) { g.frames.push([page, time, dt, running]); return JSON.stringify({ e: g.next.splice(0), h: g.hud }); },
    radio_media(page, context, generation, kind, time) { g.media.push([page, context, generation, kind]); return JSON.stringify(g.nextMedia.splice(0)); },
    radio_command(kind, value, time) { g.calls.push(['command', kind, value]); return JSON.stringify({ applied: true, station: null, index: -1, e: g.next.splice(0) }); },
  };
  return g;
}
const open = (gen, index) => [ROW.open, CTX, gen, index, 0, 0];
const play = (gen) => [ROW.play, CTX, gen, 0, 0, 0];
const gain = (gen, at, level) => [ROW.gain, CTX, gen, 0, at, level];
const close = (gen) => [ROW.close, CTX, gen, 0, 0, 0];
function setup({ play: playFn, refuse, onFail, controls } = {}) {
  const ctx = context(), made = [];
  const audio = { ctx, generation: 1, bus: { radio: node() } };
  const radio = new BrowserRadio({ createAudio: () => { const a = new FakeAudio(playFn); made.push(a); return a; }, random: () => 0.5, onFail, controls, command: controls ? (k, v) => radio.sent.push([k, v]) : null });
  radio.sent = [];
  const game = owner({ refuse });
  return { ctx, audio, radio, game, made, frame: (dt = 1 / 60, running = true) => radio.service(game, audio, dt, running) };
}

test('attach once per context; open, static, play and gains follow the rows in order', async () => {
  const t = setup();
  t.game.next.push(open(1, 3), [ROW.staticStart, CTX, 1, 0, 1, 0], play(1), [ROW.output, 0, 0, 0, 1, 0.14], gain(1, 1, 1));
  t.frame();
  t.frame();
  assert.equal(t.game.calls.filter((c) => c[0] === 'attach').length, 1);
  assert.equal(t.made.length, 1);
  const el = t.made[0];
  assert.equal(el.src, STATIONS[3].url);
  assert.equal(el.crossOrigin, 'anonymous');
  assert.equal(el.plays, 1);
  assert.equal(t.ctx.made.buffers, 1, 'Source noiseBuffer made lazily for the static');
  const s = t.radio.status();
  assert.equal(s.streams[0].level, 1);
  assert.equal(s.static, true);
  assert.equal(s.noise_bytes, 44100 * 2 * 4);
  // The page reports 'playing' stamped; the frame path delivers it.
  t.game.nextMedia.push([ROW.staticStop, CTX, 1, 0, 1.2, 0]);
  el.fire('playing');
  t.frame();
  assert.deepEqual(t.game.media, [[1, CTX, 1, EVENT.playing]]);
  assert.equal(t.radio.status().static, false);
  await flush();
  assert.equal(unhandled, 0);
});

test('a closed element can never report again; its download is stopped', () => {
  const t = setup();
  t.game.next.push(open(4, 0), play(4));
  t.frame();
  const el = t.made[0];
  t.game.next.push(close(4));
  t.frame();
  assert.equal(el.src, '');
  assert.equal(el.loads, 1);
  el.fire('playing'); el.fire('error'); el.fire('pause');
  t.frame();
  assert.deepEqual(t.game.media, []);
  assert.equal(t.radio.status().streams.length, 0);
});

test('events are bounded and consecutive duplicates coalesce in order', () => {
  const t = setup();
  t.game.next.push(open(1, 0), open(2, 1));
  t.frame();
  const [a, b] = t.made;
  a.fire('pause'); a.fire('pause'); a.fire('playing'); a.fire('pause');
  assert.deepEqual(t.radio.events.map((e) => e.kind), [EVENT.pause, EVENT.playing, EVENT.pause]);
  for (let i = 0; i < 40; i++) (i % 2 ? a : b).fire(i % 4 < 2 ? 'playing' : 'pause');
  assert.equal(t.radio.events.length, 16);
  assert(t.radio.stats.dropped > 0);
  t.frame();
  assert.equal(t.game.media.length, 16);
  assert.equal(t.radio.events.length, 0);
});

test('malformed, foreign or oversized effect batches are refused', () => {
  const t = setup();
  t.frame();
  assert.throws(() => t.radio.apply([[ROW.open, CTX + 1, 9, 0, 0, 0]]), /another controller/);
  assert.throws(() => t.radio.apply([[ROW.open, CTX, 9, 0, 0]]), /Invalid radio effect row/);
  assert.throws(() => t.radio.apply(Array.from({ length: 289 }, () => [ROW.output, 0, 0, 0, 0, 0])), /Unbounded/);
  t.radio.apply([open(1, 0), open(2, 1)]);
  assert.throws(() => t.radio.apply([open(3, 2)]), /maximum of two/);
  assert.throws(() => t.radio.apply([open(4, 10)]), /Invalid radio stream/);
});

test('an autoplay refusal is reported once, held, and retried only on a trusted gesture', async () => {
  let refuse = true;
  const err = Object.assign(new Error('blocked'), { name: 'NotAllowedError' });
  const t = setup({ play: () => (refuse ? Promise.reject(err) : Promise.resolve()) });
  t.game.next.push(open(1, 2), play(1));
  t.frame();
  await flush();
  assert.deepEqual(t.radio.events.map((e) => e.kind), [EVENT.rejected]);
  t.frame();
  t.radio.apply([play(1), play(1)]);
  assert.equal(t.made[0].plays, 1, 'no play() loop while refused');
  assert.equal(t.radio.stats.heldPlays, 2);
  refuse = false;
  t.radio.gesture();
  await flush();
  t.frame();
  assert.deepEqual(t.game.media.map((m) => m[3]), [EVENT.rejected, EVENT.resumed]);
  assert.equal(t.radio.stats.retries, 1);
  // An AbortError from a close is ignored, as Source ignores a rejected play.
  const u = setup({ play: () => Promise.reject(Object.assign(new Error('x'), { name: 'AbortError' })) });
  u.game.next.push(open(1, 0), play(1));
  u.frame();
  await flush();
  assert.equal(u.radio.events.length, 0);
  assert.equal(unhandled, 0);
});

test('hold pauses the elements now; dispose releases everything and detaches once', () => {
  const t = setup();
  t.game.next.push(open(1, 0), play(1), [ROW.staticStart, CTX, 1, 0, 1, 0]);
  t.frame();
  const el = t.made[0];
  t.radio.hold();
  assert.equal(el.paused, true);
  assert.deepEqual(t.radio.events.map((e) => e.kind), [EVENT.pause]);
  t.radio.dispose();
  assert.equal(el.src, '');
  assert.equal(t.radio.status().streams.length, 0);
  assert.equal(t.radio.static, null);
  assert.equal(t.radio.events.length, 0, 'queued events of a closed context are dropped');
  el.fire('playing');
  t.radio.flush(t.game);
  t.radio.flush(t.game);
  assert.deepEqual(t.game.calls.filter((c) => c[0] === 'detach'), [['detach', 1]]);
  // A new context generation gets a new owner; nothing old reaches it.
  t.audio.generation = 2; t.audio.ctx = context();
  t.frame();
  assert.deepEqual(t.game.calls.filter((c) => c[0] === 'attach').map((c) => c[1]), [1, 2]);
  assert.deepEqual(t.game.media, []);
});

test('a refused owner is reported once per context, never retried per frame', () => {
  const t = setup({ refuse: true });
  t.frame(); t.frame(); t.frame();
  assert.equal(t.game.calls.filter((c) => c[0] === 'attach').length, 1);
  assert.match(t.radio.status().refusal, /CPU admission/);
  assert.equal(t.game.frames.length, 0);
});

test('static stays within the paid noise allowance', () => {
  const t = setup();
  t.frame();
  t.radio.noiseAllowance = 1024;
  t.radio.apply([[ROW.staticStart, CTX, 1, 0, 1, 0]]);
  assert.equal(t.ctx.made.buffers, 0);
  assert.equal(t.radio.stats.staticRefused, 1);
});

test('a failed station names itself once for the banner', () => {
  const names = [];
  const t = setup({ onFail: (n) => names.push(n) });
  t.frame();
  t.radio.apply([[ROW.fail, 0, 0, 6, 0, 0]]);
  assert.deepEqual(names, ['Station 6']);
});

test('ordinary controls: the HUD follows Rust and sends only Source commands', () => {
  class El {
    constructor(tag) { this.tagName = tag.toUpperCase(); this.children = []; this.dataset = {}; this.attrs = {}; this.listeners = {}; this.hidden = false; this.options = []; this.value = ''; this.cls = new Set(); this.classList = { toggle: (c, on) => (on ? this.cls.add(c) : this.cls.delete(c)) }; }
    get childElementCount() { return this.children.length; }
    setAttribute(k, v) { this.attrs[k] = String(v); }
    append(...c) { this.children.push(...c); }
    addEventListener(t, f) { (this.listeners[t] ??= []).push(f); }
    dispatch(t, e = {}) { for (const f of this.listeners[t] || []) f({ target: this, ...e }); }
    closest(sel) { return sel === 'button' && this.tagName === 'BUTTON' ? this : null; }
    querySelector(sel) { return this.children.find((c) => c.tagName === sel.toUpperCase()) ?? null; }
    add(o) { this.options.push(o); }
    blur() {}
  }
  globalThis.document = { createElement: (t) => new El(t), activeElement: null };
  globalThis.Option = class { constructor(text, value) { this.text = text; this.value = value; } };
  try {
    const root = new El('div');
    const t = setup({ controls: root });
    t.game.hud = [true, 4];
    t.frame();
    const [prev, list, next, power] = root.children;
    assert.equal(list.options.length, 11);
    assert.deepEqual(list.options.slice(0, 2).map((o) => o.value), ['-1', '0']);
    assert.equal(root.hidden, false);
    assert.equal(list.value, '4');
    root.dispatch('click', { target: next });
    root.dispatch('click', { target: prev });
    root.dispatch('click', { target: power });
    list.value = '7'; list.dispatch('change');
    assert.deepEqual(t.radio.sent, [['next', 0], ['prev', 0], ['set', 0], ['pick', 7]]);
    t.game.hud = [true, -1];
    t.frame();
    assert(list.cls.has('off'));
    root.dispatch('click', { target: power });
    assert.deepEqual(t.radio.sent.at(-1), ['set', 1]);
    t.game.hud = [false, -1];
    t.frame();
    assert.equal(root.hidden, true);
  } finally {
    delete globalThis.document; delete globalThis.Option;
  }
});

test('Source policy controller focus uses the same edit path and never owns policy/storage',()=>{
  const calls=[],model={ready:true,distribution:'random',allowed:Array(10).fill(true)};
  const ui=new RadioSettings((...args)=>{calls.push(args);return {radio_policy:model};});
  ui.model=model;
  assert.equal(ui.key('activate'),false,'closed disclosure leaves ordinary Sound rows alone');
  assert.equal(ui.toggle(),true);assert.deepEqual(calls.shift(),['prepare',0,0]);
  ui.key('right');assert.deepEqual(calls.shift(),['distribution',0,1]);
  ui.key('down');ui.key('left');assert.deepEqual(calls.shift(),['allowed',0,0]);
  assert.equal(model.allowed[0],true,'only the Rust response changes the policy');
  for(let i=0;i<30;i++)ui.key('down');assert.equal(ui.selected,10);
  ui.key('activate');assert.deepEqual(calls.shift(),['allowed',9,0]);
  ui.model={...model,allowed:Array(10).fill(false)};ui.key('activate');assert.deepEqual(calls.shift(),['allowed',9,1]);
  ui.close();assert.equal(ui.key('up'),false);
  const refused=new RadioSettings(()=>null);assert.equal(refused.toggle(),false);assert.equal(refused.open,false);
});

test('Source policy disclosure shows all ten stations, equal/audience choice and caught-storage status',()=>{
  class El{
    constructor(tag){this.tagName=tag.toUpperCase();this.children=[];this.dataset={};this.listeners={};this.attrs={};this.classList={toggle:()=>{}};this.options=[];}
    append(...children){for(const c of children){c.parentElement=this;this.children.push(c);}}
    add(o){this.options.push(o);}
    addEventListener(name,fn){this.listeners[name]=fn;}
    setAttribute(name,value){this.attrs[name]=value;}
    all(){return this.children.flatMap(c=>[c,...c.all()]);}
    querySelectorAll(selector){return this.all().filter(n=>selector==='input'&&n.tagName==='INPUT');}
    querySelector(selector){return this.all().find(n=>selector==='[data-radio-policy]'?'radioPolicy'in n.dataset:selector==='[data-row="radio"]'&&n.dataset.row==='radio');}
    contains(n){return n===this||this.all().includes(n);}
    get nextSibling(){return this.parentElement.children[this.parentElement.children.indexOf(this)+1];}
  }
  const savedDocument=globalThis.document,savedOption=globalThis.Option;
  globalThis.document={createElement:tag=>new El(tag)};
  globalThis.Option=class{constructor(text,value){this.textContent=text;this.value=value;}};
  try{
    const root=new El('div'),row=new El('div');row.dataset.row='radio';root.append(row);
    const calls=[],model={ready:true,distribution:'audience',allowed:Array(10).fill(true),stations:STATIONS,persistence:'Failed'};
    const ui=new RadioSettings((...args)=>{calls.push(args);return {radio_policy:model};});
    ui.render(root,model,'en');assert.equal(ui.nodes.rows.length,10);assert.equal(ui.nodes.select.value,'audience');assert.equal(ui.nodes.select.options[0].textContent,'Equal chance');assert.match(ui.nodes.status.textContent,/still applies this session/);
    ui.nodes.summary.listeners.click({preventDefault(){}});assert.equal(ui.nodes.detail.open,true);
    ui.nodes.rows[9].checked=false;ui.nodes.rows[9].listeners.change();assert.deepEqual(calls.at(-1),['allowed',9,0]);
    ui.render(root,{...model,allowed:Array(10).fill(false),persistence:'Stored'},'cs');assert.equal(ui.nodes.empty.hidden,false);assert.equal(ui.nodes.summary.textContent,'Nastavení rádia · R');assert.equal(ui.nodes.status.hidden,true);
    assert.equal(ui.nodes.rows[9].nextSibling.textContent,'Station 9');
    ui.close();assert.equal(ui.nodes.detail.open,false);
  }finally{globalThis.document=savedDocument;globalThis.Option=savedOption;}
});
