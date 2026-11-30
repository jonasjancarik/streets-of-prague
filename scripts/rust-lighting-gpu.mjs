// Serialize actual device ownership/recreation checks; never performance evidence.
import {spawn} from 'node:child_process';
import {writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {checkIn} from './game-lock.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage8/shared-lighting',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Shared lighting real device ownership and recreation');await slot.take();
let log='',child;
try{
 const code=await new Promise((r,j)=>{child=spawn(join(root,'rust/target/release/examples/lighting_gpu.exe'),[],{cwd:root});const timeout=setTimeout(()=>child.kill(),60000);child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);child.on('error',j);child.on('exit',code=>{clearTimeout(timeout);r(code);});});
 assert.equal(code,0,log);const report=JSON.parse(log.split(/\r?\n/).find(l=>l.startsWith('{')));assert(report.passed&&report.foreign_owner_rejected&&report.native_and_portable_recreation);assert.equal(report.uniform_bytes,128);assert.equal(report.texture_bytes,66560);assert.equal(report.active_scene_lighting,false);writeFileSync(join(out,'result.json'),JSON.stringify(report,null,2));console.log(`Passed: actual lighting GPU bytes, wrong owner/unprepared update refusal, 257 updates, Native/Portable recreation; ${out}`);
}finally{writeFileSync(join(out,'device.log'),log);slot.out();}
