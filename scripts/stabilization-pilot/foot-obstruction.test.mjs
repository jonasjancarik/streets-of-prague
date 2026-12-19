import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {auditObstruction,recoveryStudy,walkGround,decideRecovery,verifyRecoveryTape,auditRecovery,reselectionFailures,walkingStop,auditCourier} from './foot-obstruction.mjs';

const root=process.env.SOP_R1195A;
const pair=['footatomiccontrol-1797644749960','footatomicreplay-1797644857442'];
const receipt=name=>readFileSync(join(root,pair[0],name),'utf8');

test('both R1195A failures have a different query but no contact proof for t163',{skip:!root},()=>{
  const results=pair.map(name=>auditObstruction(join(root,name)));
  assert.deepEqual(results[0],results[1]);
  const r=results[0];
  assert(!r.candidate&&!r.qualified&&r.clearance==='unknown');
  assert.equal(r.ground.start.status,'absent');
  assert.equal(r.ground.fresh.status,'absent');
  assert.equal(r.obstruction.stationary,243);
  assert.match(r.reason,/preceding settled Step/);
  assert.deepEqual(r.alternative.retainedTarget,[-4470.07,1246.51]);
  assert.deepEqual(r.alternative.firstTarget,[-4496.956601047202,1270.4587135792167]);
});

// Synthetic ordered Access samples. No historical receipt is modified.
function addGround(s) {
  const {from,points,start_gap:d}=s.walk_route;
  const {x,y,level}=from,z=s.game.walker_support.gz;
  const dx=points[0][0]-x,dy=points[0][1]-y,steps=Math.ceil(d/.4);
  const origin={level:[x,y,level,z]};
  const probes=[origin,origin,{level:[x+.2,y,level,z]},{cell:[x+.2,y,level,z,255,true]},origin];
  for(let i=1;i<=steps;i++) {
    const a=x+dx*i/steps,b=y+dy*i/steps;
    probes.push({level:[a,b,level,z]});
    for(const delta of [0,.25,-.25]) probes.push({cell:[a-delta*dy/d,b+delta*dx/d,level,z,0,false]});
    probes.push({fence:[a,b,0,z,false]});
  }
  s.walk_ground={probes,omitted:0};
  s.walk_route.world_queries=10+steps*9;
}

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
  const initial=JSON.parse(receipt('trial/2-courier-pilot-actual-walking-way.json'));
  addGround(initial);
  addGround(current);
  way.world_queries=initial.walk_route.world_queries;
  return {initial,current,previous,way,index:1,attempts:0};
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

test('query roles bind the origin and separate failed candidate cells from subsequent fences',{skip:!root},()=>{
  const {initial,current}=fixture();
  for(const [s,role] of [[initial,'initial'],[current,'inline']]) {
    const g=walkGround(s,role);
    assert(g.complete&&g.finishObserved);
    assert.deepEqual(g.firstBlocked,{index:3,position:s.walk_ground.probes[3].cell.slice(0,2),
      level:0,height:s.game.walker_support.gz,value:255,doorstep:true,fence:null});
    assert.equal(g.firstFence.result,false);
    assert.equal(g.firstBlockingFence,null);
    assert.equal(g.clearance,'unknown');
    assert.equal(g.edge,null);
  }
  assert.throws(()=>walkGround(current,'initial'));
  assert.throws(()=>walkGround(initial,'inline'));
  current.walk_ground=initial.walk_ground;
  assert.throws(()=>walkGround(current,'inline'),/origin/);
});

test('missing support, failed fence, stale response, omissions and malformed cells stay ineligible',{skip:!root},()=>{
  const f=fixture();
  for(const change of [
    s=>delete s.walk_ground,s=>s.walk_ground.probes.pop(),s=>s.walk_ground.probes[0].level[3]=null,
    s=>s.walk_ground.probes[3].cell[4]=0,s=>s.walk_ground.probes[3].cell[5]=1,
    s=>s.walk_ground.probes[3].cell[2]=.5,s=>s.walk_ground.probes[3].cell[4]=256,
    s=>s.walk_ground.probes[3]={unknown:[]},s=>s.walk_ground.probes[3].terrain=[0,0,0],
    s=>s.walk_ground.omitted=1,s=>s.walk_ground.omitted=-1,s=>s.walk_route.world_queries++,
    s=>s.walk_ground.probes.at(-1).fence[4]=true,s=>s.walk_ground.probes[9].fence[4]=null,
    s=>s.walk_ground.probes[7].cell[0]++,s=>s.walk_ground.probes[6].cell[3]++,s=>s.walk_ground.probes[0].level[0]++
  ]) {
    const v=structuredClone(f);change(v.current);
    assert(!recoveryStudy(v).candidate,String(change));
  }
  const s=f.current;
  s.walk_ground.probes[9].fence[4]=null;
  assert.equal(walkGround(s,'inline').firstUnknown.tag,'fence');
  s.walk_ground.probes[9].fence[4]=true;
  assert.equal(walkGround(s,'inline').firstBlockingFence.index,9);
  s.walk_ground.probes.splice(4,0,{unready:[1,2]},{unloaded:[1,2,true]},{terrain:[1,2,null]});
  s.walk_route.world_queries+=2;
  const g=walkGround(s,'inline');
  assert.equal(g.unknown,3);
  assert(!g.complete);
  while(s.walk_ground.probes.length<1024) {
    s.walk_ground.probes.push({terrain:[1,2,3]});
    s.walk_route.world_queries++;
  }
  s.walk_ground.omitted=4;
  s.walk_route.world_queries+=6;
  const truncated=walkGround(s,'inline');
  assert.equal(truncated.omitted,4);
  assert.equal(truncated.firstBlocked.index,3);
  assert(!truncated.complete&&!recoveryStudy(f).candidate);
  s.walk_ground.probes.push({terrain:[1,2,3]});
  assert.throws(()=>walkGround(s,'inline'));
});

test('complete query probes never replace either frame contact ledger',{skip:!root},()=>{
  const f=fixture();
  for(const key of ['current','previous']) for(const change of [
    c=>delete c.receipt,c=>delete c.mutation_records,c=>delete c.mutation_records_truncated,
    c=>c.mutation_records_truncated=true,c=>c.events.push('PlayerPush')
  ]) {
    const bad=structuredClone(f);change(bad[key].crowd.person_contacts);
    assert(!recoveryStudy(bad).candidate);
  }
});

const groundRoot=process.env.SOP_R1198A;
const eligible=()=>join(groundRoot,'footgroundreplay-1797649385810');
const denied=()=>join(groundRoot,'footgroundcontrol-1797649179902');
function groundTape(dir) {
  const read=n=>readFileSync(join(dir,n),'utf8');
  const json=n=>JSON.parse(read(n+'.json'));
  const rows=n=>read('trial/'+n+'.jsonl').trimEnd().split('\n').map(s=>JSON.parse(s));
  const evidence={initial:json('trial/2-courier-pilot-actual-walking-way'),current:json('junction-164'),
    previous:dir===eligible()?json('junction-163'):undefined,way:rows('routes')[0].route,index:1};
  return {evidence,commands:rows('commands'),batches:rows('batch-trace'),effective:rows('effective'),
    samples:rows('source')};
}

test('R1198A decision consumes both eligibility and denial, with no second attempt',{skip:!groundRoot},()=>{
  for(const dir of [eligible(),denied()]) {
    const {evidence}=groundTape(dir),before=structuredClone(evidence);
    const original=auditObstruction(dir),decision=decideRecovery(evidence,[]);
    assert.deepEqual(evidence,before);
    assert.equal(original.obstruction.finalTick,405);
    assert.equal(original.qualified,false);
    assert.equal(decision.eligible,dir===eligible());
    assert.equal(original.candidate,decision.eligible);
    assert(decision.consumed);
    assert.throws(()=>decideRecovery(evidence,[decision]),/consumed/);
    if(decision.eligible) {
      assert.deepEqual(decision.target,[-4496.956601047202,1270.4587135792167]);
      assert.equal(decision.targetIndex,0);
      assert.equal(decision.yaw,-1.5717981861043193);
      assert.equal(decision.heading,-2.9539341716613787);
      assert.deepEqual(decision.input,{throttle:.8,run:true});
    } else assert.match(decision.reason,/preceding/);
  }
  assert(!auditRecovery(eligible(),denied()).recovered);
  assert(!auditRecovery(eligible(),eligible()).recovered);
});

test('one synthetic west turn verifies only the continuation prefix, never arrival',{skip:!groundRoot},()=>{
  const base=groundTape(eligible()),decision=decideRecovery(base.evidence,[]);
  assert.throws(()=>verifyRecoveryTape(base,base,[decision]),/heading/);
  const study=structuredClone(base);
  const last=study.batches.findIndex(b=>b.worldSteps===165&&b.completed===1);
  study.batches.length=last+1;
  study.commands.length=study.batches[last].command+1;
  study.effective.length=165;
  study.samples.length=166;
  study.commands.at(-2).cmd.yaw=decision.yaw;
  study.samples[165].inputs[0].cmd.yaw=decision.yaw;
  study.samples[165].actors.walker[2]=decision.heading;
  const proof=verifyRecoveryTape(base,study,[decision]);
  assert.equal(proof.matchedThrough,164);
  assert.equal(proof.continuedThrough,165);
  assert(!proof.recovered&&!proof.qualified);
  for(const history of [[],[decision,decision],[{...decision,targetIndex:1}],[{...decision,eligible:false}]])
    assert.throws(()=>verifyRecoveryTape(base,study,history));
  for(const change of [
    x=>x.samples[164].actors.walker[0]++,x=>x.effective[150].rng.state++,
    x=>x.commands[2].cmd.op='teleport',x=>x.batches.find(b=>!b.completed).reason='other',
    x=>x.evidence.previous.satnav.plans++,x=>x.evidence.current.batch.post_tick_foot_probes.x.fence=true,
    x=>x.evidence.current.game.walker.h++,x=>x.evidence.current.satnav.goal.point[0]++,
    x=>x.commands.at(-1).cmd.input.run=false,x=>x.commands.at(-1).cmd.op='place',
    x=>x.samples[165].inputs[0].cmd.yaw++,x=>x.effective[164].controls.throttle=0,
    x=>x.samples[165].world.goal[0]++,x=>x.samples[165].actors.walker[0]++,x=>x.samples[165].actors.walker[2]++,
    x=>x.commands.push(x.commands.at(-2))
  ]) {
    const bad=structuredClone(study);change(bad);
    assert.throws(()=>verifyRecoveryTape(base,bad,[decision]),undefined,String(change));
  }
});

const rejected=()=>[254589,328130,402030,618891].map(x=>join(groundRoot,'andelreselect-1797650'+x));

test('four L1 startup rejections retain failed wall costs and unassigned cook identity',{skip:!groundRoot},()=>{
  const r=reselectionFailures(eligible(),rejected());
  assert.equal(r.level,'L1');
  assert.equal(r.reference.level,'L2');
  assert(!r.qualified&&r.diagnosticOnly&&r.journeysExercised===0);
  assert.equal(r.cause,'unresolved');
  assert.equal(r.cookIdentities,null);
  assert.equal(r.reference.bytes.cpu,2947169976);
  assert.equal(r.reference.bytes.retained_cooks,17);
  assert.deepEqual(r.attempts.map(a=>a.delta.cpu),[-82768635,-36802490,-36802490,-36802490]);
  assert.deepEqual(r.attempts.map(a=>a.delta.retained_cooks),[-2,-1,-1,-1]);
  assert.deepEqual(r.attempts.map(a=>a.bench.published),[7,10,6,7]);
  assert.deepEqual(r.attempts.map(a=>a.timing.gatedStatusMs),[64777,64369,64146,64181]);
  assert.deepEqual(r.attempts.map(a=>a.timing.totalMs),[65995.7648,65600.9676,65281.418999999994,65342.74080000001]);
  assert.equal(r.failedWallMs,262220.8922);
  for(const a of r.attempts) {
    assert.equal(a.difference.field,'streaming.cpu_bytes');
    assert.deepEqual(a.changedStreaming,['cpu_bytes']);
    assert.equal(a.residualCPU,0);
    assert.equal(a.delta.chargedCPU,a.delta.cpu);
    assert.equal(a.delta.retained_cook_bytes,a.delta.cpu);
    assert.equal(a.delta.headroom,-a.delta.cpu);
    for(const k of ['gpu','externalGPU','chargedGPU','reservation','shape','metadata','captured','direct',
      'idle','optional','owner','aggregateOwner','pendingConversion','pendingCook','pendingPrior','pendingSource'])
      assert.equal(a.delta[k],0,k);
  }
});

test('reject detached failures, missing owner evidence, duplicate costs and changed conditions',{skip:!groundRoot},()=>{
  const dir=rejected()[1];
  assert.throws(()=>reselectionFailures(eligible(),[dir,dir]),/profile|launch/);
  for(const [file,mutate] of [
    ['study',x=>x.level='L2'],['study',x=>x.ref='wrong'],['owner',x=>delete x.digest],
    ['owner',x=>x.args.push('--other')],['match-0-initial',x=>x.d.actual++],
    ['measurement',x=>x.completedFrames++],['measurement',x=>x.elapsed=x.readyMs],
    ['last',x=>x.wall_time_ms++],['last',x=>x.physics.io.cpu_admission.charged_now[0]++],
    ['last',x=>delete x.physics.pending_source_pin_bytes],['last',x=>x.random_streams.session.state++],
    ['result',x=>x.error=null]
  ]) {
    const read=path=>{
      const raw=readFileSync(path,'utf8');
      if(path!==join(dir,file+'.json')) return raw;
      const v=JSON.parse(raw);mutate(v);return JSON.stringify(v);
    };
    assert.throws(()=>reselectionFailures(eligible(),[dir],read),undefined,String(mutate));
  }
});

test('helper combined budget distinguishes deadline, step cap and separate stall assertion',()=>{
  const bounded='bounded ordinary walking approach exhausted';
  assert.equal(walkingStop(bounded,2327,7200,122914),'120 s walking deadline');
  assert.equal(walkingStop(bounded,7200,7200,119999),'step limit');
  assert.equal(walkingStop(bounded,7200,7200,120000),'step limit reached, deadline also possible');
  assert.equal(walkingStop('actual walking route is obstructed',405,7200,120000),'helper no-progress assertion');
  assert.equal(walkingStop('other',405,7200,120000),'other walking failure');
  assert.throws(()=>walkingStop(bounded,2327,7200,119999));
  assert.throws(()=>walkingStop(bounded,2327,7200,null));
});

test('one consumed warmwest continuation ran out of wall time while moving, without arrival',
  {skip:!groundRoot},()=>{
    const r=auditRecovery(join(groundRoot,'warmcontrol-1797651386905'),join(groundRoot,'warmwest-1797651491056'));
    assert.equal(r.reason,'120 s walking deadline');
    assert(r.exhausted&&r.decision.consumed&&r.attempts===1&&!r.recovered&&!r.qualified);
    assert.equal(r.original,'obstructed without arrival');
    assert.equal(r.matchedThrough,164);
    assert.equal(r.continuedThrough,2327);
    const {progress:p,holds:h,limits:l,timingMs:t}=r;
    assert.deepEqual([l.helperWallMs,l.steps,l.maxSteps],[122914,2327,7200]);
    assert(Math.abs(l.simulationSeconds-2327/60)<1e-8);
    assert.deepEqual([p.firstMove,p.lastMove.tick,p.stationaryTail,p.arrivals],[165,2327,0,0]);
    assert.deepEqual([p.lastBatch.from,p.lastBatch.to],[2267,2327]);
    assert(p.lastBatch.metres>5.68&&p.lastMove.metres>.099);
    assert.equal(p.directMetres,61.84290676326594);
    assert.equal(p.liveLineMetres,67.98105976223037);
    assert.deepEqual(h.replay.reasons,{preparing:10});
    assert.deepEqual(h.continuation.reasons,{preparing:7,ground:10});
    assert.deepEqual([h.replay.count,h.continuation.count],[10,17]);
    assert(Math.abs(h.continuation.untilNextEventMs-4030.4978)<1e-6);
    assert.deepEqual([t.wrapperSetup,t.total,t.telemetryCost],[61911,186531.0286,null]);
    assert(Math.abs(t.sessionToMatchedStep-10041.7367)<1e-6);
    assert(Math.abs(t.matchedStepToRejection-113406.5548)<1e-6);
    assert(t.lastBatchStartSinceWalk<120000&&t.lastStepSinceWalk>120000);
    assert.equal(t.controlTotal,86192.0401);
    assert.equal(t.controlAndStudy,t.controlTotal+t.total);
  });

const courierRoot=process.env.SOP_R1201A;
const failedCourier='delivery-1797654013545',successfulCourier='mirujob-1797654269820';
function delivery(name,file,mutate){
  const dir=join(courierRoot,name);
  return auditCourier(dir,path=>{
    const raw=readFileSync(path,'utf8');
    if(!file||path!==join(dir,file))return raw;
    if(file.endsWith('.jsonl'))return mutate(raw.trim().split('\n').map(JSON.parse)).map(x=>JSON.stringify(x)).join('\n');
    const copy=JSON.parse(raw);
    mutate(copy);
    return JSON.stringify(copy);
  });
}
const walkSummary='courier-recipient-walk-summary.json';
test('R1201A job stall has no witnessed player contact or manual pin recovery',{skip:!courierRoot},()=>{
  const r=delivery(failedCourier);
  assert.deepEqual([r.level,r.qualified,r.senderDone,r.tick,r.steps,r.revision,r.waypoint],['L1',false,230,936,706,40,3]);
  assert.deepEqual([r.lastDifferent,r.firstFinalPosition,r.position],[652,664,[-4490.755143020577,1342.534983008901]]);
  assert.equal(r.outcome,'grounded stall at final sample');
  assert.equal(r.turn,null);
  assert.equal(r.contacts,'final city ledger quiet');
  assert.equal(r.axisProbes,'absent');
  assert(r.closestSampledCivilianPush>118&&r.distance>47&&r.near===false);
  assert.equal(r.cause,'unresolved pending evidence');
  const stale=delivery(failedCourier,walkSummary,s=>s.crowd.person_contacts.sequence--);
  assert.equal(stale.contacts,'unproven');
  const contact=delivery(failedCourier,walkSummary,s=>s.crowd.person_contacts.receipt.hits++);
  assert.equal(contact.contacts,'city contact or incomplete ledger');
  assert.equal(contact.playerContact,'unproven across stall');
  assert.equal(delivery(failedCourier,walkSummary,s=>s.game.walker.down=1).outcome,'stall, ground unproven');
});
test('courier rejects a changed spot, manual pin, wrong path, control or missing sender exchange',{skip:!courierRoot},()=>{
  assert.throws(()=>delivery(failedCourier,walkSummary,s=>s.taxi_mission.runtime.handoff.target[0]++),/changed job target/);
  assert.throws(()=>delivery(failedCourier,walkSummary,s=>s.satnav.goal=s.satnav.target.point),/manual pin/);
  assert.throws(()=>delivery(failedCourier,'path2.json',p=>p.points[2][0]++),/changed path/);
  assert.throws(()=>delivery(failedCourier,walkSummary,s=>delete s.courier_walk.last_control.input));
  assert.throws(()=>delivery(failedCourier,'timeline.jsonl',rows=>rows.filter(x=>x.label!=='interact')),/ordinary interaction/);
});
test('Míru courier needs actual near interaction, matching release and counter increment',{skip:!courierRoot},()=>{
  const r=delivery(successfulCourier);
  assert.deepEqual([r.outcome,r.senderDone,r.tick,r.recipientDone,r.moneyDelta,r.qualified],
    ['recipient exchanged',168,1048,1050,167,false]);
  assert(r.distance>2.5&&r.distance<2.8);
  assert.throws(()=>delivery(successfulCourier,walkSummary,s=>s.taxi_mission.runtime.handoff.near=false),/range or actor/);
  assert.throws(()=>delivery(successfulCourier,'timeline.jsonl',rows=>rows.filter(x=>x.label!=='interact'||x.tick!==1048)),/recipient interaction/);
  assert.throws(()=>delivery(successfulCourier,'recipient-done.json',s=>s.taxi_mission.runtime.handoff_owner.last_release.person.slot++),/wrong released actor/);
  assert.throws(()=>delivery(successfulCourier,'after.json',s=>s.taxi_mission.runtime.progress.courier_done--));
});

// Synthetic Step shapes pinned to the two real timeline endpoints. No
// intermediate hit time, actor contact or wall is claimed for the real run.
function courierWindow(){
  const dir=join(courierRoot,failedCourier);
  const end=JSON.parse(readFileSync(join(dir,walkSummary),'utf8'));
  const timeline=readFileSync(join(dir,'timeline.jsonl'),'utf8').trim().split('\n').map(JSON.parse);
  const a=timeline.find(x=>x.tick===652),b=timeline.find(x=>x.tick===664);
  const control=end.courier_walk.controls.find(x=>x.steps===446);
  const [vx,vy]=control.velocity;
  const probe=(point,hit)=>({point,fence:false,cell_doorstep:Array.from({length:5},(_,k)=>
    hit&&k===3?[255,true]:[0,false])});
  let previous=a.position;
  return Array.from({length:13},(_,i)=>{
    const tick=a.tick+i;
    const pos=i?[previous[0]+(i<=4?vx/60:0),previous[1]+(i<=2?vy/60:0)]:previous;
    const from=i?previous:[pos[0]-vx/60,pos[1]-vy/60];
    previous=pos;
    const {game,physics,crowd,taxi_mission}=end;
    const runtime={...taxi_mission.runtime,me:pos};
    const poses=crowd.state.poses.filter(p=>p.id.slot===runtime.handoff.person.slot);
    const ledger={...crowd.person_contacts,sequence:tick};
    const draws=100+i,state=300+i;
    return {pause_menu:end.pause_menu,navigation:end.navigation,detailed_avatar:end.detailed_avatar,
      gamepad:end.gamepad,ground_ready:true,random_streams:{session:{draws,state}},
      satnav:end.satnav,taxi_mission:{runtime},progress:{clock:i===12?b.clock:a.clock+i/60},
      game:{...game,walker:{...game.walker,x:pos[0],y:pos[1],vx,vy,h:control.heading}},
      physics:{...physics,scene:{...physics.scene,steps:tick}},
      trams:{epoch:end.trams.epoch,hold:null,time:{world_steps:tick,real_frames:tick,pending:null}},
      crowd:{sequence:tick,state:{mission:crowd.state.mission,poses},person_contacts:ledger},
      batch:{requested:1,completed:1,dt:1/60,reason:'complete',
        controls_draws_state:[[{aim:null,cap:null,handbrake:false,jump:false,run:true,steer:0,strafe:false,throttle:1},draws,state]],
        post_tick_foot_probes:{from,to:pos,level:0,height:game.walker_support.gz,
          x:probe([from[0]+vx/60,from[1]],i>4),y:probe([pos[0],from[1]+vy/60],i>2)}}};
  });
}
function inspectWindow(change=()=>{}){
  const frames=courierWindow();
  change(frames);
  return auditCourier(join(courierRoot,failedCourier),undefined,frames);
}
test('courier probes distinguish sliding, both blocked and an unknown collision owner',{skip:!courierRoot},()=>{
  assert.equal(delivery(failedCourier).contactWindow,null);
  const r=inspectWindow(f=>f[5].crowd.person_contacts.receipt={updated:true,hits:1,held:0});
  assert.deepEqual(r.contactWindow,{anchor:652,through:664,firstBlocked:{tick:655,axes:['y']},
    firstBoth:657,lastMoved:656,cityActivity:1,signature:'post-step +Y doorstep',
    collisionOwner:'unproven',causality:'unproven',source:'external steps, no same-run axis tape'});
  assert.equal(r.qualified,false);
  assert.equal(r.cause,'unresolved pending evidence');
});
test('courier window rejects sparse, stale, competing, detached and contradictory evidence',{skip:!courierRoot},()=>{
  for(const change of [
    f=>delete f[0].batch.post_tick_foot_probes,f=>f[0].batch.post_tick_foot_probes.y.cell_doorstep[3]=[255,true],
    f=>f[5].game.walker.vx++,f=>f.splice(3,1),f=>f[3]=f[2],f=>f[3].physics.r2.pending_contacts=true,
    f=>f[3].taxi_mission.runtime.me=[0,0],f=>f[3].gamepad.using=true,
    f=>f[3].batch.controls_draws_state[0][0].throttle=.8,f=>f[4].batch.controls_draws_state[0][1]++,
    f=>f[3].crowd.person_contacts.sequence--,f=>f[3].crowd.person_contacts.mutation_records_truncated=true,
    f=>delete f[3].batch.post_tick_foot_probes,f=>f[3].batch.post_tick_foot_probes.from=[0,0],
    f=>f[3].batch.post_tick_foot_probes.y.point[0]=f[2].game.walker.x,
    f=>f[3].batch.post_tick_foot_probes.y.cell_doorstep[3]=[0,false],
    f=>f[3].batch.post_tick_foot_probes.x.cell_doorstep[3]=[255,true],
    f=>f[3].batch.post_tick_foot_probes.x.cell_doorstep[0]=null,
    f=>f[4].batch.post_tick_foot_probes.y.fence=true
  ])assert.throws(()=>inspectWindow(change),undefined,String(change));
});
test('near flag and interaction cannot override a down or replaced recipient',{skip:!courierRoot},()=>{
  for(const change of [p=>p.state='down',p=>p.id.generation++,p=>p.x++])
    assert.throws(()=>delivery(successfulCourier,'recipient.json',s=>
      change(s.crowd.state.poses.find(p=>p.id.slot===s.taxi_mission.runtime.handoff.person.slot))),/job actor/);
});

const parcelDir=process.env.SOP_R1202A&&join(process.env.SOP_R1202A,'parcelaxis-1797655799388');
test('R1202A dense movement bracket sits within the 13 settled steps and excludes the next hold',{skip:!parcelDir},()=>{
  const frames=Array.from({length:13},(_,i)=>JSON.parse(readFileSync(join(parcelDir,'settled-'+(652+i)+'.json'),'utf8')));
  const r=auditCourier(parcelDir,undefined,frames);
  assert.deepEqual([r.lastDifferent,r.firstFinalPosition,r.revision,r.qualified],[655,656,40,false]);
  assert.deepEqual(r.contactWindow,{anchor:652,through:664,firstBlocked:{tick:655,axes:['y']},
    firstBoth:657,lastMoved:656,cityActivity:0,signature:'post-step +Y doorstep',
    collisionOwner:'unproven',causality:'unproven',source:'settled steps and parcel-axis',followingHolds:1});
  assert.deepEqual(r.turn,{orbitTick:627,previousGap:.6665228130306725,gap:.541522813030757,
    priorHeading:1.7438877114861107,firstStep:628,heading:2.72735410202259,radius:.55,
    start:609,through:655,steps:47,firstInput:{throttle:1,run:true},revision:40,routeRecord:3,
    refreshObserved:false,decision:'consistent with helper 2 to 3, index inferred between sparse controls'});
  assert.deepEqual(auditCourier(parcelDir),r);
  assert.throws(()=>auditCourier(parcelDir,undefined,frames.slice(3,5)),/incomplete settled/);
  frames[0].pause_menu.scene_epoch++;
  assert.throws(()=>auditCourier(parcelDir,undefined,frames),/differs from settled-652/);
});
function changeTape(file,change){
  return auditCourier(parcelDir,path=>{
    const raw=readFileSync(path,'utf8');
    if(path!==join(parcelDir,file))return raw;
    if(file.endsWith('.jsonl')){
      const rows=raw.trim().split('\n').map(JSON.parse);
      change(rows);
      return rows.map(x=>JSON.stringify(x)).join('\n');
    }
    const s=JSON.parse(raw);
    change(s);
    return JSON.stringify(s);
  });
}
test('R1202A rejects incomplete, contradictory or stale native, axis and timeline evidence',{skip:!parcelDir},()=>{
  for(const change of [
    rows=>rows.splice(rows.findIndex(x=>x.tick===654),1),
    rows=>rows.find(x=>x.tick===652).prior--,
    rows=>rows.find(x=>x.tick===653).session.draws++,
    rows=>rows.find(x=>x.tick===654).input.run=false,
    rows=>rows.find(x=>x.tick===655).contact.receipt.hits++,
    rows=>rows.find(x=>x.tick===656).handoff.person.slot++,
    rows=>rows.find(x=>x.tick===664&&x.prior===664).batch.completed++
  ])assert.throws(()=>changeTape('parcel-axis.jsonl',change),/parcel/);
  assert.throws(()=>changeTape('timeline.jsonl',rows=>rows.find(x=>x.tick===655).clock+=.01),/detached parcel timeline/);
  assert.throws(()=>changeTape('settled-652.json',s=>s.physics.scene.steps++),/stale or pending/);
  assert.throws(()=>changeTape('settled-655.json',s=>s.batch.post_tick_foot_probes.y.cell_doorstep[3]=[0,false]),/detached parcel-axis/);
});
test('R1202A helper turn rejects early skip, missing input, changed revision and misleading summary',{skip:!parcelDir},()=>{
  const axis=change=>changeTape('parcel-axis.jsonl',change);
  assert.throws(()=>axis(rows=>rows.find(x=>x.tick===627).walker.h=rows.find(x=>x.tick===628).walker.h),/early skip/);
  assert.throws(()=>axis(rows=>rows.splice(rows.findIndex(x=>x.tick===628),1)),/incomplete turn/);
  assert.throws(()=>axis(rows=>rows.find(x=>x.tick===628).batch.controls_draws_state[0][0].run=false),/turn controls/);
  assert.throws(()=>axis(rows=>rows.find(x=>x.tick===628).input.throttle=.8),/turn controls/);
  assert.throws(()=>axis(rows=>rows.find(x=>x.tick===609).revision++),/detached turn/);
  assert.throws(()=>axis(rows=>rows.find(x=>x.tick===651).session.state++),/turn controls/);
  assert.throws(()=>changeTape('timeline.jsonl',rows=>rows.find(x=>x.tick===627&&x.label==='orbit').tick--),/waypoint orbit/);
  assert.throws(()=>changeTape(walkSummary,s=>s.courier_walk.controls.find(c=>c.steps===396).index=3),/waypoint summary/);
  assert.throws(()=>changeTape(walkSummary,s=>s.courier_walk.queries++),/retained recipient route/);
});
