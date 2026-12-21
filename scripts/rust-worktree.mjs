// Build the native game from several worktrees on one machine without them fighting.
//
//   node scripts/rust-worktree.mjs setup              links the toolchain, map and banks
//   node scripts/rust-worktree.mjs build              release game → .night/sop-native.exe
//   node scripts/rust-worktree.mjs cargo check -p sop-render --release
//   node scripts/rust-worktree.mjs cargo test -p sop-world --release rubbish
//
// Every worktree compiles into one shared target folder, so dependencies are built once
// and a worktree's own crates keep their artefacts beside the others'. Cargo runs
// one at a time behind a lock; a wait is the queue. Prefer --release for checks and
// tests: the dependencies are already built that way.
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const common = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: root, encoding: 'utf8' }).trim();
const main = dirname(common);
const [action, ...rest] = process.argv.slice(2);

if (action === 'setup') {
  if (resolve(main) === root) throw Error('run this in a linked worktree');
  for (const path of ['public/data', '.local-rust', '.codex-attachments', 'docs/evidence']) {
    const link = join(root, path);
    if (existsSync(link)) continue;
    mkdirSync(dirname(link), { recursive: true });
    symlinkSync(join(main, path), link, 'junction');
    console.log(`linked ${path}`);
  }
  process.exit(0);
}
if (action !== 'build' && action !== 'cargo') { console.error('setup, build or cargo …'); process.exit(2); }

const portable = join(main, '.local-rust');
const env = { ...process.env, CARGO_TARGET_DIR: process.env.SOP_NIGHT_TARGET ?? join(portable, 'night-target') };
if (existsSync(join(portable, 'cargo/bin/cargo.exe'))) {
  const mingw = readdirSync(portable).find((n) => /^llvm-mingw-.*-ucrt-x86_64$/.test(n));
  const bin = join(portable, mingw, 'bin'), clang = join(bin, 'x86_64-w64-mingw32-clang.exe');
  Object.assign(env, {
    CARGO_HOME: join(portable, 'cargo'), RUSTUP_HOME: join(portable, 'rustup'),
    RUSTUP_TOOLCHAIN: '1.100.1-x86_64-pc-windows-gnullvm',
    CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER: clang, CC_x86_64_pc_windows_gnullvm: clang,
    AR_x86_64_pc_windows_gnullvm: join(bin, 'llvm-ar.exe'),
    CXX_x86_64_pc_windows_gnullvm: join(bin, 'x86_64-w64-mingw32-clang++.exe'),
  });
  const key = Object.keys(env).find((k) => k.toLowerCase() === 'path') ?? 'PATH';
  env[key] = `${bin};${join(portable, 'cargo/bin')};${env[key]}`;
}

const lock = join(homedir(), '.cache/streets-of-prague/build.lock');
mkdirSync(dirname(lock), { recursive: true });
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch (e) { return e.code === 'EPERM'; } };
let said = false;
for (;;) {
  try { writeFileSync(lock, JSON.stringify({ pid: process.pid, where: basename(root) }), { flag: 'wx' }); break; } catch (e) {
    if (e.code !== 'EEXIST' && e.code !== 'EPERM') throw e;
    let held;
    try { held = JSON.parse(readFileSync(lock, 'utf8')); } catch {}
    if (held && !alive(held.pid)) { rmSync(lock, { force: true }); continue; }
    if (!said) { console.error(`waiting for the build in ${held?.where ?? 'another worktree'}`); said = true; }
    await delay(1500);
  }
}
process.on('exit', () => rmSync(lock, { force: true }));

const args = action === 'build' ? ['build', '--release', '--locked', '-p', 'sop-native', '--bin', 'sop-native', ...rest] : rest;
const began = Date.now();
const { status } = spawnSync('cargo', [...args.slice(0, 1), '-j', process.env.SOP_JOBS ?? '7', ...args.slice(1)], { cwd: join(root, 'rust'), env, stdio: 'inherit' });
console.error(`cargo ${args[0]}: ${((Date.now() - began) / 1000).toFixed(0)} s, exit ${status}`);
if (status === 0 && action === 'build') {
  mkdirSync(join(root, '.night'), { recursive: true });
  copyFileSync(join(env.CARGO_TARGET_DIR, 'release/sop-native.exe'), join(root, '.night/sop-native.exe'));
  console.log(join(root, '.night/sop-native.exe'));
}
process.exit(status ?? 1);
