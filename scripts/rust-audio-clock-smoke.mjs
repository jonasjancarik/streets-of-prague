// Real native output callback and source hold/toggle/start transitions.
// No loopback PCM or audible/device-interruption qualification is implied.
import {spawn} from 'node:child_process';
import {writeFileSync,mkdirSync} from 'node:fs';
import {createServer} from 'node:net';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
import {sourceAmbienceInputs} from './rust-native-ambience-oracle.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage8/audio-clock',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
const oracle=await sourceAmbienceInputs(join(root,'public/data/ujezd_now'));
const slot=await checkIn('bench','Exclusive native source audio clock correctness (no timing)');await slot.take();
const reservation=createServer();await new Promise(r=>reservation.listen(0,'127.0.0.1',r));const port=reservation.address().port;await new Promise(r=>reservation.close(r));
const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--test-port',String(port),'--scripted'],{cwd:root,windowsHide:true,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false,confirmed=false;child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);const done=new Promise(r=>{child.on('error',error=>{exited=true;r({error:String(error)});});child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=v=>{assert(confirmed&&!exited,'own native API must be confirmed before commands');return send(v,port);},timeout=setTimeout(()=>child.kill(),120000),trace=[];let s;
async function status(name){s=await command({op:'status'});trace.push({name,on:s.audio_on,paused:s.game.paused,context:s.audio_context,ambience:s.ambience});return s;}
async function clockMoves(expected,name){await sleep(200);const a=(await status(name+'-a')).audio_context.clock_frames;await sleep(200);const b=(await status(name+'-b')).audio_context.clock_frames;assert(expected?b>a:b===a,`${name}: callback ${a} -> ${b}`);}
try{
 const listenUntil=Date.now()+15000;while(Date.now()<listenUntil){assert(!exited,log);const plain=log.replace(/\x1b\[[0-9;]*m/g,'');if(plain.split('\n').some(l=>l.includes('native test API listening')&&l.includes(String(port)))){confirmed=true;break;}await sleep(30);}assert(confirmed,'child did not confirm binding its own port');
 const deadline=Date.now()+60000;while(Date.now()<deadline){assert(!exited,log);try{s=await command({op:'status'});}catch{}if(s?.ambience?.load_error)throw Error(s.ambience.load_error);if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted&&s.ambience?.attached)break;await sleep(50);}assert(s?.ground_ready,log);assert(s.audio.device,`actual output unavailable: ${s.audio_context.error}`);assert(s.audio_context.present&&s.audio_context.running);assert(s.audio.samples.every(Boolean));
 function verifyAmbience(state){
 const a=state.ambience;assert(a.enabled&&a.density_ready&&a.attached);assert.equal(a.load_error,null);assert.equal(a.input_error,null);assert.equal(a.bank_and_filter_bytes,112080440);assert(a.density_bytes>0);assert.equal(a.queue_full,0);assert.equal(a.invalid,0);assert.equal(a.incomplete,0);assert.equal(a.attach_rejected,0);
 const expected=oracle.spatial(...a.cached.actor);for(const key of ['busy','road']){assert(Math.abs(a.cached[key]-expected[key])<1e-12,key+' actual source spatial mismatch');assert.equal(a.last_frame[key],a.cached[key]);}
 assert.equal(a.last_frame.hour,(state.progress.clock%86400)/3600);assert.equal(a.last_frame.rain,state.progress.weather.conditions.rain);assert.equal(a.last_frame.snow,state.progress.weather.conditions.snow);assert.equal(a.last_frame.aloft,0);assert.equal(a.last_frame.shelter,state.audio.feet.shelter);
 for(const [i,v]of oracle.season(state.progress.season).entries())assert(Math.abs(a.last_frame.season[i]-v)<1e-12,'actual season input');
 assert(a.calls>0);return a;
}
s=await command({op:'step',dt:1/60,input:{}});verifyAmbience(s);assert.equal(s.ambience.last_submission,'Queued');
const admitted=s.ambience.calls,cadence=s.ambience.cadence_remaining;for(let i=0;i<5;i++){const t=await command({op:'status'});assert.equal(t.ambience.calls,admitted);assert.equal(t.ambience.cadence_remaining,cadence);}
s=await command({op:'audio_start'});assert(!s.audio_context.start_listener);await clockMoves(true,'initial');
 s=await command({op:'pause',value:true});assert(!s.audio_context.running);await clockMoves(false,'held');
 s=await command({op:'audio',on:false});assert(!s.audio_context.running);s=await command({op:'pause',value:false});assert(!s.audio_context.running);await clockMoves(false,'unpause-while-muted');
 s=await command({op:'audio',on:true});assert(s.audio_context.running);await clockMoves(true,'toggle-resumes');
 s=await command({op:'pause',value:true});assert(!s.audio_context.running);s=await command({op:'audio',on:false});s=await command({op:'audio',on:true});assert(s.game.paused&&s.audio_context.running);const heldCadence=s.ambience.cadence_remaining;for(let i=0;i<5;i++){s=await command({op:'step',dt:1/60,input:{}});assert(s.audio_context.running);}assert.equal(s.ambience.cadence_remaining,heldCadence,'paused render dt advanced source busyT');await clockMoves(true,'toggle-on-while-game-paused');
 s=await command({op:'audio',on:false});assert(s.audio_context.running);await clockMoves(true,'muted-clock-continues');
 s=await command({op:'pause',value:false});s=await command({op:'pause',value:true});s=await command({op:'pause',value:false});assert(!s.audio_context.running);s=await command({op:'audio_start'});assert(!s.audio_context.running,'removed constructor start listener resumed context');
 s=await command({op:'audio',on:true});assert(s.audio_context.running);s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});s=await command({op:'view',view:'eye'});for(let i=0;i<180;i++){s=await command({op:'step',dt:1/60,input:{throttle:1}});assert(!s.error,s.error);}assert(s.audio.feet.calls>2);assert(s.audio.feet.recent.every(r=>r.delivery.startsWith('Queued(')));assert.equal(s.audio.stats.oneshot.lifecycle_drop,0);assert.equal(s.audio.stats.oneshot.unready,0);await clockMoves(true,'actual-footfall-submissions');
 verifyAmbience(s);assert.equal(s.ambience.last_submission,'Queued');
 assert(s.audio.weather.calls>180,'owned clear Weather did not reach actual callback');assert.equal(s.audio.weather.input_error,null);assert(s.audio.weather.last.startsWith('Queued'));assert.equal(s.audio.weather.stats.queue_full,0);assert.equal(s.audio.weather.stats.thunder_full,0);assert.equal(s.audio.weather.stats.invalid,0);const weatherCalls=s.audio.weather.calls;for(let i=0;i<5;i++)assert.equal((await command({op:'status'})).audio.weather.calls,weatherCalls,'status replayed weather audio');
 const footfalls=s.audio.feet.calls;s=await command({op:'horn',on:true});assert(!s.audio.horn.held,'on-foot key press became occupied horn');
 s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});s=await command({op:'interact'});assert(!s.error,s.error);for(let i=0;i<240;i++){s=await command({op:'step',dt:1/60,input:{}});if(s.game.driving&&!s.game.boarding.play)break;}assert(s.game.driving&&!s.game.boarding.play);
 s=await command({op:'horn',on:true});assert(s.audio.horn.held);assert(s.audio.horn.last.startsWith('Queued'));const calls=s.audio.horn.calls;s=await command({op:'horn',on:true});assert.equal(s.audio.horn.last,'Unchanged');assert.equal(s.audio.horn.calls,calls+1);const held=s.audio.horn.calls;for(let i=0;i<5;i++)assert.equal((await command({op:'status'})).audio.horn.calls,held);
 s=await command({op:'pause',value:true});s=await command({op:'horn',on:true});assert(s.audio.horn.held);assert(s.audio.horn.last.startsWith('Queued'),'held-context call did not release existing source singleton');s=await command({op:'horn',on:false});assert(!s.audio.horn.held);s=await command({op:'pause',value:false});
 s=await command({op:'horn',on:true});assert(s.audio.horn.held);s=await command({op:'interact'});assert(!s.error,s.error);for(let i=0;i<120;i++){s=await command({op:'step',dt:1/60,input:{}});if(!s.game.driving&&!s.game.boarding.play)break;}assert(!s.game.driving&&!s.game.boarding.play);assert(!s.audio.horn.held,'leaving car retained input horn');assert.equal(s.audio.horn.stats.queue_full,0);assert.equal(s.audio.horn.stats.bell_full,0);
 for(const view of ['third','overhead','eye']){s=await command({op:'view',view});await command({op:'capture',path:join(out,`controls-${view}.png`)});}
 await command({op:'shutdown'});assert.equal(await done,0,log);writeFileSync(join(out,'result.json'),JSON.stringify({trace,footfalls,horn_calls:s.audio.horn.calls,last:s},null,2));console.log(`Passed: actual native output callback, source hold/mute/unpause/toggle-on while paused/removed start listener, ${footfalls} footfalls and ${s.audio.horn.calls} actual horn input/release calls; ${out}`);
}finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(out,'native.log'),log);writeFileSync(join(out,'last.json'),JSON.stringify({trace,last:s},null,2));slot.out();}
