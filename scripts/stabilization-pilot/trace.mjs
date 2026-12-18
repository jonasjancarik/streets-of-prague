import assert from 'node:assert/strict';
import { verifySession } from '../rust-replay-checkpoint.mjs';

export const traceVersion='sop-pilot-batches/1';

// A trace row is emitted after a whole external input frame. Status is read
// after the final attempt, which may have stopped inside the NEXT frame.
const statusRng = s => s.random_streams?.session;
const integer = n => Number.isSafeInteger(n) && n>=0;

const policeWait='actual_police_air_source_surface_or_picture';
const refuseWait='actual_refuse_source_prefix';
const retirementWait='actual_source_loose_original_retirement';
const crowdWait='actual_source_crowd_place';
// ce295e034 main.ts and the native responder loop both run brigade,
// ambulances, then refuse. Fire and medical expose two independent credits.
const responders=['fire','medical'];
const responderOwner=wait=>responders.find(k=>wait==='actual_'+k+'_source_prefix');
const solvedOrder=[policeWait,...responders.map(k=>'actual_'+k+'_source_prefix'),
  refuseWait,retirementWait,crowdWait];
const serviceWait=x=>solvedOrder.includes(x.wait);

export function traceSnapshot(s) {
  const {world_steps,real_frames,pending}=s.trams?.time??{};
  const police=s.police?.runtime,c=s.crowd,scatter=c?.state?.source;
  return {worldSteps:world_steps,realFrames:real_frames,pending,
    rng:statusRng(s),reason:s.batch?.reason,requested:s.batch?.requested,
    completed:s.batch?.completed,epoch:s.physics?.scene?.epoch,
    sceneSteps:s.physics?.scene?.steps,held:s.physics?.held_source_prefix,
    wait:s.physics?.r2_consumer_wait,tramHold:s.trams?.hold,
    ...(s.physics?.r2_consumer_wait===policeWait ? {police:{
      stamp:police?.stamp,owner:police?.r2_motion?.owner,sequence:police?.r2_motion?.sequence,
      witness:police?.r2_contacts?.witness?.stamp,hold:police?.hold}} : {}),
    ...(s.physics?.r2_consumer_wait===retirementWait ? {retirement:{
      removal:s.traffic?.state?.original_removal,life:s.motion?.loose_life,
      trafficSteps:s.traffic?.state?.steps,playerPresent:s.player_vehicle?.original_present,
      physicalPresent:s.physics.r2?.original_present,body:s.physics.r2?.body_handle}} : {}),
    ...([retirementWait,crowdWait].includes(s.physics?.r2_consumer_wait) ? {population:{
      scope:s.navigation?.city_hold,people:s.physics.r2_people?.stamp,
      sequence:c?.sequence,steps:c?.state?.steps,contacts:c?.person_contacts?.sequence,
      updated:c?.person_contacts?.receipt?.updated,initialized:scatter?.initialized,
      pending:scatter?.scatter_pending,passes:scatter?.scatter_passes,region:scatter?.support_region}} : {}),
    ...(responderOwner(s.physics?.r2_consumer_wait) ? {responders:{
      people:s.physics.r2_people?.stamp,city:s.navigation?.city_hold,
      ...Object.fromEntries(responders.map(k=>{
        const r=s[k]?.runtime;
        return [k,{stamp:r?.stamp,credit:r?.held_prefix,hold:r?.hold,profile:r?.profile}];
      }))}} : {}),
    ...([retirementWait,crowdWait].includes(s.physics?.r2_consumer_wait) &&
      s.refuse?.navigation_scope!=null ? {releasedRefuse:{
        scope:s.refuse.runtime?.scope,pending:s.refuse.runtime?.pending,
        hold:s.refuse.runtime?.hold,birth:s.refuse.runtime?.birth,
        driver:s.refuse.driver_pending}} : {}),
    refuseScope:s.refuse?.navigation_scope,
    stamps:Object.fromEntries(['refuse','medical','fire'].map(k=>[k,s[k]?.pending_source_prefix]))};
}

function proveResponder(s,x,owner) {
  const {sceneSteps,worldSteps,epoch,responders:q}=x;
  assert.equal(s.physics.r2?.active,true);
  assert.deepEqual(q.people,[epoch,sceneSteps],'responder R2 contact scope');
  // Unlike refuse, neither service holds the navigation graph.
  assert.equal(q.city,null);
  assert.equal(x.refuseScope,null);
  assert.equal(x.stamps.refuse,null);
  for(const k of responders) {
    const service=s[k],r=q[k],active=k===owner;
    assert(service?.requested===true && service.initialized===true &&
      service.assets_ready===true && service.error===null && service.runtime?.fault===null,
      'missing or faulted '+k+' owner');
    assert.equal(r.profile,k==='fire'?'source_fire_brigade':'source_ambulance');
    // Earlier responders already completed the solved step. The current
    // and later services must still report the preceding completed stamp.
    assert.equal(r.stamp,k==='fire' && owner==='medical'?sceneSteps:worldSteps,
      'responder order mismatch for '+k);
    assert.equal(x.stamps[k],active?sceneSteps:null,'outer credit for '+k);
    assert.equal(r.credit,x.stamps[k],'runtime credit for '+k);
    if(active) assert(typeof r.hold==='string' && r.hold.startsWith(k+'_') &&
      r.hold.length>k.length+1,'missing or conflicting responder hold');
    else assert.equal(r.hold,null);
  }
  return owner;
}

function proveRetirement(s,x) {
  const {removal:r,life,trafficSteps,playerPresent,physicalPresent,body}=x.retirement;
  assert(s.traffic?.requested===true && s.traffic.state?.initialized===true &&
    s.traffic.state.fault===null && s.motion?.fault===null,'unavailable retirement owner');
  assert(playerPresent===false && physicalPresent===false && body===null,
    'Original still present or body release unproven');
  assert(r && r.epoch===x.epoch && r.scene_step===x.sceneSteps,'stale Original removal');
  // CityLife has a separate sequence from the Scene counter after resets.
  assert(integer(r.life) && r.life>0 && r.life===trafficSteps && r.life===life?.sequence,
    'unmatched Original life round');
  assert(integer(r.standing_seconds*2) && Number.isFinite(r.standing_seconds) &&
    r.standing_seconds===life.original_waited,'unmatched standing time');
  assert(r.driving_original===false && typeof r.offscreen==='boolean' &&
    Number.isFinite(r.speed) && r.speed>=0,'unproven unattended Original');
  const point=p=>Array.isArray(p) && p.length===2 && p.every(Number.isFinite);
  assert(point(r.player) && point(r.original) && Number.isFinite(r.distance));
  const d=Math.hypot(r.original[0]-r.player[0],r.original[1]-r.player[1]);
  assert(Math.abs(d-r.distance)<1e-9,'inconsistent Original distance');
  // ce295e034 main.ts checks distance first. Standing advances by 0.5 s
  // per eligible round, so 60.5 is the first admitted tow.
  if(r.distance>600) assert.equal(r.cause,'far');
  else {
    assert.equal(r.cause,'towed');
    assert(r.offscreen && r.distance>=40 && r.speed<=0.5 && r.standing_seconds===60.5,
      'ineligible Original tow');
  }
  return 'original-retirement';
}

// main.rs clears refuse.credit before population but releases the navigation
// reservation only after finish_world_city_tail. A scope is not a service credit.
function provePopulationScope(s,x,previous) {
  const continuing=previous?.sceneSteps===x.sceneSteps && previous.refuseScope!=null;
  if(x.refuseScope===null) {
    assert(!continuing,'lost navigation scope within population step');
    return;
  }
  assert(continuing && x.completed===0 && previous.held===false &&
    previous.worldSteps===x.worldSteps && previous.tramHold==='world_preparing',
    'no preceding retained refuse scope');
  assert.deepEqual(previous.pending,x.pending,'changed pending input during population handoff');
  assert.deepEqual(x.refuseScope,[x.epoch,x.sceneSteps],'foreign refuse navigation scope');
  assert.deepEqual(previous.refuseScope,x.refuseScope,'stale prior navigation scope');
  const released={scope:'actual_source_refuse_shared_primary_union',
    pending:null,hold:null,birth:null,driver:false};
  if(previous.wait===refuseWait) {
    assert.deepEqual(previous.stamps,{refuse:x.sceneSteps,medical:null,fire:null},
      'unproven prior refuse credit');
  } else {
    assert([retirementWait,crowdWait].includes(previous.wait) &&
      solvedOrder.indexOf(previous.wait)<=solvedOrder.indexOf(x.wait),'unexpected prior phase');
    assert.deepEqual(previous.population?.scope,x.refuseScope);
    assert.deepEqual(previous.releasedRefuse,released);
    assert.deepEqual(previous.stamps,{refuse:null,medical:null,fire:null});
  }
  assert(s.refuse.requested===true && s.refuse.initialized===true &&
    s.refuse.assets_ready===true && s.refuse.error===null,'unavailable refuse owner');
  assert.deepEqual(x.releasedRefuse,released,'refuse service still active or unknown');
  for(const k of responders) assert.equal(s[k]?.runtime?.held_prefix,null,'unknown or active '+k);
}

function provePrefix(s,x,previous) {
  const {worldSteps,realFrames,sceneSteps,pending:p,epoch,completed,requested}=x;
  assert(integer(worldSteps)&&integer(realFrames)&&integer(epoch)&&realFrames>=completed);
  assert(integer(requested)&&completed<requested,'no uncompleted input for a prefix');
  assert(x.reason==='preparing' || (completed===0 && x.reason==='ground'),
    'unexpected reason for pending input');
  assert(p && integer(p.completed) && integer(p.steps) && p.completed<p.steps &&
    p.completed<=worldSteps && p.real_dt===1/60 && p.real_dt===s.batch.dt &&
    p.dt===1/60 && Number.isFinite(p.scale) && p.scale>=1,
    'missing or inconsistent pending frame');
  assert.equal(s.physics.r2_requested,true);
  assert.equal(s.physics.epoch,epoch);
  assert.equal(s.trams.epoch,epoch);
  assert.equal(x.tramHold,'world_preparing');
  if(x.held===true) {
    // Before the R2 solve, the controller retains the input itself.
    assert.equal(sceneSteps,worldSteps,'R2 prefix already advanced');
    assert(Object.values(x.stamps).every(v=>v===null),'conflicting or missing service prefix');
    assert(!serviceWait(x) && !x.wait?.endsWith('_source_prefix'),'conflicting service wait');
    return 'r2';
  }
  // After the solve, the service owns the continuation. The R2 input prefix
  // has been released. Refuse additionally publishes the exact navigation scope.
  assert.equal(x.held,false);
  assert.equal(sceneSteps,worldSteps+1,'unmatched R2 service step');
  const owner=responderOwner(x.wait);
  if(owner) return proveResponder(s,x,owner);
  if(x.wait===retirementWait || x.wait===crowdWait) {
    // Both Population boundaries retain the same completed contact scope.
    // Original retirement precedes scatter in the CityLife round.
    const c=s.crowd,q=x.population;
    assert.equal(s.physics.r2?.active,true);
    provePopulationScope(s,x,previous);
    assert(Object.values(x.stamps).every(v=>v===null),'conflicting or missing service prefix');
    assert(c?.requested===true && c.source?.field_ready===true && c.source.error===null &&
      c.state?.fault===null && c.person_contacts?.fault===null,'crowd not ready or faulted');
    assert.deepEqual(q.scope,[epoch,sceneSteps],'population navigation scope');
    assert.deepEqual(q.people,q.scope,'population contact scope');
    assert(q.sequence===sceneSteps && q.steps===sceneSteps && q.contacts===sceneSteps &&
      q.updated===true,'unproven population contact sequence');
    if(x.wait===retirementWait) {
      assert(q.initialized===true && q.pending===false && integer(q.passes) &&
        q.region===null,'overlapping or unproven scatter state');
      return proveRetirement(s,x);
    }
    assert(q.initialized===true && q.pending===true && integer(q.passes) &&
      Array.isArray(q.region) && q.region.length===2 &&
      q.region.every(p=>Array.isArray(p)&&p.length===2&&p.every(Number.isFinite)),
      'unproven Source scatter demand');
    return 'crowd-place';
  }
  if(x.wait===policeWait) {
    // main.rs uses this wait for multiple Police continuations. Only the
    // staged patrol in native_police_birth.rs has this specific hold.
    assert.equal(s.physics.r2?.active,true);
    assert.equal(s.police?.requested,true);
    assert.equal(s.police?.initialized,true);
    assert.equal(s.police.runtime?.fault,null);
    assert.equal(x.refuseScope,null);
    assert(Object.values(x.stamps).every(v=>v===null),'conflicting or missing service prefix');
    assert.deepEqual(x.police,{stamp:sceneSteps,owner:epoch,sequence:sceneSteps,
      witness:[epoch,sceneSteps],hold:'Invalid("Police actual sealed birth geometry pending")'},
      'unproven police patrol continuation');
    return 'police-patrol';
  }
  assert.equal(x.wait,refuseWait,'unproven retained service');
  assert.equal(x.stamps.refuse,sceneSteps);
  assert.equal(x.stamps.medical,null,'overlapping or unknown medical prefix');
  assert.equal(x.stamps.fire,null,'overlapping or unknown fire prefix');
  assert.deepEqual(x.refuseScope,[epoch,sceneSteps]);
  return 'refuse';
}

export function inspectBatch(s,previous) {
  const b=s.batch, raw=b.controls_draws_state;
  assert(integer(b.completed)&&Array.isArray(raw)&&raw.length===b.completed,'need --test-replay-trace');
  const current=statusRng(s);
  verifySession(current);
  const x=traceSnapshot(s);
  for(const k of responders) {
    if(x.stamps[k]!=null || s[k]?.runtime?.held_prefix!=null)
      assert.equal(responderOwner(x.wait),k,'unmatched responder credit');
  }
  if(previous?.pending && b.completed===0)
    assert(x.pending,'retained input disappeared without completion');
  if(x.refuseScope!=null)
    assert([refuseWait,retirementWait,crowdWait].includes(x.wait),'unexpected refuse scope phase');
  let lower=0;
  if(previous) {
    assert(integer(x.sceneSteps)&&integer(x.epoch)&&integer(x.realFrames)&&integer(x.worldSteps));
    assert(x.pending!==undefined && typeof x.held==='boolean','missing pending frame evidence');
    verifySession(previous.rng);
    lower=previous.rng.draws;
    assert.equal(x.realFrames,previous.realFrames+b.completed,'external frame discontinuity');
    assert(x.worldSteps>=previous.worldSteps,'world step regression');
    assert.equal(x.epoch,previous.epoch,'epoch changed inside batch');
  }
  const rows=raw.map((row,index)=>{
    try {
      assert(Array.isArray(row)&&row.length===3,'invalid effective row');
      const [controls,draws,state]=row;
      const rng={seed:current.seed,draws,state};
      verifySession(rng);
      assert(draws>=lower,'draw regression at completed row '+index);
      lower=draws;
      assert(controls && typeof controls==='object','missing effective control');
      return {controls,rng};
    } catch(error) {
      error.traceIndex=index;
      throw error;
    }
  });
  const last=rows.at(-1)?.rng;
  const advanced=current.draws!==(last?.draws??previous?.rng.draws??current.draws);
  let prefix=null;
  if(x.pending!=null && (advanced || x.held || serviceWait(x))) {
    prefix=provePrefix(s,x,previous);
    assert(current.draws>=lower,'status precedes completed trace');
  } else {
    if(last) assert.deepEqual(current,last,'status differs from completed boundary');
    else if(previous) assert.deepEqual(current,previous.rng,'unexplained draws without completion');
    if(x.pending!=null) {
      assert(integer(x.requested)&&x.completed<x.requested,'completed batch reports pending frame');
      assert.equal(x.pending.completed,0,'ambiguous scaled continuation');
      assert(integer(x.pending.steps)&&x.pending.steps>0 && x.sceneSteps===x.worldSteps &&
        !Object.values(x.stamps).some(v=>v!=null),'unproven retained frame');
    }
    assert(!(x.held || serviceWait(x)),'prefix without pending frame');
  }
  return {rows,prefix,snapshot:x};
}

export function traceRows(s) {
  // Existing isolated empty-list check. TraceCursor always validates live
  // status via inspectBatch, even on a zero-completion response.
  if(!s.random_streams && !s.trams && s.batch.completed===0) {
    assert.deepEqual(s.batch.controls_draws_state,[]);
    return [];
  }
  return inspectBatch(s).rows;
}

export function sourceActions(commands) {
  const at=commands.findIndex(({cmd})=>cmd.op==='step'||cmd.op==='pad_step');
  assert(at>=0,'missing effective command');
  const first=commands[at];
  assert.equal(first.cmd.count,1,'L2 requires single-frame commands');
  for(const retry of commands.slice(at+1))
    assert.deepEqual(first.cmd,retry.cmd,'held activation changed during L2 trace');
  return commands.slice(0,at+1);
}

export function compareBatch(actual,expected,index) {
  assert(expected,'missing batch replay evidence');
  assert.deepEqual(actual,expected,'replay batch boundary '+index);
}

// Validate a held command before reissuing it. Changing count is necessary
// after a partial batch. Changing the control or button edge is not.
function control({count,...cmd}) { return cmd; }
export class TraceCursor {
  #pending;
  before(cmd) {
    if(this.#pending) assert.deepEqual(control(cmd),this.#pending.input,'changed held input');
  }
  accept(s,cmd,previous) {
    this.before(cmd);
    assert(previous,'missing pre-batch observation');
    assert.equal(s.batch.requested,cmd.count,'requested batch count');
    const {rows,prefix,snapshot:x}=inspectBatch(s,previous);
    if(this.#pending) {
      const prior=this.#pending.snapshot;
      assert.deepEqual(previous,prior,'lost retained status before retry');
      if(!rows.length) {
        assert(x.pending,'retained input disappeared without completion');
        assert.equal(x.pending.steps,prior.pending.steps);
        assert.equal(x.pending.scale,prior.pending.scale);
        assert.equal(x.worldSteps-prior.worldSteps,x.pending.completed-prior.pending.completed);
        if(x.sceneSteps===prior.sceneSteps && serviceWait(prior))
          assert(solvedOrder.indexOf(x.wait)>=solvedOrder.indexOf(prior.wait),'responder phase regressed');
        if(prior.wait===retirementWait && x.sceneSteps===prior.sceneSteps) {
          assert.deepEqual(s.traffic?.state?.original_removal,prior.retirement.removal,
            'retirement receipt changed within solve');
          assert.deepEqual(s.motion?.loose_life,prior.retirement.life,'life round repeated');
          assert(s.player_vehicle?.original_present===false && s.physics.r2?.original_present===false &&
            s.physics.r2.body_handle===null,'Original reappeared during retirement');
        }
        // A staged patrol retries finish_source_patrol without another draw.
        if(prior.wait===policeWait && x.sceneSteps===prior.sceneSteps && x.wait===policeWait)
          assert.deepEqual(x.rng,prior.rng,'staged patrol retry consumed RNG');
        assert(x.sceneSteps>=prior.sceneSteps,'retained scene regressed');
      } else {
        const remaining=prior.pending.steps-prior.pending.completed;
        assert(x.worldSteps>=prior.worldSteps+remaining,'retained frame did not finish');
      }
    }
    this.#pending=x.pending ? {snapshot:x,input:control(cmd)} : null;
    const lastCompleted=rows.length ? {rng:rows.at(-1).rng,realFrames:x.realFrames,
      worldSteps:x.worldSteps-(x.pending?.completed??0)} : null;
    return {rows,record:{...x,prefix,lastCompleted}};
  }
  settled() { assert(!this.#pending,'checkpoint inside pending frame'); }
}
