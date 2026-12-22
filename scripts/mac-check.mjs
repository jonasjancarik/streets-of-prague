// Run cargo tests of this checkout's last commit on the MacBook, two jobs at a time there.
//
//   node scripts/mac-check.mjs cargo test -p sop-render --release --lib -- source_shaders
//
// The commit goes straight to a clone on the Mac over SSH (host "macair"), never through
// GitHub, and each worktree has its own tree and target folder there. Commit first: only
// committed files are tested. Its results are for logic, geometry and shader validation;
// the game, its speed and its pictures are judged on Windows. The Mac's wgpu has no OpenGL
// part by itself, and the shader tests use its GLSL writer, hence the extra feature.
import { execFileSync, spawnSync } from 'node:child_process';
import { basename, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
if (args[0] !== 'cargo' || !args[1]) { console.error('usage: node scripts/mac-check.mjs cargo test …'); process.exit(2); }
if (args.includes('sop-render')) args.splice(2, 0, '--features', 'wgpu/angle');
const git = (...a) => execFileSync('git', a, { cwd: root, encoding: 'utf8' }).trim();
const changed = git('status', '--porcelain', '--untracked-files=no');
if (changed) { console.error(`commit these first, the Mac tests commits only:\n${changed}`); process.exit(2); }
const name = basename(root), head = git('rev-parse', 'HEAD');
if (!/^[\w.-]+$/.test(name)) throw Error(`unexpected folder name ${name}`);
const clone = 'projects/streets-of-prague-night';
execFileSync('git', ['push', '-q', '--force', `macair:${clone}`, `HEAD:refs/night/${name}`], { cwd: root, stdio: 'inherit', env: { ...process.env, GIT_LFS_SKIP_PUSH: '1' } });

const quote = (s) => `'${s.replaceAll("'", `'\\''`)}'`;
// lockf holds a lock only as long as its command lives, so a dropped line frees the place.
const job = `
set -e
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH" GIT_LFS_SKIP_SMUDGE=1
cd ~/${clone}; mkdir -p trees targets locks
if [ -d trees/${name} ]; then git -C trees/${name} checkout -q -f --detach ${head}
else git worktree add -q --detach trees/${name} ${head}; fi
# The map isn't in git. shared/ holds a copy of the Windows machine's, for all trees.
mkdir -p trees/${name}/public trees/${name}/.codex-attachments
[ -e trees/${name}/public/data ] || ln -s ~/${clone}/shared/public/data trees/${name}/public/data
for d in shared/.codex-attachments/*; do [ -e "trees/${name}/.codex-attachments/$(basename "$d")" ] || ln -s ~/${clone}/$d trees/${name}/.codex-attachments/; done
export CARGO_TARGET_DIR="$HOME/${clone}/targets/${name}"

cd trees/${name}/rust
start=$(date +%s)
set +e
caffeinate -i ${args.map(quote).join(' ')}
status=$?
echo "mac: ${args[1]} of ${head.slice(0, 9)} took $(( $(date +%s) - start )) s, exit $status" >&2
exit $status`;
// Two places for everybody; the third is for tests of the combined branch before it lands.
const wait = `
mkdir -p ~/${clone}/locks; cd ~/${clone}
export JOB=${quote(job)}
exec lockf -k locks/${name} sh -c 'while :; do for s in ${process.env.SOP_MAC_LANDING ? 3 : '1 2'}; do lockf -k -t 0 locks/slot$s sh -c "touch locks/ran-$$; eval \\"\\$JOB\\""; r=$?; [ -e locks/ran-$$ ] && { rm -f locks/ran-$$; exit $r; }; done; sleep 2; done'`;
const { status } = spawnSync('ssh', ['-o', 'BatchMode=yes', '-o', 'ServerAliveInterval=30', 'macair', 'sh', '-s'], { input: wait, stdio: ['pipe', 'inherit', 'inherit'] });
process.exit(status ?? 1);
