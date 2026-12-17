// Finite Unix package transport. No host tar, shell, game execution or SDK needed.
// This reader intentionally accepts only our canonical USTAR regular files/dirs.
import { createReadStream, createWriteStream, lstatSync, mkdirSync, chmodSync, readFileSync } from 'node:fs';
import { open } from 'node:fs/promises';
import { basename, dirname, join, resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { Readable } from 'node:stream';
import { pipeline } from 'node:stream/promises';
import { createGzip, createGunzip } from 'node:zlib';
const MANIFEST = 'package-manifest.json', BLOCK = 512, CHUNK = 1 << 20;
const check = (v, m) => {
    if (!v)
        throw Error(`Unix archive: ${m}`);
};
const digest = b => createHash('sha256').update(b).digest('hex');
function noLinks(p) {
    for (let q = resolve(p);; q = dirname(q)) {
        try {
            check(!lstatSync(q).isSymbolicLink(), 'linked path refused');
        }
        catch (e) {
            if (e.code !== 'ENOENT')
                throw e;
        }
        if (dirname(q) === q)
            break;
    }
}
function fresh(p) {
    p = resolve(p);
    noLinks(p);
    try {
        lstatSync(p);
        throw Error('Unix archive: output already exists');
    }
    catch (e) {
        if (e.code !== 'ENOENT')
            throw e;
    }
    check(lstatSync(dirname(p)).isDirectory(), 'existing output parent required');
    return p;
}
function pathParts(name, safeRelative) {
    safeRelative(name);
    check(Buffer.byteLength(name) <= 256, 'USTAR path byte bound');
    if (Buffer.byteLength(name) <= 100)
        return { name, prefix: '' };
    for (let at = name.lastIndexOf('/'); at > 0; at = name.lastIndexOf('/', at - 1)) {
        const prefix = name.slice(0, at), leaf = name.slice(at + 1);
        if (Buffer.byteLength(prefix) <= 155 && Buffer.byteLength(leaf) <= 100)
            return { name: leaf, prefix };
    }
    throw Error('Unix archive: path cannot fit canonical USTAR fields');
}
function number(b, at, n, value) {
    const s = value.toString(8);
    check(Number.isSafeInteger(value) && value >= 0 && s.length < n, 'numeric field bound');
    b.write(s.padStart(n - 1, '0') + '\0', at, n, 'ascii');
}
function header(name, size, mode, dir, safeRelative) {
    const p = pathParts(name, safeRelative), b = Buffer.alloc(BLOCK);
    b.write(p.name, 0, 100, 'utf8');
    number(b, 100, 8, mode);
    number(b, 108, 8, 0);
    number(b, 116, 8, 0);
    number(b, 124, 12, size);
    number(b, 136, 12, 0);
    b.fill(32, 148, 156);
    b[156] = dir ? 53 : 48;
    b.write('ustar\0', 257, 6, 'ascii');
    b.write('00', 263, 2, 'ascii');
    b.write(p.prefix, 345, 155, 'utf8');
    const sum = b.reduce((a, n) => a + n, 0);
    b.write(sum.toString(8).padStart(6, '0') + '\0 ', 148, 8, 'ascii');
    return b;
}
function catalogue(manifest, raw, root, safeRelative, limits) {
    check(manifest?.schema === 'sop-unix-portable-preview/1' && Array.isArray(manifest.files) && manifest.files.length > 0 && manifest.files.length <= limits.files, 'finite Unix manifest required');
    safeRelative(root);
    check(!root.includes('/'), 'single package root required');
    const rows = [{ path: MANIFEST, bytes: raw.length, sha256: digest(raw), mode: 0o644 }], dirs = new Set([root]), seen = new Set([MANIFEST.toLowerCase()]);
    let total = 0;
    for (const f of manifest.files) {
        safeRelative(f.path);
        check(!seen.has(f.path.toLowerCase()) && f.path.split('/').length <= limits.depth, 'duplicate/path depth');
        seen.add(f.path.toLowerCase());
        check(Number.isSafeInteger(f.bytes) && f.bytes >= 0 && f.bytes <= limits.fileBytes && /^[a-f0-9]{64}$/.test(f.sha256), 'manifest size/hash');
        check((total += f.bytes) <= limits.totalBytes, 'total payload budget');
        const row = { path: f.path, bytes: f.bytes, sha256: f.sha256, mode: ['binary', 'launcher'].includes(f.role) ? 0o755 : 0o644 };
        rows.push(row);
        for (let p = dirname(f.path).replaceAll('\\', '/'); p !== '.'; p = dirname(p).replaceAll('\\', '/'))
            dirs.add(root + '/' + p);
    }
    for (const p of [...dirs, ...rows.map(f => root + '/' + f.path)])
        pathParts(p, safeRelative);
    return { rows, dirs, total, fileMap: new Map(rows.map(f => [f.path, f])) };
}
async function* fileBytes(root, row) {
    const p = join(root, ...row.path.split('/'));
    noLinks(p);
    const st = lstatSync(p);
    check(st.isFile() && st.size === row.bytes, 'input regular file/size');
    const fd = await open(p, 'r');
    try {
        const before = await fd.stat();
        check(before.dev === st.dev && before.ino === st.ino && before.size === st.size, 'input changed before open');
        const hash = createHash('sha256');
        let at = 0;
        while (at < row.bytes) {
            const b = Buffer.allocUnsafe(Math.min(CHUNK, row.bytes - at));
            let filled = 0;
            while (filled < b.length) {
                const {bytesRead} = await fd.read(b, filled, b.length - filled, at + filled);
                check(bytesRead > 0, 'short input');
                filled += bytesRead;
            }
            at += filled;
            hash.update(b);
            yield b;
        }
        const after = await fd.stat();
        check(after.size === before.size && after.mtimeMs === before.mtimeMs && hash.digest('hex') === row.sha256, 'input changed/hash mismatch');
    }
    finally {
        await fd.close();
    }
}
async function identity(p, limit) {
    const hash = createHash('sha256');
    let bytes = 0;
    for await (const b of createReadStream(p)) {
        bytes += b.length;
        check(bytes <= limit, 'compressed byte budget');
        hash.update(b);
    }
    return { bytes, sha256: hash.digest('hex') };
}
export async function archiveUnix(input, { verifyPackage, safeRelative, limits }) {
    const out = resolve(input);
    noLinks(out);
    const checked = verifyPackage(out);
    check(lstatSync(join(out, MANIFEST)).size <= limits.manifestBytes, 'manifest byte budget');
    const raw = readFileSync(join(out, MANIFEST));
    check(raw.length <= limits.manifestBytes, 'manifest byte budget');
    const manifest = JSON.parse(raw), root = basename(out), cat = catalogue(manifest, raw, root, safeRelative, limits), target = fresh(out + '.tar.gz');
    async function* tar() {
        yield header(root, 0, 0o755, true, safeRelative);
        const first = cat.rows[0];
        yield header(root + '/' + MANIFEST, first.bytes, first.mode, false, safeRelative);
        yield raw;
        yield Buffer.alloc((BLOCK - raw.length % BLOCK) % BLOCK);
        for (const d of [...cat.dirs].filter(d => d !== root).sort())
            yield header(d, 0, 0o755, true, safeRelative);
        for (const f of cat.rows.slice(1)) {
            yield header(root + '/' + f.path, f.bytes, f.mode, false, safeRelative);
            yield* fileBytes(out, f);
            yield Buffer.alloc((BLOCK - f.bytes % BLOCK) % BLOCK);
        }
        yield Buffer.alloc(BLOCK * 2);
    }
    await pipeline(Readable.from(tar()), createGzip({ level: 6 }), createWriteStream(target, { flags: 'wx', mode: 0o644 }));
    check(readFileSync(join(out, MANIFEST)).equals(raw), 'manifest changed during archive');
    verifyPackage(out);
    return { ...checked, tarGz: { path: target, ...await identity(target, limits.totalBytes + limits.manifestBytes + limits.files * limits.depth * BLOCK + 64 * 1024 ** 2), format: 'canonical-ustar-gzip/1', modes: 'directories/binary/launchers0755; other files0644', profileIncluded: false }, qualification: 'Archive bytes only; actual Unix extraction/host/device/signing gates remain separate.' };
}
function text(b, at, n) {
    const f = b.subarray(at, at + n), end = f.indexOf(0), part = end < 0 ? f : f.subarray(0, end);
    check(end < 0 || f.subarray(end).every(v => v === 0), 'noncanonical string padding');
    const s = part.toString('utf8');
    check(Buffer.from(s).equals(part), 'invalid UTF8 name');
    return s;
}
function octal(b, at, n) {
    const s = b.toString('ascii', at, at + n);
    check(/^[0-7]+\0$/.test(s), 'canonical octal field');
    const v = Number.parseInt(s, 8);
    check(Number.isSafeInteger(v), 'numeric overflow');
    return v;
}
function parseHeader(b, safeRelative) {
    const sum = b.reduce((a, n, i) => a + (i >= 148 && i < 156 ? 32 : n), 0);
    check(/^[0-7]{6}\0 $/.test(b.toString('ascii', 148, 156)) && Number.parseInt(b.toString('ascii', 148, 154), 8) === sum, 'header checksum');
    check(b.toString('ascii', 257, 265) === ('ustar\0' + '00'), 'USTAR signature');
    check([48, 53].includes(b[156]), 'only regular files/directories admitted');
    check(b.subarray(157, 257).every(v => v === 0) && b.subarray(265, 345).every(v => v === 0) && b.subarray(500).every(v => v === 0), 'links/owner/device/extensions refused');
    const prefix = text(b, 345, 155), name = (prefix ? prefix + '/' : '') + text(b, 0, 100);
    safeRelative(name);
    pathParts(name, safeRelative);
    const mode = octal(b, 100, 8), uid = octal(b, 108, 8), gid = octal(b, 116, 8), size = octal(b, 124, 12), mtime = octal(b, 136, 12);
    check(uid === 0 && gid === 0 && mtime === 0, 'canonical ownership/time');
    check(b[156] === 48 || size === 0, 'directory content refused');
    return { name, mode, size, dir: b[156] === 53 };
}
export async function extractUnix(input, output, { verifyPackage, safeRelative, limits }) {
    const archive = resolve(input);
    noLinks(archive);
    const st = lstatSync(archive);
    check(st.isFile() && st.size <= limits.totalBytes + limits.manifestBytes + limits.files * limits.depth * BLOCK + 64 * 1024 ** 2, 'compressed input bound');
    const out = fresh(output);
    const maxInflated = limits.totalBytes + limits.manifestBytes + (limits.files * (limits.depth + 2) + 4) * BLOCK;
    const compressed = createReadStream(archive), gunzip = createGunzip();
    compressed.on('error', e => gunzip.destroy(e));
    gunzip.on('error', () => compressed.destroy());
    compressed.pipe(gunzip);
    const it = gunzip[Symbol.asyncIterator]();
    let pending = Buffer.alloc(0), inflated = 0;
    async function take(n, consume) {
        let left = n;
        while (left) {
            if (!pending.length) {
                const v = await it.next();
                check(!v.done, 'truncated archive');
                inflated += v.value.length;
                check(inflated <= maxInflated, 'inflated byte budget');
                pending = v.value;
            }
            const use = pending.subarray(0, Math.min(left, pending.length));
            pending = pending.subarray(use.length);
            left -= use.length;
            await consume(use);
        }
    }
    async function bytes(n) {
        const chunks = [];
        await take(n, b => chunks.push(b));
        return Buffer.concat(chunks, n);
    }
    const seen = new Set(), fileSeen = new Set();
    let root = null, cat = null, manifestRaw = null, count = 0, ended = false;
    try {
        for (;;) {
            const h = await bytes(BLOCK);
            if (h.every(v => v === 0)) {
                check((await bytes(BLOCK)).every(v => v === 0), 'two end blocks required');
                check(!pending.length && (await it.next()).done, 'trailing archive data');
                ended = true;
                break;
            }
            const e = parseHeader(h, safeRelative);
            check(++count <= limits.files * (limits.depth + 1) + 2, 'entry count bound');
            check(!seen.has(e.name.toLowerCase()), 'duplicate/casecolliding entry');
            seen.add(e.name.toLowerCase());
            if (root === null) {
                check(e.dir && !e.name.includes('/') && e.mode === 0o755, 'first entry must be package root0755');
                root = e.name;
                mkdirSync(out, { mode: 0o755 });
                if (process.platform !== 'win32')
                    chmodSync(out, 0o755);
                continue;
            }
            check(e.name.startsWith(root + '/'), 'foreign package root');
            const rel = e.name.slice(root.length + 1);
            safeRelative(rel);
            if (!cat) {
                check(rel === MANIFEST && !e.dir && e.mode === 0o644 && e.size <= limits.manifestBytes, 'manifest must be first bounded file');
                manifestRaw = await bytes(e.size);
                cat = catalogue(JSON.parse(manifestRaw), manifestRaw, root, safeRelative, limits);
                check(e.size === cat.rows[0].bytes, 'manifest size');
            }
            else if (e.dir) {
                check(cat.dirs.has(e.name) && e.mode === 0o755, 'unlisted directory/mode');
                const p = join(out, ...rel.split('/'));
                noLinks(dirname(p));
                mkdirSync(p, { mode: 0o755 });
                if (process.platform !== 'win32')
                    chmodSync(p, 0o755);
                continue;
            }
            else {
                const expected = cat.fileMap.get(rel);
                check(expected && e.size === expected.bytes && e.mode === expected.mode, 'unlisted file/size/mode');
            }
            const expected = cat.fileMap.get(rel);
            check(expected && !fileSeen.has(rel.toLowerCase()), 'file identity');
            fileSeen.add(rel.toLowerCase());
            const p = join(out, ...rel.split('/'));
            noLinks(dirname(p));
            const fd = await open(p, 'wx', e.mode), hash = createHash('sha256');
            try {
                if (rel === MANIFEST) {
                    await fd.writeFile(manifestRaw);
                    hash.update(manifestRaw);
                }
                else
                    await take(e.size, async (b) => {
                        hash.update(b);
                        let at = 0;
                        while (at < b.length) {
                            const { bytesWritten } = await fd.write(b, at, b.length - at);
                            check(bytesWritten > 0, 'short output');
                            at += bytesWritten;
                        }
                    });
            }
            finally {
                await fd.close();
            }
            check(hash.digest('hex') === expected.sha256, 'payload hash mismatch');
            if (process.platform !== 'win32')
                chmodSync(p, e.mode);
            const pad = (BLOCK - e.size % BLOCK) % BLOCK;
            if (pad)
                check((await bytes(pad)).every(v => v === 0), 'nonzero file padding');
        }
        check(ended && cat && fileSeen.size === cat.rows.length && [...cat.dirs].every(d => seen.has(d.toLowerCase())), 'incomplete declared package');
        if (process.platform !== 'win32') {
            for (const f of cat.rows)
                check((lstatSync(join(out, ...f.path.split('/'))).mode & 0o777) === f.mode, 'extracted file mode');
            for (const d of cat.dirs) {
                const rel = d === root ? '' : d.slice(root.length + 1);
                check((lstatSync(join(out, ...rel.split('/'))).mode & 0o777) === 0o755, 'extracted directory mode');
            }
        }
        const after = lstatSync(archive);
        check(after.isFile() && after.dev === st.dev && after.ino === st.ino && after.size === st.size && after.mtimeMs === st.mtimeMs, 'archive changed during extraction');
        const checked = verifyPackage(out);
        return { ...checked, extraction: { archive, ...await identity(archive, st.size), directory: out, modesVerified: process.platform !== 'win32', encodedModesVerified: true }, qualification: 'Content/archive verification only; clean-machine gameplay, audio/GPU and Apple distribution remain separate.' };
    }
    finally {
        compressed.destroy();
        gunzip.destroy();
        await it.return?.();
    }
}

// The separate source companion uses the same bounded USTAR encoder.
export {header as sourceHeader};
