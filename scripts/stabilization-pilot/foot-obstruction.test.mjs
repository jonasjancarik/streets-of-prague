import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {auditObstruction,recoveryStudy} from './foot-obstruction.mjs';

const root=process.env.SOP_R1195A;
const pair=['footatomiccontrol-1797644749960','footatomicreplay-1797644857442'];
const receipt=name=>readFileSync(join(root,pair[0],name),'utf8');

test('both R1195A failures have a different query but no contact proof for t163',{skip:!root},()=>{
  const results=pair.map(name=>auditObstruction(join(root,name)));
  assert.deepEqual(results[0],results[1]);
  const r=results[0];
  assert(!r.candidate&&!r.qualified&&r.clearance==='unknown');
  assert.match(r.reason,/preceding settled Step/);
  assert.deepEqual(r.alternative.retainedTarget,[-4470.07,1246.51]);
  assert.deepEqual(r.alternative.firstTarget,[-4496.956601047202,1270.4587135792167]);
});

// Synthetic prior reply for negative controls only. Never used by auditObstruction.
function fixture() {
  const way=JSON.parse(receipt('trial/routes.jsonl')).route;
  const current=JSON.parse(receipt('junction-164.json')),previous=structuredClone(current);
  const row=receipt('axes.jsonl').trim().split('\n').map(JSON.parse).find(x=>x.tick===163);
  delete previous.walk_route;
  delete previous.replay_walk_query;
  previous.game.walker=row.walk;
  previous.satnav=row.satnav;
  previous.batch.post_tick_foot_probes=row.ground;
  previous.crowd.person_contacts.sequence=163;
  previous.progress.clock-=1/60;
  previous.physics.scene.steps=163;
  for(const time of [previous.trams.time,previous.trams.runtime,previous.replay_checkpoint])
    time.world_steps=time.real_frames=163;
  previous.random_streams.session=row.session;
  previous.replay_checkpoint.session_draws=row.session.draws;
  previous.batch.controls_draws_state[0].splice(1,2,row.session.draws,row.session.state);
  return {current,previous,way,index:1,attempts:0};
}

test('two corroborating stationary steps allow a single study without clearance or credit',{skip:!root},()=>{
  const f=fixture(),before=structuredClone(f),result=recoveryStudy(f);
  assert(result.candidate,result.reason);
  assert.deepEqual(f,before);
  assert(!result.qualified&&result.clearance==='unknown');
});

test('missing, stale, moving, airborne, contacted and pending observations reject',{skip:!root},()=>{
  const f=fixture();
  for(const change of [
    s=>delete s.batch.post_tick_foot_probes,
    s=>s.batch.post_tick_foot_probes.x.point[0]+=.001,
    s=>s.batch.post_tick_foot_probes.x.cell_doorstep[4]=[0,false],
    s=>s.batch.post_tick_foot_probes.y.cell_doorstep[1]=[255,false],
    s=>s.batch.post_tick_foot_probes.x.fence=true,
    s=>s.batch.post_tick_foot_probes.from[0]-=.1,
    s=>s.game.walker.z=.1,s=>s.game.walker.perch=.1,s=>s.game.walker.animation.name='jump',
    s=>s.game.walker.down=1,s=>s.game.walker_support.level=1,
    s=>s.crowd.person_contacts.receipt.hits++,s=>s.crowd.person_contacts.sequence--,
    s=>s.crowd.person_contacts.mutation_records.push({PlayerPush:{}}),
    s=>s.crowd.person_contacts.mutation_records_truncated=true,
    s=>s.physics.r2.pending_contacts=true,s=>s.replay_checkpoint.pending_input=true,
    s=>s.batch.completed=0,s=>s.satnav.goal.point[0]++,s=>s.satnav.plans++,
    s=>s.batch.controls_draws_state[0][0].throttle=0
  ]) for(const key of ['current','previous']) {
    const bad=structuredClone(f);change(bad[key]);
    assert(!recoveryStudy(bad).candidate,key+' '+change);
  }
});

test('no repeat, detached, missing, nearest-only or unchanged route',{skip:!root},()=>{
  const f=fixture();
  for(const change of [
    x=>x.attempts++,x=>delete x.current.walk_route,x=>x.current.replay_walk_query.world_steps--,
    x=>x.current.walk_route.revision--,x=>x.current.walk_route.from.x++,
    x=>x.current.walk_route.goal.y++,x=>x.current.walk_route.start_access=false,
    x=>x.current.walk_route.nearest_path=true,x=>x.current.walk_route.reached=false,
    x=>x.previous.progress.clock--,
    x=>{x.way.points=structuredClone(x.current.walk_route.points);x.previous.satnav.points=x.current.satnav.points=x.way.points.length;},
    x=>x.way.points[x.index]=x.current.walk_route.points[0]
  ]) {
    const bad=structuredClone(f);change(bad);
    assert(!recoveryStudy(bad).candidate,String(change));
  }
});
