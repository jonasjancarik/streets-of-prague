import assert from 'node:assert/strict';
import { padSample, crashNote } from './meter.mjs';
import { beginTramShift, finishTramShift } from '../rust-tram-shift-check.mjs';
import { walkSourceRoute } from '../rust-courier-walk.mjs';
import { approach, boarding, checkArrival, checkReload, distance, fare, ready } from './oracle.mjs';

async function pad(c, button) {
  for (const buttons of button===null ? [0] : [1 << button,0]) {
    await padSample(c.call,buttons);
  }
  return c.call({op:'status'});
}

export function riding(s, id, wallet, destination) {
  assert.equal(s.taxi.state,'Riding');
  assert(s.taxi.agent?.id,'Riding without a controlled cab');
  assert.deepEqual(s.taxi.agent.id,id);
  assert.equal(s.taxi.agent.firm,'Zipp');
  assert.equal(s.taxi.agent.fare,fare(s.taxi.metres));
  assert.equal(s.progress.money,wallet,'payment before exit');
  assert.equal(s.game.driving,false);
  if(destination!==undefined) assert.equal(s.taxi.destination,destination);
}

export function settlement(last, exit, wallet) {
  assert.notEqual(exit.taxi.note,crashNote,'riding crash cannot settle a paid trip');
  assert.equal(exit.taxi.state,'Off');
  assert.equal(exit.taxi.agent,null);
  assert(!exit.game.driving && !exit.game.boarding.play);
  const a=last.taxi.agent;
  assert(a.final && a.left!==null && a.left<2.1,'missing final approach sample');
  assert(last.taxi.metres>0 && last.taxi.destination!=null);
  const expected=fare(last.taxi.metres);
  // One final 60 Hz update at <0.5 m/s. Ambiguous rounding needs a meter receipt.
  assert.equal(fare(last.taxi.metres+.5*last.taxi.scale/60),expected,'need terminal metres');
  assert.equal(wallet-exit.progress.money,expected);
  assert.equal(exit.taxi.note,'Zipp   '+expected.toLocaleString('en-US')+' Kč   Arrived');
  return expected;
}

async function taxi(c) {
  const {step,mark,call,stage}=c;
  stage('book');
  await call({op:'view',view:'eye'});
  await step({},50);
  await step({},140);
  let s=await c.poll(v=>v.pointer_ui.panel==='none',18000);
  assert.equal(s.taxi.state,'Off');
  const wallet=s.progress.money;
  await pad(c,null);
  s=await pad(c,8);
  assert.equal(s.taxi.state,'Menu');
  s=await pad(c,13);
  assert.equal(s.taxi.selected,1);
  await pad(c,0);
  s=await step({},36);
  assert(['Waiting','Coming'].includes(s.taxi.state),s.taxi.note);
  assert.equal(s.taxi.agent.firm,'Zipp');
  const id=s.taxi.agent.id;
  mark('called',s);
  const variant=c.config.variant??'journey';
  assert(['journey','cancel','accident','obstruction'].includes(variant));
  if(variant!=='journey') {
    assert.equal(c.config.level,'L1');
    assert.equal(s.taxi.state,'Coming');
    stage(variant);
    if(variant==='cancel') {
      await pad(c,8);
      s=await step({},12);
      assert.equal(s.taxi.note,'Taxi cancelled');
    } else {
      const fixture=c.config.pickup;
      assert.equal(s.taxi.agent.stop_edge,fixture.edge);
      assert(Math.abs(s.taxi.agent.stop_station-fixture.station)<1e-6);
      if(variant==='obstruction') {
        // Use the ordinary pickup sequence; an alternate route cannot clear this case.
        const {slot,generation}=c.config.blocker;
        let seen=false;
        for(let i=0;i<420 && s.taxi.state==='Coming';i++) {
          s=await step({},60);
          const actor=[...s.traffic.poses,...s.motion.poses].find(a=>
            a.id?.slot===slot&&a.id?.generation===generation);
          if(!seen && actor && s.taxi.agent) {
            const [x,y]=actor.transform.origin;
            if(distance({x,y},s.taxi.agent)<15) {
              mark('near-obstruction',s);
              seen=true;
            }
          }
        }
        assert(seen,'configured actor never observed nearby');
        assert.equal(s.taxi.state,'Waiting');
        assert.deepEqual(s.taxi.agent.id,id);
        assert.equal(s.progress.money,wallet);
        return {variant,id,nearbyOnly:true};
      }
      for(let i=0;i<420*60 && s.taxi.state==='Coming';i++) s=await step({},1);
      assert.equal(s.taxi.note,'Your taxi had an accident on the way');
      const loose=s.motion.poses.some(p=>p.loose && p.id.slot===id.slot && p.id.generation===id.generation);
      assert(loose,'loss without loose-car evidence');
    }
    assert.equal(s.taxi.state,'Off');
    assert.equal(s.taxi.agent,null);
    assert.equal(s.progress.money,wallet);
    return {variant,id};
  }
  stage('pickup');
  for(let i=0;i<420 && s.taxi.state==='Coming';i++) {
    s=await step({},60);
    assert.deepEqual(s.taxi.agent?.id,id,s.taxi.note||'changed cab');
  }
  mark('kerb',s);
  assert.equal(s.taxi.state,'Waiting',s.taxi.note);
  assert.equal(s.progress.money,wallet);
  stage('approach');
  for(let i=0;i<75 && distance(s.game.walker,s.taxi.agent)>=6.5;i++) {
    s=await step(approach(s),8);
    assert.equal(s.taxi.state,'Waiting',s.taxi.note);
    assert.deepEqual(s.taxi.agent.id,id);
  }
  boarding(s);
  mark('before-boarding',s);
  stage('board');
  await call({op:'interact'});
  s=await step({},36);
  riding(s,id,wallet,null);
  mark('seated',s);
  stage('destination');
  await pad(c,0);
  s=await step({},24);
  const destination=s.taxi.destination;
  assert.equal(destination,0,'first Zipp destination');
  riding(s,id,wallet,destination);
  mark('destination',s);
  stage('ride');
  let ticks=0, previous;
  while(s.taxi.state==='Riding') {
    assert(ticks<72000,'ride deadline');
    riding(s,id,wallet,destination);
    const a=s.taxi.agent;
    const count=a.final && a.left!=null && a.left<20 ? 1 : 12;
    previous=s;
    s=await step({},count);
    ticks+=count;
    if(s.taxi.state==='Riding') assert(s.taxi.metres>=previous.taxi.metres);
  }
  stage('payment-exit');
  mark('exit',s);
  const paid=settlement(previous,s,wallet);
  s=await step({},120);
  assert.equal(s.progress.money,wallet-paid);
  assert.equal(s.taxi.state,'Off');
  assert(!s.game.driving && s.ground_ready);
  return {id,destination,paid,lastSampleMetres:previous.taxi.metres,ticks};
}

export async function persist(c) {
  const {call,poll,stage,mark}=c;
  stage('save');
  let s=await poll(ready);
  const completed=s.save.completed;
  const saved={money:s.progress.money,clock:s.progress.clock,epoch:s.pause_menu.scene_epoch,
    counters:s.taxi_mission.runtime.progress};
  await call({op:'save',slot:'hand:2'});
  s=await poll(v=>!v.save.busy && v.save.completed>completed);
  assert.equal(s.save.last_slot,'hand:2');
  mark('saved',s);
  stage('reload');
  const pause=action=>call({op:'pause_menu',action});
  const menu=action=>call({op:'saved_games',action});
  s=await pause('toggle');
  for(let i=0;i<5 && s.pause_menu.state.selected!==2;i++) s=await pause('down');
  assert.equal(s.pause_menu.state.selected,2);
  await pause('activate');
  s=await poll(v=>v.saved_games?.state.open&&v.saved_games.operation==='Idle');
  for(let i=0;i<s.saved_games.state.entries && s.saved_games.state.selected_slot!=='hand:2';i++)
    s=await menu('down');
  assert.equal(s.saved_games.state.selected_slot,'hand:2');
  await menu('activate');
  s=await call({op:'status'});
  assert(s.saved_games.state.confirming && !s.restoring);
  await menu('activate');
  s=await poll(v=>ready(v) && v.pause_menu.scene_epoch===saved.epoch+1,100000);
  checkReload(s,saved);
  mark('reloaded',s);
  return saved;
}

async function tram(c) {
  const {call,step,mark,stage}=c;
  stage('scheduled-service');
  // castlerun input1..4. Same clock and HUD layout are required.
  await call({op:'view',view:'overhead'});
  await step({},130);
  for(const kind of ['move','press','release'])
    await call({op:'pointer',kind,...(kind==='move'?{x:142,y:42}:{})});
  await step({throttle:0,steer:0},8);
  await call({op:'view',view:'eye'});
  await step({throttle:0,steer:0},350);
  await call({op:'view',view:'overhead'});
  for(const [h,n] of [[-2.87,112],[-2.87,98],[1.73,74]])
    await step({aim:{h,mag:1},throttle:1,run:true},n);
  let s=await call({op:'status'});
  for(let waited=0;!s.trams.runtime.actors.some(a=>a.id===s.trams.boardable&&a.kind==='t15');waited+=60) {
    assert(waited<36000,'scheduled T15 did not arrive');
    s=await step({},60);
  }
  const id=s.trams.boardable;
  mark('arrival',s);
  await call({op:'interact'});
  s=await step({},36);
  assert(id!=null && s.trams.runtime.vehicle===id && !s.trams.runtime.driving);
  mark('before-takeover',s);
  stage('takeover');
  s=await call({op:'tram',key:'takeover'});
  for(let i=0;i<600&&!s.trams.runtime.driving;i++) s=await step({},1);
  assert(s.trams.runtime.driving && s.trams.runtime.vehicle===id);
  s=await step({},2);
  mark('driver',s);
  stage('shift-offer');
  const m=s.taxi_mission.runtime;
  assert.equal(m.tram_vehicle,id);
  if(m.state==='offer' && m.id!=='tram') {
    s=await call({op:'mission',action:'another'});
    assert.equal(s.taxi_mission.runtime.id,'tram');
  }
  const state=await beginTramShift(c);
  await call({op:'tram',key:'bell'});
  await call({op:'view',view:'third'});
  stage('manual-stops');
  const result=await finishTramShift({...c,mark(name,status){
    mark(name,status);
    if(name==='tram-shift-stop-3') stage('fourth-approach');
    if(name==='tram-shift-stop-4') stage('fifth-approach');
  },call:async cmd=>{
    if(cmd.op==='tram'&&cmd.key==='doors') {
      if(state.stops.length===3) mark('before-fourth-doors',await call({op:'status'}));
      if(state.stops.length===4) mark('before-fifth-doors',await call({op:'status'}));
    }
    return call(cmd);
  }},state,id);
  const saved=await persist(c);
  return {id,shift:result.receipt,saved};
}

// ce295e034 main.ts openMap chooses walking from streetEyes()?.onFoot.
// Native map availability and walking mode are separate predicates.
export async function prepareFootMap({call,poll}) {
  const initial=await call({op:'status'});
  const boundary=s=>[s.trams.epoch,s.trams.time.world_steps,s.trams.time.real_frames,
    s.progress.clock,s.random_streams.session];
  const before=boundary(initial);
  assert(before.slice(0,3).every(n=>Number.isSafeInteger(n)&&n>=0) &&
    Number.isFinite(before[3]) && before[4],'missing foot map epoch, tick, frame, clock or RNG');
  let latest;
  function available(s) {
    const {game:g,navigation_map:m,satnav:n}=s;
    latest={view:g.view,available:m?.available,active:m?.active,walking:n?.walking,
      ready:ready(s),start:s.start_screen?.open,paused:g.paused,driving:g.driving,
      boarding:g.boarding.play,vehicle:s.trams.runtime.vehicle,pending:s.trams.time.pending,
      r2:s.physics.r2_ready,boundary:boundary(s)};
    assert.deepEqual(latest.boundary,before,'foot readiness changed epoch, tick, frame, clock or RNG');
    assert(['third','eye'].includes(g.view),'unexpected foot view '+g.view);
    assert(m?.active===false && n?.goal===null,'foot map already active or goal present');
    assert(g.driving===false && g.boarding.play===null && latest.vehicle===null &&
      latest.pending===null,'need idle pedestrian without pending input');
    return latest.ready===true && latest.start===false && s.restoring===false &&
      g.paused===false && s.save.busy===false && latest.r2===true && m.available===true;
  }
  try {
    const s=available(initial)?initial:await poll(available,15000);
    if(s.game.view==='eye' && s.satnav.walking===true) return s;
    if(s.game.view==='third') await call({op:'view',view:'eye'});
    return await poll(v=>available(v) && v.game.view==='eye' && v.satnav.walking===true,15000);
  } catch(error) {
    throw Error('foot map readiness: '+error.message+' '+JSON.stringify(latest),{cause:error});
  }
}

async function foot(c) {
  const {call,step,mark,stage,config}=c;
  const name=config.destination;
  assert(typeof name==='string' && name.trim());
  stage('foot-map-ready');
  let s=await prepareFootMap(c);
  stage('select-pin');
  const before=s.satnav.arrivals, plans=s.satnav.plans;
  assert.equal(s.satnav.goal,null);
  await call({op:'map',action:'open'});
  await call({op:'map_search',action:'open'});
  s=await call({op:'map_search',action:'text',value:name});
  const index=s.navigation_map.search.hits.findIndex(h=>h.name===name);
  assert(index>=0,'named map result missing');
  const point=s.navigation_map.search.hits[index].point;
  assert(Math.hypot(s.game.walker.x-point[0],s.game.walker.y-point[1])>7);
  await call({op:'map_search',action:'choose',index});
  s=await c.poll(v=>!v.navigation_map.pending_point && v.navigation_map.selected,45000);
  assert.deepEqual(s.navigation_map.selected.point,point);
  s=await call({op:'map',action:'confirm'});
  assert.deepEqual(s.satnav.goal.point,point);
  assert.equal(s.satnav.goal.name,name);
  for(let n=0;n<600&&!(s.satnav.walking&&s.satnav.shown&&!s.satnav.hold);n++)
    s=await step({},1);
  assert(s.satnav.walking&&s.satnav.shown&&!s.satnav.hold&&s.satnav.plans>plans);
  mark('walking-pin',s);
  stage('walk');
  const path=await walkSourceRoute(c,{goal:point,label:'pilot',endpointGap:7,
    arrived:v=>v.satnav.arrivals>before,
    guard:v=>assert.deepEqual(v.satnav.goal?.point,point)});
  stage('arrival');
  s=await call({op:'status'});
  checkArrival(s,point,before);
  mark('arrived',s);
  return {name,point,steps:path.steps,queries:path.queries};
}

export const journeys={taxi,tram,foot};
