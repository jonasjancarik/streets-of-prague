// Root-owned serialized device correctness. --inspect-only NEVER starts Chrome.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve, sep } from 'node:path';
import { fixture, sourceBundle, instantiate, readGeometry, bounded, hash, plan, webpDimensions } from './lib/building-stone-reference.mjs';
import { runSource } from './lib/building-stone-gpu-page.mjs';
import { checkIn } from './game-lock.mjs';
import { sourceOutput, gradeOracleHashes } from './rust-reference-grade.mjs';
const root = new URL('../', import.meta.url), args = process.argv.slice(2), value = n => {
    const i = args.indexOf(n);
    if (i < 0)
        return;
    const v = args[i + 1];
    if (!v || v.startsWith('--'))
        throw Error(n + ' requires value');
    return v;
};
if (!args.includes('--inspect-only') && !args.includes('--gpu-authorized'))
    throw Error('GPU requires root serialized device lease (--gpu-authorized); use --inspect-only for CPU preparation');
const directory = value('--geometry');
if (!directory)
    throw Error('--geometry <CPU exported directory> required');
const reference = fixture(root), geometry = readGeometry(directory, reference), bundle = sourceBundle(root), limits = plan(), three = new URL('../', import.meta.resolve('three'));
const assets = {}, assetMetadata = {};
let encodedBytes = 0;
for (const n of ['facades.webp', 'facades-mask.webp', 'street-plaster.webp', 'street-facade-masks.webp', 'shop-displays.webp', 'passage-finishes.webp', 'reflections.webp']) {
    const b = bounded(new URL('public/' + n, root), 32 * 1024 * 1024);
    encodedBytes += b.length;
    if (encodedBytes > 64 * 1024 * 1024)
        throw Error('reference aggregate canonical encoded cap');
    assetMetadata[n] = { ...webpDimensions(b), encoded_bytes: b.length, sha256: hash(b) };
    assets[n] = b;
    bundle.hashes['public/' + n] = hash(b);
}
if (bundle.hashes['public/street-plaster.webp'] !== 'ac9af9b27af08c251e93ccf90122a7e3cb8465b2cd8b968a593f5eb536491138')
    throw Error('canonical plaster changed');
const pkg = JSON.parse(readFileSync(new URL('package.json', three)));
if (pkg.version !== '0.187.0')
    throw Error('Three187 reference version changed');
if (args.includes('--inspect-only'))
    console.log(JSON.stringify({ browser_launched: false, source_hashes: bundle.hashes, profile: bundle.profile, geometry, assets: assetMetadata, encoded_bytes: encodedBytes, limits }, null, 2));
else {
    const out = resolve(value('--out') ?? '');
    if (!value('--out') || existsSync(out))
        throw Error('--out <NEW evidence directory> required');
    mkdirSync(out, { recursive: true });
    const slot = await checkIn('bench', 'source stone material correctness (no timing)');
    await slot.take();
    let record, browser;
    try {
        const { chromium } = await import('playwright');
        browser = await chromium.launch({ channel: 'chrome', headless: true });
        const cdp = await browser.newBrowserCDPSession(), version = await cdp.send('Browser.getVersion');
        if (browser.version() !== '158.0.8127.89' || version.revision !== '@1de57fa19722fa6d6841d4f596c394d015580656')
            throw Error('pinned reference Chrome158 changed');
        const page = await browser.newPage({ viewport: { width: 128, height: 128 }, deviceScaleFactor: 1, isMobile: false, hasTouch: false });
        page.setDefaultTimeout(180000);
        let files = 0, outputBytes = 0, metadataBytes = 0;
        const records = new Map;
        await page.exposeFunction('saveStoneArtifact', (name, data) => {
            if (!/^wall-\d\d-[0-2]-[a-z_-]+\.raw$/.test(name) || ++files > limits.max_jobs)
                throw Error('artifact path/count');
            const b = Buffer.from(data, 'base64');
            outputBytes += b.length;
            if (b.length > 128 * 128 * 16 || outputBytes > limits.max_saved_raw_bytes)
                throw Error('artifact output cap');
            writeFileSync(resolve(out, name), b);
        });
        await page.exposeFunction('saveStoneRecord', (name, data) => {
            if (!/^wall-\d\d-[0-2]-[a-z_-]+\.json$/.test(name))
                throw Error('record path');
            const raw = Buffer.from(JSON.stringify(data));
            metadataBytes += raw.length;
            if (raw.length > 4 * 1024 * 1024 || metadataBytes > limits.max_metadata_bytes)
                throw Error('shader/uniform metadata cap');
            writeFileSync(resolve(out, name), raw);
            records.set(name, data);
        });
        const proj = readFileSync(new URL(import.meta.resolve('proj4').replace(/lib\/index\.js$/, 'dist/proj4-src.js')), 'utf8');
        bundle.hashes['proj4/dist/proj4-src.js'] = hash(Buffer.from(proj));
        await page.route('**/*', async (route) => {
            const u = new URL(route.request().url());
            if (u.origin !== 'http://localhost')
                throw Error('unexpected oracle network');
            const p = u.pathname;
            if (assets[p.slice(1)])
                return route.fulfill({ contentType: 'image/webp', body: assets[p.slice(1)] });
            if (p === '/proj4.js')
                return route.fulfill({ contentType: 'application/javascript', body: 'const module={exports:{}};const exports=module.exports;\n' + proj + '\nexport default module.exports;' });
            if (p.startsWith('/three/')) {
                const base = fileURLToPath(three), path = resolve(base, decodeURIComponent(p.slice(7)));
                if (!path.startsWith(base.endsWith(sep) ? base : base + sep) || !path.endsWith('.js'))
                    throw Error('unsafe Three route');
                const b = bounded(path, 4 * 1024 * 1024);
                bundle.hashes['three/' + p.slice(7)] = hash(b);
                return route.fulfill({ contentType: 'application/javascript', body: b });
            }
            if (p.startsWith('/geometry/')) {
                const n = p.slice(10);
                if (!/^wall-\d\d-[0-2]\.(v44|a36|indices)$/.test(n))
                    throw Error('unsafe geometry route');
                return route.fulfill({ body: bounded(resolve(directory, n), 16 * 1024 * 1024) });
            }
            if (p !== '/' && p !== '/favicon.ico')
                throw Error('unexpected source route ' + p);
            return route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Source stone family correctness</title><script type="importmap">{"imports":{"three":"/three/build/three.module.js","three/webgpu":"/three/build/three.webgpu.js","three/tsl":"/three/build/three.tsl.js"}}</script>' });
        });
        await page.goto('http://localhost/');
        let timer;
        try {
            record = await Promise.race([page.evaluate(runSource, { bundle, instantiateText: instantiate.toString(), walls: geometry.walls, limits }), new Promise((_, reject) => { timer = setTimeout(() => reject(Error('bounded source correctness session exceeded 180s')), 180000); })]);
        }
        finally {
            clearTimeout(timer);
        }
        // Independent, executed source grade/Three RenderOutput callback oracle. This
        // is deliberately NOT labelled a GPU output-pass qualification.
        const cpuGrade = [];
        for (const [name, r] of records)
            if (r.kind === 'hdr') {
                const bytes = readFileSync(resolve(out, name.replace('.json', '.raw'))), half = x => { const sign = x >> 15 ? -1 : 1, e = x >> 10 & 31, m = x & 1023; return e === 0 ? sign * m * 2 ** -24 : e === 31 ? m ? NaN : sign * Infinity : sign * (1 + m / 1024) * 2 ** (e - 15); };
                const rgba = Buffer.alloc(128 * 128 * 4);
                for (let i = 0; i < 128 * 128; i++) {
                    const c = Array.from({ length: 4 }, (_, k) => half(bytes.readUInt16LE(i * 8 + k * 2)));
                    if (!c.every(Number.isFinite))
                        throw Error('nonfinite actual HDR pixel');
                    const o = sourceOutput(r.frame.grade, c);
                    for (let k = 0; k < 4; k++)
                        rgba[i * 4 + k] = Math.round(Math.min(1, Math.max(0, o[k])) * 255);
                }
                const filename = name.replace('.json', '-cpu-grade.rgba');
                writeFileSync(resolve(out, filename), rgba);
                cpuGrade.push({ file: filename, sha256: hash(rgba), bytes: rgba.length });
            }
        record = { ...record, version, node: { node: process.versions.node, v8: process.versions.v8 }, three: pkg.version, geometry, source_hashes: bundle.hashes, grade_oracle_hashes: gradeOracleHashes, metadata_bytes: metadataBytes, saved_raw_bytes: outputBytes, encoded_input_bytes: encodedBytes, assets: assetMetadata, limits, cpu_grade: cpuGrade };
        writeFileSync(resolve(out, 'source-stone-reference.json'), JSON.stringify(record, null, 2));
        console.log(JSON.stringify({ out, jobs: record.jobs.length, readback_bytes: record.readback_bytes, gpu_qualified: false, errors: record.errors }));
    }
    catch (e) {
        writeFileSync(resolve(out, 'source-stone-failure.json'), JSON.stringify({ error: String(e), stack: e.stack, gpu_qualified: false, source_hashes: bundle.hashes }, null, 2));
        throw e;
    }
    finally {
        try { await browser?.close(); }
        finally { slot.out(); }
    }
}
