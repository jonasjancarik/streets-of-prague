// Shared inputs for scripted pictures and real-time comparisons. Each launch
// gets a private save. Only live comparisons collect metrics.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { homedir } from 'node:os';
import { setTimeout as delay } from 'node:timers/promises';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { sceneStamp } from './rust-test-assets.mjs';

export const defaultBank = main => join(main, '.codex-attachments/native-beta-1fc762a18d6a');

// The private server announces its assigned port at INFO. Keep that one
// message even when the desktop has RUST_LOG=warn or off.
export function pictureLog(filter = process.env.RUST_LOG) {
  const base = filter || 'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn';
  return base + ',sop_native::test_server=info';
}

export function verifyScene(set, main, options) {
  const local = join(set.bank, 'praha_now');
  set.departures = existsSync(join(local, 'bus-timetable-0.json')) ? local : join(main, 'public/data/praha_now');
  return sceneStamp(set, { ...options, departures: set.departures });
}

// Match native play unless a comparison needs a specific driver path.
export function gpuBackend(value = 'auto') {
  if (!['auto', 'dx12', 'vulkan'].includes(value)) throw Error('Expected --gpu-backend auto, dx12 or vulkan');
  return value;
}

const freePort = () => new Promise((done, reject) => {
  const s = createServer().once('error', reject).listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => done(port)); });
});

export async function sceneLaunch({ save, place, hour, quality, set, options: o, width, height, metrics }) {
  const backend = gpuBackend(o['gpu-backend']);
  mkdirSync(save, { recursive: true });
  const [lat, lon, heading = 0] = place.at;
  // The game's clock counts seconds from Monday midnight; day 1 is a Tuesday.
  writeFileSync(join(save, 'kv-736176653a6175746f.json'), JSON.stringify({
    v: 2, area: 'praha', at: metrics ? Date.now() : 1781604000000, lon, lat, heading, money: 10000, health: 100, heat: 0,
    clock: 86400 + hour * 3600, season: Number(o.season), street: null, car: null, ticket: null,
    weather: { fixed: true, kind: o.weather }, jobs: { done: {}, failed: 0, earned: 0 }, rep: {},
  }));
  if (quality !== 'auto') writeFileSync(join(save, `kv-${Buffer.from('graphics').toString('hex')}.json`), quality);
  if (metrics) writeFileSync(join(save, 'kv-736f756e64.json'), 'off');
  const port = await freePort();
  // An edition with timetables of its own also has its own stop signs beside it.
  const { bank } = set, stops = join(bank, 'stop-bank-v2');
  const life = ['--traffic', '--crowd', '--cycles', '--police', '--buses', '--refuse', '--ambulances', '--fire-brigade', '--stop-waiting',
    '--bus-model-cache', join(bank, 'bus-service-v1.bin'), ...(o.trams || place.trams ? ['--trams', '--tram-model-cache', join(bank, 'tram-services-v2.bin')] : []),
    '--near-traffic-cache', join(bank, 'near-traffic-v1.bin'), '--departures', set.departures,
    ...(existsSync(stops) ? ['--stop-bank-cache', stops] : [])];
  const river = ['--boats', '--boat-model-cache', join(bank, 'river-boats-v1.bin'), '--ferries', '--ferry-model-cache', join(bank, 'ferry-service-v1.bin'),
    '--funiculars', '--funicular-model-cache', join(bank, 'funicular-v1.bin'), '--player-helicopters'];
  const args = ['--stream', '--source-atmosphere', '--rapier-r1', '--rapier-r2', ...(o.life || o.trams || place.trams ? life : []), ...(o.river ? river : []), ...(set.ao ? ['--ao', set.ao] : []),
    ...(o.reflections ? ['--reflections', o.reflections] : []),
    ...(metrics
      ? ['--profile-population-time-ms', '1781604000000', '--profile-drive-telemetry', '--metrics-out', metrics, '--diagnostics', 'gpu']
      : ['--scripted', '--mute', '--test-initial-time-ms', '1781604000000', '--test-render-hz', '20', '--test-step-budget-ms', '250', '--diagnostics', 'basic']),
    '--resume', 'auto', '--start-screen', 'off', '--data', set.data, '--assets', set.assets,
    '--save-dir', save, '--test-port', String(port), '--width', width, '--height', height, '--gpu-backend', backend,
    '--present', ...(metrics && o.startupFrames ? ['fifo', '--frames', String(o.startupFrames)] : ['immediate'])];
  return { port, args };
}

// Quiet times agreed with others on this machine: [{ from, until }] in milliseconds.
async function quietOver() {
  const file = join(homedir(), '.cache/streets-of-prague/quiet.json');
  for (let said = false; ; await delay(3000)) {
    let times = [];
    try { times = JSON.parse(readFileSync(file, 'utf8')); } catch {}
    const now = times.find((q) => Date.now() > q.from - 90_000 && Date.now() < q.until);
    if (!now) return;
    if (!said) { said = true; console.error(`quiet time until ${new Date(now.until).toTimeString().slice(0, 5)}`); }
  }
}
// The game keeps an eighth of the machine's memory free and gives up as it starts when what
// is left can't hold the map, which happens while several builds run. Wait for enough before
// a load, with no turn taken, so that nobody queues behind it.
const NEEDED = Number(process.env.SOP_LOOK_MEMORY_GB || (process.platform === 'darwin' ? 5.5 : 9));
async function enoughMemory() {
  if (process.platform !== 'win32' && process.platform !== 'darwin') return;
  const start = Date.now();
  for (let good = 0, said = false; good < 3;) {
    // As the game reads it: on Windows the smaller of free memory and what can still be
    // promised, on a Mac the free pages and the files' cache that can be dropped.
    let free;
    if (process.platform === 'darwin') {
      const text = spawnSync('vm_stat', { encoding: 'utf8' }).stdout ?? '';
      const [size, idle, inactive, files] = ['page size of', 'Pages free:', 'Pages inactive:', 'File-backed pages:'].map((k) => Number(text.match(new RegExp(`${k}\\s+(\\d+)`))?.[1]));
      free = (idle + Math.min(inactive, files)) * size / 1024 ** 3;
    } else {
      const text = spawnSync('powershell', ['-NoProfile', '-Command',
        '$o=Get-CimInstance Win32_OperatingSystem; [math]::Min($o.FreePhysicalMemory,$o.FreeVirtualMemory)'], { encoding: 'utf8' }).stdout;
      free = Number(text) / 1024 ** 2;
    }
    if (!(free > 0)) return;
    good = free >= NEEDED ? good + 1 : 0;
    if (!good && !said) { said = true; console.error(`${free.toFixed(1)} GB of memory free, waiting for ${NEEDED}…`); }
    if (Date.now() - start > 45 * 60_000) { console.error(`still only ${free.toFixed(1)} GB free after 45 minutes; trying anyway`); return; }
    if (good < 3) await delay(good ? 3000 : 10_000);
  }
}

export async function waitForMachine() {
  await enoughMemory();
  await quietOver();
}
