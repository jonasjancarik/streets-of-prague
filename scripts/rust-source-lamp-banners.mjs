// Actual Source constructors and CPU Canvas artwork. No game, WebGL or WebGPU.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import ts from 'typescript';
import * as THREE from 'three';
import {chromium} from 'playwright';
const root=resolve(import.meta.dirname,'..'),hash=b=>createHash('sha256').update(b).digest('hex'),read=p=>readFileSync(resolve(root,p)),source=p=>read(p).toString().replaceAll('\r\n','\n');
assert(process.argv.length===3&&['--write','--check'].includes(process.argv[2]),'use --write or --check');
const ast=ts.createSourceFile('lampBanners.ts',source('src/lampBanners.ts'),ts.ScriptTarget.Latest,true);
function named(names){return ast.statements.filter(n=>names.includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>names.includes(d.name.getText(ast)))).map(n=>n.getText(ast)).join('\n').replaceAll('export ','');}
const compile=s=>ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const geometryProgram=compile(named(['BANNER','W','H','DESIGNS','bannerGeometry','text']));
const make=new Function('THREE',geometryProgram+';return bannerGeometry;')(THREE),parts=[],payload=[];let offset=0;
for(let design=0;design<4;design++){
 const g=make(design);assert(!g.index);const p=g.getAttribute('position'),n=g.getAttribute('normal'),c=g.getAttribute('color'),uv=g.getAttribute('uv');assert.equal(p.count,408);assert([n,c,uv].every(a=>a.count===p.count));
 const bytes=Buffer.alloc(p.count*44);for(let i=0;i<p.count;i++){const fields=[p.getX(i),p.getY(i),p.getZ(i),n.getX(i),n.getY(i),n.getZ(i),c.getX(i),c.getY(i),c.getZ(i),uv.getX(i),uv.getY(i)];assert(fields.every(Number.isFinite));fields.forEach((v,j)=>bytes.writeFloatLE(v,i*44+j*4));}
 g.computeBoundingBox();parts.push({design,vertices:p.count,offset,bytes:bytes.length,bounds:[g.boundingBox.min.toArray(),g.boundingBox.max.toArray()],sha256:hash(bytes)});payload.push(bytes);offset+=bytes.length;g.dispose();
}
const artworkProgram=compile(named(['W','H','DESIGNS','text','atlas','phase','cloth','paint','bannerSeason']));let browser,art;
try{
 browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu','--disable-software-rasterizer']});const page=await browser.newPage();await page.goto('about:blank');await page.route('**/*',r=>r.abort());
 const versions=[];for(const day of [150,80,350])versions.push(await page.evaluate(([program,day])=>{let canvas;const THREE={SRGBColorSpace:'srgb',CanvasTexture:class{constructor(c){canvas=c;}}};const api=new Function('THREE',program+';return day=>{bannerSeason(day);return atlas();};')(THREE);const texture=api(day);const pixels=canvas.getContext('2d').getImageData(0,0,canvas.width,canvas.height).data;let binary='';for(let i=0;i<pixels.length;i+=32768)binary+=String.fromCharCode(...pixels.subarray(i,i+32768));return{width:canvas.width,height:canvas.height,rgba:btoa(binary),preview:canvas.toDataURL('image/png'),colour:texture.colorSpace,anisotropy:texture.anisotropy,font:'bold <size>px "Arial Narrow", "Roboto Condensed", Arial, sans-serif'};},[artworkProgram,day]));
 art=versions[0];art.rgba=Buffer.concat(versions.map(a=>Buffer.from(a.rgba,'base64'))).toString('base64');
 art.browser=browser.version();
}finally{await browser?.close();}
assert.equal(art.width,1024);assert.equal(art.height,750);assert.equal(art.colour,'srgb');assert.equal(art.anisotropy,8);
const rgba=Buffer.from(art.rgba,'base64');assert.equal(rgba.length,3*1024*750*4);for(let i=3;i<rgba.length;i+=4)assert.equal(rgba[i],255);
const fonts=['arialn.ttf','arialnb.ttf','arialbd.ttf'].map(name=>{const p=join('C:/Windows/Fonts',name);assert(existsSync(p),'Source-installed font absent');const b=readFileSync(p);return{name,bytes:b.length,sha256:hash(b),redistributed:false};});
const metadata={format:2,source:Object.fromEntries(['src/lampBanners.ts','src/lamps.ts'].map(p=>[p,hash(Buffer.from(source(p)))])),three:THREE.REVISION,width:1024,height:750,colour:'srgb',flip_y:true,anisotropy:8,parts,rgba_offset:offset,rgba_bytes:rgba.length,rgba_sha256:hash(rgba)};
const json=Buffer.from(JSON.stringify(metadata)),pad=Buffer.alloc((4-json.length%4)%4,32),header=Buffer.alloc(12);header.write('SOPBNR02');header.writeUInt32LE(json.length+pad.length,8);const raw=Buffer.concat([header,json,pad,...payload,rgba]),encoded=gzipSync(raw,{level:9});assert(raw.length<10*1024*1024&&encoded.length<2*1024*1024);
const descriptor={...metadata,raw_bytes:raw.length,raw_sha256:hash(raw),encoded_bytes:encoded.length,encoded_sha256:hash(encoded),geometry_bytes:offset,generator_sha256:hash(Buffer.from(source('scripts/rust-source-lamp-banners.mjs'))),artwork:{producer:'Actual Source lampBanners.ts atlas()/DESIGNS/text(), software Canvas2D',browser:art.browser,font_stack:art.font,fonts,license:'Existing project artwork and Source-installed OS fonts; generated whole artwork only, no font or glyph library redistribution.'}};
const constants=Buffer.from(`// Generated from actual Source lampBanners.ts.\npub const RAW_BYTES: usize = ${raw.length};\npub const RAW_HASH: &str = "${hash(raw)}";\npub const ENCODED_BYTES: usize = ${encoded.length};\npub const ENCODED_HASH: &str = "${hash(encoded)}";\npub const RGBA_HASH: &str = "${hash(rgba)}";\n`);
const outputs=[['rust/assets/lamp-banners-v2.bin.gz',encoded],['rust/assets/lamp-banners-v2.json',Buffer.from(JSON.stringify(descriptor,null,2)+'\n')],['rust/crates/sop-world/src/models/lamp_banners_descriptor.rs',constants]];
for(const[p,b]of outputs)if(process.argv[2]==='--write')writeFileSync(resolve(root,p),b);else if(!p.endsWith('.json'))assert(p.endsWith('.rs')?source(p)===b.toString():read(p).equals(b),'Canonical Source banner output changed: '+p);
mkdirSync(resolve(root,'.codex-attachments'),{recursive:true});writeFileSync(resolve(root,'.codex-attachments/lamp-banners-v2-source-atlas.png'),Buffer.from(art.preview.split(',')[1],'base64'));
console.log(JSON.stringify({designs:parts.length,vertices:parts.map(p=>p.vertices),geometry_bytes:offset,raw_bytes:raw.length,encoded_bytes:encoded.length,rgba_sha256:hash(rgba),checked:process.argv[2]==='--check'}));
