// Real current source tram bank through decodeAudioData, GPU disabled and no
// page/server/network/device/playback. Decode never consumes game/audio RNG.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve,join} from 'node:path';
import {chromium} from 'playwright';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/audio.ts',root),'utf8'),ast=ts.createSourceFile('audio.ts',source,ts.ScriptTarget.Latest,true);
const arrays=Object.fromEntries(ast.statements.flatMap(s=>ts.isVariableStatement(s)?s.declarationList.declarations.filter(d=>['LOOPS','ONCE'].includes(d.name.getText(ast))).map(d=>[d.name.getText(ast),d.initializer.elements.map(e=>e.text)]):[]));
if(arrays.LOOPS?.length!==3||arrays.ONCE?.length!==6)throw Error('actual tram bank moved');
const dir=resolve(process.argv[2]??'.codex-attachments/audio-tram-bank');mkdirSync(dir,{recursive:true});
const hash=x=>createHash('sha256').update(x).digest('hex'),assets=[];
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--disable-background-networking']});
try{
 const version=await(await browser.newBrowserCDPSession()).send('Browser.getVersion');
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 for(const name of [...arrays.LOOPS,...arrays.ONCE]){
  const loop=arrays.LOOPS.includes(name),encoded=readFileSync(new URL(`public/audio/${name}.${loop?'wav':'m4a'}`,root));
  const decode=async rate=>page.evaluate(async({data,rate})=>{
   const ctx=new OfflineAudioContext(1,128,rate),b=await ctx.decodeAudioData(Uint8Array.from(atob(data),c=>c.charCodeAt(0)).buffer);
   if(b.numberOfChannels!==1)throw Error('current source bank is not mono');
   const pcm=b.getChannelData(0),bytes=new Uint8Array(pcm.buffer);let text='';for(let i=0;i<bytes.length;i+=8192)text+=String.fromCharCode(...bytes.subarray(i,i+8192));
   const indices=[0,1,2,15,31,32,63,64,100,511,1023,1024,...Array.from({length:300},(_,i)=>Math.floor(i*b.length/300)),b.length-2,b.length-1];
   return{length:b.length,rate:b.sampleRate,channels:b.numberOfChannels,duration:b.duration,samples:[...new Set(indices)].sort((a,b)=>a-b).map(frame=>({frame,output:pcm[frame]})),pcm:btoa(text)};
  },{data:encoded.toString('base64'),rate});
  const result=await decode(44100),pcm=Buffer.from(result.pcm,'base64');writeFileSync(join(dir,`source-${name}.f32`),pcm);
  let original;
  if(loop){const nativeRate=name==='roll'?22050:32000,native=await decode(nativeRate),bytes=Buffer.from(native.pcm,'base64');writeFileSync(join(dir,`source-original-${name}.f32`),bytes);const{pcm:_,...metadata}=native;original={...metadata,pcm_sha256:hash(bytes)};}
  const{pcm:_,...metadata}=result;assets.push({name,loop,...metadata,encoded_bytes:encoded.length,encoded_sha256:hash(encoded),pcm_sha256:hash(pcm),original});
  console.log(`${name}: ${result.length} mono frames at ${result.rate} Hz`);
 }
 const metadata={source:'Actual audio.ts LOOPS/ONCE order and real current recordings; Chrome decodeAudioData at44100 plus original WAV rates; no Sound attach, RNG, playback, network or device',source_sha256:hash(source),browser:await browser.version(),version,sample_rate:44100,channels:1,assets};
 writeFileSync(join(dir,'metadata.json'),JSON.stringify(metadata));writeFileSync(new URL('rust/tests/fixtures/tram-bank-audio.json',root),JSON.stringify(metadata)+'\n');
 console.log(`Exported all ${assets.length} source tram recordings, ${assets.reduce((n,c)=>n+c.length*4,0)} decoded bytes`);
}finally{await browser.close();}
