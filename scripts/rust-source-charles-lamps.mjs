// CPU-only original Source clipDecks exporter; no game/browser/GPU/network.
import fs from 'node:fs';
import path from 'node:path';import ts from 'typescript';import proj4 from 'proj4';import{difference}from'polyclip-ts';import{createHash}from'node:crypto';
const root=path.resolve(import.meta.dirname,'..'),read=p=>fs.readFileSync(path.join(root,p)),hash=b=>createHash('sha256').update(b).digest('hex');
const text=read('src/statues.ts').toString(),ast=ts.createSourceFile('statues.ts',text,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS),names=['placeBridge','bridgeLamp','clipDecks'];const bodies=names.map(name=>ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text===name).getText(ast));
const constants={};for(const file of ['src/ground.ts','src/bridgeArches.ts']){const raw=read(file).toString();for(const name of['PARAPET_W','ARCH_ORIGIN']){const m=raw.match(new RegExp('(?:export )?const '+name+'[^=\\n]*=\\s*(\\[[^\\]]+\\]|[0-9.]+)'));if(m)constants[name]=Function('return ('+m[1]+')')();}}
const code=ts.transpileModule(bodies.join('\n'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText,bridge=JSON.parse(read('src/charlesBridge.json')),exports={};
// Statue-only specs are deliberately not evaluated: none influences the lamp
// piers, guides, bounds or placement returned by this original Source function.
Function('exports','proj4','bridge','difference','SPECS','NO_BRIDGE','ARCH_ORIGIN','PARAPET_MID','LAMP_TO_PARAPET','UNDER_ARCHES',code)(exports,proj4,bridge,difference,{}, {statues:[],piers:[],parapets:[]},constants.ARCH_ORIGIN,constants.PARAPET_W/2,2.5,16);

const base='public/data/praha_now/',index=JSON.parse(read(base+'index.json')),b=exports.placeBridge(index.bbox_wgs84);if(b.piers.length!==30||b.parapets.length!==2)throw Error('actual complete Source Charles input required');
const result={format:1,scope:'Original Source clipDecks ordered boundary polygons only. Runtime must match actual map and exact input metadata; heights remain actual runtime grids.',source:Object.fromEntries(['src/statues.ts','src/charlesBridge.json','src/bridgeStone.ts'].map(p=>[p,hash(Buffer.from(read(p).toString().replaceAll('\r\n','\n')))])),bbox:index.bbox_wgs84,tiles:[]};
for(const id of [[52,64],[53,64],[54,64]]){const p=base+'tiles/'+id.join('_')+'.json',raw=read(p),t=JSON.parse(raw),ss=exports.clipDecks(t.structures,b.piers,t.box);result.tiles.push({id,input_hash:[...Buffer.from(hash(raw),'hex')],bounds:t.box,structures:ss.flatMap((s,i)=>s.kind==='bridge'?[{ordinal:i,level:s.level,polys:s.polys}]:[])});}
const bytes=Buffer.from(JSON.stringify(result)+'\n');if(bytes.length>32768)throw Error('canonical Charles topology cap');
const output='rust/assets/charles-lamp-boundaries-v1.json';if(process.argv[2]==='--write')fs.writeFileSync(output,bytes);else if(process.argv[2]==='--check'){if(!fs.readFileSync(output).equals(bytes))throw Error('canonical Charles output changed');}else throw Error('use --write or --check');
console.log(JSON.stringify({bytes:bytes.length,sha256:hash(bytes),tiles:result.tiles.map(t=>({id:t.id,points:t.structures.reduce((n,s)=>n+s.polys.flat().reduce((n,r)=>n+r.length,0),0)}))}));
