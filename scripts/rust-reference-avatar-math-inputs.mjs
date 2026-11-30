import{readFileSync,writeFileSync,mkdirSync}from'node:fs';import{gunzipSync}from'node:zlib';
import './rust-reference-avatar-clips.mjs';
const{outfit}=await import('../src/avatarDyes.ts');
const base=new URL('../.codex-attachments/cache/sin-audit/',import.meta.url);mkdirSync(base,{recursive:true});
const root=new URL('../',import.meta.url),f=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/avatar-dyes.json.gz',root)))),looks=f.cases.map(c=>c.wearing),pairs=[];
let state=0x4b1d87c3;const next=()=>{state=(Math.imul(state,1664525)+1013904223)>>>0;return state/4294967296;};
for(let i=0;i<4096;i++)looks.push([...Float32Array.from({length:12},next)]);
const hashes=[];
for(const wearing of looks){let h=0;for(let i=0;i<12;i++){const x=h*12.9898+wearing[i]*78.233+i,y=Math.sin(x);pairs.push([x,y]);h=y*43758.5453%1;}hashes.push(h);}
for(let i=0;i<=20000;i++){const x=-104+i*(208/20000);pairs.push([x,Math.sin(x)]);}
for(let k=-66;k<=66;k++)for(const epsilon of[0,-Number.EPSILON,Number.EPSILON,-1e-12,1e-12]){const x=k*Math.PI/2+epsilon;if(Math.abs(x)<=104)pairs.push([x,Math.sin(x)]);}
const sin=Buffer.alloc(8+pairs.length*16);sin.write('SINA');sin.writeUInt32LE(pairs.length,4);pairs.forEach(([x,y],i)=>{sin.writeDoubleLE(x,8+i*16);sin.writeDoubleLE(y,16+i*16);});writeFileSync(new URL('sin.bin',base),sin);
const hash=Buffer.alloc(8+looks.length*56);hash.write('HASA');hash.writeUInt32LE(looks.length,4);looks.forEach((v,i)=>{v.forEach((x,j)=>hash.writeFloatLE(x,8+i*56+j*4));hash.writeDoubleLE(hashes[i],8+i*56+48);});writeFileSync(new URL('hash.bin',base),hash);
writeFileSync(new URL('environment.json',base),JSON.stringify({node:process.versions.node,v8:process.versions.v8,platform:process.platform,arch:process.arch,sin_pairs:pairs.length,wardrobe_hashes:looks.length},null,2));console.log(JSON.stringify({sin_pairs:pairs.length,hashes:looks.length}));
const catalogue=JSON.parse(readFileSync(new URL('rust/crates/sop-world/src/models/avatar/dyes.json',root))).catalogue,parts=[];
for(const c of catalogue){const b=Buffer.alloc(4+c.matching.length*24);b.writeUInt32LE(c.matching.length);c.matching.flat().forEach((v,i)=>b.writeDoubleLE(v,4+i*8));parts.push(b);}writeFileSync(new URL('matching.bin',base),Buffer.concat(parts));
const choices=Buffer.alloc(looks.length*62);looks.forEach((look,i)=>{look.forEach((v,j)=>choices.writeFloatLE(v,i*62+j*4));catalogue.forEach((c,j)=>choices.writeInt8(outfit(c.id,Float32Array.from(look)),i*62+48+j));});writeFileSync(new URL('choices.bin',base),choices);
