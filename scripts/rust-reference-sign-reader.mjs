// Actual loadTrafficSigns/readDirections CPU oracle. No renderer or network.
import {readFileSync, writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hashes={};
function selected(path,functions,variables=[]){const text=readFileSync(new URL(path,root),'utf8');hashes[path]=createHash('sha256').update(text).digest('hex');const a=ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);return a.statements.filter(n=>ts.isFunctionDeclaration(n)&&functions.includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>variables.includes(d.name.getText(a)))).map(n=>n.getText(a)).join('\n').replaceAll('export ','');}
const program=selected('src/map/signs.ts',['loadTrafficSigns'],['atlasCols','SPARE_CELLS'])+selected('src/map/directions.ts',['readDirections']);
const api=new Function(ts.transpileModule(program,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText+';return {loadTrafficSigns};')();
const units=s=>Array.from({length:s.length},(_,i)=>s.charCodeAt(i));
const number=n=>Object.is(n,-0)?'-0':Number.isNaN(n)?'nan':n===Infinity?'inf':n===-Infinity?'-inf':n;
const colour=c=>{let depth=0;while(Array.isArray(c)){if(c.length!==1)throw Error('unexpected accepted colour');depth++;c=c[0];}return {depth,name:c};};
const branch=b=>({turn:number(b.turn),places:b.places.map(units),refs:b.refs.map(units),symbol:units(b.symbol),colour:colour(b.colour)});
function output(a){if(!a)return null;return {names:a.names.map(units),cols:a.cols,point_bits:Array.from(new Uint32Array(a.points.buffer)),turns:Array.from(a.turns,([key,rows])=>({key:units(key),rows:rows.map(([angle,text])=>({angle:number(angle),text:units(text)}))})),directions:a.directions.map(d=>({x:number(d.x),y:number(d.y),angle:number(d.angle),kind:d.kind,branches:d.branches.map(branch),gantry:d.gantry?{lanes:number(d.gantry.lanes),half:number(d.gantry.half),panels:d.gantry.panels.map(p=>({first:number(p.first),last:number(p.last),places:p.places.map(units),refs:p.refs.map(units),symbol:units(p.symbol),colour:colour(p.colour),turns:p.turns.map(units)}))}:null}))};}
const cases=[];
async function add(name,bytes){bytes=Buffer.isBuffer(bytes)?bytes:Buffer.from(bytes);const result=await api.loadTrafficSigns('fixture',3000,async()=>new Response(bytes));cases.push({name,bytes:bytes.toString('base64'),sha256:createHash('sha256').update(bytes).digest('hex'),expected:output(result)});}
for(const area of ['ujezd','centrum','praha'])await add('asset:'+area,readFileSync(new URL(`public/data/${area}_now/traffic-signs.json`,root)));
const json=(name,value)=>add(name,JSON.stringify(value));
for(const v of [null,true,3,'abc',[],{}, {signs:[]},{signs:[],points:null},{signs:{},points:[]}])await json('schema:'+JSON.stringify(v),v);
for(const text of ['', '{', '{"signs":[],"points":[],}', '{"signs":[],"points":[],"x":"\u0000"}'])await add('invalid:'+text,text);
await add('duplicate-keys','{"signs":["no entry"],"signs":["stop"],"points":[[1,2,0]],"turns":[["n",0,"a"],["m",90,"b"],["n",180,"c"]]}');
await add('surrogates-overflow','{"signs":["\ud800","\udfff",1e400,-1e400,-0],"points":[[1,2,0,1e400],[1e400,2,0],[1e38,1e39,2,-1e400]],"turns":[["\ud800",1e400,"\udfff"]],"directions":[[1,2,1e400,"plates",[[1e400,"\ud800; A","\udfff",null,["green"]]]]]}');
await add('bom',Buffer.concat([Buffer.from([0xef,0xbb,0xbf]),Buffer.from('{"signs":["stop"],"points":[[1,2,0]]}')]));
await add('invalid-utf8',Buffer.concat([Buffer.from('{"signs":["'),Buffer.from([0xed,0xa0,0x80,0xc0,0xaf,0xff]),Buffer.from('"],"points":[]}')]));
const values=[null,false,true,0,-0,1,-1,1e-7,1e-6,1e20,1e21,1e23,1000000000000000128,'',' ','0','00','1','-0','length','toString','constructor','__proto__','map','at','findLast','toReversed','with','__defineGetter__',[],[0],[[0]],['0'],[null],{}, {toString:0},{valueOf:0}];
for(let i=0;i<values.length;i++)await json('point-coercion:'+i,{signs:['stop','no entry'],points:[[1,2,values[i],values[i]]],turns:[[values[i],values[i],'lanes']]});
await json('name-coercions',{signs:values.filter(v=>!(v&&typeof v==='object'&&!Array.isArray(v)&&'toString'in v)),points:[]});
await json('object-and-array-names',{signs:[{}, {valueOf:0},[],[null],['A',null,['B']],{'__proto__':'not prototype'}],points:[]});
for(const value of ['Infinity','+Infinity','-Infinity','1e400','-1e-400','-0','+0','.5','+1.','1e','infinity','0x20000000000001','0x20000000000003','0o17','0b10101','0b2','\ufeff 0x10 \u3000','\u0085'])await json('number-string:'+JSON.stringify(value),{signs:['stop'],points:[[0,0,0,value]],turns:[['node',value,'left']],directions:[[0,0,value,'plates',[[value,value,value,value,'green']]]]});
await json('throw-sign-before-coordinate-check',{signs:['stop'],points:[['not finite',0,{toString:null},0]]});
await json('throw-turn-key',{signs:[],points:[],turns:[[{toString:3},0,'a']]});
await json('throw-name',{signs:[{toString:false}],points:[]});
await json('throw-direction-colour',{signs:[],points:[],directions:[[0,0,0,'plates',[[0,'A','','',{toString:4}]]]]});
for(const key of new Set([...Object.getOwnPropertyNames(Array.prototype),...Object.getOwnPropertyNames(Object.prototype),'missingProperty','01','1.0','-0','4294967295']))await json('array-property:'+key,{signs:['stop','no entry'],points:[[0,0,key,0]]});
await json('fractional-source-gantry',{signs:[],points:[],directions:[[0,0,0,'gantry',[[0.5,1.5,'A','','','blue','left']],2.5,null,4]]});
await json('nested-colours',{signs:[],points:[],directions:[[0,0,0,'plates',[[0,'A','','',[[['green']]]],[0,'B','','',[]],[0,'C','','',{}]]]]});
const spaces='\u0009\u000b\u000c\u0020\u00a0\u1680\u2000\u200a\u2028\u2029\u202f\u205f\u3000\ufeff';
await json('direction-fields',{signs:[],points:[],directions:[null,{},[],[1,2,0,'wrong',[]],[1,2,0,'plates',[]],[1,2,null,'plates',[[null,spaces+'A'+spaces+'; ;B',' R1 ;R2 ',' icon ;x',['green']],[false,['C'],17,{},null],{},[]]],[3,4,'90','board',[[true,null,null,null,'brown']]],[5,6,[],'gantry',[[0,1,'X','','','white','left||right'],[-1,0],[2,2],[0,0,'','','',['blue']]],'2',null,'4']]} );
for(const v of values)await json('direction-number:'+JSON.stringify(v),{signs:[],points:[],directions:[[0,0,v,'plates',[[v,v,v,v,'blue']]],[0,0,0,'gantry',[[v,v,'A','','','blue','']],v,null,v]]});
// Deterministic finite binary64 bit patterns, exercising actual String(number)
// across shortest-decimal ties, integer rounding and exponent thresholds.
let bits=0x706172697479n;const numbers=[Number.MIN_VALUE,Number.MAX_VALUE,Number.EPSILON,2**53-1,2**53,1000000000000000128,979791148435052.25,-979791148435052.25];
for(let i=0;i<16384;i++){bits=BigInt.asUintN(64,bits*6364136223846793005n+1442695040888963407n);const b=Buffer.alloc(8);b.writeBigUInt64LE(bits);const n=b.readDoubleLE();if(Number.isFinite(n))numbers.push(n);}
await json('number-string-domain',{signs:numbers,points:[]});
const result={source:'Actual unmodified loadTrafficSigns and readDirections, vanilla Node parsed-JSON realm; transport/timer external. UTF16 and nonfinite values preserved. No renderer/parking/native admission.',node:process.versions.node,hashes,cases};
const bytes=Buffer.from(JSON.stringify(result));if(bytes.length>64*1024*1024)throw Error('fixture cap');writeFileSync(new URL('rust/tests/fixtures/sign-reader.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({cases:cases.length,bytes:bytes.length,accepted:cases.filter(c=>c.expected).length,rows:cases.filter(c=>c.expected).reduce((n,c)=>n+c.expected.point_bits.length/4,0)}));
