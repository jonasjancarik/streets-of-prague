// Real-time Physical wall impact -> actual audio backend submission.
// Root owns the exclusive device run. No scripted dt/step/place/spawn commands.
// node scripts/rust-wall-audio-smoke.mjs [--binary=FILE] [--seed-profile=DIR]
// --self-test is CPU-only and never starts a game.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {existsSync,mkdirSync,readFileSync,statSync,writeFileSync} from 'node:fs';
import {createServer} from 'node:net';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {confirmsPort} from './rust-portable-smoke.mjs';
const root=resolve(import.meta.dirname,'..'),target=[24,-159];
const hash=b=>createHash('sha256').update(b).digest('hex');
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
const clamp=(v,lo=-1,hi=1)=>Math.max(lo,Math.min(hi,v));
function read(path,max=8*1024*1024){assert(statSync(path).isFile()&&statSync(path).size<=max,`file bound ${path}`);return readFileSync(path);}
const seedFile=p=>join(p,`kv-${Buffer.from('save:hand:1').toString('hex')}.json`);
export function pursuit(car){
  assert([car.x,car.y,car.h,car.vx,car.vy].every(Number.isFinite),'nonfinite observed car');
  const v=Math.hypot(car.vx,car.vy),dx=target[0]-car.x,dy=target[1]-car.y,d=Math.hypot(dx,dy);
  const error=Math.atan2(Math.sin(Math.atan2(dy,dx)-car.h),Math.cos(Math.atan2(dy,dx)-car.h));
  const curve=2*Math.sin(error)/Math.max(d,3);
  const range=Math.min(Math.atan(2.42/5.28),.065+Math.atan(2.42*12/(v*v+1)));
  return {throttle:clamp((4.5-v)*.8,-1,.7),steer:clamp((Math.atan(2.42*curve)+.0027*v*v*curve)/range)};
}
export function queued(delivery){
  const m=/^Queued \{ selected: (\w+), recorded: (true|false), parts: (\d+) \}$/.exec(delivery);
  assert(m,'actual crash backend did not queue the genuine notification');
  const value={selected:m[1],recorded:m[2]==='true',parts:Number(m[3])};
  assert(value.parts>0&&value.parts<=64,'queued impact has no bounded audible recipe parts');return value;
}
export function selfTest(){
  assert.deepEqual(queued('Queued { selected: Wall, recorded: true, parts: 4 }'),{selected:'Wall',recorded:true,parts:4});
  for(const s of ['no_device','Suppressed(Distance)','Rejected(MixerFull)','Queued { selected: Wall, recorded: false, parts: 0 }'])assert.throws(()=>queued(s));
  for(const h of [0,Math.PI/2,Math.PI,-Math.PI/2])for(const v of [0,1.2,4.5,5,8]){
    const c=pursuit({x:1,y:-179,h,vx:v,vy:0});assert(Object.values(c).every(Number.isFinite));assert(c.steer>=-1&&c.steer<=1&&c.throttle>=-1&&c.throttle<=.7);
    if(v>5)assert(c.throttle<0);
  }
  assert.throws(()=>pursuit({x:NaN,y:0,h:0,vx:0,vy:0}));
  console.log('Wall audio smoke CPU parser/pursuit checks pass; no game launched.');
}
export async function main(argv){
  assert(argv.every(a=>a.startsWith('--binary=')||a.startsWith('--seed-profile=')),'unknown wall audio smoke option');
  const option=k=>argv.find(a=>a.startsWith(`--${k}=`))?.slice(k.length+3);
  const binary=resolve(root,option('binary')??'rust/target/release/sop-native.exe');
  const seedProfile=resolve(root,option('seed-profile')??'docs/evidence/rust-traffic-smoke/1796071307065-18068/profile');
  const seed=read(seedFile(seedProfile),1024*1024),data=JSON.parse(seed);
  assert(data.v===2&&data.car===null&&data.clock===43200,'supply the genuine known-safe on-foot noon hand:1');
  const out=join(root,'docs/evidence/rust-wall-audio-smoke',`${Date.now()}-${process.pid}`);
  assert(!existsSync(out));mkdirSync(out,{recursive:true});const profile=join(out,'profile');mkdirSync(profile);writeFileSync(seedFile(profile),seed,{flag:'wx'});
  const result={passed:false,realtime:true,scripted:false,performance_qualified:false,audible_quality_qualified:false,
    binary,binary_sha256:hash(read(binary,512*1024*1024)),seed_profile:seedProfile,seed_sha256:hash(seed),target,
    observer_hashes:Object.fromEntries(['rust-wall-audio-smoke.mjs','rust-portable-smoke.mjs','rust-control.mjs','game-lock.mjs'].map(f=>[f,hash(read(join(root,'scripts',f)))])),trace:[]};
  let child,done,port,confirmed=false,exited=false,log='',last,slot,timer,aborted;
  let deadline;
  const check=()=>{assert(!aborted,aborted);assert(Date.now()<deadline,'whole wall audio scenario timed out');assert(!exited,'owned native process exited');};
  const onSignal=()=>{aborted='interrupted';child?.kill();};
  const mark=(label,s=last)=>{assert(result.trace.length<32);result.trace.push({label,game:s.game,progress:s.progress,context:s.audio_context,crashes:s.audio?.crashes});};
  async function call(value){assert(!['step','place','spawn'].includes(value.op),'real-time smoke forbids simulation/test placement');check();assert(confirmed,'owned JSON port not confirmed');last=await send(value,port);check();return last;}
  function healthy(s){assert.equal(s.handling,'physical');assert(s.ground_ready&&!s.blocked&&!s.camera_blocked,'active support unavailable');assert(s.follow_camera?.error===null);if(s.presentation_error)assert.fail(s.presentation_error);if(s.tile_errors?.length)assert.fail(JSON.stringify(s.tile_errors));return s;}
  async function poll(){return healthy(await call({op:'status'}));}
  async function waitFor(ms,test,label){const end=Date.now()+ms;while(Date.now()<end){const s=await poll();if(test(s))return s;await sleep(40);}throw Error(label);}
  async function audioClock(moving){await sleep(200);const a=await poll();await sleep(240);const b=await poll();assert(moving?b.audio_context.clock_frames>a.audio_context.clock_frames:b.audio_context.clock_frames===a.audio_context.clock_frames,'actual output callback clock disagrees with source hold');return b;}
  try{
    slot=await checkIn('bench','Exclusive real-time ordinary Physical wall audio correctness');await slot.take();
    deadline=Date.now()+180000;
    for(const sig of ['SIGINT','SIGTERM','SIGHUP']){process.removeAllListeners(sig);process.on(sig,onSignal);}
    const reservation=createServer();await new Promise((r,j)=>{reservation.once('error',j);reservation.listen(0,'127.0.0.1',r);});port=reservation.address().port;await new Promise((r,j)=>reservation.close(e=>e?j(e):r()));
    const args=['--stream','--source-atmosphere','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--save-dir',profile,'--resume','hand:1','--test-port',String(port),'--width','960','--height','640'];result.args=args;
    child=spawn(binary,args,{cwd:root,windowsHide:true,env:{...process.env,NO_COLOR:'1',RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
    done=new Promise(r=>{child.once('error',e=>{exited=true;r({error:String(e)});});child.once('exit',(code,signal)=>{exited=true;r({code,signal});});});
    for(const stream of [child.stdout,child.stderr])stream.on('data',b=>{if(Buffer.byteLength(log)+b.length>8*1024*1024){aborted='native log bound';child.kill();}else log+=b;});
    timer=setTimeout(()=>{aborted='whole scenario deadline';child.kill();},180000);
    const listenUntil=Date.now()+30000;while(Date.now()<listenUntil){check();if(confirmsPort(log,port)){confirmed=true;break;}await sleep(30);}assert(confirmed,'actual owned native JSON port confirmation failed');
    const readyUntil=Date.now()+90000;let s;
    while(Date.now()<readyUntil){s=await call({op:'status'});if(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(50);}
    assert(s.ready&&s.graphics?.ready&&!s.graphics.initializing&&!s.restoring&&s.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted,'real-time startup readiness timed out');
    healthy(s);assert(!s.game.driving&&!s.game.boarding.play);assert(Math.hypot(s.game.walker.x-2.7,s.game.walker.y+184)<.02,'source seed did not restore known-safe actual geography');
    s=await call({op:'audio_start'});s=await call({op:'audio_radio',on:false});
    assert(!s.audio_preferences.radio_on,'real radio preference did not disable network radio');
    assert(s.audio.device&&s.audio_context.present&&s.audio_context.running&&s.audio.samples.every(Boolean),'real output/source samples unavailable');
    await audioClock(true);mark('actual-output-running');
    result.target_surface=await call({op:'surface',x:target[0],y:target[1]});
    await call({op:'input',input:{throttle:1}});
    s=await waitFor(3000,s=>s.game.walker.y>=-181.5,'ordinary north walk did not approach hatch');
    await call({op:'input',input:{}});s=await call({op:'interact'});assert(s.game.boarding.play?.kind==='in','ordinary E did not start hatch boarding');
    s=await waitFor(7000,s=>s.game.driving&&!s.game.boarding.play,'ordinary timed entry did not finish');
    const key=s.player_vehicle.key,epoch=s.pause_menu.scene_epoch,observed=s.audio.crashes.observed;
    assert(Number.isSafeInteger(key)&&key===epoch*2**32+2,'controlled body is not the genuine foreground hatch');
    assert.equal(s.audio.crashes.capacity,64);mark('ordinary-hatch-occupied',s);
    const driveUntil=Date.now()+20000;let event;
    while(Date.now()<driveUntil){
      s=await poll();assert(s.game.driving,'lost occupied Hatch before notification');
      event=s.audio.crashes.recent.find(e=>e.kind==='wall'&&e.speed>=1.2&&e.a===key&&e.epoch===epoch);
      if(event)break;
      assert(Math.hypot(s.game.car.vx,s.game.car.vy)<=5,'observed Physical speed exceeded 5m/s scenario cap');
      await call({op:'input',input:pursuit(s.game.car)});await sleep(40);
    }
    await call({op:'input',input:{handbrake:true}});
    assert(event&&s.audio.crashes.observed>observed,'bounded ordinary drive produced no genuine wall audio notification');
    assert.equal(event.mass,1100);assert.equal(event.b,null);assert.equal(event.listener.occupied,key);
    assert([...event.point,...event.listener.point,...(event.listener.right??[])].every(Number.isFinite));
    assert(Math.hypot(event.point[0]-event.listener.point[0],event.point[1]-event.listener.point[1])<4,'event/listener spatial binding inconsistent with actual hatch');
    assert(Math.hypot(event.listener.point[0]-s.game.car.x,event.listener.point[1]-s.game.car.y)<1,'captured occupied listener detached from observed controlled car');
    result.impact={event,backend:queued(event.delivery),captured_car:s.game.car,listener_before_exit:event.listener};mark('genuine-wall-queued',s);
    s=await waitFor(4000,s=>Math.hypot(s.game.car.vx,s.game.car.vy)<.05,'ordinary braking did not stop after wall notification');
    s=await audioClock(true);const count=s.audio.crashes.observed;
    await call({op:'pause',value:true});s=await audioClock(false);assert(s.game.paused&&!s.audio_context.running);assert.equal(s.audio.crashes.observed,count,'held source step replayed impact');mark('paused-no-replay',s);
    await call({op:'pause',value:false});s=await audioClock(true);assert.equal(s.audio.crashes.observed,count,'unpause replayed retained impact');
    // Exit only through the ordinary source helper; blocked wall-side egress may
    // legitimately keep the occupant seated and is reported as an explicit gap.
    s=await call({op:'interact'});s=await waitFor(5000,s=>!s.game.boarding.play,'ordinary exit animation timed out');
    result.exit={on_foot:!s.game.driving,boarding:s.game.boarding,scope:s.game.driving?'source blocked exit; occupied save retained':'ordinary stopped hatch exit'};
    if(!s.game.driving)await call({op:'view',view:'eye'});mark('post-impact-before-source-quit',s);
    await call({op:'input',input:{}});await call({op:'shutdown'});
    const quitUntil=Date.now()+20000;while(!exited&&Date.now()<quitUntil)await sleep(30);assert(exited,'source quit/final-save timeout');result.exit_code=await done;assert.equal(result.exit_code.code,0,log);
    assert(!/panicked|uncaptured GPU error/i.test(log));assert.equal(hash(read(seedFile(seedProfile),1024*1024)),hash(seed),'original source profile changed');
    result.passed=true;
  }catch(error){result.error=error.stack??String(error);throw error;
  }finally{
    clearTimeout(timer);
    if(child&&!exited){if(confirmed)try{await send({op:'input',input:{handbrake:true}},port);await send({op:'shutdown'},port);}catch{}
      await Promise.race([done,sleep(3000)]);if(!exited){child.kill();await Promise.race([done,sleep(3000)]);}}
    result.cleanup={exited};if(child&&!exited)result.passed=false;
    result.last=last;writeFileSync(join(out,'native.log'),log);
    const text=JSON.stringify(result,null,2);
    if(Buffer.byteLength(text)<=16*1024*1024)writeFileSync(join(out,'result.json'),text);
    else{result.passed=false;writeFileSync(join(out,'result.json'),JSON.stringify({passed:false,error:'result byte budget',binary_sha256:result.binary_sha256,cleanup:result.cleanup}));}
    slot?.out();for(const sig of ['SIGINT','SIGTERM','SIGHUP'])process.removeListener(sig,onSignal);
  }
  assert(result.passed,'wall audio child did not retire');console.log(`Real-time wall/audio submission check passed: ${out}`);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
  if(process.argv.slice(2).includes('--self-test'))selfTest();else main(process.argv.slice(2)).catch(e=>{console.error(e);process.exitCode=1;});
}
