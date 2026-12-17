// Export the Source geometry in anchor order. Terrain and current light
// remain live native inputs. No browser, GPU, network or game boot.
import './offline-city.mjs';
import {registerHooks} from 'node:module';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
registerHooks({load(url,ctx,next){
 const out=next(url,ctx);
 if(url.endsWith('/christmasTree.ts'))return {...out,source:out.source+'\nexport {boughs,solids,lights,pool,fence};'};
 return out;
}});
const {placeChristmasTrees,boughs,solids,lights,pool,fence}=await import('../src/christmasTree.ts');
const {marketStalls}=await import('../src/christmasMarket.ts');
const {rng}=await import('../src/map/geo.ts');
const box=JSON.parse(readFileSync('public/data/praha_now/index.json')).bbox_wgs84;
const trees=placeChristmasTrees(box);
const ranges=[],buffers=[],flues=[];
let crownSeed;
let count=0;
function add(site,anchor,kind,gs){
 const start=count;
 for(let g of gs){
   if(g.index)g=g.toNonIndexed();
   const {position:p,normal:n,color:c,uv}=g.attributes;
   if(p.count%3)throw Error('triangle mesh expected');
   const row=new Float32Array(11*p.count);
   for(let j=0;j<p.count;j++)row.set([p.getX(j),p.getY(j),p.getZ(j),n?.getX(j)??0,n?.getY(j)??1,n?.getZ(j)??0,
     c?.getX(j)??1,c?.getY(j)??1,c?.getZ(j)??1,uv?.getX(j)??0,1-(uv?.getY(j)??0)],11*j);
   if(!row.every(Number.isFinite))throw Error('nonfinite Source mesh');
   buffers.push(Buffer.from(row.buffer));count+=p.count;
 }
 if(start!==count)ranges.push([site,anchor,kind,start,count-start]);
}
for(const [site,tree] of trees.entries()){
 let seed=Math.round(tree.x*7+tree.y*13)>>>0||1;
 const next=rng(seed),h=tree.height;
 const r=()=>{seed=(seed+0x6d2b79f5)>>>0;return next();};
 for(const [j,stall] of tree.stalls.entries()){
   const m=marketStalls([stall],r,()=>0);
   add(site,j+1,0,m.solid);add(site,j+1,1,m.garland);add(site,j+1,2,m.wood);add(site,j+1,3,m.roofing);add(site,j+1,4,m.goods);
   for(const g of m.bulbs){g.deleteAttribute('normal');g.deleteAttribute('uv');}
   add(site,j+1,5,m.bulbs);
   if(m.flues.length)flues.push([site,j+1,...m.flues]);
   const g=pool({...tree,x:0,y:0},()=>0,m.glow).geometry;
   g.setIndex(Array.from(g.index.array).slice(7*40*6));
   add(site,j+1,6,[g]);
 }
 add(site,0,1,[boughs(h,r)]);
 add(site,0,0,[solids(h,r)]);
 add(site,0,5,[lights(h,r,[])]);
 if(tree.lit)crownSeed=seed;
 add(site,0,2,fence(h,r));
 add(site,0,6,[pool({...tree,x:0,y:0},()=>0,[]).geometry]);
}
const data=Buffer.concat(buffers);
const meta={box,trees,crownSeed,ranges,flues,count,sha:createHash('sha256').update(data).digest('hex')};
const store=(path,buf)=>{
 if(process.argv.includes('--check')){
   if(!readFileSync(path).equals(buf))throw Error(path+' changed');
 }else writeFileSync(path,buf);
};
const compressed=gzipSync(data);
store('rust/assets/festive-v1.bin.gz',compressed);
store('rust/assets/festive-v1.json',Buffer.from(JSON.stringify(meta)+'\n'));
console.log({count,bytes:data.length,compressed:compressed.length,ranges:ranges.length,flues:flues.length,sha:meta.sha});
