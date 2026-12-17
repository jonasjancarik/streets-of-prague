// Extract the pinned placement records through the same module as tiles.ts.
// No browser or user save is loaded. Source's projection and tile ownership
// are evaluated against the installed Prague index, verified at native load.
import {writeFileSync} from 'node:fs';
import './offline-city.mjs';
import {readFileSync,existsSync} from 'node:fs';
import {registerHooks} from 'node:module';
import ts from 'typescript';
const text=readFileSync('src/customLandmark.ts','utf8');
const read=f=>JSON.parse(readFileSync(f,'utf8'));
const index=read('public/data/praha_now/index.json');
const survey=read('public/data/praha_now/landmarks.json');
registerHooks({load(url,c,next){
 if(!url.endsWith('customLandmark.ts?placements'))return next(url,c);
 const source=text.split('\n').filter(l=>l.startsWith('import ')&&(/\.json|proj4|onPolygons|roadSurfaces/.test(l))).join('\n')+'\n'+text.slice(text.indexOf('const models ='),text.indexOf('export function customLandmark'))+'\nexport { placement,models, placedSites, portals,customFloors };';
 return {shortCircuit:true,format:'module',source:ts.transpileModule(source,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText};
}});
const {placement,ambrozovaGarden,rangherkaGarden,libenEntranceGarden,models,placedSites,portals,customFloors,withCastleLandmarks}=await import('../src/customLandmark.ts?placements');
const all=withCastleLandmarks(survey,index);
const placed=withCastleLandmarks([],index);
const glass=readFileSync('src/landmarkGlass.ts','utf8');
const kinds=readFileSync('src/reflections.ts','utf8').match(/export const KINDS = (\[.*?\])/)[1];
const classification=glass.slice(glass.indexOf('const modern'),glass.indexOf('// Existing models'));
const {modern,streets,KINDS}=await import('data:text/javascript,'+encodeURIComponent(ts.transpileModule(classification+'\nexport {modern,streets};export const KINDS='+kinds+';', {compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText));
const legacy=read('assets/landmark-glass.json');
function glassData(file) {
 const name=file.split('/').pop().slice(0,-4),raw=readFileSync(existsSync('public/e0af0444/'+file)?'public/e0af0444/'+file:'public/'+file);
 const data=JSON.parse(raw.toString('utf8',20,20+raw.readUInt32LE(12))).nodes[0].extras??{};
 const panes=data.glassPanes??(data.glassUV?[data.glassUV.map(v=>Math.round(v*65535))]:legacy[name]);
 if(!panes?.length)return {};
 const street=Math.max(0,KINDS.findIndex(k=>streets[k]?.includes(name)));
 return {glass:{panes,street,strength:data.glassUV?100:modern.has(name)?56:14}};
}
const {walkwaySurface}=await import('../src/roadSurfaces.ts');
function adjustments(name,model){
 const site=all.find(p=>p.name===name);
 if(!site)return {};
 const {x,y,turn}=placement(model,index),c=Math.cos(turn),s=Math.sin(turn);
 const point=([u,v])=>[x+c*u-s*v,y+s*u+c*v];
 let garden;
 const empty={box:[-1e6,-1e6,1e6,1e6],areas:{},trees:[],shrubs:[],buildings:[]};
 if(name==='ambrozova')garden=ambrozovaGarden(empty,index);
 if(name==='rangherka')garden=rangherkaGarden(empty,index);
 if(name==='libensky-zamek')garden=libenEntranceGarden(empty,index);
 const grades=[];
 if(name==='muzeum'){
  const file=model.file,raw=readFileSync(existsSync('public/e0af0444/'+file)?'public/e0af0444/'+file:'public/'+file);
  const data=JSON.parse(raw.toString('utf8',20,20+raw.readUInt32LE(12))).nodes[0].extras;
  for(const [i,{edge,grade}] of data.underSteps.entries())
   grades.push(walkwaySurface(edge.map(point),grade.map(([u,h])=>[u,h+model.elevation]),file+'-'+i,true));
 }
 if(site.stairGround)grades.push(site.stairGround);
 return {garden,grades,cityWall:site.cityWall,seed:name==='barrandovske-terasy'?point([-29,-55]):undefined};
}
const roster=[...models].map(([name,{file,origin,axis,elevation,tube}])=>{
  if(!existsSync('public/'+file))throw Error(file);
  return {name,file,origin,axis,elevation,tube,floor:customFloors.has(name),...glassData(file),...adjustments(name,models.get(name))};
});
const out=JSON.stringify({bbox:index.bbox_wgs84,origin:index.origin,tile:index.tile,models:roster,placed})+'\n';
const path='rust/assets/landmark-sites-e0af0444.json';
if(process.argv.includes('--check')){
  if(readFileSync(path,'utf8').replaceAll('\r\n','\n')!==out)throw Error('Landmark catalogue is stale');
}else writeFileSync(path,out);
console.log({models:roster.length,sites:all.length,additional:all.length-survey.length,shared:all.filter(s=>s.tiles.length>1).length,bytes:Buffer.byteLength(out)});