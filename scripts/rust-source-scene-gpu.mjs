// Serialized actual device/target contracts and both encoded output formats.
import {spawn} from 'node:child_process';
import {writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {checkIn} from './game-lock.mjs';
import {sourceOutput} from './rust-reference-grade.mjs';
const root=resolve(import.meta.dirname,'..'),out=join(root,'docs/evidence/rust-stage8/base-lighting-gpu',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
const slot=await checkIn('game','Source HDR real device owners, generations and encoded output');await slot.take();
let log='';
try {
  const code=await new Promise((resolve,reject)=>{
    const child=spawn(join(root,'rust/target/release/examples/source_scene_gpu.exe'),[],{cwd:root});
    const timeout=setTimeout(()=>child.kill(),90000);
    child.stdout.on('data',b=>log+=b);child.stderr.on('data',b=>log+=b);
    child.on('error',reject);child.on('exit',code=>{clearTimeout(timeout);resolve(code);});
  });
  assert.equal(code,0,log);const report=JSON.parse(log.split(/\r?\n/).find(l=>l.startsWith('{')));
  assert(report.passed&&report.foreign_owner_rejected&&report.stale_target_rejected&&report.extent_format_rejected&&report.live_family_replacement_rejected&&report.native_portable_recreated);
  assert.equal(report.target_bytes,64*32*12);assert.equal(report.grade_bytes,48);assert.equal(report.performance_qualified,false);
  assert.equal(report.observations.length,10);
  for(const row of report.observations){
    const input={...row.input,exposure:Math.fround(row.input.exposure),look:{shadow:row.input.look.shadow.map(Math.fround),light:row.input.look.light.map(Math.fround),sat:Math.fround(row.input.look.sat),contrast:Math.fround(row.input.look.contrast)}};
    row.expected=sourceOutput(input,row.background).map(v=>Math.round(Math.max(0,Math.min(1,v))*255));
    for(let i=0;i<4;i++)assert(Math.abs(row.pixel[i]-row.expected[i])<=1,`actual ${row.format}/${row.time}: ${row.pixel} != source ${row.expected}`);
  }
  writeFileSync(join(out,'result.json'),JSON.stringify(report,null,2));
  console.log(`Passed: real SourceScene owner/stale target/size/format/family gates, Native/Portable recreation and10 source output readbacks; ${out}`);
} finally {writeFileSync(join(out,'device.log'),log);slot.out();}
