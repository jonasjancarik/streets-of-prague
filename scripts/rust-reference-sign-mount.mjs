// Recorded CPU wall arrays: actual source mountOnWalls/wallAlong and Three bounds.
// This deliberately does not certify an effective/native IPR/facade producer.
import {readFileSync,writeFileSync} from 'node:fs';
import {gunzipSync,gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
import * as THREE from 'three';
const text=readFileSync('src/signs.ts','utf8'),ast=ts.createSourceFile('signs.ts',text,ts.ScriptTarget.Latest,true);
const constants=readFileSync('src/map/signs.ts','utf8'),ca=ts.createSourceFile('map/signs.ts',constants,ts.ScriptTarget.Latest,true);
const bottom=ca.statements.find(n=>ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ca)==='BOTTOM')).getText(ca);
const selected=[bottom,...ast.statements.filter(n=>ts.isFunctionDeclaration(n)&&['mountOnWalls','wallAlong'].includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)==='REACH')).map(n=>n.getText(ast))].join('\n').replaceAll('export ','');
const code=ts.transpileModule(selected,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const {mountOnWalls,wallAlong}=new Function(code+';return {mountOnWalls,wallAlong};')();
const bits=a=>Array.from(new Uint32Array(a.buffer,a.byteOffset,a.length)),floats=b=>new Float32Array(Uint32Array.from(b).buffer);
const num=n=>Number.isNaN(n)?'nan':n===Infinity?'inf':n===-Infinity?'-inf':Object.is(n,-0)?'-0':n;
const sphere=g=>({center:g.boundingSphere.center.toArray().map(num),radius:num(g.boundingSphere.radius)});
const source=JSON.parse(gunzipSync(readFileSync('rust/tests/fixtures/sign-geometry.json.gz'))),cases=[];
const plane=(m,d,{back=false,low=2,high=3,nan=false}={})=>{const[x,y,z,a]=m,dx=Math.cos(a),dy=Math.sin(a),cx=x+dx*d,cz=-y-dy*d,tx=-dy*2,tz=-dx*2;
 const p=Float32Array.from([cx-tx,z+low,cz-tz,cx+tx,z+low,cz+tz,cx+tx,z+high,cz+tz,cx-tx,z+low,cz-tz,cx+tx,z+high,cz+tz,cx-tx,z+high,cz-tz]);
 if(nan)p.fill(NaN);const n=Float32Array.from(Array.from({length:6},()=>[back?dx:-dx,0,back?-dy:dy]).flat());return{position:p,normal:n};};
const packed=a=>a?{position:bits(a.position),normal:bits(a.normal)}:null;
const old=console.error;console.error=()=>{};
try{for(const c of source.cases){if(!c.expected.arrays.some(a=>a?.mounts.length))continue;
 const meshes=c.expected.arrays.map(a=>{if(!a)return null;const g=new THREE.BufferGeometry();g.setAttribute('position',new THREE.BufferAttribute(floats(a.position),3));g.computeBoundingSphere();return{geometry:g,userData:{mounts:floats(a.mounts)}};});
 const mounts=c.expected.arrays.flatMap(a=>a?Array.from({length:a.mounts.length/6},(_,i)=>Array.from(floats(a.mounts).subarray(i*6,i*6+6))):[]);
 const combine=(d,opts)=>{const all=mounts.map(m=>plane(m,d,opts));return{position:Float32Array.from(all.flatMap(a=>Array.from(a.position))),normal:Float32Array.from(all.flatMap(a=>Array.from(a.normal)))};};
 const lower=combine(.7,{low:2.2,high:2.5}),upper=combine(-.3,{low:2.6,high:2.9});
 const split={position:Float32Array.from([...lower.position,...upper.position]),normal:Float32Array.from([...lower.normal,...upper.normal])};
 const near=combine(.2),empty={position:new Float32Array(),normal:new Float32Array()};
 const specs=[['absent',[null,null]],['present-empty',[empty,null]],['near',[near,null]],['same-near',[near,null]],['changed-behind',[null,combine(-.6)]],['below-step',[combine(-.596),null]],['beyond-step',[combine(-.594),null]],['split-arms-nearest',[split,null]],['upper-arm',[combine(.4,{low:2.6,high:2.9}),null]],['backface',[combine(.8,{back:true}),null]],['outside-reach',[combine(1.5),null]],['empty-preserves',[empty,null]],['absent-preserves',[null,null]],['near-reappears',[near,null]],['nan-wall',[combine(.2,{nan:true}),null]]];
 const steps=[];for(const[name,slots]of specs){const walls=slots.filter(a=>a!==null);const moved=meshes.map(m=>m?mountOnWalls(m,walls):0);steps.push({name,slots:slots.map(packed),moved,meshes:meshes.map(m=>m?{position:bits(m.geometry.attributes.position.array),applied:m.userData.mounted?bits(m.userData.mounted):null,sphere:sphere(m.geometry)}:null)});}
 cases.push({source_case:c.source_case,steps});
}}finally{console.error=old;}
const raycases=[];function ray(name,walls,ray=[-1.4,0,2.5,1,0,2.8]){raycases.push({name,slots:walls.map(packed),ray:ray.map(num),hit:wallAlong(walls.filter(a=>a!==null),...ray)});const c=raycases.at(-1);if(c.hit!==null)c.hit=num(c.hit);}
const mount=[0,0,0,0];for(const d of[-1.400001,-1.4,-.3,0,1.4,1.400001])ray('reach:'+d,[plane(mount,d),null]);
for(const n of[-.30000004172325134,-.30000001192092896,-.29999998211860657,0,NaN]){const w=plane(mount,.2);for(let i=0;i<w.normal.length;i+=3)w.normal[i]=n;ray('first-normal:'+n,[w,null]);}
for(const d of[.2,.7])ray('slot-order:'+d,[plane(mount,d),plane(mount,.2)]);
ray('one-upper',[plane(mount,.1,{low:2.6,high:2.9}),null]);
ray('nan-position',[plane(mount,.1,{nan:true}),null]);
ray('nan-first-then-finite',[plane(mount,.1,{nan:true}),plane(mount,.2)]);
ray('finite-first-then-nan',[plane(mount,.2),plane(mount,.1,{nan:true})]);
for(const first of [true,false]){const w=plane(mount,.2);for(let i=0;i<w.normal.length;i+=3)w.normal[i]=i%9===0?(first?-1:1):(first?1:-1);ray('first-normal-only:'+first,[w,null]);}
ray('nan-direction',[plane(mount,.1),null],[-1.4,0,2.5,NaN,0,2.8]);
ray('empty',[{position:new Float32Array(),normal:new Float32Array()},null]);
for(const e of[0,1e-12,1e-10,1e-9,1e-8]){const w={position:Float32Array.from([.2,2,-e,.2,3,-e,.2,2,e]),normal:Float32Array.from([-1,0,0,-1,0,0,-1,0,0])};ray('det:'+e,[w,null]);}
const trailing=plane(mount,.2);ray('trailing-vertices',[{position:Float32Array.from([...trailing.position,0,0,0,0,0,0]),normal:Float32Array.from([...trailing.normal,0,0,0,0,0,0])},null]);
const out=Buffer.from(JSON.stringify({source:'Actual AST-extracted mountOnWalls and wallAlong; source Float32 sign packets and synthetic recorded wall arrays, actual Three bounds. No native/effective wall receipt.',node:process.versions.node,v8:process.versions.v8,three:THREE.REVISION,hashes:{'src/map/signs.ts':createHash('sha256').update(constants).digest('hex'),'src/signs.ts':createHash('sha256').update(text).digest('hex'),'sign-geometry.json.gz':createHash('sha256').update(readFileSync('rust/tests/fixtures/sign-geometry.json.gz')).digest('hex')},cases,raycases}));if(out.length>64*1024*1024)throw Error('fixture cap');writeFileSync('rust/tests/fixtures/sign-mount.json.gz',gzipSync(out));console.log(JSON.stringify({cases:cases.length,steps:cases.reduce((n,c)=>n+c.steps.length,0),raycases:raycases.length,decoded_bytes:out.length}));
