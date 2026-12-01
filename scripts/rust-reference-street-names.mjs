// Execute the actual Source class; no game, browser, renderer or network.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {StreetNames} from '../src/network.ts';
const root=new URL('../',import.meta.url);
const edge=(name,pts,hw='residential',id=name??'unnamed')=>({id,u:'a',v:'b',hw,width:2,name,pts});
const cases=[];
function add(name,edges,order,queries) {
  const index=new StreetNames(order.map(i=>edges[i]));
  cases.push({name,edges,order,queries:queries.map(([x,y,max_d])=>({x,y,max_d,expected:index.at(x,y,max_d)})),
    unique_edges:index.seen.size,segments:new Set([...index.map.values()].flat()).size,
    cell_entries:[...index.map.values()].reduce((n,a)=>n+a.length,0)});
}
add('rank-strict-max-and-first-tie',[
  edge('foot',[[-10,0],[10,0]],'footway'),edge('road',[[-10,4],[10,4]]),
  edge('later road',[[-10,4],[10,4]])],[0,1,2],[[0,0,4],[0,0,4.000001],[0,1,35],[0,-10,14],[0,-10,14.000001]]);
add('nine-cell-order-and-reference-identity',[
  edge('right',[[20,-5],[20,5]],'residential','same'),
  edge('left',[[-20,-5],[-20,5]],'residential','same'),
  edge('',[[0,0],[40,0]])],[0,0,1,2],[[0,0,35],[0,0,20],[0,0,20.000001],[20,0,35]]);
add('diagonal-negative-degenerate-sampled-cells',[
  edge('diagonal',[[-40.1,-40.1],[40.1,40.1]]),
  edge('steps',[[0,0],[0,0]],'steps'),edge(null,[[0,0],[1000,0]])],
  [0,1,2],[[-40,-40,35],[-20.01,-20,35],[0,0,0],[0,0,.001],[10,-10,14],[10,-10,35],[100,100,35]]);
const tilePath='public/data/ujezd_now/tiles/2_1.json';
const tile=JSON.parse(readFileSync(new URL(tilePath,root)));
const actual=[...(tile.drive??[]),...(tile.walk??[])];
add('actual-ujezd-drive-then-walk',actual,actual.map((_,i)=>i),[[2.7,-184,35],[-6,-158.8,35],[0,-160,35],[10,-200,35]]);
const hashes=Object.fromEntries(['src/network.ts',tilePath].map(p=>[p,createHash('sha256').update(readFileSync(new URL(p,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/street-names.json',root),JSON.stringify({source:'actual network.ts StreetNames constructor/at, including actual Ujezd tile drive then walk inputs; no game readiness or streaming claim',hashes,cases}));
console.log(`Exported ${cases.length} actual Source StreetNames cases / ${cases.reduce((n,c)=>n+c.queries.length,0)} queries.`);
