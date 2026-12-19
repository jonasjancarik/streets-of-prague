// Frozen receipt diagnostics. Keep absolute renderer revisions fatal even when deltas agree.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';
import {boundary} from './oracle.mjs';
import {diagnoseStartup} from './taxi-startup.mjs';
import {differentField,taxiProof} from './taxi-checkpoint.mjs';

const phases=[
  'start','chosen','setup','bench-ready','boundary','common-ready','trial/0-initial',
  'foot-state','foot','firm-state','firm','bench-called','called-state','called','trial/1-called',
  'bench-kerb','bench-approach','kerb-state','kerb','trial/2-kerb','trial/3-before-boarding',
  'approach-state','approach','bench-seated','seated-state','seated','trial/4-seated'
];
const captures=new Set(['start','setup','foot','firm','called','kerb','approach','seated']);
const count=x=>Number.isSafeInteger(x)&&x>=0;
const rect=r=>Array.isArray(r)&&r.length===4&&r.every(Number.isFinite);

function observation(s,phase) {
  const pointer=s.pointer_ui, hud=s.hud.state, t=s.trams.time, r=s.replay_checkpoint;
  const {layout,panel,rows,position,focused,pressed}=pointer;
  assert(count(t.real_frames)&&count(t.world_steps)&&count(hud.rebuilds),'missing frame or HUD counter');
  assert(typeof panel==='string'&&typeof focused==='boolean'&&typeof pressed==='boolean'&&
    (position===null||typeof position==='object'&&position!==undefined)&&
    Array.isArray(rows)&&rows.every(row=>rect(row.rect)&&Array.isArray(row.shortcuts)&&
      row.shortcuts.every(hit=>rect(hit.rect)&&typeof hit.key==='string')),'missing pointer or hit geometry');
  if(layout===null) assert(panel==='none'&&rows.length===0,'missing active layout');
  else {
    assert(count(layout?.revision)&&count(layout.width)&&count(layout.height)&&
      Array.isArray(layout.columns)&&count(layout.rows)&&rows.length,'missing layout geometry');
    // sop-render/src/hud.rs uses the renderer rebuild count for HudLayout.revision.
    assert.equal(layout.revision,hud.rebuilds,'stale pointer layout');
  }
  let owner=null;
  if(r!==undefined||!captures.has(phase)) {
    assert(typeof r?.input_owner==='string'&&r.input_owner.length&&
      typeof r.pending_input==='boolean'&&typeof s.gamepad?.using==='boolean'&&
      r.world_steps===t.world_steps&&r.real_frames===t.real_frames,'missing or stale input owner');
    owner={input:r.input_owner,pending:r.pending_input,pad:s.gamepad.using};
  }
  return {frame:t.real_frames,tick:t.world_steps,rebuilds:hud.rebuilds,revision:layout?.revision??null,
    panel,position,focused,pressed,hits:rows.length,owner,publication:s.replay_startup};
}

// This projection isolates *additional* differences. Exact pointer comparison remains independent.
function withoutCounters(s) {
  const {rebuilds,...hud}=s.hud.state;
  const {layout,...pointer}=s.pointer_ui;
  if(layout===null) return {hud,pointer:{...pointer,layout}};
  const {revision,...geometry}=layout;
  return {hud,pointer:{...pointer,layout:geometry}};
}

// A zero-input rejection cannot supply later booking phases. Keep this
// diagnosis independent of the successful replay verifier.
function initialRejection(control,replay,read,gaps){
  const load=(dir,name)=>read(join(dir,name+'.json'));
  let result;
  try {result=load(replay,'trial/result');}
  catch(error){if(error.code!=='ENOENT')gaps.push({phase:'trial/result',reason:error.message});return;}
  if(result?.firstDivergence?.stage!=='initial')return;
  try {
    assert(result.config.replay===true&&result.completed===false&&result.journeyExercised===false&&
      result.firstDivergence.tick===0&&result.metrics.commands===0&&result.metrics.batches===0&&
      result.metrics.completedSteps===0&&result.marks.length===1,'contradictory zero-input rejection');
    const baseline=load(control,'trial/result');
    assert(baseline.config.replay===false&&baseline.completed,'missing uninterrupted control');
    const raw=[];
    const pair=[control,replay].map((dir,i)=>{
      const s=load(dir,'trial/0-initial'),m=(i?result:baseline).marks[0];
      raw.push(s);
      const cp=boundary('initial',s,[],[]),proof=taxiProof('initial',s);
      assert(!proof.issues.length&&m.name==='initial'&&m.tick===0&&cp.tick===0&&
        m.commands===0&&m.samples===0&&m.batches===0&&m.inputs===cp.inputs&&m.effective===cp.effective&&
        m.clock===s.progress.clock&&m.draws===s.random_streams.session.draws&&
        same(m.groups,{...cp.groups,...proof.groups}),'unbound initial checkpoint');
      return {groups:m.groups,pointer:s.pointer_ui,rng:s.random_streams.session,owner:s.replay_checkpoint};
    });
    const [a,b]=pair;
    const changes=(x,y)=>[...new Set([...Object.keys(x),...Object.keys(y)])].filter(k=>!same(x[k],y[k]));
    const startup=diagnoseStartup(control,replay,read);
    gaps.push(...startup.gaps);
    return {tick:0,commands:0,preferenceOnly:startup.preferenceOnly,changedGroups:changes(a.groups,b.groups),
      changedRawSections:changes(...raw),changedPointerFields:changes(a.pointer,b.pointer),control:a,replay:b,
      eventSource:'unobserved before first capture',qualification:false};
  } catch(error){gaps.push({phase:'initial rejection',reason:error.message.split('\n')[0]});}
}

export function pointerHistory(control,replay,read=path=>JSON.parse(readFileSync(path,'utf8'))) {
  const observations=[],gaps=[],ownerUnavailable=[];
  let previous=null;
  const rejection=initialRejection(control,replay,read,gaps);
  const sequence=rejection?[...phases.slice(0,phases.indexOf('trial/0-initial')),'live','trial/0-initial']:phases;
  for(const phase of sequence) {
    if(phase==='chosen'&&rejection?.preferenceOnly)continue;
    const pair=[control,replay].map((dir,i)=>{
      try {
        const s=read(join(dir,phase+'.json'));
        return {s,view:observation(s,phase)};
      } catch(error) {
        gaps.push({phase,side:i?'replay':'control',reason:error.message});
        return null;
      }
    });
    const [a,b]=pair;
    if(!a||!b) {previous=null;continue;}
    const left=a.view,right=b.view;
    if(!left.owner||!right.owner) ownerUnavailable.push(phase);
    const offset=right.rebuilds-left.rebuilds;
    const deltas=previous?[left.rebuilds-previous.control.rebuilds,right.rebuilds-previous.replay.rebuilds]:null;
    const exact=differentField(a.s.pointer_ui,b.s.pointer_ui,'pointer_ui');
    const ui=differentField(withoutCounters(a.s),withoutCounters(b.s));
    const owner=differentField(left.owner,right.owner,'owner');
    const timing=differentField([left.frame,left.tick],[right.frame,right.tick],'frameAndTick');
    const change=!deltas?'first-observation':deltas[0]!==deltas[1]?'changed-delta':
      offset===0?'equal':'constant-offset';
    previous={phase,control:left,replay:right,offset,deltas,change,exact,ui,owner,timing};
    observations.push(previous);
  }
  const first=predicate=>observations.find(predicate)?.phase??null;
  const firstDifference=first(o=>o.offset||o.exact||o.ui||o.owner||o.timing);
  return {diagnosticOnly:true,rejection,firstDifference,firstPointer:first(o=>o.exact),
    firstUIBeyondRevision:first(o=>o.ui),firstOwnerDifference:first(o=>o.owner),
    changedDeltas:observations.filter(o=>o.change==='changed-delta').map(o=>o.phase),
    ownerUnavailable,gaps,observations};
}

if(import.meta.main) {
  assert.equal(process.argv.length,4,'usage: node taxi-pointer.mjs control-directory replay-directory');
  const r=pointerHistory(...process.argv.slice(2));
  console.log(JSON.stringify(r,null,2));
  if(r.rejection||r.firstDifference||r.gaps.length) process.exitCode=1;
}
