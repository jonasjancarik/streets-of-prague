// Reference ground-level lattice samples; the MVP deliberately uses flat kerbs and no TIN.
import './offline-city.mjs';
import {readFileSync,writeFileSync,copyFileSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {decodeHeights,heightSampler} from '../src/terrain.ts';
const root=new URL('../',import.meta.url),map=new URL('public/data/ujezd_now/',root),out=new URL('rust/tests/fixtures/',root);
const index=JSON.parse(readFileSync(new URL('index.json',map)));const tiles=[];
for(const j of [1,2]){const name=`2_${j}`,meta=JSON.parse(readFileSync(new URL(`tiles/${name}.json`,map))),file=`${name}.height.bin.gz`,encoded=readFileSync(new URL(`tiles/${file}`,map));const b=gunzipSync(encoded),ab=b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength);const hm=decodeHeights(ab,index.terrain.n,index.iprRef??180,index.terrain.unit??.1);tiles.push({meta,sample:heightSampler(hm,meta.box,index.terrain.n,index.terrain.step)});copyFileSync(new URL(`tiles/${file}`,map),new URL(`ujezd/${file}`,out));writeFileSync(new URL(`ujezd/${name}.json`,out),JSON.stringify({i:2,j,box:meta.box}));}
const samples=[];for(const x of [-62,-1])for(const y of [-179,-96,-56.121,-56.12,-56.119,0,39]){const tile=tiles.find(t=>x>=t.meta.box[0]&&y>=t.meta.box[1]&&x<=t.meta.box[2]&&y<=t.meta.box[3]);samples.push([x,y,tile.sample(x,y)]);}
writeFileSync(new URL('ground.json',out),JSON.stringify({configuration:'Source heightSampler/decodeHeights, plain ground; flatkerbs, tin=off. No bridge/tunnel/terrace route.',built:index.built,tolerance_m:0.0005,reason:'Float32 source decode and source outer-grid clamp at n-1.001 versus double-precision native lattice with exact shared edge.',samples},null,2)+'\n');console.log(`Exported ${samples.length} reference heights including the shared tile boundary`);
