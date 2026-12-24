// Run on a new native-stage copy before preparing passages. Keep the survey
// originals intact and change the matching IPR and level packets together.
import './offline-city.mjs';
import {readFileSync, writeFileSync, existsSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {gunzipSync,gzipSync} from 'node:zlib';
import {openPlatforms,stationAt,isShed} from '../src/map/stationSheds.ts';
import {enclosedWalkways} from '../src/map/enclosedWalkway.ts';
import {heightSampler,decodeHeights,decodeLevels,pointLabels,terraceAt,flatTerraces,stepLineIndex,lineReach} from '../src/terrain.ts';
import {terrainPrinter} from './rust-terrain-fit.mjs';
const root=resolve(process.argv[2]);
const marker=JSON.parse(readFileSync(root+'.native-survey-input'));
const index=JSON.parse(readFileSync(join(root,'index.json')));
if(!['2026-12-19T13:53:33Z','2026-12-23T14:47:00Z'].includes(index.built)||root===resolve(marker.root)) throw Error('Expected separate staged December map');
const {n,step,unit}=index.terrain,ref=index.iprRef;
const terrain=terrainPrinter(root,index);
let lifts=0,portals=0,opened=0;
for(const [i,j] of index.tiles) {
  const key=i+'_'+j,base=join(root,'tiles',key);
  const bytes=readFileSync(base+'.json');
  const {platforms}=stationAt(index.area,index.origin,index.tile,key);
  if(!platforms&&!bytes.includes('"structures":[')) continue;
  let t=JSON.parse(bytes),changed=false;
  if(t.nativeDecember19) throw Error('Already prepared '+key);
  if(platforms) {
    if(t.solid&&platforms.sheds) t.solid=openPlatforms(t.solid,platforms);
    for(const b of t.buildings) if(isShed(b.id)) b.minh=Math.max(3,b.minh??0);
    changed=true;
    opened++;
  }
  const packed=name=>base+'.'+name+'.bin.gz';
  const unpack=name=>new Uint8Array(gunzipSync(readFileSync(packed(name)))).buffer;
  const structures=t.structures??[];
  let fit=false;
  if(structures.length&&structures.some(s=>s.kind==='bridge'&&s.polys.length===1&&s.polys[0][0]?.length===4)&&existsSync(packed('ipr'))) {
    const ipr=unpack('ipr'), levels=unpack('levels'), h=unpack('height');
    const sample=heightSampler(decodeHeights(h,n,ref,unit),t.box,n,step,pointLabels(h,n),
      terraceAt(t.terraces),flatTerraces(t.terraces,ref),stepLineIndex(t.stepLines,ref,lineReach(step),unit));
    const result=enclosedWalkways(t,decodeLevels(levels,n,structures.length,ref),ipr,sample);
    if(result.lifts.length) {
      const pos=new Int16Array(ipr,8,new DataView(ipr).getUint32(0,true)*9);
      for(const lift of result.lifts) for(const v of lift.feet) pos[v]=lift.height;
      const kept=result.tile.structures.map(s=>structures.indexOf(s));
      writeFileSync(packed('ipr'),gzipSync(new Uint8Array(ipr)));
      const size=n*n*2;
      writeFileSync(packed('levels'),gzipSync(Buffer.concat(kept.map(k=>Buffer.from(levels,k*size,size)))));
      lifts+=result.lifts.length;
      t=result.tile; changed=fit=true;
      writeFileSync(base+'.json',JSON.stringify(t));
    }
  }
  if(fit||t.walk?.some(e=>e.tunnel&&e.hw==='steps'&&e.level)) {
    const native=terrain(key,(structures,stairs)=>{
      portals+=stairs.length;
      t.structures=structures; fit=changed=true;
    });
    if(fit&&native) t.nativeTerrain=native;
  }
  if(changed) {
    t.nativeDecember19=true;
    writeFileSync(base+'.json',JSON.stringify(t));
  }
}
console.log({opened,lifts,portals});
