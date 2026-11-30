// Actual Three-bundled Earcut; CPU only, no replacement triangulator.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {gzipSync,gunzipSync} from 'node:zlib';
import earcut from '../node_modules/three/src/extras/lib/earcut.js';
const root=new URL('../',import.meta.url),cases=[];
function add(name,rings){
 const data=rings.flat(),holes=[];let n=rings[0].length;
 for(const ring of rings.slice(1)){holes.push(n);n+=ring.length;}
 cases.push({name,data,holes,indices:earcut(data.flat(),holes,2)});
}
const square=(x,y,r)=>[[x-r,y-r],[x+r,y-r],[x+r,y+r],[x-r,y+r]];
for(const n of [3,4,7,16,32,79,80,81,128,257])for(const shift of [-34,0,1e5])for(const reverse of [false,true]){
 const ring=Array.from({length:n},(_,i)=>{const a=i/n*Math.PI*2,r=i%2?5:10;return [shift+Math.cos(a)*r,shift+Math.sin(a)*r];});
 if(reverse)ring.reverse();add(`star:${n}:${shift}:${reverse}`,[ring]);
}
for(const size of [1,2,3,5])for(const reversed of [false,true]){
 const rings=[square(0,0,20)];
 for(let x=0;x<size;x++)for(let y=0;y<size;y++)rings.push(square(-12+x*5,-12+y*5,.8));
 if(reversed)for(const ring of rings)ring.reverse();add(`grid-holes:${size}:${reversed}`,rings);
}
add('empty',[[]]);add('line',[[[0,0],[1,0],[2,0]]]);add('closed',[square(0,0,4).concat([[-4,-4]])]);
add('duplicate',[[[0,0],[3,0],[3,0],[3,3],[0,3]]]);
add('bowtie',[[[0,0],[3,3],[0,3],[3,0]]]);
add('touching-hole',[square(0,0,5),[[0,-5],[1,-4],[-1,-4]]]);
add('steiner',[square(0,0,5),[[0,0]]]);
add('equal-leftmost-holes',[square(0,0,10),[[0,0],[1,1],[1,-1]],[[0,0],[2,-1],[2,1]]]);
const path=new URL('node_modules/three/src/extras/lib/earcut.js',root);
const bytes=Buffer.from(JSON.stringify({source:'Actual Three187 bundled Earcut3.0.2; full ordered indices',source_sha256:createHash('sha256').update(readFileSync(path)).digest('hex'),node:process.versions.node,cases}));
if(bytes.length>4*1024*1024)throw Error('reference cap');
const dest=new URL('rust/tests/fixtures/ground-triangulation.json.gz',root);
if(process.argv.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(dest))))throw Error('ground triangulation source changed');}else writeFileSync(dest,gzipSync(bytes));
console.log(JSON.stringify({cases:cases.length,vertices:cases.reduce((n,c)=>n+c.data.length,0),indices:cases.reduce((n,c)=>n+c.indices.length,0),decoded_bytes:bytes.length}));
