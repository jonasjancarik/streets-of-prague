// Run the same immutable survey inference as tiles.ts once per assembled TIN.
// Ship geometry and coefficients, never a second rasterized surface.
import './offline-city.mjs';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {gunzipSync} from 'node:zlib';
const {stairPortals}=await import('../src/map/stairPortal.ts');
const {TIN_FORMAT,decodeTin,buildTin,tinSampler}=await import('../src/tin.ts');
const {decodeHeights,pointLabels,terraceAt,flatTerraces,stepLineIndex,lineReach,heightSampler,decodeLevels}=await import('../src/terrain.ts');
const {steepGround,repairWallGaps,bankGrid,fitTerrain,portalRoads}=await import('../src/terrain-banks.ts');
const {jointAprons}=await import('../src/map/deckJoints.ts');
const {squareFlight}=await import('../src/map/stairFit.ts');
const {railFootprint}=await import('../src/map/railBed.ts');
const {clearLawnKerb}=await import('../src/map/lawnPavement.ts');

export function terrainPrinter(dir,index){
  const active=new Set(index.tin?.format===TIN_FORMAT?index.tin.tiles:[]);
  const ref=index.iprRef??180;
  const buffer=(key,kind)=>{
    const gz=kind==='tin'||index.gzip;
    const bytes=readFileSync(join(dir,'tiles',key+'.'+kind+'.bin'+(gz?'.gz':'')));
    const b=gz?gunzipSync(bytes):bytes;
    return b.buffer.slice(b.byteOffset,b.byteOffset+b.byteLength);
  };
  return (key,update)=>{
    if(!active.has(key)) return;
    let t=JSON.parse(readFileSync(join(dir,'tiles',key+'.json'),'utf8'));
    const {n,step,unit}=index.terrain;
    const bytes=buffer(key,'height');
    const lattice=heightSampler(decodeHeights(bytes,n,ref,unit),t.box,n,step,pointLabels(bytes,n),
      terraceAt(t.terraces),flatTerraces(t.terraces,ref),stepLineIndex(t.stepLines,ref,lineReach(step),unit));
    const structures=t.structures??[];
    const levels=structures.length?decodeLevels(buffer(key,'levels'),n,structures.length,ref):[];
    const original=levels.map(l=>l.slice());
    const ramps=structures.map(s=>JSON.stringify(s.ramps));
    const mesh=buildTin(decodeTin(buffer(key,'tin'),t.box));
    const {sample}=tinSampler(mesh,ref,lattice);
    const heights=mesh.height.slice();
    repairWallGaps(mesh,t,sample,ref);
    // tiles.ts fits the landing before terrain banks and deck joints.
    if (update) {
      const result=stairPortals(t,mesh,levels,sample,ref);
      t=result.tile;
      if (result.portals.length) update(t.structures,result.portals);
    }
    const grid=bankGrid(mesh);
    const fit=fitTerrain(mesh,t,sample,ref,grid,levels,lattice);
    const repairs=[],grids=[],decks=[],trees=[];
    for(let i=0;i<heights.length;i++) if(heights[i]!==mesh.height[i]) repairs.push([i,mesh.height[i]]);
    structures.forEach((s,i)=>{
      if(ramps[i]!==JSON.stringify(s.ramps)) decks.push([i,s.ramps??[]]);
      levels[i].forEach((z,k)=>{if(!Object.is(z,original[i][k])) grids.push([i,k,Number.isFinite(z)?z:null])});
    });
    if(fit.sections&&t.trees) clearLawnKerb(t,fit.sections).forEach((p,i)=>{
      if(p!==t.trees[i]) trees.push([i,p[0],p[1]]);
    });
    const roads=[...portalRoads(fit.portals),...jointAprons(fit.deckJoints??[],t.box,t.drive)];
    const flights=(fit.stairs??[]).map(f=>[f.index,squareFlight(f)]);
    mesh.fit=fit;
    const steep=steepGround(mesh,fit.grade);
    const runs=[],points=[],boxes=[];
    if(steep){
      const a=steep.cells;
      for(let i=0;i<a.length;){
        const from=i,value=a[i++];
        while(i<a.length&&a[i]===value)i++;
        if(value)runs.push([from,i,value]);
      }
    }
    for(const f of fit.stairs??[]) points.push([f.x,f.y],[f.x+f.dx*f.length,f.y+f.dy*f.length]);
    for(const run of fit.banks?.runs??[]) if(run[0].graded) for(const p of [run[0],run.at(-1)])points.push([p.x,p.y]);
    const box=(x,y,w,h=w)=>boxes.push([x-w,y-h,x+w,y+h]);
    for(const p of fit.landings??[]) if(p.shortSpan)box(p.x,p.y,Math.abs(p.dy)*p.half+3,Math.abs(p.dx)*p.half+3);
    for(const p of fit.deckJoints??[])box(p.x,p.y,Math.max(p.left,p.right)+5);
    const cuts=fit.sections?.filter(p=>p.underpass||p.shared);
    const surround=(xs,ys,r)=>boxes.push([Math.min(...xs)-r,Math.min(...ys)-r,Math.max(...xs)+r,Math.max(...ys)+r]);
    if(cuts?.length)surround(cuts.map(p=>p.x),cuts.map(p=>p.y),Math.max(...cuts.map(p=>Math.max(p.left,p.right)))+6);
    for(const p of fit.landings??[]) if(p.continuation)surround([p.x,p.x+p.dx*p.length],[p.y,p.y+p.dy*p.length],p.half+6);
    if(fit.flyover)box(fit.flyover.x,fit.flyover.y,33);
    return {repairs,grids,decks,roads,trees,flights,footprint:railFootprint(fit.railBed),fit:{...fit,runs,points,abutments:boxes}};

  };
}
