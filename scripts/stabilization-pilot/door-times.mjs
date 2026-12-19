import assert from 'node:assert/strict';
import { digest } from './oracle.mjs';

const positive=n=>Number.isSafeInteger(n)&&n>0;
const hash=x=>typeof x==='string'&&/^[a-f0-9]{64}$/.test(x);

// Pure L2 sidecar producer. Pass now()-started at boundaries.jsonl publication,
// owner.json.started from this launch and state.taxi_mission.runtime.run.
// Keep the original entry immutable and free of run-specific timing.
export function doorTime(entry,wall_ms,ownerStarted,run) {
  const {name,tick,realFrames,commands,batches}=entry;
  assert(typeof name==='string'&&name.length,'missing checkpoint name');
  if(name!=='before-fourth-doors'&&name!=='before-fifth-doors') return null;
  assert(Number.isFinite(wall_ms)&&wall_ms>=0,'invalid session elapsed time');
  assert(positive(ownerStarted)&&positive(run),'missing launch or tram shift identity');
  assert(positive(tick)&&tick===entry.worldTick&&tick===entry.worldSteps&&
    positive(realFrames)&&realFrames===entry.samples&&positive(commands)&&
    positive(batches)&&batches<=commands&&Number.isFinite(entry.clock)&&
    Number.isSafeInteger(entry.draws)&&entry.draws>=0,'incomplete tram checkpoint counters');
  assert(hash(entry.inputs)&&hash(entry.effective)&&entry.groups&&
    ['tick','time','random','epoch'].every(k=>hash(entry.groups[k])),'missing tram checkpoint digests');
  return {name,tick,realFrames,commands,batches,markSha256:digest(entry),wall_ms,ownerStarted,run};
}
