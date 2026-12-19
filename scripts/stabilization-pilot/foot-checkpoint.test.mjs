import test from 'node:test';
import assert from 'node:assert/strict';
import {join} from 'node:path';
import {readFileSync} from 'node:fs';
import {boundary} from './oracle.mjs';
import {diagnoseFoot,navigationObservation,obstructionSteering,blockedSegment,pickedArrival,insidePickedRadius,
  junctionProof,junctionQuery,freshRoute,arrivalTransition,compareFootFailures,compareFoot,compareFootTapes,distinctFootLaunches} from './foot-checkpoint.mjs';

const root=process.env.SOP_R1192A,old=process.env.SOP_R1180A,aligned=process.env.SOP_R1187A;
const gate=()=>join(root,'footgatecontrol-1797639576152');
const successful=()=>join(old,'samplepilotfoot-1797620106885');
const lines=(dir,name)=>readFileSync(join(dir,name+'.jsonl'),'utf8').trimEnd().split('\n').map(line=>JSON.parse(line));

test('picked arrival rejects driving, duplicate events, nearest paths and the 7 m boundary',()=>{
  const point=[-4398.8,1187.7],route={reached:true,nearest_path:false,points:[point]};
  const s={game:{view:'eye',walker:{x:point[0]+1,y:point[1],flight:null},driving:false,
    paused:false,boarding:{play:null}},satnav:{walking:true,driving:false,arrivals:1,
    last_arrival:'picked',arrival_notice:{arrival:'picked'},goal:null,target:null}};
  assert(pickedArrival(s,0,route).insideDirectRadius);
  for(const change of [
    x=>x.game.driving=true,x=>x.game.walker.x=point[0]+7,x=>x.satnav.arrivals++,
    x=>x.satnav.last_arrival='nearest',x=>delete x.satnav.arrival_notice,x=>x.satnav.goal={point}
  ]) {
    const bad=structuredClone(s);change(bad);
    assert.throws(()=>pickedArrival(bad,0,route));
  }
  assert.throws(()=>pickedArrival(s,0,{...route,nearest_path:true}));
  assert.throws(()=>diagnoseFoot('absent',()=>{throw Error('missing receipt');}),/missing receipt/);
});

test('R1192A retained route, actual input and both post-step stencils through t405',{skip:!root},()=>{
  const r=diagnoseFoot(gate());
  assert(r.diagnosticOnly&&r.exercised&&!r.arrived);
  assert.equal(r.preJunction.tick,160);
  assert.equal(r.preJunction.revision,41);
  assert.equal(r.routes.length,1);
  assert.equal(r.routes[0].tick,0);
  assert.equal(r.freshJunctionRoute,'unobserved');
  assert.deepEqual(r.target,[-4470.07,1246.51]);
  const x=r.postTick;
  assert.equal(x.firstY,152);
  assert.equal(x.lastMoving.tick,162);
  assert.equal(x.lastMoving.command.tick,161);
  assert.deepEqual(x.lastMoving.command.cmd.input,{throttle:.8,run:true});
  assert.equal(x.firstBoth,163);
  assert.equal(x.turn.tick,164);
  assert.equal(x.stationary,243);
  assert.deepEqual(x.lastMoving.to,r.position);
  assert.equal(x.finalTick,405);
  assert.equal(x.rng.draws,458503);
  assert(x.distance>115);
});

test('missing samples, changed controls, stale revisions and incomplete cells fail closed',{skip:!root},()=>{
  const axes=lines(gate(),'axes'),samples=lines(gate(),'trial/source');
  for(const change of [
    (a,s)=>s[162].effective.throttle=0,
    (a,s)=>s[163].world.driving=true,
    (a,s)=>s[165].inputs.shift(),
    a=>a.splice(62,1),
    a=>a[63].ground.x.cell_doorstep[4]=null,
    a=>a[64].ground.y.cell_doorstep[1]=[0,false],
    a=>a[64].ground.x.fence=true,
    a=>a[64].revision++,
    a=>a.at(-1).satnav.arrivals++
  ]) {
    const a=structuredClone(axes),s=structuredClone(samples);
    change(a,s);
    assert.throws(()=>blockedSegment(a,s,41,0));
  }
});

test('both streaming rejections are before the walking gate',{skip:!root},()=>{
  const baseline=diagnoseFoot(gate());
  for(const suffix of ['1797639678803','1797639749469']) {
    const r=diagnoseFoot(join(root,'footgatereplay-'+suffix));
    assert(!r.exercised&&!r.arrived);
    assert.equal(r.difference.expected,baseline.initialStreaming);
    assert.notEqual(r.initialStreaming,baseline.initialStreaming);
    assert.equal(r.postTick,undefined);
  }
});

test('aligned L1 obstruction has the same controls but lacks R1192A step probes',{skip:!aligned||!root},()=>{
  const dir=join(aligned,'alignedpilotfoot-1797627750941');
  const r=diagnoseFoot(dir),a=lines(dir,'trial/effective'),b=lines(gate(),'trial/effective');
  assert.equal(r.level,'L1');
  assert.equal(r.postTick,null);
  assert.equal(r.routes[0].revision,40);
  assert.equal(r.frames,405);
  assert.deepEqual(a.map(x=>x.controls),b.map(x=>x.controls));
  assert.equal(a.findIndex((x,i)=>x.rng.state!==b[i].rng.state),26);
});

test('independent R1180A arrival has its own fresh route at t164',{skip:!old},()=>{
  const r=diagnoseFoot(successful());
  assert(r.exercised&&r.arrived);
  assert.equal(r.level,'L1');
  assert.equal(r.frames,2964);
  assert(r.arrival.metres<7&&!r.arrival.insideDirectRadius);
  const fresh=r.routes.find(x=>x.tick===164);
  assert.deepEqual(fresh.from,[-4475.224202684726,1274.585539608232]);
  assert.deepEqual(fresh.first,[-4496.956601047202,1270.4587135792167]);
  assert.equal(fresh.revision,38);
  assert.equal(r.junctionOrbit.yaw,-1.5717981861043193);
});

test('ce295e034 satnav.ts applies both strict radii and live remaining distance',()=>{
  const way={length:20,station:8,reached:true};
  assert(!insidePickedRadius(7,{...way,station:19}));
  assert(!insidePickedRadius(2.5,way));
  assert(insidePickedRadius(2.499,{...way,reached:false}));
  assert(!insidePickedRadius(6.999,way));
  assert(insidePickedRadius(6.999,{...way,station:8.001}));
  assert(!insidePickedRadius(3,{...way,station:19,reached:false}));
  assert.throws(()=>insidePickedRadius(1,{...way,station:null}));
  assert.throws(()=>insidePickedRadius(1,{...way,reached:undefined}));
});

const raw=name=>JSON.parse(readFileSync(join(gate(),name+'.json'),'utf8'));
function gateTape() {
  const tape=name=>lines(gate(),'trial/'+name);
  return {commands:tape('commands'),batches:tape('batch-trace'),samples:tape('source'),
    effective:tape('effective'),epoch:raw('trial/0-initial').pause_menu.scene_epoch};
}

test('t160 requires the recorded settled scene and its actual input',{skip:!root},()=>{
  const tape=gateTape(),s=raw('junction-160'),route=diagnoseFoot(gate()).routes[0];
  const proof=junctionProof(s,tape,route,0);
  assert.equal(proof.tick,160);
  assert.equal(proof.command,178);
  assert.equal(proof.sync.session_draws,203751);
  assert.equal(proof.epoch,1);
  for(const change of [
    x=>x.replay_checkpoint.pending_input=true,x=>x.replay_checkpoint.epoch++,
    x=>delete x.replay_checkpoint.draw_order_sha256,x=>x.random_streams.session.state++,
    x=>x.progress.clock++,x=>x.navigation.revision++,x=>x.navigation.pending_tiles++,
    x=>x.game.walker.x++,x=>x.physics.scene.static_colliders=0,x=>x.physics.preparing=true,
    x=>x.streaming.pending_jobs++,x=>x.batch.controls_draws_state[0][0].run=false
  ]) {
    const bad=structuredClone(s);change(bad);
    assert.throws(()=>junctionProof(bad,tape,route,0));
  }
  const changed=structuredClone(s);
  changed.replay_checkpoint.draw_order_sha256='e'.repeat(64);
  assert.notDeepEqual(junctionProof(changed,tape,route,0),proof);
  tape.commands[proof.command].cmd.input.throttle=0;
  assert.throws(()=>junctionProof(s,tape,route,0));
  assert.throws(()=>compareFoot(gate(),join(root,'footgatereplay-1797639678803')),/unexercised/);
});

test('read-only t164 response is separate from the retained route',{skip:!root},()=>{
  const s=raw('junction-164'),reply=structuredClone(s);
  const point=[-4398.8,1187.7],from=[s.game.walker.x,s.game.walker.y];
  reply.walk_route={revision:s.navigation.revision,state:'ready',profile:'native_known_foot',
    start_access:true,reached:true,nearest_path:false,points:[from,point],stations:[0,116],
    from:{x:from[0],y:from[1]},goal:{x:point[0],y:point[1]}};
  assert.deepEqual(freshRoute(s,reply).first,from);
  assert.throws(()=>freshRoute(s,s));
  for(const change of [x=>x.walk_route.from.x++,x=>x.walk_route.goal.y++,x=>x.walk_route.revision++,
    x=>x.progress.clock++,x=>x.satnav.plans++,x=>x.replay_checkpoint.draw_order_sha256='d'.repeat(64)]) {
    const bad=structuredClone(reply);change(bad);
    assert.throws(()=>freshRoute(s,bad));
  }
});

// In-memory event fixture only. Retain the shape of the captured Step replies,
// but move the two synthetic samples near the pin. This is not a recorded arrival.
function eventFixture() {
  const tape=gateTape(),current=raw('junction-405'),previous=structuredClone(current);
  const pin=[-4398.8,1187.7];
  for(const [s,tick,offset] of [[previous,404,7.05],[current,405,6.95]]) {
    const sample=tape.samples[tick],w=s.game.walker;
    w.x=pin[0]+offset;w.y=pin[1];
    sample.actors.walker=[w.x,w.y,w.h];
    s.progress.clock=sample.clock;
    s.trams.time.world_steps=s.trams.time.real_frames=s.physics.scene.steps=
      s.trams.runtime.world_steps=s.trams.runtime.real_frames=tick;
    s.trams.time.world_time=tick/60;
    s.random_streams.session=sample.rng;
    Object.assign(s.replay_checkpoint,{world_steps:tick,real_frames:tick,session_draws:sample.rng.draws,
      draw_order_sha256:(tick===405?'b':'a').repeat(64)});
    s.batch.controls_draws_state=[[sample.effective,sample.rng.draws,sample.rng.state]];
    s.satnav.pin_distance=offset;
  }
  Object.assign(previous.satnav,{length:20,station:9,reached:true});
  Object.assign(current.satnav,{length:null,station:0,reached:null,goal:null,target:null,
    pin_distance:null,arrivals:1,last_arrival:'picked',arrival_notice:null,shown:false});
  Object.assign(tape.samples[405].world,{arrivals:1,goal:null});
  const g=current.batch.post_tick_foot_probes;
  g.from=tape.samples[404].actors.walker.slice(0,2);
  g.to=tape.samples[405].actors.walker.slice(0,2);
  return {previous,current,tape};
}

test('HUD-consumed notice needs a consecutive picked event, live line and exact motion evidence',
  {skip:!root},()=>{
    const {previous,current,tape}=eventFixture();
    const verified=arrivalTransition(previous,current,tape,0);
    assert.equal(verified.remaining,11);
    const route={points:[[-4398.8,1187.7]],nearest_path:false,reached:true};
    assert.throws(()=>pickedArrival(current,0,route));
    assert(!pickedArrival(current,0,route,verified).insideDirectRadius);
    assert.throws(()=>arrivalTransition(null,current,tape,0));
    for(const change of [
      (a,b)=>b.satnav.last_arrival='nearest_footpath',(a,b)=>b.satnav.arrival_notice={arrival:'nearest'},
      (a,b)=>b.satnav.arrivals++,(a,b)=>delete b.satnav.arrival_notice,
      (a,b)=>b.game.walker.x++,(a,b)=>b.batch.post_tick_foot_probes.from[0]++,
      a=>a.satnav.station=8,a=>a.satnav.reached=false,a=>a.satnav.nearest_path=true,
      a=>delete a.satnav.length,a=>a.satnav.goal.point[0]++,a=>a.trams.time.world_steps--,
      a=>a.replay_checkpoint.draw_order_sha256='b'.repeat(64)
    ]) {
      const a=structuredClone(previous),b=structuredClone(current);change(a,b);
      assert.throws(()=>arrivalTransition(a,b,tape,0));
    }
  });

function savedWalk() {
  const commands=[0,0,1].map(tick=>({tick,cmd:{op:'step',count:1}}));
  const batches=commands.map(({tick},command)=>({command,offset:tick,requested:1,
    completed:command?1:0,rng:{state:command},pending:command===0}));
  const effective=[0,1].map(index=>({index,controls:[0,1],rng:{state:index+1}}));
  const samples=[0,1,2].map(index=>({index,clock:index/60}));
  const boundaries=['initial','walking-pin','courier-pilot-actual-walking-way',
    'courier-pilot-ordinary-foot-arrival','courier-pilot-walk-summary','arrived','end']
    .map((name,i)=>({name,commands:i<3?0:3,batches:i<3?0:3,tick:i<3?0:2,samples:i<3?0:2}));
  const result={version:'sop-pilot/1',traceVersion:'sop-pilot-batches/1',completed:true,
    journeyExercised:true,gaps:[],marks:structuredClone(boundaries),
    metrics:{commands:3,batches:3,completedSteps:2,effectiveFrames:2,checkpoints:7}};
  return {commands,batches,effective,samples,boundaries,result,stages:commands.map(()=>({stage:'walk',op:'step'}))};
}

test('foot comparison reports earliest changed attempt even with reconverged final state',()=>{
  const a=savedWalk();
  assert.equal(compareFootTapes(a,savedWalk()).holds,1);
  for(const [change,attempt,field] of [
    [b=>{b.commands[1].cmd.count=2},1,'commands[1].cmd.count'],
    [b=>{b.batches[0].pending=false},0,'batches[0].pending'],
    [b=>{b.effective[0].rng.state++},1,'effective[0].rng.state'],
    [b=>{b.effective[0].controls[1]=0},1,'effective[0].controls[1]'],
    [b=>{b.samples[1].clock++},1,'samples[1].clock'],
  ]) {
    const b=savedWalk();
    change(b);
    b.stages.length=attempt; // recorder rejects before logging the event
    b.commands[2].cmd.count=3;
    assert.throws(()=>compareFootTapes(a,b),({divergence:d})=>
      d.stage==='walk'&&d.attempt===attempt&&d.command===attempt&&d.field===field);
  }
});

test('missing tails, shifted markers, copied launches and shared profiles are fatal',()=>{
  for(const key of ['commands','stages','batches','effective','samples','boundaries']) {
    const b=savedWalk();
    b[key].pop();
    assert.throws(()=>compareFootTapes(savedWalk(),b));
    assert.throws(()=>compareFootTapes(b,structuredClone(b)));
  }
  const b=savedWalk();
  b.boundaries[2].commands++;
  assert.throws(()=>compareFootTapes(savedWalk(),b),/boundaries\[2\].commands/);
  const a={started:1,digest:'a'.repeat(64),pid:123,args:['--save-dir','C:/run/profile']};
  const replay={...a,started:2,args:['--save-dir','C:/other/profile']};
  distinctFootLaunches(a,replay);
  assert.throws(()=>distinctFootLaunches(a,{...replay,started:1}),/copied/);
  assert.throws(()=>distinctFootLaunches(a,{...replay,args:['--save-dir','C:/RUN/other/../profile/']}),/shared/);
  assert.throws(()=>distinctFootLaunches(a,{...replay,args:[]}),/missing/);
});

test('persisted JSON signs remain strict and erased signs cannot rescue a live rejection',()=>{
  const b=savedWalk();
  b.effective[0].controls=JSON.parse('[-0,1]');
  assert.throws(()=>compareFootTapes(savedWalk(),b),e=>e.divergence.actual==='-0');
  const persisted=JSON.parse(JSON.stringify(b));
  assert.equal(compareFootTapes(savedWalk(),persisted).format,'persisted JSON only');
  persisted.result.firstDivergence={stage:'walk',message:'live controls differed'};
  assert.throws(()=>compareFootTapes(savedWalk(),persisted),/rejected live/);
});

test('R1192A first retained attempt precedes the first frame',{skip:!root},()=>{
  const rows=name=>lines(gate(),'trial/'+name);
  const a={commands:rows('commands'),batches:rows('batch-trace'),effective:rows('effective'),
    samples:rows('source'),boundaries:rows('boundaries'),stages:rows('events').map(({stage,op})=>({stage,op}))};
  assert.equal(a.batches.filter(b=>!b.completed).length,10);
  const b={...a,batches:a.batches.slice(1)};
  assert.throws(()=>compareFootTapes(a,b),({divergence:d})=>
    d.stage==='walk'&&d.attempt===0&&d.frame===0&&d.command===8);
  assert.throws(()=>compareFootTapes(a,a),/deep-equal/); // blocked receipt has no arrival or end
});

const control=process.env.SOP_FOOT_JUNCTION;
test('R1194A explicit response changed tram pictures at t164',{skip:!control},()=>{
  assert.throws(()=>diagnoseFoot(control),error=>error.actual?.groups?.tram!==error.expected?.groups?.tram);
});

test('same-step and explicit t164 proofs require their own command and state evidence',{skip:!control},()=>{
  const read=name=>JSON.parse(readFileSync(join(control,name+'.json'),'utf8'));
  const load=name=>lines(control,'trial/'+name);
  const step=read('junction-164'),fresh=read('junction-164-fresh');
  const actual=lines(control,'actual-commands'),args=read('owner').args;
  const tape={commands:load('commands'),batches:load('batch-trace'),samples:load('source'),
    effective:load('effective'),epoch:step.replay_checkpoint.epoch};
  const retained=load('routes')[0].route;
  // Synthetic positive controls only. Never replace the historical rejected reply.
  const reply={...step,walk_route:fresh.walk_route};
  const explicit=(a,r=reply)=>junctionQuery(step,r,tape,0,a,args,retained);
  assert.equal(explicit(actual).method,'explicit');
  const commands=actual.filter(x=>!x.diagnostic);
  assert.throws(()=>explicit(commands));
  assert.throws(()=>explicit([...actual,actual.find(x=>x.diagnostic)]));
  assert.throws(()=>explicit(actual,{...reply,replay_walk_query:null}));
  const observed={...reply,replay_walk_query:{world_steps:164,epoch:tape.epoch,x:-4398.8,y:1187.7}};
  const flags=[...args,'--test-walk-query-step','164'];
  const check=(s,r=s,a=commands,options=flags)=>junctionQuery(s,r,tape,0,a,options,retained);
  const fixture=path=>{
    if(path.endsWith('owner.json')) return JSON.stringify({...read('owner'),args:flags});
    if(path.endsWith('actual-commands.jsonl')) return commands.map(x=>JSON.stringify(x)).join('\n');
    if(path.endsWith('junction-164.json')||path.endsWith('junction-164-fresh.json')) return JSON.stringify(observed);
    return readFileSync(path,'utf8');
  };
  const report=diagnoseFoot(control,fixture);
  assert(!report.arrived&&report.routes.length===1&&report.routes[0].tick===0);
  assert.equal(report.freshJunctionRoute.method,'step');
  assert.equal(report.postTick.finalTick,405);
  const extra={...actual.find(x=>x.diagnostic)};
  delete extra.diagnostic;
  assert.throws(()=>check(observed,observed,[...commands,extra]),/extra t164/);
  const proof=check(observed,structuredClone(observed));
  assert.equal(proof.method,'step');
  assert.equal(proof.atQuery.tick,164);
  assert.throws(()=>check(observed,observed,actual),/duplicate/);
  assert.throws(()=>check(observed,observed,commands,args));
  assert.throws(()=>check(observed,observed,commands,[...flags,...flags]));
  assert.throws(()=>check(observed,reply),/detached/);
  assert.throws(()=>check(observed,{...observed,frames:0}),/detached/);
  const done=commands.find(x=>x.tick===164&&x.completed===1);
  assert.throws(()=>check(observed,observed,[...commands,done]));
  for(const change of [
    s=>delete s.replay_walk_query,s=>delete s.walk_route,s=>s.replay_walk_query.epoch++,
    s=>s.replay_walk_query.world_steps--,s=>s.replay_walk_query.x++,s=>s.replay_walk_query.y++,
    s=>s.batch.completed=0,s=>s.batch.controls_draws_state[0][1]++,s=>s.walk_route.goal.x++,
    s=>s.walk_route.stations[0]=null,s=>s.walk_route.from.y++,s=>s.walk_route.revision++
  ]) {
    const bad=structuredClone(observed);change(bad);
    assert.throws(()=>check(bad));
  }
});

test('failed comparison separates pre-input startup mismatch from missing query evidence',{skip:!root},()=>{
  const replay=join(root,'footgatereplay-1797639678803');
  const r=compareFootFailures(gate(),replay);
  assert(!r.reproduced&&!r.qualified&&!r.arrived);
  assert.equal(r.reason,'startup difference');
  assert.equal(r.difference.field,'mark.groups.streaming');
  assert.equal(compareFootFailures(gate(),gate()).reason,'unverified launch');
});

test('matching failed attempts remain failed, with exact hold, junction and stencil evidence',
  {skip:!control||!root},()=>{
  // In-memory pair only. Use a second existing directory for the distinct-path check.
  const second=gate();
  const cache=new Map();
  function fixture(path) {
    const other=path.startsWith(join(second));
    const name=path.slice((other?join(second):join(control)).length+1).replaceAll('\\','/');
    const saved=file=>{
      if(!cache.has(file)) cache.set(file,readFileSync(join(control,file),'utf8'));
      return cache.get(file);
    };
    if(name==='owner.json') {
      const o=JSON.parse(saved(name));
      o.args.push('--test-walk-query-step','164');
      if(other) {
        o.started++;
        o.args[o.args.indexOf('--save-dir')+1]+='-other';
      }
      return JSON.stringify(o);
    }
    if(name==='actual-commands.jsonl') return saved(name).trim().split('\n')
      .filter(s=>!JSON.parse(s).diagnostic).join('\n');
    if(name==='junction-164.json'||name==='junction-164-fresh.json') {
      const s=JSON.parse(saved('junction-164.json'));
      s.walk_route=JSON.parse(saved('junction-164-fresh.json')).walk_route;
      s.replay_walk_query={world_steps:164,epoch:1,x:-4398.8,y:1187.7};
      return JSON.stringify(s);
    }
    return saved(name);
  }
  const run=(file,change)=>compareFootFailures(control,second,path=>{
    const value=fixture(path);
    return file&&path===join(second,file)?change(value):value;
  });
  const result=run();
  assert(result.reproduced,JSON.stringify(result));
  assert.equal(result.outcome,'failed');
  assert(!result.arrived&&!result.qualified);
  assert.equal(result.postTick.lastMoving.tick,162);
  assert.equal(result.postTick.firstBoth,163);
  assert.equal(result.postTick.stationary,243);
  assert.equal(result.common.holds,10);
  assert.equal(result.freshJunctionRoute.atQuery.tick,164);
  assert.equal(result.preJunction.retained.tick,0);
  const missing=run('junction-164-fresh.json',()=>{throw Object.assign(Error('missing'),{code:'ENOENT'});});
  assert.equal(missing.reason,'missing evidence');
  assert(!missing.reproduced);
  assert.equal(run('owner.json',s=>s.replace('ultra','high')).stage,'launch');
  const hold=run('trial/batch-trace.jsonl',s=>{
    const rows=s.trim().split('\n').map(JSON.parse);
    rows.find(x=>!x.completed).rng.state++;
    return rows.map(x=>JSON.stringify(x)).join('\n');
  });
  assert.equal(hold.reason,'tape divergence');
  assert.match(hold.difference.field,/rng.state/);
  assert.equal(hold.common.batches,hold.difference.attempt);
  const frame=run('trial/effective.jsonl',s=>{
    const rows=s.trim().split('\n').map(JSON.parse);
    rows[199].controls.throttle=0;
    return rows.map(x=>JSON.stringify(x)).join('\n');
  });
  assert.equal(frame.common.effective,199);
  assert(!frame.reproduced&&!frame.qualified);
});

const atomic=process.env.SOP_R1195A;
const frozen=()=>join(atomic,'footatomiccontrol-1797644749960');
const saved=(dir,name)=>JSON.parse(readFileSync(join(dir,name+'.json'),'utf8'));
test('R1195A reached the connector and held the retained heading through both axis hits',{skip:!atomic},()=>{
  const dir=frozen(),report=compareFootFailures(dir,join(atomic,'footatomicreplay-1797644857442'));
  assert(report.reproduced&&!report.arrived&&!report.qualified);
  const proof=report.steering;
  assert.equal(proof.turn,103);
  assert(proof.previousGap>=.2&&proof.turnGap<.2);
  assert.equal(proof.index,1);
  assert.deepEqual(proof.target,[-4470.07,1246.51]);
  assert.deepEqual([proof.firstFrame,report.postTick.firstY,report.postTick.firstBoth,proof.lastFrame],
    [105,152,163,164]);
  assert.deepEqual(proof.input,{throttle:.8,run:true});
  const walk=saved(dir,'trial/3-courier-pilot-walk-summary').courier_walk;
  const way=lines(dir,'trial/routes')[0].route;
  const tape={samples:lines(dir,'trial/source'),commands:lines(dir,'trial/commands')};
  for(const change of [
    w=>w.controls.find(c=>c.steps===164).target[0]++,
    w=>w.controls.find(c=>c.steps===164).index=0,
    (_,t)=>t.samples[151].inputs.at(-1).cmd.input.run=false,
    (_,t)=>t.samples[162].effective.throttle=.4,
    (_,t)=>t.samples[163].actors.walker[2]+=.01,
    (_,t)=>t.commands.find(x=>x.tick===164&&x.cmd.op==='orbit').cmd.yaw=0,
    (_,t)=>t.samples[103].actors.walker[0]--
  ]) {
    const w=structuredClone(walk),t=structuredClone(tape);
    change(w,t);
    assert.deepEqual(w.last_control,walk.last_control);
    assert.throws(()=>obstructionSteering(way,w,t));
  }
});

test('older L1 arrival shares the local t164 pose but queried a different steering way',
  {skip:!atomic||!old},()=>{
    const a=frozen(),b=successful();
    const current=saved(a,'trial/manifest'),earlier=saved(b,'trial/manifest');
    assert.notEqual(current.build,earlier.build);
    assert.equal(earlier.level,'L1');
    assert(diagnoseFoot(b).arrived);
    const routes=dir=>lines(dir,'trial/routes').map(x=>x.route);
    const [retained]=routes(a),prior=routes(b);
    assert.deepEqual(retained.from,prior[0].from);
    assert.deepEqual(retained.points.slice(0,2),prior[0].points.slice(0,2));
    assert.notEqual(retained.revision,prior[0].revision);
    const calls=dir=>lines(dir,'actual-commands').filter(x=>x.cmd.op==='walk_route').map(x=>x.tick);
    assert.deepEqual(calls(a),[0]);
    assert.deepEqual(calls(b).slice(0,3),[0,100,164]);
    const samples=lines(a,'trial/source');
    assert.deepEqual([prior[1].from.x,prior[1].from.y],samples[100].actors.walker.slice(0,2));
    const batch=(dir,i)=>saved(dir,'trial/'+i+'-courier-pilot-walk-summary').courier_walk.controls.find(c=>c.steps===164);
    const left=batch(a,3),right=batch(b,4);
    for(const key of ['count','index','input','target','before','after','heading','velocity'])
      assert.deepEqual(left[key],right[key]);
    const fresh=saved(a,'junction-164-fresh').walk_route;
    assert.deepEqual(fresh.points,prior[2].points);
    assert.deepEqual(fresh.from,prior[2].from);
    const orbit=dir=>lines(dir,'trial/commands').filter(x=>x.cmd.op==='orbit'&&x.tick<=164);
    const x=orbit(a),y=orbit(b);
    assert.deepEqual(x.slice(0,2),y.slice(0,2));
    const [px,py]=fresh.points[0],angle=Math.atan2(py-left.after[1],px-left.after[0])-left.heading;
    assert.equal(y[2].tick,164);
    assert.equal(y[2].cmd.yaw,Math.atan2(Math.sin(angle),Math.cos(angle)));
    assert.notEqual(x[2].cmd.yaw,y[2].cmd.yaw);
  });

test('L1 query response owners identify generation changes without inventing pre-query observations',
  {skip:!old},()=>{
    const report=diagnoseFoot(successful()).invalidation;
    const [initial,second,third]=report.responses;
    assert.equal(report.origin.revision,34);
    assert.deepEqual(initial.change.generations,[{tile:'50,57',from:6,to:80}]);
    assert.deepEqual(report.responses.map(r=>[r.tick,r.responseRevision]),[[0,34],[100,36],[164,38]]);
    assert.equal(second.change.generations.length,4);
    assert.deepEqual(third.change.generations,[{tile:'50,60',from:68,to:86}]);
    for(const r of [second,third]) {
      assert.equal(r.trigger,'unobserved before query');
      assert.equal(r.preQueryRevision,null);
      assert.equal(r.satnav,null);
      assert.equal(r.metadata,null);
      assert.deepEqual([r.change.added,r.change.removed,r.change.wantedAdded,r.change.wantedRemoved],[[],[],[],[]]);
    }
    assert.equal(report.missingRevisionTicks.length,65);
    assert.equal(report.diagnostic,null);
  });

test('same-revision geometry change is a diagnostic only, distinct from live satnav and metadata',
  {skip:!atomic},()=>{
    const dir=frozen(),report=diagnoseFoot(dir).invalidation;
    assert.equal(report.responses.length,1);
    assert.deepEqual(report.changes,[{tick:100,revision:41,satnavRevision:41,plans:1}]);
    assert.deepEqual(report.missingRevisionTicks,[]);
    assert.deepEqual(report.observed.map(o=>o.tick),[160,164]);
    for(const o of report.observed) {
      assert.equal(o.ownerHash,report.responses[0].ownerHash);
      assert(o.metadata.settled);
    }
    const d=report.diagnostic;
    assert(d.method==='step'&&d.geometryChanged&&d.retainedRevision===d.revision);
    const s=saved(dir,'junction-164');
    for(const alter of [m=>m.pending_jobs++,m=>m.pending=[1],m=>m.ready=false,
      m=>m.ready_tiles.pop(),m=>delete m.pending_jobs]) {
      const bad=structuredClone(s);
      alter(bad.navigation.metadata);
      assert(!navigationObservation(bad,164).metadata.settled);
    }
    s.navigation.tiles.push(s.navigation.tiles[0]);
    assert.throws(()=>navigationObservation(s,164),/invalid navigation tile/);
    const partial=diagnoseFoot(dir,path=>{
      const raw=readFileSync(path,'utf8');
      if(!path.endsWith('axes.jsonl')) return raw;
      return raw.trim().split('\n').filter(x=>JSON.parse(x).tick!==110).join('\n');
    });
    assert.deepEqual(partial.invalidation.missingRevisionTicks,[110]);
  });

function withDecisions(dir,observations) {
  return diagnoseFoot(dir,path=>path.endsWith('walk-decisions.json')?
    JSON.stringify({version:1,observations}):readFileSync(path,'utf8')).invalidation;
}

test('inline observation and batch interior do not prove a steering refresh',{skip:!atomic},()=>{
  const dir=frozen(),calls=lines(dir,'actual-commands'),prior=lines(dir,'trial/routes')[0].sha256;
  const rows=[160,164].map(tick=>{
    const before=saved(dir,'junction-'+tick);
    return {tick,step:calls.findIndex(c=>c.tick===tick&&c.completed===1),query:null,
      phase:tick===160?'batch':'retain',prior,current:prior,before,after:structuredClone(before)};
  });
  const result=withDecisions(dir,rows);
  assert.deepEqual(result.decisions.missing,[100]);
  assert.deepEqual(result.decisions.observed.map(x=>x.trigger),[null,null]);
  assert.equal(result.responses.length,1);
  assert(result.diagnostic.geometryChanged);
  for(const change of [
    a=>a[0].phase='retain',a=>a.reverse(),a=>a[1].step--,a=>a[1].query=a[1].step+1,
    a=>a[1].prior='stale',a=>a[1].after.game.walker.h++,a=>a[1].after.progress.clock++,
    a=>a[1].after.random_streams.session.state++,a=>a[1].after.trams.time.world_steps++
  ]) {
    const bad=structuredClone(rows);change(bad);
    assert.throws(()=>withDecisions(dir,bad));
  }
});

test('only an observed incoming mismatch and its bound immediate reply prove refresh',{skip:!old},()=>{
  // Synthetic owner pair exercising the historical query shape. The real L1
  // result has neither of these status observations at the decision boundary.
  const dir=successful(),calls=lines(dir,'actual-commands'),routes=lines(dir,'trial/routes');
  const step=calls.findIndex(c=>c.tick===164&&c.completed>0);
  const event=lines(dir,'trial/events').find(e=>e.tick===164&&e.op==='step');
  const before=saved(dir,'trial/2-courier-pilot-actual-walking-way');
  delete before.walk_route;
  before.trams.time.world_steps=before.trams.time.real_frames=164;
  before.batch={completed:calls[step].completed,requested:calls[step].cmd.count};
  before.progress.clock=event.clock;
  before.random_streams.session=event.rng;
  Object.assign(before.game.walker,routes[2].route.from);
  before.navigation.revision=37;
  const after=structuredClone(before);
  const owners=saved(dir,'trial/4-courier-pilot-walk-summary').courier_walk.records[2].navigation_owners;
  Object.assign(after.navigation,{tiles:owners.tiles,retired_revision:owners.retired_revision,revision:38});
  after.navigation.metadata.wanted=owners.metadata;
  after.walk_route=routes[2].route;
  const row={tick:164,step,query:step+1,phase:'refresh',prior:routes[1].sha256,
    current:routes[2].sha256,before,after};
  const result=withDecisions(dir,[row]);
  assert.equal(result.responses[1].trigger,'unobserved before query');
  assert.equal(result.responses[2].trigger,'observed revision mismatch');
  assert.equal(result.responses[2].preQueryRevision,37);
  assert.equal(result.responses[2].responseRevision,38);
  assert.equal(result.responses[2].satnav.plans,1);
  assert(result.decisions.observed[0].change.generations.length);
  for(const change of [
    r=>r.before.navigation.revision=36,r=>r.after.navigation.tiles[0].generation++,
    r=>r.after.walk_route.goal.x++,r=>r.query++,r=>r.current=r.prior,
    r=>r.after.replay_walk_query={world_steps:164}
  ]) {
    const bad=structuredClone(row);change(bad);
    assert.throws(()=>withDecisions(dir,[bad]));
  }
});

test('R1195A matching unfocused startup or junction observations cannot prove L2 input ownership',
  {skip:!atomic},()=>{
    const a=frozen(),b=join(atomic,'footatomicreplay-1797644857442');
    // Mutate both trials in memory, rebinding the initial public checkpoint.
    // Tape equality and matching pointer hashes alone cannot establish focus.
    function run(tick,change,both=true) {
      const values=new Map();
      for(const dir of both?[a,b]:[b]){
        const key=tick?'junction-'+tick:'trial/0-initial',s=saved(dir,key);
        change(s);
        values.set(join(dir,key+'.json'),JSON.stringify(s));
        if(!tick){
          const result=saved(dir,'trial/result');
          result.marks[0].groups=boundary('initial',s,[],[]).groups;
          values.set(join(dir,'trial/result.json'),JSON.stringify(result));
          values.set(join(dir,'trial/boundaries.jsonl'),result.marks.map(m=>JSON.stringify(m)).join('\n'));
        }
      }
      return compareFootFailures(a,b,path=>values.get(path)??readFileSync(path,'utf8'));
    }
    for(const [tick,change,both] of [
      [0,s=>s.pointer_ui.focused=false],[0,s=>s.gamepad.using=true],
      [0,s=>delete s.replay_checkpoint.input_owner],[160,s=>s.pointer_ui.focused=false],
      [345,s=>s.pointer_ui.focused=false],[375,s=>delete s.pointer_ui.focused],
      [405,s=>s.pointer_ui.pressed=true,false],[345,s=>s.pointer_ui.panel='busy'],
      [375,s=>s.gamepad.using=true],[405,s=>s.start_screen.open=true],
      [405,s=>delete s.replay_checkpoint.input_owner],[345,s=>s.replay_checkpoint.pending_input=true]
    ]){
      const r=run(tick,change,both);
      assert(!r.reproduced&&!r.qualified&&!r.arrived,'accepted '+tick+' '+change);
      assert.equal(r.common.effective,405);
      assert.match(r.detail,/input owner/);
    }
    // The underlying physical trajectory remains independently observable.
    const axes=lines(a,'axes'),samples=lines(a,'trial/source');
    const observed=blockedSegment(axes,samples,axes.at(-1).revision,samples[0].world.arrivals);
    assert.deepEqual([observed.lastMoving.tick,observed.firstBoth,observed.stationary],[162,163,243]);
  });
