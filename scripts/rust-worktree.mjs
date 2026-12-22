// Build the native game from several worktrees on one machine without them fighting.
//
//   node scripts/rust-worktree.mjs setup              links the toolchain, map and banks
//   node scripts/rust-worktree.mjs build              release game → .night/sop-native.exe
//   node scripts/rust-worktree.mjs cargo check -p sop-render --release
//   node scripts/rust-worktree.mjs cargo test -p sop-world --release rubbish
//
// There are two lanes, game builds and everything else. A lane runs one cargo at a time,
// first come, first served; a wait is the queue. Prefer --release for checks and tests:
// the dependencies are already built that way.
//
// Every worktree has its own target folder in each lane. They must not share one: cargo
// gives our own crates the same hash in every worktree and compares only file times, so
// it would link another branch's crate without a word. A new folder starts with hard
// links to dependencies that are built already, so only our own crates are compiled.
import { execFileSync, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, linkSync, mkdirSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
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

const lane = action === 'build' ? 'build' : 'checks';
const portable = join(main, '.local-rust');
const env = { ...process.env, CARGO_TARGET_DIR: process.env.SOP_NIGHT_TARGET ?? join(portable, 'night-targets', `${basename(root)}-${lane}`) };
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

const lock = join(homedir(), `.cache/streets-of-prague/${lane}.lock`);
mkdirSync(dirname(lock), { recursive: true });
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch (e) { return e.code === 'EPERM'; } };
// First come, first served: each waiter leaves a ticket, and only the oldest living one
// may take the lock.
const tickets = join(dirname(lock), `${lane}-queue`);
mkdirSync(tickets, { recursive: true });
// SOP_BUILD_FIRST=1 goes ahead of the others: for the one build that everybody waits for.
const ticket = `${String(process.env.SOP_BUILD_FIRST ? 1 : Date.now()).padStart(15, '0')}-${process.pid}`;
writeFileSync(join(tickets, ticket), basename(root));
process.on('exit', () => rmSync(join(tickets, ticket), { force: true }));
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.on(signal, () => process.exit(130));
const ahead = () => readdirSync(tickets).sort().filter((t) => {
  if (t >= ticket) return false;
  if (alive(Number(t.split('-')[1]))) return true;
  rmSync(join(tickets, t), { force: true });
  return false;
}).length;
let said = -1;
for (;;) {
  const before = ahead();
  if (!before) {
    try { writeFileSync(lock, JSON.stringify({ pid: process.pid, where: basename(root) }), { flag: 'wx' }); break; } catch (e) {
      if (e.code !== 'EEXIST' && e.code !== 'EPERM') throw e;
      let held;
      try { held = JSON.parse(readFileSync(lock, 'utf8')); } catch {}
      if (held && !alive(held.pid)) { rmSync(lock, { force: true }); continue; }
    }
  }
  if (said !== before) { console.error(`waiting for cargo, ${before} ahead in the queue`); said = before; }
  await delay(before ? 1000 : 300);
}
process.on('exit', () => rmSync(lock, { force: true }));
rmSync(join(tickets, ticket), { force: true });

function seed(from, to) {
  mkdirSync(to, { recursive: true });
  for (const e of readdirSync(from, { withFileTypes: true })) {
    const a = join(from, e.name), b = join(to, e.name);
    if (e.isDirectory()) seed(a, b); else if (!existsSync(b)) linkSync(a, b);
  }
}
const packages = join(env.CARGO_TARGET_DIR, 'release/build');
if (!existsSync(packages)) for (const shared of ['night-target', 'night-target-checks']) {
  const from = join(portable, shared, 'release/build');
  // Ours never: sop-* crates belong to whichever worktree compiled them last.
  if (existsSync(from)) for (const name of readdirSync(from)) if (!name.startsWith('sop')) seed(join(from, name), join(packages, name));
}

const args = action === 'build' ? ['build', '--release', '--locked', '-p', 'sop-native', '--bin', 'sop-native', ...rest] : rest;
const began = Date.now();
const { status } = spawnSync('cargo', [...args.slice(0, 1), '-j', process.env.SOP_JOBS ?? '5', ...args.slice(1)], { cwd: join(root, 'rust'), env, stdio: 'inherit' });
console.error(`cargo ${args[0]}: ${((Date.now() - began) / 1000).toFixed(0)} s, exit ${status}`);
if (status === 0 && action === 'build') {
  mkdirSync(join(root, '.night'), { recursive: true });
  copyFileSync(join(env.CARGO_TARGET_DIR, 'release/sop-native.exe'), join(root, '.night/sop-native.exe'));
  console.log(join(root, '.night/sop-native.exe'));
}
process.exit(status ?? 1);
