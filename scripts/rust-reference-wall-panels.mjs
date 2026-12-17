// Reuse the original survey and edge inputs so only the panel producer changes.
import './offline-city.mjs';
import {readFileSync,writeFileSync} from 'node:fs';
import {gunzipSync,gzipSync} from 'node:zlib';
import {parapetArrays} from '../src/stepEdges.ts';
import {wallArrays} from '../src/map/buildings.ts';
const base=new URL('../rust/tests/fixtures/',import.meta.url);
const {cases,garden_walls}=JSON.parse(gunzipSync(readFileSync(new URL('steps-e0af0444.json.gz',base))));
const flat=a=>[...a.position].flatMap((_,i)=>i%3?[]:[...a.position.slice(i,i+3),...a.normal.slice(i,i+3),...a.uv.slice(i/3*2,i/3*2+2)]);
const parapets=cases.map(c=>flat(parapetArrays(c.edges)));
const gardens=garden_walls.map(({walls})=>flat(wallArrays({walls},(x,y)=>(x<0?3:8)+.02*x+.01*y+.003*x*x)));
writeFileSync(new URL('wall-panels-cuts-e0af0444.json.gz',base),gzipSync(JSON.stringify({parapets,gardens})));
console.log('Panel vertices',...([...parapets,...gardens].map(a=>a.length/8)));
