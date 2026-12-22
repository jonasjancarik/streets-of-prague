// Compile the assembled shaders with Direct3D's compiler (FXC), without a window or the game.
//
//   node scripts/rust-fxc-check.mjs               all of them
//   node scripts/rust-fxc-check.mjs glass         those with "glass" in their name
//
// Only Windows can do this. naga's validation and the tests on the Mac accept loops that FXC
// refuses, and in the game a refused pipeline loses every frame that draws it. The list is
// in rust/crates/sop-render/src/fxc_check.rs; add a new shader there.
import { existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

if (process.platform !== 'win32') { console.error('FXC runs on Windows only'); process.exit(2); }
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const run = (...args) => spawnSync(process.execPath, args, {
  cwd: root, stdio: 'inherit', env: { ...process.env, SOP_FXC_ONLY: process.argv[2] ?? '' },
}).status ?? 1;
const quiet = join(root, 'docs/evidence/night/quiet.mjs');
if (existsSync(quiet)) run(quiet);
process.exit(run('scripts/rust-worktree.mjs', 'cargo', 'test', '-p', 'sop-render', '--release', '--lib', '--',
  '--ignored', '--exact', 'fxc_check::fxc_compiles_the_assembled_shaders', '--nocapture'));
