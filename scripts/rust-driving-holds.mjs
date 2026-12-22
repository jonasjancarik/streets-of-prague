// Single-scene native driving traces. All durations use the profiler clock.
// A worker may overlap a blocked step without being its only prerequisite.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {pathToFileURL} from 'node:url';

function union(spans, lo, hi) {
  let total=0, cursor=lo;
  for (const {start,end} of spans) {
    if (start>=hi) break;
    total+=Math.max(0, Math.min(hi,end)-Math.max(cursor,start));
    cursor=Math.max(cursor,end);
  }
  return total;
}

export function driveHolds(trace, firstStep=60) {
  const {frames,events,startup,dropped_frames}=trace;
  assert.equal(dropped_frames,0,'incomplete frame trace');
  assert(events.length<4096 && startup.length<4096,'possibly truncated worker history');
  const scene=frames[0].scene_epoch;
  assert(frames.every(f=>f.scene_epoch===scene),'split scene changes before analysis');
  assert(Number.isSafeInteger(firstStep) && firstStep>=0);
  const begin=frames.find(f=>f.physics_step!=null && f.physics_step>=firstStep)?.at_ms;
  const last=frames.at(-1).at_ms;
  assert(Number.isFinite(begin) && last>begin,'no driving window');
  const builds=[], cold=new Set(), hits=[], installs=[];
  for(const s of startup) {
    const m=/^(tile_build|cold_donor_hit|navigation_install)_(-?\d+_-?\d+)$/.exec(s.name);
    if(!m) continue;
    const [,kind,tile]=m, start=s.start_ms, end=start+s.duration_ms;
    assert(Number.isFinite(start)&&Number.isFinite(end)&&end>=start);
    if(end<=frames[0].at_ms && kind==='tile_build') cold.add(tile);
    if(end<begin || start>last) continue;
    const span={tile,start,end};
    if(kind==='tile_build') builds.push(span);
    else if(kind==='cold_donor_hit') hits.push(span);
    else installs.push(span);
  }
  builds.sort((a,b)=>a.start-b.start);
  const results=events.filter(e=>e.name==='reserved_tile_result' && e.at_ms>=begin && e.at_ms<=last);
  for(const job of builds) {
    job.rebuilt=cold.has(job.tile);
    // Worker spans don't carry a ticket. Never infer one across an ambiguous reuse.
    const same=results.filter(e=>e.value.ticket.tile.join('_')===job.tile);
    const unique=builds.filter(j=>j.tile===job.tile).length===1 && !hits.some(h=>h.tile===job.tile);
    const event=unique && same.length===1 && same[0].at_ms>=job.end ? same[0] : null;
    job.generation=event?.value.ticket.generation ?? null;
    job.accepted=event?.value.accepted ?? null;
    job.resultDelayMs=event ? event.at_ms-job.end : null;
    job.navigationAttempts=installs.filter(s=>s.tile===job.tile && s.start>=job.end).length;
  }
  const waits=[];
  for(let i=1;i<frames.length;i++) {
    const f=frames[i], start=frames[i-1].at_ms;
    assert(f.at_ms>=start,'nonmonotonic trace');
    if(start<begin || !f.fixed_step_held) continue;
    const reason=f.consumer_wait??'unattributed';
    let w=waits.at(-1);
    if(!w || w.end!==start || w.reason!==reason || w.step!==f.physics_step) {
      w={reason,step:f.physics_step,start,end:start,installMs:0,presentMs:0};
      waits.push(w);
    }
    w.end=f.at_ms;
    w.installMs+=f.stream_install_ms;
    w.presentMs+=f.present_ms;
  }
  const totals={};
  for(const w of waits) {
    w.overlapMs=union(builds,w.start,w.end);
    w.tiles=builds.filter(j=>j.start<w.end && j.end>w.start).map(j=>j.tile);
    const t=totals[w.reason]??={heldMs:0,overlapMs:0};
    t.heldMs+=w.end-w.start;
    t.overlapMs+=w.overlapMs;
  }
  return {scene,firstStep,begin,last,totals,builds,hits,waits,
    tileWorkerMs:union(builds,begin,last),
    gpuSamples:trace.gpu_samples?.length??0,
    queueMs:null};
}

if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) {
  assert(process.argv.length>=3,'pass one or more native trace.json files');
  console.log(JSON.stringify(process.argv.slice(2).map(path=>({path,...driveHolds(JSON.parse(readFileSync(path)))})),null,2));
}
