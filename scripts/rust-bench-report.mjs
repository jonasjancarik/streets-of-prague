// Summarize retained native records without pooling away individual runs or phases.
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {resolve,join} from 'node:path';
const base=resolve('docs/evidence/rust-stage3'),folders=process.argv.slice(2).length?process.argv.slice(2).map(p=>resolve(p)):[join(base,'qualification-final'),join(base,'calibration-final'),join(base,'latency-final'),join(base,'overhead-final')];
function stats(v){v=v.filter(Number.isFinite).sort((a,b)=>a-b);if(!v.length)return null;const at=q=>v[Math.ceil((v.length-1)*q)];return{n:v.length,mean:v.reduce((a,b)=>a+b,0)/v.length,p50:at(.5),p95:at(.95),p99:at(.99),max:v.at(-1),over50:v.filter(x=>x>50).length,over100:v.filter(x=>x>100).length};}
// Private native resume measurements use an actual 10s warmup and a 30s
// wall-clock window. They are diagnostics, separate from suite qualification.
if (process.argv[2] === '--interactive') {
  for (const dir of process.argv.slice(3)) {
    const read = name => JSON.parse(readFileSync(join(dir, name), 'utf8'));
    const run = read('result.json'), trace = read('metrics.json');
    if (!run.passed || run.exit.code !== 0 || trace.dropped_frames || trace.metadata.failure)
      throw Error('Incomplete interactive performance record in '+dir);
    const world = trace.frames.some(f => f.completed_world_steps != null);
    const obs = run.observations.filter(o => o.steps > 0 && o.state === 'walking'
      && (!world || o.completedWorldSteps == null || o.completedWorldSteps > 0));
    const elapsed = o => Date.parse(o.at) - Date.parse(run.startedAt);
    // The launcher, GPU profiler and game have independent time origins.
    // Synchronize at the first positive walking poll and its frame number.
    // Take both complete windows on their own clocks, never pad missing data.
    const first = read('first-completed.json');
    const anchor = trace.frames.find(f => f.frame === first.frames);
    if (!obs.length || !anchor || first.physics.scene.steps !== obs[0].steps ||
        (world && (!(first.trams?.time?.world_steps > 0) ||
          !(anchor.completed_world_steps >= first.trams.time.world_steps))) ||
        (Number.isInteger(anchor.physics_step) && anchor.physics_step < obs[0].steps))
      throw Error('No matching completed foot observation in '+dir);
    const start = anchor.at_ms + 10000, end = start + 30000;
    const pollStart = elapsed(obs[0]) + 10000;
    if (elapsed(obs.at(-1)) < pollStart+30000 || trace.frames.at(-1).at_ms < end)
      throw Error('Missing 30 second window in '+dir);
    const frames = trace.frames.filter(f => f.at_ms >= start && f.at_ms < end);
    const polls = obs.filter(o => elapsed(o) >= pollStart && elapsed(o) < pollStart+30000);
    if (frames.length < 2 || polls.length < 2) throw Error('Insufficient interactive samples');
    const exact = frames.every(f => Number.isInteger(f.physics_step));
    const series = exact ? frames : polls;
    const solves = series.map(s => exact ? s.physics_step : s.steps);
    const steps = world ? frames.map(f => f.completed_world_steps) : solves;
    const valid = values => values.every((n,i) => Number.isSafeInteger(n) && n >= 0 && (!i || n >= values[i-1]));
    if ((world && !exact) || !valid(steps) || !valid(solves))
      throw Error('Incomplete or regressing step series in '+dir);
    const tiers = [...new Set(series.map(s => exact ? s.graphics_tier : s.quality))];
    const choice = polls[0].governor.demand.choice;
    const seconds = (exact ? frames.at(-1).at_ms - frames[0].at_ms : elapsed(polls.at(-1))-elapsed(polls[0]))/1000;
    if (new Set(frames.map(f=>f.scene_epoch)).size>1 ||
        polls.some(o=>o.governor.demand.choice!==choice) ||
        (choice !== 'auto' && choice !== 'custom' && (tiers.length !== 1 || tiers[0] !== choice)))
      throw Error('Scene or fixed quality mismatch in '+dir);
    // A submitted frame reports cumulative completed steps AFTER that
    // frame. The first is a boundary only. Include all intermediate work
    // (even held or zero-step frames) in the cost of the same step delta.
    const ticks = steps.at(-1) - steps[0];
    const perTick = key => {
      if (!exact || ticks <= 0) return null;
      let sum = 0;
      for (const f of frames.slice(1)) {
        if (!Number.isFinite(f[key]) || f[key] < 0) return null;
        sum += f[key];
      }
      return sum / ticks;
    };
    const ids = new Set(frames.map(f=>f.frame));
    const samples = trace.source_gpu_samples.filter(s=>ids.has(s.frame));
    console.log(JSON.stringify({dir, binary:run.binary, adapter:trace.metadata.adapter, present:trace.metadata.present,
      choice, tiers, size:frames[0].size, fps:frames.length/30, seconds, ticks,
      simulationMsPerTick:perTick('simulation_ms'), cpuWorkMsPerTick:perTick('cpu_work_ms'),
      redrawWorkMsPerTick:perTick('redraw_work_ms'),
      unpresentedWorkMsPerTick:perTick('unpresented_work_ms'),
      unpresentedRedraws:frames.every(f=>Number.isSafeInteger(f.unpresented_redraws))
        ? frames.slice(1).reduce((n,f)=>n+f.unpresented_redraws,0) : null,
      physicsSteps:solves.at(-1)-solves[0],
      tickSource:world?'completed world steps':exact?'submitted physics steps':'observed game status', ticksPerSecond:ticks/seconds,
      held:exact ? frames.filter(f=>f.fixed_step_held).length : null,
      blockedTiles:exact ? frames.filter(f=>f.required_tiles_missing>0).length : null,
      // The FIFO worker can overlap every host phase. Its duration
      // is independent of the time the event thread spent waiting.
      fifo_worker_ms:stats(frames.map(f=>f.fifo_worker_ms)),
      acquireMsPerTick:perTick('acquire_ms'),
      hdr:stats(samples.map(s=>s.hdr_scene_ms)),
      ...Object.fromEntries(['encoder_ms','lamps_probe_sun_ms','mirrors_ms','river_ms','probe_ms','wet_street_ms','sun_ms','between_passes_ms','output_hud_ms','world_ms','umbrellas_ms','spray_ms'].map(k=>[k,stats(samples.map(s=>s[k]))])),
      ...Object.fromEntries(['interval_ms','simulation_ms','stream_install_ms','extraction_ms','picture_ms','acquire_ms','present_ms'].map(k=>[k,stats(frames.map(f=>f[k]))]))
    }));
  }
  process.exit(0);
}
const all=[];for(const folder of folders){if(!existsSync(join(folder,'index.json')))continue;const index=JSON.parse(readFileSync(join(folder,'index.json')));for(const item of index.results){
 const r=JSON.parse(readFileSync(item.path)),gpu=new Map(r.gpu_samples.map(s=>[s.frame,s])),phases={};
 for(const phase of new Set(r.frames.map(f=>f.phase))){const frames=r.frames.filter(f=>f.phase===phase),g=frames.map(f=>gpu.get(f.frame)).filter(Boolean);phases[phase]={frames:frames.length,duration_seconds:(frames.at(-1).at_ms-frames[0].at_ms)/1000,interval_ms:stats(frames.filter(f=>f.interval_valid).map(f=>f.interval_ms)),cpu_work_ms:r.metadata.diagnostics==='basic'?null:stats(frames.map(f=>f.cpu_work_ms)),gpu_total_ms:stats(g.map(s=>s.scene_ms+(s.hud_ms??0))),uploads:r.metadata.diagnostics==='basic'?null:stats(frames.map(f=>f.draw.upload_bytes))};}
 const api=r.inputs.filter(i=>i.source==='api'),rtt=r.client_roundtrips??[],done=new Map(r.gpu_completions.map(c=>[c.frame,c]));
 const entry={name:item.name,binaryHash:item.binaryHash,hardware:item.hardware,metadata:{...r.metadata,game:undefined},summary:r.summary,phases,memory:r.memory,
  gpu_total_ms:stats(r.gpu_samples.map(s=>s.scene_ms+(s.hud_ms??0))),event_to_sim_ms:stats(api.map(i=>i.event_to_sim_ms)),event_to_submit_ms:stats(api.map(i=>i.event_to_submit_ms)),event_to_completion_observed_ms:stats(api.filter(i=>done.has(i.frame)).map(i=>done.get(i.frame).at_ms-i.received_ms)),
  client_roundtrip_ms:stats(rtt.map(x=>x.rtt_ms)),client_to_submit_upper_bound_ms:stats(rtt.map((x,i)=>x.rtt_ms+api[i].event_to_submit_ms)),client_to_completion_observed_upper_bound_ms:stats(rtt.map((x,i)=>x.rtt_ms+(done.get(api[i].frame)?.at_ms-api[i].received_ms))),
  first_gpu_completion_ms:r.gpu_completions.find(c=>c.frame===0)?.at_ms??null,process_cpu_ms:r.memory.length>1?r.memory.at(-1).process?.cpu_total_ms-r.memory[0].process?.cpu_total_ms:null,
  hitches:r.frames.filter(f=>f.interval_ms>50).map(f=>({frame:f.frame,phase:f.phase,interval_ms:f.interval_ms,previous_frame_cpu_ms:r.frames.find(p=>p.frame===f.frame-1)?.cpu_work_ms})),
  first_use_cpu_max_ms:r.frames.filter(f=>f.phase==='first_use'||f.phase==='first_walk').reduce((m,f)=>Math.max(m,f.cpu_work_ms),0),
  startup:r.startup.filter(s=>!s.name.includes(':')),asset_reads:r.startup.filter(s=>s.name.includes(':')).length,asset_bytes:r.startup.filter(s=>s.name.includes(':')).reduce((n,s)=>n+(s.bytes??0),0),
  upload_range:[r.frames.reduce((m,f)=>Math.min(m,f.draw.upload_bytes),Infinity),r.frames.reduce((m,f)=>Math.max(m,f.draw.upload_bytes),0)],gpu_coverage:r.gpu_samples.length/r.frames.length,
  final_position:r.frames.at(-1).position,wall_contacts:r.metadata.game.collisions,dropped_frames:r.dropped_frames,dropped_gpu:r.dropped_gpu_samples,before:item.before,after:item.after};
 all.push(entry);
}}
mkdirSync(base,{recursive:true});writeFileSync(join(base,'summary.json'),JSON.stringify({created:new Date().toISOString(),runs:all},null,2)+'\n');
const fmt=n=>n==null?'—':n.toFixed(3),lines=['# Native TPV qualification records','', '| Run | Distance m | Frame p95/p99 ms | CPU work p95 ms | GPU total p95 ms | >50/100 ms | Ready / first GPU complete ms |','| --- | ---: | --- | ---: | ---: | --- | --- |'];
for(const r of all)lines.push(`| ${r.name} | ${fmt(r.metadata.distance)} | ${fmt(r.summary.interval_ms.p95)} / ${fmt(r.summary.interval_ms.p99)} | ${fmt(r.summary.cpu_work_ms?.p95)} | ${fmt(r.gpu_total_ms?.p95)} | ${r.summary.interval_ms.over_50_ms}/${r.summary.interval_ms.over_100_ms} | ${fmt(r.metadata.ready_ms)} / ${fmt(r.first_gpu_completion_ms)} |`);
lines.push('','## Route phases','');for(const r of all.filter(r=>r.name.match(/^\d-\w/))){lines.push(`### ${r.name}`,'','| Phase | Frames | Interval p95/p99 ms | CPU p95 ms | GPU p95 ms |','| --- | ---: | --- | ---: | ---: |');for(const [name,p]of Object.entries(r.phases))lines.push(`| ${name} | ${p.frames} | ${fmt(p.interval_ms?.p95)} / ${fmt(p.interval_ms?.p99)} | ${fmt(p.cpu_work_ms?.p95)} | ${fmt(p.gpu_total_ms?.p95)} |`);lines.push('');}
writeFileSync(join(base,'summary.md'),lines.join('\n')+'\n');console.log(lines.slice(0,all.length+4).join('\n'));
