// Offline PCM-only loudness. No server, game, audio device, browser or downloads.
// Uses the same K-weighting coefficients and max-400ms/50ms-hop convention as
// .agents/skills/sound-levels/bangs.mjs, extended to sum stereo channel power.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
const dir=resolve(process.argv[2]??'.codex-attachments/audio');
const meta=JSON.parse(readFileSync(join(dir,'door-metadata.json'),'utf8'));
const SR=48000;
function resample(channels,rate){return channels.map(x=>{const y=new Float32Array(Math.floor(x.length*SR/rate));for(let i=0;i<y.length;i++){const p=i*rate/SR,j=Math.floor(p),k=p-j;y[i]=x[j]*(1-k)+x[Math.min(j+1,x.length-1)]*k;}return y;});}
function measure(channels,rate){
 const data=resample(channels,rate),n=data[0].length,k=data.map(d=>{
  const a=new Float32Array(n),k=new Float32Array(n);
  const biquad=(x,y,b,f)=>{let x1=0,x2=0,y1=0,y2=0;for(let i=0;i<n;i++){const v=b[0]*x[i]+b[1]*x1+b[2]*x2-f[1]*y1-f[2]*y2;x2=x1;x1=x[i];y2=y1;y1=v;y[i]=v;}};
  biquad(d,a,[1.53512485958697,-2.69169618940638,1.19839281085285],[1,-1.69065929318241,0.73248077421585]);
  biquad(a,k,[1,-2,1],[1,-1.99004745483398,0.99007225036621]);return k;
 });
 let peak=0,most=0;for(const d of channels)for(const x of d)peak=Math.max(peak,Math.abs(x));
 const window=SR*.4;for(let start=0;start+window<=n;start+=SR*.05){let e=0;for(const channel of k)for(let i=start;i<start+window;i++)e+=channel[i]**2;most=Math.max(most,e/window);}
 return {momentary_max_lufs:most>0?-.691+10*Math.log10(most):null,sample_peak_dbfs:peak>0?20*Math.log10(peak):null};
}
// Known 1kHz stereo sine calibrates channel weighting and scale independently of
// the recordings. This is a bounded diagnostic, not a certified R128 meter.
const sine=Float32Array.from({length:SR},(_,i)=>.1*Math.sin(2*Math.PI*1000*i/SR));
const calibration=measure([sine,sine],SR);if(Math.abs(calibration.momentary_max_lufs+20)>0.1)throw Error('K-weighting calibration failed');
const rows=[];
for(const distance of [0,10,40,80]){
 const file=join(dir,`door-${distance}.f32`),b=readFileSync(file),x=[new Float32Array(b.length/8),new Float32Array(b.length/8)];
 for(let i=0;i<x[0].length;i++){x[0][i]=b.readFloatLE(i*8);x[1][i]=b.readFloatLE(i*8+4);}
 const mono=Float32Array.from(x[0],(v,i)=>(v+x[1][i])/2/meta.master);
 rows.push({distance_m:distance,source_gain:.66*10/(10+distance),stereo_post_master:measure(x,meta.output_rate),source_style_mono_pre_master:measure([mono],meta.output_rate),pcm_sha256:createHash('sha256').update(b).digest('hex')});
}
const skill=readFileSync(new URL('../.agents/skills/sound-levels/bangs.mjs',import.meta.url));
const report={method:'K-weighted max400ms at50ms hop; native44100 PCM linearly resampled to48000; stereo power sum. Source-style mono pre-master derives from same PCM, not an independent browser render. Sample peak only, no oversampled true peak.',skill_sha256:createHash('sha256').update(skill).digest('hex'),metadata:meta,calibration,rows};
writeFileSync(join(dir,'levels.json'),JSON.stringify(report,null,2)+'\n');
console.log('Door distance | stereo LUFS-M max | sample peak dBFS | mono pre-master LUFS-M');
for(const r of rows)console.log(`${r.distance_m} m | ${r.stereo_post_master.momentary_max_lufs.toFixed(2)} | ${r.stereo_post_master.sample_peak_dbfs.toFixed(2)} | ${r.source_style_mono_pre_master.momentary_max_lufs.toFixed(2)}`);
