// Execute the actual TileWorld.around method; no browser or game instance.
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/tiles.ts',root),'utf8');
const ast=ts.createSourceFile('tiles.ts',source,ts.ScriptTarget.Latest,true);
const cls=ast.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='TileWorld');
const method=cls?.members.find(n=>n.name?.getText(ast)==='around');
if(!method)throw Error('TileWorld.around moved');
const Around=new Function(ts.transpileModule(`class Around {${method.getText(ast)}};return Around;`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText)();
const actual=JSON.parse(readFileSync(new URL('public/data/centrum_now/index.json',root),'utf8'));
const fixture={source_sha256:createHash('sha256').update(source).digest('hex'),datasets:[]};
const main=readFileSync(new URL('src/main.ts',root),'utf8'),mainAst=ts.createSourceFile('main.ts',main,ts.ScriptTarget.Latest,true);
let decrement,refresh;function visit(n){if(ts.isExpressionStatement(n)&&n.expression.getText(mainAst)==='surfaceT -= dt')decrement=n.getText(mainAst);if(ts.isIfStatement(n)&&n.expression.getText(mainAst)==='inCar && surfaceT < 0')refresh=n.getText(mainAst);ts.forEachChild(n,visit);}visit(mainAst);
if(!decrement||!refresh)throw Error('actual source material clock moved');
const clockJs=ts.transpileModule(`let surfaceT=0,surface='asphalt';return frames.map(({dt,occupied})=>{let queried=0;const inCar=occupied?{x:1,y:2}:null;const surfaceUnder=()=>{queried++;return 'setts';};${decrement}${refresh}return {dt,occupied,queried,timer:surfaceT,surface};});`,{compilerOptions:{target:ts.ScriptTarget.ES2022}}).outputText;
const frames=[{dt:0,occupied:true},{dt:.01,occupied:true},...Array.from({length:48},(_,i)=>({dt:[0,.05,.016666666666666666,.025][i%4],occupied:i<16||i>=28}))];
fixture.material_clock=new Function('frames',clockJs)(frames);fixture.main_sha256=createHash('sha256').update(main).digest('hex');
for(const [name,index] of [['centrum',actual],['holes-and-ties',{format:2,area:'fixture',built:'source',size:[80,80],origin:[40,40],tile:10,cols:8,rows:8,terrain:{n:2,step:10},tiles:Array.from({length:64},(_,n)=>[n%8,Math.floor(n/8),0]).filter(([i,j])=>(i+j)%5!==1)}]]){
 const available=new Set(index.tiles.map(([i,j])=>`${i}_${j}`));
 const host=new Around();Object.assign(host,{T:index.tile,ox:index.origin[0],oy:index.origin[1],has:(i,j)=>available.has(`${i}_${j}`)});
 const cases=[];
 const positions=[[0,0],[-index.origin[0],-index.origin[1]],[index.size[0]-index.origin[0],index.size[1]-index.origin[1]],[-1,-181.12],[-40,-40],[-30,-30],[10,10],[5,5],[-.00000000001,.00000000001]];
 for(let i=0;i<40;i++)positions.push([(i*137.123)%index.size[0]-index.origin[0],(i*241.781)%index.size[1]-index.origin[1]]);
 for(const point of positions)for(const radius of [0,.01,20,index.tile/2,index.tile,index.tile*2.01])cases.push({point,radius,keys:host.around(...point,radius)});
 fixture.datasets.push({name,index,cases});
}
writeFileSync(new URL('rust/tests/fixtures/nearby.json',root),JSON.stringify(fixture)+'\n');
console.log(`Source around: ${fixture.datasets.reduce((n,d)=>n+d.cases.length,0)} queries`);
