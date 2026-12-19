// Frozen Anděl → Bozděchova receipts. No player commands or checkpoint reconstruction.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';
import {boundary,checkArrival,digest,map,source,unresolved} from './oracle.mjs';
import {routeRecord,validate} from './session.mjs';
import {sourceActions} from './trace.mjs';
import {verifySession} from '../rust-replay-checkpoint.mjs';

const pin={name:'Bozděchova',point:[-4398.8,1187.7]};
const xy=w=>[w.x,w.y];
const distance=w=>Math.hypot(w.x-pin.point[0],w.y-pin.point[1]);
const point=p=>Array.isArray(p)&&p.length===2&&p.every(Number.isFinite);
const foot=s=>s.game.driving===false&&s.game.boarding.play===null&&s.game.paused===false&&
  s.game.walker.flight===null&&s.game.view==='eye'&&s.satnav.walking===true&&s.satnav.driving===false;
const readFile=path=>readFileSync(path,'utf8');

export function pickedArrival(s,before,route) {
  assert(foot(s)&&s.satnav.arrival_notice?.arrival==='picked'&&s.satnav.target===null,'missing picked notice');
  checkArrival(s,pin.point,before);
  assert(route.reached===true&&route.nearest_path===false&&same(route.points.at(-1),pin.point),
    'nearest path is not a picked arrival');
  // ce295e034 satnav.ts drops its line on arrival. The helper route cannot
  // substitute for the live satnav station in the <12 m remaining branch.
  const metres=distance(s.game.walker);
  return {metres,insideDirectRadius:metres<2.5,
    stationAtDecision:'not present in post-arrival status'};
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
  const samples=c.level==='L2'?lines('trial/source'):null;
  assert.equal(commands.length,metrics.commands);
  assert.equal(effective.length,metrics.completedSteps);
  if(!samples&&actual[0].cmd.op==='view'&&commands[0].cmd.op==='map') {
    assert.deepEqual(actual[0].cmd,{op:'view',view:'eye'});
    assert.equal(actual[0].tick,0);
    actual.shift(); // L1 wrapper prepares the initial eye view before session recording.
  }
  verifyTape(commands,actual,lines('actual-controls'),effective,lines('trial/batch-trace'),samples);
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
  const queries=actual.filter(x=>x.cmd.op==='walk_route'),records=lines('trial/routes');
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
  if(result.completed) {
    assert(result.journeyExercised&&!result.gaps.length);
    assert.deepEqual(result.receipt,{...pin,steps:walk.steps,queries:routes.length});
    for(const name of ['courier-pilot-ordinary-foot-arrival','arrived','end']) {
      const s=state(name);
      assert.equal(s.trams.time.world_steps,effective.length);
      report.arrival=pickedArrival(s,before,records.at(-1).route);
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
    target:walk.target,freshJunctionRoute:'unobserved',postTick:null});
  if(!samples) return report;
  const axes=lines('axes');
  report.postTick=blockedSegment(axes,samples,way.revision,before);
  for(const tick of [160,164,345,375,405]) {
    const s=json('junction-'+tick),axis=axes.find(x=>x.tick===tick),h=s.replay_checkpoint;
    assert(foot(s)&&s.trams.time.world_steps===tick&&s.physics.scene.steps===tick&&
      s.trams.time.pending===null&&s.physics.ready===true&&s.physics.preparing===false&&
      s.physics.r2.active===true&&s.physics.r2.pending_contacts===false&&s.streaming.pending_jobs===0&&
      s.streaming.required_missing===0&&s.navigation.pending_tiles===0&&h.start_synchronized===true&&
      typeof h.draw_order_sha256==='string'&&/^[a-f0-9]{64}$/.test(h.draw_order_sha256)&&
      h.epoch===s.physics.scene.epoch&&h.world_steps===tick&&h.real_frames===tick&&
      h.input_owner==='scripted'&&h.pending_input===false&&h.session_draws===axis.session.draws&&
      s.progress.clock===samples[tick].clock&&s.navigation.revision===way.revision,'stale junction snapshot');
    assert.deepEqual(s.game.walker,axis.walk);
    // The demand origin is the pre-step point, not a freshly solved path.
    assert.deepEqual(s.route_navigation.from,axis.ground.from);
    assert.deepEqual(s.route_navigation.goal,pin.point);
    assert.equal(s.route_navigation.planner.queries,queries.length);
    assert.equal(s.satnav.plans,start.satnav.plans);
    assert.equal(s.satnav.length,way.length);
    if(tick===160) report.preJunction={tick,clock:s.progress.clock,walker:xy(axis.walk),
      revision:s.navigation.revision,sync:h};
    assert.deepEqual(s.satnav,axis.satnav);
    assert.deepEqual(s.random_streams.session,axis.session);
    assert.deepEqual(s.batch.post_tick_foot_probes,axis.ground);
  }
  return report;
}

if(import.meta.main) {
  assert.equal(process.argv.length,3,'usage: node foot-checkpoint.mjs finished-run-directory');
  const report=diagnoseFoot(process.argv[2]);
  console.log(JSON.stringify(report,null,2));
  if(!report.arrived) process.exitCode=1;
}
