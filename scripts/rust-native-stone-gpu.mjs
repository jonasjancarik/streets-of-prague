// Root-serialized DEVICE CORRECTNESS, no performance measurements/builds here.
import {spawn} from 'node:child_process';
import {existsSync,mkdirSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {fileURLToPath} from 'node:url';
import {checkIn} from './game-lock.mjs';
export function command(args){
 const keys=new Set(['--exe','--assets','--geometry','--out','--sampler-source','--backend']);const options={};let plan=false,gpu=false;
 for(let i=0;i<args.length;i++){const k=args[i];if(k==='--plan'){if(plan)throw Error('duplicate --plan');plan=true;}else if(k==='--gpu-authorized'){if(gpu)throw Error('duplicate lease flag');gpu=true;}else if(keys.has(k)){if(options[k]||!args[i+1]||args[i+1].startsWith('--'))throw Error('missing/duplicate '+k);const v=args[++i];options[k]=k==='--backend'?v:resolve(v);}else throw Error('unknown argument '+k);}
 if(plan===gpu)throw Error('choose CPU --plan OR explicit root lease --gpu-authorized');
 for(const k of ['--exe','--assets','--geometry'])if(!options[k])throw Error(k+' required');
 if(options['--backend']&&!['vulkan','dx12'].includes(options['--backend']))throw Error('--backend requires vulkan or dx12');if(options['--backend']==='dx12'&&!options['--sampler-source'])throw Error('dx12 diagnostic requires --sampler-source; frozen130 stays Vulkan');
 if(gpu&&!options['--out'])throw Error('fresh --out required');if(options['--out']&&existsSync(options['--out']))throw Error('preserve existing evidence');
 return {gpu,exe:options['--exe'],out:options['--out'],args:[plan?'--plan':'--gpu-authorized','--assets',options['--assets'],'--geometry',options['--geometry'],...(options['--out']?['--out',options['--out']]:[]),...(options['--sampler-source']?['--sampler-source',options['--sampler-source']]:[]),...(options['--backend']?['--backend',options['--backend']]:[])]};
}
export async function run(args){
 const c=command(args);let slot,child,interrupted=false,timedOut=false;let timer;
 const stop=()=>{interrupted=true;child?.kill();};
 process.once('SIGINT',stop);process.once('SIGTERM',stop);
 try{
  if(c.gpu){slot=await checkIn('bench','isolated native stone source correctness (no timing)');await slot.take();}
  if(interrupted)throw Error('interrupted before launch');
  await new Promise((ok,fail)=>{child=spawn(c.exe,c.args,{stdio:'inherit',windowsHide:true});timer=setTimeout(()=>{timedOut=true;child.kill();},360_000);child.once('error',fail);child.once('close',(code,signal)=>{if(code===0&&!timedOut&&!interrupted)ok();else fail(Error(`native stone probe failed code=${code} signal=${signal} timeout=${timedOut} interrupted=${interrupted}`));});});
 }catch(e){
  if(c.out){mkdirSync(c.out,{recursive:true});writeFileSync(join(c.out,'wrapper-incomplete.json'),JSON.stringify({native_qualified:false,all_device_gates_pass:false,incomplete:true,error:String(e),timedOut,interrupted},null,2),{flag:'wx'});}
  throw e;
 }finally{clearTimeout(timer);process.removeListener('SIGINT',stop);process.removeListener('SIGTERM',stop);slot?.out();}
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url))await run(process.argv.slice(2));
