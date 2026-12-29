import assert from 'node:assert/strict';

// All three timestamps share the native trace origin. A presented city
// frame can still be waiting on the first police or traffic update.
export function startup(trace, settings) {
  const first = trace.frames.find(f => f.phase === 'interactive');
  const moving = trace.frames.find((f, index, frames) => {
    const previous = frames[index - 1];
    const steps = previous?.scene_epoch === f.scene_epoch ? previous?.completed_world_steps ?? 0 : 0;
    return f.phase === 'interactive' && !f.fixed_step_held && f.completed_world_steps > steps &&
      f.required_tiles_missing === 0 && f.ground_valid && f.draw.world_draws > 0;
  });
  if (settings?.startupFrames) {
    assert(!trace.metadata.failure && !trace.dropped_frames && !trace.dropped_inputs &&
      trace.frames.length === settings.startupFrames, 'failed or incomplete startup trace');
    assert(trace.metadata.present === 'fifo' && trace.frames.every(f =>
      f.graphics_tier === settings.quality && f.size.join('x') === settings.size), 'unexpected startup graphics settings');
    assert(moving?.at_ms > 0 && trace.frames.at(-1).required_tiles_missing === 0, 'world did not finish starting');
  }
  return {
    gpuMs: trace.events?.find(e => e.name === 'gpu_ready')?.at_ms ?? null,
    frameMs: first?.at_ms ?? null,
    readyMs: moving?.at_ms ?? null,
  };
}

function stats(values) {
  if (!values.length) return null;
  assert(values.every(Number.isFinite), 'nonfinite measurement');
  const sorted = [...values].sort((a,b) => a - b);
  const at = p => sorted[Math.ceil(sorted.length * p) - 1];
  return { mean: values.reduce((a,b) => a + b, 0) / values.length,
    p50: at(.5), p95: at(.95), p99: at(.99), max: sorted.at(-1) };
}

// Include held frames and slow frames. Exclude loading, camera changes,
// captures and the first boundary interval before input.
export function measure(trace, window, settings) {
  const { first, last } = window;
  assert(!trace.metadata.failure && !trace.dropped_frames && !trace.dropped_inputs, 'failed or incomplete run');
  const frames = trace.frames.filter(f => f.frame > first.frame && f.frame < last.frame);
  assert(frames.length >= 60 && frames.length === last.frame - first.frame - 1, 'short or incomplete frame range');
  let heldMs = 0, longestHoldMs = 0, streak = 0, distance = 0;
  for (const [i,f] of frames.entries()) {
    assert(f.frame === first.frame + i + 1 && f.interval_valid && f.interval_ms > 0 &&
      f.phase === 'interactive' && f.scene_epoch === frames[0].scene_epoch, 'interrupted frame range');
    assert(f.ground_valid && f.camera_clear && f.required_tiles_missing === 0 && f.draw.world_draws > 0,
      'incomplete scene or obstructed camera');
    assert(f.graphics_tier === settings.quality && f.size.join('x') === settings.size, 'unexpected resolution or quality');
    if (i) distance += Math.hypot(f.position[0] - frames[i-1].position[0], f.position[1] - frames[i-1].position[1]);
    if (f.fixed_step_held) {
      heldMs += f.interval_ms;
      streak += f.interval_ms;
      longestHoldMs = Math.max(longestHoldMs, streak);
    } else streak = 0;
  }
  const steps = frames.at(-1).completed_world_steps - frames[0].completed_world_steps;
  if (settings.shopView) assert(steps > 0 && distance < .1, 'Shop camera moved or simulation stopped');
  else assert(steps > 0 && distance >= settings.laps * 2.5, 'walk did not advance');
  const gpu = (trace.source_gpu_samples ?? []).filter(f => f.frame > first.frame && f.frame < last.frame);
  const usable = !trace.dropped_gpu_samples && trace.metadata.gpu_timing?.[0] &&
    !trace.metadata.gpu_timing[3] && gpu.length >= .95 * frames.length;
  const ms = stats(frames.map(f => f.interval_ms));
  return { ...window, frames: frames.length, seconds: frames.length * ms.mean / 1000, distance, steps,
    fps: 1000 / ms.mean, ms, heldMs, longestHoldMs, cpu: stats(frames.map(f => f.cpu_work_ms)),
    gpu: usable ? stats(gpu.map(f => f.encoder_ms)) : null, gpuSamples: gpu.length };
}

export function pairs(runs) {
  const rows = [];
  for (let i = 0; i + 1 < runs.length; i += 2) {
    const [a,b] = runs[i].role === 'baseline' ? [runs[i], runs[i+1]] : [runs[i+1], runs[i]];
    assert(a.role === 'baseline' && b.role === 'candidate' && a.hour === b.hour, 'unpaired runs');
    assert(a.adapter === b.adapter && a.present === b.present, 'changed device or presentation mode');
    if (!a.windows.length && !b.windows.length) {
      assert(a.startup?.readyMs > 0 && b.startup?.readyMs > 0, 'missing startup timing');
      rows.push({ baseline: a.name, candidate: b.name, hour: a.hour,
        startupPercent: (b.startup.readyMs / a.startup.readyMs - 1) * 100 });
    }
    for (const x of a.windows) {
      const y = b.windows.find(w => w.view === x.view);
      assert(y, 'missing comparison view');
      const drift = x.distance < .1 && y.distance < .1 ? 0 : Math.abs(y.distance / x.distance - 1);
      const offset = Math.hypot(x.first.x - y.first.x, x.first.y - y.first.y);
      const reason = offset > 0.6 || drift > .15 ? 'different walking paths'
        : x.first.cars !== y.first.cars || x.last.cars !== y.last.cars ? 'different parking census' : null;
      rows.push({ baseline: a.name, candidate: b.name, hour: a.hour, view: x.view, reason, startOffsetM: offset, distanceDrift: drift,
        fpsPercent: reason ? null : (y.fps / x.fps - 1) * 100,
        p95DeltaMs: reason ? null : y.ms.p95 - x.ms.p95 });
    }
  }
  return rows;
}

export function report({ settings, builds, runs, comparisons, complete }) {
  const control = !settings.dlssNr && (!settings.emissiveVoxels || settings.voxelControl) && !settings.solsticeFull && !settings.solsticeGi && builds.baseline.hash === builds.candidate.hash &&
    builds.baseline.shopTextures === builds.candidate.shopTextures;
  const lines = [
    settings.startupFrames ? '# Native startup comparison' : settings.shopView ? '# Native stationary shop comparison' : '# Native walking comparison',
    '',
    [settings.weather, settings.windowShadows ? 'Pane lighting on both sides, dynamic window shadows on candidate at eye height' :
      settings.windowSpill ? 'Emissive voxels on both sides, painted pool versus pane lighting at eye height' :
      settings.emissiveVoxels && (settings.voxelControl ? 'Native GI on both sides' : 'Native GI on both sides, emissive voxels on candidate at eye height'),
      settings.solsticeFull && 'Solstice full renderer (' + settings.solsticeFull + ') with simplified assets. Unequal workloads.',
      settings.nrVsWorker ? 'Vulkan NR 310.8 worker versus 310.9.16 in-process ' + settings.nrVsWorker :
        settings.dlssNr && 'Vulkan on both runs, DLSS NR before HUD on candidate only',
      settings.solsticeGi && 'Solstice screen GI on candidate only', settings.reflections && 'wet surfaces ' + settings.reflections,
      settings.ao && 'ambient shading ' + settings.ao, settings.trams && 'trams on', settings.river && 'river services on'].filter(Boolean).join(' · '),
    '',
    `${settings.spot}, ${settings.quality}, ${settings.size}, ${settings.mode} mode. ${settings.fullOnly ? 'Candidate only.' : control ? 'A/A control with identical binaries.' : 'A/B comparison.'}`,
    !complete ? '**Incomplete run.**' : settings.solsticeFull ? 'These walking samples exclude virtual mesh construction. Check the candidate log for scene preparation time.' : settings.mode === 'quick' ? 'Preliminary results from a single pair per hour.' : 'Pairs alternate order. Check the spread and an unchanged build before interpreting small differences.',
  ];
  if (!settings.startupFrames) lines.push('',
    '| Run | Hour | View | Metres | FPS | Frame p50 / p95 / p99 / max (ms) | CPU mean (ms) | GPU encoder mean (ms) | Held / longest (ms) |',
    '|---|---:|---|---:|---:|---|---:|---:|---:|');
  const ms = n => n.toFixed(2);
  for (const run of runs) for (const w of run.windows) {
    lines.push(`| ${run.name} | ${run.hour} | [${w.view}](${w.shot}) | ${ms(w.distance)} | ${w.fps.toFixed(1)} | ${[w.ms.p50,w.ms.p95,w.ms.p99,w.ms.max].map(ms).join(' / ')} | ${ms(w.cpu.mean)} | ${w.gpu ? ms(w.gpu.mean) : 'unavailable'} | ${ms(w.heldMs)} / ${ms(w.longestHoldMs)} |`);
  }
  if (runs.some(r => r.startup)) {
    const seconds = value => Number.isFinite(value) ? (value / 1000).toFixed(2) : 'unavailable';
    lines.push('', '## Fresh process startup', '',
      'Seconds from trace start. World running requires a completed world step, valid ground, world draws and all required tiles. Driver caches may persist across launches.',
      '', '| Run | Backend | GPU ready | First interactive frame | World running | Prebuilt shop textures |', '|---|---|---:|---:|---:|---|');
    for (const r of runs) {
      const backend = r.adapter?.match(/backend: (\w+)/)?.[1] ?? 'unknown';
      lines.push(`| ${r.name} | ${backend} | ${seconds(r.startup?.gpuMs)} | ${seconds(r.startup?.frameMs)} | ${seconds(r.startup?.readyMs)} | ${r.usedShopTextures ? 'yes' : 'no'} |`);
    }
  }
  if (comparisons.length) lines.push('', '## Candidate relative to baseline', '');
  for (const p of comparisons) {
    if (p.startupPercent != null) {
      lines.push(`- ${p.hour}h (${p.baseline}, ${p.candidate}) — ${ms(p.startupPercent)}% change in time to a running world`);
      continue;
    }
    const delta = p.reason ? 'Inconclusive, ' + p.reason : `${ms(p.fpsPercent)}% FPS change, ${ms(p.p95DeltaMs)} ms change in p95 frame time`;
    lines.push(`- ${p.hour}h ${p.view} (${p.baseline}, ${p.candidate}) — ${delta}`);
  }
  lines.push('', 'See [the run data](results.json) for source paths, hashes, sample counts and frame ranges. GPU timings require 95% sample coverage.');
  if (settings.dlssNr) {
    if (complete && settings.mode === 'thorough') {
      lines.push('', '## DLSS NR walking frame rates', '',
        'Each rate divides the total rendered frames by the total time in the two matching walks. The table excludes startup. Both orders must pass the route and population checks.', '',
        settings.nrVsWorker ? '| Hour | View | Worker (FPS) | In-process ' + settings.nrVsWorker + ' (FPS) | Change |' :
          '| Hour | View | Without NR (FPS) | With NR (FPS) | Change |',
        '|---:|---|---:|---:|---:|');
      for (const hour of settings.hours) for (const view of settings.views) {
        const group = comparisons.filter(p => p.hour === hour && p.view === view);
        const rate = role => {
          const windows = runs.filter(r => r.hour === hour && r.role === role)
            .flatMap(r => r.windows.filter(w => w.view === view));
          if (windows.length !== 2 || windows.some(w => !(w.frames > 0 && w.seconds > 0))) return null;
          return windows.reduce((n, w) => n + w.frames, 0) / windows.reduce((s, w) => s + w.seconds, 0);
        };
        const a = rate('baseline'), b = rate('candidate');
        const valid = a && b && group.length === 2 && group.every(p => !p.reason);
        lines.push(valid
          ? `| ${hour} | ${view} | ${a.toFixed(1)} | ${b.toFixed(1)} | ${ms(100 * (b / a - 1))}% |`
          : `| ${hour} | ${view} | — | — | inconclusive |`);
      }
    }
    lines.push('', '## DLSS NR GPU time', '',
      'Vulkan timestamps span the model evaluation. These samples cover the whole session after the first evaluation, including camera changes. The walking windows above measure the whole game.', '');
    for (const run of runs.filter(r => settings.nrVsWorker || r.role === 'candidate')) {
      if (!run.nrGpu?.length) lines.push(`- ${run.name} has no worker timestamps.`);
      for (const g of run.nrGpu ?? []) {
        const valid = g.frames / (g.frames + g.dropped) >= .95 && !g.clipped;
        const times = valid ? `p50 ${ms(g.p50)} ms and p95 ${ms(g.p95)} ms` : 'insufficient timestamp coverage';
        lines.push(`- ${run.name} recorded ${g.frames} evaluations with ${times} (${g.dropped} skipped, ${g.clipped} clipped).`);
      }
    }
  }
  return lines.join('\n') + '\n';
}
