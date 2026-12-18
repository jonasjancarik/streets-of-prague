// Frozen L2 input replays only. No driver, restore, or qualification path.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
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

export function tramProof(s) {
  const p=s.physics,v=p.scene,t=s.trams.time,h=s.replay_checkpoint,n=s.navigation,g=s.gamepad;
  const r=s.random_streams;
  verifySession(r.session);
  assert(positive(t.world_steps)&&t.world_steps===t.real_frames&&v.steps===t.world_steps&&
    Number.isFinite(t.world_time)&&Number.isFinite(s.progress.clock)&&t.pending===null&&
    t.fixed_remainder_s===0&&s.trams.hold===null&&s.trams.runtime.world_steps===t.world_steps&&
    s.trams.runtime.real_frames===t.real_frames,'incomplete frame or clock');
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
  assert(p.r2_requested&&p.r2_ready&&p.r2?.active&&p.r2.pending_contacts===false&&
    p.r2.pending_knock_confirmation===0&&p.ready&&p.world_ready&&p.error===null&&v.fault===false&&
    positive(v.static_colliders)&&positive(v.chunks)&&positive(v.shape_reservation_bytes)&&
    p.held_source_prefix===false&&p.r2_consumer_wait===null&&p.preparing===false&&
    p.io.upgrade.pending===null&&[p.pending_source_pin_bytes,p.pending_conversion_pin_bytes,
      p.pending_prior_scene_reservation_bytes,p.pending_cook_construction_reservation_bytes].every(x=>x===0),
    'unsettled Rapier state');
  const stream=s.streaming,pictures=s.trams.runtime.pictures;
  assert(stream.pending_jobs===0&&stream.required_missing===0&&stream.failed===0&&
    [stream.cpu_bytes,stream.gpu_bytes,stream.external_gpu_bytes].every(count)&&
    positive(pictures.published)&&pictures.missing===null&&n.pending_tiles===0&&n.failed_tiles===0&&
    count(n.revision)&&n.ready_tiles===n.tiles.length&&n.city_hold===null&&n.errors.length===0,
    'unsettled streaming or navigation');
  for(const rows of [n.tiles,p.installed]) {
    assert(rows.length&&rows.every(x=>Array.isArray(x.tile)&&x.tile.length===2&&
      x.tile.every(Number.isSafeInteger)&&positive(x.generation))&&
      new Set(rows.map(x=>x.tile.join(','))).size===rows.length,'missing tile generations');
  }
  assert(p.required.length&&p.required.every(tile=>p.installed.some(x=>digest(x.tile)===digest(tile)))&&
    p.installed.every(x=>n.tiles.some(y=>digest(x)===digest(y))),'unmatched collision coverage');
  return {sync:h,gamepad:g,navigation:n.tiles,revision:n.revision,
    colliders:v.static_colliders,chunks:v.chunks,shapeBytes:v.shape_reservation_bytes};
}

export function verifyShift({marks,states,inputs,samples}) {
  const pos=name=>order.indexOf(name),get=name=>states[pos(name)],mark=name=>marks[pos(name)];
  const after=name=>inputs[mark(name).commands];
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
  const m=offer.taxi_mission.runtime,c=m.progress;
  assert(m.state==='offer'&&m.id==='tram'&&m.plan.pay===0&&m.plan.bonus===0&&m.plan.pickup_limit===240);
  const state={id,route,takeovers,run:get(stop(1)).taxi_mission.runtime.run,paid:0,stops:[],
    before:{done:c.tram_done,earned:c.earned,taxi_done:c.done,failed:c.failed,
      money:offer.progress.money,standing:offer.taxi_mission.progress}};
  assert(positive(state.run)&&[c.tram_done,c.earned,c.done,c.failed].every(count));
  assert(inputs.some(x=>x.cmd.op==='mission'&&x.cmd.action==='job'),'missing mission input');
  assert(inputs.filter(x=>x.cmd.op==='tram'&&x.cmd.key==='takeover').length===1,'takeover count');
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
      assert.equal(mark(key).commands,doors[i-1],'not immediately before doors');
      assert.equal(preDoor(get(key),state,i,after(key)),p.at,'closed at another stop');
    }
    const wave=samples.slice(mark(previous).samples+1,mark(name).samples+1);
    assert(wave.every(x=>x.actors.tram===id)&&wave.some(x=>x.actors.doors===true&&x.world.job==='tram')&&
      wave.at(-1)?.actors.doors===false&&p.doors===false&&p.open_capacity_wait===null,'missing door wave');
    if(i<5) assert(s.taxi_mission.runtime.state==='on'&&s.taxi_mission.runtime.tram_shift?.open===false);
    assert.equal(observeTramShift(state,s),i===5);
    assert.equal(state.stops.length,i);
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
  verifyOrder(marks);
  validate(config);
  assert.deepEqual(result.config,config);
  assert.deepEqual(result.marks,marks);
  assert(config.level==='L2'&&config.pilot==='tram'&&config.map===map&&config.source===source&&
    config.seed===11&&config.runner==='pilot'&&Boolean(config.replay)===replay&&config.ordinaryStart&&config.actors==='full'&&
    config.suppressed.length===0&&result.completed&&result.journeyExercised&&!result.failure&&
    result.version===version&&result.traceVersion===traceVersion&&!result.gaps.length,'incomplete L2 run');
  const inputs=tape('commands'),effective=tape('effective'),batches=tape('batch-trace'),samples=tape('source');
  assert.equal(inputs.length,result.metrics.commands);
  assert.equal(samples[0].index,0);
  assert.equal(batches.length,result.metrics.batches);
  assert.equal(effective.length,result.metrics.completedSteps);
  assert.equal(samples.length,effective.length+1);
  let frame=0,attempt=0,from=0;
  const counts=[[0,0]];
  for(const [i,{cmd}] of inputs.entries()) {
    if(cmd.op==='step'||cmd.op==='pad_step') {
      const b=batches[attempt++];
      assert(cmd.dt===1/60&&cmd.count===1&&b.command===i&&b.offset===frame&&b.requested===1&&[0,1].includes(b.completed));
      verifySession(b.rng);
      if(b.completed) {
        const e=effective[frame],sample=samples[frame+1];
        assert(b.realFrames===frame+1&&e.index===frame&&sample.index===frame+1&&sample.tick===b.worldSteps&&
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
  const states=[],proofs={};
  for(const [i,m] of marks.entries()) {
    const s=load(i+'-'+m.name),t=s.trams.time;
    states.push(s);
    assert(count(m.commands)&&m.commands>=(marks[i-1]?.commands??0));
    assert.deepEqual(counts[m.commands],[m.batches,m.samples]);
    const cp=boundary(m.name,s,inputs.slice(0,m.commands),effective.slice(0,m.samples));
    assert.deepEqual(m,{...cp,worldSteps:t.world_steps,realFrames:t.real_frames,worldTick:t.world_steps,
      clock:s.progress.clock,draws:s.random_streams.session.draws,commands:m.commands,batches:m.batches,samples:m.samples},
      'inconsistent raw evidence at '+m.name);
    if(i<=order.indexOf('saved')) {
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
  }
  assert.equal(marks.at(-1).commands,inputs.length);
  const state=verifyShift({marks,states,inputs,samples});
  verifyPersistence(state,...states.slice(-4),inputs,result.receipt);
  return {conditions:conditions(config),marks,proofs,receipt:result.receipt,
    batches:digest(batches),samples:digest(samples)};
}

export function compareTram(control,replay,read=readFileSync) {
  const a=audit(control,false,read),b=audit(replay,true,read);
  assert.deepEqual(b,a,'tram control and replay diverge');
  return {diagnosticOnly:true,version:'sop-tram-doors/1',method:'known-start input replay',
    checkedThrough:'end',id:a.receipt.id,stops:a.receipt.shift.stops,paid:a.receipt.shift.paid};
}

if(import.meta.main) {
  assert.equal(process.argv.length,4,'usage: node tram-checkpoint.mjs control/trial replay/trial');
  console.log(JSON.stringify(compareTram(...process.argv.slice(2)),null,2));
}
