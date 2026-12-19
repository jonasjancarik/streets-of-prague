// Read-only R1209A control failure. No replay proof or timing comparison.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {doorTime} from './door-times.mjs';
import {validate} from './session.mjs';

const build='49d987a06c0634683d9c0983f314b4ded3ef8ef3';

// Preserve replay_start_ready short-circuit order for the observed native
// revision. Do not infer frame edges or filtering from a quiet job count.
export function firstBlocked(s,target) {
  const gate=s.replay_startup;
  assert(s.native_build.commit===build&&Number.isSafeInteger(target)&&target>0&&
    gate.target===target&&Number.isSafeInteger(gate.published)&&gate.published>=0&&
    gate.ready===false,'unsupported or contradictory reload status');
  if(gate.published!==target) return 'count == target';
  assert(typeof gate.workers_busy==='boolean','missing worker status');
  if(gate.workers_busy) return '!busy';
  for(const [name,value] of [
    ['physics.ready()',s.physics?.ready],['presentation_frame_ready',s.presentation_frame_ready],
    ['input_focused',s.pointer_ui?.focused]]){
    assert(typeof value==='boolean','missing '+name);
    if(!value) return name;
  }
  return null; // Later predicates are outside this diagnostic.
}

export function focusTransition(timeline) {
  const i=timeline.findIndex(x=>x.focused===false),a=timeline[i-1],b=timeline[i];
  assert(a?.focused===true&&a.label==='step'&&b.label==='step'&&
    Number.isSafeInteger(a.tick)&&a.tick>=0&&a.tick+1===b.tick&&
    Number.isFinite(a.sec)&&Number.isFinite(b.sec)&&a.sec<=b.sec&&
    Number.isFinite(a.clock)&&Number.isFinite(b.clock)&&a.clock<b.clock,
    'missing adjacent focus transition');
  const point=({tick,sec,clock,focused})=>({tick,sec,clock,focused});
  return {lastFocused:point(a),firstUnfocused:point(b),
    laterFocusObserved:timeline.slice(i+1).some(x=>x.focused===true),cause:'unresolved'};
}

export function reloadFailure(dir){
  const read=file=>readFileSync(join(dir,file),'utf8');
  const json=name=>JSON.parse(read(name+'.json'));
  const tape=name=>read(name+'.jsonl').trimEnd().split(/\r?\n/).map(JSON.parse);
  const owner=json('owner'),r=json('trial/result'),c=json('trial/manifest'),f=r.firstDivergence;
  validate(c);
  assert.deepEqual(c,r.config);
  assert(c.level==='L2'&&c.runner==='pilot'&&c.pilot==='tram'&&c.replay===false&&c.build===build&&
    r.completed===false&&f.stage==='reload'&&f.message==='reload publication deadline'&&
    r.failure.includes(f.message),'expected R1209A failed reload control');
  const flag='--test-reload-publications',i=owner.args.indexOf(flag);
  assert(i>=0&&i===owner.args.lastIndexOf(flag),'missing or ambiguous publication target');
  const target=Number(owner.args[i+1]),marks=tape('trial/boundaries');
  assert.deepEqual(marks,r.marks);
  const saved=json('trial/'+(marks.length-1)+'-saved'),first=json('reload-first'),last=json('last');
  assert(marks.at(-1).name==='saved'&&saved.save.last_slot==='hand:2'&&
    saved.trams.time.world_steps===f.tick&&saved.native_build.commit===build,'missing save boundary');
  function gate(s){
    const h=s.replay_checkpoint;
    assert(h.epoch===saved.pause_menu.scene_epoch+1&&h.epoch===s.pause_menu.scene_epoch&&
      h.start_synchronized===false&&h.world_steps===f.tick&&s.trams.time.world_steps===f.tick&&
      s.progress.clock===saved.progress.clock&&s.progress.money===saved.progress.money&&
      s.trams.runtime.pictures.published===s.replay_startup.published,'detached reload epoch');
    const blocked=firstBlocked(s,target);
    if(blocked==='input_focused') assert(h.input_owner==='unfocused'&&s.pointer_ui.panel==='busy',
      'contradictory input ownership');
    return {epoch:h.epoch,publication:s.replay_startup,physicsReady:s.physics.ready,
      presentationReady:s.presentation_frame_ready,focused:s.pointer_ui.focused,firstBlocked:blocked};
  }
  const initialGate=gate(first),finalGate=gate(last),timeline=tape('timeline');
  const focus=focusTransition(timeline),end=timeline.at(-1);
  assert.deepEqual(end.startup,last.replay_startup);
  assert(end.label==='status'&&end.focused===last.pointer_ui.focused&&end.clock===last.progress.clock&&
    focus.firstUnfocused.clock<saved.progress.clock,'detached focus timeline');
  const commands=tape('trial/commands'),events=tape('trial/events'),rows=json('trial/door-times');
  assert.deepEqual(rows.map(x=>x.name),['before-fourth-doors','before-fifth-doors']);
  for(const [n,row] of rows.entries()){
    const k=marks.findIndex(m=>m.name===row.name),m=marks[k],s=json('trial/'+k+'-'+row.name);
    const j=m.commands,mission=s.taxi_mission.runtime;
    assert.deepEqual(row,doorTime(m,row.wall_ms,owner.started,mission.run));
    assert.deepEqual(commands[j],{tick:m.tick,cmd:{op:'tram',key:'doors'}});
    assert(mission.id==='tram'&&mission.tram_shift.served===3+n&&s.trams.time.world_steps===m.tick&&
      s.native_build.commit===build&&row.run===rows[0].run&&(!n||row.wall_ms>rows[0].wall_ms)&&
      events[j-1].tick===m.tick&&events[j].tick===m.tick&&events[j].op==='tram'&&
      events[j-1].wall_ms<=row.wall_ms&&row.wall_ms<=events[j].wall_ms&&
      events[j].wall_ms<=f.observed_ms,'unbound pre-door observation');
  }
  return {diagnosticOnly:true,level:c.level,failure:f.message,sessionTick:f.tick,focus,
    initialGate,finalGate,observedDoorMarks:rows,pairedTimings:null,
    replayVerified:false,continuationVerified:false,qualification:false};
}

if(import.meta.main){
  assert(process.argv.length===3,'usage: node tram-reload-failure.mjs control-directory');
  console.log(JSON.stringify(reloadFailure(process.argv[2]),null,2));
  process.exitCode=1;
}
