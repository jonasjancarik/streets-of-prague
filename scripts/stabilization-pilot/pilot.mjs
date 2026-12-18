import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { traceVersion } from './trace.mjs';
import { startupMismatch, taxiProof, taxiVersion } from './taxi-checkpoint.mjs';
import { execute } from './session.mjs';
import { journeys } from './journeys.mjs';
import { version, digest, firstDifference } from './oracle.mjs';
import { verifySession } from '../rust-replay-checkpoint.mjs';

const read = file=>JSON.parse(readFileSync(file,'utf8'));
const lines = file=>readFileSync(file,'utf8').trim().split(/\r?\n/).filter(Boolean).map(JSON.parse);
export function receipt(dir,through) {
  const result=read(join(dir,'result.json'));
  assert.equal(result.version,version);
  assert.equal(result.traceVersion,traceVersion,'need an uninterrupted reference with batch prefix evidence');
  const inputs=lines(join(dir,'commands.jsonl'));
  const effective=lines(join(dir,'effective.jsonl'));
  const batches=lines(join(dir,'batch-trace.jsonl'));
  assert(!result.config.replay,'reference must be uninterrupted');
  if(through) {
    const index=result.marks.findIndex(m=>m.name===through);
    assert(index>=0,'reference did not exercise requested boundary');
    // The restart point limits prefix accounting only. Keep the paid suffix
    // for the same strict comparisons as the uninterrupted control.
    if(result.taxiCheckpointVersion!==taxiVersion) result.marks=result.marks.slice(0,index+1);
    const last=result.marks[index];
    assert(inputs.length>=last.commands && effective.length>=last.samples && batches.length>=last.batches);
  } else {
    assert(result.completed,'need a named earlier boundary for a failed receipt');
    assert.equal(result.metrics.commands,inputs.length);
    assert.equal(result.metrics.completedSteps,effective.length);
    assert.equal(result.metrics.batches,batches.length);
  }
  assert(!result.gaps.length,'requires a complete control trace');
  return {...result,inputs,effective,batches,readBoundary(name) {
    const i=result.marks.findIndex(m=>m.name===name);
    assert(i>=0 && /^[a-z0-9-]+$/.test(name),'missing reference boundary');
    return read(join(dir,i+'-'+name+'.json'));
  }};
}

export async function pilot(config,driver,out,reference) {
  assert.equal(typeof driver.call,'function');
  assert.equal(!!config.replay,!!reference);
  return execute(config,driver,out,journeys[config.pilot],reference?receipt(reference,config.through):null);
}

// Called by the owner after normal launch, identity verification and game lock.
export async function ownedPilot(config,owner,out,reference) {
  assert(owner.confirmed && !owner.exited);
  const {ownedCommand}=owner.ownedCommand ? owner : await import('../rust-rapier-praha-smoke.mjs');
  return pilot(config,{
    call:cmd=>ownedCommand(owner,cmd),
    async shot(label,view,dir) {
      const result=await ownedCommand(owner,{op:'capture',path:resolve(dir,label+'.png')});
      assert(!result.error,result.error);
    },
  },out,reference);
}

// Common projection supplied by the two observers. Never infer a missing RNG state.
export function compareSource(ts,native) {
  for(const rows of [ts,native]) {
    assert(rows.length>=2);
    for(const [i,row] of rows.entries()) {
      assert.equal(row.version,version);
      assert.equal(row.index,i);
      assert(Number.isSafeInteger(row.tick)&&Number.isFinite(row.clock));
      assert(row.environment && row.world && row.actors && row.inputs && row.effective);
      verifySession(row.rng);
    }
  }
  return firstDifference(ts,native);
}

export function compareRuns(rows) {
  assert(rows.length>=2);
  const result={};
  for (const r of rows) {
    assert.equal(r.version,version);
    assert.deepEqual(r.conditions,rows[0].conditions,'unmatched conditions');
    assert.equal(r.config.level,rows[0].config.level);
    assert(r.initial && rows[0].initial,'missing actual initial projection');
    assert.deepEqual(r.initial,rows[0].initial,'initial world differs');
    assert(!r.config.replay);
    const key=r.config.runner;
    assert(['original','pilot'].includes(key));
    const a=result[key]??={runs:0,complete:0,setup_ms:[],runtime_ms:[],first:[],signatures:[]};
    a.runs++;
    if(r.completed) a.complete++;
    a.first.push(r.firstDivergence?.stage??null);
    if(r.completed) for(const k of ['setup_ms','runtime_ms']) {
      assert(Number.isFinite(r.metrics[k])&&r.metrics[k]>=0);
      a[k].push(r.metrics[k]);
    }
    a.signatures.push(r.marks?.length ? digest({completed:r.completed,marks:r.marks,first:r.firstDivergence??null}) : null);
  }
  assert(result.original && result.pilot);
  for(const a of Object.values(result)) {
    a.repeatable=a.signatures.length<2||a.signatures.includes(null)?null:
      new Set(a.signatures).size===1;
  }
  return result;
}

// The outer startup deadline can expire before execute creates a trial.
export function stoppedStartup(dir) {
  const get=n=>read(join(dir,n+'.json')),m=get('measurement'),outer=get('result');
  assert(m.scenario==='taxi'&&m.completedFrames===0&&outer.error,'need a stopped taxi startup');
  const observations=['bench-ready','last'].map(file=>{
    const s=get(file);
    assert.equal(s.trams.time.real_frames,0);
    return {file,tick:s.trams.time.world_steps,clock:s.progress.clock,rng:s.random_streams.session,
      difference:startupMismatch(s),issues:taxiProof('initial',s).issues};
  });
  return {qualification:false,observations,readyMs:m.readyMs,doneMs:m.doneMs,wallMs:outer.elapsed};
}

if(process.argv[1] && import.meta.url===pathToFileURL(resolve(process.argv[1])).href) {
  const [op,...paths]=process.argv.slice(2);
  if(op==='stopped-startup') {
    console.log(JSON.stringify(stoppedStartup(paths[0]),null,2));
  } else if(op==='source') {
    const d=compareSource(...paths.map(lines));
    console.log(JSON.stringify({firstDivergence:d}));
    if(d) process.exitCode=1;
  } else if(op==='compare') {
    console.log(JSON.stringify(compareRuns(paths.map(read)),null,2));
  } else if(op==='run') {
    const [manifest,adapter,out,reference]=paths;
    const config=read(manifest);
    const {withOwnedGame}=await import(pathToFileURL(resolve(adapter)).href);
    await withOwnedGame(config,owner=>ownedPilot(config,owner,resolve(out),reference));
  } else throw Error('expected run, source, compare or stopped-startup');
}
