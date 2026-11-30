// Offline local licensed fixture only: no station, network, playback or GPU.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';
import { chromium } from 'playwright';
const dir=resolve(process.argv[2]??'.codex-attachments/mp3-reference');
mkdirSync(dir,{recursive:true});
const fixture=resolve('rust/tests/fixtures/radio-mp3/sine440.mp3');
const data=readFileSync(fixture), provenance=JSON.parse(readFileSync(resolve('rust/tests/fixtures/radio-mp3/provenance.json')));
if(createHash('sha256').update(data).digest('hex')!==provenance.sha256)throw Error('fixture SHA256 mismatch');
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--disable-background-networking']});
let reference, stereo_silence;
try {
  const pinned=JSON.parse(readFileSync(resolve('rust/tests/fixtures/radio-mp3/chrome.json')));
  if(browser.version()!==pinned.browser)throw Error('pinned MP3 reference Chrome changed');
  const page=await browser.newPage(); await page.route('**/*',r=>r.abort());
  reference=await page.evaluate(async base64=>{
    const bytes=Uint8Array.from(atob(base64),c=>c.charCodeAt(0));
    const b=await new OfflineAudioContext(2,1,44100).decodeAudioData(bytes.buffer);
    if(b.numberOfChannels!==1||b.sampleRate!==44100)throw Error('fixture profile changed');
    const raw=new Uint8Array(b.getChannelData(0).buffer);let text='';
    for(let i=0;i<raw.length;i+=8192)text+=String.fromCharCode(...raw.subarray(i,i+8192));
    return {frames:b.length,pcm:btoa(text)};
  },data.toString('base64'));
  reference.browser=await browser.version();
  // Four valid MPEG1 LayerIII 128kbps/44.1kHz stereo frames. Zero side
  // information (no Huffman values/scalefactors) and zero main data = silence.
  const silent=Buffer.alloc(417*4);
  for(let at=0;at<silent.length;at+=417)silent.set([255,251,144,0],at);
  stereo_silence=await page.evaluate(async base64=>{
    const bytes=Uint8Array.from(atob(base64),c=>c.charCodeAt(0));
    const b=await new OfflineAudioContext(2,1,44100).decodeAudioData(bytes.buffer);
    let peak=0;for(let ch=0;ch<b.numberOfChannels;ch++)for(const x of b.getChannelData(ch))peak=Math.max(peak,Math.abs(x));
    return{frames:b.length,channels:b.numberOfChannels,sample_rate:b.sampleRate,peak};
  },silent.toString('base64'));
  if(stereo_silence.frames!==4608||stereo_silence.channels!==2||stereo_silence.sample_rate!==44100||stereo_silence.peak!==0)throw Error('constructed stereo silence differs');
} finally {await browser.close();}
const actual=readFileSync(resolve(dir,'native.f32')), expected=Buffer.from(reference.pcm,'base64');
writeFileSync(resolve(dir,'chrome.f32'),expected);
if(actual.length!==expected.length)throw Error(`raw frame count differs: ${actual.length/4} vs ${expected.length/4}; no trimming admitted`);
let max=0,error=0,aa=0,bb=0,ab=0,peak=0;
for(let i=0;i<actual.length;i+=4){const a=actual.readFloatLE(i),b=expected.readFloatLE(i),e=a-b;max=Math.max(max,Math.abs(e));error+=e*e;aa+=a*a;bb+=b*b;ab+=a*b;peak=Math.max(peak,Math.abs(a));}
const result={fixture:provenance,browser:reference.browser,sample_rate:44100,channels:1,frames:reference.frames,comparison_offset:0,max_error:max,normalized_error:Math.sqrt(error/bb),correlation:ab/Math.sqrt(aa*bb),delta_db:10*Math.log10(aa/bb),native_peak:peak,stereo_silence,raw_demux_gapless:false,live_station_ready:false};
writeFileSync(resolve(dir,'comparison.json'),JSON.stringify(result,null,2)+'\n');
console.log(JSON.stringify(result));
if(max>0.00001||result.normalized_error>0.0001||result.correlation<0.999999)throw Error('unqualified raw decoder PCM');
