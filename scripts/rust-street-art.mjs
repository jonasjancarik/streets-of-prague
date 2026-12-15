// Offline street artwork coverage from the production drive and walk graphs.
// A real plate needs a shared node with another named edge and its mount is
// within 20 m of that endpoint (building_close/labels.rs). Include every
// possible district and borough there. Runtime chooses the actual wall,
// winner and caption as before. Extra generator inputs never add plates.
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {writeFileSync} from 'node:fs';
import {join, resolve} from 'node:path';
import proj4 from 'proj4';
import {bytes, inventory} from './rust-house-art.mjs';

export function junctions(data, index, digest) {
  const nodes = new Map(), tiles = new Set();
  assert(index.tiles.length > 0 && index.tiles.length <= 32768);
  for (const [i,j] of index.tiles) {
    const key = i + '_' + j;
    assert(Number.isSafeInteger(i) && Number.isSafeInteger(j) && !tiles.has(key));
    tiles.add(key);
    const raw = bytes(join(data, 'tiles', key + '.json'), 16 * 1024 * 1024);
    digest.update(raw);
    const t = JSON.parse(raw);
    assert(t.i === i && t.j === j);
    for (const rows of [t.drive,t.walk]) {
      assert(Array.isArray(rows) && rows.length <= 32768);
      for (const e of rows) {
        if (!e.name || e.bridge || e.tunnel || e.level || e.hw === 'steps') continue;
        assert(typeof e.name === 'string' && e.name.length <= 160 && e.pts.length >= 2);
        for (const [node,[x,y]] of [[e.u,e.pts[0]],[e.v,e.pts.at(-1)]]) {
          assert(typeof node === 'string' && node.length <= 160 && [x,y].every(Number.isFinite));
          let entry = nodes.get(node);
          if (!entry) {
            assert(nodes.size < 1000000);
            nodes.set(node,entry = {names:new Set(), points:new Map()});
          }
          entry.names.add(e.name);
          entry.points.set(x + ',' + y,[x,y]);
          assert(entry.names.size <= 128 && entry.points.size <= 128);
        }
      }
    }
  }
  return [...nodes.values()].filter(e => e.names.size > 1);
}

// Include a zone if the centre is inside it or any edge could meet the
// enclosing square. An intersecting boundary also admits the no-borough case.
export function zone({box:[a,b,c,d],rings}, x,y,r) {
  if (x+r<a || x-r>c || y+r<b || y-r>d) return 0;
  let odd = false;
  for (const ring of rings) {
    for (let i=0,j=ring.length-2; i<ring.length; j=i,i+=2) {
      const u=ring[j], v=ring[j+1], dx=ring[i]-u, dy=ring[i+1]-v;
      const t=Math.max(0,Math.min(1,((x-u)*dx+(y-v)*dy)/(dx*dx+dy*dy || 1)));
      if ((x-u-t*dx)**2 + (y-v-t*dy)**2 <= 2*r*r) return 2;
      if ((ring[i+1]>y)!==(v>y) && x<u+(y-v)/dy*dx) odd=!odd;
    }
  }
  return Number(odd);
}

export function captions(data,index,entries,digest) {
  const [w,s,e,n]=index.bbox_wgs84;
  assert(w>14 && e<15 && s>49 && n<51 && w<e && s<n);
  const projection=proj4(`+proj=tmerc +lat_0=${(s+n)/2} +lon_0=${(w+e)/2} +ellps=WGS84 +units=m`);
  const raw=bytes(join(data,'districts.json'),1024*1024);
  const areas=bytes(join(import.meta.dirname,'../rust/assets/frontage-boroughs-v1.json'),1024*1024);
  digest.update(raw).update(areas);
  const {districts}=JSON.parse(raw), boroughs=JSON.parse(areas);
  for (const rows of [districts,boroughs]) {
    assert(rows.length && rows.length<=1024);
    let count=0;
    for(const row of rows) {
      assert(row.box.length===4 && row.box.every(Number.isFinite));
      for(const ring of row.rings) {
        count+=ring.length;
        assert(ring.length>=6 && ring.length%2===0 && ring.every(Number.isFinite) && count<=200000);
      }
    }
  }
  const labels=new Set();
  for(const entry of entries) for(const [x,y] of entry.points.values()) {
    const near=districts.filter(d=>d.name && zone(d,x,y,20.01));
    if(!near.length) continue;
    const [lon,lat]=projection.inverse([x,y]);
    // 0.00031 degrees exceeds 20 m in both axes across Prague.
    assert(lon>14 && lon<15 && lat>49 && lat<51);
    const numbers=[];
    let inside=false;
    for(const [i,row] of boroughs.entries()) {
      const z=zone(row,lon,lat,0.00031);
      if(z) numbers.push(i+1);
      if(z===1) {inside=true;break;}
    }
    if(!inside) numbers.push(0);
    for(const name of entry.names) for(const d of near) for(const number of numbers) {
      const text=(name+'\n'+d.name+(number?' – Praha '+number:'')).toUpperCase();
      assert(text.length<=160 && text.split('\n').length===2);
      labels.add(text);
      assert(labels.size<=32768);
    }
  }
  return labels;
}

export function streetInventory(data) {
  const report=inventory(data);
  const index=JSON.parse(bytes(join(data,'index.json'),32*1024*1024));
  const digest=createHash('sha256');
  const entries=junctions(data,index,digest);
  const tile_inputs_sha256=digest.copy().digest('hex');
  const all=captions(data,index,entries,digest);
  const possible=all.size;
  if(report.installed_artworks) {
    const bank=JSON.parse(bytes(join(data,'native-frontage-art','index.json'),16*1024*1024));
    assert.equal(bank.artworks.length,report.installed_artworks);
    for(const a of bank.artworks) if(a.role==='street') all.delete(a.text);
  }
  assert(report.installed_artworks+report.requests.length+all.size<=32768,'offline artwork inventory bound');
  return {version:2,source_index_sha256:report.source_index_sha256,tile_inputs_sha256,
    street_inputs_sha256:digest.digest('hex'),tiles:index.tiles.length,junctions:entries.length,
    possible_street_texts:possible,installed_artworks:report.installed_artworks,
    requests:[...all].sort().map(text=>({role:'street',text}))};
}

// Feed each file to rust-generate-frontage-art.ps1 in sequence.
// Preserve its per-invocation input count and byte limits.
if(process.argv[1] && resolve(process.argv[1])===import.meta.filename) {
  const [,,data,prefix]=process.argv;
  assert(data && process.argv.length<=4,'DATA [new requests file prefix]');
  const {requests,...stats}=streetInventory(data);
  console.log(JSON.stringify({...stats,missing_street_texts:requests.length}));
  if(prefix) {
    for(let i=0;i<requests.length;i+=3750) {
      const json=JSON.stringify({...stats,requests:requests.slice(i,i+3750)});
      assert(Buffer.byteLength(json)<=2*1024*1024);
      writeFileSync(prefix+'-'+i/3750+'.json',json,{flag:'wx'});
    }
  } else if(requests.length) process.exitCode=1;
}
