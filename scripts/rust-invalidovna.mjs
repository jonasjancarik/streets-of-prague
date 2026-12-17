// The same polygon difference as tiles.ts, for both new assemblies and
// the pinned original tiles. Raw roads remain available on a refused model.
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { pathToFileURL } from 'node:url';
import { invalidovnaGarden } from '../src/map/invalidovna.ts';
const read = url => JSON.parse(readFileSync(url, 'utf8'));
const catalogue = read(new URL('../rust/assets/landmark-sites-e0af0444.json',import.meta.url));
const site = catalogue.placed.find(l=>l.name==='invalidovna');
export function gardenPrinter(index, json) {
  const applies = catalogue.tile===index.tile && JSON.stringify(catalogue.origin)===JSON.stringify(index.origin)
    && JSON.stringify(catalogue.bbox)===JSON.stringify(index.bbox_wgs84);
  return key => {
    if (!applies || !site.tiles.includes(key)) return;
    const t=json('tiles/'+key+'.json');
    const changed=invalidovnaGarden(t,site);
    if (JSON.stringify(t.roads.road)!==JSON.stringify(changed.roads.road)) return changed.roads.road;
  };
}
if (process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href) {
  const base=new URL('../public/data/praha_now/',import.meta.url);
  const print=gardenPrinter(read(new URL('index.json',base)),f=>read(new URL(f,base)));
  const records=[];
  for(const key of site.tiles){
    const road=print(key);
    if (!road) continue;
    const sha=createHash('sha256').update(readFileSync(new URL('tiles/'+key+'.json',base))).digest();
    records.push({key,sha:[...sha],road});
  }
  if(!records.length) throw Error('missing Invalidovna garden inputs');
  const output=new URL('../rust/assets/invalidovna-e0af0444.json',import.meta.url);
  const bytes=JSON.stringify(records)+'\n';
  if(process.argv.includes('--check')){
    if(readFileSync(output,'utf8')!==bytes) throw Error('stale Invalidovna road masks');
  } else writeFileSync(output,bytes);
  console.log(records.map(r=>[r.key,r.road.length]));
}
