// Offline meter for the actual native mono mixer samples produced by its test.
// K weighting at 48 kHz, 400 ms blocks / 100 ms hop, absolute and relative gates.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
const folder=resolve(process.argv[2]||'docs/evidence/rust-stage2/audio');
function filter(x,b,a){const y=new Float64Array(x.length);let x1=0,x2=0,y1=0,y2=0;for(let i=0;i<x.length;i++){const v=b[0]*x[i]+b[1]*x1+b[2]*x2-a[1]*y1-a[2]*y2;y[i]=v;x2=x1;x1=x[i];y2=y1;y1=v;}return y;}
function measure(samples){
 const x=new Float64Array(Math.floor(samples.length*48000/44100));for(let i=0;i<x.length;i++){const p=i*44100/48000,k=Math.floor(p);x[i]=samples[k]*(1-(p-k))+(samples[Math.min(k+1,samples.length-1)])*(p-k);}
 const shelf=filter(x,[1.53512485958697,-2.69169618940638,1.19839281085285],[1,-1.69065929318241,.73248077421585]);
 const weighted=filter(shelf,[1,-2,1],[1,-1.99004745483398,.99007225036621]);const energy=[];
 for(let start=0;start+19200<=weighted.length;start+=4800){let sum=0;for(let i=start;i<start+19200;i++)sum+=weighted[i]**2;energy.push(sum/19200);}
 const lufs=e=>-.691+10*Math.log10(e),mean=a=>a.reduce((n,x)=>n+x,0)/a.length;
 const absolute=energy.filter(e=>lufs(e)>-70),gate=lufs(mean(absolute))-10,kept=absolute.filter(e=>lufs(e)>gate);
 return{integrated_lufs:lufs(mean(kept)),loudest_400ms_lufs:Math.max(...energy.map(lufs)),peak_dbfs:20*Math.log10(samples.reduce((m,x)=>Math.max(m,Math.abs(x)),0)),rms_dbfs:10*Math.log10(mean(Array.from(samples,x=>x*x)))};
}
const results={};for(const name of ['idle','drive','skid','walk','impact']){const b=readFileSync(join(folder,`${name}.f32`));const samples=Float32Array.from({length:b.length/4},(_,i)=>b.readFloatLE(i*4));results[name]=measure(samples);console.log(name,Object.fromEntries(Object.entries(results[name]).map(([k,v])=>[k,Number(v.toFixed(1))])));}
writeFileSync(join(folder,'levels.json'),JSON.stringify({method:'Offline mono K-weighted gate estimate at 48 kHz; linear resampling from native 44.1 kHz mixer, no device gain',results},null,2)+'\n');
