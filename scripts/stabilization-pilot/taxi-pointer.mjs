// Frozen receipt diagnostics. Keep absolute renderer revisions fatal even when deltas agree.
import assert from 'node:assert/strict';
import {existsSync,readFileSync} from 'node:fs';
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

// The native checkpoint hash includes pointer_ui, but a hidden layout has
// no revision. The renderer counter can already differ before the next panel.
export function initialHudDifference(a,b){
  for(const s of [a,b]){
    const h=s.replay_checkpoint;
    assert(h?.start_synchronized===true&&h.world_steps===0&&h.real_frames===0&&
      s.trams.time.world_steps===0&&s.trams.time.real_frames===0&&s.replay_startup?.ready===true&&
      count(s.hud?.state?.rebuilds),'missing synchronized initial HUD');
  }
  return differentField(a.hud.state,b.hud.state,'hud.state');
}

function leaveHistory(control,replay,read,gaps){
  if(![control,replay].some(d=>existsSync(join(d,'after-leave.json'))))return;
  const get=(d,n)=>read(join(d,n+'.json'));
  try{
    const live=[control,replay].map(d=>get(d,'live'));
    const hud=initialHudDifference(...live);
    const strict=existsSync(join(replay,'hud-gate.json'))&&!existsSync(join(replay,'trial/result.json'));
    if(strict){
      const gate=get(replay,'hud-gate');
      assert(hud&&same(gate.control,live[0].hud.state)&&same(gate.replay,live[1].hud.state)&&
        get(replay,'measurement').completedFrames===0&&get(replay,'result').error?.includes('pre-input HUD state mismatch'),
        'unbound pre-input HUD rejection');
    }
    const sides=[control,replay].map((dir,i)=>{
      const trial=existsSync(join(dir,'trial/result.json'));
      if(trial)assert(same(get(dir,'trial/0-initial').hud.state,live[i].hud.state),'detached initial HUD');
      const status=name=>{
        const s=get(dir,name);
        return {position:s.pointer_ui.position,owner:s.replay_checkpoint.input_owner,
          tick:s.trams.time.world_steps,consumed:s.pointer_consumed??null};
      };
      return {before:status('before-leave'),after:status('after-leave'),
        declared:trial?get(dir,'trial/manifest').pointerPreparation??null:null,
        sidecar:existsSync(join(dir,'pointer-preparation.json'))};
    });
    return {hud,strict,control:sides[0],replay:sides[1],
      preferenceOnly:!strict&&diagnoseStartup(control,replay,read).preferenceOnly};
  }catch(error){gaps.push({phase:'leave history',reason:error.message.split('\n')[0]});}
}

export function pointerHistory(control,replay,read=path=>JSON.parse(readFileSync(path,'utf8'))) {
  const observations=[],gaps=[],ownerUnavailable=[];
  let previous=null;
  const rejection=initialRejection(control,replay,read,gaps);
  const leave=leaveHistory(control,replay,read,gaps);
  const at=phases.indexOf('trial/0-initial');
  const sequence=leave||rejection?[...phases.slice(0,at),'live',
    ...phases.slice(at,leave?.strict?at:rejection?at+1:undefined)]:phases;
  for(const phase of sequence) {
    if(phase==='chosen'&&(rejection?.preferenceOnly||leave?.preferenceOnly))continue;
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
  return {diagnosticOnly:true,rejection,leave,firstDifference,firstPointer:first(o=>o.exact),
    firstUIBeyondRevision:first(o=>o.ui),firstOwnerDifference:first(o=>o.owner),
    changedDeltas:observations.filter(o=>o.change==='changed-delta').map(o=>o.phase),
    ownerUnavailable,gaps,observations};
}

// The wallet monitor begins its gameplay tape only on the first ready status.
// Require a separate ordered receipt for setup inputs on the same elapsed clock.
export const leaveProtocol='start-leave-v1';
export function verifyStartLeave({prep,started,readyMs,doneMs,labels,commands,trial,commandCount,start,setup,ready,initial}){
  assert(Number.isSafeInteger(started)&&started>0&&prep?.ownerStarted===started,'foreign Start preparation');
  const {before,after,inputs}=prep;
  const position=before.pointer_ui.position;
  assert(position===null||Array.isArray(position)&&position.length===2&&position.every(Number.isFinite),
    'missing incoming pointer');
  const activate={op:'start_screen',action:'activate'};
  assert.deepEqual(inputs.map(x=>x.cmd),[{op:'pointer',kind:'leave'},activate,activate],
    'expected one unconditional Start leave and two activations');
  let prior=-1;
  for(const {at} of inputs){
    assert(Number.isFinite(at)&&at>=0&&at>prior&&at<readyMs,'late or reordered Start input');
    prior=at;
  }
  // The timeline knows only operation names. Bind the typed monitor tape
  // to the session's pre-command ticks before granting any prefix credit.
  assert(Number.isFinite(readyMs)&&Number.isFinite(doneMs)&&doneMs>=readyMs&&
    count(commandCount)&&commands.length===commandCount&&trial.length===commandCount,
    'missing Start command coverage');
  const epoch=initial.pause_menu.scene_epoch;
  assert(count(epoch)&&epoch>0,'missing initial epoch');
  for(const [i,x] of commands.entries()){
    const tick=i?commands[i-1].tick:0;
    assert(Number.isFinite(x.at)&&x.at>=readyMs&&x.at<=doneMs&&(!i||x.at>commands[i-1].at)&&
      x.epoch===epoch&&count(x.tick)&&count(x.frames)&&x.cmd.op!=='pointer'&&x.cmd.op!=='start_screen'&&
      trial[i].tick===tick&&same(x.cmd,trial[i].cmd),'different Start command at '+i);
    if(!i&&x.cmd.op==='view')assert(x.tick===0&&x.frames===0,'view detached from frame zero');
  }
  // Timeline omits command arguments. It can corroborate order, never kind.
  assert.deepEqual(labels.filter(x=>x!=='status'&&x!=='capture'),
    [...inputs,...commands].map(x=>x.cmd.op),'different recorded Start history');
  assert(labels.indexOf('pointer')<labels.indexOf('capture'),'late Start leave');
  for(const s of [before,after,start,setup,ready,initial]){
    const p=s.pointer_ui,t=s.trams.time,h=s.replay_checkpoint;
    assert(!s.error&&p.focused===true&&p.pressed===false&&t.world_steps===0&&t.real_frames===0&&
      t.pending===null,'unsettled preparation');
    const menu=s!==ready&&s!==initial;
    assert(s.start_screen.open===menu&&p.panel===(menu?'start':'none'),'wrong Start panel');
    if(menu)assert(s.start_screen.phase==='choosing'&&s.start_screen.selected==='go','wrong Start selection');
    if(s!==start&&s!==setup){
      assert(h?.input_owner===(menu?'start':'scripted')&&s.gamepad.using===false&&
        h.pending_input===false&&h.world_steps===0&&h.real_frames===0&&
        h.epoch===epoch&&epoch===s.pause_menu.scene_epoch,'unowned Start preparation');
      if(menu)assert(h.start_synchronized===false,'leave after initial lock');
    }
    if(s!==before)assert(p.position===null,'pointer changed after leave');
  }
  assert(after.pointer_consumed===true&&initial.replay_checkpoint.start_synchronized===true&&
    initial.replay_startup?.ready===true,'unconfirmed preparation or initial lock');
  assert.deepEqual(ready.pointer_ui,initial.pointer_ui,'pointer changed between ready and lock');
  assert(count(initial.hud?.state?.rebuilds),'missing synchronized initial HUD');
  return {hud:initial.hud.state,before:before.pointer_ui,after:after.pointer_ui,start:start.pointer_ui,
    setup:setup.pointer_ui,initial:initial.pointer_ui};
}

export function startLeaveEvidence(dir,config,owner){
  const read=n=>JSON.parse(readFileSync(join(dir,n+'.json'),'utf8'));
  const tape=n=>readFileSync(join(dir,n+'.jsonl'),'utf8').trim().split(/\r?\n/).filter(Boolean).map(JSON.parse);
  const declared=config.pointerPreparation;
  const recorded=existsSync(join(dir,'pointer-preparation.json'));
  if(declared===undefined&&!recorded){
    if(owner?.args?.includes('--test-wallet-trace'))
      assert(!tape('timeline').some(x=>x.label==='pointer'),'undeclared pointer input');
    return null;
  }
  assert(declared===leaveProtocol&&recorded,'missing or undeclared Start preparation');
  const {readyMs,doneMs}=read('measurement');
  return verifyStartLeave({prep:read('pointer-preparation'),started:owner.started,
    readyMs,doneMs,commandCount:read('trial/result').metrics.commands,
    trial:existsSync(join(dir,'trial/commands.jsonl'))?tape('trial/commands'):[],
    labels:tape('timeline').map(x=>x.label),
    commands:existsSync(join(dir,'actual-commands.jsonl'))?tape('actual-commands'):[],
    start:read('start'),setup:read('setup'),ready:read('bench-ready'),initial:read('trial/0-initial')});
}

export function compareStartLeave(control,replay){
  if(control===null&&replay===null)return null;
  assert(control&&replay,'one-sided Start preparation');
  assert(control.hud&&same(control.hud,replay.hud),'different synchronized initial HUD');
  for(const k of new Set([...Object.keys(control.before),...Object.keys(replay.before)]))
    if(k!=='position')assert(same(control.before[k],replay.before[k]),'different incoming pointer '+k);
  for(const k of ['after','start','setup','initial'])
    assert(same(control[k],replay[k]),'different pointer after preparation at '+k);
  // Preserve the actual incoming pointer on each side, including any pre-input difference.
  return {protocol:leaveProtocol,controlBefore:control.before,replayBefore:replay.before,
    firstIncomingDifference:differentField(control.before,replay.before,'pointer_ui')};
}

if(import.meta.main) {
  assert.equal(process.argv.length,4,'usage: node taxi-pointer.mjs control-directory replay-directory');
  const r=pointerHistory(...process.argv.slice(2));
  console.log(JSON.stringify(r,null,2));
  if(r.rejection||r.firstDifference||r.gaps.length) process.exitCode=1;
}
