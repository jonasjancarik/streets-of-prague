// Analyse a distant-save replay. Times are milliseconds on the trace clock.
// A build can overlap a wait without being the tile that blocked placement.
import { readFileSync } from 'node:fs';
import { strict as assert } from 'node:assert';

function analyze(path) {
  const { frames, startup, events, dropped_frames, memory } = JSON.parse(readFileSync(path));
  assert.equal(dropped_frames, 0, 'incomplete frame history');
  const scene = frames.filter(f => f.scene_epoch === 2);
  const gap = frames.filter(f => f.scene_epoch === 1 && f.unpresented_redraws)
    .sort((a, b) => b.interval_ms - a.interval_ms)[0];
  assert(gap?.interval_ms >= 1000 && gap.at_ms <= scene[0]?.at_ms, 'missing scene transition');
  const start = gap.at_ms - gap.interval_ms;
  const step = n => scene.find(f => f.physics_step >= n)?.at_ms;
  const end = step(60);
  assert(end, 'missing step 60');
  const results = events.filter(e => e.name === 'reserved_tile_result' && e.at_ms >= start);
  const jobs = startup.filter(j => j.name.startsWith('tile_build_') &&
    j.start_ms >= start && j.start_ms < end && j.bytes > 0).map(j => {
    const tile = j.name.slice('tile_build_'.length);
    const finish = j.start_ms + j.duration_ms;
    // No generation on worker spans. Leave repeated tiles unassigned.
    const matches = results.filter(e => e.value.ticket.tile.join('_') === tile);
    const result = matches.length === 1 && matches[0].at_ms >= finish &&
      startup.filter(other => other.name === j.name && other.start_ms >= start).length === 1
      ? matches[0] : null;
    return { tile, start: j.start_ms, finish, generation: result?.value.ticket.generation,
      accepted: result?.value.accepted, resultDelay: result ? result.at_ms - finish : null };
  }).sort((a, b) => a.start - b.start);
  const intervals = [];
  const waits = {};
  for (let i = 1; i < scene.length && scene[i].at_ms < end; i++) {
    const f = scene[i], from = scene[i - 1].at_ms;
    if (!f.consumer_wait) continue;
    waits[f.consumer_wait] = (waits[f.consumer_wait] || 0) + f.at_ms - from;
    if (f.consumer_wait !== 'actual_source_crowd_place') continue;
    let interval = intervals.at(-1);
    if (interval?.end !== from || interval.step !== f.physics_step) {
      interval = { step: f.physics_step, start: from, end: from, install: 0, present: 0 };
      intervals.push(interval);
    }
    interval.end = f.at_ms;
    interval.install += f.stream_install_ms;
    interval.present += f.present_ms;
  }
  let covered = 0;
  for (const w of intervals) {
    let cursor = w.start;
    w.jobs = [];
    for (const j of jobs) {
      if (j.finish <= w.start || j.start >= w.end) continue;
      w.jobs.push(j);
      const stop = Math.min(w.end, j.finish);
      covered += Math.max(0, stop - Math.max(j.start, cursor));
      cursor = Math.max(cursor, stop);
    }
  }
  const samples = scene.filter(f => f.at_ms < end && f.interval_valid);
  const intervalsMs = samples.map(f => f.interval_ms).sort((a, b) => a - b);
  assert(intervalsMs.length, 'no valid frame intervals');
  const percentile = p => intervalsMs[Math.ceil(p * intervalsMs.length) - 1];
  const framesMs = {
    sizes: [...new Set(samples.map(f => f.size.join('x')))],
    tiers: [...new Set(samples.map(f => f.graphics_tier))],
    count: samples.length, p50: percentile(.5), p95: percentile(.95), p99: percentile(.99),
    worst: intervalsMs.at(-1), over50: intervalsMs.filter(n => n > 50).length,
    over100: intervalsMs.filter(n => n > 100).length,
  };
  return { path, framesMs, display: step(0) - start, first: step(1) - start, sixty: end - start,
    waits, covered, builds: jobs.length, repeats: jobs.length - new Set(jobs.map(j => j.tile)).size,
    peakWorkingSet: Math.max(0, ...memory.map(m => m.process?.peak_working_set_bytes ?? 0)),
    intervals };
}

assert(process.argv.length > 2, 'pass one or more trace.json paths');
console.log(JSON.stringify(process.argv.slice(2).map(analyze), null, 2));
