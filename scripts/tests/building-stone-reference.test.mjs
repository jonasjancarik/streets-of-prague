import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as Base from 'three';
import * as GPU from 'three/webgpu';
import * as TSL from 'three/tsl';
import proj4 from 'proj4';
import { fixture, sourceBundle, instantiate, packet, plan, webpDimensions, equivalentSource, hash } from '../lib/building-stone-reference.mjs';
import { readFileSync } from 'node:fs';
const root = new URL('../../', import.meta.url);
test('actual source graph constructs without browser/GPU or fabricated atlas inputs', () => { const b = sourceBundle(root), s = instantiate(b, { ...Base, ...GPU, ShaderChunk: Base.ShaderChunk }, TSL, proj4, { now: 1234567 }); const building = s.load('src/webgpu/buildings.ts'), ports = s.load('src/webgpu/common.ts').ports; assert.equal(ports.filter(p => p.match.test('street-facade')).length, 1); assert.equal(Object.keys(building.REFERENCE).length, 7); const m = new GPU.MeshLambertNodeMaterial(); ports.find(p => p.match.test('street-facade')).port(m); assert.equal(m.colorNode, building.REFERENCE.streetWallColor); assert.equal(m.normalNode, building.REFERENCE.streetWallNormal); assert.equal(m.maskNode, building.REFERENCE.cutMask); assert.equal(m.emissiveNode, building.REFERENCE.streetGlassLight); assert.equal(b.profile.omitted_exact_source_statement, 'lampLit(node, positionWorld, true);'); assert.equal(s.load('src/facades.ts').FACADE_ATLAS.value, null);assert.equal(s.load('src/streetMaterial.ts').material.customProgramCacheKey(),'street-facade'); assert.throws(() => ports.find(p => p.match.test('street-ironwork')).port(m), /local lamp/); });
test('complete canonical corpus includes every family and all source auxiliary fields', () => {
    const f = fixture(root);
    let vertices = 0;
    const kinds = new Set;
    for (const c of f.cases)
        for (const g of c.groups) {
            if (!g)
                continue;
            vertices += g.sky.length;
            for (let i = 2; i < g.detail.length; i += 4)
                kinds.add(new DataView(Uint32Array.of(g.detail[i]).buffer).getFloat32(0, true));
            for (const n of ['boards', 'plateMounts', 'plaqueMounts', 'doorPlates', 'footShade', 'steps'])
                assert.ok(n in g);
        }
    assert.equal(vertices, 181014);
    assert.equal(kinds.size, 17);
});
test('packet parser fails closed before invalid lengths/trailing data', () => { const b = Buffer.alloc(64); b.write('SOPWALL1'); b.writeUInt32LE(1, 8); b.writeUInt32LE(12, 12); assert.equal(Object.keys(packet(b)).length, 12); assert.throws(() => packet(b.subarray(0, 63)), /header/); const trailing = Buffer.concat([b, Buffer.of(0)]); assert.throws(() => packet(trailing), /trailing/); b.writeUInt32LE(0xffffffff, 16); assert.throws(() => packet(b), /lengths/); });
test('bounded plan includes every pixel and cannot imply admission', () => { const p = plan(); assert.equal(p.gpu_qualified, false); assert.match(p.coverage_gate, /no edge exclusions/); assert.ok(p.unqualified.includes('complete wall replacement')); assert.ok(p.max_jobs <= 192);assert.equal(p.max_cpu_grade_bytes,12*1024*1024); assert.ok(p.max_saved_raw_bytes <= 64 * 1024 * 1024 && p.max_readback_bytes === 2 * p.max_saved_raw_bytes); });
test('actual Sky, source sun placement and source fog block produce one coherent frame', () => {
    const b = sourceBundle(root), s = instantiate(b, { ...Base, ...GPU, ShaderChunk: Base.ShaderChunk }, TSL, proj4, { now: 1234567 });
    const scene = new Base.Scene(), renderer = { isWebGPURenderer: true }, sky = new (s.load('src/sky.ts').Sky)(scene, renderer), w = { ...s.load('src/weather.ts').CLEAR };
    sky.street = true;
    sky.curve = true;
    sky.update(43200, w, 300, 172);
    new Function('sun', 'sky', b.sunPlacement)(sky.sun, sky);
    scene.background = new Base.Color('#2a2622');
    new Function('streetCam', 'weather', 'sky', 'eyeReach', 'scene', 'BACKDROP', b.fogBlock)(true, { now: w }, sky, 350, scene, '#2a2622');
    assert.deepEqual(sky.sun.position.toArray(), sky.offset.toArray());
    assert.ok(sky.fog.near < sky.fog.far && sky.fog.far <= 350);
    assert.ok(renderer.toneMappingExposure > 0);
    assert.deepEqual(s.load('src/shading.ts').SUN_DIR.value.toArray(), sky.offset.clone().normalize().toArray());
    assert.equal(s.load('src/grade.ts').OLD_GRADE, false);
    assert.equal(s.load('src/grade.ts').LOOK_ON, true);
});
test('canonical WebP preflight rejects dimension/header changes before decode', () => {
    const b = readFileSync(new URL('public/street-plaster.webp', root));
    assert.deepEqual(webpDimensions(b), { width: 640, height: 640, rgba_bytes: 1638400 });
    assert.throws(() => webpDimensions(b.subarray(0, b.length - 1)), /header/);
    const large = Buffer.alloc(30);
    large.write('RIFF');
    large.writeUInt32LE(22, 4);
    large.write('WEBPVP8X', 8);
    large.writeUIntLE(16383, 24, 3);
    large.writeUIntLE(16383, 27, 3);
    assert.throws(() => webpDimensions(large), /dimensions/);
});
test('pinned geometry provenance permits only raw or LF/CRLF equivalence', () => {
    const b = Buffer.from('source\r\nbody\r\n'), p = hash(b);
    assert.ok(equivalentSource(b, p));
    assert.ok(equivalentSource(Buffer.from('source\nbody\n'), p));
    assert.ok(!equivalentSource(Buffer.from('source\nchanged\n'), p));
});
