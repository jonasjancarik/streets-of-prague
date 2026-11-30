// Offline direct-bus diagnostic. Source PCM comes from actual extracted Engine /
// Tyres in Chrome OfflineAudioContext, native PCM from CPU tests; no playback.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
const dir=resolve(process.argv[2]??'.codex-attachments/audio-foreground'),meta=JSON.parse(readFileSync(join(dir,'source-metadata.json')));
const load=name=>{const b=readFileSync(join(dir,name));return Float32Array.from({length:b.length/4},(_,i)=>b.readFloatLE(i*4));};
function measure(x){const SR=48000,n=Math.floor(x.length*SR/44100),d=new Float32Array(n);for(let i=0;i<n;i++){const p=i*44100/SR,j=Math.floor(p),k=p-j;d[i]=x[j]*(1-k)+x[Math.min(j+1,x.length-1)]*k;}
 const a=new Float32Array(n),y=new Float32Array(n);const biquad=(x,y,b,a)=>{let x1=0,x2=0,y1=0,y2=0;for(let i=0;i<n;i++){const v=b[0]*x[i]+b[1]*x1+b[2]*x2-a[1]*y1-a[2]*y2;x2=x1;x1=x[i];y2=y1;y1=v;y[i]=v;}};
 biquad(d,a,[1.53512485958697,-2.69169618940638,1.19839281085285],[1,-1.69065929318241,.73248077421585]);biquad(a,y,[1,-2,1],[1,-1.99004745483398,.99007225036621]);
 let most=0,peak=0;for(const v of x)peak=Math.max(peak,Math.abs(v));for(let s=0;s+SR*.4<=n;s+=SR*.05){let p=0;for(let i=s;i<s+SR*.4;i++)p+=y[i]**2;most=Math.max(most,p/(SR*.4));}return {momentary_max_lufs:-.691+10*Math.log10(most),sample_peak_dbfs:20*Math.log10(peak)};
}
const rows=[];for(const c of meta.cases){const a=load(`source-${c.name}.f32`),b=load(`native-${c.name}.f32`);if(a.length!==b.length)throw Error('PCM duration mismatch');let xx=0,yy=0,xy=0,error=0;for(let i=0;i<a.length;i++){xx+=a[i]**2;yy+=b[i]**2;xy+=a[i]*b[i];error+=(a[i]-b[i])**2;}const source=measure(a),native=measure(b);rows.push({name:c.name,source,native,delta_lu:native.momentary_max_lufs-source.momentary_max_lufs,correlation:xy/Math.sqrt(xx*yy),normalized_error:Math.sqrt(error/xx),source_pcm_sha256:createHash('sha256').update(readFileSync(join(dir,`source-${c.name}.f32`))).digest('hex'),native_pcm_sha256:createHash('sha256').update(readFileSync(join(dir,`native-${c.name}.f32`))).digest('hex')});}
const report={method:'Same repository sound skill K weighting, max400ms/50ms hop; mono direct bus before source mixer/ANC/duck/master/compressor; 44.1kHz PCM linearly resampled to48kHz for measurement; sample peaks, no true peak. No arbitrary gain adjustment.',metadata:meta,rows,skill_sha256:createHash('sha256').update(readFileSync(new URL('../.agents/skills/sound-levels/bangs.mjs',import.meta.url))).digest('hex')};writeFileSync(join(dir,'levels.json'),JSON.stringify(report,null,2)+'\n');
console.log('Direct bus | source LUFS-M | native LUFS-M | difference LU');for(const r of rows)console.log(`${r.name} | ${r.source.momentary_max_lufs.toFixed(3)} | ${r.native.momentary_max_lufs.toFixed(3)} | ${r.delta_lu.toFixed(3)}`);
if(rows.some(r=>!Number.isFinite(r.delta_lu)||Math.abs(r.delta_lu)>.3))throw Error('Direct-bus source/native loudness discrepancy exceeds 0.3 LU qualification gate');
if(rows.some(r=>r.correlation<.995||r.normalized_error>.03))throw Error('Direct-bus waveform agreement gate failed');
