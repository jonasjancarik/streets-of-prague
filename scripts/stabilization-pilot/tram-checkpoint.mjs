// Frozen L2 input replays only. No driver, restore, or qualification path.
import assert from 'node:assert/strict';
import {readFileSync,realpathSync} from 'node:fs';
import {join,resolve,win32} from 'node:path';
import {boundary,checkReload,digest,map,source,version} from './oracle.mjs';
import {conditions,validate} from './session.mjs';
import {startupMismatch} from './taxi-checkpoint.mjs';
import {traceVersion,sourceActions} from './trace.mjs';
import {observeTramShift} from '../rust-tram-shift-check.mjs';
import {verifySession} from '../rust-replay-checkpoint.mjs';

const fourth='before-fourth-doors',fifth='before-fifth-doors';
const stop=i=>'tram-shift-stop-'+i;
const order=['initial','arrival','before-takeover','driver','tram-shift-source-offer',
  stop(1),stop(2),stop(3),fourth,stop(4),fifth,stop(5),'tram-shift-source-done','saved','reloaded','end'];
const count=n=>Number.isSafeInteger(n)&&n>=0;
const positive=n=>count(n)&&n>0;
const door=cmd=>cmd.op==='tram'&&cmd.key==='doors';

// Ordinary samples may omit replay instrumentation. Explicitly conflicting
// focus, ownership or epoch evidence cannot support a manual transition.
export function tramSample(s,role){
  const h=s.replay_checkpoint,epoch=s.pause_menu.scene_epoch;
  if(s.pointer_ui||h)assert(s.pointer_ui?.focused===true,'unfocused T15 observation');
  const owner=role==='confirming'&&s.game?.paused===true?'pause':'scripted';
  if(h)assert(h.epoch===epoch&&h.input_owner===owner&&(role==='command'||h.pending_input===false),
    'unowned T15 observation');
  for(const observed of [s.trams.epoch,s.trams.runtime.epoch,s.taxi_mission.runtime.epoch])
    if(observed!==undefined)assert.equal(observed,epoch,'stale T15 epoch');
}

function actor(s,id) {
  const r=s.trams.runtime;
  const found=r.actors.filter(a=>a.id===id);
  assert(found.length===1&&found[0].kind==='t15','missing unique T15 actor');
  const a=found[0],line=r.lines[a.line];
  assert(count(a.line)&&line?.ref&&line.from&&line.to&&positive(line.halts),'missing route');
  return {a,route:{index:a.line,line}};
}

function manual(s,id,route,takeovers) {
  const r=s.trams.runtime,m=s.taxi_mission.runtime,{a,route:current}=actor(s,id);
  assert.deepEqual(current,route,'T15 route changed');
  assert(r.vehicle===id&&r.driving===true&&a.rider===true&&r.takeovers===takeovers&&
    positive(r.manual?.track_nodes)&&Array.isArray(r.manual.options)&&r.fault===null&&
    s.taxi_mission.ready&&m.fault===null&&m.tram_vehicle===id,'manual T15 ownership');
  return a;
}

// missions.ts serve uses the stop name. Actor.halt is the schedule cursor,
// not a manual stop ID. Never derive a fifth stop from that cursor.
export function preDoor(s,state,ordinal,next) {
  assert(ordinal===4||ordinal===5);
  const a=manual(s,state.id,state.route,state.takeovers),p=s.trams.runtime.passengers;
  const m=s.taxi_mission.runtime,q=m.tram_shift;
  assert(state.stops.length===ordinal-1&&new Set(state.stops.map(x=>x.name)).size===ordinal-1&&
    m.state==='on'&&m.id==='tram'&&positive(state.run)&&m.run===state.run&&
    q?.served===ordinal-1&&q.open===false&&m.left>0&&m.left<=240,'incorrect shift progress');
  assert(typeof p.at==='string'&&p.at.length&&q.next===p.at&&p.next?.name===p.at&&
    !state.stops.some(x=>x.name===p.at)&&p.doors===false&&p.pending===false&&
    p.open_capacity_wait===null&&Number.isFinite(a.speed)&&a.speed>=0&&a.speed<.25,'not at next closed stop');
  assert.deepEqual(next,{tick:s.trams.time.world_steps,cmd:{op:'tram',key:'doors'}},'next command must open doors');
  assert.equal(observeTramShift(state,s),false);
  return p.at;
}

export function tramProof(s) {return sceneProof(s,false);}

function sceneProof(s,restored) {
  const p=s.physics,v=p.scene,t=s.trams.time,h=s.replay_checkpoint,n=s.navigation,g=s.gamepad;
  const r=s.random_streams;
  verifySession(r.session);
  // A committed reload retains the session clock and starts a fresh local simulation.
  const local=restored?0:t.world_steps;
  assert(positive(t.world_steps)&&t.world_steps===t.real_frames&&v.steps===local&&
    Number.isFinite(t.world_time)&&Number.isFinite(s.progress.clock)&&t.pending===null&&
    t.fixed_remainder_s===0&&s.trams.hold===null&&s.trams.runtime.world_steps===local&&
    s.trams.runtime.real_frames===local,'incomplete frame or clock');
  assert(h?.version===1&&h.start_synchronized===true&&positive(h.epoch)&&
    [s.pause_menu.scene_epoch,s.trams.epoch,s.trams.runtime.epoch,p.epoch,v.epoch].every(e=>e===h.epoch)&&
    h.world_steps===t.world_steps&&h.real_frames===t.real_frames&&h.session_draws===r.session.draws&&
    typeof h.draw_order_sha256==='string'&&/^[0-9a-f]{64}$/.test(h.draw_order_sha256)&&
    count(r.transit?.fare_draws)&&count(r.transit.line_waits)&&typeof r.place_entropy==='string'&&/^\d+$/.test(r.place_entropy),
    'missing synchronized RNG or epoch');
  assert(h.input_owner==='scripted'&&h.pending_input===false&&g.using===false&&g.controls&&
    g.error===null&&g.event_backpressure===false&&s.pointer_ui.focused===true&&
    s.pointer_ui.pressed===false&&s.pointer_ui.panel==='none'&&s.game.paused===false&&s.ground_ready===true&&
    s.restoring===false&&s.start_screen.open===false&&s.save.busy===false,
    'wrong input owner');
  if(restored) assert.equal(p.r2,null,'expected no R2 readback before first restored step');
  else assert(p.r2?.active&&p.r2.pending_contacts===false&&p.r2.pending_knock_confirmation===0,'R2 contacts');
  assert(p.r2_requested===true&&p.r2_ready===true&&p.ready===true&&p.world_ready===true&&p.error===null&&v.fault===false&&
    positive(v.static_colliders)&&positive(v.chunks)&&positive(v.shape_reservation_bytes)&&
    p.held_source_prefix===false&&p.r2_consumer_wait===null&&p.preparing===false&&
    p.io.upgrade.pending===null&&[p.pending_source_pin_bytes,p.pending_conversion_pin_bytes,
      p.pending_prior_scene_reservation_bytes,p.pending_cook_construction_reservation_bytes].every(x=>x===0),
    'unsettled Rapier state');
  const stream=s.streaming,pictures=s.trams.runtime.pictures,meta=n.metadata;
  // navigation.rs counts built graph tiles, including navigation_metadata.rs
  // entries without a world receipt. Preserve both exact sets and generations.
  const key=tile=>{
    assert(Array.isArray(tile)&&tile.length===2&&tile.every(Number.isSafeInteger),'invalid navigation tile');
    return tile.join(',');
  };
  assert(meta?.ready===true&&meta.pending_jobs===0&&meta.pending===null&&meta.errors.length===0&&
    meta.epoch===v.epoch&&n.city_deferred_metadata===false&&n.city_deferred_world_releases===0,
    'unsettled metadata');
  const cells=new Set(meta.ready_tiles.map(key));
  assert(cells.size===meta.ready_tiles.length&&meta.wanted.every(tile=>cells.has(key(tile))),
    'incomplete metadata coverage');
  for(const row of n.tiles) cells.add(key(row.tile));
  assert(n.world_tiles===n.tiles.length&&n.ready_tiles===cells.size,'navigation inventory mismatch');
  assert(stream.pending_jobs===0&&stream.required_missing===0&&stream.failed===0&&
    [stream.cpu_bytes,stream.gpu_bytes,stream.external_gpu_bytes].every(count)&&
    positive(pictures.published)&&pictures.missing===null&&n.pending_tiles===0&&n.failed_tiles===0&&
    count(n.revision)&&n.city_hold===null&&n.errors.length===0,
    'unsettled streaming or navigation');
  for(const rows of [n.tiles,p.installed]) {
    assert(rows.length&&rows.every(x=>Array.isArray(x.tile)&&x.tile.length===2&&
      x.tile.every(Number.isSafeInteger)&&positive(x.generation))&&
      new Set(rows.map(x=>x.tile.join(','))).size===rows.length,'missing tile generations');
  }
  assert(p.required.length&&p.required.every(tile=>p.installed.some(x=>digest(x.tile)===digest(tile)))&&
    p.installed.every(x=>n.tiles.some(y=>digest(x)===digest(y))),'unmatched collision coverage');
  return {sync:h,gamepad:g,navigation:n.tiles,revision:n.revision,
    metadata:{wanted:meta.wanted,ready:meta.ready_tiles,epoch:meta.epoch},
    colliders:v.static_colliders,chunks:v.chunks,shapeBytes:v.shape_reservation_bytes};
}

function publicationTarget(args,flag) {
  const values=args.flatMap((arg,i)=>arg===flag?[args[i+1]]:
    arg.startsWith(flag+'=')?[arg.slice(flag.length+1)]:[]);
  assert(values.length===1&&/^\d+$/.test(values[0])&&positive(Number(values[0]))&&Number(values[0])<=4096,
    'missing or invalid '+flag);
  return Number(values[0]);
}

// f71639518: the reload gate is observable until the next mutating command.
// No command runs between the reloaded and end marks. The saved mark has no
// startup gate. Its sync digest belongs to the outgoing epoch.
export function restoredProof(saved,s,target) {
  const prior=saved.replay_checkpoint,h=s.replay_checkpoint,r=s.random_streams,t=s.trams.time;
  assert(positive(target)&&target<=4096,'invalid reload target');
  assert(s.replay_startup,'missing restored replay_startup');
  assert.equal(s.replay_startup.target,target,'replay_startup.target differs from launch');
  const mismatch=startupMismatch(s);
  assert(!mismatch,'restored '+mismatch?.field);
  for(const [label,snapshot] of [['saved',saved],['restored',s]]) {
    const sync=snapshot.replay_checkpoint,random=snapshot.random_streams;
    assert(sync,label+' missing replay_checkpoint');
    assert(typeof sync.draw_order_sha256==='string'&&/^[0-9a-f]{64}$/.test(sync.draw_order_sha256),
      label+' invalid replay_checkpoint.draw_order_sha256');
    assert(random?.session,label+' missing random_streams.session');
    verifySession(random.session);
    const transit=random.transit;
    assert(count(transit?.fare_draws)&&count(transit.line_waits)&&(transit.fare_draws===0?
      transit.last_fare_draw===null:Number.isFinite(transit.last_fare_draw)&&
      transit.last_fare_draw>=0&&transit.last_fare_draw<1),label+' invalid random_streams.transit');
  }
  const old=saved.pause_menu.scene_epoch,epoch=old+1;
  assert(positive(old)&&prior?.epoch===old&&prior.version===1&&prior.start_synchronized===true&&
    prior.pending_input===false&&prior.input_owner==='scripted'&&
    [saved.physics.epoch,saved.physics.scene.epoch,saved.trams.epoch,saved.trams.runtime.epoch,
      saved.taxi_mission.runtime.epoch].every(e=>e===old),'stale saved epoch or input');
  assert(h?.epoch===epoch&&s.pause_menu.scene_epoch===epoch&&s.taxi_mission.runtime.epoch===epoch,
    'restored epoch mismatch');
  assert(h.start_synchronized===true,'missing restored replay_checkpoint.start_synchronized');
  assert(prior.world_steps===saved.trams.time.world_steps&&prior.real_frames===saved.trams.time.real_frames&&
    saved.physics.scene.steps===prior.world_steps&&t.world_steps===prior.world_steps&&
    t.real_frames===prior.real_frames&&t.world_time===saved.trams.time.world_time&&
    s.progress.clock===saved.progress.clock,'reload changed session clock');
  assert(s.trams.runtime.driving===false&&s.trams.runtime.vehicle===null&&s.trams.runtime.manual===null&&
    s.trams.runtime.passengers.doors===false&&s.trams.runtime.fault===null,'stale restored tram');
  assert(prior.session_draws===saved.random_streams.session.draws&&
    h.session_draws===r.session.draws&&h.session_draws>prior.session_draws,'stale reload session draws');
  assert.notEqual(h.draw_order_sha256,prior.draw_order_sha256,'stale reload draw order');
  assert.equal(r.place_entropy,saved.random_streams.place_entropy,'reload place entropy');
  assert.equal(s.physics.scene.steps,0,'restored physics.scene.steps');
  assert.equal(s.trams.runtime.world_steps,0,'restored trams.runtime.world_steps');
  assert.equal(s.trams.runtime.real_frames,0,'restored trams.runtime.real_frames');
  assert.equal(s.physics.preparing,false,'restored physics.preparing');
  assert.equal(s.physics.io.upgrade.preparing,false,'restored physics.io.upgrade.preparing');
  for(const key of ['pending_source_pin_bytes','pending_conversion_pin_bytes',
    'pending_prior_scene_reservation_bytes','pending_cook_construction_reservation_bytes'])
    assert.equal(s.physics[key],0,'restored physics.'+key);
  return {...sceneProof(s,true),publication:s.replay_startup,prior,random:r,streaming:s.streaming};
}

function verifyShift({mark,get,inputs,samples,counts},check) {
  const after=name=>inputs[mark(name).commands];
  check('takeover',()=>{
    const arrival=get('arrival'),before=get('before-takeover'),passenger=before.trams.runtime;
    const id=arrival.trams.boardable;
    assert(count(id)&&arrival.trams.runtime.vehicle===null&&after('arrival').cmd.op==='interact');
    const {route}=actor(arrival,id);
    assert(passenger.vehicle===id&&!passenger.driving&&passenger.manual===null&&count(passenger.takeovers));
    assert.deepEqual(actor(before,id).route,route);
    assert.deepEqual(after('before-takeover'),{tick:before.trams.time.world_steps,cmd:{op:'tram',key:'takeover'}});
    const takeovers=passenger.takeovers+1,offer=get('tram-shift-source-offer');
    manual(get('driver'),id,route,takeovers);
    manual(offer,id,route,takeovers);
    assert(inputs.filter(x=>x.cmd.op==='tram'&&x.cmd.key==='takeover').length===1,'takeover count');
    return {id,line:route.line.ref,tick:mark('before-takeover').tick,driverTick:mark('driver').tick};
  });
  const offer=get('tram-shift-source-offer'),id=offer.trams.runtime.vehicle;
  const {route}=actor(offer,id),takeovers=offer.trams.runtime.takeovers;
  const m=offer.taxi_mission.runtime,c=m.progress;
  assert(m.state==='offer'&&m.id==='tram'&&m.plan.pay===0&&m.plan.bonus===0&&m.plan.pickup_limit===240);
  const state={id,route,takeovers,waves:[],run:get(stop(1)).taxi_mission.runtime.run,paid:0,stops:[],
    before:{done:c.tram_done,earned:c.earned,taxi_done:c.done,failed:c.failed,
      money:offer.progress.money,standing:offer.taxi_mission.progress}};
  assert(positive(state.run)&&[c.tram_done,c.earned,c.done,c.failed].every(count));
  assert(inputs.some(x=>x.cmd.op==='mission'&&x.cmd.action==='job'),'missing mission input');
  const doors=inputs.flatMap(({cmd},i)=>door(cmd)?[i]:[]);
  assert.equal(doors.length,5,'five door inputs required');
  for(let i=1;i<=5;i++) {
    const name=stop(i),previous=i===1?'tram-shift-source-offer':stop(i-1);
    const s=get(name),p=s.trams.runtime.passengers;
    manual(s,id,route,takeovers);
    assert(doors[i-1]>=mark(previous).commands&&doors[i-1]<mark(name).commands,'door input outside stop');
    if(i>1) assert(inputs.slice(mark(previous).commands,doors[i-1]).some(x=>
      x.cmd.op==='step'&&x.cmd.input?.throttle===1),'missing manual throttle');
    if(i>=4) {
      const key=i===4?fourth:fifth;
      check(key,()=>{
        assert(mark(key),'missing '+key+' snapshot before command index '+doors[i-1]+' at tick '+inputs[doors[i-1]].tick);
        assert.equal(mark(key).commands,doors[i-1],'not immediately before doors');
        assert.equal(preDoor(get(key),state,i,after(key)),p.at,'closed at another stop');
        return {tick:mark(key).tick,stop:p.at,served:i-1,accrued:state.paid};
      });
    }
    // Only completed inputs can witness a wave. An approach sample (even
    // one at the command tick) or retained zero-step reply cannot open it.
    const d=doors[i-1],at=counts[d][1],end=mark(name).samples;
    assert(inputs[d].tick===at&&samples[at].actors.doors===false,'unsettled door input '+i);
    const wave=samples.slice(at+1,end+1);
    const open=wave.findIndex(x=>x.actors.doors===true);
    const close=wave.findIndex((x,k)=>k>open&&x.actors.doors===false);
    assert(open>=0&&close>open&&p.doors===false&&p.open_capacity_wait===null&&
      samples.slice(mark(previous).samples+1,end+1).every(x=>x.actors.tram===id&&
        x.actors.doors===(x.index>at+open&&x.index<=at+close)),'missing or stale door wave '+i);
    for(const {world:w} of wave.slice(open,close))
      assert(w.job==='tram'&&w.served===i-1&&w.pay===state.paid&&w.money===state.before.money,
        'different shift during opening '+i);
    if(i<5) assert(s.taxi_mission.runtime.state==='on'&&s.taxi_mission.runtime.tram_shift?.open===false);
    assert.equal(observeTramShift(state,s),i===5);
    assert.equal(state.stops.length,i);
    const credit=wave[close].world;
    assert(i===5?credit.money===state.before.money+state.paid:
      credit.job==='tram'&&credit.served===i&&credit.pay===state.paid&&credit.money===state.before.money,
      'different credit at closure '+i);
    state.waves.push({commandTick:at,openTick:wave[open].tick,closeTick:wave[close].tick,closedAt:p.at});
  }
  return state;
}

export function verifyPersistence(state,done,saved,reloaded,end,inputs,receipt) {
  const money=state.before.money+state.paid,counters=done.taxi_mission.runtime.progress;
  assert.equal(observeTramShift(state,done),true);
  assert.equal(saved.progress.money,money);
  assert.deepEqual(saved.taxi_mission.runtime.progress,counters);
  assert.equal(saved.progress.clock,done.progress.clock);
  assert(saved.save.busy===false&&saved.save.last_slot==='hand:2'&&count(done.save.completed)&&
    saved.save.completed>done.save.completed,'missing committed save');
  assert.deepEqual(inputs.filter(x=>x.cmd.op==='save').map(x=>x.cmd),[{op:'save',slot:'hand:2'}]);
  const actions=inputs.filter(x=>x.cmd.op==='saved_games'&&x.cmd.action==='activate');
  assert.equal(actions.length,2,'missing confirmed load');
  const persisted={money,counters,epoch:done.pause_menu.scene_epoch,clock:done.progress.clock};
  assert.equal(saved.pause_menu.scene_epoch,persisted.epoch);
  for(const s of [reloaded,end]) {
    checkReload(s,persisted);
    assert.deepEqual(s.taxi_mission.runtime.progress,counters);
    assert(s.restoring===false&&s.save.busy===false&&s.ground_ready===true,'reload not ready');
  }
  assert.deepEqual(receipt.saved,persisted);
  assert(receipt.id===state.id&&receipt.shift.completed&&receipt.shift.run===state.run&&
    receipt.shift.paid===state.paid&&receipt.shift.done===counters.tram_done&&
    receipt.shift.earned===counters.earned&&receipt.shift.taxi_done===counters.done);
  assert.deepEqual(receipt.shift.stops,state.stops);
}

export function verifyOrder(marks) {
  for(const [i,name] of order.entries()) assert.equal(marks[i]?.name,name,'missing or misplaced '+name);
  assert.equal(marks.length,order.length);
}

function audit(dir,replay,readFile) {
  const read=file=>readFile(join(dir,file),'utf8');
  const load=name=>JSON.parse(read(name+'.json'));
  const tape=name=>read(name+'.jsonl').trimEnd().split('\n').map(line=>JSON.parse(line));
  const result=load('result'),config=load('manifest'),marks=tape('boundaries');
  const checks={},failures=[];
  const declared=config.replay===undefined?false:config.replay;
  function check(name,fn) {
    try {checks[name]=fn()??true;return checks[name];}
    catch(error) {
      checks[name]=false;
      failures.push({name,reason:error.message.slice(0,320)});
    }
  }
  check('order',()=>verifyOrder(marks));
  check('manifest',()=>{
    validate(config);
    assert.deepEqual(result.config,config);
    assert(typeof declared==='boolean'&&(replay===undefined||declared===replay),'wrong tram trial role');
    assert.deepEqual(result.marks,marks);
    assert(config.level==='L2'&&config.pilot==='tram'&&config.map===map&&config.source===source&&
      config.seed===11&&config.runner==='pilot'&&config.ordinaryStart&&config.actors==='full'&&
      config.suppressed.length===0&&result.completed&&result.journeyExercised&&!result.failure&&
      result.version===version&&result.traceVersion===traceVersion&&!result.gaps.length,'incomplete L2 run');
  });
  const inputs=tape('commands'),effective=tape('effective'),batches=tape('batch-trace'),samples=tape('source');
  const counts=[[0,0]];
  check('frames',()=>{
    assert.equal(inputs.length,result.metrics.commands);
    assert.equal(samples[0].index,0);
    assert.equal(batches.length,result.metrics.batches);
    assert.equal(effective.length,result.metrics.completedSteps);
    assert.equal(samples.length,effective.length+1);
    const epoch=load('0-initial').pause_menu.scene_epoch;
    let frame=0,attempt=0,from=0;
    for(const [i,{cmd}] of inputs.entries()) {
      if(cmd.op==='step'||cmd.op==='pad_step') {
        const b=batches[attempt++];
        assert(cmd.dt===1/60&&cmd.count===1&&b.command===i&&b.offset===frame&&b.requested===1&&[0,1].includes(b.completed));
        verifySession(b.rng);
        assert(inputs[i].tick===frame&&b.epoch===epoch&&b.worldSteps===frame+b.completed&&b.realFrames===b.worldSteps,
          'detached tram attempt '+i);
        if(!b.completed)assert(b.reason!=='complete'&&b.lastCompleted===null,'retained attempt published a completion at '+i);
        else {
          assert(b.pending===null&&b.reason==='complete'&&b.sceneSteps===b.worldSteps,
            'unsettled tram completion '+i);
          assert.deepEqual(b.lastCompleted,{rng:b.rng,worldSteps:b.worldSteps,realFrames:b.realFrames},
            'different completed tram frame '+i);
          const e=effective[frame],sample=samples[frame+1];
          assert(b.realFrames===frame+1&&e.index===frame&&sample.index===frame+1&&sample.tick===b.worldSteps&&sample.worldSteps===b.worldSteps&&
            sample.realFrames===b.realFrames&&Number.isFinite(sample.clock));
          assert.deepEqual(e.rng,b.rng);
          assert.deepEqual(sample.rng,b.rng);
          assert.deepEqual(sample.effective,e.controls);
          assert.deepEqual(sample.inputs,sourceActions(inputs.slice(from,i+1)));
          from=i+1;
          frame++;
        }
      }
      counts.push([attempt,frame]);
    }
    assert.equal(attempt,batches.length);
    assert.equal(frame,effective.length);
    return {effective:frame,batches:attempt,commands:inputs.length};
  });
  const states=new Map(),proofs={};
  const get=name=>states.get(name),mark=name=>marks.find(m=>m.name===name);
  for(const [i,m] of marks.entries()) check('snapshot/'+m.name,()=>{
    assert(order.includes(m.name)&&!states.has(m.name),'invalid or duplicate mark');
    const s=load(i+'-'+m.name),t=s.trams.time;
    states.set(m.name,s);
    assert(count(m.commands)&&m.commands>=(marks[i-1]?.commands??0));
    assert.deepEqual(counts[m.commands],[m.batches,m.samples]);
    const cp=boundary(m.name,s,inputs.slice(0,m.commands),effective.slice(0,m.samples));
    assert.deepEqual(m,{...cp,worldSteps:t.world_steps,realFrames:t.real_frames,worldTick:t.world_steps,
      clock:s.progress.clock,draws:s.random_streams.session.draws,commands:m.commands,batches:m.batches,samples:m.samples},
      'inconsistent raw evidence at '+m.name);
    if(order.indexOf(m.name)<=order.indexOf('saved')) {
      tramSample(s);
      const h=s.replay_checkpoint;
      assert(h?.start_synchronized===true&&h.epoch===get('initial').pause_menu.scene_epoch&&
        h.world_steps===m.worldSteps&&h.real_frames===m.realFrames,'detached T15 owner at '+m.name);
      const sample=samples[m.samples];
      assert(sample.tick===m.worldSteps&&sample.realFrames===m.realFrames&&sample.clock===m.clock,
        'recorded clock differs at '+m.name);
      // A non-step command may consume RNG. Bind the actual step to its
      // source sample separately from the boundary's own draw evidence.
      if(['before-takeover',fourth,fifth].includes(m.name)) {
        const last=batches[m.batches-1];
        assert(last.completed===1&&last.pending===null&&last.epoch===s.physics.scene.epoch&&
          last.sceneSteps===m.worldSteps&&last.worldSteps===m.worldSteps&&last.realFrames===m.realFrames,
          'not a settled pre-input frame');
        assert.deepEqual(last.rng,s.random_streams.session,'pre-input RNG differs');
      }
    }
    if(i===0) {
      assert.equal(startupMismatch(s),null);
      assert(s.native_build.commit===config.build&&t.world_steps===0&&t.real_frames===0&&
        s.progress.clock===config.clock&&s.replay_checkpoint?.start_synchronized===true,'unverified startup');
      proofs.initial={startup:s.replay_startup,sync:s.replay_checkpoint};
    }
    if(['before-takeover',fourth,fifth].includes(m.name)) proofs[m.name]=tramProof(s);
  });
  check('end-count',()=>assert.equal(marks.at(-1).commands,inputs.length));
  check('payout',()=>{
    const state=verifyShift({mark,get,inputs,samples,counts},check);
    const done=get('tram-shift-source-done');
    assert.equal(observeTramShift(state,done),true);
    // Source samples carry the door bit and served count. Only the closure
    // snapshot names the stop. These observations confer no replay credit.
    checks.observedWaves=state.waves;
    assert(result.receipt?.shift,'missing final shift receipt');
    assert.equal(result.receipt.id,state.id);
    assert.equal(result.receipt.shift.run,state.run);
    assert.deepEqual(result.receipt.shift.stops,state.stops);
    assert.equal(result.receipt.shift.paid,state.paid);
    return {stops:state.stops.length,paid:state.paid,money:done.progress.money};
  });
  check('persistence',()=>{
    // Recheck the recorded transaction against the raw done/save/reload
    // observations independently of whether every approach was captured.
    const offer=get('tram-shift-source-offer'),c=offer.taxi_mission.runtime.progress;
    assert(result.receipt?.shift,'missing final shift receipt');
    const {id,shift}=result.receipt;
    assert(shift.stops.length===5&&positive(shift.paid));
    const state={id,run:shift.run,stops:shift.stops,paid:shift.paid,before:{
      done:c.tram_done,earned:c.earned,taxi_done:c.done,failed:c.failed,
      money:offer.progress.money,standing:offer.taxi_mission.progress}};
    verifyPersistence(state,get('tram-shift-source-done'),get('saved'),get('reloaded'),get('end'),inputs,result.receipt);
    return {money:get('reloaded').progress.money,epoch:get('reloaded').pause_menu.scene_epoch};
  });
  check('restored-values',()=>{
    const saved=get('saved'),s=get('reloaded');
    assert(saved&&s,'missing saved or reloaded mark');
    checkReload(s,{epoch:saved.pause_menu.scene_epoch,clock:saved.progress.clock,
      money:saved.progress.money,counters:saved.taxi_mission.runtime.progress});
    return {epoch:s.pause_menu.scene_epoch,money:s.progress.money,clock:s.progress.clock};
  });
  const targets=check('launch-publications',()=>{
    const {args}=JSON.parse(readFile(join(dir,'..','owner.json'),'utf8'));
    const startup=publicationTarget(args,'--test-startup-publications');
    assert.equal(get('initial').replay_startup.target,startup,'initial publication target');
    return {startup,reload:publicationTarget(args,'--test-reload-publications')};
  });
  check('restored-sync',()=>{
    const saved=get('saved'),s=get('reloaded');
    assert(s?.replay_startup,'missing restored replay_startup');
    assert(targets,'missing launch publication evidence');
    assert.equal(saved.pause_menu.scene_epoch,get('initial').pause_menu.scene_epoch,'unexpected intervening epoch');
    const proof=restoredProof(saved,s,targets.reload);
    const end=restoredProof(saved,get('end'),targets.reload);
    assert.deepEqual(end,proof,'restored evidence changed without input');
    assert.equal(mark('reloaded').commands,mark('end').commands,'input after reload');
    proofs.restored=proof;
    return {epoch:proof.sync.epoch,published:proof.publication.published,draws:proof.sync.session_draws};
  });
  return {diagnosticOnly:true,role:declared===true?'replay':declared===false?'control':null,checks,failures,comparison:{conditions:conditions(config),marks,proofs,receipt:result.receipt,
    batches:digest(batches),samples:digest(samples)}};
}

export function diagnoseTram(dir,read=readFileSync) {
  // A single trial can be inspected in either role. Only compareTram binds
  // it to an independent control and verifies equality through the end.
  const {role,checks,failures}=audit(dir,undefined,read);
  return {diagnosticOnly:true,role,checks,failures};
}

function owner(dir,read) {
  const {digest,pid,started,args}=JSON.parse(read(join(dir,'..','owner.json'),'utf8'));
  const index=args.indexOf('--save-dir');
  assert(index>=0&&args.lastIndexOf('--save-dir')===index&&args[index+1]&&
    positive(pid)&&positive(started)&&typeof digest==='string'&&/^[a-f0-9]{64}$/.test(digest),
    'missing trial owner identity');
  return {digest,pid,started,profile:win32.resolve(args[index+1]).toLowerCase()};
}

export function compareTram(control,replay,read=readFileSync) {
  const path=read===readFileSync?realpathSync:resolve;
  assert.notEqual(path(control),path(replay),'same trial');
  const left=owner(control,read),right=owner(replay,read);
  assert.equal(left.digest,right.digest,'different player builds');
  assert(left.started!==right.started&&left.profile!==right.profile,'copied launch or profile identity');
  const a=audit(control,false,read),b=audit(replay,true,read);
  assert.deepEqual(a.failures,[],'invalid control');
  assert.deepEqual(b.failures,[],'invalid replay');
  assert.deepEqual(b.comparison,a.comparison,'tram control and replay diverge');
  return {diagnosticOnly:true,version:'sop-tram-doors/1',method:'known-start input replay',
    checkedThrough:'end',id:a.comparison.receipt.id,stops:a.comparison.receipt.shift.stops,
    paid:a.comparison.receipt.shift.paid};
}

if(import.meta.main) {
  assert([3,4].includes(process.argv.length),'usage: node tram-checkpoint.mjs trial | control/trial replay/trial');
  const report=process.argv.length===3?diagnoseTram(process.argv[2]):compareTram(...process.argv.slice(2));
  console.log(JSON.stringify(report,null,2));
  if(report.failures?.length) process.exitCode=1;
}
