// Source worker's unmodified stamping function; no game, rendering or audio.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import ts from 'typescript';
const root=new URL('../',import.meta.url),source=readFileSync(new URL('src/tileWorker.ts',root),'utf8');
const ast=ts.createSourceFile('tileWorker.ts',source,ts.ScriptTarget.Latest,true);
const method=ast.statements.find(n=>ts.isFunctionDeclaration(n)&&n.name?.text==='stampTrunks').getText(ast);
const decl=name=>{for(const n of ast.statements)if(ts.isVariableStatement(n))for(const d of n.declarationList.declarations)if(d.name.getText(ast)===name)return d.getText(ast);throw Error(name);};
const furniture=readFileSync(new URL('src/map/furniture.ts',root),'utf8');
const owner=/export const TREE_OWNER = ([^;]+);/.exec(furniture)?.[1];if(!owner)throw Error('TREE_OWNER');
const js=ts.transpileModule(`const TREE_OWNER=${owner};${['RES','SNAPS','YOUNG','SMALL_CONIFER','SNAP'].map(n=>'const '+decl(n)+';').join('')}\n${method}`,{compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText;
const stamp=new Function(js+';return stampTrunks;')();
let state=73491;const random=()=>{state=(Math.imul(state,1664525)+1013904223)>>>0;return state/4294967296;};
const cases=[];
const matrix=(x,y,crown,tilt=0)=>{const e=Array(16).fill(0),theta=tilt*.37;e[0]=Math.fround(crown*Math.cos(tilt)*Math.cos(theta));e[1]=Math.fround(crown*Math.sin(tilt)*Math.cos(theta));e[2]=Math.fround(crown*Math.sin(theta));e[5]=e[10]=1;e[12]=Math.fround(x);e[14]=Math.fround(-y);e[15]=1;return e;};
function record(name,geo,width,height,matrices,big,shrubs,conifers,cells,loose){
 const input={geo,width,height,matrices,big,shrubs,conifers,cells,loose};
 const grid={w:width,h:height,cells:Uint8Array.from(cells)},shared=new Map(loose.map(([i,a])=>[i,a.slice()])),breakable=[],queries=[];
 const g={H:geo.size[1],ox:geo.origin[0],oy:geo.origin[1],px(x,y,s){return[(x+this.ox)*s,(this.H-(y+this.oy))*s];}};
 const ground=(x,y)=>{queries.push([x,y]);return 12.5+x*.03-y*.017;};
 const owners=stamp(grid,g,{matrices:Float32Array.from(matrices.flat()),count:matrices.length,big,shrubs,conifers},shared,ground,breakable);
 const ids=new Map(),shapes=[];const ownerCells=[...owners].sort((a,b)=>a[0]-b[0]).map(([cell,trunk])=>{if(!ids.has(trunk)){ids.set(trunk,shapes.length);shapes.push(trunk);}return[cell,ids.get(trunk)];});
 cases.push({name,input,output:{cells:Array.from(grid.cells),loose:[...shared].sort((a,b)=>a[0]-b[0]),breakable:Array.from(Float32Array.from(breakable)),ownerCells,shapes,queries}});
}
const crowns=[0,.49999997,.5,1,1.9999999,2,2.0000002,2.1999998,2.2,2.2000003,3.1999998,3.2,3.2000003,4,12];
for(let n=0;n<128;n++){
 const width=[16,31,32,65][n%4],height=[31,16,65,32][n%4],geo={size:[width/2,height/2],origin:[531.123,-219.875]};
 const count=8+n%25,big=n%3,shrubs=(n>>2)%3,conifers=(n>>4)%3,matrices=[];
 for(let i=0;i<count;i++){
  const u=i%5===0?width*.5:(random()*1.5-.25)*width,v=i%5===0?height*.5:(random()*1.5-.25)*height;
  matrices.push(matrix(u/2-geo.origin[0],geo.size[1]-v/2-geo.origin[1],crowns[(n+i)%crowns.length],i%3===0?random()*Math.PI:0));
 }
 const cells=Array(width*height).fill(0),loose=[];
 for(let i=0;i<cells.length;i++)if((i*13+n)%37===0){cells[i]=[1,254,255][i%3];if(cells[i]===255&&(i+n)%2===0)loose.push([i,[0,i%7]]);}
 record(`mixed:${n}`,geo,width,height,matrices,big,shrubs,conifers,cells,loose);
}
// Every threshold is independently visited as broadleaf, big, shrub and conifer.
for(let kind=0;kind<4;kind++)for(const crown of crowns){
 const geo={size:[16,16],origin:[8,8]},matrices=[matrix(.01,-.01,crown)];
 record(`threshold:${kind}:${crown}`,geo,32,32,matrices,+(kind===1),+(kind===2),+(kind===3),Array(1024).fill(0),[]);
}
record('empty',{size:[8,8],origin:[4,4]},16,16,[],0,0,0,Array(256).fill(0),[]);
const f={source:'actual unmodified tileWorker.ts stampTrunks; original Float32 matrix input and Float32 breakable return',source_sha256:createHash('sha256').update(source).digest('hex'),method_sha256:createHash('sha256').update(method).digest('hex'),node:process.versions.node,cases};
writeFileSync(new URL('rust/tests/fixtures/tree-trunks.json.gz',root),gzipSync(JSON.stringify(f)));
console.log(`Recorded ${cases.length} source trunk grids, ${cases.reduce((n,c)=>n+c.output.ownerCells.length,0)} owned cells and ${cases.reduce((n,c)=>n+c.output.queries.length,0)} ground queries`);
