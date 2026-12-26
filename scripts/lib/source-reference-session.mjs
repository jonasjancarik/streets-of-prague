// Cold reference-tool control only. No browser or GPU imports or global caches.
import { setImmediate as nextTurn } from 'node:timers/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

// Only offline grade comparisons need the original renderer.
export function gradeReference() {
    if (!process.env.SOP_MAP_TOOLS) throw Error('Set SOP_MAP_TOOLS to the original map tools checkout');
    return import(pathToFileURL(resolve(process.env.SOP_MAP_TOOLS, 'scripts/rust-reference-grade.mjs')).href);
}
export class SourceDeadline {
    constructor(milliseconds, { now = () => performance.now(), yieldTurn = nextTurn } = {}) {
        if (!Number.isFinite(milliseconds) || milliseconds <= 0)
            throw Error('invalid source session deadline');
        this.now = now;
        this.yieldTurn = yieldTurn;
        this.end = now() + milliseconds;
        this.stage = 'starting';
        this.expired = false;
        this.closed = false;
    }
    check(stage = this.stage) {
        this.stage = stage;
        if (this.closed)
            throw Error('source session closed during ' + stage);
        if (this.expired || this.now() >= this.end) {
            this.expired = true;
            throw Error('source session deadline exceeded during ' + stage);
        }
    }
    remaining(stage = this.stage) { this.check(stage); return Math.max(1, Math.ceil(this.end - this.now())); }
    async checkpoint(stage) { this.check(stage); await this.yieldTurn(); this.check(stage); }
    async run(work) {
        let timer;
        try {
            return await Promise.race([Promise.resolve().then(() => work(this)), new Promise((_, reject) => { timer = setTimeout(() => { this.expired = true; reject(Error('source session deadline exceeded during ' + this.stage)); }, this.remaining()); })]);
        }
        finally {
            clearTimeout(timer);
            this.closed = true;
        }
    }
}
// Keep release in a separate finally, including launch rejection/close rejection.
// Cleanup has an explicit short grace after the work deadline; its failure is
// reported and thrown, never represented as observed browser closure or success.
export async function boundedSourceSession({ milliseconds = 180000, cleanupMilliseconds = 10000, work, cleanup, release, onFailure, deadline = new SourceDeadline(milliseconds) }) {
    let value, workError, cleanupError, releaseError, cleanupObserved = false, timer;
    try {
        value = await deadline.run(work);
    }
    catch (e) {
        workError = e;
    }
    finally {
        try {
            await Promise.race([Promise.resolve().then(cleanup), new Promise((_, reject) => { timer = setTimeout(() => reject(Error('source session cleanup deadline exceeded')), cleanupMilliseconds); })]);
            cleanupObserved = true;
        }
        catch (e) {
            cleanupError = e;
        }
        finally {
            clearTimeout(timer);
            try {
                await release();
            }
            catch (e) {
                releaseError = e;
            }
        }
    }
    const errors = [workError, cleanupError, releaseError].filter(Boolean);
    if (errors.length) {
        const error = errors.length === 1 ? errors[0] : new AggregateError(errors, 'source session or cleanup failed');
        await onFailure?.(error, { session_complete: false, gpu_qualified: false, preserved_partial_artifacts: true, deadline_expired: deadline.expired, last_stage: deadline.stage, cleanup_observed: cleanupObserved, cleanup_error: cleanupError ? String(cleanupError) : null, release_error: releaseError ? String(releaseError) : null });
        throw error;
    }
    return value;
}
export function decodeHalf(x) { const sign = x >> 15 ? -1 : 1, e = x >> 10 & 31, m = x & 1023; return e === 0 ? sign * m * 2 ** -24 : e === 31 ? m ? NaN : sign * Infinity : sign * (1 + m / 1024) * 2 ** (e - 15); }
export async function gradeSourceHdr(bytes, input, { width = 128, height = 128, checkpoint = async () => { } } = {}) {
    if (!Number.isInteger(width) || !Number.isInteger(height) || width < 1 || height < 1 || width > 128 || height > 128 || bytes.length !== width * height * 8)
        throw Error('source HDR dimensions/byte cap');
    await checkpoint('host grade preparation');
    const { prepareSourceOutput } = await gradeReference();
    const output = prepareSourceOutput(input), rgba = Buffer.alloc(width * height * 4);
    for (let i = 0; i < width * height; i++) {
        // Yield between bounded pixel batches: timer callbacks and elapsed-time
        // checks run even while no browser/frame callback is pending.
        if (i % 128 === 0)
            await checkpoint('host grade pixel ' + i);
        const color = Array.from({ length: 4 }, (_, k) => decodeHalf(bytes.readUInt16LE(i * 8 + k * 2)));
        if (!color.every(Number.isFinite))
            throw Error('nonfinite actual HDR pixel');
        const encoded = output(color);
        if (!encoded.every(Number.isFinite))
            throw Error('nonfinite source grade result');
        for (let k = 0; k < 4; k++)
            rgba[i * 4 + k] = Math.round(Math.min(1, Math.max(0, encoded[k])) * 255);
    }
    await checkpoint('host grade complete');
    return rgba;
}
// Count the complete pretty-printed report once alongside already saved draw
// records. The metadata_bytes number includes its own final decimal spelling.
export function finalizeReferenceReport(record, savedRecordBytes, cap) {
    let total = savedRecordBytes;
    for (let i = 0; i < 4; i++) {
        const complete = { ...record, metadata_bytes: total }, text = JSON.stringify(complete, null, 2), exact = savedRecordBytes + Buffer.byteLength(text);
        if (exact > cap)
            throw Error('shared records/global metadata cap');
        if (exact === total)
            return { record: complete, text };
        total = exact;
    }
    throw Error('reference report metadata accounting did not converge');
}
