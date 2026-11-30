// Real mapped rooftop departure/landing; low health comes through a source save.
// No injected flight state, injury command or performance measurements.
import {spawn} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {command as send} from './rust-control.mjs';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage5/recovery-smoke',`${Date.now()}-${process.pid}`),profile=join(out,'profile');mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Native natural landing injury and hospital recovery');await slot.take();
const port=5803,sleep=ms=>new Promise(r=>setTimeout(r,ms)),states=[],trials=[];let active=null;
const file=key=>join(profile,`kv-${Buffer.from('save:'+key).toString('hex')}.json`);
const command=async v=>{const s=await send(v,port);assert(!s.error,JSON.stringify(s));return s;};
async function settled(){const end=Date.now()+90000;while(Date.now()<end){assert(!active.exited,active.log);let s;try{s=await send({op:'status'},port);}catch{}if(s?.ground_ready&&!s.restoring&&!s.recovery?.hospital&&!s.streaming.pending_jobs&&s.streaming.coarse_ready===s.streaming.wanted)return s;await sleep(40);}throw Error('native readiness timeout '+active.log);}
async function start(extra=[]){
 const child=spawn(join(root,'rust/target/release/sop-native.exe'),['--stream','--data',join(root,'public/data/centrum_now'),'--tile','8_5','--assets',join(root,'public'),'--save-dir',profile,'--test-port',String(port),'--scripted','--mute','--width','1280','--height','800',...extra],{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
 const a=active={child,exited:false,log:'',number:states.length};child.stdout.on('data',b=>a.log+=b);child.stderr.on('data',b=>a.log+=b);a.done=new Promise((r,j)=>{child.on('error',j);child.on('exit',code=>{a.exited=true;r(code);});});return settled();
}
async function stop(){const a=active;await command({op:'shutdown'});assert.equal(await a.done,0,a.log);writeFileSync(join(out,`native-${a.number}.log`),a.log);active=null;}
async function save(key){await command({op:'save',slot:key});for(let i=0;i<500;i++){const s=await command({op:'status'});if(!s.save.busy){assert.equal(s.save.last_slot,key);return s;}await sleep(10);}throw Error('save timeout');}
async function capture(name){for(const view of ['third','overhead','eye']){await command({op:'view',view});await command({op:'capture',path:join(out,`${name}-${view}.png`)});}await command({op:'view',view:'third'});}
function candidates(){
 const found=[];
 for(const key of ['8_5','8_4','9_5','7_5','9_4','7_4','8_6']){
  const path=join(root,`public/data/centrum_now/tiles/${key}`);if(!existsSync(path+'.ipr.bin.gz'))continue;
  const tile=JSON.parse(readFileSync(path+'.json')),b=gunzipSync(readFileSync(path+'.ipr.bin.gz')),n=b.readUInt32LE(0),colors=(8+n*18+3)&~3,mat=b.length===colors+n*4?b.subarray(colors+n*3):null;
  for(let i=0;i<n;i++){
   if(mat&&[10,11].includes(mat[i]&15))continue;
   const p=Array.from({length:3},(_,v)=>{const k=8+i*18+v*6;return [tile.box[0]+b.readInt16LE(k)/100,b.readInt16LE(k+2)/100,tile.box[1]+b.readInt16LE(k+4)/100];});
   if((p[1][0]-p[0][0])*(p[2][2]-p[0][2])-(p[1][2]-p[0][2])*(p[2][0]-p[0][0])<4)continue;
   const point=[p.reduce((a,p)=>a+p[0]/3,0),p.reduce((a,p)=>a+p[2]/3,0)];
   if(Math.hypot(...point)>430)continue;
   const height=p.reduce((a,p)=>a+p[1]/3,0);found.push({point,height});
  }
 }
 found.sort((a,b)=>b.height-a.height);const unique=[];
 for(const p of found)if(unique.every(q=>Math.hypot(q.point[0]-p.point[0],q.point[1]-p.point[1])>15)){unique.push(p);if(unique.length===16)break;}
 return unique;
}
async function fall(route){
 let s=await command({op:'place',x:route.x,y:route.y,h:route.h,level:10000});
 for(let i=0;i<420;i++){
  s=await command({op:'step',dt:1/60,input:{throttle:1,run:true,jump:i===10}});
  if(s.player_outcomes.landed||s.recovery.wasted)break;
 }
 trials.push({route,landed:s.player_outcomes.landed,points:s.player_outcomes.hurt_points,hp:s.progress.health,wasted:s.recovery.wasted});return s;
}
const timeout=setTimeout(()=>active?.child.kill(),240000);
try{
 let s=await start();s=await save('hand:1');states.push(s);await stop();
 const baseline=JSON.parse(readFileSync(file('hand:1'),'utf8'));baseline.health=1;writeFileSync(file('hand:1'),JSON.stringify(baseline));
 s=await start(['--resume','hand:1']);assert.equal(s.progress.health,1);let route;
 for(const c of candidates()){
  const p=await command({op:'surface',x:c.point[0],y:c.point[1],level:10000});
  if(!p.ready||p.cell||p.level_height===null||p.height-p.terrain<9)continue;
  for(const h of [0,Math.PI/2,Math.PI,-Math.PI/2]){
   const r={x:c.point[0],y:c.point[1],h};s=await fall(r);
   if(s.recovery.wasted){route=r;break;}
  }
  if(route)break;
 }
 assert(route,'no natural mapped dry fall produced injury');assert.equal(s.recovery.wasted,1);assert.equal(s.progress.health,0);assert(s.player_outcomes.hurt_points>0);assert.equal(s.recovery.killed_events,1);states.push(s);
 for(let i=0;i<48;i++)s=await command({op:'step',dt:1/60});assert.equal(s.recovery.wasted,1);assert.equal(s.progress.health,0);await capture('wasted');
 const atDeath=s.progress.clock,money=s.progress.money,carKey=s.audio.car_key;await command({op:'pause',value:true});
 for(let i=0;i<5;i++){const p=await command({op:'step',dt:.05,input:{throttle:1,run:true}});assert.equal(p.progress.clock,atDeath);assert.equal(p.progress.health,0);assert.equal(p.recovery.wasted,1);assert.equal(p.recovery.wasted_in,s.recovery.wasted_in);}
 await assert.rejects(()=>send({op:'save',slot:'hand:dead'},port),/cannot save/);assert(!existsSync(file('hand:dead')));await assert.rejects(()=>send({op:'interact'},port),/recovering/);await command({op:'pause',value:false});
 let steps=0;for(;steps<100;steps++){s=await command({op:'step',dt:.05,input:{throttle:1,steer:1,run:true}});if(s.recovery.wasted_in<=0)break;}
 assert.equal(s.progress.health,100);assert.equal(s.recovery.wasted,1);assert.equal(s.progress.money,money);assert.equal(s.recovery.random_draws,3);assert(s.recovery.frozen>0);assert.equal(s.game.walker.down,0);
 const draw=JSON.parse(readFileSync(join(root,'rust/tests/fixtures/recovery.json'))).sessionDraws[2],jump=(4+draw*8)*3600;
 const expected=(atDeath+(steps+1)*.05+jump)%604800;assert(Math.abs(s.progress.clock-expected)<1e-7);states.push(s);
 s=await settled();assert.equal(s.hospital_error,null);assert.equal(s.audio.car_key,carKey,'hospital relocation retired the unrelated parked car');assert.equal(s.recovery.hospital,null);assert(!s.blocked);states.push(s);
 for(let i=0;i<8;i++)s=await command({op:'step',dt:.05});assert.equal(s.game.walker.animation.name,'idle');assert.equal(s.game.walker.animation.w,0);await command({op:'orbit',yaw:Math.PI,pitch:0});await capture('hospital');await stop();
 // Dead exit must retain the last settled automatic slot, with no invalid write.
 s=await start(['--resume','hand:1']);s=await fall(route);assert.equal(s.progress.health,0);assert.equal(s.recovery.wasted,1);
 const before=readFileSync(file('auto'),'utf8');await stop();assert.equal(readFileSync(file('auto'),'utf8'),before);
 writeFileSync(join(out,'result.json'),JSON.stringify({route,trials,states},null,2));console.log('Passed: natural mapped landing injury, once-only death, pause/freeze, settled-save guard, source hospital clock/no fee, real streamed placement and dead-exit retention');
}finally{clearTimeout(timeout);writeFileSync(join(out,'trials.json'),JSON.stringify({trials,last:states.at(-1)},null,2));if(active){writeFileSync(join(out,'last-native.log'),active.log);if(!active.exited){active.child.kill();await Promise.race([active.done,sleep(1000)]);}}slot.out();}
