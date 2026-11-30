// Actual asset rays + source oracle first; GPU execution requires explicit lease.
import {spawn} from 'node:child_process';
import {mkdirSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import assert from 'node:assert/strict';
import {checkIn} from './game-lock.mjs';
import {makePlan,oracleSelfTest} from './rust-glazing-oracle.mjs';
const root=resolve(import.meta.dirname,'..');
if(process.argv.includes('--self-test')){
  const test=oracleSelfTest();console.log(`CPU only: actual source glass material/blend, Fog, Phong and half-rounding controls passed (Three${test.source.three}).`);
}else{
  const gpu=process.argv.includes('--gpu-authorized');
  assert(gpu||process.argv.includes('--plan-only'),'Use --plan-only for CPU planning, or --gpu-authorized for a serialized device run.');
  const out=join(root,'docs/evidence/rust-stage8/hatch-glazing-gpu',`${Date.now()}-${process.pid}`);mkdirSync(out,{recursive:true});
  const binary=join(root,`rust/target/${process.argv.includes('--debug')?'debug':'release'}/examples/hatch_glazing_gpu.exe`);
  async function child(args){
    let stdout='',stderr='';
    const code=await new Promise((done,reject)=>{
      const p=spawn(binary,args,{cwd:root}),timeout=setTimeout(()=>p.kill(),180000);
      p.stdout.on('data',b=>stdout+=b);p.stderr.on('data',b=>stderr+=b);
      p.on('error',e=>{clearTimeout(timeout);reject(e);});p.on('exit',code=>{clearTimeout(timeout);done(code);});
    });
    const stage=args.includes('--cpu-plan')?'cpu':'device';
    writeFileSync(join(out,stage+'.log'),stderr);writeFileSync(join(out,stage+'.stdout.log'),stdout);
    assert.equal(code,0,stderr+stdout);return {json:JSON.parse(stdout.split(/\r?\n/).find(l=>l.startsWith('{'))),stdout,stderr};
  }
  const cpu=await child(['--cpu-plan']);writeFileSync(join(out,'cpu-template.json'),JSON.stringify(cpu.json));
  const plan=makePlan(cpu.json),path=join(out,'plan.json');
  const probes=plan.rows.flatMap(r=>r.probes);
  plan.coverage={views:plan.rows.map(r=>({name:r.name,...r.coverage})),probes:probes.length,
    opaque:probes.filter(p=>p.opaque).length,background:probes.filter(p=>!p.opaque).length,multi_pane:probes.filter(p=>p.glass.length>1).length,
    controls:Object.fromEntries(['opaque_alpha','depth_write','grade_before_blend'].map(c=>[c,Math.max(...probes.map(p=>p.discrimination[c]))]))};
  writeFileSync(path,JSON.stringify(plan));
  console.log(`CPU actual-asset plan: ${JSON.stringify(plan.coverage)}; ${out}`);
  assert(plan.coverage.opaque>0,'actual glass-over-cabin rays missing; retain this as an explicit gap');
  assert(plan.coverage.background>0&&plan.coverage.multi_pane>0,'actual multi-pane/background rays missing');
  for(const [control,difference]of Object.entries(plan.coverage.controls))assert(difference>=4,`actual ray fixture does not distinguish ${control}: ${difference} bytes`);
  if(gpu){
    const slot=await checkIn('bench','Actual hatch glazing fog/alpha/depth correctness only, not performance');await slot.take();
    let result,report;
    try{
      result=await child(['--gpu-authorized','--plan',path]);
      report=result.json;report.coverage=plan.coverage;report.source=plan.source;report.bounded_readbacks_passed=false;
      assert.equal(report.performance_qualified,false);assert.equal(report.complete_car_material_qualified,false);
      assert.equal(report.records.length,probes.length*2);
      let maximum=0;
      for(const row of report.records){
        const view=plan.rows.find(v=>v.name===row.view),probe=view.probes.find(p=>p.pixel[0]===row.pixel[0]&&p.pixel[1]===row.pixel[1]);
        assert(probe,'GPU returned an unplanned sample');row.expected=probe.expected.encoded;
        row.error=row.rgba.map((v,i)=>Math.abs(v-row.expected[i]));maximum=Math.max(maximum,...row.error);
        assert(row.error.every(v=>v<=2),`${row.view}/${row.format}/${row.pixel}: actual ${row.rgba} != source ${row.expected}`);
      }
      report.maximum_encoded_byte_error=maximum;report.bounded_readbacks_passed=true;
      console.log(`Actual hatch glazing bounded readbacks passed, maximum encoded-byte error${maximum}; full material/scene/performance acceptance remains separate.`);
    }finally{
      if(report)writeFileSync(join(out,'result.json'),JSON.stringify(report,null,2));
      if(result){writeFileSync(join(out,'device.log'),result.stderr);writeFileSync(join(out,'stdout.log'),result.stdout);}
      slot.out();
    }
  }
}
