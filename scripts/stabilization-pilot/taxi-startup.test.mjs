import test from 'node:test';
import assert from 'node:assert/strict';
import {basename,join} from 'node:path';
import {readFileSync} from 'node:fs';
import {tileChanges,diagnoseStartup} from './taxi-startup.mjs';

const a={tile:[1,2],generation:1},b={tile:[-2,4],generation:2};
const swapped=[{...a,generation:2},{...b,generation:1}];
test('distinguish reordered rows, swapped assignments, changed generations and different tiles',()=>{
  assert.equal(tileChanges([a,b],[b,a]).kind,'row-permutation');
  assert.equal(tileChanges([a,b],swapped).kind,'generation-permutation');
  const replaced=tileChanges([a],[{...a,generation:3}]);
  assert.equal(replaced.kind,'generation-set-change');
  assert.deepEqual(replaced.changes,[{generation:1,control:a.tile,replay:null},
    {generation:3,control:null,replay:a.tile}]);
  const extra={tile:[3,3],generation:2};
  const changed=tileChanges([a,b],[a,extra]);
  assert.equal(changed.kind,'coverage-change');
  assert.deepEqual(changed.missing,[b]);
  assert.deepEqual(changed.extra,[extra]);
  for(const rows of [null,[],[a,{...a,generation:3}],[a,{...b,generation:1}],
    [{...a,tile:[1]}],[{...a,generation:0}],[{...a,generation:1.5}]])
    assert.throws(()=>tileChanges(rows,[a]));
});

function snapshot() {
  return {detailed_avatar:{body:'test'},trams:{time:{world_steps:0,real_frames:0}},
    streaming:{wanted:2,collision_ready:2,fine_ready:2,coarse_ready:2,required_missing:0,pending_jobs:0,failed:0},
    physics:{preparing:false,io:{upgrade:{pending:null,preparing:false,wait:null}},
      pending_conversion_pin_bytes:0,pending_cook_construction_reservation_bytes:0,
      pending_prior_scene_reservation_bytes:0,pending_source_pin_bytes:0},
    navigation:{ready_tiles:2,tiles:[a,b],revision:2,pending_tiles:0,failed_tiles:0},
    replay_startup:{published:1024,target:1024,ready:true,workers_busy:false}};
}

test('reconvergence keeps earlier divergence and incomplete evidence remains explicit',()=>{
  const read=path=>{
    const s=snapshot();
    if(path.startsWith('replay')&&basename(path)==='chosen.json') s.navigation.tiles=swapped;
    return s;
  };
  const report=diagnoseStartup('control','replay',read);
  assert.equal(report.firstTileDifference,'chosen');
  assert.equal(report.observations.at(-1).differs,false);
  assert.deepEqual(report.gaps,[]);
  for(const change of [()=>{throw Error('missing snapshot')},s=>delete s.navigation,
    s=>s.navigation.tiles=[a,a],s=>s.streaming.pending_jobs=1,
    s=>delete s.physics.pending_conversion_pin_bytes]) {
    const bad=diagnoseStartup('control','replay',path=>{
      const s=read(path);
      if(path.startsWith('replay')&&basename(path)==='0-initial.json') change(s);
      return s;
    });
    assert.equal(bad.gaps.length,1);
    assert.equal(bad.gaps[0].side,'replay');
    assert.equal(bad.gaps[0].phase,'trial/0-initial');
    assert.equal(bad.firstTileDifference,'chosen');
  }
});

const root=process.env.SOP_R1190A;
test('R1190A Platnerska generation swaps predate the pending replacement',{skip:!root},()=>{
  const r=diagnoseStartup(join(root,'platcharcontrol-1797632563234'),join(root,'platcharreplay-1797632842522'));
  assert.deepEqual(r.gaps,[]);
  assert.equal(r.firstObservedDifference,'start');
  assert.equal(r.firstTileDifference,'chosen');
  assert.deepEqual(r.noTileMap,['start','setup']);
  const [start,chosen,,bench]=r.observations;
  assert.deepEqual([start.control.counts.collision,start.replay.counts.collision],[22,24]);
  assert.notEqual(start.control.body,start.replay.body);
  assert.equal(chosen.control.body,chosen.replay.body);
  for(const o of r.observations.filter(o=>o.tiles)) {
    assert.equal(o.tiles.kind,'generation-permutation');
    assert.equal(o.tiles.rowOrderChanged,false);
    assert.deepEqual(o.tiles.changes,[
      {generation:74,control:[55,67],replay:[56,61]},
      {generation:73,control:[56,61],replay:[55,67]},
      {generation:75,control:[57,61],replay:[57,67]},
      {generation:76,control:[57,67],replay:[57,61]}]);
  }
  for(const side of ['control','replay']) {
    assert.equal(chosen[side].work.replacement,null);
    assert.equal(bench[side].pending,true);
    assert.deepEqual(bench[side].work.replacement.next,{tile:[54,64],generation:78});
    assert.equal(r.observations.at(-1)[side].pending,false);
  }
});

test('a missing picker snapshot alone never establishes a preference profile',()=>{
  const report=diagnoseStartup('control','replay',path=>{
    if(basename(path)==='chosen.json') throw Object.assign(Error('no picker'),{code:'ENOENT'});
    return snapshot();
  });
  assert.equal(report.preferenceOnly,false);
  assert.deepEqual(report.gaps.map(g=>g.phase),['chosen','chosen']);
});

const batch=process.env.SOP_R1192A;
const frozen=name=>join(batch,name);
const control='platultracontrol-1797635539454',bad='platultrareplay-1797635986173',
  good='platultrareplay-1797636080062';
const read=path=>JSON.parse(readFileSync(path,'utf8'));

test('R1192A fixed Ultra initial streaming digest and retained cook accounting',{skip:!batch},()=>{
  const r=diagnoseStartup(frozen(control),frozen(bad));
  assert.equal(r.preferenceOnly,true);
  assert.deepEqual(r.gaps,[]);
  assert.equal(r.firstSynchronizedDifference,'boundary');
  const initial=r.observations.at(-1);
  assert.equal(initial.phase,'trial/0-initial');
  assert.deepEqual(initial.streamingChanges,{cpu_bytes:{control:3367163943,replay:3319954668}});
  assert.deepEqual(initial.accountingChanges,{
    cache:{control:3367163943,replay:3319954668},chargedCPU:{control:3367163943,replay:3319954668},
    headroom:{control:5093795801,replay:5141005076},retained_cooks:{control:23,replay:22},
    retained_cook_bytes:{control:1197819003,replay:1150609728}});
  assert.equal(initial.tiles.kind,'identical');
  assert.notEqual(initial.control.streamingDigest,initial.replay.streamingDigest);
});

test('R1192A synchronized replay matches through paid exit while setup differences stay visible',{skip:!batch},()=>{
  const r=diagnoseStartup(frozen(control),frozen(good));
  assert.deepEqual(r.gaps,[]);
  assert.equal(r.preferenceOnly,true);
  assert.equal(r.firstObservedDifference,'setup');
  assert.equal(r.firstSynchronizedDifference,null);
  assert.deepEqual(r.observations.at(-1).streamingChanges,{});
  const result=read(join(frozen(good),'trial/result.json'));
  assert(result.completed&&result.prefixCheckedThrough==='before-boarding'&&result.continuationCheckedThrough==='end');
  assert.equal(result.receipt.paid,50);
  for(const name of ['commands','batch-trace','effective','boundaries']) {
    const tape=dir=>readFileSync(join(frozen(dir),'trial',name+'.jsonl'));
    const a=tape(control),b=tape(good);
    assert(a.length&&a.equals(b),name+' differs');
  }
});

test('R1192A missing or conflicting preference, character and accounting evidence fails closed',{skip:!batch},()=>{
  for(const [file,change] of [
    ['initial-preference.json',()=>{throw Error('missing preference');}],
    ['initial-preference.json',s=>s.sha='0'.repeat(64)],
    ['manifest.json',s=>s.profile='fresh'],
    ['measurement.json',s=>s.initialFiles.push('save.json')],
    ['start.json',s=>delete s.start_screen.character.chosen],
    ['setup.json',s=>s.detailed_avatar.body='male-adult-01'],
    ['0-initial.json',s=>s.start_screen.character.settled=false],
    ['0-initial.json',s=>delete s.physics.io.idle_cook_reservation_bytes],
    ['result.json',s=>s.marks[0].groups.streaming='0'.repeat(64)]
  ]) {
    const r=diagnoseStartup(frozen(control),frozen(good),path=>{
      const s=read(path);
      if(path.includes(good)&&basename(path)===file) change(s);
      return s;
    });
    assert(r.gaps.some(g=>g.side==='replay'),file);
  }
});
