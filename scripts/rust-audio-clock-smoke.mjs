// Real native output callback and source hold/toggle/start transitions.
// No loopback PCM or audible/device-interruption qualification is implied.
import {spawn} from 'node:child_process';
import {writeFileSync,mkdirSync} from 'node:fs';
import {createServer} from 'node:net';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage8/audio-clock',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Native source audio clock and actual output callback');await slot.take();
const reservation=createServer();await new Promise(r=>reservation.listen(0,'127.0.0.1',r));const port=reservation.address().port;await new Promise(r=>reservation.close(r));
const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--test-port',String(port),'--scripted'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=v=>send(v,port),timeout=setTimeout(()=>child.kill(),120000),trace=[];let s;
async function status(name){s=await command({op:'status'});trace.push({name,on:s.audio_on,paused:s.game.paused,context:s.audio_context});return s;}
async function clockMoves(expected,name){await sleep(200);const a=(await status(name+'-a')).audio_context.clock_frames;await sleep(200);const b=(await status(name+'-b')).audio_context.clock_frames;assert(expected?b>a:b===a,`${name}: callback ${a} -> ${b}`);}
try{
 const deadline=Date.now()+60000;while(Date.now()<deadline){assert(!exited,log);try{s=await command({op:'status'});}catch{}if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(50);}assert(s?.ground_ready,log);assert(s.audio.device,`actual output unavailable: ${s.audio_context.error}`);assert(s.audio_context.present&&s.audio_context.running);assert(s.audio.samples.every(Boolean));
 s=await command({op:'audio_start'});assert(!s.audio_context.start_listener);await clockMoves(true,'initial');
 s=await command({op:'pause',value:true});assert(!s.audio_context.running);await clockMoves(false,'held');
 s=await command({op:'audio',on:false});assert(!s.audio_context.running);s=await command({op:'pause',value:false});assert(!s.audio_context.running);await clockMoves(false,'unpause-while-muted');
 s=await command({op:'audio',on:true});assert(s.audio_context.running);await clockMoves(true,'toggle-resumes');
 s=await command({op:'pause',value:true});assert(!s.audio_context.running);s=await command({op:'audio',on:false});s=await command({op:'audio',on:true});assert(s.game.paused&&s.audio_context.running);for(let i=0;i<5;i++){s=await command({op:'step',dt:1/60,input:{}});assert(s.audio_context.running);}await clockMoves(true,'toggle-on-while-game-paused');
 s=await command({op:'audio',on:false});assert(s.audio_context.running);await clockMoves(true,'muted-clock-continues');
 s=await command({op:'pause',value:false});s=await command({op:'pause',value:true});s=await command({op:'pause',value:false});assert(!s.audio_context.running);s=await command({op:'audio_start'});assert(!s.audio_context.running,'removed constructor start listener resumed context');
 s=await command({op:'audio',on:true});assert(s.audio_context.running);s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});s=await command({op:'view',view:'eye'});for(let i=0;i<180;i++){s=await command({op:'step',dt:1/60,input:{throttle:1}});assert(!s.error,s.error);}assert(s.audio.feet.calls>2);assert(s.audio.feet.recent.every(r=>r.delivery.startsWith('Queued(')));assert.equal(s.audio.stats.oneshot.lifecycle_drop,0);assert.equal(s.audio.stats.oneshot.unready,0);await clockMoves(true,'actual-footfall-submissions');
 assert(s.audio.weather.calls>180,'owned clear Weather did not reach actual callback');assert.equal(s.audio.weather.input_error,null);assert(s.audio.weather.last.startsWith('Queued'));assert.equal(s.audio.weather.stats.queue_full,0);assert.equal(s.audio.weather.stats.thunder_full,0);assert.equal(s.audio.weather.stats.invalid,0);const weatherCalls=s.audio.weather.calls;for(let i=0;i<5;i++)assert.equal((await command({op:'status'})).audio.weather.calls,weatherCalls,'status replayed weather audio');
 const footfalls=s.audio.feet.calls;s=await command({op:'horn',on:true});assert(!s.audio.horn.held,'on-foot key press became occupied horn');
 s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});s=await command({op:'interact'});assert(!s.error,s.error);for(let i=0;i<240;i++){s=await command({op:'step',dt:1/60,input:{}});if(s.game.driving&&!s.game.boarding.play)break;}assert(s.game.driving&&!s.game.boarding.play);
 s=await command({op:'horn',on:true});assert(s.audio.horn.held);assert(s.audio.horn.last.startsWith('Queued'));const calls=s.audio.horn.calls;s=await command({op:'horn',on:true});assert.equal(s.audio.horn.last,'Unchanged');assert.equal(s.audio.horn.calls,calls+1);const held=s.audio.horn.calls;for(let i=0;i<5;i++)assert.equal((await command({op:'status'})).audio.horn.calls,held);
 s=await command({op:'pause',value:true});s=await command({op:'horn',on:true});assert(s.audio.horn.held);assert(s.audio.horn.last.startsWith('Queued'),'held-context call did not release existing source singleton');s=await command({op:'horn',on:false});assert(!s.audio.horn.held);s=await command({op:'pause',value:false});
 s=await command({op:'horn',on:true});assert(s.audio.horn.held);s=await command({op:'interact'});assert(!s.error,s.error);for(let i=0;i<120;i++){s=await command({op:'step',dt:1/60,input:{}});if(!s.game.driving&&!s.game.boarding.play)break;}assert(!s.game.driving&&!s.game.boarding.play);assert(!s.audio.horn.held,'leaving car retained input horn');assert.equal(s.audio.horn.stats.queue_full,0);assert.equal(s.audio.horn.stats.bell_full,0);
 for(const view of ['third','overhead','eye']){s=await command({op:'view',view});await command({op:'capture',path:join(out,`controls-${view}.png`)});}
 await command({op:'shutdown'});assert.equal(await done,0,log);writeFileSync(join(out,'result.json'),JSON.stringify({trace,footfalls,horn_calls:s.audio.horn.calls,last:s},null,2));console.log(`Passed: actual native output callback, source hold/mute/unpause/toggle-on while paused/removed start listener, ${footfalls} footfalls and ${s.audio.horn.calls} actual horn input/release calls; ${out}`);
}finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(out,'native.log'),log);writeFileSync(join(out,'last.json'),JSON.stringify({trace,last:s},null,2));slot.out();}
