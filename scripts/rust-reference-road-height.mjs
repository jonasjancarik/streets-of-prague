// Actual readRoadProfile/withRoadProfile/bounds, with ordered base-call receipts.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/roadProfiles.ts',root),'utf8'),ast=ts.createSourceFile('roadProfiles.ts',source,ts.ScriptTarget.Latest,true);
const declarations=ast.statements.filter(n=>['readRoadProfile','withRoadProfile','roadProfileBounds'].includes(n.name?.text)||ts.isVariableStatement(n)&&n.declarationList.declarations.some(d=>d.name.getText(ast)==='smooth')).map(n=>n.getText(ast));
const program=ts.transpileModule(declarations.join('\n').replaceAll('export ',''),{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const {readRoadProfile,withRoadProfile,roadProfileBounds}=new Function(program+';return {readRoadProfile,withRoadProfile,roadProfileBounds};')();
const encode=v=>Number.isNaN(v)?'nan':v===Infinity?'inf':v===-Infinity?'-inf':v;
const sides=[null,{kind:'false'},{kind:'true'},{kind:'label',value:0},{kind:'label',value:1},{kind:'label',value:7}];
const sideValue=s=>s===null?undefined:s.kind==='label'?s.value:s.kind==='true';
const profiles=[],readers=[];
let state=42;const random=()=>((state=(Math.imul(state,1664525)+1013904223)>>>0)/4294967296);
function add(name,p,reference,metadata={}){
 const [x0,y0]=p.from,dx=p.to[0]-x0,dy=p.to[1]-y0,length=Math.hypot(dx,dy),ux=dx/length,uy=dy/length,width=p.half+p.shoulder,queries=[];
 const positions=[];for(const along of [-1e-12,0,p.taper/2,p.taper,length/2,length-p.taper,length,length+1e-12])for(const across of [-width-1e-12,-width,-p.half,0,p.half,width,width+1e-12])positions.push([x0+along*ux-across*uy,y0+along*uy+across*ux]);
 positions.push([x0+length*.5*ux,y0+length*.5*uy]);
 for(const [x,y]of positions)for(const side of sides)for(const mode of ['finite','missing','nan','inf']){
  const calls=[],base=(x,y,side)=>{calls.push({x,y,side:side===undefined?null:typeof side==='boolean'?{kind:side?'true':'false'}:{kind:'label',value:side}});if(mode==='missing')throw Error('source unavailable base');if(mode==='nan')return NaN;if(mode==='inf')return Infinity;return 2.5+x*.003-y*.007+(typeof side==='number'?side*.125:side?.5:0);};
  let value,error=false;try{value=encode(withRoadProfile(base,p,reference)(x,y,sideValue(side)));}catch{error=true;value=null;}
  queries.push({x,y,side,mode,calls,value,error});
 }
 profiles.push({name,profile:p,reference,bounds:roadProfileBounds(p),queries,...metadata});
}
for(let i=0;i<16;i++){
 const from=[(random()-.5)*20000,(random()-.5)*20000],angle=i*Math.PI/17,length=100+random()*900;
 add(`synthetic:${i}`,{from,to:[from[0]+Math.cos(angle)*length,from[1]+Math.sin(angle)*length],half:2+random()*6,shoulder:.5+random()*3,taper:5+random()*20,elevation:[170+random()*100,(random()-.5)*4,(random()-.5)*2,(random()-.5)*.5],cross:(random()-.5)*.16},180);
}
const actual=JSON.parse(readFileSync(new URL('public/data/praha_now/road-profile.json',root))),index=JSON.parse(readFileSync(new URL('public/data/praha_now/index.json',root)));
add('actual-praha-fit',actual.profile,180,{built:actual.built,metadata_sha256:createHash('sha256').update(readFileSync(new URL('public/data/praha_now/road-profile.json',root))).digest('hex')});
const valid={version:1,area:'fixture',built:'build',tiles:['0_0','000_01'],profile:{from:[0,0],to:[100,0],half:3,shoulder:2,taper:10,elevation:[180,1,2,3],cross:.08}};
function reader(name,value,area='fixture',built='build') {const accepted=readRoadProfile(value,area,built);readers.push({name,value,area,built,accepted:!!accepted});}
reader('valid',valid);reader('actual-matching',actual,actual.area,actual.built);reader('actual-current-map-stale',actual,index.area,index.built);reader('missing-build',valid,'fixture',null);reader('empty-build',valid,'fixture','');
for(const [name,patch]of [['version',{version:2}],['string-version',{version:'1'}],['area',{area:'other'}],['built',{built:'other'}],['empty-tiles',{tiles:[]}],['bad-tile',{tiles:['1_bad']}],['missing-profile',{profile:null}],['negative-half',{profile:{...valid.profile,half:-1}}],['cross-outside',{profile:{...valid.profile,cross:.08000000000000002}}],['taper-half',{profile:{...valid.profile,taper:50}}],['short-from',{profile:{...valid.profile,from:[0]}}],['null-coefficient',{profile:{...valid.profile,elevation:[180,1,null,3]}}]])reader(name,{...valid,...patch});
reader('overflow-difference',{...valid,profile:{...valid.profile,from:[-1e308,0],to:[1e308,0]}});
reader('taper-just-below-half',{...valid,profile:{...valid.profile,taper:49.99999999999999}});
const fixture={source:'Actual unmodified source reader, complete withRoadProfile callback and bounds; controlled fallible/nonfinite base callbacks expose exact short-circuit calls',source_sha256:createHash('sha256').update(source).digest('hex'),node:process.versions.node,profiles,readers};
const bytes=Buffer.from(JSON.stringify(fixture));if(bytes.length>32*1024*1024)throw Error('road-height fixture cap');writeFileSync(new URL('rust/tests/fixtures/road-height.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({profiles:profiles.length,queries:profiles.reduce((n,p)=>n+p.queries.length,0),readers:readers.length,decoded_bytes:bytes.length}));
