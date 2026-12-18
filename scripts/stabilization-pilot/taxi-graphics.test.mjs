import test from 'node:test';
import assert from 'node:assert/strict';
import {basename,join} from 'node:path';
import {graphicsHistory,compareGraphics} from './taxi-graphics.mjs';

function snapshot(stage,mode='auto',tier='ultra') {
  const view=tier==='ultra'?500:400;
  return {trams:{time:{world_steps:0,real_frames:0}},settings:{graphics:{
    stored:{choice:mode,tier,custom:null},source_inputs:{tier,view},
    automatic:{accepted:tier,enabled:mode==='auto'&&!['start','setup'].includes(stage),
      pending:false,retiring_old_frames:false},
    manual_preset:{pending:false},view:{choice:mode,auto_tier:tier,street_distance:view===500?3:2},
    street_distance:{pending:false,accepted:view,stream:{current:{distance:view}}}
  }}};
}
function synthetic(replay,change=()=>{},mode='auto') {
  return graphicsHistory('synthetic',path=>{
    const phase=basename(path,'.json');
    if(phase==='manifest') return {pilot:'taxi',level:'L2',replay,environment:'graphics='+mode};
    if(phase==='result') return {completed:true};
    const s=snapshot(phase,mode);
    return change(phase,s.settings.graphics)??s;
  });
}
test('observed equivalence requires same configured mode and consistent tier and radius',()=>{
  const control=synthetic(false);
  assert(compareGraphics(control,synthetic(true)).observedStagesEquivalent);
  assert(!compareGraphics(control,synthetic(true,undefined,'ultra')).observedStagesEquivalent);
  assert(!compareGraphics(control,control).observedStagesEquivalent);
  for(const mutate of [
    g=>{delete g.source_inputs.view;},g=>{g.view.choice='ultra';},
    g=>{g.automatic.accepted='high';},g=>{g.street_distance.stream.current.distance=400;},
    g=>{delete g.stored.tier;},g=>{throw Error('missing snapshot');}
  ]) {
    const replay=synthetic(true,(phase,g)=>{if(phase==='3-before-boarding') mutate(g);});
    assert.equal(replay.gaps[0].phase,'trial/3-before-boarding');
    assert(!compareGraphics(control,replay).observedStagesEquivalent);
  }
});

test('same final tier cannot erase an earlier difference, even with equal radii',()=>{
  const run=(replay,tier)=>synthetic(replay,phase=>{
    if(phase==='5-destination') return snapshot(phase,'auto',tier);
  });
  const control=run(false,'high'),replay=run(true,'medium');
  const r=compareGraphics(control,replay);
  assert.equal(replay.changes.length,2);
  assert.equal(r.observedStagesEquivalent,false);
  assert.equal(r.mismatches[0].stage,'trial/5-destination');
  assert.equal(r.mismatches[0].diff.field,'tier');
  assert(r.matched.includes('last'));
  assert(compareGraphics(control,run(true,'high')).observedStagesEquivalent);
});

const root=process.env.SOP_R1191A;
test('R1191A Auto failure has no corresponding control sample at t1740',{skip:!root},()=>{
  const control=graphicsHistory(join(root,'platprefcontrol-1797633840085'));
  const replay=graphicsHistory(join(root,'platprefreplay-1797634102722'));
  assert.deepEqual(control.gaps,[]);
  assert.deepEqual(replay.gaps,[]);
  const r=compareGraphics(control,replay);
  assert.equal(r.observedStagesEquivalent,false);
  assert.deepEqual(r.mismatches,[]);
  assert(r.matched.includes('trial/3-before-boarding'));
  assert.equal(r.matched.at(-1),'trial/5-destination');
  assert(r.missing.some(o=>o.stage==='trial/failed-state'&&o.absent==='control'));
  assert.deepEqual(r.unaligned,['last']);
  const {from,to}=replay.changes.at(-1);
  assert.deepEqual([from.tick,from.tier,from.metres],[1710,'ultra',500]);
  assert.deepEqual([to.tick,to.tier,to.metres,to.retiring],[1740,'high',400,true]);
  assert.equal(control.changes.at(-1).to.tick,4492);
  assert.equal(control.changes.at(-1).to.tier,'medium');
});
test('R1191A fixed Ultra is a separate incomplete baseline',{skip:!root},()=>{
  const fixed=graphicsHistory(join(root,'platultracontrol-1797634308770'));
  assert.deepEqual(fixed.gaps,[]);
  assert.equal(fixed.mode,'ultra');
  assert.equal(fixed.completed,false);
  assert.deepEqual(fixed.changes,[]);
  assert(fixed.observations.every(o=>o.tier==='ultra'&&o.metres===500));
});
