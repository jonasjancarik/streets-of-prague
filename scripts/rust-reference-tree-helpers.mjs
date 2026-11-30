// Executes actual source helpers; no mirrored placement or raster approximation.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex'),sources={};
function ast(path){const text=readFileSync(new URL(path,root),'utf8');sources[path]=text;return ts.createSourceFile(path,text,ts.ScriptTarget.Latest,true);}
const geo=ast('src/map/geo.ts'),wood=ast('src/map/woodScatter.ts'),vegetation=ast('src/map/vegetation.ts');
function decl(ast,names){return ast.statements.filter(n=>names.includes(n.name?.text)).map(n=>n.getText(ast)).join('\n').replaceAll('export ','');}
let standing;
function visit(n){if(ts.isVariableDeclaration(n)&&n.name.getText(vegetation)==='standing')standing=n.initializer.getText(vegetation);ts.forEachChild(n,visit);}visit(vegetation);
const program=ts.transpileModule(decl(geo,['rng','Geo','Grid'])+'\n'+decl(wood,['valueNoise','conifer'])+'\n'+decl(vegetation,['canopyCells'])+'\nconst makeStanding=(canopy,d,geo,CANOPY_CELL)=>('+standing+');',{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const {rng,Geo,Grid,valueNoise,conifer,canopyCells,makeStanding}=new Function(program+';return {rng,Geo,Grid,valueNoise,conifer,canopyCells,makeStanding};')();
const random=[];for(const seed of [0,1,42,0xffffffff,0x80000000,0x6d2b79f5]){const r=rng(seed);random.push({seed,values:Array.from({length:128},()=>r())});}
const noise=[],g=rng(42);for(let i=0;i<384;i++){const x=(g()-.5)*20000,y=(g()-.5)*20000,cell=[18,20,30,40,55][i%5],salt=[0x6a1f,0x2d7b,0x31c5,0x77e1,0x4b9d][i%5];noise.push({x,y,cell,salt,value:valueNoise(x,y,cell,salt),pine:[.08,.3,1][i%3],conifer:conifer(x,y,[.08,.3,1][i%3])});}
const grids=[];for(const size of [[8,8],[8.000000000000002,8],[250.00000000000023,250]]){
 const data={size,origin:[531.123,833.999]},geo=new Geo(data),width=Math.ceil(size[0]),height=Math.ceil(size[1]),cells=Uint8Array.from({length:width*height},(_,i)=>i%256),grid=new Grid(geo,1,null,cells),points=[];
 for(const x of [geo.minX-1,geo.minX,geo.minX+.03125,geo.cx,geo.maxX-.03125,geo.maxX,geo.maxX+1])for(const y of [geo.minY-1,geo.minY,geo.minY+.03125,geo.cy,geo.maxY-.03125,geo.maxY,geo.maxY+1])points.push({x,y,index:grid.indexAt(x,y),value:grid.at(x,y)});
 grids.push({data,width,height,points});
}
const canopies=[];for(let i=0;i<48;i++){
 const w=1+i%13,h=1+(i*3)%11,r=rng(i+42);let runs='';const target=w*h*(i%3===0?.6:1.5);let n=0;while(n<target){const count=1+Math.floor(r()*16);runs+=Math.floor(r()*5)+count.toString(36).padStart(2,'0');n+=count;}if(i%4===0)runs='200'+runs;
 const data={size:[32,32],origin:[531.123,833.999]},geo=new Geo(data),input={w,h,runs},cells=canopyCells(input),lookup=makeStanding(cells,{canopy:input},geo,2),points=[];
 for(const dx of [-10,0,.03125,1.999999999,2,2.000000001,7.25,31.9,32,90])for(const dy of [-10,0,1.5,2,6.125,31.9,90]){const x=geo.minX+dx,y=geo.minY+dy;points.push({x,y,band:lookup(x,y)});}
 canopies.push({geo:data,input,cells:Array.from(cells),points});
}
const value={source:'actual unmodified rng, valueNoise, conifer, Geo/Grid, canopyCells and standing arrow from treeInstances',hashes:Object.fromEntries(Object.entries(sources).map(([p,s])=>[p,hash(s)])),node:process.versions.node,random,noise,grids,canopies};
const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>8*1024*1024)throw Error('fixture inflation cap');writeFileSync(new URL('rust/tests/fixtures/tree-helpers.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({decoded_bytes:bytes.length,random:random.length*128,noise:noise.length,grid_queries:grids.reduce((n,g)=>n+g.points.length,0),canopy_queries:canopies.reduce((n,c)=>n+c.points.length,0)}));
