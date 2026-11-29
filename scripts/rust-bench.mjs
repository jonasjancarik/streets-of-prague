// Native qualification: one rendering game, immutable executable, real wall-clock routes.
// Build release first. --suite=smoke|calibrate|qualify; --seconds=180 --runs=3.
import {spawn,execFileSync} from 'node:child_process';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {cpus,platform,release} from 'node:os';
import assert from 'node:assert/strict';
import {checkIn} from './game-lock.mjs';
import {command} from './rust-control.mjs';
const root=resolve(import.meta.dirname,'..'),args=process.argv.slice(2),opt=(name,fallback)=>args.find(a=>a.startsWith(`--${name}=`))?.slice(name.length+3)??fallback;
const suite=opt('suite','qualify'),seconds=Number(opt('seconds',suite==='qualify'?'180':'8')),runs=Number(opt('runs','3'));
const binary=resolve(root,opt('binary',process.platform==='win32'?'rust/target/release/sop-native.exe':'rust/target/release/sop-native')),out=resolve(root,opt('out',`docs/evidence/rust-stage3/${suite}`));mkdirSync(out,{recursive:true});
const hash=()=>createHash('sha256').update(readFileSync(binary)).digest('hex'),binaryHash=hash();
function gpu(){try{return execFileSync('nvidia-smi',['--query-gpu=name,driver_version,utilization.gpu,utilization.memory,memory.used,memory.total,temperature.gpu','--format=csv'],{encoding:'utf8'}).trim();}catch{return null;}}
const hardware={platform:platform(),release:release(),cpu:cpus()[0]?.model,logicalCpus:cpus().length};
const slot=await checkIn('bench',`Rust Stage 3 ${suite}`);await slot.take();const results=[];
const sleep=ms=>new Promise(r=>setTimeout(r,ms));
async function run(name,{scenario='drive',duration=seconds,present='fifo',diagnostics='gpu',repeat=1,input=false,stall=0,capture=false}={}){
 assert.equal(hash(),binaryHash,'executable changed during benchmark');
 const path=join(out,`${name}.json`),before=gpu(),started=Date.now();let log='';const roundtrips=[];
 const argv=['--data',join(root,'public/data/ujezd_now'),'--assets',join(root,'public'),'--width','1920','--height','1080','--metrics-out',path,'--seconds',String(duration),'--present',present,'--diagnostics',diagnostics,'--diagnostic-repeat',String(repeat),'--diagnostic-stall-ms',String(stall)];
 if(capture)argv.push('--capture',join(out,`${name}.png`));
 if(input)argv.push('--test-port','5793');else argv.push('--benchmark',scenario);
 console.log(`${name}: ${input?'input response':scenario} ${duration}s ${present} ${diagnostics}, repeat ${repeat}`);
 const child=spawn(binary,argv,{cwd:root,env:{...process.env,RUST_LOG:'sop_native=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
 let exited=false;const done=new Promise((resolve,reject)=>{child.on('error',reject);child.on('exit',code=>{exited=true;resolve(code);});});
 const timeout=setTimeout(()=>{child.kill();},(duration+60)*1000);
 const heartbeat=setInterval(()=>console.log(`  ${name}: ${Math.round((Date.now()-started)/1000)}s elapsed`),30000);
 try{
  if(input){let ready=false;for(let i=0;i<120;i++){if(exited)throw Error(log);try{const s=await command({op:'status'},5793);if(s.ready){ready=true;break;}}catch{}await sleep(100);}assert(ready,'input probe did not load');
   for(let i=0;i<24;i++){const sent=performance.now();await command({op:'input',input:{throttle:i%2===0?1:0}},5793);roundtrips.push({sequence:i+1,rtt_ms:performance.now()-sent});await sleep(90);}await sleep(250);await command({op:'shutdown'},5793);
  }
  const code=await done;assert.equal(code,0,log);assert(!log.includes('"level":"ERROR"'),log);assert.equal(hash(),binaryHash);
  const record=JSON.parse(readFileSync(path));if(input){record.client_roundtrips=roundtrips;writeFileSync(path,JSON.stringify(record));}assert.equal(record.metadata.handling,'physical');assert.equal(record.metadata.failure,null);assert.equal(record.dropped_frames,0);assert.equal(record.dropped_gpu_samples,0);assert.equal(record.dropped_inputs,0);assert(record.frames.length>60,'too few rendered frames');assert(record.frames.every(f=>f.ground_valid&&f.camera_clear),'invalid ground/camera');
  assert(record.frames.every(f=>f.draw.world_draws===2*repeat&&f.draw.actor_draws>=1&&f.draw.hud_draws===1),'unexpected missing work');
  if(diagnostics==='gpu'){assert(record.metadata.gpu_timing[0],'GPU timestamps unavailable on this target');assert.equal(record.metadata.gpu_timing[3],0,'GPU timing errors');assert(record.gpu_samples.length>=record.frames.length*.95,'insufficient GPU timestamp coverage');}
  if(!input&&scenario!=='transitions'){assert(record.metadata.distance>duration*1.4,'route failed to move');assert.equal(record.metadata.game.collisions,0,'unintended route wall contact');}
  if(scenario==='transitions'){assert(record.events.filter(e=>e.name==='interaction').length===2);assert(record.events.filter(e=>e.name==='interaction').every(e=>e.value.success));assert(record.startup.filter(s=>s.name==='resize').length>=2);}
  if(stall){assert(record.frames.some(f=>f.interval_ms>=stall*.9&&f.simulation_dt_ms===50),'raw hitch was hidden by dt clamp');assert(record.events.some(e=>e.name==='controlled_stall'));}
  if(input){assert(record.inputs.some(i=>i.source==='api'));assert(record.metadata.game.distance_walked>.1,'input probe did not move');}
  const entry={name,path,binaryHash,hardware,before,after:gpu(),wallSeconds:(Date.now()-started)/1000,metadata:{...record.metadata,game:undefined},summary:record.summary,frames:record.frames.length,gpuSamples:record.gpu_samples.length};results.push(entry);writeFileSync(join(out,'index.json'),JSON.stringify({suite,created:new Date().toISOString(),hardware,binaryHash,results},null,2));console.log(`  passed: p95 ${record.summary.interval_ms.p95.toFixed(2)} ms, p99 ${record.summary.interval_ms.p99.toFixed(2)} ms, ${record.summary.interval_ms.over_50_ms} >50ms`);
 }finally{clearTimeout(timeout);clearInterval(heartbeat);if(!exited)child.kill();writeFileSync(join(out,`${name}.log`),log);}
}
try{
 if(suite==='smoke'){await run('drive-probe',{duration:4});await run('walk-probe',{scenario:'walk',duration:4});await run('transitions-probe',{scenario:'transitions',duration:18});await run('input-probe',{input:true,duration:8});await run('stall-accounting',{duration:4,stall:200});}
 else if(suite==='visual'){await run('walk',{scenario:'walk',duration:4,capture:true});await run('drive',{duration:4,capture:true});}
 else if(suite==='overhead'){for(const [i,diagnostics]of ['basic','cpu','gpu','gpu','cpu','basic'].entries())await run(`overhead-${i}-${diagnostics}`,{duration:8,present:'immediate',diagnostics});}
 else if(suite==='latency'){await run('input-response',{input:true,duration:8});}
 else if(suite==='calibrate'){
  for(const [i,diagnostics]of ['basic','cpu','cpu','basic','cpu','gpu','gpu','cpu'].entries())await run(`timing-${i}-${diagnostics}`,{duration:20,diagnostics});
  for(const [i,repeat]of [1,8,8,1].entries())await run(`load-${i}-${repeat}`,{duration:8,present:'immediate',repeat});
  await run('input-response',{input:true,duration:8});
 }else{
  assert.equal(suite,'qualify');for(let i=0;i<runs;i++){for(const scenario of i%2?['drive','walk']:['walk','drive'])await run(`${i+1}-${scenario}`,{scenario});await run(`${i+1}-transitions`,{scenario:'transitions',duration:18});}
 }
}finally{slot.out();}
console.log(`Saved native qualification records to ${out}`);
