// Frozen Anděl → Bozděchova receipts. No player commands or checkpoint reconstruction.
import assert from 'node:assert/strict';
import {readFileSync,realpathSync} from 'node:fs';
import {join,win32} from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';
import {version,boundary,checkArrival,digest,map,source,unresolved} from './oracle.mjs';
import {differentField,startupMismatch} from './taxi-checkpoint.mjs';
import {tramProof} from './tram-checkpoint.mjs';
import {conditions,routeRecord,validate} from './session.mjs';
import {traceVersion,sourceActions} from './trace.mjs';
import {verifySession} from '../rust-replay-checkpoint.mjs';

const pin={name:'Bozděchova',point:[-4398.8,1187.7]};
const xy=w=>[w.x,w.y];
const distance=w=>Math.hypot(w.x-pin.point[0],w.y-pin.point[1]);
const point=p=>Array.isArray(p)&&p.length===2&&p.every(Number.isFinite);
const foot=s=>s.game.driving===false&&s.game.boarding.play===null&&s.game.paused===false&&
  s.game.walker.flight===null&&s.game.view==='eye'&&s.satnav.walking===true&&s.satnav.driving===false;
const readFile=path=>readFileSync(path,'utf8');

// Startup and late obstruction samples do not run the full settled scene
// check. Require the same positive input evidence at these observations.
function scriptedOwner(s,tick) {
  const h=s.replay_checkpoint,p=s.pointer_ui;
  assert(h?.input_owner==='scripted'&&h.pending_input===false&&p?.focused===true&&
    p.pressed===false&&p.panel==='none'&&s.gamepad?.using===false&&
    s.game?.paused===false&&s.start_screen?.open===false,
    'unproven pedestrian input owner at tick '+tick);
}

// Foot and tram share the same settled L2 scene, real Rapier and owner checks.
function settled(s,tick,{commands,effective,batches,samples,epoch}) {
  const proof=tramProof(s),h=proof.sync,r=s.random_streams,n=s.satnav;
  const index=batches.findIndex(x=>x.completed===1&&x.realFrames===tick);
  const b=batches[index],sample=samples[tick],e=effective[tick-1];
  assert(foot(s)&&epoch===h.epoch&&h.world_steps===tick&&b?.epoch===epoch&&
    b.worldSteps===tick&&b.sceneSteps===tick&&b.offset===tick-1&&b.pending===null&&
    b.prefix===null&&b.wait===null&&b.held===false&&b.tramHold===null&&
    b.requested===1&&b.reason==='complete'&&s.batch.completed===1&&s.batch.requested===1,
    'not a settled pedestrian step');
  assert(sample.index===tick&&sample.tick===tick&&sample.realFrames===tick&&sample.worldSteps===tick&&
    sample.clock===s.progress.clock&&sample.world.driving===false&&sample.actors.tram===null&&
    sample.actors.cab===null&&sample.world.arrivals===n.arrivals&&e.index===tick-1,'different foot sample');
  assert.deepEqual(sample.world.goal,n.goal?.point??null);
  assert.deepEqual(sample.actors.walker,[...xy(s.game.walker),s.game.walker.h]);
  assert.deepEqual(sample.rng,r.session);
  assert.deepEqual(sample.transit,r.transit);
  assert.equal(sample.entropy,r.place_entropy);
  assert.deepEqual(b.rng,r.session);
  assert.deepEqual(e.rng,r.session);
  assert.deepEqual(sample.effective,e.controls);
  assert.deepEqual(s.batch.controls_draws_state,[[e.controls,r.session.draws,r.session.state]]);
  const input=commands[b.command];
  assert(input.tick===tick-1&&input.cmd.op==='step'&&input.cmd.count===1&&input.cmd.dt===1/60);
  assert.deepEqual(sample.inputs.at(-1),input);
  const cp=boundary('foot-'+tick,s,commands.slice(0,b.command+1),effective.slice(0,tick));
  return {tick,epoch,command:b.command,clock:sample.clock,walker:xy(s.game.walker),
    revision:s.navigation.revision,sync:h,scene:digest(proof),checkpoint:digest(cp),
    tape:digest([batches.slice(0,index+1),samples.slice(0,tick+1)])};
}

function livePin(s,before) {
  const n=s.satnav;
  assert.deepEqual(n.goal,pin);
  assert.deepEqual(n.target,{...pin,job:false});
  assert(n.arrivals===before&&n.shown===true&&n.hold===null&&n.walking_search===false&&
    Number.isInteger(n.revision)&&n.revision===s.navigation.revision&&Number.isFinite(n.length)&&
    Number.isFinite(n.station)&&n.length>=0&&n.station>=0&&n.station<=n.length&&
    typeof n.reached==='boolean'&&Number.isFinite(n.pin_distance)&&
    Math.abs(distance(s.game.walker)-n.pin_distance)<1e-8,'missing live walking line');
  return n;
}

export function junctionProof(s,tape,retained,before) {
  const proof=settled(s,160,tape);
  const n=livePin(s,before);
  assert(retained.revision===n.revision&&retained.tick<=160&&retained.digest&&
    n.reached&&distance(s.game.walker)>7,'unbound retained route');
  return {...proof,retained};
}

// A separate read-only WalkRoute response at t164 must not replace the path
// used by the steering helper. Main returns Status with walk_route appended.
export function freshRoute(s,response) {
  assert(s.trams.time.world_steps===164&&response.trams.time.world_steps===164);
  assert.deepEqual(tramProof(response),tramProof(s));
  assert.deepEqual(boundary('query',response,[],[]),boundary('query',s,[],[]));
  const route=response.walk_route;
  assert(route?.state==='ready'&&route.profile==='native_known_foot'&&route.revision===s.navigation.revision&&
    route.start_access===true&&route.points.length>0&&route.points.every(point)&&
    route.points.length===route.stations.length&&typeof route.reached==='boolean'&&
    typeof route.nearest_path==='boolean','missing fresh route');
  assert.deepEqual(xy(route.from),xy(s.game.walker));
  assert.deepEqual(xy(route.goal),pin.point);
  return {tick:164,revision:route.revision,from:xy(route.from),first:route.points[0],
    reached:route.reached,nearest:route.nearest_path,digest:digest(route),geometry:digest(route.points)};
}

// The native observer appends a query to the completed Step itself. Both files
// must contain that same reply. A separate WalkRoute command is a different proof.
export function junctionQuery(s,response,tape,before,actual,args,retained) {
  const atQuery=settled(s,164,tape);
  const n=livePin(s,before);
  assert.equal(n.revision,retained.revision,'retained revision changed');
  const steps=actual.filter(x=>x.cmd.op==='step'&&x.completed===1&&x.tick===164);
  const [step]=steps;
  assert(steps.length===1&&step.frames===164&&step.epoch===tape.epoch,'missing unique t164 step');
  assert.deepEqual(step.cmd,tape.commands[atQuery.command].cmd);
  const queries=actual.filter(x=>x.diagnostic==='junction-164-fresh');
  assert(!actual.some(x=>x.tick===164&&x.cmd.op==='walk_route'&&!queries.includes(x)),
    'extra t164 route command');
  const flag='--test-walk-query-step';
  const options=args.filter(x=>x===flag||x.startsWith(flag+'='));
  if(options.length) {
    assert.deepEqual(options,[flag]);
    assert.equal(args[args.indexOf(flag)+1],'164','wrong observer step');
    assert(!queries.length,'duplicate explicit diagnostic');
    assert.deepEqual(s.replay_walk_query,{world_steps:164,epoch:tape.epoch,x:pin.point[0],y:pin.point[1]});
    assert(same(s,response),'detached t164 response');
    assert(s.walk_route&&Number.isFinite(s.walk_route.length)&&s.walk_route.length>=0&&
      s.walk_route.stations.every((x,i,a)=>Number.isFinite(x)&&(i?x>=a[i-1]:x===0))&&
      s.walk_route.stations.at(-1)===s.walk_route.length,'invalid fresh stations');
  } else {
    assert(!('replay_walk_query' in s)&&!('walk_route' in s)&&!('replay_walk_query' in response),
      'unexpected inline diagnostic');
    const [query]=queries;
    assert(queries.length===1&&query.tick===164&&query.frames===164&&query.epoch===tape.epoch&&
      actual[actual.indexOf(step)+1]===query,'missing immediate t164 diagnostic');
    assert.deepEqual(query.cmd,{op:'walk_route',x:pin.point[0],y:pin.point[1]});
  }
  return {...freshRoute(s,response),method:options.length?'step':'explicit',atQuery};
}

// ce295e034 satnav.ts tests the previous line station against this frame's
// player position before dropping the line. Never use walk_route here.
export function insidePickedRadius(metres,{station,length,reached}) {
  assert(Number.isFinite(metres)&&metres>=0&&Number.isFinite(station)&&Number.isFinite(length)&&
    length>=station&&station>=0&&typeof reached==='boolean','missing live arrival inputs');
  return metres<7&&(metres<2.5||(reached&&length-station<12));
}

export function arrivalTransition(previous,current,tape,before) {
  assert(previous&&current,'missing adjacent arrival steps');
  const tick=current.trams.time.world_steps;
  assert(tick>160&&tick===tape.effective.length,'missing final arrival step');
  const prior=settled(previous,tick-1,tape),event=settled(current,tick,tape);
  const n=livePin(previous,before),after=current.satnav;
  assert(n.nearest_path!==true&&n.plans===after.plans&&n.revision===after.revision&&
    current.navigation.revision===n.revision,'arrival route changed');
  assert(event.clock>prior.clock&&event.sync.session_draws>=prior.sync.session_draws&&
    (event.sync.session_draws===prior.sync.session_draws)===(event.sync.draw_order_sha256===prior.sync.draw_order_sha256),
    'discontinuous arrival clock or RNG');
  assert.deepEqual(current.batch.post_tick_foot_probes.from,prior.walker);
  assert.deepEqual(current.batch.post_tick_foot_probes.to,event.walker);
  assert(event.command===prior.command+1&&tape.samples[tick].inputs.length===1,
    'intervening command or retry at arrival');
  assert(after.goal===null&&after.target===null&&
    after.arrivals===before+1&&after.last_arrival==='picked'&&
    (after.arrival_notice===null||after.arrival_notice?.arrival==='picked'),'missing new picked event');
  const metres=distance(current.game.walker),remaining=n.length-n.station;
  assert(insidePickedRadius(metres,n),'outside live walking arrival predicate');
  checkArrival(current,pin.point,before);
  return {prior,event,metres,remaining,station:n.station,length:n.length,reached:n.reached};
}

export function pickedArrival(s,before,route,transition=null) {
  const notice=s.satnav.arrival_notice;
  assert(foot(s)&&s.satnav.target===null&&(notice?.arrival==='picked'||(notice===null&&
    transition?.event.tick===s.trams.time.world_steps&&same(transition.event.walker,xy(s.game.walker)))),
    'missing picked notice or authoritative event');
  checkArrival(s,pin.point,before);
  assert(route.reached===true&&route.nearest_path===false&&same(route.points.at(-1),pin.point),
    'nearest path is not a picked arrival');
  // ce295e034 satnav.ts drops its line on arrival. The helper route cannot
  // substitute for the live satnav station in the <12 m remaining branch.
  const metres=distance(s.game.walker);
  return {metres,insideDirectRadius:metres<2.5,
    stationAtDecision:transition?.station??'not present in post-arrival status'};
}

function probes(row,previous) {
  const {ground:g,walk:w,rest}=row;
  assert(point(g.from)&&point(g.to)&&Number.isFinite(g.height)&&g.level===0&&
    [w.vx,w.vy,w.h,w.speed].every(Number.isFinite)&&w.flight===null,'missing walker evidence');
  assert.deepEqual(g.from,previous);
  assert.deepEqual(g.to,xy(w));
  // native_scripted_batch.rs re-samples the ground AFTER the step. These
  // five positions follow people.ts blocked, not an in-solver attribution.
  assert.deepEqual(g.x.point,[g.from[0]+w.vx*rest.dt,g.from[1]]);
  assert.deepEqual(g.y.point,[w.x,g.from[1]+w.vy*rest.dt]);
  const hits=probe=>{
    assert(typeof probe.fence==='boolean'&&probe.cell_doorstep.length===5&&
      probe.cell_doorstep.every(cell=>Array.isArray(cell)&&cell.length===2&&Number.isInteger(cell[0])&&
        cell[0]>=0&&cell[0]<=255&&typeof cell[1]==='boolean'),'missing 0.3 m stencil');
    return probe.cell_doorstep.flatMap(([value,doorstep],i)=>value?[{offset:['centre','+x','-x','+y','-y'][i],value,doorstep}]:[]);
  };
  return {x:hits(g.x),y:hits(g.y),fences:[g.x.fence,g.y.fence]};
}

export function blockedSegment(axes,samples,revision,before) {
  assert(axes.length&&axes[0].tick<=151&&axes.at(-1).tick===405,'missing junction window');
  // Start one frame before first Y contact. Earlier post-tick samples can
  // describe retries of already-solved frames (R1192A t122), not the move.
  const window=axes.filter(x=>x.tick>=151);
  let lastMoving,firstY,firstBoth,stationary=0;
  for(const [i,row] of window.entries()) {
    const {tick,walk,rest,satnav:n,session}=row,s=samples[tick],prior=samples[tick-1];
    assert(tick===151+i&&s.index===tick&&s.tick===tick&&s.realFrames===tick&&
      s.world.driving===false&&s.actors.tram===null&&s.actors.cab===null,'missing pedestrian frame');
    assert.deepEqual(s.actors.walker,[walk.x,walk.y,walk.h]);
    assert.deepEqual(s.rng,session);
    assert.deepEqual(s.world.goal,pin.point);
    assert.deepEqual(n.goal,pin);
    assert(row.revision===revision&&n.revision===revision&&n.walking===true&&n.driving===false&&
      n.shown===true&&n.reached===true&&n.hold===null&&n.arrivals===before&&s.world.arrivals===before&&
      distance(walk)>7&&Number.isFinite(n.station),'route changed or arrival occurred');
    assert.deepEqual(s.inputs.at(-1),{tick:tick-1,cmd:{op:'step',...rest}});
    assert(rest.dt===1/60&&rest.count===1&&rest.input.throttle>0&&
      s.effective.throttle===rest.input.throttle&&s.effective.run===rest.input.run&&
      s.effective.steer===0&&s.effective.jump===false,'different effective steering');
    const stencil=probes(row,prior.actors.walker.slice(0,2));
    if(stencil.y.length) firstY??=tick;
    if(stencil.x.length&&stencil.y.length) firstBoth??=tick;
    if(!same(row.ground.from,row.ground.to)) {
      lastMoving={tick,command:s.inputs.at(-1),effective:s.effective,clock:s.clock,rng:session,
        from:row.ground.from,to:row.ground.to,heading:walk.h,velocity:[walk.vx,walk.vy]};
      stationary=0;
    } else stationary++;
    if(tick>=163) {
      assert.deepEqual(stencil,{x:[{offset:'-y',value:255,doorstep:true}],
        y:[{offset:'+x',value:255,doorstep:true}],fences:[false,false]},'different obstruction');
      assert(walk.vx>0&&walk.vy<0&&walk.speed>0&&same(row.ground.from,row.ground.to),'movement resumed');
    }
  }
  assert(lastMoving?.tick===162&&firstY===152&&firstBoth===163&&stationary===243,'different stalled segment');
  const end=axes.at(-1),turn=samples[165].inputs[0];
  assert(turn.tick===164&&turn.cmd.op==='orbit'&&Number.isFinite(turn.cmd.yaw),'missing steering adjustment');
  return {probeStart:151,lastMoving,firstY,firstBoth,stationary,turn,stencil:probes(end,xy(end.walk)),
    finalTick:end.tick,heading:end.walk.h,velocity:[end.walk.vx,end.walk.vy],station:end.satnav.station,
    distance:distance(end.walk),rng:end.session};
}

// rust-courier-walk.mjs chooses one target and one input per helper batch.
// L2 splits the batch into single-frame attempts, not new steering decisions.
export function obstructionSteering(way,walk,{samples,commands}) {
  const radius=.2,[connector,target]=way.points;
  assert(way.points.length>2&&walk.queries===1&&walk.way_revision===way.revision&&
    walk.waypoint_index===1&&walk.detours.length===0,'different retained approach');
  assert.deepEqual(walk.goal,pin.point);
  assert.deepEqual(walk.target,target);
  const position=t=>samples[t].actors.walker.slice(0,2);
  const gap=(t,[x,y])=>Math.hypot(x-position(t)[0],y-position(t)[1]);
  const decision=(tick,point)=>{
    const [x,y,h]=samples[tick].actors.walker;
    const angle=Math.atan2(point[1]-y,point[0]-x)-h;
    const yaw=Math.atan2(Math.sin(angle),Math.cos(angle)),d=gap(tick,point);
    return {tick,yaw,d,input:{throttle:d<1?.4:.8,run:d>3&&gap(tick,pin.point)>14}};
  };
  const checkpoints=walk.controls.filter(x=>x.steps===164);
  assert.equal(checkpoints.length,1,'missing unique obstruction batch');
  const [batch]=checkpoints,start=batch.steps-batch.count;
  assert(batch.count===60&&batch.index===1,'wrong obstruction batch');
  assert.deepEqual(batch.before,position(start));
  assert.deepEqual(batch.after,position(batch.steps));
  assert.deepEqual(batch.target,target);
  const turn=samples.findIndex((_,i)=>gap(i,connector)<radius);
  assert.equal(turn,start-1,'turned before or after connector entry');
  const first=decision(0,connector),change=decision(turn,target),cruise=decision(start,target),
    correction=decision(batch.steps,target);
  assert(Math.abs(change.yaw)>1e-4&&Math.abs(cruise.yaw)<=1e-4&&Math.abs(correction.yaw)>1e-4);
  const orbits=[first,change,correction].map(({tick,yaw})=>({tick,cmd:{op:'orbit',yaw,pitch:0}}));
  assert.deepEqual(commands.filter(x=>x.cmd.op==='orbit'&&x.tick<=batch.steps),orbits,'different approach orbit');
  assert.deepEqual(batch.input,cruise.input);
  assert.equal(batch.heading,samples[batch.steps].actors.walker[2]);
  for(const record of walk.controls.filter(c=>c.steps<=batch.steps)) {
    assert.equal(record.index,record.steps<=turn?0:1);
    assert.deepEqual(record.target,way.points[record.index]);
  }
  for(const {tick,cmd:{yaw}} of orbits)
    assert.equal(samples[tick+1].actors.walker[2],samples[tick].actors.walker[2]+yaw,'different orbit heading');
  for(let t=turn;t<=batch.steps;t++) {
    const next=samples[t+1],orbit=orbits.find(o=>o.tick===t);
    const {input}=t===turn?change:t===batch.steps?correction:cruise;
    const step={tick:t,cmd:{op:'step',dt:1/60,count:1,input}};
    assert.deepEqual(next.inputs,orbit?[orbit,step]:[step],'wrong approach input at '+t);
    assert.deepEqual(next.effective,{...input,aim:null,cap:null,handbrake:false,jump:false,
      steer:0,strafe:false},'wrong effective steering at '+t);
    if(t<batch.steps) assert.equal(next.actors.walker[2],batch.heading,'heading drift at '+t);
  }
  for(const {tick,cmd} of commands.filter(x=>x.tick>=turn&&x.tick<=batch.steps&&x.cmd.op==='step'))
    assert.deepEqual(cmd,samples[tick+1].inputs.at(-1).cmd,'changed retry input');
  return {connector,radius,turn,previousGap:gap(turn-1,connector),turnGap:gap(turn,connector),
    index:batch.index,target,firstFrame:start+1,lastFrame:batch.steps,heading:batch.heading,
    input:batch.input,orbits,remaining:correction.d,revision:way.revision};
}

// A helper record stores response owners, never the incoming Step's tile set.
// A wanted metadata list alone says nothing about pending work.
function ownership({tiles,metadata,retired_revision}) {
  const members=new Map(),wanted=new Set();
  for(const {tile,generation} of tiles) {
    assert(point(tile)&&tile.every(Number.isSafeInteger)&&!members.has(String(tile))&&
      Number.isSafeInteger(generation)&&generation>=0,'invalid navigation tile');
    members.set(String(tile),generation);
  }
  for(const tile of metadata) {
    assert(point(tile)&&tile.every(Number.isSafeInteger)&&!wanted.has(String(tile)),'invalid wanted metadata');
    wanted.add(String(tile));
  }
  assert(members.size&&Number.isSafeInteger(retired_revision));
  return {members,wanted,hash:digest({tiles,metadata,retired_revision})};
}

function ownerDelta(previous,current) {
  const added=(a,b)=>[...a.keys()].filter(k=>!b.has(k));
  const a=previous.members,b=current.members;
  return {added:added(b,a),removed:added(a,b),generations:[...a].flatMap(([tile,from])=>
    b.has(tile)&&b.get(tile)!==from?[{tile,from,to:b.get(tile)}]:[]),
    wantedAdded:added(current.wanted,previous.wanted),wantedRemoved:added(previous.wanted,current.wanted)};
}

export function navigationObservation(s,tick) {
  const n=s.navigation,m=n.metadata,p=s.satnav;
  assert.equal(s.trams.time.world_steps,tick);
  assert.deepEqual(p.goal,pin);
  assert(Number.isSafeInteger(n.revision)&&Number.isSafeInteger(p.revision)&&Number.isSafeInteger(p.plans));
  const owners={tiles:n.tiles,metadata:m.wanted,retired_revision:n.retired_revision};
  const settled=m.ready===true&&m.pending===null&&m.pending_jobs===0&&n.pending_tiles===0&&
    n.city_deferred_metadata===false&&m.backpressure===false&&m.errors?.length===0&&
    m.wanted.every(tile=>m.ready_tiles?.some(t=>same(t,tile)));
  return {tick,revision:n.revision,retired:n.retired_revision,ownerHash:ownership(owners).hash,
    satnav:{revision:p.revision,plans:p.plans},metadata:{settled,pending:m.pending,pendingJobs:m.pending_jobs,
      pendingTiles:n.pending_tiles,deferred:n.city_deferred_metadata,ready:m.ready,epoch:m.epoch}};
}

// Optional root walk-decisions.json v1. Indices address actual-commands.jsonl,
// hashes address trial/routes.jsonl. Reuse replies without adding Status calls.
function decisionEvidence(context,responses,snapshots) {
  const {json,lines,actual,queries,records,walk,tape}=context;
  const ticks=[100,160,164],observed=[];
  let file;
  try { file=json('walk-decisions'); }
  catch(e) { if(e.code!=='ENOENT') throw e; }
  if(file===undefined) return {observed,missing:ticks};
  assert(file?.version===1&&Array.isArray(file.observations)&&file.observations.length<=3,
    'invalid walk decisions');
  const events=lines('trial/events');
  for(const entry of file.observations) {
    const {tick,step,query,phase,before,after,prior,current}=entry;
    assert(ticks.includes(tick)&&tick>(observed.at(-1)?.tick??0),'duplicate or unordered decision');
    const call=actual[step],matches=queries.filter(q=>q.tick===tick);
    const batches=tape.batches.filter(b=>b.worldSteps===tick&&b.completed>0);
    assert(Number.isSafeInteger(step)&&step>=0&&call.cmd.op==='step'&&call.completed>0&&
      call.tick===tick&&call.frames===tick&&call.epoch===tape.epoch&&matches.length<=1&&batches.length===1);
    const [batch]=batches,event=events[batch.command];
    assert.deepEqual(call.cmd,tape.commands[batch.command].cmd);
    assert(batch.completed===call.completed&&event.op==='step'&&event.tick===tick&&
      event.completed===call.completed&&before.batch.completed===call.completed&&
      before.batch.requested===call.cmd.count&&Number.isFinite(event.clock),'detached decision step');
    const previous=responses.findLast(r=>r.tick<tick);
    assert.equal(prior,previous.routeHash,'wrong retained helper route');
    const old=navigationObservation(before,tick),next=navigationObservation(after,tick);
    for(const s of [before,after]) {
      assert(foot(s)&&s.pause_menu.scene_epoch===tape.epoch&&s.trams.time.real_frames===tick&&
        s.progress.clock===event.clock&&point(xy(s.game.walker))&&Number.isFinite(s.game.walker.h));
      assert.deepEqual(s.random_streams.session,event.rng);
      assert.deepEqual(s.random_streams.session,tape.effective[tick-1].rng);
    }
    assert.deepEqual(before.game.walker,after.game.walker);
    assert.deepEqual(before.random_streams,after.random_streams);
    if(tape.samples) {
      settled(before,tick,tape);
      assert.deepEqual(after.replay_checkpoint,before.replay_checkpoint);
    }
    const saved=snapshots.find(([t])=>t===tick);
    if(saved) assert(same(before,saved[1]),'different saved step');
    const inside=walk.controls.some(x=>x.steps-x.count<tick&&tick<x.steps);
    if(inside) assert.equal(phase,'batch','decision inside recorded helper batch');
    let trigger=null;
    if(matches.length) {
      const [q]=matches,i=queries.indexOf(q),r=responses[i];
      assert(phase==='refresh'&&query===step+1&&actual[query]===q&&!q.diagnostic&&
        !('replay_walk_query' in after)&&!('walk_route' in before),'unbound helper query');
      assert.deepEqual(q.cmd,{op:'walk_route',x:pin.point[0],y:pin.point[1]});
      assert.deepEqual(after.walk_route,records[i].route);
      assert.deepEqual(xy(after.walk_route.from),xy(before.game.walker));
      assert(current===r.routeHash&&r.ownerHash===next.ownerHash&&r.responseRevision===next.revision,
        'different query response owner');
      assert.notEqual(old.revision,previous.responseRevision,'refresh without revision mismatch');
      trigger='observed revision mismatch';
      Object.assign(r,{trigger,preQueryRevision:old.revision,satnav:next.satnav,metadata:next.metadata});
    } else {
      assert(query===null&&prior===current&&['batch','retain'].includes(phase)&&same(before,after),
        'detached no-query observation');
      if(phase==='retain') assert.equal(old.revision,previous.responseRevision,'stale retained route');
      if('walk_route' in before||'replay_walk_query' in before)
        assert(saved&&tick===164&&before.replay_walk_query?.world_steps===tick,'unexpected diagnostic');
    }
    observed.push({tick,step,query,phase,prior,current,trigger,clock:event.clock,walker:xy(before.game.walker),
      rng:digest(before.random_streams),before:old,after:next,change:ownerDelta(owners(before),owners(after))});
  }
  return {observed,missing:ticks.filter(t=>!observed.some(x=>x.tick===t))};
}

function owners(s) {
  return ownership({tiles:s.navigation.tiles,metadata:s.navigation.metadata.wanted,
    retired_revision:s.navigation.retired_revision});
}

// Fixed pilot goal, no movingGoal or onObstruction callbacks. After a ready
// WalkRoute the helper can only enter its query branch on a revision mismatch.
// This identifies the code path, not the unrecorded revision before the RPC.
function invalidationEvidence(context,axes=[],snapshots=[],fresh) {
  const {start,first,actual,queries,records,walk}=context;
  const initial=navigationObservation(first,0),origin=navigationObservation(start,0);
  assert.deepEqual(walk.goal,pin.point);
  assert(queries[0].tick===0&&walk.wait.polls===0&&walk.wait.steps===0&&walk.detours.length===0&&
    walk.ready_paths===records.length,'cannot exclude helper reset');
  let previous=owners(start);
  const responses=queries.filter(q=>q.tick<=164).map((q,i)=>{
    const prior=records[i-1]?.route,r=records[i].route,h=walk.records[i];
    const current=ownership(h.navigation_owners);
    assert.deepEqual(h.goal,r.goal);
    assert.deepEqual(h.from,r.from);
    assert.deepEqual(h.first_point,r.points[0]);
    assert(h.points===r.points.length&&h.revision===r.revision&&h.state==='ready'&&
      q.epoch===first.pause_menu.scene_epoch&&q.frames===q.tick);
    if(!i) {
      assert.equal(current.hash,initial.ownerHash);
      assert.equal(r.revision,initial.revision);
    } else {
      const step=actual[actual.indexOf(q)-1];
      assert(step.cmd.op==='step'&&step.completed>0&&step.tick===q.tick&&step.frames===q.tick&&
        step.epoch===q.epoch,'missing preceding completed step');
    }
    const change=ownerDelta(previous,current);
    previous=current;
    return {tick:q.tick,trigger:i?'unobserved before query':'initial route',
      priorRouteRevision:prior?.revision??null,preQueryRevision:null,responseRevision:r.revision,
      retired:h.navigation_owners.retired_revision,ownerHash:current.hash,change,
      routeHash:h.sha256,first:r.points[0],geometryChanged:prior?!same(prior.points,r.points):null,
      satnav:i?null:initial.satnav,metadata:i?null:initial.metadata};
  });
  const window=axes.filter(x=>x.tick>=100&&x.tick<=164);
  const seen=new Set(),changes=[];
  let last;
  for(const row of window) {
    assert(!seen.has(row.tick)&&Number.isSafeInteger(row.tick)&&Number.isSafeInteger(row.revision)&&
      Number.isSafeInteger(row.satnav.plans)&&Number.isSafeInteger(row.satnav.revision));
    assert.deepEqual(row.satnav.goal,pin);
    seen.add(row.tick);
    const state={revision:row.revision,satnavRevision:row.satnav.revision,plans:row.satnav.plans};
    if(!same(last,state)) changes.push({tick:row.tick,...state});
    last=state;
  }
  let prior=owners(first);
  const observed=snapshots.map(([tick,s])=>{
    const obs=navigationObservation(s,tick),current=owners(s);
    const row=window.find(x=>x.tick===tick);
    if(row) {
      assert.equal(row.revision,obs.revision);
      assert.deepEqual(row.satnav,s.satnav);
    }
    const change=ownerDelta(prior,current);
    prior=current;
    return {...obs,change};
  });
  const retained=responses.at(-1);
  const decisions=decisionEvidence(context,responses,snapshots);
  return {origin,responses,observed,changes,decisions,missingRevisionTicks:Array.from({length:65},(_,i)=>100+i)
    .filter(t=>!seen.has(t)),diagnostic:fresh?.atQuery?{method:fresh.method,revision:fresh.revision,
      retainedRevision:retained.responseRevision,retainedHash:retained.routeHash,
      geometryChanged:digest(records[responses.length-1].route.points)!==fresh.geometry}:null};
}

function verifyTape(commands,actual,controls,effective,batches,samples) {
  const steps=actual.filter(x=>x.cmd.op==='step');
  const indices=commands.flatMap((x,k)=>x.cmd.op==='step'?[k]:[]);
  assert(steps.length===batches.length&&controls.length===effective.length&&effective.length>0);
  assert.deepEqual(actual.filter(x=>x.cmd.op!=='walk_route').map(x=>x.cmd),commands.map(x=>x.cmd));
  let index=0,from=0;
  for(const [i,b] of batches.entries()) {
    assert.equal(b.command,indices[i]);
    assert(steps[i].epoch===b.epoch&&steps[i].frames===b.realFrames&&steps[i].tick===b.worldSteps,
      'inconsistent owner timing');
    const {cmd,tick}=commands[b.command];
    assert(cmd.op==='step'&&cmd.dt===1/60&&b.offset===index&&b.requested===cmd.count&&
      steps[i].completed===b.completed&&b.completed<=b.requested&&b.completed>=0&&tick===index,
      'inconsistent attempted step');
    verifySession(b.rng);
    if(samples) assert.equal(cmd.count,1);
    for(let k=0;k<b.completed;k++) {
      const e=effective[index];
      assert.equal(e.index,index);
      verifySession(e.rng);
      assert.deepEqual(controls[index],[e.controls,e.rng.draws,e.rng.state]);
      if(samples) {
        const s=samples[index+1];
        assert(s.index===index+1&&s.worldSteps===index+1&&s.realFrames===index+1&&Number.isFinite(s.clock));
        assert.deepEqual(s.rng,e.rng);
        assert.deepEqual(s.effective,e.controls);
        assert.deepEqual(s.inputs,sourceActions(commands.slice(from,b.command+1)));
        from=b.command+1;
      }
      index++;
    }
    assert.equal(b.realFrames,index);
    if(b.completed&&!b.pending) assert.deepEqual(b.rng,effective[index-1].rng);
  }
  assert.equal(index,effective.length);
  if(samples) assert.equal(samples.length,index+1);
}

export function diagnoseFoot(dir,read=readFile) {
  const json=name=>JSON.parse(read(join(dir,name+'.json')));
  const lines=name=>read(join(dir,name+'.jsonl')).trimEnd().split('\n').map(line=>JSON.parse(line));
  const result=json('trial/result'),{config:c,marks,metrics}=result;
  validate(c);
  assert(c.pilot==='foot'&&c.runner==='pilot'&&c.map===map&&c.source===source&&
    c.destination===pin.name&&c.start==='7'&&['L1','L2'].includes(c.level),'different scenario');
  assert.deepEqual(json('trial/manifest'),c);
  const commands=metrics.commands?lines('trial/commands'):[];
  const effective=metrics.completedSteps?lines('trial/effective'):[];
  const state=name=>{
    const i=marks.findIndex(m=>m.name===name);
    assert(i>=0,'missing '+name);
    const s=json('trial/'+i+'-'+name);
    const m=marks[i];
    assert.equal(s.trams.time.world_steps,m.tick);
    const cp=boundary(name,s,commands.slice(0,m.commands),effective.slice(0,m.samples));
    assert.deepEqual(cp.groups,m.groups,'raw state differs at '+name);
    assert.equal(cp.inputs,m.inputs);
    assert.equal(cp.effective,m.effective);
    return s;
  };
  const initial=state('initial'),before=initial.satnav.arrivals;
  assert(initial.trams.time.world_steps===0&&initial.satnav.goal===null&&initial.native_build.commit===c.build&&
    Number.isInteger(before)&&initial.progress.clock===c.clock&&distance(initial.game.walker)>7);
  const report={diagnosticOnly:true,level:c.level,cause:unresolved,arrived:false,
    initialStreaming:digest(initial.streaming)};
  if(metrics.commands===0) {
    const d=result.firstDivergence;
    assert(c.replay&&result.completed===false&&marks.length===1&&metrics.completedSteps===0&&
      d.stage==='initial'&&d.difference?.field==='groups.streaming'&&
      /^[0-9a-f]{64}$/.test(d.difference.expected)&&d.difference.actual===digest(initial.streaming)&&d.difference.expected!==d.difference.actual,
      'incomplete startup mismatch');
    return {...report,exercised:false,outcome:'startup streaming mismatch',difference:d.difference,
      cpuBytes:initial.streaming.cpu_bytes,retainedCooks:initial.physics.retained_cooks};
  }
  const actual=lines('actual-commands');
  let sessionCommands=actual;
  const samples=c.level==='L2'?lines('trial/source'):null;
  assert.equal(commands.length,metrics.commands);
  assert.equal(effective.length,metrics.completedSteps);
  if(!samples&&actual[0].cmd.op==='view'&&commands[0].cmd.op==='map') {
    assert.deepEqual(actual[0].cmd,{op:'view',view:'eye'});
    assert.equal(actual[0].tick,0);
    sessionCommands=actual.slice(1); // L1 wrapper prepares the initial eye view before session recording.
  }
  if(samples) {
    assert.equal(startupMismatch(initial),null);
    scriptedOwner(initial,0);
    const h=initial.replay_checkpoint;
    assert(h?.start_synchronized===true&&h.epoch===initial.pause_menu.scene_epoch&&h.world_steps===0&&
      h.real_frames===0&&
      h.session_draws===initial.random_streams.session.draws&&/^[a-f0-9]{64}$/.test(h.draw_order_sha256),
      'missing synchronized initial state');
    report.initial=digest([marks[0],h,initial.replay_startup]);
  }
  const batches=lines('trial/batch-trace');
  verifyTape(commands,sessionCommands,lines('actual-controls'),effective,batches,samples);
  const tape={commands,effective,batches,samples,epoch:initial.pause_menu.scene_epoch};
  const mapOps=commands.filter(x=>['map','map_search'].includes(x.cmd.op)).map(x=>x.cmd);
  assert.deepEqual(mapOps,[{op:'map',action:'open'},{op:'map_search',action:'open'},
    {op:'map_search',action:'text',value:pin.name},{op:'map_search',action:'choose',index:0},
    {op:'map',action:'confirm'}]);
  assert.deepEqual(json('bench-selected').navigation_map.selected,pin);
  const start=state('walking-pin'),first=state('courier-pilot-actual-walking-way');
  assert(foot(start)&&start.satnav.shown&&!start.satnav.hold&&start.satnav.plans>initial.satnav.plans&&
    start.satnav.arrivals===before);
  assert.deepEqual(start.satnav.goal,pin);
  const final=state('courier-pilot-walk-summary'),walk=final.courier_walk;
  const diagnostic=actual.filter(x=>x.diagnostic==='junction-164-fresh');
  const queries=actual.filter(x=>x.cmd.op==='walk_route'&&x.diagnostic!=='junction-164-fresh');
  const records=lines('trial/routes');
  assert(queries.length===records.length&&walk.queries===records.length&&walk.records.length===records.length);
  const routes=records.map(({route,...record},i)=>{
    const call=queries[i];
    assert.deepEqual(record,routeRecord(route));
    assert.equal(record.sha256,walk.records[i].sha256);
    assert(Number.isSafeInteger(call.tick)&&call.tick>=0&&call.tick<=effective.length&&
      (i===0||call.tick>=queries[i-1].tick)&&point(xy(route.from))&&Number.isSafeInteger(route.revision));
    if(samples) assert.deepEqual(xy(route.from),samples[call.tick].actors.walker.slice(0,2));
    assert.deepEqual([call.cmd.x,call.cmd.y],pin.point);
    assert.deepEqual(xy(route.goal),pin.point);
    assert(route.profile==='native_known_foot'&&route.state==='ready'&&route.start_access&&
      route.reached&&route.nearest_path===false&&route.gap===0&&route.points.every(point)&&
      route.points.length===route.stations.length&&route.revision===walk.records[i].revision);
    return {tick:call.tick,revision:route.revision,from:xy(route.from),first:route.points[0],digest:record.sha256};
  });
  assert.deepEqual(first.walk_route,records[0].route);
  assert.equal(walk.way_revision,routes.at(-1).revision);
  assert.equal(walk.steps,effective.length);
  const orbits=commands.filter(x=>x.cmd.op==='orbit');
  Object.assign(report,{exercised:true,pin,routes,frames:effective.length,
    junctionOrbit:orbits.find(x=>x.tick===164)?.cmd??null});
  if(samples) {
    const retained=routes.findLast(x=>x.tick<160);
    assert(retained,'missing pre-junction route');
    report.preJunction=junctionProof(json('junction-160'),tape,retained,before);
    const args=json('owner').args,s=json('junction-164');
    let response;
    try { response=json('junction-164-fresh'); }
    catch(error) {
      // Older obstructed attempts had no diagnostic. They can never prove arrival.
      if(error.code!=='ENOENT'||result.completed||diagnostic.length||'walk_route' in s||
        'replay_walk_query' in s||args.some(x=>x.startsWith('--test-walk-query-step'))) throw error;
    }
    assert(!routes.some(x=>x.tick>=160&&x.tick<164),'steering route changed before query');
    report.freshJunctionRoute=response===undefined?'unobserved':
      junctionQuery(s,response,tape,before,actual,args,retained);
  }
  const approach={start,first,actual,queries,records,walk,json,lines,tape};
  if(result.completed) {
    report.invalidation=invalidationEvidence(approach,[],samples?
      [[160,json('junction-160')],[164,json('junction-164')]]:[],report.freshJunctionRoute);
    assert(result.journeyExercised&&!result.gaps.length);
    assert.deepEqual(result.receipt,{...pin,steps:walk.steps,queries:routes.length});
    if(samples) report.transition=arrivalTransition(json('arrival-before'),
      state('courier-pilot-ordinary-foot-arrival'),tape,before);
    for(const name of ['courier-pilot-ordinary-foot-arrival','arrived','end']) {
      const s=state(name);
      assert.equal(s.trams.time.world_steps,effective.length);
      report.arrival=pickedArrival(s,before,records.at(-1).route,report.transition);
    }
    return {...report,outcome:'picked arrival',arrived:true};
  }
  const failed=json('trial/failed-state'),way=records[0].route;
  assert(result.firstDivergence.message==='actual walking route is obstructed'&&
    effective.length===405&&records.length===1&&routes[0].tick===0&&walk.waypoint_index===1,
    'not the recorded blocked approach');
  assert.deepEqual(walk.target,way.points[walk.waypoint_index]);
  for(const s of [final,failed]) {
    assert(foot(s)&&s.trams.time.world_steps===405&&s.navigation.revision===way.revision&&
      s.satnav.revision===way.revision&&s.satnav.arrivals===before&&distance(s.game.walker)>7);
    assert.deepEqual(s.satnav.goal,pin);
    assert.deepEqual(s.random_streams.session,effective.at(-1).rng);
    assert.deepEqual(xy(s.game.walker),walk.last_control.after);
  }
  Object.assign(report,{outcome:'obstructed without arrival',position:walk.last_control.after,
    target:walk.target,postTick:null});
  if(!samples) return report;
  const axes=lines('axes');
  report.postTick=blockedSegment(axes,samples,way.revision,before);
  report.steering=obstructionSteering(way,walk,tape);
  report.invalidation=invalidationEvidence(approach,axes,
    [[160,json('junction-160')],[164,json('junction-164')]],report.freshJunctionRoute);
  for(const tick of [160,164,345,375,405]) {
    const s=json('junction-'+tick),axis=axes.find(x=>x.tick===tick),h=s.replay_checkpoint;
    scriptedOwner(s,tick);
    assert(foot(s)&&s.trams.time.world_steps===tick&&s.physics.scene.steps===tick&&
      s.trams.time.pending===null&&s.physics.ready===true&&s.physics.preparing===false&&
      s.physics.r2.active===true&&s.physics.r2.pending_contacts===false&&s.streaming.pending_jobs===0&&
      s.streaming.required_missing===0&&s.navigation.pending_tiles===0&&h.start_synchronized===true&&
      typeof h.draw_order_sha256==='string'&&/^[a-f0-9]{64}$/.test(h.draw_order_sha256)&&
      h.epoch===s.physics.scene.epoch&&h.world_steps===tick&&h.real_frames===tick&&
      h.session_draws===axis.session.draws&&
      s.progress.clock===samples[tick].clock&&s.navigation.revision===way.revision,'stale junction snapshot');
    assert.deepEqual(s.game.walker,axis.walk);
    // The demand origin is the pre-step point, not a freshly solved path.
    assert.deepEqual(s.route_navigation.from,axis.ground.from);
    assert.deepEqual(s.route_navigation.goal,pin.point);
    assert.equal(s.route_navigation.planner.queries,queries.length);
    assert.equal(s.satnav.plans,start.satnav.plans);
    assert.equal(s.satnav.length,way.length);
    assert.deepEqual(s.satnav,axis.satnav);
    assert.deepEqual(s.random_streams.session,axis.session);
    assert.deepEqual(s.batch.post_tick_foot_probes,axis.ground);
  }
  return report;
}

export function distinctFootLaunches(a,b) {
  function profile({args,pid,started,digest}) {
    const i=args.indexOf('--save-dir'),path=args[i+1];
    assert(i>=0&&args.lastIndexOf('--save-dir')===i&&typeof path==='string'&&win32.isAbsolute(path)&&
      !args.some(x=>x.startsWith('--save-dir='))&&Number.isSafeInteger(pid)&&pid>0&&
      Number.isSafeInteger(started)&&started>0&&/^[a-f0-9]{64}$/.test(digest),'missing launch evidence');
    return win32.resolve(path).toLowerCase();
  }
  assert.notEqual(profile(a),profile(b),'shared profile');
  assert(a.digest===b.digest&&a.started!==b.started,'different binary or copied launch');
}

function tapes(dir,result,read=readFile) {
  const rows=name=>read(join(dir,'trial',name+'.jsonl')).trimEnd().split('\n').map(s=>JSON.parse(s));
  return {commands:rows('commands'),batches:rows('batch-trace'),effective:rows('effective'),
    samples:rows('source'),boundaries:rows('boundaries'),result,
    stages:rows('events').map(({stage,op})=>({stage,op}))};
}

// Both sides are parsed from disk. JSON may already have erased a live negative zero.
// Compare recorded signs exactly and never overturn a live rejection with this check.
function scanFootTapes(a,b,names) {
  let command=0,attempt=0,frame=0,mark=0;
  function check(key,index,stage) {
    const d=differentField(a[key][index],b[key][index],key+'['+index+']');
    if(!d) return;
    for(const k of ['expected','actual']) if(Object.is(d[k],-0)) d[k]='-0';
    const divergence={stage,command,attempt,frame,...d};
    throw Object.assign(Error('foot replay divergence '+JSON.stringify(divergence)),{divergence});
  }
  function boundaries() {
    while([a,b].some(t=>t.boundaries[mark]?.commands===command)) {
      check('boundaries',mark,a.boundaries[mark]?.name??b.boundaries[mark].name);
      const m=a.boundaries[mark++];
      assert(m.samples===frame&&m.batches===attempt&&m.tick===frame,'misplaced '+m.name);
    }
  }
  check('samples',0,'initial');
  boundaries();
  while(command<Math.max(a.commands.length,b.commands.length)) {
    const stage=a.stages[command]?.stage??b.stages[command]?.stage;
    check('commands',command,stage);
    const {tick,cmd}=a.commands[command];
    assert.equal(tick,frame,'incorrect command tick');
    if(cmd.op==='step') {
      check('batches',attempt,stage);
      const batch=a.batches[attempt];
      assert(batch?.command===command&&batch.offset===frame&&batch.requested===1&&
        [0,1].includes(batch.completed),'missing or misplaced attempt '+attempt);
      if(batch.completed) {
        check('effective',frame,stage);
        check('samples',frame+1,stage);
      }
    }
    // A live rejection can flush the divergent frame before logging its stage event.
    check('stages',command,stage);
    assert(stage&&cmd.op===a.stages[command].op,'missing command stage');
    if(cmd.op==='step') {
      frame+=a.batches[attempt].completed;
      attempt++;
    }
    command++;
    boundaries();
  }
  const counts={commands:command,stages:command,batches:attempt,effective:frame,samples:frame+1,boundaries:mark};
  for(const [key,n] of Object.entries(counts)) {
    check(key,n,'end');
    assert.equal(a[key].length,n,'incomplete or trailing '+key);
  }
  assert.deepEqual(a.boundaries.map(m=>m.name),names);
  assert(a.boundaries.at(-1).commands===command&&a.batches.at(-1)?.completed===1,'unsettled end');
  for(const {result:r,boundaries:marks} of [a,b]) {
    assert.equal(r.version,version);
    assert.equal(r.traceVersion,traceVersion);
    assert.deepEqual(r.marks,marks);
    const m=r.metrics;
    assert.deepEqual([m.commands,m.batches,m.completedSteps,m.effectiveFrames,m.checkpoints],
      [command,attempt,frame,frame,mark],'incomplete saved tapes');
  }
  return {...counts,holds:attempt-frame,format:'persisted JSON only'};
}

export function compareFootTapes(a,b) {
  const counts=scanFootTapes(a,b,['initial','walking-pin','courier-pilot-actual-walking-way',
    'courier-pilot-ordinary-foot-arrival','courier-pilot-walk-summary','arrived','end']);
  for(const {result:r} of [a,b]) {
    assert(r.completed===true&&r.journeyExercised===true&&!r.failure&&!r.firstDivergence&&!r.gaps.length,
      'incomplete or rejected live journey');
  }
  return counts;
}

// Diagnostic only. Two independent controls can reproduce a failure without
// exercising known-start replay. Neither comparison can establish arrival.
function obstructionEvidence(dir,read) {
  const json=name=>JSON.parse(read(join(dir,name+'.json')));
  const result=json('trial/result'),config=json('trial/manifest'),owner=json('owner');
  validate(config);
  assert.deepEqual(result.config,config);
  assert.deepEqual(result.conditions,conditions(config));
  assert(config.level==='L2'&&config.runner==='pilot'&&config.pilot==='foot'&&
    typeof config.replay==='boolean'&&config.isolatedProfile&&config.map===map&&config.source===source,
    'need isolated L2 foot attempts');
  const args=owner.args.slice();
  for(const key of ['--save-dir','--test-port']) {
    const i=args.indexOf(key);
    assert(i>=0&&args.lastIndexOf(key)===i&&args[i+1],'missing or ambiguous '+key);
    if(key==='--test-port') assert(/^\d+$/.test(args[i+1])&&+args[i+1]>0&&+args[i+1]<=65535);
    args[i+1]='<independent>';
  }
  return {dir,json,result,config,owner,args};
}

export function compareFootFailures(control,other,read=readFile) {
  const report={diagnosticOnly:true,arrived:false,qualified:false,reproduced:false,
    outcome:'failed',cause:unresolved};
  let stage='launch';
  try {
    assert.notEqual(realpathSync(control),realpathSync(other),'same trial');
    const a=obstructionEvidence(control,read),b=obstructionEvidence(other,read);
    distinctFootLaunches(a.owner,b.owner);
    assert(!a.config.replay,'first attempt must be a control');
    assert.deepEqual(a.args,b.args,'different launch arguments');
    assert.deepEqual(a.result.conditions,b.result.conditions,'different conditions');
    report.method=b.config.replay?'known-start replay':'independent controls';
    stage='initial';
    for(const trial of [a,b]) {
      const s=trial.json('trial/0-initial'),m=trial.result.marks[0];
      assert(m.name==='initial'&&m.tick===0&&m.commands===0&&m.batches===0&&m.samples===0);
      assert.deepEqual(m.groups,boundary('initial',s,[],[]).groups,'unbound initial state');
      trial.start={mark:m,sync:s.replay_checkpoint,startup:s.replay_startup};
    }
    const start=differentField(a.start,b.start);
    if(start) return {...report,stage,reason:'startup difference',difference:start};
    if(!a.result.metrics.commands||!b.result.metrics.commands)
      return {...report,stage,reason:'unexercised approach'};
    stage='tape';
    const [x,y]=[a,b].map(t=>tapes(t.dir,t.result,read));
    const counts=scanFootTapes(x,y,['initial','walking-pin','courier-pilot-actual-walking-way','courier-pilot-walk-summary']);
    report.common=counts;
    for(const t of [x,y]) {
      const r=t.result,d=r.firstDivergence;

      assert(r.completed===false&&r.journeyExercised===false&&!r.receipt&&!r.gaps.length&&
        d?.stage==='walk'&&d.tick===counts.effective&&d.message==='actual walking route is obstructed'&&
        r.failure?.includes(d.message),'different or incomplete failure');
    }
    stage='junction';
    const left=diagnoseFoot(control,read),right=diagnoseFoot(other,read);
    for(const r of [left,right]) {
      assert(r.initial&&r.preJunction?.retained&&r.freshJunctionRoute?.atQuery&&r.postTick&&
        !r.arrived&&r.outcome==='obstructed without arrival','missing obstruction or query evidence');
    }
    for(const key of ['initial','routes','preJunction','freshJunctionRoute','postTick','steering','invalidation','position','target']) {
      const difference=differentField(left[key],right[key],key);
      if(difference) return {...report,stage,reason:'different observations',difference};
    }
    const axes=dir=>read(join(dir,'axes.jsonl')).trimEnd().split('\n').map(s=>JSON.parse(s)).filter(x=>x.tick>=151);
    const difference=differentField(axes(control),axes(other),'axes');
    if(difference) return {...report,stage,reason:'different post-step probes',difference};
    return {...report,reproduced:true,reason:left.outcome,preJunction:left.preJunction,
      freshJunctionRoute:left.freshJunctionRoute,postTick:left.postTick,steering:left.steering,invalidation:left.invalidation};
  } catch(error) {
    const difference=error.divergence;
    if(difference) return {...report,stage:difference.stage,
      reason:difference.expected?.missing||difference.actual?.missing?'missing tape evidence':'tape divergence',difference,
      common:{commands:difference.command,batches:difference.attempt,effective:difference.frame,
        holds:difference.attempt-difference.frame}};
    return {...report,stage,reason:error.code==='ENOENT'?'missing evidence':'unverified '+stage,
      detail:error.message.slice(0,320)};
  }
}

export function compareFoot(control,replay) {
  const load=(dir,name)=>JSON.parse(readFile(join(dir,name+'.json')));
  const a=load(control,'trial/manifest'),b=load(replay,'trial/manifest');
  assert(a.level==='L2'&&b.level==='L2'&&!a.replay&&b.replay===true,'need independent L2 trials');
  assert.deepEqual(conditions(a),conditions(b));
  assert.notEqual(realpathSync(control),realpathSync(replay),'same trial');
  distinctFootLaunches(load(control,'owner'),load(replay,'owner'));
  const x=load(control,'trial/result'),y=load(replay,'trial/result');
  assert(x.metrics.commands&&y.metrics.commands,'pre-junction unexercised');
  const matched=compareFootTapes(tapes(control,x),tapes(replay,y));
  const left=diagnoseFoot(control),right=diagnoseFoot(replay);
  assert(left.preJunction&&right.preJunction,'pre-junction unexercised');
  assert.equal(left.initial,right.initial,'different initial evidence');
  assert.deepEqual(left.preJunction,right.preJunction,'different pre-junction evidence');
  assert(left.freshJunctionRoute?.atQuery&&right.freshJunctionRoute?.atQuery,'missing t164 diagnostic query');
  assert.deepEqual(left.freshJunctionRoute,right.freshJunctionRoute,'different diagnostic query');
  assert(left.arrived&&right.arrived&&left.transition&&right.transition,'missing strict arrival');
  assert.deepEqual(left.routes,right.routes,'different steering routes');
  assert.deepEqual(left.invalidation,right.invalidation,'different helper or satnav observations');
  assert.deepEqual(left.transition,right.transition,'different arrival evidence');
  return {diagnosticOnly:true,matched,arrived:true,transition:left.transition,preJunction:left.preJunction,
    freshJunctionRoute:left.freshJunctionRoute,invalidation:left.invalidation};
}

if(import.meta.main) {
  const args=process.argv.slice(2),failed=args[0]==='--failed';
  assert(failed?args.length===3:[1,2].includes(args.length),
    'usage: node foot-checkpoint.mjs [--failed] control-directory [second-directory]');
  const report=failed?compareFootFailures(args[1],args[2]):
    args.length===1?diagnoseFoot(args[0]):compareFoot(...args);
  console.log(JSON.stringify(report,null,2));
  if(!report.arrived) process.exitCode=1;
}
