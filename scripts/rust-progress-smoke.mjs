// Native runtime admission and wall-time integration; never a performance run.
import {spawn} from 'node:child_process';
import {mkdirSync, writeFileSync} from 'node:fs';
import {resolve, join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage9/progress-smoke');mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust clock wallet health runtime admission');await slot.take();
const port=5800,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--at=1,-181.12','--test-port',String(port),'--scripted','--mute'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);
const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=async v=>{const s=await send(v,port);assert(!s.error,JSON.stringify(s));return s;},timeout=setTimeout(()=>child.kill(),120000),states=[];
const week=604800,delta=(a,b)=>(b-a+week)%week;
try{
 let s;const deadline=Date.now()+60000;
 while(Date.now()<deadline){if(exited)throw Error(log);try{s=await send({op:'status'},port);}catch{}if(s?.streaming?.failed)throw Error(JSON.stringify(s.tile_errors));if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(100);}
 assert(s?.ground_ready,'native progress world did not converge');
 const start=s;assert.equal(s.progress.money,10000);assert.equal(s.progress.health,100);assert.equal(s.progress.ticket,null);assert(s.progress.season>=1&&s.progress.season<=365);
 assert(Math.abs(s.wall_time_ms-Date.now())<2000,'host timestamp');
 const fmt=new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Prague',weekday:'short',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'});
 const parts=Object.fromEntries(fmt.formatToParts(s.wall_time_ms).map(p=>[p.type,p.value]));
 const civil=['Mon','Tue','Wed','Thu','Fri','Sat','Sun'].indexOf(parts.weekday)*86400+Number(parts.hour)*3600+Number(parts.minute)*60+Number(parts.second);
 assert(Math.min(delta(civil,s.progress.clock),delta(s.progress.clock,civil))<60,'source Prague startup time');
 // Render/status/capture must never advance shared simulation owners.
 await command({op:'capture',path:join(out,'hud.png')});await sleep(150);
 s=await command({op:'status'});assert.equal(s.progress.clock,start.progress.clock);
 for(let i=0;i<30;i++){s=await command({op:'step',dt:1/60});states.push(s);}
 assert(Math.abs(delta(start.progress.clock,s.progress.clock)-.5)<1e-7);
 assert.equal(s.progress.money,10000);assert.equal(s.progress.health,100);
 await command({op:'pause',value:true});const paused=s;
 for(let i=0;i<5;i++)s=await command({op:'step',dt:.05,input:{throttle:1,jump:true}});
 assert.equal(s.game.elapsed,paused.game.elapsed);assert.deepEqual(s.progress,paused.progress);
 await command({op:'pause',value:false});s=await command({op:'step',dt:.05});
 assert(Math.abs(delta(paused.progress.clock,s.progress.clock)-.05)<1e-8);
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({start,states,paused,end:s},null,2));
 console.log('Passed: Prague civil startup, source wallet/health defaults, rendered HUD, admitted .55 seconds, pause and render-only holds');
}finally{clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}writeFileSync(join(out,'native.log'),log);slot.out();}
