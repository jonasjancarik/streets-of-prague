// Correctness-only exclusive device lease. This is deliberately not a benchmark.
import {spawn} from 'node:child_process';
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {gunzipSync} from 'node:zlib';
import assert from 'node:assert/strict';
import {DataUtils, REVISION} from 'three';
import {checkIn} from './game-lock.mjs';
import {sourceSky, sourceHash, skyOracleHashes} from './rust-reference-sky-composition.mjs';
import {sourceOutput, gradeOracleHashes} from './rust-reference-grade.mjs';

const root=resolve(import.meta.dirname,'..');
const half=x=>DataUtils.fromHalfFloat(DataUtils.toHalfFloat(x));
const encoded=v=>Math.round(Math.max(0,Math.min(1,v))*255);
function gradeInput(input){
  return {...input,exposure:Math.fround(input.exposure),look:{
    shadow:input.look.shadow.map(Math.fround),light:input.look.light.map(Math.fround),
    sat:Math.fround(input.look.sat),contrast:Math.fround(input.look.contrast)}};
}
function close(actual,expected,tolerance,label){
  assert.equal(actual.length,expected.length,label);
  for(let i=0;i<actual.length;i++)assert(Number.isFinite(actual[i])&&Math.abs(actual[i]-expected[i])<=tolerance*(1+Math.abs(expected[i])),
    `${label}[${i}]: ${actual[i]} != ${expected[i]}`);
}
// This option executes only source callbacks/fixtures, with no lease/device/process.
if(process.argv.includes('--self-test')){
  const sky=JSON.parse(gunzipSync(readFileSync(join(root,'rust/tests/fixtures/sky-composition.json.gz'))));
  for(const c of sky.cases.filter((_,i)=>i%97===0)){
    close(sourceSky(c.frame,c.ray,c.samples).rgba,c.output.rgba,1e-12,'actual source sky export');
    close(sourceSky(c.frame,c.ray,c.samples,true).rgba,c.f32.rgba,0,'actual f32 source sky export');
  }
  for(const c of sky.hash_cases.slice(0,256))assert.equal(sourceHash(c.p),c.f32);
  const grade=JSON.parse(gunzipSync(readFileSync(join(root,'rust/tests/fixtures/grade.json.gz'))));
  for(const c of grade.cases.filter((_,i)=>i%131===0))close(sourceOutput(c.input,c.input.color),c.output,1e-12,'actual source output export');
  console.log('CPU only: exported actual sky/hash/output callbacks match existing fixtures; no GPU executed.');
}else{
  assert(process.argv.includes('--gpu-authorized'),'Run only when authorized to take the exclusive device lease; add --gpu-authorized.');
  assert(!process.argv.includes('--mapping-failure')||process.argv.includes('--timing'),'--mapping-failure requires the separate --timing correctness run.');
  const out=join(root,'docs/evidence/rust-stage8/atmosphere-gpu',`${Date.now()}-${process.pid}`);
  mkdirSync(out,{recursive:true});
  const slot=await checkIn('bench','Atmosphere correctness only: exclusive GPU device qualification, not performance');
  await slot.take();
  let stdout='',stderr='',report;
  try{
    const code=await new Promise((done,reject)=>{
      const child=spawn(join(root,'rust/target/release/examples/atmosphere_gpu.exe'),['--gpu-authorized',...['--timing','--mapping-failure'].filter(a=>process.argv.includes(a))],{cwd:root});
      const timeout=setTimeout(()=>child.kill(),180000);
      child.stdout.on('data',b=>stdout+=b);child.stderr.on('data',b=>stderr+=b);
      child.on('error',e=>{clearTimeout(timeout);reject(e);});
      child.on('exit',code=>{clearTimeout(timeout);done(code);});
    });
    assert.equal(code,0,stdout+'\n'+stderr);
    report=JSON.parse(stdout.split(/\r?\n/).find(l=>l.startsWith('{')));
    report.oracle={three:REVISION,node:process.versions.node,v8:process.versions.v8,sky:skyOracleHashes,grade:gradeOracleHashes};
    assert.equal(report.performance_qualified,false);assert.equal(report.full_scene_qualified,false);
    assert.equal(report.cycles.length,2);assert.match(report.portable2048_rejected,/dimension|2760|bank/i);
    assert.equal(report.timing_requested,process.argv.includes('--timing'));assert.equal(report.gpu_timing_qualified,false);
    assert.equal(report.mapping_failure_requested,process.argv.includes('--mapping-failure'));
    if(report.mapping_failure_requested){
      const failure=report.mapping_failures.callback;
      if(failure.available){
        assert(failure.actual_callback_error_observed);assert.equal(failure.after_collect.mapping_errors,1);
        assert.equal(failure.after_collect.unreadable_errors,0);assert.equal(failure.after_collect.retired_slots,1);
        assert.equal(failure.after_collect.pending,0);assert.equal(failure.after_collect.sampled,0);
      }
      assert.equal(failure.mapping_failure_qualified,false);
      assert.equal(report.mapping_failures.source_pending.unreadable_failure_qualified,false);
    }
    let maximumEncodedError=0;
    for(const cycle of report.cycles){
      assert(cycle.contracts_passed);assert.equal(cycle.atmosphere_gpu_bytes,17840240);
      if(report.timing_requested){
        assert.equal(cycle.timing.gpu_timing_qualified,false);
        if(cycle.timing.available){
          assert.equal(cycle.timing.saturated.pending,16);assert.equal(cycle.timing.saturated.skipped,1);
          assert.equal(cycle.timing.drained.pending,0);assert.equal(cycle.timing.drained.errors,0);
          assert.equal(cycle.timing.drained.retired_slots,0);assert.equal(cycle.timing.reuse_samples.length,1);
          assert.equal(cycle.timing.reuse_samples[0].frame,2000);
          assert.equal(cycle.timing.samples.length,16);assert.equal(cycle.timing.mapping_failure_qualified,false);
        }
      }
      assert.equal(cycle.independent_target_bytes,32*64*12);assert.equal(cycle.records.length,43);
      for(const row of cycle.records){
        let hdr=row.hdr;
        if(row.kind==='dome'){
          const source=sourceSky(row.frame,row.ray,row.samples);
          close(hdr,source.rgba,1e-10,'Rust composition vs actual whole source callback');
          // Operation-rounded source reference, with the explicit CPU texture samples.
          // Hardware filtering/builtin and RGBA16F quantization still require this readback.
          hdr=sourceSky(row.frame,row.ray,row.samples,true).rgba;
        }
        row.expected=sourceOutput(gradeInput(row.frame.grade),hdr.map(half)).map(encoded);
        row.error=row.rgba.map((v,i)=>Math.abs(v-row.expected[i]));
        maximumEncodedError=Math.max(maximumEncodedError,...row.error);
        // A small encoded-byte bound for daytime continuous color/half-float/filtering.
        // Discrete stars are never tested or excused with this tolerance.
        assert(row.error.every(e=>e<=2),`${row.kind}/${row.family??row.format}/${row.pixel}: GPU ${row.rgba} != actual source ${row.expected}`);
      }
      assert.equal(cycle.stars.length,256);
      let mismatches=0,classifications=0,maxSeedError=0;
      for(const row of cycle.stars){
        row.reference=sourceHash(row.p);
        assert.equal(row.reference,row.f32,'pinned source f32 fixture drift');
        assert(Number.isFinite(row.gpu)&&row.gpu>=0&&row.gpu<1,'nonfinite/out-of-domain GPU star hash');
        if(!Object.is(row.gpu,row.reference))mismatches++;
        if((row.gpu>=Math.fround(.972))!==(row.reference>=Math.fround(.972)))classifications++;
        maxSeedError=Math.max(maxSeedError,Math.abs(row.gpu-row.reference));
      }
      cycle.star_precision={cases:256,exact_mismatches:mismatches,threshold_classification_mismatches:classifications,max_seed_error:maxSeedError,
        qualified:false,note:'Separate device evidence; this hash-only probe does not qualify sphere interpolation, all directions, or an engine-independent star catalogue.'};
    }
    assert.deepEqual(report.cycles[0].records.map(r=>r.rgba),report.cycles[1].records.map(r=>r.rgba),'fresh native device output changed');
    report.continuous_color_checks_passed=true;report.maximum_encoded_byte_error=maximumEncodedError;
    console.log(`Atmosphere correctness checks passed; stars remain separately reported/unqualified. Evidence: ${out}`);
  }finally{
    if(report)writeFileSync(join(out,'result.json'),JSON.stringify(report,null,2));
    writeFileSync(join(out,'stdout.log'),stdout);writeFileSync(join(out,'device.log'),stderr);slot.out();
  }
}
