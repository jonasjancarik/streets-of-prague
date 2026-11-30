// CPU-only actual source texture state and decode oracle. No game or GPU context.
import * as THREE from 'three';
import ts from 'typescript';
import {chromium} from 'playwright';
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const shading=readFileSync(new URL('src/shading.ts',root),'utf8'),file=ts.createSourceFile('shading.ts',shading,ts.ScriptTarget.Latest,true);
const declarations=file.statements.filter(s=>ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>['NOISE_SIZE','LATTICE','NOISE'].includes(d.name.getText(file))));
if(declarations.length!==3)throw Error('source noise declaration boundary moved');
const noiseTs=declarations.map(s=>s.getText(file)).join('\n'),body=ts.transpileModule(noiseTs,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText;
const three=new URL('../',import.meta.resolve('three')),core=readFileSync(new URL('build/three.core.js',three),'utf8'),coreBody=core.replace(/export\s*\{[^}]*\};?\s*$/,'return {DataTexture,TextureLoader,NoColorSpace,RedFormat,UnsignedByteType,RepeatWrapping,LinearFilter};');
if(coreBody===core)throw Error('Three export boundary moved');
const cloudBankSource=readFileSync(new URL('src/cloudBank.ts',root),'utf8');
if(!cloudBankSource.includes('import.meta.env.BASE_URL'))throw Error('cloud bank base URL boundary moved');
const bankBody=ts.transpileModule(cloudBankSource.replace('import.meta.env.BASE_URL',JSON.stringify('/')),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText;
function noise(THREE){const exports={};new Function('exports','THREE',body)(exports,THREE);return exports.NOISE.value;}
const node=noise(THREE),bank=readFileSync(new URL('public/cloud-bank.webp',root)),cache=new URL('.codex-attachments/cache/sky-textures-chrome/',root);mkdirSync(cache,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer'],env:{...process.env,TEMP:fileURLToPath(cache),TMP:fileURLToPath(cache)}});
try {
 const cdp=await browser.newBrowserCDPSession(),version=await cdp.send('Browser.getVersion'),page=await browser.newPage();
 await page.route('http://localhost/**',r=>r.request().url().endsWith('.webp')?r.fulfill({contentType:'image/webp',body:bank}):r.fulfill({contentType:'text/html',body:'<!doctype html><title>CPU sky texture oracle</title>'}));
 await page.goto('http://localhost/');
 const result=await page.evaluate(async({coreBody,body,bankBody,bankUrl})=>{
  const THREE=new Function(coreBody)(),exports={};new Function('exports','THREE',body)(exports,THREE);
  const t=exports.NOISE.value,sampler={width:t.image.width,height:t.image.height,format:t.format,type:t.type,wrap_s:t.wrapS,wrap_t:t.wrapT,min:t.minFilter,mag:t.magFilter,mips:t.generateMipmaps,flip_y:t.flipY,unpack_alignment:t.unpackAlignment,color_space:t.colorSpace};
  const bankExports={};new Function('exports','require',bankBody)(bankExports,name=>{if(name!=='three')throw Error('unexpected source import '+name);return THREE;});
  const initialReady=bankExports.BANK_READY.value;
  const loaded=new Promise(resolve=>bankExports.onCloudBank(resolve));bankExports.wantCloudBank();const actualBank=await loaded;
  const bankSampler={width:actualBank.image.width,height:actualBank.image.height,format:actualBank.format,type:actualBank.type,wrap_s:actualBank.wrapS,wrap_t:actualBank.wrapT,min:actualBank.minFilter,mag:actualBank.magFilter,mips:actualBank.generateMipmaps,flip_y:actualBank.flipY,unpack_alignment:actualBank.unpackAlignment,color_space:actualBank.colorSpace,premultiply_alpha:actualBank.premultiplyAlpha,anisotropy:actualBank.anisotropy,initial_ready:initialReady,ready:bankExports.BANK_READY.value};
  const image=new Image();image.src=bankUrl;await image.decode();
  const canvas=new OffscreenCanvas(image.width,image.height),ctx=canvas.getContext('2d',{willReadFrequently:true});ctx.drawImage(image,0,0);
  const base64=bytes=>{let s='';for(let i=0;i<bytes.length;i+=16384)s+=String.fromCharCode(...bytes.subarray(i,i+16384));return btoa(s);};
  const raw={canvas:base64(ctx.getImageData(0,0,image.width,image.height).data)};
  if(typeof ImageDecoder!=='undefined'){
   const decoder=new ImageDecoder({data:await(await fetch(bankUrl)).arrayBuffer(),type:'image/webp',colorSpaceConversion:'none',premultiplyAlpha:'none'});
   const {image:frame}=await decoder.decode({frameIndex:0}),bytes=new Uint8Array(frame.allocationSize({format:'RGBA'}));await frame.copyTo(bytes,{format:'RGBA'});raw.webcodecs=base64(bytes);raw.frame_format=frame.format;frame.close();decoder.close();
  }
  return{r8:[...t.image.data],sampler,bankSampler,width:image.width,height:image.height,raw,platform:navigator.platform,user_agent:navigator.userAgent};
 },{coreBody,body,bankBody,bankUrl:'data:image/webp;base64,'+bank.toString('base64')});
 const r8=Buffer.from(result.r8);if(!r8.equals(Buffer.from(node.image.data)))throw Error('Node/Chrome source noise differs');
 writeFileSync(new URL('rust/crates/sop-render/assets/noise-r8.bin',root),r8);
 const decodes={},raws={};
 function record(name,b){raws[name]=b;decodes[name]={sha256:hash(b),bytes:b.length,samples:[]};for(let i=0;i<512;i++){const index=(i*7919)%(b.length/4);decodes[name].samples.push({index,rgba:[...b.subarray(index*4,index*4+4)]});}}
 for(const [name,data]of Object.entries(result.raw)){if(name==='frame_format'){decodes[name]=data;continue;}const b=Buffer.from(data,'base64');writeFileSync(new URL(`${name}.rgba.gz`,cache),gzipSync(b));record(name,b);}
 const rustPath=new URL('rust.rgba',cache);
 if(existsSync(rustPath)){
  record('rust',readFileSync(rustPath));decodes.rust.decoder='image0.25.8/image-webp0.2.4 default bilinear upsampling';
  decodes.rust.comparisons={};
  for(const name of['canvas','webcodecs'])if(raws[name]){const a=raws.rust,b=raws[name];if(a.length!==b.length)throw Error('decode byte length mismatch');const max=[0,0,0,0],changed=[0,0,0,0],absolute_sum=[0,0,0,0];for(let i=0;i<a.length;i++){const e=Math.abs(a[i]-b[i]),c=i%4;max[c]=Math.max(max[c],e);if(e)changed[c]++;absolute_sum[c]+=e;}decodes.rust.comparisons[name]={max,changed,absolute_sum};}
 }
 const fixture={three:THREE.REVISION,source_hashes:{shading:hash(Buffer.from(shading)),noise_declarations:hash(Buffer.from(noiseTs)),cloud_bank:hash(Buffer.from(cloudBankSource)),three_core:hash(Buffer.from(core)),dome:hash(readFileSync(new URL('src/webgpu/dome.ts',root))),bank:hash(bank)},node:{node:process.versions.node,v8:process.versions.v8,noise_sha256:hash(Buffer.from(node.image.data))},chrome:{version,platform:result.platform,user_agent:result.user_agent,noise_sha256:hash(r8)},sampler:result.sampler,bank:{width:result.width,height:result.height,encoded_bytes:bank.length,sampler:result.bankSampler,decodes},noise:[...r8],qualification:'Actual source AST declarations on Node and blank Chrome, GPU/software rasterizer disabled. Actual cloudBank.ts TextureLoader callback/readiness/state with only import.meta.env.BASE_URL replaced by routed blank-page base URL. Canvas decode models default HTMLImage source; WebCodecs is a separately identified raw decode probe. No GPU upload/sampling or game. Alpha is authored lighting data, not opacity. Raw decode differences remain explicit.'};
 writeFileSync(new URL('rust/tests/fixtures/sky-textures.json.gz',root),gzipSync(JSON.stringify(fixture)));
 console.log(JSON.stringify({chrome:browser.version(),v8:version.jsVersion,noise_sha256:hash(r8),bank:{...fixture.bank,decodes:Object.fromEntries(Object.entries(decodes).map(([k,v])=>[k,typeof v==='string'?v:{sha256:v.sha256,bytes:v.bytes}]))}}));
}finally{await browser.close();}
