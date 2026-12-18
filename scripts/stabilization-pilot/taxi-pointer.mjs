// Frozen R1191A evidence only. Keep absolute renderer revisions fatal even when deltas agree.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {differentField} from './taxi-checkpoint.mjs';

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
    panel,position,focused,pressed,hits:rows.length,owner};
}

// This projection isolates *additional* differences. Exact pointer comparison remains independent.
function withoutCounters(s) {
  const {rebuilds,...hud}=s.hud.state;
  const {layout,...pointer}=s.pointer_ui;
  if(layout===null) return {hud,pointer:{...pointer,layout}};
  const {revision,...geometry}=layout;
  return {hud,pointer:{...pointer,layout:geometry}};
}

export function pointerHistory(control,replay,read=path=>JSON.parse(readFileSync(path,'utf8'))) {
  const observations=[],gaps=[],ownerUnavailable=[];
  let previous=null;
  for(const phase of phases) {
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
  return {diagnosticOnly:true,firstDifference,firstPointer:first(o=>o.exact),
    firstUIBeyondRevision:first(o=>o.ui),firstOwnerDifference:first(o=>o.owner),
    changedDeltas:observations.filter(o=>o.change==='changed-delta').map(o=>o.phase),
    ownerUnavailable,gaps,observations};
}

if(import.meta.main) {
  assert.equal(process.argv.length,4,'usage: node taxi-pointer.mjs control-directory replay-directory');
  const r=pointerHistory(...process.argv.slice(2));
  console.log(JSON.stringify(r,null,2));
  if(r.firstDifference||r.gaps.length) process.exitCode=1;
}
