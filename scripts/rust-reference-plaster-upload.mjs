// ROOT-OWNED SERIALIZED GPU correctness only. Child presentation lane never runs
// --gpu-authorized. --inspect-only and node --test offline checks do not launch Chrome.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve, sep } from 'node:path';
import { hash, mipPlan, flipRows, compareBytes, roundingDiagnostics, readCandidate, readBounded, ORIGINAL_SHA256, ENCODED_BYTES, CHAIN_BYTES } from './lib/plaster-upload-reference.mjs';
const root = new URL('../', import.meta.url), args = process.argv.slice(2), three = new URL('../', import.meta.resolve('three'));
const value = name => { const at = args.indexOf(name); if (at < 0)
    return undefined; if (!args[at + 1] || args[at + 1].startsWith('--'))
    throw Error(name + ' requires a value'); return args[at + 1]; };
const cpuOnly = args.includes('--inspect-only');
if (!cpuOnly && !args.includes('--gpu-authorized'))
    throw Error('GPU probe requires the root serialized device lease (--gpu-authorized). Use --inspect-only for CPU artifact checks.');
const candidatePath = value('--candidate');
if (!candidatePath)
    throw Error('--candidate <offline Rust export directory> required');
const implementation = readFileSync(new URL('rust/crates/sop-render/src/building_stone_texture.rs', root));
const candidate = readCandidate(candidatePath, implementation), plan = mipPlan(), readbackBytes = plan.reduce((n, p) => n + p.readback_bytes, 0);
const budget = { canonical_encoded_bytes: ENCODED_BYTES, rgba_mip_bytes: CHAIN_BYTES, padded_gpu_readback_bytes: readbackBytes, source_mip_uniform_bytes: 8, known_gpu_texture_buffer_payload_bytes: CHAIN_BYTES + readbackBytes + 8, excludes: 'Sampler/pipeline/bind/driver allocations and browser image/font/JavaScript/transfer heap. No arbitrary decoder/browser process scratch ceiling or performance claim.' };
if (cpuOnly) {
    console.log(JSON.stringify({ gpu_qualified: false, browser_launched: false, candidate: resolve(candidatePath), candidate_base: candidate.manifest.base_sha256, levels: plan, budget }, null, 2));
}
else {
    const output = value('--out');
    if (!output)
        throw Error('--out <NEW evidence directory> required; prior evidence is never overwritten');
    const out = resolve(output);
    if (existsSync(out))
        throw Error('Evidence output already exists; preserve it and choose a fresh directory');
    const threePackage=readFileSync(new URL('package.json',three));
    if(JSON.parse(threePackage).version!=='0.187.0')throw Error('Pinned source Three187 changed; qualify a new version explicitly');
    const assets = {};
    for (const name of ['street-plaster.webp', 'street-facade-masks.webp', 'shop-displays.webp'])
        assets[name] = readBounded(new URL('public/' + name, root), name==='street-plaster.webp'?ENCODED_BYTES:2*1024*1024,name==='street-plaster.webp'?ENCODED_BYTES:undefined);
    if (assets['street-plaster.webp'].length !== ENCODED_BYTES || hash(assets['street-plaster.webp']) !== ORIGINAL_SHA256)
        throw Error('canonical encoded source plaster changed');
    const source = readFileSync(new URL('src/facadeFinishes.ts', root), 'utf8');
    if (!source.includes('import.meta.env.BASE_URL'))
        throw Error('source BASE_URL boundary moved');
    const { default: ts } = await import('typescript'), { chromium } = await import('playwright');
    const module = ts.transpileModule(source.replaceAll('import.meta.env.BASE_URL', JSON.stringify('/')), { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ES2022 } }).outputText;
    const sourceHashes = { 'src/facadeFinishes.ts': hash(Buffer.from(source)), 'rust/crates/sop-render/src/building_stone_texture.rs': hash(implementation),'three/package.json':hash(threePackage) };
    for (const [name, bytes] of Object.entries(assets))
        sourceHashes['public/' + name] = hash(bytes);
    const browser = await chromium.launch({ channel: 'chrome', headless: true });
    try {
        const cdp = await browser.newBrowserCDPSession(), version = await cdp.send('Browser.getVersion');
        if (browser.version() !== '158.0.8127.89' || version.revision !== '@1de57fa19722fa6d6841d4f596c394d015580656')
            throw Error('Pinned Chrome158 baseline changed; qualify a new record explicitly');
        const page = await browser.newPage();
        await page.route('**/*', async (route) => {
            const url = new URL(route.request().url());
            if (url.origin !== 'http://localhost')
                throw Error('unexpected oracle network origin');
            if (assets[url.pathname.slice(1)])
                return route.fulfill({ contentType: 'image/webp', body: assets[url.pathname.slice(1)] });
            if (url.pathname === '/facadeFinishes.js')
                return route.fulfill({ contentType: 'application/javascript', body: module });
            if (url.pathname.startsWith('/three/')) {
                const base = fileURLToPath(three), path = resolve(base, decodeURIComponent(url.pathname.slice(7)));
                if (!path.startsWith(base.endsWith(sep) ? base : base + sep) || !path.endsWith('.js'))
                    throw Error('unexpected Three module path');
                const bytes = readFileSync(path);
                sourceHashes['three/' + url.pathname.slice(7)] = hash(bytes);
                return route.fulfill({ contentType: 'application/javascript', body: bytes });
            }
            if (url.pathname !== '/' && url.pathname !== '/favicon.ico')
                throw Error('unexpected oracle path ' + url.pathname);
            return route.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Source plaster upload correctness</title><script type="importmap">{"imports":{"three":"/three/build/three.module.js"}}</script>' });
        });
        await page.goto('http://localhost/');
        const result = await page.evaluate(async (plan) => {
            const source = await import('/facadeFinishes.js');
            source.loadFacadeFinishes();
            const end = performance.now() + 30000;
            while (!source.facadeFinishes.plaster || !source.facadeFinishes.masks) {
                if (performance.now() > end)
                    throw Error('actual atomic source finish callback never became ready');
                await new Promise(r => setTimeout(r, 10));
            }
            const map = source.facadeFinishes.plaster;
            if (!(map.image instanceof HTMLImageElement) || map.image.width !== 640 || map.image.height !== 640 || map.flipY !== true || map.premultiplyAlpha !== false || map.generateMipmaps !== true || map.colorSpace !== '' || map.wrapS !== 1000 || map.wrapT !== 1000 || map.anisotropy !== 4 || map.magFilter !== 1006 || map.minFilter !== 1008)
                throw Error('actual source plaster descriptor differs');
            const textureModule = await import('/three/src/renderers/webgpu/utils/WebGPUTextureUtils.js'), { default: Utils } = await import('/three/src/renderers/webgpu/utils/WebGPUUtils.js');
            const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' });
            if (!adapter || adapter.info.isFallbackAdapter !== false)
                throw Error('real nonfallback WebGPU adapter required');
            if (adapter.limits.maxTextureDimension2D < 640)
                throw Error('adapter cannot fit canonical plaster');
            const device = await adapter.requestDevice();
            const requiredReadback=plan.reduce((n,p)=>n+p.readback_bytes,0);
            if(device.limits.maxTextureDimension2D<640||device.limits.maxBufferSize<requiredReadback||device.limits.maxBindGroups<1||device.limits.maxBindingsPerBindGroup<3||device.limits.maxSampledTexturesPerShaderStage<1||device.limits.maxSamplersPerShaderStage<1||device.limits.maxUniformBuffersPerShaderStage<1||device.limits.maxUniformBufferBindingSize<4){device.destroy();throw Error('source mip resource capability preflight failed before allocation');}
            const samplerDescriptors = [], bufferDescriptors = [], textureDescriptors = [], copyObservations = [], uncaptured = [];
            let caughtCopy, texture, readback, utilities, binding;
            device.addEventListener('uncapturederror', e => uncaptured.push(String(e.error?.message ?? e.error)));
            const queue = new Proxy(device.queue, { get(t, k) { if (k === 'copyExternalImageToTexture')
                    return (s, d, z) => { copyObservations.push({ html_image: s.source === map.image, flip_y: s.flipY, premultiplied_alpha: d.premultipliedAlpha, color_space: d.colorSpace, mip_level: d.mipLevel, origin_z: d.origin.z, width: z.width, height: z.height }); try {
                        return t.copyExternalImageToTexture(s, d, z);
                    }
                    catch (e) {
                        caughtCopy = String(e);
                        throw e;
                    } }; const v = Reflect.get(t, k, t); return typeof v === 'function' ? v.bind(t) : v; } });
            const instrumented = new Proxy(device, { get(t, k) { if (k === 'queue')
                    return queue; if (['createSampler', 'createBuffer', 'createTexture'].includes(k))
                    return d => { const snapshot = JSON.parse(JSON.stringify(d)); (k === 'createSampler' ? samplerDescriptors : k === 'createBuffer' ? bufferDescriptors : textureDescriptors).push(snapshot); return t[k](d); }; const v = Reflect.get(t, k, t); return typeof v === 'function' ? v.bind(t) : v; } });
            const entries = new WeakMap(), backend = { device: instrumented, get: o => { if (!entries.has(o))
                    entries.set(o, {}); return entries.get(o); }, delete: o => entries.delete(o), renderer: { currentSamples: 1 } };
            backend.utils = new Utils(backend);
            utilities = new textureModule.default(backend);
            device.pushErrorScope('out-of-memory');
            device.pushErrorScope('validation');
            try {
                const format = textureModule.getFormat(map, device);
                if (format !== 'rgba8unorm')
                    throw Error('source NoColorSpace format differs: ' + format);
                // Actual source createTexture/sample-count policy, actual source sampler,
                // actual reusable upload descriptors and actual cached mip render bundles.
                utilities.createTexture(map, { width: 640, height: 640, depth: 1, levels: 10, needsMipmaps: true });
                texture = backend.get(map).texture;
                if (!texture || texture.mipLevelCount !== 10 || texture.format !== format)
                    throw Error('source texture not completely allocated');
                binding = { texture: map, textureNode: { isSampleCompare: () => false } };
                utilities.updateSampler(binding);
                const materialSampler = samplerDescriptors[0];
                if (materialSampler.addressModeU !== 'repeat' || materialSampler.addressModeV !== 'repeat' || materialSampler.magFilter !== 'linear' || materialSampler.minFilter !== 'linear' || materialSampler.mipmapFilter !== 'linear' || materialSampler.maxAnisotropy !== 4)
                    throw Error('source actual GPU sampler differs');
                utilities._copyImageToTexture(map.image, texture, backend.get(map).textureDescriptorGPU, 0, map.flipY, map.premultiplyAlpha);
                if (caughtCopy)
                    throw Error('actual source copy swallowed exception: ' + caughtCopy);
                const observed = copyObservations[0];
                if (copyObservations.length !== 1 || !observed.html_image || !observed.flip_y || observed.premultiplied_alpha || observed.color_space !== 'srgb')
                    throw Error('actual source external-copy flags differ');
                const encoder = device.createCommandEncoder({ label: 'actual source plaster mip generation and exact readback' });
                utilities.generateMipmaps(map, encoder);
                const total = plan.reduce((n, p) => n + p.readback_bytes, 0);
                readback = instrumented.createBuffer({ size: total, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ, label: 'all10 source plaster exact padded mip readbacks' });
                for (const p of plan)
                    encoder.copyTextureToBuffer({ texture, mipLevel: p.level }, { buffer: readback, offset: p.readback_offset, bytesPerRow: p.padded_row_bytes, rowsPerImage: p.height }, [p.width, p.height, 1]);
                device.queue.submit([encoder.finish()]);
                await readback.mapAsync(GPUMapMode.READ);
                const raw = new Uint8Array(readback.getMappedRange()), base64 = bytes => { let s = ''; for (let i = 0; i < bytes.length; i += 16384)
                    s += String.fromCharCode(...bytes.subarray(i, i + 16384)); return btoa(s); };
                const levels = [];
                for (const p of plan) {
                    const bytes = new Uint8Array(p.bytes);
                    for (let y = 0; y < p.height; y++)
                        bytes.set(raw.subarray(p.readback_offset + y * p.padded_row_bytes, p.readback_offset + y * p.padded_row_bytes + p.row_bytes), y * p.row_bytes);
                    levels.push(base64(bytes));
                }
                readback.unmap();
                const validation = device.popErrorScope(), oom = device.popErrorScope();
                const errors = await Promise.all([validation, oom]);
                if (errors.some(Boolean) || uncaptured.length)
                    throw Error('actual GPU validation/oom/uncaptured error: ' + JSON.stringify({ errors: errors.map(e => e?.message), uncaptured }));
                if (bufferDescriptors.reduce((n, b) => n + b.size, 0) !== total + 8 || textureDescriptors.length !== 1)
                    throw Error('source utility texture/buffer byte accounting changed');
                return { metadata: { platform: navigator.platform, user_agent: navigator.userAgent, adapter: { vendor: adapter.info.vendor, architecture: adapter.info.architecture, device: adapter.info.device, description: adapter.info.description, isFallbackAdapter: adapter.info.isFallbackAdapter }, adapter_features: [...adapter.features], limits: { maxTextureDimension2D: device.limits.maxTextureDimension2D, maxBufferSize: device.limits.maxBufferSize }, source_sampler: { wrap_s: map.wrapS, wrap_t: map.wrapT, flip_y: map.flipY, anisotropy: map.anisotropy, mag: map.magFilter, min: map.minFilter, color_space: map.colorSpace, premultiply_alpha: map.premultiplyAlpha, generate_mipmaps: map.generateMipmaps }, copy_observations: copyObservations, gpu_samplers: samplerDescriptors, gpu_textures: textureDescriptors, gpu_buffers: bufferDescriptors, atomic_finish_ready: !!source.facadeFinishes.masks, format, readback_bytes: total }, levels };
            }
            finally {
                if (readback?.mapState === 'mapped')
                    readback.unmap();
                readback?.destroy();
                if (binding)
                    utilities.destroySampler(binding);
                if (texture)
                    utilities.destroyTexture(map);
                utilities._passUtils?.flipUniformBuffer.destroy();
                utilities._passUtils?.noFlipUniformBuffer.destroy();
                device.destroy();
            }
        }, plan);
        const actual = result.levels.map((b, i) => { const bytes = Buffer.from(b, 'base64'); if (bytes.length !== plan[i].bytes)
            throw Error('source mip readback byte length differs'); return bytes; });
        const levels = plan.map((p, i) => ({ ...p, rgba_sha256: hash(actual[i]), orientation: 'Raw actual source upload/mip orientation, source flipY=true; expected CPU candidate has rows reversed independently at EACH level.', cpu_top_row_first: compareBytes(candidate.mips[i], actual[i]), cpu_expected_flip_y: compareBytes(flipRows(candidate.mips[i], p.width, p.height), actual[i]), previous_actual_gpu_rounding: i ? roundingDiagnostics(actual[i - 1], plan[i - 1].width, plan[i - 1].height, actual[i]) : null }));
        sourceHashes['three/package.json'] = hash(readFileSync(new URL('package.json', three)));
        sourceHashes['scripts/rust-reference-plaster-upload.mjs'] = hash(readFileSync(fileURLToPath(import.meta.url)));
        sourceHashes['scripts/lib/plaster-upload-reference.mjs'] = hash(readFileSync(new URL('lib/plaster-upload-reference.mjs', import.meta.url)));
        const evidence = { version, node: process.versions, source_hashes: sourceHashes, ...result.metadata, budget, candidate: { directory: resolve(candidatePath), manifest_sha256: candidate.manifest_sha256, manifest: candidate.manifest }, levels, gpu_qualified: false, qualification: 'Executed actual source facadeFinishes.ts TextureLoader callbacks (BASE_URL only substituted), actual Three187 createTexture/updateSampler/_copyImageToTexture/generateMipmaps, all10 RGBA8Unorm source mip readbacks with row padding removed. Full exact comparisons and independent previous-GPU-mip rounding diagnostics. gpu_qualified stays false for integration review; no threshold acceptance, golden rewrite, material/native readiness or performance claim.' };
        mkdirSync(out, { recursive: true });
        for (let i = 0; i < actual.length; i++)
            writeFileSync(resolve(out, 'source-' + plan[i].file), actual[i], { flag: 'wx' });
        writeFileSync(resolve(out, 'source-plaster-upload.json'), JSON.stringify(evidence, null, 2), { flag: 'wx' });
        console.log(JSON.stringify({ output: out, gpu_qualified: false, levels: levels.map(l => ({ level: l.level, sha256: l.rgba_sha256, candidate_changed: l.cpu_expected_flip_y.changed, candidate_max: l.cpu_expected_flip_y.max, exact_ties: l.previous_actual_gpu_rounding?.exact_ties, outside_nearest: l.previous_actual_gpu_rounding?.outside_exact_nearest })), budget }, null, 2));
    }
    finally {
        await browser.close();
    }
}
