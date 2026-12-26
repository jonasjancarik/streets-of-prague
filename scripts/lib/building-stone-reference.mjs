// Offline source/artifact preparation only. Importing never launches a browser.
import { readFileSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { gunzipSync } from 'node:zlib';
import { createRequire } from 'node:module';
export const hash = b => createHash('sha256').update(b).digest('hex');
export const FIXTURE_SHA = '4006bb98fb6470816286d08a4d0ee0822c45921aa3e2eef90357229b6fe09f29';
export const FIELD_NAMES = ['position', 'normal', 'color', 'facade', 'sky', 'detail', 'footShade', 'steps', 'plateMounts', 'plaqueMounts', 'doorPlates', 'boards'];
export function equivalentSource(bytes, pinned) {
    const lf = bytes.toString().replaceAll('\r\n', '\n');
    return [bytes, Buffer.from(lf), Buffer.from(lf.replaceAll('\n', '\r\n'))].some(b => hash(b) === pinned);
}
export function bounded(path, cap) {
    if (statSync(path).size > cap)
        throw Error('pre-read byte cap');
    const b = readFileSync(path);
    if (b.length > cap)
        throw Error('read grew past cap');
    return b;
}
export function fixture(root) {
    const b = bounded(new URL('rust/tests/fixtures/building-stone.json.gz', root), 1492257);
    if (b.length !== 1492257 || hash(b) !== FIXTURE_SHA)
        throw Error('canonical facade corpus changed');
    const j = JSON.parse(gunzipSync(b, { maxOutputLength: 64 * 1024 * 1024 }));
    if (j.cases.length !== 20)
        throw Error('case count');
    for (const [path, pinned] of Object.entries(j.hashes)) {
        if (!equivalentSource(bounded(new URL(path, root), 512 * 1024), pinned))
            throw Error('original geometry source changed: ' + path);
    }
    return j;
}
export function packet(bytes) {
    if (bytes.length < 64 || bytes.subarray(0, 8).toString() !== 'SOPWALL1' || bytes.readUInt32LE(8) !== 1 || bytes.readUInt32LE(12) !== 12)
        throw Error('packet header');
    let at = 64;
    const fields = {};
    for (let i = 0; i < 12; i++) {
        const len = bytes.readUInt32LE(16 + i * 4), end = at + len * 4;
        if (end > bytes.length)
            throw Error('packet lengths');
        fields[FIELD_NAMES[i]] = bytes.subarray(at, end);
        at = end;
    }
    if (at !== bytes.length)
        throw Error('packet trailing bytes');
    return fields;
}
export function readGeometry(directory, source) {
    const manifest = JSON.parse(bounded(resolve(directory, 'manifest.json'), 128 * 1024));
    if (manifest.version !== 1 || manifest.endian !== 'little' || manifest.vertex_stride !== 44 || manifest.attribute_stride !== 36 || manifest.complete_vertices !== 181014 || manifest.walls.length > 60)
        throw Error('geometry manifest contract');
    const expected = source.cases.flatMap((c, i) => c.groups.flatMap((g, j) => g ? ['wall-' + String(i).padStart(2, '0') + '-' + j] : []));
    if (manifest.walls.length !== expected.length)
        throw Error('complete wall count');
    let total = 0, indices = 0;
    const walls = [], seen = new Set;
    for (const w of manifest.walls) {
        if (seen.has(w.stem) || !expected.includes(w.stem))
            throw Error('wall identity');
        seen.add(w.stem);
        if (!/^wall-\d\d-[0-2]$/.test(w.stem))
            throw Error('unsafe wall name');
        const raw = bounded(resolve(directory, w.stem + '.packet'), 16 * 1024 * 1024), p = packet(raw), g = source.cases[w.case]?.groups[w.group];
        if (!g || w.stem !== 'wall-' + String(w.case).padStart(2, '0') + '-' + w.group || w.vertices !== g.sky.length || !Number.isInteger(w.stone_vertices) || w.stone_vertices < 0 || w.stone_vertices > 131070)
            throw Error('missing original wall or invalid counts');
        for (const n of FIELD_NAMES) {
            if (p[n].length !== g[n].length * 4)
                throw Error('source field length');
            for (let i = 0; i < g[n].length; i++)
                if (p[n].readUInt32LE(i * 4) !== g[n][i])
                    throw Error('complete source bit identity');
        }
        const v = bounded(resolve(directory, w.stem + '.v44'), 16 * 1024 * 1024), a = bounded(resolve(directory, w.stem + '.a36'), 16 * 1024 * 1024), ix = bounded(resolve(directory, w.stem + '.indices'), 4 * 1024 * 1024);
        if (v.length !== w.stone_vertices * 44 || a.length !== w.stone_vertices * 36 || ix.length !== w.stone_indices * 4)
            throw Error('indexed stream length');
        let at = 0;
        for (let i = 0; i < g.sky.length; i++) {
            const k = g.detail[i * 4 + 2], kind = new DataView(Uint32Array.of(k).buffer).getFloat32(0, true);
            if (kind < 2 || kind > 4)
                continue;
            const index = ix.readUInt32LE(at++ * 4);
            if (index >= w.stone_vertices)
                throw Error('index range');
            for (const [n, count, off, stride, stream] of [['position', 3, 0, 44, v], ['normal', 3, 12, 44, v], ['color', 3, 24, 44, v], ['facade', 4, 0, 36, a], ['detail', 4, 16, 36, a], ['sky', 1, 32, 36, a]])
                for (let j = 0; j < count; j++)
                    if (stream.readUInt32LE(index * stride + off + j * 4) !== g[n][i * count + j])
                        throw Error('44+36 indexed source identity');
            if (v.readUInt32LE(index * 44 + 36) || v.readUInt32LE(index * 44 + 40))
                throw Error('unused legacy UV padding changed');
        }
        if (at !== w.stone_indices)
            throw Error('stone index count');
        total += w.vertices;
        indices += at;
        walls.push({ ...w, files: { packet: { bytes: raw.length, sha256: hash(raw) }, v44: { bytes: v.length, sha256: hash(v) }, a36: { bytes: a.length, sha256: hash(a) }, indices: { bytes: ix.length, sha256: hash(ix) } } });
    }
    if (total !== 181014 || indices !== 41460)
        throw Error('complete corpus totals');
    return { ...manifest, walls, total_stone_indices: indices };
}
export function sourceBundle(root) {
    // Only the historical source checkout needs a compiler.
    const ts = createRequire(new URL('package.json', root))('typescript');
    function selected(file, names) {
        const found = new Map;
        for (const s of file.statements) {
            if (ts.isFunctionDeclaration(s) && names.includes(s.name?.text))
                found.set(s.name.text, 'export ' + s.getText(file).replace(/^export\s+/, ''));
            if (ts.isVariableStatement(s))
                for (const d of s.declarationList.declarations)
                    if (names.includes(d.name.getText(file)))
                        found.set(d.name.getText(file), 'export const ' + d.getText(file) + ';');
        }
        for (const n of names)
            if (!found.has(n))
                throw Error('source declaration moved ' + n);
        return names.map(n => found.get(n)).join('\n');
    }
    const hashes = {}, texts = {}, modules = {};
    const read = p => { const b = bounded(new URL(p, root), 512 * 1024); hashes[p] = hash(b); return texts[p] = b.toString(); };
    const ast = p => ts.createSourceFile(p, read(p), ts.ScriptTarget.Latest, true);
    const compile = s => {
        const r = ts.transpileModule(s.replaceAll('import.meta.env.BASE_URL', "'/'"), { compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS, esModuleInterop: true }, reportDiagnostics: true });
        if (r.diagnostics?.length)
            throw Error('source transpilation diagnostic');
        return r.outputText;
    };
    for (const p of ['src/facades.ts', 'src/facadeFinishes.ts', 'src/passageMaterial.ts', 'src/reflections.ts', 'src/clouds.ts', 'src/grade.ts', 'src/sky.ts', 'src/webgpu/common.ts', 'src/webgpu/clouds.ts', 'src/webgpu/grade.ts'])
        modules[p] = compile(read(p));
    modules['src/shading.ts'] = compile("import * as THREE from 'three'; import {ROOF_TILES} from './map/roofPalette.ts';\n" + selected(ast('src/shading.ts'), ['NOISE_SIZE', 'LATTICE', 'NOISE', 'DIRT', 'WET', 'SNOW', 'STREET_SNOW', 'RAIN', 'CUTAWAY', 'DIG', 'SKY_LEAST', 'WINDOWS', 'ROOF_DETAIL', 'ROOF_CLUTTER', 'LANDMARK_ROOF', 'SUN_DIR', 'SUN_LIGHT', 'BARE', 'SKY_REF', 'STREET_REF']));
    modules['src/map/roofPalette.ts'] = compile(selected(ast('src/map/roofPalette.ts'), ['ROOF_TILES']));
    modules['src/map/roofEdges.ts'] = compile(selected(ast('src/map/roofEdges.ts'), ['EDGE', 'EDGE_STEP']));
    modules['src/streetSurface.ts'] = compile(selected(ast('src/streetSurface.ts'), ['CLOSE_RELIEF']));
    modules['src/weather.ts'] = compile(selected(ast('src/weather.ts'), ['CLEAR', 'MIST']));
    const b = ast('src/webgpu/buildings.ts');
    let calls = [];
    function visit(n) {
        if (ts.isCallExpression(n) && n.expression.getText(b) === 'addPort' && n.arguments[0]?.getText(b) === '/^street-facade$/')
            calls.push(n);
        n.forEachChild(visit);
    }
    visit(b);
    if (calls.length !== 1)
        throw Error('street source port moved');
    const call = calls[0], body = call.arguments[1].body;
    if (!ts.isBlock(body))
        throw Error('street source port body');
    const omitted = body.statements.filter(s => ts.isExpressionStatement(s) && ts.isCallExpression(s.expression) && s.expression.expression.getText(b) === 'lampLit');
    if (omitted.length !== 1 || omitted[0].getText(b) !== 'lampLit(node, positionWorld, true);')
        throw Error('local lamp profile specialization moved');
    const lamp = omitted[0];
    const code = b.text.slice(0, lamp.getStart(b)) + b.text.slice(lamp.end);
    modules['src/webgpu/buildings.ts'] = compile(code + '\nexport const REFERENCE = {streetWallColor, streetWallNormal, streetGlassLight, cutMask, facadeAttr, plasterScan, buildingGraph};\n');
    const street = ast('src/streetFacades.ts');
    const cacheKeys = street.statements.filter(s => ts.isExpressionStatement(s) && ts.isBinaryExpression(s.expression) && s.expression.left.getText(street) === 'material.customProgramCacheKey');
    if (cacheKeys.length !== 1)
        throw Error('source street material cache key moved');
    modules['src/streetMaterial.ts'] = compile("import * as THREE from 'three';\n" + selected(street, ['material']) + '\n' + cacheKeys[0].getText(street));
    const main = ast('src/main.ts');
    let fog, sun;
    function f(n) {
        if (ts.isExpressionStatement(n) && n.getText(main) === 'sun.position.copy(sun.target.position).add(sky.offset);')
            sun = n;
        if (ts.isIfStatement(n) && n.expression.getText(main) === 'streetCam' && n.thenStatement.getText(main).includes('sky.fog.near = Math.min')) {
            if (fog)
                throw Error('ambiguous source fog block');
            fog = n;
        }
        n.forEachChild(f);
    }
    f(main);
    if (!fog || !sun)
        throw Error('source fog/sun placement moved');
    return { modules, hashes, fogBlock: compile(fog.getText(main)), sunPlacement: compile(sun.getText(main)), profile: { name: 'BaseLightingAtmosphereNoPost/stone-reference', omitted_exact_source_statement: lamp.getText(b), omission: 'Local lamps unsupported by current base profile; callbacks for all material/normal/mask/AO/emissive logic remain actual source. No local-light/shadow/full-wall qualification.' } };
}
// Serialized into a blank reference page, also CPU-executed by offline tests.
export function instantiate(bundle, THREE, TSL, proj4, clock) {
    const cache = {};
    function load(path) {
        if (cache[path])
            return cache[path];
        if (!bundle.modules[path])
            throw Error('unapproved source module ' + path);
        const exports = {};
        cache[path] = exports;
        const require = name => {
            if (name === 'three' || name === 'three/webgpu')
                return THREE;
            if (name === 'three/tsl')
                return TSL;
            if (name === 'proj4')
                return proj4;
            const parts = path.split('/');
            parts.pop();
            for (const p of name.split('/'))
                if (p === '..')
                    parts.pop();
                else if (p !== '.')
                    parts.push(p);
            const next = parts.join('/');
            if (next === 'src/webgpu/lamps.ts')
                return { lampLit() { throw Error('local lamp called outside approved base profile'); } };
            return load(next);
        };
        new Function('exports', 'require', 'performance', 'globalThis', bundle.modules[path])(exports, require, { now: () => clock.now }, { location: { search: '' } });
        return exports;
    }
    return { load };
}
export function webpDimensions(b) {
    if (b.length < 30 || b.toString('ascii', 0, 4) !== 'RIFF' || b.readUInt32LE(4) + 8 !== b.length || b.toString('ascii', 8, 12) !== 'WEBP')
        throw Error('canonical WebP header');
    const kind = b.toString('ascii', 12, 16);
    let width, height;
    if (kind === 'VP8X') {
        width = 1 + b.readUIntLE(24, 3);
        height = 1 + b.readUIntLE(27, 3);
    }
    else if (kind === 'VP8 ' && b[23] === 0x9d && b[24] === 1 && b[25] === 0x2a) {
        width = b.readUInt16LE(26) & 16383;
        height = b.readUInt16LE(28) & 16383;
    }
    else if (kind === 'VP8L' && b[20] === 0x2f) {
        const v = b.readUInt32LE(21);
        width = (v & 16383) + 1;
        height = (v >>> 14 & 16383) + 1;
    }
    else
        throw Error('unqualified canonical WebP header');
    if (!width || !height || width > 12288 || height > 12288 || width * height * 4 > 80 * 1024 * 1024)
        throw Error('canonical image dimensions before browser decode');
    return { width, height, rgba_bytes: width * height * 4 };
}
export function plan() { return { gpu_qualified: false, physical_extent: [128, 128], max_jobs: 192, max_saved_raw_bytes: 128 * 128 * 16 * 192, max_readback_bytes: 2 * 128 * 128 * 16 * 192, max_metadata_bytes: 32 * 1024 * 1024, max_cpu_grade_bytes:192*128*128*4, source_atlas_peak_typed_array_bytes: 226492416, source_atlas_canvas_nominal_rgba_bytes: 75497472, per_job_rgba32_bytes: 128 * 128 * 16, geometry_complete_vertices: 181014, stone_indices: 41460, texture_gate: 'canonical plaster all10 exact native mip proof; source reference loads genuine complete atlas/finishes/strips/passage resources before material construction', coverage_gate: 'all pixels included, exact raw coverage/mask; no edge exclusions', arithmetic_gate: 'capture full float32 diagnostic/HDR outputs and exact repeat stability BEFORE freezing native comparison thresholds; no native comparison in this checkpoint', reference_only_limits: 'canonical assets <=32 MiB encoded each / 64 MiB aggregate, 144 array layers, maximum 12288 image dimension, <=256 MiB logical texture creation. These are input/output/descriptor bounds, not a browser decoder/driver heap ceiling.', unqualified: ['native stone kit', 'normal packet ABI until actual generated WGSL/uniform capture', '14 other surface kinds and auxiliary drawables', 'complete wall replacement', 'local lamps/shadows', 'arbitrary decoder scratch', 'full High/Ultra postFX', 'performance'] }; }
