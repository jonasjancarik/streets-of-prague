// Actual Object.keys(d.roads) call from the treeInstances paint callback.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/map/vegetation.ts',root),'utf8');
const ast=ts.createSourceFile('vegetation.ts',source,ts.ScriptTarget.Latest,true);let expression;
function visit(n){if(ts.isCallExpression(n)&&n.getText(ast)==='Object.keys(d.roads)')expression=n.getText(ast);ts.forEachChild(n,visit);}visit(ast);
if(!expression)throw Error('source road enumeration moved');const keys=new Function('d','return '+expression);
const cases=[];
for(const raw of [
 '{"roads":{}}',
 '{"roads":{"b":[],"a":[],"10":[],"2":[],"01":[],"4294967294":[],"4294967295":[]}}',
 '{"roads":{"b":[],"1":[],"a":[],"b":[[]],"0":[],"a":[]}}',
 '{"roads":{"__proto__":[],"constructor":[],"toString":[],"":[],"-0":[],"00":[],"0":[],"+1":[]}}',
 '{"roads":{"a":[],"\\u0061":[],"č":[],"\\ud83d\\ude80":[],"\\u0000":[]}}'
])cases.push({name:`synthetic:${cases.length}`,raw,keys:keys(JSON.parse(raw))});
for(const area of ['ujezd','centrum','praha']){
 const dir=new URL(`public/data/${area}_now/`,root),index=JSON.parse(readFileSync(new URL('index.json',dir)));const groups=new Map();
 for(const key of index.tiles){const name=`${key[0]}_${key[1]}`,bytes=readFileSync(new URL(`tiles/${name}.json`,dir)),data=JSON.parse(bytes),names=keys(data),signature=JSON.stringify(names);
  if(!groups.has(signature))groups.set(signature,{name:`${area}:${name}`,raw:JSON.stringify({roads:Object.fromEntries(names.map(k=>[k,[]]))}),keys:names,built:index.built,metadata_sha256:createHash('sha256').update(bytes).digest('hex')});
 }
 cases.push(...groups.values());
}
const fixture={source:'Actual unmodified Object.keys(d.roads) call; real map road-name projections preserve original source enumeration; geometry is separately qualified',source_sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,cases};
const bytes=Buffer.from(JSON.stringify(fixture));if(bytes.length>1024*1024)throw Error('order fixture cap');
writeFileSync(new URL('rust/tests/fixtures/road-order.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,maximum_keys:Math.max(...cases.map(c=>c.keys.length)),decoded_bytes:bytes.length}));
