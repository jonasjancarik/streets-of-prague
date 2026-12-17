// Genuine Source Canvas road-sign art, produced offline without a game/GPU.
// Live catalogue indices remain Source-owned; runtime only redirects UV cells
// into this authenticated whole-map atlas. No font files are redistributed.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync,mkdirSync,openSync,writeSync,closeSync,statSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createRequire} from 'node:module';
import {createHash} from 'node:crypto';
import {gzipSync} from 'node:zlib';
import {spawn} from 'node:child_process';
const root=resolve(import.meta.dirname,'..');
const tools=process.env.SOP_NODE_TOOLS??root;
const dataRoot=resolve(process.env.SOP_DATA_ROOT??root);
const require=createRequire(join(tools,'package.json'));
const ts=require('typescript'),{chromium}=require('playwright');
const MiB=1024*1024,sha=b=>createHash('sha256').update(b).digest('hex');
const cap={raw:16*MiB,tiles:20000,names:4096,dimension:4096,image:32*MiB,encoded:32*MiB,metadata:8*MiB};
const args=process.argv.slice(2);assert(args.every(a=>a==='--preflight'),'only bounded preflight option');
const preflight=args.includes('--preflight');
function raw(path,max=cap.raw){const b=readFileSync(join(path.startsWith('public/data/')?dataRoot:root,path));assert(b.length<=max,'source file bound '+path);return b;}
const sourceNames=['src/signs.ts','src/map/signs.ts','src/map/directions.ts','src/parking.ts','src/tiles.ts','index.html'];
const source=Object.fromEntries(sourceNames.map(p=>[p,sha(raw(p))]));
const ast=p=>ts.createSourceFile(p,raw(p).toString('utf8'),ts.ScriptTarget.Latest,true);
const sa=ast('src/signs.ts'),ma=ast('src/map/signs.ts'),da=ast('src/map/directions.ts');
const named=(a,names)=>a.statements.filter(s=>names.includes(s.name?.text)||ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>names.includes(d.name.getText(a)))).map(s=>s.getText(a)).join('\n');
const compile=s=>ts.transpileModule(s.replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const map=named(ma,['PROHIBITIONS','ORDERS','INFORMATION','signStyle','CELL','cellRect']);
const dirs=named(da,['STRAIGHT','PX','LINE','BOARD_W','LANE_W','WIDTH','signFaces','directionLayout','faceOutline','readDirections']);
const helpers=named(sa,['RED','ZONE_BAND','FONT','czech','walker','car','carFront','lorry','motorbike','arrow','slash','text','rounded','field','ring','meter','drawFace','drawAtlas','GREEN','PLATE_INK','badge','plane','fitText','drawPlate','drawBoard','drawPanel']);
const fn=sa.statements.find(s=>ts.isFunctionDeclaration(s)&&s.name?.text==='directionMesh');assert(fn);
const end=fn.body.statements.findIndex(s=>ts.isVariableStatement(s)&&s.declarationList.declarations.some(d=>d.name.getText(sa)==='g'));assert(end>0);
const direction=fn.body.statements.slice(0,end).map(s=>s.getText(sa)).join('\n');
const program=compile(map+'\n'+dirs+'\n'+helpers+'\nfunction direction(signs){'+direction+';return map;}');
const pure=new Function(compile(dirs)+';return{readDirections,directionLayout};')();
const areas=[];
for(const area of ['ujezd','centrum','praha']){
 const dir='public/data/'+area+'_now/',indexBytes=raw(dir+'index.json'),index=JSON.parse(indexBytes),bytes=raw(dir+'traffic-signs.json'),s=JSON.parse(bytes);
 assert(index.tiles.length<=cap.tiles);assert(s.signs.every(n=>typeof n==='string'));const names=[...s.signs],directions=pure.readDirections(s.directions),sets=new Map(),tileHashes=[];
 for(const [i,j]of index.tiles){
  const key=i+'_'+j,path=dir+'tiles/'+key+'.json',b=raw(path),t=JSON.parse(b);assert(t.i===i&&t.j===j&&t.box.length===4);
  tileHashes.push([key,sha(b)]);
  for(const z of t.sections??[]){if(!['RES','MIX','VIS'].includes(z.category))continue;const m=z.code.match(/^P(\d+)-(\d)/),a=m?m[1]+(['0','9'].includes(m[2])?'':m[2]):null;
   for(const name of ['parking '+z.category,z.category==='VIS'?'parking plate VIS':a?'parking plate '+z.category+' '+a:''])if(name&&!names.includes(name))names.push(name);
  }
  // Source country.whole fills a partial edge tile; both authentic domains use
  // the same ordered accepted direction rows. Equal recipes share one image.
  for(const box of [t.box,[i*index.tile-index.origin[0],j*index.tile-index.origin[1],(i+1)*index.tile-index.origin[0],(j+1)*index.tile-index.origin[1]]]){
   const ids=directions.flatMap((s,k)=>s.x>=box[0]&&s.x<box[2]&&s.y>=box[1]&&s.y<box[3]?[k]:[]);if(!ids.length)continue;
   const key=ids.join(',');if(!sets.has(key)){const rows=ids.map(k=>directions[k]),l=pure.directionLayout(rows);assert(l.width<=cap.dimension&&l.height<=cap.dimension&&l.width*l.height*4<=cap.image);sets.set(key,{ids,rows,width:l.width,height:l.height,faces:l.faces.length});}
  }
 }
 if(!names.includes("keep right board"))names.push("keep right board");
 const cols=Math.ceil(Math.sqrt(s.signs.length+81));assert(names.length+1<cols*cols&&names.length<=cap.names);
 areas.push({area,source:sha(bytes),index:sha(indexBytes),original_names:s.signs.length,names,cols,directions:[...sets.values()],tiles:tileHashes.length,tile_inputs_sha256:sha(Buffer.from(JSON.stringify(tileHashes)))});
 console.log(JSON.stringify({area,tiles:tileHashes.length,original_names:s.signs.length,bank_names:names.length,cols,direction_recipes:sets.size,max_direction_height:Math.max(0,...[...sets.values()].map(s=>s.height))}));
}
const out=join(root,'.codex-attachments/cache-e0af0444/road-sign-production');mkdirSync(out,{recursive:true});
if(preflight){writeFileSync(join(out,'preflight.json'),JSON.stringify({source,areas:areas.map(a=>({...a,directions:a.directions.map(d=>({...d,rows:undefined}))}))},null,2));process.exit(0);}
// All images are genuine original Canvas factories, with its normal browser
// font fallback. Chrome uses its sandbox; every request is aborted on a blank page.
const profile=join(out,'profile-'+Date.now());mkdirSync(profile);let child,browser;
const pixelsPath=join(out,'road-sign-pixels-v1.bin'),fd=openSync(pixelsPath,'w');let offset=0;const digest=createHash('sha256'),images=[];
try{
 child=spawn('C:/Program Files/Google/Chrome/Application/chrome.exe',['--headless=new','--disable-gpu','--disable-software-rasterizer','--no-first-run','--no-default-browser-check','--disable-background-networking','--disable-component-update','--disable-extensions','--remote-debugging-port=0','--user-data-dir='+profile,'about:blank'],{windowsHide:true,stdio:['ignore','pipe','pipe']});
 const endpoint=await new Promise((ok,fail)=>{let log='';const timer=setTimeout(()=>fail(Error('CPU Canvas endpoint deadline')),20000);child.once('error',fail);child.once('exit',c=>fail(Error('CPU Canvas exit '+c)));child.stderr.on('data',b=>{log=(log+b).slice(-16384);const m=log.match(/DevTools listening on (ws:\/\/[^\s]+)/);if(m){clearTimeout(timer);ok(m[1]);}});});
 browser=await chromium.connectOverCDP(endpoint);const context=browser.contexts()[0],page=await context.newPage();await page.route('**/*',r=>r.abort());const cdp=await context.newCDPSession(page),version=await cdp.send('Browser.getVersion');
 const html=raw('index.html').toString('utf8'),lang=html.match(/<html[^>]*lang=["']([^"']+)/i)?.[1];assert(lang);
 await page.evaluate(({program,lang})=>{document.documentElement.lang=lang;globalThis.signArt=new Function('THREE',program+';return{drawAtlas,direction};')({CanvasTexture:class{constructor(image){this.image=image;}},SRGBColorSpace:'srgb'});},{program,lang});
 async function capture(kind,recipe){
  const dimensions=await page.evaluate(({kind,recipe})=>{const a=globalThis.signArt;globalThis.signCanvas=(kind==='direction'?a.direction(recipe):a.drawAtlas(recipe.names,recipe.cols,kind==='emissive')).image;return[signCanvas.width,signCanvas.height];},{kind,recipe});
  const[w,h]=dimensions;assert(w>0&&h>0&&w<=cap.dimension&&h<=cap.dimension&&w*h*4<=cap.image);const bytes=Buffer.alloc(w*h*4);
  for(let y=0;y<h;y+=32){const rows=Math.min(32,h-y),s=await page.evaluate(({y,rows})=>{const b=signCanvas.getContext('2d').getImageData(0,y,signCanvas.width,rows).data;let s='';for(let i=0;i<b.length;i+=8192)s+=String.fromCharCode(...b.subarray(i,i+8192));return btoa(s);},{y,rows});const stripe=Buffer.from(s,'base64');assert.equal(stripe.length,w*rows*4);stripe.copy(bytes,y*w*4);}
  const gzip=gzipSync(bytes);assert(offset+gzip.length<=cap.encoded);writeSync(fd,gzip);digest.update(gzip);const i=images.length;images.push({kind,width:w,height:h,offset,encoded:gzip.length,bytes:bytes.length,sha256:sha(bytes)});offset+=gzip.length;await page.evaluate(()=>{globalThis.signCanvas.width=1;globalThis.signCanvas.height=1;globalThis.signCanvas=null;});return i;
 }
 const maps=[];for(const a of areas){const base=await capture('base',a),emissive=await capture('emissive',a),dirs=[];for(const d of a.directions)dirs.push({ids:d.ids,faces:d.faces,image:await capture('direction',d.rows)});maps.push({...a,base,emissive,directions:dirs});}
 const meta={format:'SourceRoadSigns1',source,source_program_sha256:sha(Buffer.from(program)),browser:version,canvas_language:lang,pixels_sha256:digest.digest('hex'),pixels_bytes:offset,images,maps,scope:'Authentic Source whole Canvas atlases; live original catalogue order/cutoff preserved through checked name-to-cell UV indirection. Directions retain original ordered subset/layout. No font binaries, fake icons, game/GPU/device or performance qualification.'};
 writeFileSync(join(root,'rust/assets/road-sign-pixels-v1.bin'),readFileSync(pixelsPath));
 const encoded=Buffer.from(JSON.stringify(meta));assert(encoded.length<=cap.metadata);const compressed=gzipSync(encoded);writeFileSync(join(root,'rust/assets/road-signs-v1.json.gz'),compressed);
 writeFileSync(join(root,'rust/crates/sop-world/src/models/road_signs_descriptor.rs'),'// Generated by rust-generate-road-signs.mjs from original Source Canvas factories.\npub const META_SHA:[u8;32]=crate::asset_hash::digest(b"'+sha(compressed)+'");\npub const PIXELS_SHA:[u8;32]=crate::asset_hash::digest(b"'+meta.pixels_sha256+'");\n');
 writeFileSync(join(out,'production.json'),JSON.stringify({source,encoded_metadata:compressed.length,pixels:offset,images:images.length,maps:maps.map(a=>({area:a.area,names:a.names.length,cols:a.cols,directions:a.directions.length})),browser:version,scope:meta.scope},null,2));console.log(JSON.stringify({metadata:compressed.length,pixels:offset,images:images.length}));
}finally{closeSync(fd);if(browser)await browser.close().catch(()=>{});if(child)child.kill();}
