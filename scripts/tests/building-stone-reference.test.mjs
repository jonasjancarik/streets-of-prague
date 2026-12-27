import { test } from 'node:test';
import assert from 'node:assert/strict';
import { gunzipSync } from 'node:zlib';
import { FIXTURE_SHA, packet, plan, webpDimensions, equivalentSource, hash } from '../lib/building-stone-reference.mjs';
import { readFileSync } from 'node:fs';
const root = new URL('../../', import.meta.url);
test('complete canonical corpus includes every family and all source auxiliary fields', () => {
    const bytes = readFileSync(new URL('rust/tests/fixtures/building-stone.json.gz', root));
    assert.equal(hash(bytes), FIXTURE_SHA);
    const f = JSON.parse(gunzipSync(bytes, { maxOutputLength: 64 * 1024 * 1024 }));
    assert.equal(f.cases.length, 20);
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
