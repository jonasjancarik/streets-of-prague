// Full mono tram bank conversion agreement. CPU PCM only; no graph/device/playback.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
const dir=resolve(process.argv[2]??'.codex-attachments/audio-tram-bank'),meta=JSON.parse(readFileSync(join(dir,'metadata.json'))),hash=b=>createHash('sha256').update(b).digest('hex');
function load(name){const bytes=readFileSync(join(dir,name));if(bytes.length%4)throw Error('Incomplete mono PCM');return{bytes,pcm:Float32Array.from({length:bytes.length/4},(_,i)=>bytes.readFloatLE(i*4))};}
function measure(x){
 const SR=48000,n=Math.floor(x.length*SR/44100),data=new Float32Array(n);for(let i=0;i<n;i++){const p=i*44100/SR,j=Math.floor(p),u=p-j;data[i]=x[j]*(1-u)+x[Math.min(j+1,x.length-1)]*u;}
 const biquad=(x,b,a)=>{const y=new Float32Array(n);let x1=0,x2=0,y1=0,y2=0;for(let i=0;i<n;i++){const v=b[0]*x[i]+b[1]*x1+b[2]*x2-a[1]*y1-a[2]*y2;x2=x1;x1=x[i];y2=y1;y1=v;y[i]=v;}return y;};
 const shelf=biquad(data,[1.53512485958697,-2.69169618940638,1.19839281085285],[1,-1.69065929318241,.73248077421585]),filtered=biquad(shelf,[1,-2,1],[1,-1.99004745483398,.99007225036621]);
 let peak=0,most=0;for(const v of x)peak=Math.max(peak,Math.abs(v));const window=Math.min(n,SR*.4);for(let s=0;s+window<=n;s+=SR*.05){let energy=0;for(let i=s;i<s+window;i++)energy+=filtered[i]**2;most=Math.max(most,energy/window);}return{momentary_max_lufs:most?-.691+10*Math.log10(most):null,sample_peak_dbfs:peak?20*Math.log10(peak):null,window_ms:window/SR*1000};
}
const rows=[];for(const c of meta.assets){const a=load(`source-${c.name}.f32`),b=load(`native-${c.name}.f32`);if(a.bytes.length!==b.bytes.length)throw Error('PCM length mismatch');let xx=0,yy=0,xy=0,error=0,max=0;for(let i=0;i<a.pcm.length;i++){const x=a.pcm[i],y=b.pcm[i];xx+=x*x;yy+=y*y;xy+=x*y;error+=(x-y)**2;max=Math.max(max,Math.abs(x-y));}const source=measure(a.pcm),native=measure(b.pcm);rows.push({name:c.name,source,native,delta_lu:native.momentary_max_lufs-source.momentary_max_lufs,correlation:xy/Math.sqrt(xx*yy),normalized_error:Math.sqrt(error/xx),max_sample_error:max,source_sha256:hash(a.bytes),native_sha256:hash(b.bytes)});}
writeFileSync(join(dir,'recording-levels.json'),JSON.stringify({method:'Mono K-weighting, max400ms/50ms hop,44100->48000 linear meter reference resample;sample peaks only; no runtime graph/device/playback/gain tuning',source:meta.version,rows},null,2)+'\n');
console.log('Tram bank recording | delta LU | max sample error | normalized error');for(const r of rows)console.log(`${r.name} | ${r.delta_lu.toExponential(3)} | ${r.max_sample_error.toExponential(3)} | ${r.normalized_error.toExponential(3)}`);
// Asset-conversion proof, tighter than complete graph comparison gates.
if(rows.some(r=>Math.abs(r.delta_lu)>.001||r.correlation<.999999||r.normalized_error>.0002||r.max_sample_error>(['roll','motor','squeal'].includes(r.name)?.000001:.0002)))throw Error('Actual source tram bank conversion agreement gate failed');
