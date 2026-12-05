import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {createHash} from 'node:crypto';
const file='src/charlesBridge.json',raw=readFileSync(file),data=JSON.parse(raw),points=data.piers.flatMap(p=>p.outline);
const hash=createHash('sha256').update(raw).digest('hex');
const text='// Generated from Source '+file+' SHA256 '+hash+'. No substitute geometry.\n'+
'pub const FIRST_BASE:[f64;2]='+JSON.stringify(data.piers[0].base[0])+';\n'+
'pub const PIER_POINTS:&[[f64;2]]=&'+JSON.stringify(points)+';\n';
mkdirSync('rust/assets',{recursive:true});if(process.argv.includes('--check')){if(readFileSync('rust/assets/charles-arches-placement.rs','utf8').replaceAll('\r\n','\n')!==text)throw Error('Source Charles placement artifact is stale');}else writeFileSync('rust/assets/charles-arches-placement.rs',text);console.log(JSON.stringify({source:file,sha256:hash,points:points.length,bytes:text.length}));
