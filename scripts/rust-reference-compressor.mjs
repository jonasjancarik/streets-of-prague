// Source Sound.start compressor preset in CPU Chrome OfflineAudioContext.
// No server/network/game/GPU/output device/playback. Local float probes only.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import {chromium} from 'playwright';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/audio.ts',root),'utf8'),ast=ts.createSourceFile('audio.ts',source,ts.ScriptTarget.Latest,true),sound=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Sound');
const start=sound.members.find(n=>n.name?.getText(ast)==='start'),statements=start.body.statements;
const at=statements.findIndex(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)==='comp'));
if(at<0||!statements[at+1].getText(ast).includes('comp.threshold')||!statements[at+2].getText(ast).includes('comp.ratio'))throw Error('source compressor moved');
const program=ts.transpileModule(`return (ctx)=>{${statements.slice(at,at+3).map(n=>n.getText(ast)).join('\n')}return comp;};`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
const cases=[{name:'silence',kind:'silence',seconds:.2},{name:'impulse',kind:'impulse',seconds:.2},...[.01,.1,.5,1,8].map(amplitude=>({name:`sine-${amplitude}`,kind:'sine',amplitude,hz:1000,seconds:2})),{name:'attack-release',kind:'steps',seconds:2,hz:440},{name:'stereo-link',kind:'stereo',seconds:2},{name:'alternating',kind:'alternating',seconds:2}];
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer','--mute-audio','--disable-background-networking']});
const dir=resolve(process.argv[2]??'.codex-attachments/audio-compressor');mkdirSync(dir,{recursive:true});
try{
 const page=await browser.newPage();await page.route('**/*',r=>r.abort());
 const result=await page.evaluate(async({program,cases})=>{
  const make=new Function(program)(),out=[];const SR=44100;
  for(const c of cases){const length=Math.floor(c.seconds*SR),ctx=new OfflineAudioContext(2,length,SR),comp=make(ctx),buffer=ctx.createBuffer(2,length,SR),left=buffer.getChannelData(0),right=buffer.getChannelData(1);
   for(let i=0;i<length;i++){let l=0,r=0;if(c.kind==='impulse'&&i===0){l=1;r=.1;}else if(c.kind==='sine'){l=c.amplitude*Math.sin(2*Math.PI*c.hz*i/SR);r=l*.1;}else if(c.kind==='steps'){l=(i>=SR*.25&&i<SR*.75?1:.01)*Math.sin(2*Math.PI*c.hz*i/SR);r=l*.1;}else if(c.kind==='stereo'){l=.8*Math.sin(2*Math.PI*200*i/SR);r=.02*Math.sin(2*Math.PI*400*i/SR);}else if(c.kind==='alternating'){if(Math.floor(i/(SR*.025))%2===0)l=.7;else r=.7;}left[i]=l;right[i]=r;}
   const input=new Float32Array(length*2);for(let i=0;i<length;i++){input[i*2]=left[i];input[i*2+1]=right[i];}
   const node=ctx.createBufferSource();node.buffer=buffer;node.connect(comp).connect(ctx.destination);node.start(0);const rendered=await ctx.startRendering(),output=new Float32Array(length*2);for(let i=0;i<length;i++){output[i*2]=rendered.getChannelData(0)[i];output[i*2+1]=rendered.getChannelData(1)[i];}
   const indices=[...new Set([0,1,31,32,127,128,255,263,264,265,266,287,288,319,320,511,512,1023,1024,...Array.from({length:25},(_,i)=>Math.floor(i*length/25)),...['.25','.75'].flatMap(s=>[Math.floor(Number(s)*SR),Math.floor(Number(s)*SR)+263,Math.floor(Number(s)*SR)+264]),length-1])].filter(i=>i>=0&&i<length).sort((a,b)=>a-b);
   const encode=data=>{const bytes=new Uint8Array(data.buffer);let s='';for(let i=0;i<bytes.length;i+=8192)s+=String.fromCharCode(...bytes.subarray(i,i+8192));return btoa(s);};
   out.push({...c,length,parameters:{threshold:comp.threshold.value,ratio:comp.ratio.value,knee:comp.knee.value,attack:comp.attack.value,release:comp.release.value},reduction_db:comp.reduction,samples:indices.map(frame=>({frame,input:[input[frame*2],input[frame*2+1]],output:[output[frame*2],output[frame*2+1]]})),input:encode(input),output:encode(output)});
  }return out;
 },{program,cases});
 const metadata={source:'actual Sound.start threshold/ratio statements plus browser defaults, actual Chrome compressor DSP; CPU-only OfflineAudioContext; controlled stereo test signals',source_sha256:createHash('sha256').update(source).digest('hex'),browser:await browser.version(),sample_rate:44100,channels:2,cases:result.map(({input,output,...c})=>c)};
 for(const c of result){writeFileSync(join(dir,`input-${c.name}.f32`),Buffer.from(c.input,'base64'));writeFileSync(join(dir,`source-${c.name}.f32`),Buffer.from(c.output,'base64'));}
 writeFileSync(join(dir,'metadata.json'),JSON.stringify(metadata));writeFileSync(new URL('rust/tests/fixtures/compressor.json',root),JSON.stringify(metadata)+'\n');console.log(`Rendered ${cases.length} actual source compressor cases; no device`);
}finally{await browser.close();}
