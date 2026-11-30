// Focused CPU comparison against the unchanged source geometry factory.
// No browser, renderer, game process, GPU, font or generated map data.
import {readFileSync, writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {surveyedStairGeometry} from '../src/map/stairs.ts';
const [input, output] = process.argv.slice(2);
const data = JSON.parse(readFileSync(input));
let query = 0;
const arrays = surveyedStairGeometry(data.flights, data.reference, (x,y) => {
  const q=data.queries[query++];
  assert(q,'source made an extra height query');
  assert.equal(x,q[0]);assert.equal(y,q[1]);
  return q[2];
});
assert.equal(query,data.queries.length,'source height call order/count changed');
const triples = a => Array.from({length:a.length/3},(_,i)=>[a[i*3],a[i*3+1],a[i*3+2]]);
const pack = a => ({position:triples(a.position),normal:triples(a.normal),index:[...a.index],track_coord:[...(a.trackCoord??[])]});
writeFileSync(output,JSON.stringify({body:pack(arrays.body),edges:pack(arrays.edges),source_sha256:createHash('sha256').update(readFileSync(new URL('../src/map/stairs.ts',import.meta.url))).digest('hex')}));
