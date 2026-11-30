import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {conformTerrainEdges} from '../src/terrain-edges.ts';
const root=new URL('../',import.meta.url),scalar=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':Object.is(v,-0)?'-zero':v;
const cases=[];
function add(name,pos,idx,extra,side,box,spacing){
 const input={pos:pos.map(p=>p.map(scalar)),idx:[...idx],extra:extra?.map(scalar)??null,side:side?[...side]:null,box,spacing};
 const out=conformTerrainEdges(pos.flat(),[...idx],extra?[...extra]:null,side?[...side]:null,box,spacing);
 cases.push({name,input,pos:Array.from({length:out.pos.length/3},(_,i)=>out.pos.slice(i*3,i*3+3).map(scalar)),idx:out.idx,extra:out.extra?.map(scalar)??null,side:out.side});
}
for(const [name,box]of [['origin',[0,0,8,8]],['fractional',[-1.125,-2.75,5.33,7.125]],['large',[123456.789,234567.123,123706.789,234817.123]],['collapsed',[123456,234567,123456.001,234567.002]]])for(const spacing of [.5,2,4])for(const attrs of [false,true]){
 const[x0,y0,x1,y1]=box,p=[[x0,7,-y0],[x1,8,-y0],[x1,9,-y1],[x0,10,-y1]];
 add(`${name}:${spacing}:${attrs}`,p,[0,1,2,2,3,0,2,1,0],attrs?[-0,.3,.7,1]:null,attrs?[0,1,2,255]:null,box,spacing);
 add(`inset:${name}:${spacing}:${attrs}`,p.map(([x,y,z])=>[x+1e-9,y,z-1e-9]),[0,1,2,2,3,0],attrs?[0,Infinity,-Infinity,NaN]:null,attrs?[2,1,1,0]:null,box,spacing);
}
add('outside-clipped-edge',[[0,0,2],[0,0,-10],[6,0,-3]],[0,1,2,1,0,2],[0,.5,1],[0,2,1],[0,0,8,8],2);
add('empty',[],[],[],[],[0,0,8,8],2);
add('collinear',[[0,3,-0],[0,5,-8],[0,7,-4]],[0,1,2],[-0,-0,-0],[1,2,255],[0,0,8,8],2);
let seed=0x913ff;const rnd=()=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296;};
for(let i=0;i<32;i++){const y0=rnd()*4-2,y1=6+rnd()*4,p=[[0,0,-y0],[0,0,-y1],[2+rnd()*5,0,-rnd()*8]];add(`seeded:${i}`,p,i%2?[0,1,2]:[1,0,2],[rnd(),rnd(),rnd()],[0,1,2],[0,0,8,8],[.5,2,4][i%3]);}
const bytes=Buffer.from(JSON.stringify({source:'Actual terrain-edges.ts conformTerrainEdges, complete source arrays and order',sha256:createHash('sha256').update(readFileSync(new URL('src/terrain-edges.ts',root))).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>64*1024*1024)throw Error('edge conformity fixture cap');const destination=new URL('rust/tests/fixtures/edge-conform.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(destination))))throw Error('source edge conformity changed');}else writeFileSync(destination,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,vertices:cases.reduce((n,c)=>n+c.pos.length,0),indices:cases.reduce((n,c)=>n+c.idx.length,0),decoded_bytes:bytes.length}));
