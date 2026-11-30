// Actual source cloud map on Node and a blank CPU-only reference Chrome page.
// No game, graphics context, native scene, GPU work or device timing.
import * as THREE from 'three';
import ts from 'typescript';
import {chromium} from 'playwright';
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url),three=new URL('../',import.meta.resolve('three')),hash=b=>createHash('sha256').update(b).digest('hex'),source=readFileSync(new URL('src/clouds.ts',root));
const body=ts.transpileModule(source.toString(),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS}}).outputText;
const core=readFileSync(new URL('build/three.core.js',three),'utf8'),coreBody=core.replace(/export\s*\{[^}]*\};?\s*$/,'return {DataTexture,Vector3,RedFormat,UnsignedByteType,RepeatWrapping,LinearFilter};');
if(coreBody===core)throw Error('Three core export boundary moved');
const node=(await import('../src/clouds.ts')).CLOUD_MAP.value,nodeBytes=Buffer.from(node.image.data),cache=new URL('.codex-attachments/cache/cloud-chrome/',root);mkdirSync(cache,{recursive:true});
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer'],env:{...process.env,TEMP:fileURLToPath(cache),TMP:fileURLToPath(cache)}});
try {
 const cdp=await browser.newBrowserCDPSession(),version=await cdp.send('Browser.getVersion'),page=await browser.newPage();
 const result=await page.evaluate(({coreBody,body})=>{
  const THREE=new Function(coreBody)(),exports={};new Function('exports','require',body)(exports,name=>{if(name!=='three')throw Error('unexpected source import '+name);return THREE;});
  const map=exports.CLOUD_MAP.value;return{r8:[...map.image.data],sampler:{width:map.image.width,height:map.image.height,format:map.format,type:map.type,wrap_s:map.wrapS,wrap_t:map.wrapT,min:map.minFilter,mag:map.magFilter,mips:map.generateMipmaps,flip_y:map.flipY,unpack_alignment:map.unpackAlignment,color_space:map.colorSpace},platform:navigator.platform,user_agent:navigator.userAgent};
 },{coreBody,body});
 const chromeBytes=Buffer.from(result.r8);if(chromeBytes.length!==65536||!chromeBytes.equals(nodeBytes))throw Error('Node/Chrome source cloud bytes differ');
 mkdirSync(new URL('rust/crates/sop-render/assets/',root),{recursive:true});writeFileSync(new URL('rust/crates/sop-render/assets/cloud-r8.bin',root),chromeBytes);
 writeFileSync(new URL('rust/tests/fixtures/cloud-source.json.gz',root),gzipSync(JSON.stringify({three:THREE.REVISION,source_hash:hash(source),three_core_hash:hash(Buffer.from(core)),node:{node:process.versions.node,v8:process.versions.v8,platform:process.platform,sha256:hash(nodeBytes)},chrome:{version,platform:result.platform,user_agent:result.user_agent,sha256:hash(chromeBytes)},sampler:result.sampler,r8:[...nodeBytes],qualification:'Actual entire source clouds.ts and Three DataTexture on Node and blank headless Chrome with GPU/software rasterizer disabled. Complete65,536 byte comparison; no Math.sin or Math.random in generation, no game/GPU/native scene/timings. Runtime retains exported source bytes, not a new Rust noise generator.'})));
 console.log(`Exported ${chromeBytes.length} source cloud bytes; Node${process.versions.node}/V8${process.versions.v8}, Chrome${browser.version()}/${version.jsVersion}: ${hash(chromeBytes)}`);
} finally {await browser.close();}
