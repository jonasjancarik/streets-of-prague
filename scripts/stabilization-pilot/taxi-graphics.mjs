// Offline R1191A taxi observations only. Never infer a tier between observations.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {differentField} from './taxi-checkpoint.mjs';

// ce295e034 src/graphics.ts presets, and sop-app persistence VIEW_DISTANCE_CHIPS.
const radius={lowest:250,low:300,medium:400,high:400,ultra:500};
const chips=[250,300,400,500,700,1000];
const stages=[
  'start','setup','bench-ready','boundary','common-ready','live','trial/0-initial',
  'foot-state','foot','firm-state','firm','bench-called','called-state','called','trial/1-called',
  'bench-kerb','bench-approach','kerb-state','kerb','trial/2-kerb','trial/3-before-boarding',
  'approach-state','approach','bench-seated','seated-state','seated','trial/4-seated',
  'bench-choice','choice-state','choice','trial/5-destination'
];
const finish=['bench-terminal','bench-exit','exit-state','exit','trial/6-exit','bench-walk',
  'walk-state','walk','trial/7-end'];
const count=n=>Number.isSafeInteger(n)&&n>=0;

export function graphicsObservation(s,stage) {
  const {stored,view,automatic,source_inputs:inputs,street_distance:street,manual_preset:manual}=s.settings.graphics;
  const mode=stored.choice,tier=inputs.tier,metres=inputs.view;
  assert((mode==='auto'||mode==='ultra')&&mode===view.choice&&stored.custom===null,'unsupported or inconsistent mode');
  // The chooser has a configured choice but the automatic policy is not yet running.
  const chooser=stage==='start'||stage==='setup';
  assert.equal(automatic.enabled,mode==='auto'&&!chooser,'automatic policy disagrees');
  assert(Object.hasOwn(radius,tier)&&tier===stored.tier&&tier===automatic.accepted&&
    tier===view.auto_tier&&(mode==='auto'||mode===tier),'missing or inconsistent effective tier');
  assert(metres===radius[tier]&&metres===street.accepted&&metres===street.stream?.current?.distance&&
    count(view.street_distance)&&metres===chips[view.street_distance],'missing or inconsistent effective radius');
  assert([automatic.pending,automatic.retiring_old_frames,manual.pending,street.pending]
    .every(x=>typeof x==='boolean'),'missing graphics transition evidence');
  const {world_steps:tick,real_frames:frame}=s.trams.time;
  assert(count(tick)&&count(frame),'missing observation time');
  return {stage,tick,frame,mode,tier,metres,retiring:automatic.retiring_old_frames,
    pending:automatic.pending||manual.pending||street.pending};
}

export function graphicsHistory(dir,read=path=>JSON.parse(readFileSync(path,'utf8'))) {
  const load=name=>read(join(dir,name+'.json'));
  const manifest=load('trial/manifest'),result=load('trial/result');
  assert(manifest.pilot==='taxi'&&manifest.level==='L2'&&typeof manifest.replay==='boolean'&&typeof result.completed==='boolean');
  const observations=[],gaps=[],changes=[],transitions=[];
  const phases=[...stages,...(result.completed?finish:['trial/failed-state']),'last'];
  let prior=null;
  for(const phase of phases) {
    try {
      const row=graphicsObservation(load(phase),phase);
      if(prior) {
        assert(row.tick>=prior.tick&&row.frame>=prior.frame,'time regressed');
        if(['mode','tier','metres'].some(k=>row[k]!==prior[k])) changes.push({from:prior,to:row});
      }
      if(row.pending||row.retiring) transitions.push(phase);
      observations.push(row);
      prior=row;
    } catch(error) {
      gaps.push({phase,reason:error.message});
      prior=null;
    }
  }
  const mode=observations[0]?.mode;
  if(observations.some(o=>o.mode!==mode)) gaps.push({reason:'configured mode changed'});
  const declared=manifest.environment?.match(/graphics=(\w+)/)?.[1];
  if(declared&&declared!==mode) gaps.push({reason:'mode contradicts manifest'});
  return {mode,replay:manifest.replay,completed:result.completed,observations,changes,transitions,gaps};
}

export function compareGraphics(control,replay) {
  const issues=[],matched=[];
  if(!control.mode||control.mode!==replay.mode)
    return {observedStagesEquivalent:false,issues:['different or missing configured mode']};
  if(control.replay!==false||replay.replay!==true) issues.push('need uninterrupted control and replay');
  if(control.gaps.length||replay.gaps.length) issues.push('incomplete graphics evidence');
  if(control.transitions.length||replay.transitions.length) issues.push('unsettled graphics transition');
  const index=h=>new Map(h.observations.map(o=>[o.stage,o]));
  const a=index(control),b=index(replay);
  const missing=[],unaligned=[],mismatches=[];
  for(const stage of new Set([...a.keys(),...b.keys()])) {
    const left=a.get(stage),right=b.get(stage);
    if(!left||!right) {missing.push({stage,absent:left?'replay':'control'});continue;}
    if(left.tick!==right.tick||left.frame!==right.frame) {unaligned.push(stage);continue;}
    const diff=differentField(left,right);
    if(diff) mismatches.push({stage,diff});
    else matched.push(stage);
  }
  if(missing.length||unaligned.length||!matched.length) issues.push('missing corresponding observations');
  if(mismatches.length) issues.push('different observed graphics');
  if(!control.completed||!replay.completed) issues.push('incomplete journey');
  return {observedStagesEquivalent:!issues.length,issues,matched,missing,unaligned,mismatches};
}

if(import.meta.main) {
  assert([3,4].includes(process.argv.length),'usage: node taxi-graphics.mjs control-directory [same-mode-replay-directory]');
  const control=graphicsHistory(process.argv[2]);
  const replay=process.argv[3]?graphicsHistory(process.argv[3]):null;
  const comparison=replay?compareGraphics(control,replay):null;
  console.log(JSON.stringify({diagnosticOnly:true,control,replay,comparison},null,2));
  if(!comparison?.observedStagesEquivalent) process.exitCode=1;
}
