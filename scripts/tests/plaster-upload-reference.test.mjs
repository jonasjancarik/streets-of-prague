// node --test scripts/tests/plaster-upload-reference.test.mjs : no browser/GPU.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { mipPlan, flipRows, compareBytes, mipIdeals, halfUpMip, roundEven, roundingDiagnostics, validateManifest, readBounded, hash, VERSION, ORIGINAL_SHA256, CPU_BASE_SHA256, ENCODED_BYTES, CHAIN_BYTES } from '../lib/plaster-upload-reference.mjs';
const script = fileURLToPath(new URL('../rust-reference-plaster-upload.mjs', import.meta.url));
test('artifact reads allocate only their explicit cap and reject wrong lengths', () => {
    const asset = new URL('../../public/street-plaster.webp', import.meta.url);
    assert.equal(hash(readBounded(asset, ENCODED_BYTES, ENCODED_BYTES)), ORIGINAL_SHA256);
    assert.throws(() => readBounded(asset, ENCODED_BYTES - 1));
    assert.throws(() => readBounded(asset, ENCODED_BYTES, ENCODED_BYTES - 1));
    assert.throws(() => readBounded(asset, CHAIN_BYTES + 1));
});
function manifest() { return { version: VERSION, gpu_qualified: false, format: 'rgba8unorm', orientation: 'top-row-first-original-decode', encoded_bytes: ENCODED_BYTES, encoded_sha256: ORIGINAL_SHA256, base_sha256: CPU_BASE_SHA256, pixel_bytes: CHAIN_BYTES, planned_gpu_material_bytes: 2250088, implementation_sha256: '0'.repeat(64), sampler: { repeat_s: true, repeat_t: true, flip_y: true, anisotropy: 4, linear_mag: true, linear_mip_min: true, no_color_space: true, premultiply_alpha: false, generate_mipmaps: true }, mips: mipPlan().map(m => ({ ...m, sha256: '0'.repeat(64) })) }; }
test('ten canonical mip dimensions and padded offsets are bounded/aligned', () => { const p = mipPlan(); assert.deepEqual(p.map(p => p.width), [640, 320, 160, 80, 40, 20, 10, 5, 2, 1]); assert.equal(p.reduce((n, p) => n + p.bytes, 0), CHAIN_BYTES); assert.equal(p.reduce((n, p) => n + p.readback_bytes, 0), 2231808); for (let i = 0; i < p.length; i++) {
    assert.equal(p[i].padded_row_bytes % 256, 0);
    assert.equal(p[i].readback_offset % 256, 0);
    if (i)
        assert.equal(p[i].readback_offset, p[i - 1].readback_offset + p[i - 1].readback_bytes);
} });
test('orientation compares raw rows without silently accepting a flipped golden', () => { const b = Buffer.from([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]), flipped = flipRows(b, 2, 2); assert.deepEqual([...flipped], [9, 10, 11, 12, 13, 14, 15, 16, 1, 2, 3, 4, 5, 6, 7, 8]); assert.deepEqual(flipRows(flipped, 2, 2), b); assert.equal(compareBytes(b, flipped).changed_bytes, 16); assert.equal(compareBytes(flipped, flipped).changed_bytes, 0); assert.throws(() => flipRows(b, 3, 2)); assert.throws(() => compareBytes(b, b.subarray(1))); });
test('raw linear centers distinguish sRGB and odd-size area averaging', () => { const b = Buffer.from([0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255, 255]); assert.deepEqual([...halfUpMip(b, 2, 2)], [128, 128, 128, 255]); const odd = Buffer.alloc(5 * 4); for (let i = 0; i < 5; i++)
    odd[i * 4] = i * 40; const m = mipIdeals(odd, 5, 1); assert.equal(m.width, 2); assert.equal(m.height, 1); assert.deepEqual([m.values[0], m.values[4]], [30, 130]); assert.throws(() => mipIdeals(odd.subarray(1), 5, 1)); assert.throws(() => mipIdeals(odd, 0, 1)); });
test('exact ties are diagnostics, never epsilon/tolerance acceptance', () => { assert.deepEqual([0.5, 1.5, 2.5, 3.5].map(roundEven), [0, 2, 2, 4]); const b = Buffer.from([0, 0, 0, 255, 1, 1, 1, 255, 0, 0, 0, 255, 1, 1, 1, 255]), actual = Buffer.from([0, 0, 0, 255]), d = roundingDiagnostics(b, 2, 2, actual); assert.deepEqual(d.exact_ties, [1, 1, 1, 0]); assert.deepEqual(d.half_up_matches, [0, 0, 0, 1]); assert.deepEqual(d.ties_to_even_matches, [1, 1, 1, 1]); assert.deepEqual(d.outside_exact_nearest, [0, 0, 0, 0]); assert.equal(compareBytes(halfUpMip(b, 2, 2), actual).changed_bytes, 3); const wrong = Buffer.from([2, 2, 2, 255]); assert.deepEqual(roundingDiagnostics(b, 2, 2, wrong).outside_exact_nearest, [1, 1, 1, 0]); });
test('candidate metadata cannot silently repin source/format/rows/readiness', () => { assert.equal(validateManifest(manifest()).length, 10); const mutations = [m => m.version += 'x', m => m.gpu_qualified = true, m => m.format = 'rgba8unorm-srgb', m => m.orientation = 'flipped', m => m.encoded_bytes--, m => m.encoded_sha256 = '0'.repeat(64), m => m.base_sha256 = '0'.repeat(64), m => m.pixel_bytes++, m => m.planned_gpu_material_bytes++, m => m.implementation_sha256 = 'not-a-hash', m => m.sampler.flip_y = false, m => m.sampler.anisotropy = 2, m => m.sampler.no_color_space = false, m => m.mips.pop(), m => m.mips[2].width++, m => m.mips[0].file = '../golden.rgba', m => m.mips[1].sha256 = 'z'.repeat(64)]; for (const mutate of mutations) {
    const m = manifest();
    mutate(m);
    assert.throws(() => validateManifest(m));
} });
test('unguarded command fails before Chrome; offline inspection requires explicit artifact', () => { const noLease = spawnSync(process.execPath, [script], { encoding: 'utf8' }); assert.notEqual(noLease.status, 0); assert.match(noLease.stderr, /root serialized device lease/); const inspect = spawnSync(process.execPath, [script, '--inspect-only'], { encoding: 'utf8' }); assert.notEqual(inspect.status, 0); assert.match(inspect.stderr, /--candidate/); });
