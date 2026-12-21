// Pictures of GLB models in a piece of street, without the game: for shape, scale and
// colour while modelling. Takes seconds and needs no place in the game queue.
//
//   node scripts/render-model.mjs --out docs/evidence/night/cars/estate public/estate-street.glb
//   node scripts/render-model.mjs --out DIR/name --night --gap 1.5 before.glb after.glb
//
// Writes OUT-eye.png, -close, -third and -overhead (the game's normal height), several
// models side by side, with a 1.75 m grey block for scale. Materials that the game's
// shaders make are missing, so finish with one look in the game (scripts/rust-look.mjs).
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { runningBench } from './game-lock.mjs';

const { values: o, positionals: files } = parseArgs({ allowPositionals: true, options: {
  out: { type: 'string' }, night: { type: 'boolean', default: false }, gap: { type: 'string', default: '1' } } });
if (!o.out || !files.length) { console.error('needs --out DIR/name and GLB files'); process.exit(2); }
const blender = [process.env.BLENDER, join(homedir(), '.cache/yatinyprague/blender/5.2.4/blender-5.2.4-windows-x64/blender.exe')].find((p) => p && existsSync(p)) ?? 'blender';
mkdirSync(dirname(resolve(o.out)), { recursive: true });
// It uses the GPU for a few seconds, so it keeps out of a benchmark's way.
if (runningBench()) console.error('waiting for a benchmark to finish');
while (runningBench()) await delay(1000);
const { status, stdout, stderr } = spawnSync(blender, ['-b', '--factory-startup', '-t', '4', '--python-exit-code', '1', '-P', join(dirname(fileURLToPath(import.meta.url)), 'render_model.py'), '--', resolve(o.out), o.night ? 'night' : 'day', o.gap, ...files], { encoding: 'utf8', maxBuffer: 1 << 26 });
console.log(stdout.split('\n').filter((l) => /triangles|^Saved/.test(l)).join('\n'));
if (status) { console.error(stdout.slice(-1500), stderr.slice(-2500)); process.exit(1); }
