import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { gradeReference, SourceDeadline, boundedSourceSession, gradeSourceHdr, decodeHalf, finalizeReferenceReport } from '../lib/source-reference-session.mjs';
import { wrapOwnMethods, requireWebGpuBackend, requireWgslCapture } from '../lib/source-reference-device.mjs';
const legacy = existsSync(new URL('../../src/grade.ts', import.meta.url));
const compare = legacy ? test : test.skip;
const { sourceOutput, prepareSourceOutput } = legacy ? await gradeReference() : {};
const old = JSON.parse(gunzipSync(readFileSync(new URL('../../rust/tests/fixtures/grade.json.gz', import.meta.url)), { maxOutputLength: 32 * 1024 * 1024 }));
const words = [0, 0x8000, 1, 0x03ff, 0x0400, 0x31c3, 0x3800, 0x3c00, 0x4200, 0x7bff];
const colors = words.map((x, i) => [decodeHalf(x), decodeHalf(words[(i + 3) % words.length]), decodeHalf(words[(i + 5) % words.length]), [0, .5, 1, -.1, 1.2][i % 5]]);
const states = Array.from({ length: 12 }, (_, i) => structuredClone(old.cases[Math.floor(i * (old.cases.length - 1) / 11)].input));
compare('prepared actual source callback is bit-exact to unchanged legacy API on source states and half HDR/alpha', () => {
    for (const input of states) {
        const prepared = prepareSourceOutput(input);
        for (const c of colors)
            assert.deepStrictEqual(prepared(c), sourceOutput(input, c));
    }
});
compare('prepared snapshots stay immutable and independent under reordered/interleaved calls', () => {
    const a = structuredClone(states[1]), saved = structuredClone(a), b = structuredClone(states[9]), pa = prepareSourceOutput(a), pb = prepareSourceOutput(b);
    a.exposure = 900;
    a.look_enabled = !a.look_enabled;
    a.look.shadow[0] = 900;
    a.look.light[1] = 900;
    a.look.sat = 900;
    for (const c of colors.toReversed()) {
        assert.deepStrictEqual(pb(c), sourceOutput(b, c));
        assert.deepStrictEqual(pa(c), sourceOutput(saved, c));
        assert.deepStrictEqual(pb(c), sourceOutput(b, c));
    }
});
compare('bounded HDR grading uses the same source arithmetic and alpha encoding', async () => {
    const bytes = Buffer.alloc(words.length * 8);
    for (let i = 0; i < words.length; i++)
        for (let k = 0; k < 4; k++)
            bytes.writeUInt16LE(k === 3 ? [0, 0x3800, 0x3c00][i % 3] : words[(i + k) % words.length], i * 8 + k * 2);
    let checkpoints = 0;
    const input = states[6], rgba = await gradeSourceHdr(bytes, input, { width: words.length, height: 1, checkpoint: async () => { checkpoints++; } });
    for (let i = 0; i < words.length; i++) {
        const c = Array.from({ length: 4 }, (_, k) => decodeHalf(bytes.readUInt16LE(i * 8 + k * 2))), expected = sourceOutput(input, c).map(x => Math.round(Math.max(0, Math.min(1, x)) * 255));
        assert.deepStrictEqual([...rgba.subarray(i * 4, i * 4 + 4)], expected);
    }
    assert.equal(checkpoints, 3);
    await assert.rejects(gradeSourceHdr(Buffer.alloc(1), input), /dimensions/);
    const nan = Buffer.alloc(8);
    nan.writeUInt16LE(0x7e00);
    await assert.rejects(gradeSourceHdr(nan, input, { width: 1, height: 1 }), /nonfinite/);
});
compare('elapsed CPU deadline is checked on awaited batch turns, without browser callbacks', async () => {
    let now = 0;
    const deadline = new SourceDeadline(4, { now: () => now, yieldTurn: async () => { now += 1; } }), bytes = Buffer.alloc(128 * 128 * 8);
    await assert.rejects(gradeSourceHdr(bytes, states[0], { checkpoint: s => deadline.checkpoint(s) }), /deadline exceeded/);
    assert.equal(deadline.expired, true);
    assert.equal(deadline.stage, 'host grade pixel 256');
});
test('whole session timeout retires work, releases lease and records partial failure', async () => {
    const calls = [], failure = [];
    await assert.rejects(boundedSourceSession({ milliseconds: 5, work: async () => new Promise(() => { }), cleanup: async () => calls.push('close'), release: () => calls.push('release'), onFailure: (e, d) => failure.push(d) }), /deadline exceeded/);
    assert.deepEqual(calls, ['close', 'release']);
    assert.equal(failure[0].session_complete, false);
    assert.equal(failure[0].gpu_qualified, false);
    assert.equal(failure[0].preserved_partial_artifacts, true);
    assert.equal(failure[0].deadline_expired, true);
});
test('launch rejection and close rejection both release lease and cannot complete', async () => {
    for (const launch of [true, false]) {
        const calls = [], failure = [];
        await assert.rejects(boundedSourceSession({ milliseconds: 1000, work: async () => {
                if (launch)
                    throw Error('launch rejected');
                return 1;
            }, cleanup: async () => {
                calls.push('close');
                if (!launch)
                    throw Error('close rejected');
            }, release: () => calls.push('release'), onFailure: (e, d) => failure.push(d) }), launch ? /launch rejected/ : /close rejected/);
        assert.deepEqual(calls, ['close', 'release']);
        assert.equal(failure[0].session_complete, false);
    }
});
test('unresolved close is bounded, explicit and still releases lease', async () => {
    let released = false, details;
    await assert.rejects(boundedSourceSession({ milliseconds: 1000, cleanupMilliseconds: 5, work: async () => 1, cleanup: () => new Promise(() => { }), release: () => { released = true; }, onFailure: (e, d) => { details = d; } }), /cleanup deadline/);
    assert.ok(released);
    assert.equal(details.cleanup_observed, false);
    assert.match(details.cleanup_error, /cleanup deadline/);
});
test('own-method instrumentation preserves the original branded receiver and identity', () => {
    const branded = new WeakSet;
    class NativeDevice {
        createBuffer(x) { assert.ok(branded.has(this)); return x + 1; }
    }
    const device = new NativeDevice;
    branded.add(device);
    const observed = [];
    const restore = wrapOwnMethods(device, { createBuffer: (native, x) => { observed.push(x); return native(x); } });
    assert.equal(device.createBuffer(3), 4);
    assert.deepEqual(observed, [3]);
    assert.ok(Object.hasOwn(device, 'createBuffer'));
    restore();
    assert.ok(!Object.hasOwn(device, 'createBuffer'));
    assert.equal(device.createBuffer(1), 2);
    const required = ['core-features-and-limits'];
    device.features = new Set(required);
    requireWebGpuBackend({ backend: { isWebGPUBackend: true, device } }, device, required);
    assert.throws(() => requireWebGpuBackend({ backend: { isWebGLBackend: true } }, device, required), /fallback/);
    assert.throws(() => requireWebGpuBackend({ backend: { isWebGPUBackend: true, device: new Proxy(device, {}) } }, device, required), /fallback/);
});
test('GLSL/fallback and missing uploads fail the capture contract', () => {
    const writes = new Map([[1, { bytes: [0, 1, 2, 3], write_count: 1 }]]), resources = [{ kind: 'texture' }, { kind: 'buffer', descriptor: { usage: 64 } }], wgsl = { vertexShader: '@vertex fn main(){}', fragmentShader: '@fragment fn main(){}' };
    requireWgslCapture(wgsl, writes, resources);
    assert.throws(() => requireWgslCapture({ vertexShader: '#version 300 es', fragmentShader: '#version 300 es' }, writes, resources), /not real WGSL/);
    assert.throws(() => requireWgslCapture(wgsl, new Map, resources), /missing actual/);
    assert.throws(() => requireWgslCapture(wgsl, writes, []), /missing actual/);
});
test('one unchanged metadata cap includes saved records and the exact final pretty report', () => {
    const saved = 123, complete = finalizeReferenceReport({ session_complete: true, reference_helper_hashes: { runner: 'abcd' } }, saved, 1024);
    assert.equal(complete.record.metadata_bytes, saved + Buffer.byteLength(complete.text));
    assert.deepEqual(JSON.parse(complete.text), complete.record);
    assert.throws(() => finalizeReferenceReport({ large: 'x'.repeat(1000) }, saved, 1024), /metadata cap/);
});
