// Bounded production preparation of the real Source countryside and city join.
// It retains every generated group; original city inputs and archive are untouched.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import zlib from 'node:zlib';
import {fileURLToPath} from 'node:url';
import {createRequire} from 'node:module';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..'),args=process.argv.slice(2);
const option=(key,fallback)=>args.find(a=>a.startsWith(key+'='))?.slice(key.length+1)??fallback;
const tools=createRequire(path.resolve(process.env.SOP_NODE_TOOLS??root,'package.json'));
const ts=tools('typescript'),{PMTiles}=tools('pmtiles');
const data=path.resolve(option('--data',path.join(root,'public/data/ujezd_now'))),archivePath=path.resolve(option('--archive',path.join(root,'public/data/countryside/central-bohemia.pmtiles'))),out=path.resolve(option('--out',path.join(root,'.codex-attachments/cache/countryside')));
const sha=b=>crypto.createHash('sha256').update(b).digest('hex'),sources={},inputs=new Map(),modules=new Map(),ranges=new Map();
for(const name of ['pmtiles','proj4','@mapbox/vector-tile','pbf','polyclip-ts','typescript']){
 let dir=path.dirname(tools.resolve(name)),found=false;
 for(let i=0;i<8;i++){const file=path.join(dir,'package.json');if(fs.existsSync(file)){const p=JSON.parse(fs.readFileSync(file));if(p.name===name){sources['npm:'+name]=p.version;found=true;break;}}const parent=path.dirname(dir);if(parent===dir)break;dir=parent;}
 if(!found)throw Error('Actual producer package identity absent: '+name);
}
function source(relative){const s=fs.readFileSync(path.resolve(root,relative),'utf8').replaceAll('\r\n','\n');sources[relative]=sha(s);return s;}
function load(relative){
 const full=path.resolve(root,relative);if(modules.has(full))return modules.get(full).exports;
 const m={exports:{}};modules.set(full,m);const s=source(path.relative(root,full).replaceAll('\\','/'));
 const js=ts.transpileModule(s,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS,esModuleInterop:true}}).outputText;
 new Function('require','exports','module',js)(p=>p.startsWith('.')?load(path.resolve(path.dirname(full),p)):tools(p),m.exports,m);return m.exports;
}
function method(file,owner,name){const s=source(file),ast=ts.createSourceFile(file,s,ts.ScriptTarget.Latest,true),c=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text===owner),m=c?.members.find(n=>n.name?.getText(ast)===name);if(!m)throw Error('Actual Source method moved '+owner+'.'+name);return m.getText(ast);}
function input(relative){const bytes=fs.readFileSync(path.join(data,relative));if(bytes.length>16*1024*1024)throw Error('Actual country input exceeds bound');inputs.set(relative,{bytes:bytes.length,sha256:sha(bytes)});return bytes;}
function write(relative,bytes){if(bytes.length>16*1024*1024)throw Error('Actual country output exceeds bound');const file=path.join(out,relative);fs.mkdirSync(path.dirname(file),{recursive:true});fs.writeFileSync(file,bytes);return{path:relative,bytes:bytes.length,sha256:sha(bytes)};}
const indexBytes=input('index.json'),index=JSON.parse(indexBytes),[w,s,e,n]=index.bbox_wgs84;
if(index.area!=='ujezd'||index.cols!==5||index.rows!==5)throw Error('First qualified corridor requires actual Újezd source domain');
const setup={centre:[(w+e)/2,(s+n)/2],tile:index.tile,origin:index.origin,cols:index.cols,rows:index.rows,size:index.size,grid:{n:index.terrain.n,step:index.terrain.step}};
const fd=fs.openSync(archivePath,'r'),archiveBytes=fs.fstatSync(fd).size;
const archive=new PMTiles({getKey:()=>archivePath,getBytes:async(offset,length)=>{
 if(!Number.isSafeInteger(offset)||!Number.isSafeInteger(length)||offset<0||length<1||length>4*1024*1024||offset+length>archiveBytes)throw Error('Bounded actual PMTiles range');
 const bytes=Buffer.alloc(length);if(fs.readSync(fd,bytes,0,length,offset)!==length)throw Error('Short PMTiles range');
 ranges.set(offset+':'+length,{offset,length,sha256:sha(bytes)});if(ranges.size>1024)throw Error('Archive dependency count');
 return{data:bytes.buffer.slice(bytes.byteOffset,bytes.byteOffset+bytes.length)};
}});
const {Countryside}=load('src/countryside.ts'),join=load('src/countrysideJoin.ts');
const helperSource=source('scripts/check-countryside.mjs'),ast=ts.createSourceFile('check.js',helperSource,ts.ScriptTarget.Latest,true),pngDecoder=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='terrarium');
if(!pngDecoder)throw Error('Existing actual RGB Terrarium decoder moved');
const terrarium=new Function('zlib','assert',pngDecoder.getText(ast)+';return terrarium;')(zlib,{ok:(v,m)=>{if(!v)throw Error(m);}});
const elevationInputs=new Map(),demPending=new Map();
async function elevation(z,x,y){const key=`${z}_${x}_${y}`;if(demPending.has(key))return demPending.get(key);const pending=(async()=>{
 const relative=`elevation/${key}.png`,file=path.join(out,relative);let bytes;
 if(fs.existsSync(file))bytes=fs.readFileSync(file);else{const response=await fetch(`https://s3.amazonaws.com/elevation-tiles-prod/terrarium/${z}/${x}/${y}.png`,{signal:AbortSignal.timeout(30000)});if(!response.ok)throw Error(`Required actual elevation ${key}: HTTP ${response.status}`);bytes=Buffer.from(await response.arrayBuffer());}
 if(bytes.length>1024*1024)throw Error('Terrarium encoded input bound');const decoded=terrarium(bytes);if(decoded.length!==256*256)throw Error('Actual Terrarium dimensions');
 elevationInputs.set(key,write(relative,bytes));return decoded;
 })();demPending.set(key,pending);return pending;}
const header=await archive.getHeader();if(header.maxZoom!==15)throw Error('Actual archive zoom changed');
const archiveMetadata=await archive.getMetadata();
const built=async(i,j)=>{try{return JSON.parse(input(`tiles/${i}_${j}.json`));}catch(e){if(e.code==='ENOENT')return undefined;throw e;}};
const land=new Countryside(async(z,x,y)=>(await archive.getZxy(z,x,y))?.data,built,setup,header.maxZoom,async()=>JSON.parse(input('leaving.json')),elevation);
const wholeCode=method('src/countrysideTiles.ts','CountrysideTiles','whole');
const Whole=new Function(ts.transpileModule(`class Whole { ${wholeCode} };return Whole;`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)();
const whole=new Whole();whole.index=index;whole.tile=(i,j)=>land.tile(i,j);
const edgeCode=method('src/tiles.ts','TileWorld','edgeHeight');
const Edge=new Function('dataUrl','fetchBinary','edgeGrid','blendHeights',ts.transpileModule(`class Edge { ${edgeCode} };return Edge;`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)((area,p)=>p,async(p,gzip)=>{const b=input(p),raw=gzip?zlib.gunzipSync(b):b;return raw.buffer.slice(raw.byteOffset,raw.byteOffset+raw.length);},join.edgeGrid,join.blendHeights);
const edge=new Edge();Object.assign(edge,{index,ref:index.iprRef??180,area:index.area,T:index.tile,country:{heights:(i,j)=>land.heights(i,j)},edgeHeights:new Map()});
const extra=args.filter(a=>a.startsWith('--tile=')).map(a=>{const key=a.slice(7);if(!/^-?\d+_-?\d+$/.test(key))throw Error('Canonical signed Source tile required');return key.split('_').map(Number);});
const selected=[...new Map([...Array.from({length:5},(_,j)=>[4,j]),...Array.from({length:2},(_,i)=>Array.from({length:4},(_,j)=>[5+i,1+j])).flat(),...extra].map(t=>[t.join('_'),t])).values()].sort((a,b)=>a[0]-b[0]||a[1]-b[1]);
const records=[];
try{for(const [i,j]of selected){
 const partial=i>=0&&j>=0&&i<index.cols&&j<index.rows,original=partial?await built(i,j):null;
 const tile=partial?await whole.whole(original):await land.tile(i,j);
 const height=partial?input(`tiles/${i}_${j}.height.bin${index.gzip?'.gz':''}`):Buffer.from(await edge.edgeHeight(i,j));
 const encodedHeight=partial?height:(index.gzip?zlib.gzipSync(height,{mtime:0}):height);
 const json=write(`tiles/${i}_${j}.json`,Buffer.from(JSON.stringify(tile)+'\n'));
 const heights=write(`tiles/${i}_${j}.height.bin${index.gzip?'.gz':''}`,encodedHeight);
 records.push({tile:[i,j],box:tile.box,partial,json,heights,summary:{drive:tile.drive.length,walk:tile.walk.length,buildings:tile.buildings.length,trees:tile.trees.length}});
}}finally{fs.closeSync(fd);}
const manifest={version:1,profile:'actual_source_country_corridor',sources,base:{area:index.area,index_sha256:sha(indexBytes),index_bytes:indexBytes.length},archive:{bytes:archiveBytes,header:{minZoom:header.minZoom,maxZoom:header.maxZoom,minLon:header.minLon,minLat:header.minLat,maxLon:header.maxLon,maxLat:header.maxLat},metadata:archiveMetadata,ranges:[...ranges.values()]},elevation_source:'https://s3.amazonaws.com/elevation-tiles-prod/terrarium/',inputs:[...inputs].map(([path,input])=>({path,...input})),elevation:[...elevationInputs.values()],records};
const descriptor=Buffer.from(JSON.stringify(sources)+'\n'),descriptorPath=path.join(root,'rust/assets/countryside-source-v1.json');
if(args.includes('--write-descriptor'))fs.writeFileSync(descriptorPath,descriptor);
else if(!fs.existsSync(descriptorPath)||fs.readFileSync(descriptorPath,'utf8').replaceAll('\r\n','\n')!==descriptor.toString())throw Error('Compiled countryside Source descriptor is stale; review --write-descriptor');
write('manifest.json',Buffer.from(JSON.stringify(manifest)+'\n'));
console.log(JSON.stringify({profile:manifest.profile,tiles:records.length,archive_ranges:ranges.size,archive_dependency_bytes:[...ranges.values()].reduce((n,r)=>n+r.length,0),elevation:manifest.elevation,output_bytes:records.reduce((n,r)=>n+r.json.bytes+r.heights.bytes,0),records:records.map(r=>({tile:r.tile,box:r.box,...r.summary}))}));
