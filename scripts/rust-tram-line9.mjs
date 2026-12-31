// Input-only line 9 lifecycle for rust-tram-duty.mjs. Its caller owns the
// game-lock lease, process, isolated profile and fixed-step receipts.
import assert from 'node:assert/strict';
import {existsSync, readFileSync, writeFileSync} from 'node:fs';
import {join} from 'node:path';
import {setTimeout as sleep} from 'node:timers/promises';
import {pointer} from './rust-ui-pointer-check.mjs';
import {validateReadinessFaults} from './rust-fixed-steps.mjs';

// A completed Step can publish its tram frame just as the refreshed
// camera makes new street furniture mandatory for the next solve.
// Wait for the support on that very frame. Never replay a driving input
// or advance time to obtain a different, more convenient observation.
export async function publishedStreet(s,call){
  const waits=t=>t.physics?.r2_requested && t.physics.ready===false &&
    t.physics.r2_ready===false && !t.physics.r2_consumer_wait && !t.physics.r2_unsupported_trunk;
  if(!waits(s))return s;
  validateReadinessFaults(s);
  const clock=s.progress.clock,steps=s.trams.runtime.world_steps,epoch=s.physics.epoch;
  const until=Date.now()+10000;
  while(waits(s)){
    assert(Date.now()<until,'street support still pending on the completed tram frame');
    await sleep(20);
    s=validateReadinessFaults(await call({op:'status'}));
    assert.equal(s.progress.clock,clock,'street publication moved the simulation clock');
    assert.equal(s.trams.runtime.world_steps,steps,'street publication advanced the tram');
    assert.equal(s.physics.epoch,epoch,'street publication replaced the scene');
  }
  return s;
}

export function schedule(line,direction) {
  assert.equal(line.ref,'9');
  assert.equal(line.stops.length,76);
  const first=direction==='back'?38:0;
  const stops=line.stops.slice(first,first+38);
  const sides=first?['Spojovací','A','Sídliště Řepy','L']:['Sídliště Řepy','C','Spojovací','B'];
  assert.deepEqual([...stops[0].slice(1),...stops.at(-1).slice(1)],sides);
  const repeated=stops.filter(([,name])=>name==='Nákladové nádraží Žižkov');
  assert.equal(repeated.length,2);
  assert.deepEqual(repeated.map(stop=>[stops.indexOf(stop),stop[2]]),first?[[7,'A'],[8,'C']]:[[29,'D'],[30,'B']]);
  let length=0;
  for(let i=1;i<line.pts.length;i++){
    const [x,y]=line.pts[i],[a,b]=line.pts[i-1];
    length+=Math.hypot(x-a,y-b);
  }
  return {first,length,stops};
}


// Sample each walking person's waist against the sealed, pitched body.
// The platform, pavement or a bridge above the line can occupy the same
// plan coordinates. Check height in section space as well. This is a
// visual cross-check between input batches, separate from incident scoring.
function peopleSurvey(trace,stats){
  const near=new Set(),inside=new Set();
  return (poses,section,front,halt,part)=>{
    const {matrix:m,primitive:{Box:{half,offset}}}=section;
    const [x,h,z]=m[3];
    for(const p of poses){
      const dx=p.x-x,dz=-p.y-z;
      if(dx*dx+dz*dz>49)continue;
      const dy=p.height+1-h;
      const local=i=>dx*m[i][0]+dy*m[i][1]+dz*m[i][2]-offset[i];
      const gap=i=>Math.abs(local(i))-half[i];
      if(gap(1)>0)continue;
      const margin=Math.max(gap(0),gap(2));
      if(!(margin<.5))continue;
      const key=p.id.slot+':'+p.id.generation;
      near.add(key);
      stats.walkersNear=near.size;
      if(margin<0&&!inside.has(key)){
        inside.add(key);
        stats.walkersInside=inside.size;
        if(inside.size<=24){
          const {x,y,height,level,state,held}=p;
          // A later drive sample can be metres away on a curve. Save the
          // signed offsets now to distinguish a bellows from the nose.
          trace('check-walker',{front,halt,part,margin,along:local(0),right:local(2),key,x,y,height,level,state,held});
        }
      }
    }
  };
}

// A parked bike may be metres away from its rental station.
// Inspect actual parked poses against all four separating axes of each
// 15T section (10.2 x 2.5 m) and the 2.3 x 0.8 m bicycle profile. This
// reports possible obstructions separately from real physics contacts.
function parkedBikeSurvey(trace,stats) {
  const close=new Set(),inside=new Set();
  return (bikes,p,z,front,halt)=>{
    const c=Math.cos(p.angle),s=Math.sin(p.angle);
    for(const bike of bikes){
      if(bike.held||bike.rented||Math.abs(bike.height-z)>2)continue;
      const dx=bike.x-p.x,dy=bike.y-p.y;
      if(dx*dx+dy*dy>64)continue;
      const u=Math.cos(bike.h),v=Math.sin(bike.h);
      const dot=Math.abs(c*u+s*v),cross=Math.abs(c*v-s*u);
      const gap=Math.max(
        Math.abs(dx*c+dy*s)-5.1-1.15*dot-.4*cross,
        Math.abs(dx*s-dy*c)-1.25-1.15*cross-.4*dot,
        Math.abs(dx*u+dy*v)-1.15-5.1*dot-1.25*cross,
        Math.abs(dx*v-dy*u)-.4-5.1*cross-1.25*dot
      );
      if(!(gap<.5))continue;
      const key=bike.id.slot+':'+bike.id.generation;
      close.add(key);
      stats.parkedBikesNear=close.size;
      if(gap<0&&!inside.has(key)){
        inside.add(key);
        stats.parkedBikesInside=inside.size;
        if(inside.size<=24)trace('check-bike',{front,halt,gap,part:p,station:bike.station_id,bike});
      }
    }
  };
}

// Review ordinary walkers against the published line, even away from
// the moving car. An overpass or a separate intersecting track still
// needs a map check, so these are observations only.
function trackWalks(pts,trace,stats){
  const grid=new Map(),cell=x=>Math.floor(x/24),band=1.65;
  for(let i=1;i<pts.length;i++){
    const [x,y]=pts[i-1],[u,v]=pts[i],dx=u-x,dy=v-y,len=Math.hypot(dx,dy);
    if(len<.0001)continue;
    const edge={x,y,fx:dx/len,fy:dy/len,len};
    for(let a=cell(Math.min(x,u)-band);a<=cell(Math.max(x,u)+band);a++){
      for(let b=cell(Math.min(y,v)-band);b<=cell(Math.max(y,v)+band);b++){
        const key=a+','+b;
        if(!grid.has(key))grid.set(key,[]);
        grid.get(key).push(edge);
      }
    }
  }
  function nearest(x,y){
    let limit=band*band,best;
    for(const e of grid.get(cell(x)+','+cell(y))??[]){
      const dx=x-e.x,dy=y-e.y;
      const t=Math.max(0,Math.min(e.len,dx*e.fx+dy*e.fy));
      const d=(dx-t*e.fx)**2+(dy-t*e.fy)**2;
      if(d<=limit){limit=d;best=e}
    }
    return best;
  }
  const seen=new Set(),review=new Set();
  const report=stats.trackWalks={observed:0,steps:0,maxAlong:0,review:0};
  let previous=new Map(),last;
  return (poses,time,front,halt)=>{
    if(!Number.isFinite(time)||time===last)return;
    const next=new Map(),dt=time-last;
    for(const p of poses??[]){
      if(p.held||p.state!=='walk'||!p.id)continue;
      const {x,y,height,level}=p,edge=nearest(x,y);
      if(!edge)continue;
      const key=p.id.slot+':'+p.id.generation;
      seen.add(key);
      const here={x,y,height,level,time};
      const walk={here,from:here},before=previous.get(key);
      next.set(key,walk);
      if(!before||!(dt>0&&dt<1)||level!==before.here.level)continue;
      const dx=x-before.here.x,dy=y-before.here.y,run=Math.hypot(dx,dy);
      if(run<.25*dt||run>3.5*dt+.15)continue;
      report.steps++;
      if(Math.abs(dx*edge.fy-dy*edge.fx)>.5*run)continue;
      walk.from=before.from;
      const along=Math.hypot(x-walk.from.x,y-walk.from.y);
      report.maxAlong=Math.max(report.maxAlong,along);
      if(along>=2&&!review.has(key)){
        review.add(key);
        report.review=review.size;
        if(review.size<=32)trace('check-track-walk',{key,front,halt,along,from:walk.from,here});
      }
    }
    report.observed=seen.size;
    previous=next;
    last=time;
  };
}

// Re-sample the published polyline at the six bogies independently of
// the game's track graph. Check the three section centres in the sealed
// physics snapshot. This also covers the rear on the other side of point
// zero. Road and walk heads are evidence of nearby signals only.
export function routeSurvey(pts,trace) {
  const d=[0];
  for(let i=1;i<pts.length;i++){
    const [x,y]=pts[i], [u,v]=pts[i-1];
    d.push(d[i-1]+Math.hypot(x-u,y-v));
  }
  const length=d.at(-1);
  assert(length>31.1);
  function point(at){
    const target=(at%length+length)%length;
    let lo=0,hi=d.length-1;
    while(hi>lo+1){
      const k=(hi+lo)>>1;
      if(d[k]<target)lo=k;
      else hi=k;
    }
    const u=(target-d[lo])/(d[hi]-d[lo]||1);
    return pts[lo].map((x,i)=>x+u*(pts[hi][i]-x));
  }
  const road=new Set(),walk=new Set(),yielded=new Set();
  const parkedIds=new Map(),movingIds=new Set();
  const stats={maxOffset:0,maxActorOffset:0,mismatch:0,roadHeads:0,walkHeads:0,yieldedTo:0,streamFailures:0,parkedBikesNear:0,parkedBikesInside:0,walkersNear:0,walkersInside:0};
  const parked=parkedBikeSurvey(trace,stats);
  const people=peopleSurvey(trace,stats);
  const walks=trackWalks(pts,trace,stats);
  const observe=(s,front,vehicle,frame)=>{
    walks(s.crowd?.state?.poses,s.progress?.clock,front,vehicle.halt);
    // A parked car can be handed to the rigid body solver long before it
    // reaches the tracks. Keep its first moving pose, including which
    // generation actually owned the dormant parking slot.
    for(const parked of s.parking?.live?.nearby??[]){
      const {id,x,y,h,height,logical,ticket}=parked;
      if(logical&&id)parkedIds.set(id.slot+':'+id.generation,{x,y,h,height,tile:ticket?.tile});
    }
    for(const c of s.motion?.poses??[]){
      if(!c.loose||!c.id||Math.hypot(c.vx,c.vy)<.12)continue;
      const key=c.id.slot+':'+c.id.generation;
      if(movingIds.has(key))continue;
      movingIds.add(key);
      const {id,x,y,h,height,vx,vy,level,broken}=c;
      const cabin=s.player_vehicle?.loose_cabins?.find(v=>v.id?.slot===id.slot&&v.id?.generation===id.generation);
      trace('displaced',{id,front,halt:vehicle.halt,time:s.progress?.clock,x,y,h,height,vx,vy,level,broken,
        empty:cabin?.empty,handback:cabin?.source_parked_handback?.sequence,
        axes:c.transform?.axes?.map(a=>a[2]),before:parkedIds.get(key)});
    }
    // Keep the heaviest sampled tree search between platforms without
    // retaining every multi-megabyte world snapshot. Record one complete
    // observation, not unrelated maxima for the number of bodies and work.
    const scene=s.physics?.scene;
    if(scene?.suspended_posts!==undefined){
      const {chunks,chunk_limit:limit,detached,suspended_posts:suspended,props,prop_limit:capacity}=scene;
      assert([chunks,limit,detached,suspended,props,capacity].every(x=>Number.isSafeInteger(x)&&x>=0));
      assert(chunks<=limit&&suspended<=detached&&detached<=props&&props<=capacity,'invalid source support receipt');
      const sample={front,halt:vehicle.halt,chunks,limit,suspended,detached,props,capacity};
      if(!stats.sourcePeak||chunks>stats.sourcePeak.chunks)stats.sourcePeak=sample;
      if(!stats.postPeak||suspended>stats.postPeak.suspended)stats.postPeak=sample;
      if(!stats.propPeak||props>stats.propPeak.props)stats.propPeak=sample;
    }
    const tree=s.physics?.trunks?.selection_required_new_bodies_work_peak;
    if(tree){
      const [required,added,bodies,work]=tree;
      assert([required,added,bodies,work].every(x=>Number.isSafeInteger(x)&&x>=0));
      stats.treeSamples=(stats.treeSamples??0)+1;
      if(!stats.treePeak || work>stats.treePeak.work){
        stats.treePeak={front,halt:vehicle.halt,required,added,bodies,work,chunks:s.physics.scene?.chunks};
      }
    }
    for(let i=0;i<3;i++){
      const centre=front-15.55+(i-1)*10.45;
      // Traffic freezes rail bodies before the service advances. The
      // published 60 Hz driver tick then travels exactly speed * dt.
      // Compare both positions with the diagram at their own times.
      const prior=centre-vehicle.speed/60;
      const [x0,y0]=point(prior-3.5),[x1,y1]=point(prior+3.5);
      const [u0,v0]=point(centre-3.5),[u1,v1]=point(centre+3.5);
      const p=vehicle.parts[i];
      const actor=Math.hypot(p.x-(u0+u1)/2,p.y-(v0+v1)/2);
      const [x,height,z]=frame.parts[i].matrix[3];
      const bikes=s.shared_bikes?.runtime?.bikes;
      if(bikes?.length)parked(bikes,p,height,front,vehicle.halt);
      const poses=s.crowd?.state?.poses;
      if(vehicle.speed>0&&poses?.length)people(poses,frame.parts[i],front,vehicle.halt,i);
      const offset=Math.hypot(x-(x0+x1)/2,z+(y0+y1)/2);
      assert(Number.isFinite(offset)&&Number.isFinite(actor),'invalid rail position');
      stats.maxActorOffset=Math.max(stats.maxActorOffset,actor);
      stats.maxOffset=Math.max(stats.maxOffset,offset);
      if(Math.max(actor,offset)>.10 && stats.mismatch++<12)trace('check-path',{front,i,actor,offset,halt:vehicle.halt});
    }
    const [x,y]=point(front);
    for(const head of s.signal_heads?.instances??[]){
      const [a,,b]=head.root[3];
      if((x-a)**2+(y+b)**2<=16**2)(head.walk?walk:road).add(head.key);
    }
    if(vehicle.wait_for!=null)yielded.add(vehicle.wait_for);
    stats.yieldedTo=yielded.size;
    stats.roadHeads=road.size;
    stats.walkHeads=walk.size;
    stats.streamFailures=Math.max(stats.streamFailures,s.streaming?.failed??0);
  };
  return {observe,stats};
}

// Local trace of what the sealed R2 scene actually drew under this unit.
// Distinguish vertical discontinuities from a sustained climb. A suspect
// grade goes in the protocol for inspection without changing the train.
export function railProfile(id,trace,pts){
  const survey=pts&&routeSurvey(pts,trace);
  let last;
  const stats={samples:0,metres:0,maxSpeed:0,climb:0,descent:0,maxGrade:0,maxSectionGrade:0,worstStep:0,review:0,sections:{}};
  const observe=(s,front)=>{
    const r=s.trams.runtime,vehicle=r.actors.find(a=>a.id===id);
    const frame=r.physics.frozen.find(v=>v.id===id);
    assert.equal(frame?.parts.length,3,'missing tram section');
    survey?.observe(s,front,vehicle,frame);
    const y=frame.parts.map(({matrix})=>matrix[3][1]);
    const pitch=frame.parts.map(({matrix})=>Math.tan(Math.asin(matrix[0][1])));
    assert([...y,...pitch,front].every(Number.isFinite),'invalid track elevation');
    const now={front,y,pitch,halt:vehicle.halt};
    stats.samples++;
    stats.maxSpeed=Math.max(stats.maxSpeed,vehicle.speed);
    stats.maxGrade=Math.max(stats.maxGrade,Math.abs((y[2]-y[0])/20.9));
    // Keep the worst actual bogie pair per approach, keyed by the line
    // index so consecutive names never overwrite one another. The front
    // can be more than 25 m beyond a lip still under the rear section.
    const {halt}=vehicle;
    assert(Number.isSafeInteger(halt)&&halt>=0&&halt<76,'unknown line 9 call');
    const peak=stats.sections[halt]??={samples:0,front,part:0,grade:0};
    peak.samples++;
    for(const [part,grade] of pitch.entries()){
      if(Math.abs(grade)>Math.abs(peak.grade))Object.assign(peak,{front,part,grade});
    }
    stats.maxSectionGrade=Math.max(stats.maxSectionGrade,Math.abs(peak.grade));
    if(last){
      const run=front-last.front;
      assert(run>=-.001 && run<24,'unexpected rail position change '+run+' m');
      const step=Math.max(...y.map((h,i)=>Math.abs(h-last.y[i])));
      const rise=y[1]-last.y[1];
      stats.metres+=Math.max(0,run);
      stats.climb+=Math.max(0,rise);
      stats.descent+=Math.max(0,-rise);
      stats.worstStep=Math.max(stats.worstStep,step);
      if(step>Math.max(.7,.19*run) || pitch.some(p=>Math.abs(p)>.14)){
        if(stats.review++<64)trace('check-rail',{last,now,run,step});
      }
    }
    last=now;
  };
  if(survey)stats.route=survey.stats;
  return {observe,stats};
}

export function dutySession({call,out,profile,first,stops,wetNight,afternoon=false,early,miss,deskOnly=false,menuCheck=null,missing=null,synchronized=false}){
  const readAuto=()=>{
    const file=join(profile,'kv-'+Buffer.from('save:auto').toString('hex')+'.json');
    return existsSync(file)?readFileSync(file):null;
  };
  const saved=readAuto();
  const unchanged=()=>assert.deepEqual(readAuto(),saved,'roster changed the ordinary auto slot');
  const check=s=>{
    if(!missing||!s.trams?.error)return validateReadinessFaults(s);
    // Negative test only. Accept the exact missing file in this run's
    // fresh directory and check every other readiness condition normally.
    assert(s.trams.error.includes(missing),s.trams.error);
    validateReadinessFaults({...s,trams:{...s.trams,error:null}});
    return s;
  };
  const status=async()=>check(await call({op:'status'}));
  const shot=async label=>{
    console.log(label);
    return check(await call({op:'capture',path:join(out,label+'.png')}));
  };
  async function waitFor(label,ready,ms=120000){
    const until=Date.now()+ms;
    let last='',snapshotAt=Date.now()+9000;
    for(;;){
      const s=await status();
      if(ready(s))return s;
      const t=s.start_screen;
      const note=JSON.stringify([t?.open,t?.phase,t?.selected,t?.wait,t?.notice,t?.saved,s.ready,s.game?.paused,s.trams?.ready,s.trams?.runtime?.result_page,s.pointer_ui?.panel,s.streaming?.required_missing]);
      if(note!==last){last=note;console.log(label,last);}
      if(Date.now()>snapshotAt){
        const {start_screen,pointer_ui,graphics,frames,camera,eye_camera,player_vehicle,game,ground_ready,streaming,restoring,bins,physics}=s;
        writeFileSync(join(out,'waiting-'+label+'-status.json'),JSON.stringify({
          start_screen,pointer_ui,graphics,frames,camera,eye_camera,player_vehicle,game,ground_ready,streaming,restoring,
          bins:bins?.view_error,scene:!!physics?.scene,picture:s.presentation_frame_ready,
          faults:Object.fromEntries(Object.entries(s).filter(([k,v])=>v?.error||v?.gpu_error||k.endsWith('_error')&&v).map(([k,v])=>[k,v.error||v.gpu_error||v]))
        }));
        snapshotAt=Date.now()+15000;
      }
      if(Date.now()>until){
        if(s.presentation_frame_ready)await shot('waiting-'+label);
        throw Error(label+' timeout '+last);
      }
      await sleep(120);
    }
  }
  const action=async action=>check(await call({op:'start_screen',action}));
  const ui=pointer(call);
  const go=async(repeat=false)=>{
    let s=await waitFor('menu',s=>s.start_screen?.open && s.start_screen.phase==='choosing'
      && s.start_screen.saved!=='reading' && s.pointer_ui?.panel==='start' && s.presentation_frame_ready);
    assert(s.start_screen.holds && s.game.paused);
    const original=s.start_screen;
    if(saved)assert.equal(s.start_screen.saved,'found');
    const select=async item=>{
      for(let i=0;i<13 && s.start_screen.selected!==item;i++)s=await action('down');
      assert.equal(s.start_screen.selected,item);
    };
    const choose=async(item,match)=>{
      await select(item);
      const value=()=>s.start_screen.screen.items.find(i=>i.item===item).value;
      for(let i=0;i<11 && !match.test(value());i++)s=await action('activate');
      assert.match(value(),match,item);
    };
    // The title fades in before its controls. A capture during that first
    // second would show an empty menu despite an accepted control layout.
    s=await waitFor('poster',s=>s.start_screen?.poster?.quads>0&&s.pointer_ui.layout?.start_card);
    await sleep(1100);
    if(!repeat){
      if(first)await choose('language',/^English$/);
      await select('tram');
      await shot('menu');
      s=await action('activate');
      assert.equal(s.start_screen.selected,'direction');
      s=await action('back');
      assert.equal(s.start_screen.resuming,original.resuming);
      unchanged();
      await select('tram');
      const index=s.start_screen.screen.items.findIndex(i=>i.item==='tram');
      s=menuCheck?await action('activate'):await ui.item('start',index);
    }
    assert(s.start_screen.departure);
    await choose('direction',first?/^Sídliště Řepy$/:/^Spojovací$/);
    await choose('departure',wetNight?/^22:30$/:afternoon?/^16:30$/:/^08:05$/);
    await choose('season',/^(Summer|Léto)$/);
    await choose('weather',wetNight?/^(Rain|Déšť)$/:/^(Clear|Jasno)$/);
    await select('go');
    const dep=s.start_screen.departure;
    assert.equal(dep.minute,wetNight?1350:afternoon?990:485);
    await shot(repeat?'next-working':'roster');
    s=menuCheck?await action('activate'):await ui.item('start',0);
    if(s.start_screen.screen.beta)s=await action('activate');
    if(missing){
      s=await waitFor('unavailable',s=>s.start_screen?.open&&s.start_screen.phase==='choosing'&&s.trams?.error);
      assert(s.game.paused&&!s.start_screen.pending&&!s.trams.runtime?.active&&!s.trams.runtime?.driving);
      assert.deepEqual(s.start_screen.departure,dep);
      assert.equal(s.start_screen.selected,'departure');
      const card=s.start_screen.screen.card;
      assert.match(JSON.stringify(card),/dispozici|No car available/);
      await shot('unavailable');
      s=await action('back');
      assert(!s.start_screen.departure&&!s.start_screen.pending);
      assert.equal(s.start_screen.resuming,original.resuming);
      assert.equal(s.start_screen.saved,original.saved);
      await shot('save-offer');
      unchanged();
      return {test:menuCheck,departure:dep,card,resume:original.resuming};
    }
    assert(s.start_screen.pending&&!s.start_screen.pending.resume);
    assert.deepEqual(s.start_screen.pending.departure,dep);
    s=await waitFor('boarding',s=>{
      const t=s.start_screen;
      if(t?.open&&t.phase==='choosing')throw Error('refused '+JSON.stringify(t.screen.card));
      return !t?.open&&!s.restoring&&s.ready&&!s.game?.paused&&s.ground_ready
        &&s.graphics?.ready&&s.police.gpu_ready&&s.trams?.ready&&s.trams.render&&s.trams.runtime?.driving
        && (!synchronized||s.replay_startup?.ready);
    });
    const r=s.trams.runtime,trip=r.trip;
    assert.equal(trip.first,first);
    assert.equal(trip.last,first+37);
    assert.equal(trip.halt,first);
    assert.equal(trip.phase,'boarding');
    assert.equal(trip.served,0);
    assert.equal(trip.missed,0);
    assert.equal(trip.incidents,0);
    assert.equal(trip.overspeed_s,0);
    assert.equal(trip.meters.boarded,0);
    assert.equal(trip.meters.distance_m,0);
    assert(trip.calls.every(c=>!c.served&&!c.missed&&c.departure_s===null));
    assert.equal(r.vehicle,trip.tram);
    assert.equal(r.manual.duty.timing.call,first);
    assert.equal(r.manual.duty.timing.departure_minute,dep.minute);
    assert.equal(r.actors.filter(v=>v.rider).length,1);
    assert.equal(r.takeovers,0);
    assert.equal(s.police.heat,0);
    assert.deepEqual(trip.departure,dep);
    assert.equal(trip.calls.length,38);
    assert.equal(trip.calls.at(-1).minute-dep.minute,first?56:55);
    const v=r.actors.find(a=>a.id===r.vehicle);
    assert.equal(v.kind,'t15');
    assert.equal(r.lines[v.line].ref,'9');
    assert.equal(v.halt,first);
    assert.equal(v.speed,0);
    assert.equal(s.game.view,'eye');
    console.log('In cab',r.vehicle,stops[0],trip.departure);
    unchanged();
    return s;
  };
  const pause=async()=>{
    const s=await call({op:'pause_menu',action:'toggle'});
    assert(s.game.paused);
    const paused=await status();
    assert.equal(paused.progress.clock,s.progress.clock);
    assert.deepEqual(paused.trams.runtime.trip,s.trams.runtime.trip);
    const resumed=await call({op:'pause_menu',action:'toggle'});
    assert(!resumed.game.paused);
    unchanged();
    return resumed;
  };
  const results=async (id,back)=>{
    let s=await waitFor('handover',s=>s.trams?.runtime?.result_page===0&&s.pointer_ui?.panel==='line9');
    const r=s.trams.runtime,t=r.trip;
    assert(s.game.paused&&!r.active&&!r.driving&&!r.manual);
    assert.equal(t.tram,id);
    const same=r.actors.filter(a=>a.id===id);
    assert.equal(same.length,1);
    assert(!same[0].rider&&same[0].dwell>0);
    assert.equal(r.takeovers,0);
    assert.equal(r.alightings,1);
    const partial=early||miss||deskOnly;
    assert.equal(t.phase,partial?'early':'complete');
    if(deskOnly){
      assert.equal(t.served,1);
      assert.equal(t.missed,0);
      assert.equal(t.halt,first);
      assert.equal(t.incidents,0);
      assert.equal(t.overspeed_s,0);
      assert.equal(same[0].halt,first);
      assert(t.calls[0].served&&Number.isInteger(t.calls[0].arrival_s));
      assert.equal(t.calls[0].departure_s,null);
      assert(t.calls.slice(1).every(c=>!c.served&&!c.missed));
    }else if(miss){
      assert.equal(t.served,2);
      assert.equal(t.missed,1);
      assert.equal(t.halt,first+2);
      assert.equal(t.incidents,0);
      assert.equal(t.overspeed_s,0);
      assert.equal(same[0].halt,first+2);
      assert(t.calls[0].served&&Number.isInteger(t.calls[0].departure_s));
      assert(t.calls[1].missed&&!t.calls[1].served);
      assert.equal(t.calls[1].departure_s,null);
      assert(t.calls[2].served&&Number.isInteger(t.calls[2].arrival_s));
      assert.equal(t.calls[2].departure_s,null);
      assert(t.calls.slice(3).every(c=>!c.served&&!c.missed));
    }else if(early){
      assert.equal(t.served,0);
      assert.equal(t.missed,0);
      assert.equal(t.halt,first);
    }else{
      assert.equal(t.served,38);
      assert.equal(t.missed,0);
      assert.equal(t.halt,t.last);
      assert.equal(same[0].halt,t.last);
      assert.equal(t.incidents,0);
      assert.equal(t.overspeed_s,0);
      for(const [i,c] of t.calls.entries()){
        assert(c.served&&!c.missed&&Number.isInteger(c.arrival_s));
        assert.equal(c.halt,first+i);
        if(i===37)assert.equal(c.departure_s,null);
        else assert(Number.isInteger(c.departure_s));
      }
      assert.equal(t.last_delta_s,t.calls.at(-1).arrival_s);
    }
    assert(Number.isFinite(t.meters.elapsed_s) && t.meters.elapsed_s>0);
    if(early){
      assert.equal(t.meters.boarded,0);
      assert.equal(t.meters.distance_m,0);
    }
    await shot('summary');
    if(menuCheck)return {...t,exit:'summary'};
    const row=(n,part=.22)=>p=>{
      const rect=p.rows.find(v=>v.row===n)?.rect;
      if(!rect)return null;
      const [x,y,r,b]=rect,m=x+(r-x)*part;
      return [m-1,y,m+1,b];
    };
    await ui.click('line9',row(13,.83));
    await waitFor('log',s=>s.trams.runtime.result_page===1,15000);
    await shot('log');
    // Keep an actual page for the two consecutive calls on the same street.
    for(let page=2;page<=4;page++){
      await ui.click('line9',row(13,.83));
      await waitFor('log',s=>s.trams.runtime.result_page===page,15000);
      if(!partial && ((!first&&[3,4].includes(page)) || page===4))await shot('log-'+page);
    }
    await ui.click('line9',row(13,.83));
    const totals=await waitFor('totals',s=>s.trams.runtime.result_page===5,15000);
    assert.deepEqual(totals.trams.runtime.trip.meters,t.meters);
    await shot('totals');
    for(const page of [4,3]){
      await ui.click('line9',row(13,.13));
      await waitFor('log',s=>s.trams.runtime.result_page===page,15000);
    }
    unchanged();
    if(early && first){
      const pad=async buttons=>validateReadinessFaults(await call({op:'pad_step',connected:true,focused:true,buttons,count:1}));
      await pad(0);
      await pad(1<<15);
      await pad(0);
      await waitFor('pad-page',s=>s.trams.runtime.result_page===4,10000);
      await shot('pad-log');
      await pad(1<<(back?3:0));
    }
    if(back){
      if(!(early&&first))await ui.click('line9',row(16));
      await go(true);
      unchanged();
    }else{
      if(!(early&&first))await ui.click('line9',row(15));
      s=await waitFor('street',s=>!s.game.paused&&!s.trams.runtime.active&&s.trams.runtime.result_page===null);
      assert.deepEqual(s.trams.runtime.trip,t);
      assert.equal(s.trams.runtime.alightings,1);
      await shot('handover');
    }
    unchanged();
    console.log('Handover',id,t.phase,t.served,t.missed,t.incidents,t.overspeed_s,back?'new working':'on foot');
    return {...t,daylight:!wetNight,exit:back?'roster':'street',takeovers:r.takeovers,
      calls:t.calls.map((c,i)=>({...c,station:stops[i][0],name:stops[i][1],platform:stops[i][2]}))};
  };
  // A dismissed card alone cannot prove that the released vehicle
  // has an AI driver or that the former driver can move on the platform.
  // Use ordinary walking input along the landing heading. Allow a queue
  // ahead of the AI car, but its three-second relief dwell must tick.
  const walkAway=async step=>{
    const before=await status();
    const t=before.trams.runtime.trip;
    const car=s=>{
      const r=s.trams.runtime;
      assert(!r.active&&!r.driving&&!r.manual&&r.result_page===null);
      assert.equal(r.takeovers,0);
      assert.equal(r.alightings,1);
      assert.deepEqual(r.trip,t,'second entry in a closed working');
      const same=r.actors.filter(v=>v.id===t.tram);
      assert.equal(same.length,1);
      const a=same[0];
      assert(!a.hold&&!a.rider&&a.kind==='t15'&&r.lines[a.line].ref==='9');
      assert(!s.game.paused&&!s.game.driving&&s.game.walker.down<=0);
      return a;
    };
    const start=car(before),w=before.game.walker;
    const distance=({game:{walker:p}})=>Math.hypot(w.x-p.x,w.y-p.y);
    let s=await step({throttle:.75},24);
    car(s);
    // A real obstruction can stand on either side of the door.
    if(distance(s)<.15)s=await step({throttle:-1},36);
    const walked=distance(s);
    assert(walked>.1&&s.game.distance_walked>before.game.distance_walked,'unable to leave the platform on foot');
    s=await step({},210);
    const next=car(s);
    assert.equal(next.line,start.line);
    assert(next.dwell<start.dwell||next.halt!==start.halt||next.station!==start.station,'AI remained frozen after relief');
    unchanged();
    console.log('Walked',walked.toFixed(2),'m, AI',next.id,'now heading to call',next.halt);
    return {walked_m:walked,halt:next.halt,station:next.station,speed:next.speed,dwell:next.dwell};
  };
  // Real wall clock, ordinary menu actions. Pointer injection and
  // fixed-step movement belong only to the separate scripted drive.
  const liveMenu=async()=>{
    assert(menuCheck==='live'||missing);
    const before=await go();
    if(missing)return before;
    await sleep(1700);
    const s=await shot('cab');
    const elapsed=s.progress.clock-before.progress.clock;
    assert(elapsed>.1&&s.trams.runtime.driving&&s.trams.runtime.takeovers===0);
    await pause();
    await call({op:'tram',key:'interact'});
    const trip=await results(before.trams.runtime.vehicle,false);
    unchanged();
    return {...trip,test:menuCheck,elapsed,traffic:s.traffic?.state?.active};
  };
  return {go,pause,results,walkAway,liveMenu,unchanged};
}
