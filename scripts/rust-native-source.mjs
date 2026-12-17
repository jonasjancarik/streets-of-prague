// Optional project source companion. Read only the pinned Git object tree,
// never checkout bytes, generated local data, user profiles or Git history.
import {spawn, spawnSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {lstatSync, realpathSync, statfsSync} from 'node:fs';
import {open} from 'node:fs/promises';
import {basename, dirname, isAbsolute, relative, resolve, sep} from 'node:path';
import {once} from 'node:events';
import {Readable} from 'node:stream';
import {pipeline} from 'node:stream/promises';
import {createGzip} from 'node:zlib';
import {cleanNativeReleaseSource, checkedBuildIdentity} from './rust-native-build-identity.mjs';
import {sourceHeader} from './rust-unix-archive.mjs';

const roots = Object.freeze([
  'rust', 'src', 'scripts', 'pipeline', 'assets', 'public', 'licences', 'scenarios',
  'worker', 'LICENSE', 'README.md', 'package.json', 'package-lock.json',
  'index.html', 'sound-test.html', 'tsconfig.json', 'vite.config.js', '.gitattributes',
  '.github/workflows/rust.yml', 'docs/handbook.md', 'docs/rust-native-build-identity.md',
  'docs/rust-native-full-package.md', 'docs/rust-native-unix-readiness.md',
  'docs/rust-windows-notices.md', 'docs/rust-windows-portable.md', 'docs/rust-audio-notices.txt',
]);
export {roots as sourceRoots};
const check = (v, m) => { if (!v) throw Error('Native source: ' + m); };
const sha = () => createHash('sha256');
const MiB = 1024 * 1024;
const prefix = 'streets-of-prague/';
const pad = bytes => (512 - bytes % 512) % 512;

export function sourcePair(pkg, source) {
  const identity = checkedBuildIdentity(pkg.binaryBuildIdentity);
  check(pkg.ok === true && /^[a-f0-9]{64}$/.test(pkg.binarySha256), 'verified executable required');
  check(identity.dirty === false && source.dirty === false && identity.commit === source.commit
    && identity.game === source.describe && identity.native === source.native,
    'clean checkout and exact embedded source version, commit and Native version required');
  return identity;
}

export function sourceRows(raw, safeRelative) {
  check(raw.length > 0 && raw.length <= 16 * MiB && raw.at(-1) === 0, 'tree listing bound');
  const records = new TextDecoder('utf-8', {fatal:true}).decode(raw).split('\0');
  records.pop();
  check(records.length <= 65536, 'tree entry bound');
  const seen = new Set();
  const parents = new Map();
  let total = 0;
  const rows = records.map(record => {
    const m = /^(100644|100755) blob ([a-f0-9]{40}) +([0-9]+)\t(.+)$/.exec(record);
    check(m, 'expected regular Git blob');
    const [,mode,oid,length,path] = m;
    safeRelative(path);
    check(roots.some(root => path === root || path.startsWith(root+'/'))
      && !/(^|\/)(?:\.git|\.env(?:\..*)?|node_modules|target|\.codex-attachments)(?:\/|$)|\.(?:pfx|pem|p12|key|log)$/i.test(path),
      'unexpected source path ' + path);
    const key = path.normalize('NFC').toLowerCase();
    check(!seen.has(key) && !parents.has(key), 'duplicate or conflicting source path');
    seen.add(key);
    const parts = path.split('/');
    check(parts.length <= 32, 'source path depth');
    while (parts.length > 1) {
      parts.pop();
      const p = parts.join('/'), k = p.normalize('NFC').toLowerCase();
      check(!seen.has(k) && (!parents.has(k) || parents.get(k) === p), 'source directory collision');
      parents.set(k,p);
    }
    const bytes = Number(length);
    check(Number.isSafeInteger(bytes) && bytes <= 256 * MiB && (total += bytes) <= 4096 * MiB, 'blob size budget');
    const permissions = mode === '100755' ? 0o755 : 0o644;
    sourceHeader(prefix + path, bytes, permissions, false, safeRelative);
    return {path, oid, bytes, permissions};
  });
  for (const root of roots) check(rows.some(r => r.path === root || r.path.startsWith(root+'/')), 'missing ' + root);
  for (const p of ['rust/Cargo.lock','rust/Cargo.toml','rust/crates/sop-native/build.rs',
    'rust/rust-toolchain.toml','rust/vendor/naga/Cargo.toml','scripts/rust.ps1']) {
    check(rows.some(r => r.path === p), 'missing ' + p);
  }
  return {rows, total};
}

async function* contents(source, rows, env, safeRelative) {
  // One bounded request at a time. Never interpret file names as revspecs.
  const child = spawn('git', ['--no-replace-objects','-C',source.checkout,'cat-file','--batch'], {
    env, stdio:['pipe','pipe','ignore'], windowsHide:true, timeout:600000,
  });
  const result = once(child, 'close').catch(() => [null]);
  let failed = false;
  child.stdin.on('error', () => { failed = true; });
  const input = child.stdout[Symbol.asyncIterator]();
  let chunk = Buffer.alloc(0);
  async function take(limit) {
    if (!chunk.length) {
      const part = await input.next();
      check(!part.done, 'truncated Git blob stream');
      chunk = part.value;
    }
    const out = chunk.subarray(0,limit);
    chunk = chunk.subarray(out.length);
    return out;
  }
  async function expect(text) {
    let want = Buffer.from(text);
    while (want.length) {
      const actual = await take(want.length);
      check(actual.equals(want.subarray(0,actual.length)), 'unexpected Git blob framing');
      want = want.subarray(actual.length);
    }
  }
  try {
    for (const r of rows) {
      check(!failed && child.exitCode === null && !child.stdin.destroyed, 'Git reader interrupted');
      child.stdin.write(r.oid + '\n');
      await expect(r.oid + ' blob ' + r.bytes + '\n');
      yield sourceHeader(prefix + r.path, r.bytes, r.permissions, false, safeRelative);
      const blob = createHash('sha1').update('blob ' + r.bytes + '\0');
      const hash = sha();
      let left = r.bytes;
      while (left) {
        const bytes = await take(left);
        left -= bytes.length;
        blob.update(bytes);
        hash.update(bytes);
        yield bytes;
      }
      await expect('\n');
      check(blob.digest('hex') === r.oid, 'Git blob mismatch ' + r.path);
      r.sha256 = hash.digest('hex');
      if (r.path === 'rust/Cargo.lock') check(r.sha256 === source.lockSha256, 'lockfile checkout differs from Git');
      if (pad(r.bytes)) yield Buffer.alloc(pad(r.bytes));
    }
    child.stdin.end();
    check(!chunk.length && (await input.next()).done && (await result)[0] === 0 && !failed, 'Git reader failed');
  } finally {
    if (child.exitCode === null) child.kill();
    await result;
  }
}

export async function sourceCompanion(opts, {verifyPackage, safeRelative}) {
  check(opts._.length === 1 && opts.repo && opts.out &&
    Object.keys(opts).every(k => ['_','repo','out','dryRun'].includes(k)),
    'use source <package dir> --repo <clean checkout> --out <new file.tar.gz> [--dry-run]');
  const env = {...process.env, GIT_NO_REPLACE_OBJECTS:'1', GIT_NO_LAZY_FETCH:'1', GIT_TERMINAL_PROMPT:'0'};
  const pkg = verifyPackage(opts._[0]);
  const source = cleanNativeReleaseSource(resolve(opts.repo), env);
  const identity = sourcePair(pkg, source);
  const out = resolve(opts.out);
  safeRelative(basename(out));
  check(out.endsWith('.tar.gz'), 'archive extension');
  for (let d = dirname(out);; d = dirname(d)) {
    const stat = lstatSync(d);
    check(stat.isDirectory() && !stat.isSymbolicLink(), 'real output directory required');
    if (dirname(d) === d) break;
  }
  for (const root of [pkg.package, source.checkout]) {
    const rel = relative(realpathSync(root), realpathSync(dirname(out)));
    check(isAbsolute(rel) || rel === '..' || rel.startsWith('..'+sep), 'keep output outside package and checkout');
  }
  try {
    lstatSync(out);
    throw Error('Native source: output exists');
  } catch (e) { if (e.code !== 'ENOENT') throw e; }

  const tree = spawnSync('git',['--no-replace-objects','-C',source.checkout,'ls-tree','-r','-l','-z',
    source.commit,'--',...roots],{env, windowsHide:true, timeout:60000, maxBuffer:16*MiB});
  check(!tree.error && tree.status === 0, 'cannot read committed tree');
  const {rows,total} = sourceRows(tree.stdout, safeRelative);
  const result = {identity, target:pkg.target, binarySha256:pkg.binarySha256,
    files:rows.length, sourceBytes:total, output:out};
  const ceiling = total + rows.length * 1024 + 64 * MiB;
  const disk = statfsSync(dirname(out), {bigint:true});
  check(disk.bavail * disk.bsize >= (25n << 30n) + BigInt(ceiling), '25 GiB reserve and archive room required');
  if (opts.dryRun) return {...result, dryRun:true};
  async function* archive() {
    yield* contents(source, rows, env, safeRelative);
    const manifest = Buffer.from(JSON.stringify({
      format:'sop-native-project-source/1', identity, target:pkg.target, binarySha256:pkg.binarySha256,
      rustChannel:source.rustChannel, roots, files:rows,
      instructions:'See docs/rust-native-build-identity.md and docs/rust-native-full-package.md. Use rust/Cargo.lock with the pinned toolchain.',
      scope:'Committed project sources. External dependency downloads, generated map data, SDKs and independent reproducibility and release review remain separate.',
    },null,2)+'\n');
    check(manifest.length <= 48 * MiB, 'source catalogue bound');
    yield sourceHeader(prefix+'native-source-manifest.json', manifest.length, 0o644, false, safeRelative);
    yield manifest;
    yield Buffer.alloc(pad(manifest.length)+1024);
  }
  const hash = sha();
  let bytes = 0;
  const file = await open(out,'wx',0o644);
  try {
    await pipeline(Readable.from(archive(), {objectMode:false}), createGzip(), async compressed => {
      for await (const chunk of compressed) {
        bytes += chunk.length;
        check(bytes <= ceiling, 'compressed byte bound');
        hash.update(chunk);
        await file.writeFile(chunk);
      }
    });
    await file.sync();
  } catch (e) {
    throw Error('Native source: incomplete archive, do not distribute: ' + e.message,{cause:e});
  } finally { await file.close(); }
  return {...result,bytes,sha256:hash.digest('hex')};
}
