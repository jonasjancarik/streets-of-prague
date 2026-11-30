// Only local licensed bytes; no audio output/network/GPU. Raw codec and full-file
// comparisons are separate literal results; neither is aligned/trimmed/fitted.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {chromium} from 'playwright';
const dir=resolve(process.argv[2]??'.codex-attachments/mp3-stereo-reference');mkdirSync(dir,{recursive:true});
const fixture=resolve('rust/tests/fixtures/radio-mp3-stereo');
const data=readFileSync(resolve(fixture,'RL.mp3')),provenance=JSON.parse(readFileSync(resolve(fixture,'provenance.json')));
if(createHash('sha256').update(data).digest('hex')!==provenance.sha256)throw Error('fixture SHA256 differs');
const encoded=readFileSync(resolve(dir,'packets.bin')),packets=[];let at=0;
while(at<encoded.length){const n=encoded.readUInt32LE(at);at+=4;if(n<4||n>2881||at+n>encoded.length)throw Error('invalid exact demux packet');packets.push(encoded.subarray(at,at+n).toString('base64'));at+=n;}
const first=Buffer.from(packets[0],'base64');
if(first.subarray(0,4).toString('hex')!=='fffb9064'||first.subarray(36,40).equals(Buffer.from('Info'))||first.subarray(36,40).equals(Buffer.from('Xing')))throw Error('actual first raw packet changed');
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--disable-audio-output','--disable-audio-input','--mute-audio','--disable-background-networking']});
let raw,file;
try{
  const expected=JSON.parse(readFileSync('rust/tests/fixtures/radio-mp3/chrome.json')).browser;
  if(await browser.version()!==expected)throw Error('pinned Chrome changed');
  const page=await browser.newPage();
  // WebCodecs requires a secure context. Fulfil an artificial .invalid HTTPS
  // page entirely in memory; every other request is aborted, with no DNS/TLS.
  await page.route('**/*',r=>r.request().url()==='https://mp3-oracle.invalid/'?r.fulfill({status:200,contentType:'text/html',body:'<!doctype html>'}):r.abort());
  await page.goto('https://mp3-oracle.invalid/');
  raw=await page.evaluate(async packets=>{
    const output=[];let error;let total=0;
    const decoder=new AudioDecoder({error:e=>{error=String(e);},output:data=>{
      if(data.sampleRate!==44100||data.numberOfChannels!==2)throw Error('raw stereo profile differs');
      const a=new Float32Array(data.numberOfFrames),b=new Float32Array(data.numberOfFrames);
      data.copyTo(a,{planeIndex:0,format:'f32-planar'});data.copyTo(b,{planeIndex:1,format:'f32-planar'});
      const frames=new Float32Array(data.numberOfFrames*2);for(let i=0;i<a.length;i++){frames[i*2]=a[i];frames[i*2+1]=b[i];}
      output.push(frames);total+=data.numberOfFrames;data.close();
    }});
    decoder.configure({codec:'mp3',sampleRate:44100,numberOfChannels:2});
    for(let i=0;i<packets.length;i++){
      while(decoder.decodeQueueSize>=16)await new Promise(r=>decoder.addEventListener('dequeue',r,{once:true}));
      if(error)throw Error(error);
      const data=Uint8Array.from(atob(packets[i]),c=>c.charCodeAt(0));
      decoder.decode(new EncodedAudioChunk({type:'key',timestamp:Math.round(i*1152*1000000/44100),data}));
    }
    await decoder.flush();if(error)throw Error(error);decoder.close();
    const pcm=new Float32Array(total*2);let pos=0;for(const f of output){pcm.set(f,pos);pos+=f.length;}
    let text='';const bytes=new Uint8Array(pcm.buffer);for(let i=0;i<bytes.length;i+=8192)text+=String.fromCharCode(...bytes.subarray(i,i+8192));
    return{frames:total,channels:2,sample_rate:44100,pcm:btoa(text)};
  },packets);
  file=await page.evaluate(async b64=>{
    const input=Uint8Array.from(atob(b64),c=>c.charCodeAt(0));const b=await new OfflineAudioContext(2,1,44100).decodeAudioData(input.buffer);
    const pcm=new Float32Array(b.length*b.numberOfChannels);for(let i=0;i<b.length;i++)for(let ch=0;ch<b.numberOfChannels;ch++)pcm[i*b.numberOfChannels+ch]=b.getChannelData(ch)[i];
    let text='';const bytes=new Uint8Array(pcm.buffer);for(let i=0;i<bytes.length;i+=8192)text+=String.fromCharCode(...bytes.subarray(i,i+8192));return{frames:b.length,channels:b.numberOfChannels,sample_rate:b.sampleRate,pcm:btoa(text)};
  },data.toString('base64'));
  raw.browser=file.browser=await browser.version();
}finally{await browser.close();}
const native=readFileSync(resolve(dir,'native.f32'));
function compare(reference,name){
 const pcm=Buffer.from(reference.pcm,'base64');writeFileSync(resolve(dir,name+'.f32'),pcm);
 const result={frames:reference.frames,native_frames:native.length/8,channels:reference.channels,sample_rate:reference.sample_rate,comparison_offset:0,frame_count_equal:native.length===pcm.length};
 let max=0,error=0,aa=0,bb=0,ab=0,unequal=0,unequal_bits=0;const perChannel=[{energy:0,peak:0},{energy:0,peak:0}];
 // Literal overlapping samples only; mismatched lengths remain failed.
 for(let i=0;i<Math.min(native.length,pcm.length);i+=4){const a=native.readFloatLE(i),b=pcm.readFloatLE(i),e=a-b;if(!Number.isFinite(a)||!Number.isFinite(b))throw Error('nonfinite reference PCM');max=Math.max(max,Math.abs(e));error+=e*e;aa+=a*a;bb+=b*b;ab+=a*b;if(a!==b)unequal++;if(native.readUInt32LE(i)!==pcm.readUInt32LE(i))unequal_bits++;const c=perChannel[i/4%2];c.energy+=b*b;c.peak=Math.max(c.peak,Math.abs(b));}
 return{...result,max_error:max,unequal_samples:unequal,unequal_sample_bits:unequal_bits,normalized_error:Math.sqrt(error/bb),correlation:ab/Math.sqrt(aa*bb),delta_db:10*Math.log10(aa/bb),per_channel:perChannel,bit_exact:native.equals(pcm)};
}
const result={fixture:provenance,browser:raw.browser,packet_count:packets.length,packet_stream_sha256:createHash('sha256').update(encoded).digest('hex'),boundary:'actual MpaReader gapless=false output frames; no initial Info/Xing frame',raw:compare(raw,'chrome-raw'),whole_file:compare(file,'chrome-file'),offset_search:false,trim:false,gain_fit:false,live_station_ready:false};
writeFileSync(resolve(dir,'comparison.json'),JSON.stringify(result,null,2)+'\n');console.log(JSON.stringify(result));
if(!result.raw.bit_exact)throw Error('raw stereo codec qualification failed; no tolerance widening');
