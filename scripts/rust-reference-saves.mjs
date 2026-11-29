// Run actual save.ts upgrade/check/slot functions with deterministic storage.
// UI localization imports are omitted; none of their functions is invoked here.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/save.ts',root),'utf8');
const ast=ts.createSourceFile('save.ts',source,ts.ScriptTarget.Latest,true);
const body=ast.statements.filter(s=>!ts.isImportDeclaration(s)).map(s=>s.getText(ast)).join('\n');
const compiled=ts.transpileModule(body+'\nexport {check};',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const ref=await import(`data:text/javascript;base64,${Buffer.from(compiled).toString('base64')}`);
const base={v:2,area:'ujezd',at:1700000000000,lat:50.08,lon:14.42,heading:270,street:null,car:null,money:250,ticket:null,health:100,heat:0,clock:36000,weather:{kind:'clear',fixed:false},jobs:{done:{taxi:2},failed:1,earned:50},rep:{resident:3}};
const copy=v=>structuredClone(v),cases=[];
function raw(name,raw,area='ujezd'){
 let upgraded=null;try{upgraded=ref.upgrade(JSON.parse(raw));}catch{}
 const encoded=upgraded===null?null:JSON.stringify(upgraded),checked=ref.check(raw,area);
 cases.push({name,raw,area,accepted:upgraded!==null,expected_raw:encoded,how:checked.how});
}
function add(name,mutate=()=>{},area='ujezd'){const v=copy(base);mutate(v);raw(name,JSON.stringify(v),area);}
add('v2-minimal');add('other-area',()=>{},'praha');
add('unicode-paired-and-multilingual',s=>s.street='Národní · 東京 · 🚋');
add('v1-migration-replaces-progress',s=>{s.v=1;s.jobs={done:{taxi:99},failed:20,earned:500};s.rep={resident:90};});
add('v1-ignores-invalid-old-progress',s=>{s.v=1;s.jobs=false;s.rep=null;});
add('v1-no-progress',s=>{s.v=1;delete s.jobs;delete s.rep;});
add('future-version',s=>s.v=3);add('string-version',s=>s.v='2');
add('all-optional-fields',s=>{s.season=73.5;s.street='Národní';s.ticket={from:-20,minutes:90,extension:'kept'};s.car={type:'hatch',paint:'#fedcba',box:'courier',variant:'police',damage:-2,radio:105.2,broken:3,crush:[0,.2,.3,4,5,6],blows:[{x:1,z:2,dx:.1,dz:.3,depth:.7,r:2,y:1.4,dy:0,extension:17}],ram:true,extension:{future:true}};s.extension={array:[null,1,'české'],nested:{kept:true}};});
add('unvalidated-job-and-rep-values',s=>{s.jobs.done={taxi:'unknown',future:null,other:[1,2]};s.rep={resident:'unknown',future:{nested:1}};});
add('finite-values-not-clamped',s=>{s.money=-500;s.health=-3;s.heat=1e20;s.at=-7;s.season=-2000;s.jobs.failed=-2.5;s.jobs.earned=1e200;});
for(const field of Object.keys(base))add('missing-'+field,s=>delete s[field]);
for(const field of ['money','health','heat','at','lat','lon','heading','clock','season'])for(const value of [null,false,'3',[],{}])add(`${field}-wrong-${JSON.stringify(value)}`,s=>s[field]=value);
for(const [field,values] of Object.entries({lat:[-90,-89.999,89.999,90],lon:[-180.001,-180,180,180.001],heading:[-1,-0,0,359.999,360],clock:[-1,0,604799.999,604800]}))for(const value of values)add(`${field}-boundary-${value}`,s=>s[field]=value);
for(const kind of ['clear','cloudy','rain','storm','mist','snow','fog','RAIN',null])add('weather-'+kind,s=>s.weather.kind=kind);
add('weather-fixed-number',s=>s.weather.fixed=1);add('weather-array',s=>s.weather=[]);
for(const field of ['failed','earned','done'])add('jobs-missing-'+field,s=>delete s.jobs[field]);
add('jobs-done-array',s=>s.jobs.done=[]);add('rep-array',s=>s.rep=[]);
for(const ticket of [{from:1,minutes:0},{from:1,minutes:-1},{from:'1',minutes:90},{minutes:1},[],{},false])add('invalid-ticket-'+JSON.stringify(ticket),s=>s.ticket=ticket);
const car={type:'',paint:'',variant:null,damage:0};
add('car-empty-strings',s=>s.car=copy(car));
for(const field of ['type','paint','variant','damage'])add('car-missing-'+field,s=>{s.car=copy(car);delete s.car[field];});
for(const field of ['box','radio','broken','crush','blows','ram'])add('car-null-'+field,s=>s.car={...car,[field]:null});
for(const crush of [[],[0,1,2,3,4],[0,1,2,3,4,5,6],[0,1,2,3,4,'5']])add('bad-crush-'+JSON.stringify(crush),s=>s.car={...car,crush});
for(const blows of [[{}],[{x:0,z:0,dx:0,dz:0,depth:0,r:1,y:null}],[[]],false])add('bad-blows-'+JSON.stringify(blows),s=>s.car={...car,blows});
add('old-car-without-optionals',s=>s.car=copy(car));
raw('invalid-json','{');raw('null','null');raw('array','[]');raw('empty','');raw('duplicate-key-last-wins',JSON.stringify(base).replace('"health":100','"health":"invalid","health":100'));
raw('rounded-large-integer',JSON.stringify({...base,at:'LARGE',extension:'LARGE'}).replaceAll('"LARGE"','9007199254740993'));
raw('overflow-unknown-values',JSON.stringify({...base,extension:'OVERFLOW',jobs:{...base.jobs,done:{future:'OVERFLOW'}}}).replaceAll('"OVERFLOW"','1e400'));
raw('overflow-required-value',JSON.stringify({...base,money:'OVERFLOW'}).replace('"OVERFLOW"','1e400'));
for(const token of ['01e999','-01e999','-.1e999','1.e999','00e999','--1e999','1e','1e+','1e-','1e999.0','1e999-2','0x1e999','+1e999'])raw('invalid-number-'+token,JSON.stringify({...base,extension:'TOKEN'}).replace('"TOKEN"',token));
for(const token of ['1e999','-1e999','0.1e999','1.0e+999','1E-999','0e999','-0.0e999','1e000999','1e-000999'])raw('valid-number-'+token,JSON.stringify({...base,extension:'TOKEN'}).replace('"TOKEN"',token));
// JS can represent lone UTF-16 surrogates; keep the parser boundary explicit.
raw('lone-surrogate-string',JSON.stringify({...base,street:'\ud800'}));
raw('lone-low-surrogate-string',JSON.stringify({...base,street:'\udfff'}));
raw('unpaired-area-is-other-area',JSON.stringify({...base,area:'\ud800'}));
add('opaque-utf16-car-and-progression',s=>{s.car={type:'hatch',paint:'\ud800',variant:'\udfff',damage:0,metadata:{'\ud800':'\udfff','\ud801':'\ud800'}};s.jobs.done={'\ud800':{nested:'\udfff'}};s.rep={'\ud800':42};s.extension=['\ud800',{'\ud800':'\udfff','\ud801':'\ud800'}];});
raw('escaped-lat-last-wins',JSON.stringify(base).slice(0,-1)+',"\\u006c\\u0061\\u0074":50.11}');
raw('escaped-area-last-wins',JSON.stringify(base).slice(0,-1)+',"\\u0061rea":"praha"}');
raw('escaped-version-last-wins',JSON.stringify({...base,v:99}).slice(0,-1)+',"\\u0076":2}');
raw('opaque-utf16-duplicate-keys',JSON.stringify(base).slice(0,-1)+',"extension":{"\\ud800":1,"\\uD800":2,"\\ud801":3}}');
add('private-unicode-is-not-an-encoding-marker',s=>s.extension={'\u{f0000}':'\ud800','\ud800':'\u{f0000}'});
function storage(entries,{getFail=null,setFail=false,removeFail=false,lengthFail=false,keyFail=null}={}){
 const map=new Map(entries);return {map,get length(){if(lengthFail)throw Error('blocked');return map.size;},key(i){if(i===keyFail)throw Error('blocked');return [...map.keys()][i]??null;},getItem(k){if(k===getFail)throw Error('blocked');return map.get(k)??null;},setItem(k,v){if(setFail)throw Error('quota');map.set(k,v);},removeItem(k){if(removeFail)throw Error('blocked');map.delete(k);}};
}
const storageCases=[];
function storageCase(name,entries,faults={},ops=[]){
 const store=storage(entries,faults);Object.defineProperty(globalThis,'localStorage',{value:store,configurable:true});
 const results=[];for(const op of ops){let value;
  if(op.op==='read')value=ref.readSave(op.slot,op.area);
  if(op.op==='unreadable')value=ref.unreadable(op.slot,op.area);
  if(op.op==='list')value=ref.listSaves(op.area);
  if(op.op==='write')value=ref.writeSave(op.slot,op.data);
  if(op.op==='clear')value=ref.clearSave(op.slot);
  results.push({op,value});
 }
 storageCases.push({name,entries,faults,results,remaining:[...store.map]});
}
const entries=[['save:auto',JSON.stringify(base)],['settings','not a save'],['save:hand:old',JSON.stringify({...base,at:1})],['save:hand:broken','{}'],['save:hand:future',JSON.stringify({...base,v:9})],['save:hand:other',JSON.stringify({...base,area:'praha'})],['save:hand:new',JSON.stringify({...base,at:2})],['save:hand:negative',JSON.stringify({...base,at:-3})],['save:empty','']];
storageCase('listing-and-read-failures',entries,{},[{op:'list',area:'ujezd'},...['auto','hand:broken','hand:future','hand:other','empty','missing'].flatMap(slot=>[{op:'read',slot,area:'ujezd'},{op:'unreadable',slot,area:'ujezd'}])]);
storageCase('blocked-get',entries,{getFail:'save:auto'},[{op:'read',slot:'auto',area:'ujezd'},{op:'unreadable',slot:'auto',area:'ujezd'}]);
storageCase('quota-preserves-old-slot',entries,{setFail:true},[{op:'write',slot:'auto',data:{...base,money:1}}]);
storageCase('blocked-delete-preserves-slot',entries,{removeFail:true},[{op:'clear',slot:'hand:broken'}]);
storageCase('list-partial-get-error',entries,{getFail:'save:hand:future'},[{op:'list',area:'ujezd'}]);
storageCase('list-partial-key-error',entries,{keyFail:4},[{op:'list',area:'ujezd'}]);
storageCase('blocked-length',entries,{lengthFail:true},[{op:'list',area:'ujezd'}]);
storageCase('write-and-clear',[],{},[{op:'write',slot:'hand:1',data:base},{op:'read',slot:'hand:1',area:'ujezd'},{op:'clear',slot:'hand:1'},{op:'clear',slot:'missing'}]);
mkdirSync(new URL('rust/tests/fixtures/',root),{recursive:true});
writeFileSync(new URL('rust/tests/fixtures/saves.json',root),JSON.stringify({source:'actual src/save.ts with only UI imports removed; upgrade/check and deterministic localStorage calls',hash:createHash('sha256').update(source).digest('hex'),cases,storage_cases:storageCases})+'\n');
console.log(`Exported ${cases.length} save cases and ${storageCases.reduce((n,c)=>n+c.results.length,0)} storage operations`);
