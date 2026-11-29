// Exercise the real native window sequentially, including complete HTTP tile loading.
import { createServer } from 'node:http';
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { resolve, join } from 'node:path';
import assert from 'node:assert/strict';
import { checkIn } from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..');
const out=join(root,'screenshots/rust-phase1');mkdirSync(out,{recursive:true});
const binary=resolve(process.argv[2] || join(root,'rust/target/debug',process.platform==='win32'?'sop-native.exe':'sop-native'));
if(!existsSync(binary)) throw Error('Build sop-native first');
const slot=await checkIn('game','Rust native Stage 1 smoke');await slot.take();
const requests=[];
const server=createServer((req,res)=>{
  const path=new URL(req.url,'http://localhost').pathname;
  if(!/^\/(index\.json|tiles\/\d+_\d+\.(json|height\.bin\.gz|ipr\.bin\.gz))$/.test(path)){res.writeHead(404).end();return;}
  try {const bytes=readFileSync(join(root,'public/data/ujezd_now',path.slice(1)));requests.push(path);res.end(bytes);}catch{res.writeHead(404).end();}
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
async function run(name,args){
  const capture=join(out,`${name}.png`);
  let log='';
  const code=await new Promise((resolve,reject)=>{
    const child=spawn(binary,['--foundation',...args,'--capture',capture],{cwd:join(root,'rust'),env:{...process.env,RUST_LOG:'sop_native=info,sop_app=info,sop_render=info,wgpu_core=warn,wgpu_hal=warn'}});
    const timeout=setTimeout(()=>{child.kill();reject(Error(`native ${name} timed out`));},60000);
    child.stdout.on('data',b=>{log+=b;});child.stderr.on('data',b=>{log+=b;});
    child.on('error',reject);child.on('close',code=>{clearTimeout(timeout);resolve(code);});
  });
  writeFileSync(join(out,`${name}.log`),log);
  assert.equal(code,0,log);assert(!log.includes('"level":"ERROR"'),log);
  const metadata=JSON.parse(readFileSync(capture.replace(/\.png$/,'.json')));
  assert.equal(metadata.terrain_triangles,7688);assert.equal(metadata.building_triangles,5196);
  assert.equal(metadata.profile,args.includes('portable')?'Portable':'Native');
  console.log(`${name}: ${metadata.frames} frames, ${metadata.size.join('x')}, ${metadata.terrain_triangles+metadata.building_triangles} triangles`);
  return metadata;
}
try {
  const local=await run('tile',['--frames','3']);
  const http=await run('http-top',['--frames','3','--camera','top','--data',`http://127.0.0.1:${server.address().port}`]);
  assert.deepEqual(http.box,local.box);
  assert.deepEqual(requests,['/index.json','/tiles/2_1.json','/tiles/2_1.height.bin.gz','/tiles/2_1.ipr.bin.gz']);
  await run('eye',['--frames','3','--camera','eye','--at=1,-181.12']);
  await run('portable',['--frames','3','--profile','portable']);
  const lifecycle=await run('lifecycle',['--lifecycle-smoke']);
  assert.equal(lifecycle.lifecycle_step,5);assert.deepEqual(lifecycle.size,[960,540]);
  writeFileSync(join(out,'smoke.json'),JSON.stringify({checkedAt:new Date().toISOString(),requests,lifecycle,local,http},null,2)+'\n');
}finally{await new Promise(resolve=>server.close(resolve));slot.out();}
