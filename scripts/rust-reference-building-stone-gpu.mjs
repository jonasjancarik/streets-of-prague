// Root-owned serialized device correctness. --inspect-only NEVER starts Chrome.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve, sep } from 'node:path';
import { fixture, sourceBundle, instantiate, readGeometry, bounded, hash, plan, webpDimensions } from './lib/building-stone-reference.mjs';
import { runSource } from './lib/building-stone-gpu-page.mjs';
import { checkIn } from './game-lock.mjs';
import { gradeOracleHashes } from './rust-reference-grade.mjs';
import { boundedSourceSession, gradeSourceHdr, finalizeReferenceReport } from './lib/source-reference-session.mjs';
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
const samplerProbe=args.includes('--sampler-probe');
const referenceHelperHashes = {};
for (const path of ['scripts/lib/building-stone-gpu-page.mjs', 'scripts/rust-reference-building-stone-gpu.mjs', 'scripts/lib/building-stone-reference.mjs', 'scripts/lib/source-reference-device.mjs', 'scripts/lib/source-reference-session.mjs', 'scripts/rust-reference-grade.mjs', 'rust/crates/sop-world/examples/stone_reference_geometry.rs'])
    referenceHelperHashes[path] = hash(bounded(new URL(path, root), 512 * 1024));
if(samplerProbe){for(const path of ['scripts/lib/building-stone-sampler.mjs','scripts/rust-reference-stone-sampler.mjs'])referenceHelperHashes[path]=hash(bounded(new URL(path,root),64*1024));limits.max_jobs=63;limits.max_saved_raw_bytes=63*128*128*16;limits.max_readback_bytes=2*limits.max_saved_raw_bytes;}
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
    console.log(JSON.stringify({ browser_launched: false, reference_helper_hashes: referenceHelperHashes, source_hashes: bundle.hashes, profile: bundle.profile, geometry, assets: assetMetadata, encoded_bytes: encodedBytes, limits }, null, 2));
else {
    const out = resolve(value('--out') ?? '');
    if (!value('--out') || existsSync(out))
        throw Error('--out <NEW evidence directory> required');
    mkdirSync(out, { recursive: true });
    const slot = await checkIn('bench', 'source stone material correctness (no timing)');
    let record, reportText, browser, launching, files = 0, outputBytes = 0, metadataBytes = 0, cpuGradeReservedBytes = 0, cpuGradeWrittenBytes = 0;
    const browserMessages = [], pageErrors = [];
    let browserEvidenceOverflow = false;
    const assertBrowser = () => {
        if (browserEvidenceOverflow || pageErrors.length || browserMessages.some(m => m.type === 'warning' || m.type === 'error'))
            throw Error('source browser warning/error evidence; reference is unqualified');
    };
    record = await boundedSourceSession({ milliseconds: 180000, cleanupMilliseconds: 10000,
        work: async (deadline) => {
            deadline.check('exclusive device lock');
            await slot.take();
            const { chromium } = await import('playwright');
            deadline.check('browser launch');
            launching = chromium.launch({ channel: 'chrome', headless: true, timeout: deadline.remaining() });
            browser = await launching;
            deadline.check('browser launch complete');
            const cdp = await browser.newBrowserCDPSession(), version = await cdp.send('Browser.getVersion');
            if (browser.version() !== '158.0.8127.89' || version.revision !== '@1de57fa19722fa6d6841d4f596c394d015580656')
                throw Error('pinned reference Chrome158 changed');
            const page = await browser.newPage({ viewport: { width: 128, height: 128 }, deviceScaleFactor: 1, isMobile: false, hasTouch: false });
            page.setDefaultTimeout(deadline.remaining('browser setup'));
            page.on('console', m => {
                if (browserMessages.length >= 128) {
                    browserEvidenceOverflow = true;
                    return;
                }
                browserMessages.push({ type: m.type(), text: m.text().slice(0, 4096) });
            });
            page.on('pageerror', e => {
                if (pageErrors.length >= 32) {
                    browserEvidenceOverflow = true;
                    return;
                }
                pageErrors.push(String(e).slice(0, 4096));
            });
            const records = new Map;
            await page.exposeFunction('saveStoneArtifact', (name, data) => {
                deadline.check('source raw artifact write');
                assertBrowser();
                if (!/^wall-\d\d-[0-2]-[a-z_-]+\.raw$/.test(name) || ++files > limits.max_jobs)
                    throw Error('artifact path/count');
                const b = Buffer.from(data, 'base64');
                outputBytes += b.length;
                if (b.length > 128 * 128 * 16 || outputBytes > limits.max_saved_raw_bytes)
                    throw Error('artifact output cap');
                writeFileSync(resolve(out, name), b);
            });
            await page.exposeFunction('saveStoneRecord', (name, data) => {
                deadline.check('source shader/frame record write');
                assertBrowser();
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
                if (p === '/stone-device.js') {
                    const b = bounded(new URL('scripts/lib/source-reference-device.mjs', root), 64 * 1024);
                    bundle.hashes['scripts/lib/source-reference-device.mjs'] = hash(b);
                    return route.fulfill({ contentType: 'application/javascript', body: b });
                }
                if(p==='/stone-sampler.js'&&samplerProbe){const b=bounded(new URL('scripts/lib/building-stone-sampler.mjs',root),64*1024);return route.fulfill({contentType:'application/javascript',body:b});}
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
            deadline.check('device source draw capture');
            record = await page.evaluate(runSource, { bundle, instantiateText: instantiate.toString(), walls: geometry.walls, limits, samplerProbe });
            if(samplerProbe&&record.jobs.length!==63)throw Error('all63 sampler diagnostics required');
            await deadline.checkpoint('source draw capture complete');
            assertBrowser();
            const globalMetadataBytes = Buffer.byteLength(JSON.stringify(record));
            if (metadataBytes + globalMetadataBytes > limits.max_metadata_bytes)
                throw Error('shared records/global metadata cap');
            // Independent, executed source grade/Three RenderOutput callback oracle. This
            // is deliberately NOT labelled a GPU output-pass qualification.
            const cpuGrade = [];
            for (const [name, r] of records)
                if (r.kind === 'hdr') {
                    await deadline.checkpoint('host grade record ' + name);
                    cpuGradeReservedBytes += 128 * 128 * 4;
                    if (cpuGradeReservedBytes > limits.max_cpu_grade_bytes)
                        throw Error('aggregate CPU-grade output cap');
                    const bytes = bounded(resolve(out, name.replace('.json', '.raw')), 128 * 128 * 8);
                    const rgba = await gradeSourceHdr(bytes, r.frame.grade, { checkpoint: stage => deadline.checkpoint(name + ': ' + stage) });
                    deadline.check('host grade output write ' + name);
                    const filename = name.replace('.json', '-cpu-grade.rgba');
                    writeFileSync(resolve(out, filename), rgba);
                    cpuGradeWrittenBytes += rgba.length;
                    cpuGrade.push({ file: filename, sha256: hash(rgba), bytes: rgba.length });
                }
            await deadline.checkpoint('complete reference report');
            assertBrowser();
            const complete = { ...record, ...(samplerProbe?{sampler_probe:{version:1,frames:7,kinds:9,frozen130_changed:false,substitution_qualified:false}}:{}), browser_messages: browserMessages, page_errors: pageErrors, session_complete: true, gpu_qualified: false, cpu_grade_bytes: cpuGradeWrittenBytes, version, node: { node: process.versions.node, v8: process.versions.v8 }, three: pkg.version, geometry, source_hashes: bundle.hashes, reference_helper_hashes: referenceHelperHashes, grade_oracle_hashes: gradeOracleHashes, metadata_bytes: metadataBytes, saved_raw_bytes: outputBytes, encoded_input_bytes: encodedBytes, assets: assetMetadata, limits, cpu_grade: cpuGrade };
            const finalized = finalizeReferenceReport(complete, metadataBytes, limits.max_metadata_bytes);
            reportText = finalized.text;
            await deadline.checkpoint('complete report byte accounting');
            return finalized.record;
        },
        cleanup: async () => { const owned = browser ?? await launching?.catch(() => null); await owned?.close(); }, release: () => slot.out(),
        onFailure: (error, details) => { writeFileSync(resolve(out, 'source-stone-failure.json'), JSON.stringify({ ...details, error: String(error), stack: error.stack, browser_messages: browserMessages, page_errors: pageErrors, browser_evidence_overflow: browserEvidenceOverflow, browser_created: !!browser, raw_artifact_count: files, saved_raw_bytes: outputBytes, metadata_bytes: metadataBytes, cpu_grade_reserved_bytes: cpuGradeReservedBytes, cpu_grade_written_bytes: cpuGradeWrittenBytes, reference_helper_hashes: referenceHelperHashes, source_hashes: bundle.hashes }, null, 2)); }
    });
    writeFileSync(resolve(out, samplerProbe?'source-stone-sampler-reference.json':'source-stone-reference.json'), reportText);
    console.log(JSON.stringify({ out, jobs: record.jobs.length, readback_bytes: record.readback_bytes, cpu_grade_bytes: record.cpu_grade_bytes, session_complete: true, gpu_qualified: false, errors: record.errors }));
}
