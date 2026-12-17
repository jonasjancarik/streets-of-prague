import * as telemetry from './telemetry.ts';
import { getLang, onLang, t } from './i18n.ts';
import { privacyLink } from './credits.ts';
import { el, sheet, trapField, postForm, humanCheck } from './newsletter.ts';
import { graphicsReport } from './graphicswarning.ts';
import { TEST_VERSION } from './testversion.ts';
import { MAX_CAPSULE, nativeReport, nativeJpeg } from './nativeFeedback.ts';
import { frameReport } from './framelog.ts';
import { deviceReport, watchDevice } from './devicereport.ts';

declare const __APP_VERSION__: string; // set by vite.config.js
declare const __APP_BUILT__: string;
declare const __DATA_VERSION__: string;

// Telling the author what's wrong or missing: a link in the settings opens a form, and
// the message goes to the site's own /api/feedback (worker/index.js), which emails it
// on. The game adds what a bug report needs and players rarely write: its version, the
// browser and graphics card, how smoothly it runs, anything that went wrong, and where the
// player was. A build with no address for it (local development, or before it's set up:
// deploy/feedback) shows none of this.

const URL_ = import.meta.env.VITE_FEEDBACK_URL as string | undefined;
// The newsletter box is offered only where the signup is set up too.
const NEWSLETTER = !!import.meta.env.VITE_SUBSCRIBE_URL;

// The frame rate over the last second or so, and the last few errors the page saw:
// kept as the game runs, for when a message is written.
let fps = 0;
const errors: string[] = [];
if (URL_) {
  let frames = 0, since = performance.now();
  const tick = (now: number) => {
    frames++;
    if (now - since >= 1000) { fps = Math.round(frames * 1000 / (now - since)); frames = 0; since = now; }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
  watchDevice();
  const keep = (what: unknown) => {
    const at = Math.round(performance.now() / 1000);
    errors.push(`${at} s: ${String(what).slice(0, 300)}`);
    if (errors.length > 5) errors.shift();
  };
  window.addEventListener('error', (e) => keep(e.message ? `${e.message} (${e.filename.split('/').pop()}:${e.lineno})` : 'a file failed to load'));
  window.addEventListener('unhandledrejection', (e) => keep(e.reason instanceof Error ? e.reason.message : e.reason));
}

// How the form gets a picture of the game: main.ts says how once the game is running.
let screenshot: () => Promise<string | null> = async () => null;
export const setScreenshot = (fn: () => Promise<string | null>) => { screenshot = fn; };

// The graphics card, as the browser names it (it may decline to).
function card() {
  const gl = document.createElement('canvas').getContext('webgl');
  const info = gl?.getExtension('WEBGL_debug_renderer_info');
  const name = gl && info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : '';
  gl?.getExtension('WEBGL_lose_context')?.loseContext();
  return name || 'not named by the browser';
}

const duration = (s: number) => (s < 90 ? `${Math.round(s)} s` : s < 5400 ? `${Math.round(s / 60)} min` : `${(s / 3600).toFixed(1)} h`);

const PROBLEMS: Record<string, string> = {
  message: 'Write a few words first.',
  email: 'That doesn\'t look like an email address.',
  busy: 'Too many tries from here. Please wait a minute and try again.',
};
const FAILED = 'Sending didn\'t work this time. Please try again later.';

// `frames` and `device`: taken when the form opened (look()).
function context(extra: () => string, frames: string[], device: string[]) {
  const lines = [
    `Version ${__APP_VERSION__} · ${__APP_BUILT__} · map data ${__DATA_VERSION__ || 'local'}${TEST_VERSION ? ' · test version (beta)' : ''}`,
    `Page: ${location.origin}${location.pathname} · language ${getLang()}`,
    `Browser: ${navigator.userAgent}`,
    `Window: ${innerWidth}×${innerHeight} at ${devicePixelRatio}x${matchMedia('(pointer: coarse)').matches ? ' · touch' : ''}`,
  ];
  // Each of the rest may not be there (the start screen, a browser that won't say) and
  // must never stop a message.
  lines.push(...device.slice(0, -1));
  try { lines.push(`Graphics card: ${card()}`); } catch {}
  try { lines.push(extra()); } catch {}
  const drawing = graphicsReport();
  if (drawing) lines.push(drawing);
  lines.push(`Running at ${fps} frames a second · page open for ${duration(performance.now() / 1000)}`, ...frames, ...device.slice(-1));
  const tally = document.getElementById('tally')?.textContent;
  if (tally) lines.push(`Tally: ${tally}`);
  lines.push(errors.length ? `Errors (seconds since the page opened):\n${errors.map((e) => `  ${e}`).join('\n')}` : 'No errors seen');
  return lines.join('\n');
}

// What the player was looking at when they opened the form: a picture of the game, and the
// situation as a scenario that replays it (testkit.ts's snapshot).
type Seen = { picture: Promise<string | null>; scenario: string; context?: string; frames?: string[]; device?: Promise<string[]> };
function look(): Seen {
  let scenario = '', frames: string[] = [];
  try { scenario = window.__test?.snapshot() ?? ''; } catch {}
  try { frames = frameReport(); } catch {}
  return { picture: screenshot().catch(() => null), scenario, frames, device: deviceReport().catch(() => ['Graphics never lost']) };
}

function build(extra: () => string, seen: () => ReturnType<typeof look>, native = false) {
  const { d, title } = sheet();
  const intro = el('p', '', d);
  const form = el('form', 'news-stack', d) as HTMLFormElement;
  const message = el('textarea', '', form) as HTMLTextAreaElement;
  message.name = 'message';
  message.required = true;
  message.rows = 5;
  message.maxLength = 5000;
  message.autofocus = true; // or the dialog would start on its close button
  const email = el('input', '', form) as HTMLInputElement;
  email.type = 'email';
  email.name = 'email';
  email.autocomplete = 'email';
  const trap = trapField(form);
  const news = el('label', 'news-opt', form) as HTMLLabelElement;
  news.hidden = !NEWSLETTER;
  const tick = el('input', '', news) as HTMLInputElement;
  tick.type = 'checkbox';
  tick.disabled = true;
  const tickText = el('span', '', news);
  // It needs an address to write to.
  email.addEventListener('input', () => {
    tick.disabled = !email.value.trim();
    if (tick.disabled) tick.checked = false;
  });
  // Cloudflare's check, asked for only once the newsletter box is ticked: that is the one
  // thing here that emails someone other than the author.
  const check = humanCheck(form);
  tick.addEventListener('change', () => { if (tick.checked) check.start(); });
  const go = el('button', 'news-go', form) as HTMLButtonElement;
  go.type = 'submit';
  const status = el('p', 'news-status', d);
  status.setAttribute('role', 'status');
  const foot = el('p', 'news-foot', d);
  const small = el('span', '', foot);
  privacyLink(foot);

  // What the status line says, kept as the English text so it follows the language.
  let note = '', sending = false, done = false;
  const label = () => {
    title.textContent = t('Send feedback');
    intro.textContent = t('Found a bug, or something you\'d like to see in the game? Write it here.');
    message.ariaLabel = t('Your message');
    email.placeholder = email.ariaLabel = t('Your email address, if you\'d like an answer');
    tickText.textContent = t('Also send me news about the game and the author\'s other projects (you\'ll get an email to confirm)');
    go.textContent = sending ? t('Sending…') : t('Send');
    go.disabled = sending;
    status.textContent = note && t(note);
    status.classList.toggle('bad', !done && !!note);
    form.hidden = intro.hidden = small.hidden = done;
    small.textContent = t(native ? 'The Native picture and scene information shown in your report will be sent with this message.' : 'A picture of the game, its version, your browser and where you are in the game are sent along, to help find the problem.');
  };
  onLang(label);

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (sending || !URL_) return;
    sending = true; note = '';
    label();
    try {
      const { picture, scenario, frames = [], device, context: nativeContext } = seen();
      const wants = NEWSLETTER && tick.checked;
      const token = wants ? await check.token() : '';
      const answer = await postForm(URL_, { token, message: message.value, email: email.value, newsletter: wants, website: trap.value, lang: getLang(), context: nativeContext ?? context(extra, frames, await device ?? []), scenario, screenshot: await picture });
      done = answer.ok;
      if (done) telemetry.did('sent feedback');
      note = done ? (wants && answer.status === 202 ? 'Thank you. Your message is on its way. We couldn\'t confirm that a person is signing up, so the newsletter signup didn\'t go through. You can sign up from the settings.' : wants ? 'Thank you. Your message is on its way. Open the email we sent you to confirm the newsletter.' : 'Thank you. Your message is on its way.') : PROBLEMS[answer.error ?? ''] ?? FAILED;
    } catch (error) {
      note = error instanceof DOMException && error.name === 'TimeoutError'
        ? 'We couldn\'t confirm whether your message arrived. Your message is still here if you want to try again.'
        : FAILED;
    }
    if (!done) check.again();
    sending = false;
    label();
  });
  // Opened again after a message went out, it is ready for another.
  d.addEventListener('close', () => {
    if (!done) return;
    done = false; note = ''; message.value = ''; tick.checked = false; tick.disabled = !email.value.trim();
    label();
  });
  return { dialog:d, busy:()=>sending, reset:()=>{done=false;note='';message.value='';tick.checked=false;tick.disabled=!email.value.trim();label();} };
}

// Whether the form is on screen: the game stands still behind it, as it does behind the settings.
let form: HTMLDialogElement | null = null;
let browserForm: ReturnType<typeof build> | null = null;
export const feedbackOpen = () => !!form?.open;

// The link that opens the form, added to `parent` (nothing, where feedback isn't set
// up). `extra` is a line about the game's state to send along.
export function feedbackLink(parent: HTMLElement, cls: string, { before = () => {}, extra = (): string => '' } = {}) {
  if (!URL_) return null;
  const link = el('button', cls, parent) as HTMLButtonElement;
  link.type = 'button';
  onLang(() => { link.textContent = t('Send feedback'); });
  let seen: ReturnType<typeof look> | null = null;
  const open = () => {
    seen = look(); // before the settings close and the form covers the game
    before();
    browserForm ??= build(extra, () => seen ?? look());
    form = browserForm.dialog; form.showModal();
  };
  link.addEventListener('click', open);
  return open;
}

// Native diagnostics enter only through an explicit local file selection on the
// existing hosted page. They never inherit a browser scene or screenshot.
export function nativeFeedbackLink(parent: HTMLElement, cls: string) {
  if (!URL_ || !new URLSearchParams(location.search).has('native-feedback')) return null;
  const link = el('button', cls, parent) as HTMLButtonElement; link.type = 'button';
  onLang(() => { link.textContent = t('Import Native feedback'); });
  const { d, title } = sheet(); title.textContent = t('Review Native feedback');
  const note = el('p', '', d); note.textContent = t('Choose the report exported by the Native game. Nothing is sent until you write a message and press Send.');
  const file = el('input', '', d) as HTMLInputElement; file.type = 'file'; file.accept = '.json,application/json';
  file.ariaLabel = t('Native feedback report');
  const picture = el('img', 'news-native-preview', d) as HTMLImageElement; picture.alt = t('Picture from the Native game'); picture.hidden = true;
  const details = el('details', '', d); const summary = el('summary', '', details); summary.textContent = t('Native scene and diagnostic information');
  const context = el('pre', 'news-native-context', details);
  const status = el('p', 'news-status', d); status.setAttribute('role', 'status');
  const use = el('button', 'news-go', d) as HTMLButtonElement; use.type = 'button'; use.disabled = true; use.textContent = t('Use this Native report');
  let serial = 0, accepted: Seen | null = null, noteText = '';
  let nativeForm: ReturnType<typeof build> | null = null, opened: Seen | null = null;
  const say = (text: string) => { noteText = text; status.textContent = t(text); };
  onLang(() => {
    title.textContent = t('Review Native feedback'); note.textContent = t('Choose the report exported by the Native game. Nothing is sent until you write a message and press Send.');
    file.ariaLabel = t('Native feedback report'); picture.alt = t('Picture from the Native game'); summary.textContent = t('Native scene and diagnostic information'); use.textContent = t('Use this Native report'); status.textContent = t(noteText);
  });
  file.addEventListener('change', async () => {
    const chosen = file.files?.[0], own = ++serial; if (!chosen) { use.disabled = !accepted; return; }
    use.disabled = true;
    say('Reading the local report…');
    try {
      if (chosen.size > MAX_CAPSULE) throw Error('The Native report is too large.');
      const report = nativeReport(await chosen.text()); const jpeg = await nativeJpeg(report);
      if (own !== serial || !d.open) return;
      accepted = { context: report.context, scenario: report.scenario, picture: Promise.resolve(jpeg) };
      picture.src = jpeg; picture.hidden = false; context.textContent = report.context + '\n\n' + report.scenario;
      use.disabled = false; say('Review the Native picture and information. Your message is written next.');
    } catch { if (own === serial && d.open) { use.disabled = !accepted; say(accepted ? 'This file could not be read. The previous Native report is still shown.' : 'This report could not be read. Choose a valid Native feedback export.'); } }
  });
  d.addEventListener('close', () => { ++serial; use.disabled = !accepted; });
  use.addEventListener('click', () => {
    if (!accepted || use.disabled) return;
    if (nativeForm?.busy()) { say('Wait for the previous message to finish.'); return; }
    const changed = opened !== accepted; opened = accepted; d.close();
    nativeForm ??= build(() => '', () => opened!, true); if (changed) nativeForm.reset();
    form = nativeForm.dialog; form.showModal();
  });
  link.addEventListener('click', () => { d.showModal(); });
  return link;
}
