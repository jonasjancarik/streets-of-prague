// CPU-only bounded artifact/byte diagnostics. Importing this module never starts a browser.
import { openSync, closeSync, fstatSync, readSync } from 'node:fs';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';
export const VERSION = 'sop-stone-plaster-cpu-candidate-v1', ENCODED_BYTES = 120538, CHAIN_BYTES = 2184520;
export const ORIGINAL_SHA256 = 'ac9af9b27af08c251e93ccf90122a7e3cb8465b2cd8b968a593f5eb536491138';
export const CPU_BASE_SHA256 = 'dbc6cfd15362dbbda2857b229a8f6ecbdd75edd25b997cb19be86de9a5e9526c';
export const hash = b => createHash('sha256').update(b).digest('hex');
function check(ok, message) { if (!ok)
    throw Error(message); }
export function readBounded(path, cap, exact) {
    check(Number.isInteger(cap) && cap > 0 && cap <= CHAIN_BYTES, 'artifact read cap');
    const fd = openSync(path, 'r');
    try {
        const size = fstatSync(fd).size;
        check(size <= cap && (exact === undefined || size === exact), 'artifact byte count before read');
        const bytes = Buffer.alloc(size);
        let at = 0;
        while (at < size) { const n = readSync(fd, bytes, at, size - at, at); check(n > 0, 'artifact shortened during read'); at += n; }
        check(readSync(fd, Buffer.alloc(1), 0, 1, size) === 0 && fstatSync(fd).size === size, 'artifact grew during read');
        return bytes;
    } finally { closeSync(fd); }
}
function dimensions(w, h) { check(Number.isInteger(w) && Number.isInteger(h) && w > 0 && h > 0 && w <= 640 && h <= 640, 'unsupported diagnostic dimensions'); }
export function mipPlan() { let width = 640, height = 640, offset = 0; const plan = []; for (let level = 0;; level++) {
    const row = width * 4, padded = Math.ceil(row / 256) * 256, bytes = row * height, readback_bytes = padded * height;
    plan.push({ level, width, height, bytes, row_bytes: row, padded_row_bytes: padded, readback_offset: offset, readback_bytes, file: `mip-${String(level).padStart(2, '0')}-${width}x${height}.rgba` });
    offset += readback_bytes;
    if (width === 1 && height === 1)
        break;
    width = Math.max(1, width >> 1);
    height = Math.max(1, height >> 1);
} return plan; }
export function flipRows(bytes, w, h) { dimensions(w, h); check(bytes.length === w * h * 4, 'row flip byte length'); const out = Buffer.alloc(bytes.length), row = w * 4; for (let y = 0; y < h; y++)
    out.set(bytes.subarray(y * row, (y + 1) * row), (h - y - 1) * row); return out; }
export function compareBytes(expected, actual) { check(expected.length === actual.length && actual.length <= CHAIN_BYTES, 'comparison length outside bound'); const changed = [0, 0, 0, 0], max = [0, 0, 0, 0], signed = [{}, {}, {}, {}]; let changed_bytes = 0; for (let i = 0; i < actual.length; i++) {
    const d = actual[i] - expected[i], c = i % 4;
    if (d) {
        changed[c]++;
        changed_bytes++;
        signed[c][d] = (signed[c][d] ?? 0) + 1;
    }
    max[c] = Math.max(max[c], Math.abs(d));
} return { expected_sha256: hash(expected), actual_sha256: hash(actual), changed_bytes, changed, max, signed_histograms: signed }; }
export function mipIdeals(source, sw, sh) {
    dimensions(sw, sh);
    check(source.length === sw * sh * 4, 'mip source length');
    const width = Math.max(1, sw >> 1), height = Math.max(1, sh >> 1), values = new Float64Array(width * height * 4);
    for (let y = 0; y < height; y++)
        for (let x = 0; x < width; x++) {
            const sx = (x + .5) * sw / width - .5, sy = (y + .5) * sh / height - .5, x0 = Math.floor(sx), y0 = Math.floor(sy), x1 = Math.min(x0 + 1, sw - 1), y1 = Math.min(y0 + 1, sh - 1), fx = sx - x0, fy = sy - y0;
            for (let c = 0; c < 4; c++) {
                const at = (xx, yy) => source[(yy * sw + xx) * 4 + c], top = at(x0, y0) * (1 - fx) + at(x1, y0) * fx, bottom = at(x0, y1) * (1 - fx) + at(x1, y1) * fx;
                values[(y * width + x) * 4 + c] = top * (1 - fy) + bottom * fy;
            }
        }
    return { width, height, values };
}
export function roundEven(v) { const lo = Math.floor(v), f = v - lo; return f < .5 ? lo : f > .5 ? lo + 1 : lo % 2 === 0 ? lo : lo + 1; }
export function halfUpMip(source, sw, sh) { const m = mipIdeals(source, sw, sh), out = Buffer.alloc(m.values.length); for (let i = 0; i < out.length; i++)
    out[i] = Math.round(m.values[i]); return out; }
export function roundingDiagnostics(previous, pw, ph, actual) {
    const { width, values } = mipIdeals(previous, pw, ph);
    check(actual.length === values.length, 'rounding diagnostic size');
    const exact_ties = [0, 0, 0, 0], half_up_matches = [0, 0, 0, 0], ties_to_even_matches = [0, 0, 0, 0], outside_exact_nearest = [0, 0, 0, 0], max_distance_to_ideal = [0, 0, 0, 0], examples = [];
    for (let i = 0; i < values.length; i++) {
        const ideal = values[i], c = i % 4, half_up = Math.round(ideal), even = roundEven(ideal), tie = ideal - Math.floor(ideal) === .5;
        if (tie)
            exact_ties[c]++;
        if (actual[i] === half_up)
            half_up_matches[c]++;
        if (actual[i] === even)
            ties_to_even_matches[c]++;
        if (Math.abs(actual[i] - ideal) > .5)
            outside_exact_nearest[c]++;
        max_distance_to_ideal[c] = Math.max(max_distance_to_ideal[c], Math.abs(actual[i] - ideal));
        if (actual[i] !== half_up && examples.length < 16)
            examples.push({ x: Math.floor(i / 4) % width, y: Math.floor(i / 4 / width), channel: c, ideal, actual: actual[i], half_up, ties_to_even: even, exact_tie: tie });
    }
    return { basis: 'Previous ACTUAL GPU mip bytes, destination-center raw-linear interpolation in byte units; exact binary .5 ties, no epsilon/tolerance acceptance.', exact_ties, half_up_matches, ties_to_even_matches, outside_exact_nearest, max_distance_to_ideal, examples };
}
export function validateManifest(m) { check(m && m.version === VERSION && m.gpu_qualified === false, 'CPU candidate version/readiness'); check(m.format === 'rgba8unorm' && m.orientation === 'top-row-first-original-decode', 'CPU candidate format/orientation'); check(m.encoded_bytes === ENCODED_BYTES && m.encoded_sha256 === ORIGINAL_SHA256 && m.base_sha256 === CPU_BASE_SHA256 && m.pixel_bytes === CHAIN_BYTES, 'CPU candidate canonical identity'); check(m.planned_gpu_material_bytes === 2250088, 'CPU material byte accounting'); check(/^[a-f0-9]{64}$/.test(m.implementation_sha256 ?? ''), 'CPU implementation hash missing'); const s = m.sampler; check(s && s.repeat_s === true && s.repeat_t === true && s.flip_y === true && s.anisotropy === 4 && s.linear_mag === true && s.linear_mip_min === true && s.no_color_space === true && s.premultiply_alpha === false && s.generate_mipmaps === true, 'CPU candidate source sampler'); const plan = mipPlan(); check(Array.isArray(m.mips) && m.mips.length === plan.length, 'CPU mip count'); for (let i = 0; i < plan.length; i++) {
    for (const k of ['level', 'width', 'height', 'bytes', 'file'])
        check(m.mips[i][k] === plan[i][k], 'CPU mip descriptor ' + i + ' ' + k);
    check(/^[a-f0-9]{64}$/.test(m.mips[i].sha256 ?? ''), 'CPU mip fingerprint');
} return plan; }
export function readCandidate(directory, implementationBytes) { const path = resolve(directory, 'candidate.json'); const rawManifest=readBounded(path, 65536),manifest = JSON.parse(rawManifest.toString('utf8')), plan = validateManifest(manifest); check(manifest.implementation_sha256 === hash(implementationBytes), 'candidate helper source changed; export a separately versioned artifact'); const mips = []; for (let i = 0; i < plan.length; i++) {
    const p = resolve(directory, plan[i].file);
    const b = readBounded(p, plan[i].bytes, plan[i].bytes);
    check(hash(b) === manifest.mips[i].sha256, 'CPU mip body fingerprint');
    if (i > 0)
        check(halfUpMip(mips[i - 1], plan[i - 1].width, plan[i - 1].height).equals(b), 'CPU mip differs from independent raw-linear center/half-up reference');
    mips.push(b);
} check(hash(mips[0]) === CPU_BASE_SHA256, 'CPU base bytes changed'); return { manifest, manifest_sha256:hash(rawManifest),plan, mips }; }
