// Native ordinary FPV walking/jumping versus actual source WalkingGait.
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createServer} from 'node:net';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import ts from 'typescript';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage8/footfalls-smoke',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
const source=readFileSync(join(root,'src/streetView.ts'),'utf8'),ast=ts.createSourceFile('streetView.ts',source,ts.ScriptTarget.Latest,true),klass=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='WalkingGait');assert(klass);
const Gait=new Function(ts.transpileModule(klass.getText(ast).replace(/^export\s+/, '')+';return WalkingGait;',{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)(),gait=new Gait();
const slot=await checkIn('game','Native source FPV gait contacts, mute/pause and material readiness');await slot.take();
const reservation=createServer();await new Promise(r=>reservation.listen(0,'127.0.0.1',r));const port=reservation.address().port;await new Promise(r=>reservation.close(r));
const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--test-port',String(port),'--scripted','--mute'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);const done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{exited=true;r(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),timeout=setTimeout(()=>child.kill(),120000),command=v=>send(v,port),states=[];let s,wasActive=false,on=true,contacts=0,calls=0;
async function step(input={},dt=1/60){
 const before=s,active=before.game.view==='eye'&&!before.game.boarding.play&&!before.game.driving&&before.game.walker.down<=0;
 s=await command({op:'step',dt,input});
 if(!before.game.paused){
  if(!active&&wasActive)gait.reset();wasActive=active;
  if(active){const w=s.game.walker,contact=gait.advance(dt,Math.hypot(w.x-before.game.walker.x,w.y-before.game.walker.y),(w.animation.name==='jump'&&w.animation.t<22/24)||!!w.flight);if(contact){contacts++;if(on){calls++;assert.equal(s.audio.feet.recent.at(-1).kind,contact);assert.equal(s.audio.feet.recent.at(-1).shelter,0);assert.notEqual(s.audio.feet.recent.at(-1).footing,null);assert.equal(s.audio.feet.recent.at(-1).world_error,null);}}}
 }
 assert.equal(s.audio.feet.contacts,contacts);assert.equal(s.audio.feet.calls,calls);
 for(const key of ['phase','strength','landing'])assert(Math.abs(s.audio.feet[key]-gait[key])<1e-10,`actual source ${key}`);
 assert.equal(s.progress.weather.kind,'clear');assert(s.progress.weather.fixed);assert.equal(s.progress.weather.conditions.wet,0);assert.equal(s.progress.weather.conditions.cover,0);states.push(s);return s;
}
try{
 const deadline=Date.now()+60000;while(Date.now()<deadline){assert(!exited,log);try{s=await command({op:'status'});}catch{}if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(50);}assert(s?.ground_ready);
 s=await command({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0});
 for(let i=0;i<60;i++)await step({throttle:1});assert(s.game.distance_walked>1);assert.equal(calls,0,'TPV invented footsteps');
 s=await command({op:'view',view:'eye'});for(let i=0;i<180;i++)await step({throttle:1});assert(calls>2);
 // Gait's own contact follows an ordinary jump; simple jumps have no flight outcome.
 let landCalls=0;await step({jump:true});for(let i=0;i<80;i++){const before=calls;await step();if(calls>before&&s.audio.feet.recent.at(-1).kind==='land')landCalls++;}
 assert.equal(landCalls,1);assert(!s.player_outcomes.landed,'simple-jump foot contact was inferred from flight outcome');
 s=await command({op:'pause',value:true});for(let i=0;i<10;i++)await step({throttle:1,jump:true},.05);s=await command({op:'pause',value:false});
 const atMute=calls;s=await command({op:'audio',on:false});on=false;for(let i=0;i<120;i++)await step({throttle:1,run:true});assert.equal(calls,atMute);assert(contacts>calls);
 s=await command({op:'audio',on:true});on=true;assert.equal(s.audio.feet.calls,atMute);for(let i=0;i<60;i++)await step({throttle:-1});assert(calls>atMute);
 const held=calls;for(let i=0;i<5;i++)assert.equal((await command({op:'status'})).audio.feet.calls,held,'status replayed a footfall');
 s=await command({op:'view',view:'third'});await step();assert.equal(s.audio.feet.phase,0);assert.equal(s.audio.feet.strength,0);assert(!s.audio.feet.active);
 s=await command({op:'view',view:'eye'});for(let i=0;i<60;i++)await step({throttle:-1});assert(s.audio.feet.active);
 assert(s.audio.feet.recent.every(r=>r.delivery==='no_device'));assert(!s.audio.device);assert(s.audio.feet.recent.every((r,i,a)=>i===0||r.sequence>a[i-1].sequence));
 await command({op:'shutdown'});assert.equal(await done,0,log);writeFileSync(join(out,'result.json'),JSON.stringify({contacts,calls,states},null,2));console.log(`Passed: ${states.length} ordinary control steps, ${contacts} source FPV contacts/${calls} calls, jump landing, TPV exclusion, mute/pause/view reset and actual weather/footing readiness`);
}finally{clearTimeout(timeout);if(!exited){child.kill();await Promise.race([done,sleep(1000)]);}writeFileSync(join(out,'native.log'),log);writeFileSync(join(out,'last.json'),JSON.stringify({contacts,calls,last:s},null,2));slot.out();}
