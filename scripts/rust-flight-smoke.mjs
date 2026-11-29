// Real mapped bridge ledge flight. Ordinary controls; no injected flight state.
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage5/flight-smoke');mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust bridge jump, flight and prepared canopy');await slot.take();
const port=5801,child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--at=330,-15.7','--test-port',String(port),'--scripted','--mute','--width','1920','--height','1080'],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
let log='',exited=false;child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
const sleep=ms=>new Promise(r=>setTimeout(r,ms)),command=async v=>{const s=await send(v,port);assert(!s.error,JSON.stringify(s));return s;},timeout=setTimeout(()=>child.kill(),180000),states=[],trials=[];
const step=async input=>{const s=await command({op:'step',dt:1/60,input});assert(s.ground_ready);assert.equal(s.handling,'physical');assert(s.canopy_ready);assert.equal(s.canopy_buffer_bytes,4160);states.push(s);return s;};
async function capture(name,s){
 for(const view of ['third','overhead','eye']){
   await command({op:'view',view});const path=join(out,`${name}-${view}.png`);await command({op:'capture',path});
   const m=JSON.parse(readFileSync(path.replace(/\.png$/,'.json')));
   assert.equal(m.canopy_buffer_bytes,4160);assert.equal(!!m.foreground.canopy,s.game.walker.flight_pose.canopy_visible);
 }
 await command({op:'view',view:'third'});
}
try{
 const begin=Date.now();let s;
 while(Date.now()-begin<60000){if(exited)throw Error(log);try{s=await send({op:'status'},port);}catch{}if(s?.streaming?.failed)throw Error(JSON.stringify(s.tile_errors));if(s?.ground_ready&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)break;await sleep(100);}
 assert(s?.ground_ready&&s.canopy_ready,'flight neighbourhood/resources did not converge');assert.equal(s.canopy_buffer_bytes,4160);
 let route;
 for(const x of [330,300,150,110,370]){
   const y=-26.02+(x-76.67)*13.75/337.61,deck=await command({op:'surface',x,y,level:1});
   if(!deck.ready||deck.cell||deck.level_height===null)continue;
   for(const sign of [1,-1]){
     const outside=await command({op:'surface',x,y:y+20*sign});
     if(outside.ready&&outside.water&&outside.water_height!==null&&deck.height-outside.water_height>3){route={x,y,sign,h:sign*Math.PI/2};break;}
   }
   if(route)break;
 }
 assert(route,'no loaded mapped bridge/open-water ledge');
 async function launch(){
   for(const runup of [25,45,65]){
     s=await command({op:'place',x:route.x,y:route.y,h:route.h,level:1});assert.equal(s.level,1);
     for(let i=0;i<runup;i++)s=await step({throttle:1,run:true});
     s=await step({throttle:1,run:true,jump:true});
     for(let i=0;i<90&&!s.game.walker.flight;i++)s=await step({throttle:1,run:true});
     trials.push({runup,x:s.game.walker.x,y:s.game.walker.y,flight:!!s.game.walker.flight});
     if(s.game.walker.flight)return s;
   }
   throw Error('ordinary jump did not produce a ledge flight');
 }
 for(const deploy of [false,true]){
   s=await launch();const launchPoint=[s.game.walker.flight.from_x,s.game.walker.flight.from_y],peak=s.game.walker.flight.peak;
   assert(!s.game.walker.flight.open&&!s.game.walker.flight_pose.canopy_visible);await capture(deploy?'before-deploy':'freefall',s);
   if(deploy){
     s=await step({throttle:0,jump:true});assert(s.game.walker.flight.open);
     for(let i=0;i<25;i++)s=await step({throttle:0,steer:.3});
     assert(s.game.walker.flight.inflation>.6&&s.game.walker.flight_pose.canopy_visible);await capture('inflated',s);
     await command({op:'pause',value:true});const before=s.game.walker;s=await step({throttle:1,steer:1,jump:true});assert.deepEqual(s.game.walker,before);await command({op:'pause',value:false});
   }
   for(let i=0;i<1800&&!s.player_outcomes.landed;i++)s=await step({throttle:0});
   assert(s.player_outcomes.landed,'flight never landed');assert(s.player_outcomes.splash,'mapped water flight did not use source splash return');assert.equal(s.player_outcomes.hurt_points,0);
   assert.equal(s.game.walker.flight,null);assert(!s.game.walker.flight_pose.canopy_visible);assert.equal(s.level,1);
   assert(Math.abs(s.game.walker.x-launchPoint[0])<1e-10&&Math.abs(s.game.walker.y-launchPoint[1])<1e-10,'splash did not restore source launch position');
   assert(peak>s.ground+1);s=await step({});assert(!s.player_outcomes.landed&&!s.player_outcomes.splash,'landing outcome replayed');
 }
 await command({op:'shutdown'});assert.equal(await done,0,log);assert(!log.includes('"level":"ERROR"'),log);
 writeFileSync(join(out,'result.json'),JSON.stringify({route,trials,states},null,2));
 console.log(`Passed: ordinary bridge jump/freefall, prepared canopy inflation/pause, water returns and ${states.length} control steps`);
}finally{
 clearTimeout(timeout);if(!exited){try{await command({op:'shutdown'});}catch{}await sleep(100);if(!exited)child.kill();}writeFileSync(join(out,'native.log'),log);writeFileSync(join(out,'trials.json'),JSON.stringify({trials,last:states.at(-1)},null,2));slot.out();
}
