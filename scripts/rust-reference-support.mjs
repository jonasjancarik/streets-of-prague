// Execute the actual TileWorld support methods against deterministic worlds. The
// TypeScript AST extracts method bodies unchanged; no browser/game constructors.
import {readFileSync,writeFileSync} from 'node:fs';
import ts from 'typescript';
import {createHash} from 'node:crypto';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/tiles.ts',root),'utf8');
const ast=ts.createSourceFile('tiles.ts',source,ts.ScriptTarget.Latest,true),klass=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld');
const names=['levelAt','lowestBridge','surfaceAt','guess','below','landingAt','track','cellAt'];
function constant(file,name){const text=readFileSync(new URL(file,root),'utf8'),node=ts.createSourceFile(file,text,ts.ScriptTarget.Latest,true);for(const s of node.statements)if(ts.isVariableStatement(s))for(const d of s.declarationList.declarations)if(d.name.getText(node)===name)return d.initializer.getText(node);throw Error(`missing reference constant ${name}`);}
const constants=[['src/tiles.ts','CLIMB'],['src/ground.ts','FASCIA'],['src/roofSurface.ts','ROOFTOP']].map(([f,n])=>`const ${n}=${constant(f,n)};`).join('\n');
const printed=names.map(name=>{const m=klass.members.find(n=>n.name?.getText(ast)===name);if(!m)throw Error(`missing reference method ${name}`);return m.getText(ast);});
const compiled=ts.transpileModule(`${constants}\nexport const methods={${printed.join(',\n')}};`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const {methods}=await import(`data:text/javascript;base64,${Buffer.from(compiled).toString('base64')}`);
const levels=[
  {level:1,box:[0,-4,20,4],profile:[[0,0],[10,5],[20,0]]},
  {level:2,box:[5,-3,15,3],profile:[[5,9],[15,9]]},
  {level:-1,box:[-20,-3,0,3],profile:[[-20,0],[-16,-4],[-4,-4],[0,0]]},
  {level:3,box:[22,-2,26,2],profile:[[22,null],[26,null]]},
];
const water=[8,-5,18,5],roof=[30,-2,40,2],ROOFTOP=Number(constant('src/roofSurface.ts','ROOFTOP'));
const on=(box,x,y)=>x>=box[0]&&y>=box[1]&&x<box[2]&&y<box[3];
function sample(l,x){let i=0;while(i+2<l.profile.length&&x>l.profile[i+1][0])i++;const [a,b]=l.profile.slice(i,i+2);return a[1]===null||b[1]===null?NaN:a[1]+(b[1]-a[1])*Math.max(0,Math.min(1,(x-a[0])/(b[0]-a[0])));}
const world={...methods,terrainRevision:1,terrainAt:(x,y)=>.01*y,rooftopAt:(x,y)=>on(roof,x,y)?12:-Infinity,facades:{stepAt:()=>false},tileAt:(x,y)=>Math.abs(x)<=100&&Math.abs(y)<=100?{grid:{at:(x,y)=>on(water,x,y)?255:0},levels:levels.map(l=>({level:l.level,grid:{at:(x,y)=>on(l.box,x,y)?255:0},sample:(x)=>sample(l,x)}))}:null};
const traces=[];
function add(name,initial,events){const who={...initial},states=[];world.terrainRevision=1;for(const e of events){Object.assign(who,e.set??{}, {x:e.x,y:e.y});if(e.revision)world.terrainRevision=e.revision;world.track(who);states.push({event:e,result:{level:who.level,gz:who.gz,hint:who.hint??null},cell:world.cellAt(who.x,who.y,who.level,who.gz)});}traces.push({name,initial,states});}
const route=(xs,y=0)=>xs.map(x=>({x,y}));
add('ground-under-flyover',{hint:'ground'},route([4,5,6,7],2));
add('walk-ground-onto-deck-and-off',{},route([-1,0,.5,1,2,4,6,8,10,12,14,16,18,19,19.5,20,21]));
add('fresh-over-water-guesses-lowest-deck',{},route([10,11,12]));
add('explicit-bridge-and-crossing', {hint:'bridge'},route([7,8,9,10,11,12,13,14,15,16]));
add('tunnel-portal-and-cutting',{hint:'ground'},route([1,0,-.5,-1,-2,-4,-8,-12,-16,-18,-19,-20,-21]));
add('explicit-tunnel',{hint:'tunnel'},route([-10,-11,-12,-16,-18,-19,-20]));
add('named-route-overrides-and-missing-level',{},[{x:10,y:0,set:{hint:2}},{x:10,y:0,set:{hint:0}},{x:10,y:0,set:{roadLevel:1}},{x:10,y:0,set:{roadLevel:2}},{x:23,y:0,set:{roadLevel:3}},{x:10,y:0,set:{roadLevel:999}},{x:10,y:0,set:{roadLevel:0}}]);
add('named-route-terrain-revision',{roadLevel:2},[{x:10,y:0},{x:10,y:0},{x:10,y:0,revision:2}]);
add('teleport-reinitializes-spatial-guess',{hint:'bridge'},route([10,11,-10,-11,10,11]));
add('grounded-driver-stays-below',{grounded:true,hint:'bridge'},route([7,8,10,12]));
add('named-grounded-driver-uses-own-route',{grounded:true,roadLevel:2},route([7,8,10,12]));
add('overboard-falling-below-deck',{level:2,overboard:{level:2,z:9,down:true}},route([10,11,12]));
add('overboard-not-yet-below',{level:2,overboard:{level:2,z:9}},route([10,11,12]));
add('rooftop-stays-then-leaves',{level:ROOFTOP},route([31,32,33,39,40,41]));
const queries=[];for(const x of [-21,-19,-10,-1,0,1,4,6,7,8,10,14,18,19,20,23,31])for(const y of [0,2,4]){
  const guess=world.guess(x,y);for(const z of [-5,0,3,6,9,11.399999999,11.4,12])queries.push({x,y,z,guess,below:world.below(x,y,z),landing:world.landingAt(x,y,z),cells:[0,1,2,-1,3].map(l=>[l,world.cellAt(x,y,l,z)])});
}
const hashes=Object.fromEntries(['tiles.ts','ground.ts','roofSurface.ts'].map(file=>[file,createHash('sha256').update(readFileSync(new URL('src/'+file,root))).digest('hex')]));
writeFileSync(new URL('rust/tests/fixtures/support.json',root),JSON.stringify({source:'actual TileWorld methods extracted with TypeScript AST',hashes,levels,water,roof,traces,queries})+'\n');
console.log(`Exported ${traces.length} support traces, ${traces.reduce((n,t)=>n+t.states.length,0)} transitions and ${queries.length} below/collision queries`);
