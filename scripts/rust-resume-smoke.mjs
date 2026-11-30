// Real native fresh writes, source resume admission, lossless patch and failure retry.
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync,renameSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage9/resume-smoke',`${Date.now()}-${process.pid}`),profile=join(out,'profile');mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Rust source save resume and failed-exit retry');await slot.take();
const port=5800,sleep=ms=>new Promise(r=>setTimeout(r,ms)),states=[];let active=null;
const path=key=>join(profile,`kv-${Buffer.from('save:'+key).toString('hex')}.json`);
async function start(extra,expectedFailure=false){
 const args=['--stream','--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--test-port',String(port),'--scripted','--mute',...extra];
 const child=spawn(join(root,'rust/target/release',process.platform==='win32'?'sop-native.exe':'sop-native'),args,{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
 const a=active={child,log:'',exited:false,n:states.length};child.stdout.on('data',b=>a.log+=b);child.stderr.on('data',b=>a.log+=b);a.done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{a.exited=true;r(code);});});
 const deadline=Date.now()+60000;let s;
 while(Date.now()<deadline){if(a.exited){if(expectedFailure){assert.notEqual(await a.done,0);states.push({rejected:a.log});writeFileSync(join(out,`native-${a.n}.log`),a.log);active=null;return null;}throw Error(a.log);}try{s=await send({op:'status'},port);}catch{}if(s?.ground_ready&&!s.restoring&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted){assert(!expectedFailure,'unsupported save was admitted');return s;}await sleep(50);}
 throw Error('native resume startup timeout '+a.log);
}
async function saved(name){await send({op:'save',slot:name},port);for(let i=0;i<200;i++){const s=await send({op:'status'},port);if(!s.save.busy){assert.equal(s.save.last_slot,name,JSON.stringify(s.save));return s;}await sleep(10);}throw Error('save timeout');}
async function stop(checkFreeze=false){const a=active;await send({op:'shutdown'},port);if(checkFreeze){let blocked=0;for(const v of [{op:'pause',value:false},{op:'reset'},{op:'input',input:{throttle:1}},{op:'interact'}]){try{await send(v,port);assert.fail('state mutation admitted during final write');}catch(e){if(/final save is in progress/.test(String(e)))blocked++;else if(!/closed|ECONNRESET|ECONNREFUSED/.test(String(e)))throw e;}}assert(blocked>0,'large final write did not expose its freeze gate');}assert.equal(await a.done,0,a.log);writeFileSync(join(out,`native-${a.n}.log`),a.log);active=null;}
async function capture(name){for(const view of ['third','overhead','eye']){await send({op:'view',view},port);await send({op:'capture',path:join(out,`${name}-${view}.png`)},port);}await send({op:'view',view:'third'},port);}
try{
 let s=await start(['--at=1,-181.12','--save-dir',profile]);s=await saved('hand:1');
 await send({op:'place',x:3.7,y:-181,h:Math.PI/2,level:0},port);await send({op:'interact'},port);
 for(let i=0;i<240;i++){s=await send({op:'step',dt:1/60},port);if(s.game.driving&&!s.game.boarding.play)break;}assert(s.game.driving);await saved('hand:2');await stop();
 const foot=JSON.parse(readFileSync(path('hand:1'),'utf8'));
 Object.assign(foot,{heading:173,money:1234.9,health:120,season:100.5,clock:36000,ticket:{from:36000,minutes:90,future:'\ud800'},extension:{'\ud800':'\udfff'}});
 foot.futurePayload='x'.repeat(8*1024*1024);
 foot.jobs.done.future={opaque:'\udfff'};foot.rep.extension='\ud800';writeFileSync(path('hand:1'),JSON.stringify(foot));
 s=await start(['--save-dir',profile,'--resume','hand:1']);
 assert.equal(s.progress.clock,36000);assert.equal(s.progress.money,1234);assert.equal(s.progress.health,100);assert.equal(s.progress.season,101);assert.equal(s.game.walker.h,Math.PI/2,'source on-foot resume must ignore saved heading');assert(!s.game.driving&&!s.blocked);
 s=await saved('hand:3');const patched=JSON.parse(readFileSync(path('hand:3'),'utf8'));
 assert.deepEqual(patched.extension,foot.extension);assert.deepEqual(patched.jobs,foot.jobs);assert.deepEqual(patched.rep,foot.rep);assert.deepEqual(patched.ticket,foot.ticket);assert.equal(patched.futurePayload,foot.futurePayload);assert.equal(patched.season,101);states.push(s);await capture('restored-foot');await stop(true);
 const car=JSON.parse(readFileSync(path('hand:2'),'utf8'));car.car.future={opaque:'\ud800'};writeFileSync(path('hand:2'),JSON.stringify(car));
 s=await start(['--save-dir',profile,'--resume','hand:2']);assert(s.game.boarding.play&&!s.game.driving,'resume must use timed E boarding');
 for(let i=0;i<240;i++){s=await send({op:'step',dt:1/60},port);if(s.game.driving&&!s.game.boarding.play)break;}
 assert(s.game.driving&&!s.game.boarding.play);assert.equal(s.game.car.damage,car.car.damage);assert(Math.abs(s.game.car.h-(90-car.heading)*Math.PI/180)<1e-12);
 await saved('hand:4');assert.deepEqual(JSON.parse(readFileSync(path('hand:4'),'utf8')).car.future,car.car.future);states.push(s);await capture('restored-car');
 const oldCarKey=s.audio.car_key;
 s=await send({op:'place',x:s.game.car.x,y:s.game.car.y,h:s.game.car.h,driving:true,level:0},port);
 assert.notEqual(s.audio.car_key,oldCarKey,'new car reused source audio/save lifetime identity');
 await saved('hand:7');assert.equal(JSON.parse(readFileSync(path('hand:7'),'utf8')).car.future,undefined,'new matching-model car inherited the retired car subtree');await stop();
 // Decoder-valid unsupported appearance must fail before changing any save file.
 car.car.paint='#123456';const unsupported=JSON.stringify(car);writeFileSync(path('hand:5'),unsupported);
 await start(['--save-dir',profile,'--resume','hand:5'],true);assert.equal(readFileSync(path('hand:5'),'utf8'),unsupported);
 // A real non-directory failure during final write must leave the live game open.
 const blocked=join(out,'blocked-profile');writeFileSync(blocked,'retained marker');
 s=await start(['--at=1,-181.12','--save-dir',blocked]);await send({op:'shutdown'},port);
 for(let i=0;i<200;i++){assert(!active.exited,'failed final save exited the live game');s=await send({op:'status'},port);if(!s.save.busy&&!s.exit_pending)break;await sleep(10);}
 assert(!s.exit_pending&&!s.game.paused);assert.match(s.save.message,/FAILED/);assert.equal(readFileSync(blocked,'utf8'),'retained marker');
 renameSync(blocked,blocked+'.retained');await saved('hand:6');states.push(s);await stop();assert.equal(readFileSync(blocked+'.retained','utf8'),'retained marker');
 writeFileSync(join(out,'result.json'),JSON.stringify({states},null,2));console.log('Passed: source on-foot resume/clamps/ticket/season, opaque UTF-16 preservation, timed hatch resume, unsupported-paint retention, failed final-write survival and retry');
}finally{if(active){writeFileSync(join(out,`native-${active.n}-last.log`),active.log);if(!active.exited){active.child.kill();await Promise.race([active.done,sleep(1000)]);}}slot.out();}
