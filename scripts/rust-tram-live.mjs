// Normal window, real time. The native feedback channel only holds
// throttle/brake between polls. Door, takeover and handover keys are edges.
import assert from 'node:assert/strict';
import {appendFileSync} from 'node:fs';
import {join} from 'node:path';
import {setTimeout as sleep} from 'node:timers/promises';
import {driverStep,legWatch,liveDrivers,lookout,railLookout} from './rust-tram-lookout.mjs';

// A long wait for a scheduled car can take the native trace beyond
// V8's string limit. Read top-level arrays one item at a time, keeping
// only the counters used by frameReport during the measured legs.
// Quotes and escaped backslashes can straddle two UTF-8 text chunks.
export async function readLiveFrames(chunks,legs){
  const frames=[];
  let header='',item='',depth=0,quoted=false,escaped=false,inArray=false,frameArray=false,first=true;
  for await(const text of chunks){
    let start=0;
    for(let i=0;i<text.length;i++){
      const c=text[i];
      if(quoted){
        if(escaped)escaped=false;
        else if(c==='\\')escaped=true;
        else if(c==='"')quoted=false;
        continue;
      }
      if(c==='"'){quoted=true;continue;}
      if(c==='[' && depth===1){
        header+=text.slice(start,i);
        frameArray=/"frames"\s*:\s*$/.test(header);
        header+='[]';
        inArray=true;
        first=true;
        start=i+1;
      }else if(inArray && depth===2 && (c===',' || c===']')){
        item+=text.slice(start,i);
        if(c===',' || !first || item.trim()){
          const value=JSON.parse(item);
          if(frameArray && legs.some(l=>value.frame>=l.first && value.frame<l.end)){
            const {frame,phase,scene_epoch,interval_valid,interval_ms,at_ms,cpu_work_ms,
              completed_world_steps,physics_step,required_tiles_missing,fixed_step_held,consumer_wait}=value;
            frames.push({frame,phase,scene_epoch,interval_valid,interval_ms,at_ms,cpu_work_ms,
              completed_world_steps,physics_step,required_tiles_missing,fixed_step_held,consumer_wait});
          }
        }
        item='';
        first=false;
        inArray=c===',';
        start=i+1;
      }
      if(c==='[' || c==='{')depth++;
      if(c===']' || c==='}')depth--;
    }
    if(inArray)item+=text.slice(start);
    else header+=text.slice(start);
  }
  assert(depth===0 && !quoted && !inArray,'truncated native frame trace');
  const trace=JSON.parse(header);
  assert(Array.isArray(trace.frames) && !trace.metadata?.failure && trace.dropped_frames===0,
    'failed or incomplete live frame trace');
  return frames;
}

export function frameReport(frames,legs){
  const values=[],gaps=[],cost=[],waits=new Map();
  let world=0,held=0,longest=0,frozen=0,missing=0,physics=0,frozenPhysics=0;
  let previousEnd=-1;
  for(const {first,end} of legs){
    assert(first>=previousEnd&&end>first+1,'invalid or overlapping frame windows');
    previousEnd=end;
    const window=frames.filter(f=>f.frame>=first && f.frame<end);
    assert.equal(window.length,end-first,'incomplete frame trace');
    let still=0,stillPhysics=0,hold=0;
    assert(window.every((f,i)=>f.frame===first+i && f.phase==='interactive' &&
      Number.isSafeInteger(f.scene_epoch) && Number.isSafeInteger(f.physics_step)),'noninteractive or incomplete R2 sample');
    for(let i=1;i<window.length;i++){
      const f=window[i],p=window[i-1];
      assert(f.frame===p.frame+1 && f.scene_epoch===p.scene_epoch,'scene or frame discontinuity');
      assert(f.interval_valid && f.interval_ms>0 && f.at_ms>p.at_ms,'invalid frame timing');
      const steps=f.completed_world_steps-p.completed_world_steps;
      assert(Number.isInteger(f.completed_world_steps)&&Number.isInteger(p.completed_world_steps)&&steps>=0,'world step readback');
      assert(f.physics_step>=p.physics_step,'physics steps went backwards');
      const elapsed=f.at_ms-p.at_ms;
      gaps.push(elapsed);
      values.push(f.interval_ms);
      cost.push(f.cpu_work_ms);
      world+=steps;
      physics+=f.physics_step-p.physics_step;
      stillPhysics=f.physics_step===p.physics_step?stillPhysics+elapsed:0;
      frozenPhysics=Math.max(frozenPhysics,stillPhysics);
      still=steps?0:still+elapsed;
      frozen=Math.max(frozen,still);
      if(f.required_tiles_missing)missing++;
      if(f.fixed_step_held){
        const label=f.consumer_wait??'unlabelled';
        waits.set(label,(waits.get(label)??0)+f.interval_ms);
        held+=f.interval_ms;
        hold+=f.interval_ms;
        longest=Math.max(longest,hold);
      }else hold=0;
    }
  }
  assert(values.length>0);
  values.sort((a,b)=>a-b);
  const sum=a=>a.reduce((s,n)=>s+n,0),round=n=>+n.toFixed(3);
  const ms=sum(gaps),q=p=>round(values[Math.ceil(values.length*p)-1]);
  return {intervals:values.length,wall_s:round(ms/1000),world_steps:world,simulation_s:round(world/60),
    fps:round(values.length*1000/ms),p50_ms:q(.5),p95_ms:q(.95),p99_ms:q(.99),max_ms:q(1),
    submit_max_ms:round(gaps.reduce((a,b)=>Math.max(a,b),0)),over_50ms:values.filter(t=>t>50).length,
    cpu_mean_ms:round(sum(cost)/cost.length),unchanged_world_max_ms:round(frozen),
    physics_steps:physics,unchanged_physics_max_ms:round(frozenPhysics),
    held_ms:round(held),longest_hold_ms:round(longest),missing_tile_frames:missing,
    wait_ms:Object.fromEntries([...waits].map(([k,v])=>[k,round(v)]))};
}

export async function livePilot({call,stops,track,limits,out}){
  const event=(kind,data)=>appendFileSync(join(out,'live.jsonl'),JSON.stringify({kind,...data})+'\n');
  const status=()=>call({op:'status'}),key=key=>call({op:'tram',key});
  const scan=lookout(track),trains=railLookout(track);
  let s=await status();
  const r=()=>s.trams.runtime;
  const here=()=>r().actors.find(a=>a.id===s.trams.boardable);
  const eligible=()=>here()?.kind==='t15' && r().lines[here().line].ref==='9' &&
    Math.abs(here().station+15.55-stops[0][0])<9;
  // Several consecutive line 9 workings can be other classes. An
  // actual 15T starting near Řepy needs over 15 minutes to reach us.
  const deadline=Date.now()+30*60_000;
  let next=0;
  while(!eligible()){
    assert(Date.now()<deadline,'no scheduled 15T at Anděl within 30 minutes');
    if(s.progress.clock>=next){
      event('platform',{time:s.progress.clock,board:r().board?.name,here:s.trams.boardable,
        near:r().actors.filter(a=>a.kind==='t15' && r().lines[a.line].ref==='9')
          .map(a=>[a.id,Math.round(a.station+15.55-stops[0][0]),a.speed,a.dwell])});
      next=s.progress.clock+10;
    }
    await sleep(650);
    s=await status();
  }
  const id=here().id,actor=()=>r().actors.find(a=>a.id===id);
  const manual=()=>r().manual,front=()=>actor().station+15.55;
  s=await key('interact');
  assert(r().active && r().vehicle===id);
  s=await key('duty');
  assert(r().driving && r().vehicle===id && manual().t15);
  s=await call({op:'view',view:'eye'});
  const notice=s.police.runtime?.last_notice?.sequence??0;
  const feedback=async(input={})=>{
    s=await call({op:'input',input});
    assert(s.drive_telemetry && s.focused && !s.game.paused && r().driving && r().vehicle===id,'lost live cab input');
  };
  const waitUntil=async(condition,limit)=>{
    const end=Date.now()+limit;
    while(!condition()){
      assert(Date.now()<end,'timed out waiting for doors at '+front());
      await sleep(220);
      await feedback();
    }
  };
  const legs=[],calls=[];
  let incidents=0;
  for(const [i,[station,name]] of stops.entries()){
    if(i>0){
      await feedback();
      const watch=legWatch(s.progress.clock,front());
      const first=s.frames,start=s.progress.clock,at=front();
      let previous=[],last=start;
      for(;;){
        const a=actor(),distance=station-front();
        if(distance<=8 && a.speed===0)break;
        assert(distance>=-9,'missed '+name);
        const reason=watch(s.progress.clock,front(),a.speed);
        assert(!reason,(reason??'blocked')+' before '+name);
        const {grade,handle,load,wet,ema}=manual().t15,mass=load.mass_kg;
        const lead=r().physics?.frozen?.find(v=>v.id===a.id)?.parts?.[2];
        const sight=scan(front(),a.speed,liveDrivers(s.traffic,s.motion),grade,wet,mass,previous,false,lead);
        previous=sight.cars;
        const rail=trains(front(),a,r().actors,grade,wet,mass);
        const {throttle,handbrake=false,ticks}=driverStep({front:front(),distance,speed:a.speed,
          handle,grade,mass,limits,road:Math.min(sight.limit,rail?.limit??Infinity),
          waiting:a.wait_for,wet,ceiling:ema.ceiling,emergency:sight.emergency||rail?.emergency});
        if(s.progress.clock-last>=1){
          event('drive',{name,time:s.progress.clock,frame:s.frames,speed:a.speed,distance,throttle,handle,
            road:sight.limit,rail:rail?.limit,waiting:a.wait_for});
          last=s.progress.clock;
        }
        // Wall-clock polls only. Never send Step, adjust the game clock
        // or request captures and full-world inspections during the drive.
        await feedback({throttle,handbrake});
        await sleep(Math.min(230,Math.round(ticks*1000/60)));
      }
      legs.push({first,start,name,end:s.frames,seconds:s.progress.clock-start,metres:front()-at});
      event('arrival',legs.at(-1));
    }
    await feedback();
    assert(actor().speed===0 && Math.abs(station-front())<=9);
    if(!manual().locked)s=await key('doors');
    await waitUntil(()=>manual().locked,10000);
    if(i===0)await call({op:'capture',path:join(out,'live-cab.png')});
    const opened=s.progress.clock;
    await waitUntil(()=>s.progress.clock-opened>=5 && (i===stops.length-1 ||
      (manual().duty.timing.departure_minute*60-s.progress.clock%86400+129600)%86400-43200<3.8),150000);
    s=await key('doors');
    await waitUntil(()=>!manual().locked,60000);
    s=await status();
    const served=manual().duty.served;
    assert.equal(served,i+1,'platform exchange at '+name);
    const row={name,served,frame:s.frames,time:s.progress.clock,gap:station-front(),
      overspeed_s:manual().duty.overspeed_s,aboard:manual().t15.load.aboard};
    incidents=Math.max(incidents,(s.police.runtime?.last_notice?.sequence??notice)-notice);
    calls.push(row);
    event('service',row);
    console.log('Live',name,'served',served,'overspeed',row.overspeed_s,'incidents',incidents);
  }
  s=await key('interact');
  assert(!r().driving,'driver handover');
  return {id,calls,legs,incidents};
}
