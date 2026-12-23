// CPU-only original Source clipDecks exporter; no game/browser/GPU/network.
import fs from 'node:fs';
import assert from 'node:assert/strict';
import path from 'node:path';import ts from 'typescript';import proj4 from 'proj4';import{difference}from'polyclip-ts';import{createHash}from'node:crypto';
const root=path.resolve(import.meta.dirname,'..'),read=p=>fs.readFileSync(path.join(root,p)),hash=b=>createHash('sha256').update(b).digest('hex');
const text=read('src/statues.ts').toString(),ast=ts.createSourceFile('statues.ts',text,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS),names=['placeBridge','bridgeLamp','clipDecks'];const bodies=names.map(name=>ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text===name).getText(ast));
const constants={};for(const file of ['src/ground.ts','src/bridgeArches.ts']){const raw=read(file).toString();for(const name of['PARAPET_W','ARCH_ORIGIN']){const m=raw.match(new RegExp('(?:export )?const '+name+'[^=\\n]*=\\s*(\\[[^\\]]+\\]|[0-9.]+)'));if(m)constants[name]=Function('return ('+m[1]+')')();}}
const code=ts.transpileModule(bodies.join('\n'),{compilerOptions:{module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022}}).outputText,bridge=JSON.parse(read('src/charlesBridge.json')),exports={};
// Statue-only specs are deliberately not evaluated: none influences the lamp
// piers, guides, bounds or placement returned by this original Source function.
Function('exports','proj4','bridge','difference','SPECS','NO_BRIDGE','ARCH_ORIGIN','PARAPET_MID','LAMP_TO_PARAPET','UNDER_ARCHES',code)(exports,proj4,bridge,difference,{}, {statues:[],piers:[],parapets:[]},constants.ARCH_ORIGIN,constants.PARAPET_W/2,2.5,16);

const december=['--dec19','--dec23'].includes(process.argv[2])&&process.argv[2].slice(2);
const deployed=(december||process.argv[2]==='--beta')&&process.argv[3];
if(december)assert(deployed && process.argv.length===5,'use --dec19 or --dec23 PREPARED_MAP --write or --check');
const base=deployed?path.relative(root,path.resolve(deployed))+'/':'public/data/praha_now/',index=JSON.parse(read(base+'index.json')),b=exports.placeBridge(index.bbox_wgs84);if(b.piers.length!==30||b.parapets.length!==2)throw Error('actual complete Source Charles input required');
const result={format:1,scope:'Original Source clipDecks ordered boundary polygons only. Runtime must match actual map and exact input metadata; heights remain actual runtime grids.',source:Object.fromEntries(['src/statues.ts','src/charlesBridge.json','src/bridgeStone.ts'].map(p=>[p,hash(Buffer.from(read(p).toString().replaceAll('\r\n','\n')))])),bbox:index.bbox_wgs84,tiles:[]};
for(const id of [[52,64],[53,64],[54,64]]){const p=base+'tiles/'+id.join('_')+'.json',raw=read(p),t=JSON.parse(raw),ss=exports.clipDecks(t.structures,b.piers,t.box);result.tiles.push({id,input_hash:[...Buffer.from(hash(raw),'hex')],bounds:t.box,structures:ss.flatMap((s,i)=>s.kind==='bridge'?[{ordinal:i,level:s.level,polys:s.polys}]:[])});}
const bytes=Buffer.from(JSON.stringify(result)+'\n');if(bytes.length>32768)throw Error('canonical Charles topology cap');
if(december)assert.equal(hash(read(base+'index.json')),{dec19:'0e376a0c2d5b423c4cfd1daa77f8d04eebf9453732e680e4ddde3eda83d445d6',dec23:'5ff7fae27f584b4db2baf02e28e9c4b3002436625b2440937950666ee9f15be2'}[december]);
else if(deployed)assert.equal(hash(read(base+'index.json')),'7d60dff161b39a136dba0c2b55658bc5074439a69efb1267304ac9752829baa6');
const output=december?`rust/assets/charles-lamp-boundaries-${december}-2026.json`:deployed?'rust/assets/charles-lamp-boundaries-beta-1fc762a18d6a.json':'rust/assets/charles-lamp-boundaries-v1.json';
const [action,survey,...extra]=process.argv.slice(deployed?4:2);
assert(!extra.length&&['--write','--check'].includes(action),'use --write or --check [SURVEY_MAP]');
if(action==='--write'&&!survey)fs.writeFileSync(output,bytes);
else assert(fs.readFileSync(output).equals(bytes),'canonical Charles output changed');
if(survey){
  // Only share the canonical topology after running the original clipper on
  // the surveyed input and comparing every ordered boundary and source field.
  const data=p=>fs.readFileSync(path.resolve(survey,p));
  assert.deepEqual(data('index.json'),read(base+'index.json'));
  const staged=!!JSON.parse(data("tiles/52_64.json")).nativeSurveyInput;
  const arms=result.tiles.map(({id,structures})=>{
    const name='tiles/'+id.join('_')+'.json',raw=data(name),tile=JSON.parse(raw);
    assert(tile.utility?.length>0);
    const {utility,...rest}=tile;
    const original=read(base+name);
    if(staged){
      // A native survey changes parking, lanes and paint. Check the actual
      // deck clipper inputs as well as the original tile identity.
      assert.equal(tile.nativeSurveyInput,hash(original));
      const source=JSON.parse(original);
      for(const field of ['i','j','box','structures'])assert.deepEqual(tile[field],source[field]);
    }else assert.deepEqual(rest,JSON.parse(original));
    const clipped=exports.clipDecks(tile.structures,b.piers,tile.box);
    assert.deepEqual(clipped.flatMap((s,i)=>s.kind==='bridge'?[{ordinal:i,level:s.level,polys:s.polys}]:[]),structures);
    return '        ['+id.join(', ')+'] => Some(['+[...Buffer.from(hash(raw),'hex')].join(', ')+']),';
  });
  const pins=['// Generated by scripts/rust-source-charles-lamps.mjs from the full surveyed map.',
    'pub(super) fn input_hash(id: [i32; 2]) -> Option<[u8; 32]> {','    match id {',
    ...arms,'        _ => None,','    }','}',''].join('\n');
  const target='rust/crates/sop-world/src/street_lamps/rails/'+(staged?'staged':'survey')+'.rs';
  if(action==='--write'){fs.mkdirSync(path.dirname(target),{recursive:true});fs.writeFileSync(target,pins);}
  else assert.equal(read(target).toString().replaceAll('\r\n','\n'),pins);
}
console.log(JSON.stringify({bytes:bytes.length,sha256:hash(bytes),tiles:result.tiles.map(t=>({id:t.id,points:t.structures.reduce((n,s)=>n+s.polys.flat().reduce((n,r)=>n+r.length,0),0)}))}));
