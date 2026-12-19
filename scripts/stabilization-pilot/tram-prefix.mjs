// Offline L2 evidence only. A matching prefix says nothing about the next
// command, the continuation, a direct restore or a successful journey.
import assert from 'node:assert/strict';
import {readFileSync,realpathSync} from 'node:fs';
import {join} from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';
import {boundary} from './oracle.mjs';
import {conditions,initialProjection,validate} from './session.mjs';
import {distinctFootLaunches} from './foot-checkpoint.mjs';
import {startupMismatch} from './taxi-checkpoint.mjs';
import {diagnoseTram,tramProof} from './tram-checkpoint.mjs';

const fourth='before-fourth-doors',fifth='before-fifth-doors';
const order=['initial','arrival','before-takeover','driver','tram-shift-source-offer',
  'tram-shift-stop-1','tram-shift-stop-2','tram-shift-stop-3',fourth,'tram-shift-stop-4',fifth];
const read=path=>readFileSync(path,'utf8');
const json=(dir,name)=>JSON.parse(read(join(dir,name+'.json')));
const tape=(dir,name)=>read(join(dir,name+'.jsonl')).trimEnd().split(/\r?\n/);
const args=owner=>owner.args.map((x,i)=>['--save-dir','--test-port'].includes(owner.args[i-1])?'[private]':x);

// diagnoseTram authenticates the uninterrupted tapes, including each held
// attempt, source action, effective control and RNG state. Require the exact
// same rows up to this mark. Do not parse a potentially broken suffix.
export function matchPrefixTapes(mark,reference,actual) {
  const {commands,batches,samples}=mark;
  assert([commands,batches,samples].every(n=>Number.isSafeInteger(n)&&n>0)&&
    commands>=batches&&batches>=samples,'invalid prefix counts');
  for(const [name,count] of [['commands',commands],['batch-trace',batches],
    ['effective',samples],['source',samples+1]]){
    const a=reference(name),b=actual(name);
    for(let i=0;i<count;i++){
      assert(a[i]&&b[i],'missing '+name+' row '+i);
      if(a[i]!==b[i]) assert(same(JSON.parse(a[i]),JSON.parse(b[i])),'different '+name+' row '+i);
    }
  }
}

export function matchTramSnapshot(m,a,s) {
  // Equality alone can repeat the same lost focus or missing owner. These
  // are point observations only, never evidence of focus between marks.
  for(const [role,state] of [['control',a],['replay',s]]){
    const h=state.replay_checkpoint;
    assert(h?.version===1&&h.start_synchronized===true&&h.epoch===state.pause_menu.scene_epoch&&
      h.world_steps===m.worldSteps&&h.real_frames===m.realFrames&&h.session_draws===m.draws&&
      h.input_owner==='scripted'&&h.pending_input===false&&state.pointer_ui?.focused===true&&
      state.pointer_ui.pressed===false&&state.gamepad?.using===false&&
      state.start_screen?.open===false&&state.game.paused===false,
      role+' input ownership unproven at '+m.name+' tick '+m.tick);
  }
  // Input and effective hashes already match the audited control via the
  // tapes. Recompute the native groups independently from the raw state.
  const cp=boundary(m.name,s,[],[]);
  assert(cp.tick===m.tick&&same(cp.groups,m.groups)&&s.trams.time.world_steps===m.worldSteps&&
    s.trams.time.real_frames===m.realFrames&&s.progress.clock===m.clock&&
    s.random_streams.session.draws===m.draws,'detached state at '+m.name);
  assert(/^[a-f0-9]{64}$/.test(s.replay_checkpoint?.draw_order_sha256)&&
    same(s.replay_checkpoint,a.replay_checkpoint),'different replay checkpoint at '+m.name);
  if(m.name==='initial') assert(startupMismatch(s)===null&&same(s.replay_startup,a.replay_startup)&&
    s.native_build.commit===a.native_build.commit,'different startup');
  if(m.name==='arrival') assert.equal(s.trams.boardable,a.trams.boardable,'different T15');
  if(['before-takeover',fourth,fifth].includes(m.name))
    assert(same(tramProof(s),tramProof(a)),'different settled scene at '+m.name);
}

export function tramPrefix(control,trial) {
  const report={diagnosticOnly:true,method:'known-start input replay',verified:[],longest:null,
    inputOwnershipScope:'recorded boundaries only',
    continuationVerified:false,qualification:false};
  try {
    assert.notEqual(realpathSync(control),realpathSync(trial),'same trial');
    const left=json(control,'../owner'),right=json(trial,'../owner');
    distinctFootLaunches(left,right);
    assert(same(args(left),args(right)),'different launch arguments');
    const outer=json(control,'../result'),a=json(control,'result'),b=json(trial,'result');
    assert(outer.exit?.code===0&&outer.exit.signal==null&&!outer.error&&outer.waterSeen===false&&
      !a.firstDivergence&&a.config.replay===false,'invalid uninterrupted control');
    assert(b.completed===false&&b.failure&&b.firstDivergence&&b.config.replay===true&&
      (!b.method||b.method===report.method),'expected failed input replay');
    report.failure={stage:b.firstDivergence.stage,tick:b.firstDivergence.tick};
    validate(b.config);
    assert(b.config.level==='L2'&&b.config.runner==='pilot'&&same(b.config,json(trial,'manifest'))&&
      same(a.conditions,conditions(a.config))&&same(a.conditions,b.conditions)&&same(b.conditions,conditions(b.config))&&
      a.initial&&same(a.initial,b.initial)&&a.version===b.version&&a.traceVersion===b.traceVersion&&
      Array.isArray(b.gaps),'different manifest, initial state or trace contract');
    const {checks,failures}=diagnoseTram(control);
    report.controlIssues=failures.map(x=>x.name);
    // Historical controls can lack a later marker or reload synchronization.
    // Require independently verified uninterrupted gameplay and persistence.
    for(const k of ['manifest','frames','end-count','takeover','payout','persistence','restored-values'])
      assert(checks[k],'invalid control '+k);
    const flag='--test-startup-publications',index=left.args.indexOf(flag);
    assert(index>=0&&left.args.lastIndexOf(flag)===index&&
      Number(left.args[index+1])===json(control,'0-initial').replay_startup.target,'different startup target');
    const marks=tape(trial,'boundaries');
    for(const [i,name] of order.entries()){
      const m=a.marks[i];
      assert(m?.name===name&&checks['snapshot/'+name],'missing or invalid control '+name);
      assert(marks[i]&&same(JSON.parse(marks[i]),m)&&same(b.marks[i],m),'missing or different replay '+name);
      const file=i+'-'+name,expected=json(control,file),actual=json(trial,file);
      if(!i) assert(same(initialProjection(expected),a.initial)&&same(initialProjection(actual),b.initial),
        'detached initial projection');
      matchTramSnapshot(m,expected,actual);
      if(name!==fourth&&name!==fifth) continue;
      assert(checks[name],'unverified control '+name);
      assert(b.metrics.commands>=m.commands&&b.metrics.batches>=m.batches&&
        b.metrics.completedSteps>=m.samples,'incomplete replay counters');
      const first=b.firstDivergence;
      assert(b.gaps.every(g=>Number.isSafeInteger(g.before)&&g.before>=m.tick)&&
        (first.batch===undefined||Number.isSafeInteger(first.batch)&&first.batch>=m.batches)&&
        (first.index===undefined||Number.isSafeInteger(first.index)&&first.index>=m.samples)&&
        (first.stage==='reload'||Number.isSafeInteger(first.tick)&&first.tick>=m.tick),
        'reported divergence or trace gap inside '+name);
      matchPrefixTapes(m,key=>tape(control,key),key=>tape(trial,key));
      report.verified.push({name,tick:m.tick,commands:m.commands,batches:m.batches,frames:m.samples,
        ...checks[name]});
      report.longest=name;
    }
  } catch(error) {
    report.blocker=error.message.split('\n')[0].slice(0,200);
  }
  return report;
}

if(import.meta.main){
  assert(process.argv.length===4,'usage: node tram-prefix.mjs control/trial failed-replay/trial');
  console.log(JSON.stringify(tramPrefix(...process.argv.slice(2)),null,2));
  process.exitCode=1; // The replay failed even if both pre-door prefixes match.
}
