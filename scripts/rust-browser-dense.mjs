// December 19 Praha startup. Use the actual browser host, an isolated Chrome
// profile and a read-only asset tree. No TypeScript game or existing save.
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {mkdirSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {setTimeout as wait} from 'node:timers/promises';
import {chromium} from 'playwright';
import {checkIn} from './game-lock.mjs';

const [assets, bank, out, mode='traffic'] = process.argv.slice(2);
assert(assets && bank && out && ['traffic','road','low','neighbor'].includes(mode),
  'Usage: node scripts/rust-browser-dense.mjs PUBLIC STOP_BANK NEW_OUTPUT [traffic|road|low|neighbor]');
const root=resolve(import.meta.dirname,'..');
const url='http://127.0.0.1:8276/rust-host/index.html';
// Exercise the neighboring page as a required home with full traffic.
const neighbor=mode==='neighbor';
const homeId=neighbor?'52_62':'52_61';
const startLat=neighbor?'50.08210':'50.079845779217706';
const query='?area=praha&start=14.407037721644963,'+startLat+'&backend=webgpu&world=source&materials=source&actors=detailed&physics=rapier'
  +(mode==='road'?'':'&traffic=source')+(mode==='low'?'&cityCpuMiB=300&cityGpuMiB=128':'');
mkdirSync(out);
const slot=await checkIn('bench','Rust browser December 19 dense tile');
await slot.take();
let browser, server, page, last;
const receipt={mode,errors:[],samples:[],passed:false};
try {
  server=spawn(process.execPath,[join(root,'scripts/rust-browser-host.mjs'),
    '--assets='+resolve(assets),...(process.env.SOP_MAP_DATA?['--map-data='+resolve(process.env.SOP_MAP_DATA)]:[]),'--stop-bank-cache='+resolve(bank),'--port=8276'],
    {cwd:root,windowsHide:true,stdio:['ignore','pipe','inherit']});
  let log='';
  server.stdout.on('data',x=>log+=x);
  for(let i=0;i<100&&!log.includes(url);i++)await wait(40);
  assert(log.includes(url),'owned local server unavailable');
  browser=await chromium.launch({channel:'chrome',headless:true});
  receipt.chrome=browser.version();
  page=await browser.newPage({viewport:{width:960,height:640}});
  page.on('pageerror',e=>receipt.errors.push(String(e)));
  page.on('response',async r=>{
    if(r.url().endsWith('/'+homeId+'.json')&&r.ok()){
      try {receipt.tile=createHash('sha256').update(await r.body()).digest('hex');}
      catch(e){receipt.errors.push(String(e));}
    }
  });
  const start=Date.now();
  await page.goto(url+query,{waitUntil:'domcontentloaded'});
  while(Date.now()-start<120000){
    await wait(500);
    const {msg,mem,status}=await page.evaluate(()=>{
      const m=document.querySelector('#message'), r=globalThis.__rust;
      return {msg:m.hidden?'':m.textContent,mem:r?.memoryBytes(),status:r?.status()};
    });
    last=status;
    const s=status?.streaming;
    receipt.samples.push({ms:Date.now()-start,msg,mem,frames:status?.frames,
      cpu:s?.counts.cpu_bytes,gpu:s?.counts.gpu_bytes,externalGpu:s?.counts.external_gpu_bytes,
      wait:s?.traffic?.wait,worker:s?.active_worker_bytes});
    if(!status&&msg&&!msg.includes('Loading')){
      assert.equal(mode,'low',msg);
      assert.match(msg,/368 MiB.*300 MiB/);
      assert(!receipt.tile);
      receipt.passed=true;
      break;
    }
    assert(!s?.scheduled_buses?.error,s?.scheduled_buses?.error);
    assert(!s?.traffic_ground?.error,s?.traffic_ground?.error);
    if(!status?.frames)continue;
    assert.notEqual(mode,'low');
    // Wait for playable input, not just the first submitted picture.
    await page.waitForFunction(()=>__rust.status().frames>=60,null,{timeout:15000});
    const origin=await page.evaluate(()=>__rust.status().game.walker);
    await page.keyboard.down('w');
    try {
      await page.waitForFunction(p=>{
        const w=__rust.status().game.walker;
        return Math.hypot(w.x-p.x,w.y-p.y)>1;
      },origin,{timeout:5000});
    } finally { await page.keyboard.up('w'); }
    await wait(500);
    if(process.env.SOP_DENSE_SETTLE==='1'){
      for(let i=0;i<20;i++){
        await wait(1000);
        const row=await page.evaluate(()=>({status:__rust.status(),mem:__rust.memoryBytes()}));
        const c=row.status.streaming.counts;
        receipt.samples.push({ms:Date.now()-start,mem:row.mem,frames:row.status.frames,
          ready:c.coarse_ready,wanted:c.wanted,cpu:c.cpu_bytes,gpu:c.gpu_bytes,externalGpu:c.external_gpu_bytes});
      }
    }
    last=await page.evaluate(()=>__rust.status());
    assert(last.frames>status.frames);
    assert(Math.hypot(last.game.walker.x-status.game.walker.x,
      last.game.walker.y-status.game.walker.y)>0.1,'walker did not move');
    assert.equal(receipt.tile,neighbor?'9351a6ba492b0998eec00391507565524156b476249dbd9dccccb507e7ee5355':'b5d050af2ce278c6f5a079bee23190363b388e340ea9044277133dd13060f87a');
    const end=last.streaming;
    const home=end.resident_tickets.find(r=>r.ticket.tile.join('_')===homeId);
    assert(home?.gpu_bytes>0 && home.cpu_bytes>0 && !home.error);
    assert.equal(end.counts.failed,0);
    const scene=end.physics.scene;
    assert(!scene.fault && scene.chunks>0 && scene.static_colliders>0 && scene.steps>0 && scene.steps>status.streaming.physics.scene.steps);
    assert(receipt.samples.every(p=>!p.cpu || (p.cpu<=end.cpu_limit && p.gpu+p.externalGpu<=end.gpu_capacity)));
    assert.deepEqual(receipt.errors,[]);
    receipt.passed=true;
    break;
  }
  assert(receipt.passed,'startup timed out');
} finally {
  writeFileSync(join(out,'receipt.json'),JSON.stringify({...receipt,last}));
  if(page)await page.screenshot({path:join(out,'view.png'),timeout:10000}).catch(()=>{});
  await browser?.close();
  server?.kill();
}
