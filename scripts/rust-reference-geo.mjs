// The actual installed source CRS used by main.ts/dev.ts and save.ts capture.
import proj4 from 'proj4';
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
const root=new URL('../',import.meta.url),cases=[];
const real=area=>JSON.parse(readFileSync(new URL(`public/data/${area}_now/index.json`,root))).bbox_wgs84;
for(const [name,bbox]of [['ujezd',real('ujezd')],['praha',real('praha')],['new-york',[-74.2,40.6,-73.8,40.9]],['sydney',[151,-34,151.3,-33.7]],['equator',[30,-.1,30.2,.1]],['arctic',[18,81,19,82]],['dateline',[179,-1,179.8,1]]]){
 const [w,s,e,n]=bbox,local=`+proj=tmerc +lat_0=${(s+n)/2} +lon_0=${(w+e)/2} +k=1 +x_0=0 +y_0=0 +ellps=WGS84 +units=m`,forward=[],inverse=[];
 for(let i=-1;i<=7;i++)for(let j=-1;j<=7;j++){
   const lon=w+(e-w)*i/6,lat=s+(n-s)*j/6;
   forward.push({input:[lon,lat],output:proj4('EPSG:4326',local,[lon,lat])});
 }
 for(const x of [-20000,-500,-.001,0,.001,500,20000])for(const y of [-20000,-500,-.001,0,.001,500,20000])inverse.push({input:[x,y],output:proj4(local,'EPSG:4326',[x,y])});
 cases.push({name,bbox,forward,inverse});
}
const headings=[-1e6,-720,-360,-270,-180,-90,-.0001,0,.0001,90,180,270,360,720,1e6].map(h=>({h,compass:((((90-h*180/Math.PI)%360)+360)%360)}));
const files=['src/dev.ts','src/main.ts','node_modules/proj4/lib/projections/etmerc.js','node_modules/proj4/lib/deriveConstants.js'];
const hashes=Object.fromEntries(files.map(f=>[f,createHash('sha256').update(readFileSync(new URL(f,root))).digest('hex')]));
const version=JSON.parse(readFileSync(new URL('node_modules/proj4/package.json',root))).version;
writeFileSync(new URL('rust/tests/fixtures/geo.json.gz',root),gzipSync(JSON.stringify({source:'actual proj4 WGS84 local tmerc from source main.ts/dev.ts; source save capture compass',version,hashes,cases,headings})));
console.log(`Exported ${cases.length} geographic frames, ${cases.reduce((n,c)=>n+c.forward.length+c.inverse.length,0)} projection pairs and ${headings.length} compass samples`);
