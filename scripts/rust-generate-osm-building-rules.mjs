// Static Source constants only: no prepared geometry or reference corpus.
import{readFileSync,writeFileSync}from'node:fs';import{createHash}from'node:crypto';
const root=new URL('../',import.meta.url),read=p=>readFileSync(new URL(p,root),'utf8').replaceAll('\r\n','\n'),facade=read('src/facades.ts'),rules=read('src/map/roofRules.ts'),roof=read('src/map/roofPalette.ts'),details=read('src/map/roofDetails.ts');
function array(text,name){const m=text.match(new RegExp('(?:export )?const '+name+'(?:[^=;]*?)=\\s*(?:new Set\\()?\\[([^\\]]*)\\]'));if(!m)throw Error('Missing Source constant '+name);return [...m[1].matchAll(/['"]([^'"]+)['"]/g)].map(m=>m[1]);}
let out='// Generated from original Source declarations. No geometry snapshot.\n';for(const path of['src/facades.ts','src/map/roofRules.ts','src/map/roofPalette.ts','src/map/buildings.ts','src/map/skeleton.ts','src/map/roofDetails.ts'])out+='// '+path+' sha256 '+createHash('sha256').update(read(path)).digest('hex')+'\n';
const plaster=['CREAM','OCHRE','OCHRE','SAND','SAND','GREY','WHITE','PASTEL'].flatMap(n=>array(facade,n));
for(const[name,values]of[['PLASTER',plaster],['ROOF_TILES',array(roof,'ROOF_TILES')],...['BROWN','GREY','ANTHRACITE','SHEET','GRAVEL','BITUMEN','MEMBRANE'].map(n=>[n,array(rules,n)])])out+='pub(super) const '+name+':&[u32]=&['+values.map(s=>'0x'+s.slice(1)).join(',')+'];\n';
for(const name of['FLAT_KINDS','HOUSES','SHEDS'])out+='const '+name+':&[&str]=&'+JSON.stringify(array(rules,name))+';\n';
for(const name of['LIFT_WALL','LIFT_TOP','METAL','PANEL','UNIT_TOP','STUB','SLAB'])out+='pub(super) const DETAIL_'+name+':&[u32]=&['+array(details,name).map(s=>'0x'+s.slice(1)).join(',')+'];\n';
for(const name of['SOLAR_BIG','SOLAR_MID','HALLS'])out+='pub(super) const '+name+':&[&str]=&'+JSON.stringify(array(details,name))+';\n';
const target=new URL('rust/crates/sop-world/src/osm_buildings/rules_data.rs',root);if(process.argv.includes('--check')){if(readFileSync(target,'utf8').replaceAll('\r\n','\n')!==out)throw Error('Source OSM rule declarations changed');}else writeFileSync(target,out);console.log(JSON.stringify({plaster:plaster.length,bytes:Buffer.byteLength(out)}));
