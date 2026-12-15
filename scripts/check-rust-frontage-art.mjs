// Actual Windows generator fixtures: finite copies, no checkout/profile mutation.
import {zone} from './rust-street-art.mjs';
import {inventory} from './rust-house-art.mjs';
import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,copyFileSync,readFileSync,writeFileSync,existsSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
const root=resolve(import.meta.dirname,'..'),hash=b=>createHash('sha256').update(b).digest('hex');
// A street corner can mount on either side of a district or borough edge.
const square={box:[0,0,100,100],rings:[[0,0,100,0,100,100,0,100]]};
assert.equal(zone(square,50,50,20),1);
assert.equal(zone(square,-20,50,20),2);
assert.equal(zone(square,20,50,20),2);
assert.equal(zone(square,50,121,20),0);
assert.equal(zone({...square,rings:[...square.rings,[30,30,70,30,70,70,30,70]]},50,50,5),0);
if(process.platform!=='win32'){console.log('SKIP: actual Windows installed-font generator fixture required');process.exit(0);}
const parent=join(root,'.codex-attachments');mkdirSync(parent,{recursive:true});
const out=mkdtempSync(join(parent,'frontage-eol-fixtures-')),profile=readFileSync(join(root,'rust/assets/frontage-art-profile-v1.json')),pins=JSON.parse(profile),rows=[];
const inputs={house:'houseNumbers.ts',street:'streetPlates.ts'};
function make(name,eol='lf'){
 const dir=join(out,name);for(const path of ['scripts','src','rust/assets','data'])mkdirSync(join(dir,path),{recursive:true});
 copyFileSync(join(root,'scripts/rust-generate-frontage-art.ps1'),join(dir,'scripts/rust-generate-frontage-art.ps1'));
 writeFileSync(join(dir,'rust/assets/frontage-art-profile-v1.json'),profile);
 for(const source of Object.values(inputs)){let text=readFileSync(join(root,'src',source),'utf8').replace(/\r\n/g,'\n');if(eol==='crlf')text=text.replace(/\n/g,'\r\n');writeFileSync(join(dir,'src',source),text);}
 writeFileSync(join(dir,'requests.json'),JSON.stringify([{role:'house',text:'84'}]));return dir;
}
function run(dir,ok=true,extra=[]){
 const result=spawnSync('powershell.exe',['-NoProfile','-ExecutionPolicy','Bypass','-File',join(dir,'scripts/rust-generate-frontage-art.ps1'),'-Requests',join(dir,'requests.json'),'-Data',join(dir,'data'),...extra],{encoding:'utf8',windowsHide:true,timeout:60000,maxBuffer:1024*1024});
 const log=(result.stdout??'')+(result.stderr??'');writeFileSync(join(dir,'run-'+rows.length+'.log'),log);assert(!result.error,result.error?.message);assert.equal(result.status===0,ok,log);
 assert.deepEqual(readFileSync(join(dir,'rust/assets/frontage-art-profile-v1.json')),profile,'generator changed pinned profile');
 rows.push({fixture:dir.slice(out.length+1),passed:true,exit:result.status});return log;
}
const key=text=>hash(Buffer.from('house\0'+text));
for(const encoding of ['lf','crlf']){
 const dir=make(encoding,encoding);run(dir);const bank=join(dir,'data/native-frontage-art'),path=join(bank,key('84')+'.json'),bytes=readFileSync(path),art=JSON.parse(bytes),index=JSON.parse(readFileSync(join(bank,'index.json'))),entry=index.artworks.find(r=>r.key===key('84'));
 assert.equal(art.sourceSha256,pins.house.sourceSha256);assert.equal(art.sourceBytesSha256,hash(readFileSync(join(dir,'src/houseNumbers.ts'))));assert.equal(art.sourceByteEvidence.actualEncoding,encoding);assert.equal(art.sourceByteEvidence.byteEquivalence,'exact-known-LF-CRLF-pair');
 for(const role of Object.keys(inputs)){assert.deepEqual(index.sources[role],pins[role]);assert.equal(index.sourceByteEvidence[role].sourceSha256,pins[role].sourceSha256);assert.equal(index.sourceByteEvidence[role].sourceBytesSha256,hash(readFileSync(join(dir,'src',inputs[role]))));assert.equal(index.sourceByteEvidence[role].actualEncoding,encoding);}
 writeFileSync(join(dir,'requests.json'),JSON.stringify([{role:'house',text:'84'},{role:'house',text:'3'}]));run(dir);
 assert.deepEqual(readFileSync(path),bytes,'existing whole artwork bytes changed');assert.deepEqual(JSON.parse(readFileSync(join(bank,'index.json'))).artworks.find(r=>r.key===key('84')),entry,'existing inventory entry changed');
 assert(existsSync(join(bank,key('3')+'.json')));
 const data=join(dir,'data'),cells=join(data,'addresses');
 mkdirSync(cells);
 writeFileSync(join(data,'index.json'),'{}');
 writeFileSync(join(data,'addresses.json'),JSON.stringify({cell:500,cells:['-1_0','0_0']}));
 writeFileSync(join(cells,'-1_0.json'),JSON.stringify([[0,0,0,0,'84','3241']]));
 writeFileSync(join(cells,'0_0.json'),JSON.stringify([[0,0,0,0,'3241','10a'],[0,0,0,0,'','3']]));
 const report=inventory(data);
 assert.equal(report.distinct_house_texts,4);
 assert.deepEqual(report.requests,[{role:'house',text:'10a'},{role:'house',text:'3241'}]);
 writeFileSync(join(dir,'requests.json'),JSON.stringify(report));run(dir);
 assert.deepEqual(inventory(data).requests,[]);
 assert.deepEqual(readFileSync(path),bytes);
 writeFileSync(join(bank,key('3241')+'.json'),'{}');
 assert.throws(()=>inventory(data),assert.AssertionError);
 writeFileSync(join(data,'addresses.json'),JSON.stringify({cell:500,cells:['../escape']}));
 assert.throws(()=>inventory(data),assert.AssertionError);
}
for(const kind of ['unknown-source','unknown-font','unknown-role','profile-regeneration']){
 const dir=make(kind);
 if(kind==='unknown-source'){const path=join(dir,'src/houseNumbers.ts'),bytes=readFileSync(path);bytes[0]^=1;writeFileSync(path,bytes);}
 if(kind==='unknown-font'){const bad=JSON.parse(profile);bad.house.fontSha256='0'.repeat(64);writeFileSync(join(dir,'rust/assets/frontage-art-profile-v1.json'),JSON.stringify(bad));}
 if(kind==='unknown-role')writeFileSync(join(dir,'requests.json'),JSON.stringify([{role:'HOUSE',text:'84'}]));
 const before=readFileSync(join(dir,'rust/assets/frontage-art-profile-v1.json'));if(kind==='unknown-font')writeFileSync(join(dir,'profile.expected.json'),before);
 const result=spawnSync('powershell.exe',['-NoProfile','-ExecutionPolicy','Bypass','-File',join(dir,'scripts/rust-generate-frontage-art.ps1'),'-Requests',join(dir,'requests.json'),'-Data',join(dir,'data'),...(kind==='profile-regeneration'?['-RegenerateProfile']:[])],{encoding:'utf8',windowsHide:true,timeout:60000,maxBuffer:1024*1024});
 writeFileSync(join(dir,'refusal.log'),(result.stdout??'')+(result.stderr??''));assert(!result.error);assert.notEqual(result.status,0);assert(!existsSync(join(dir,'data/native-frontage-art')),'refused input wrote data');assert.deepEqual(readFileSync(join(dir,'rust/assets/frontage-art-profile-v1.json')),before);rows.push({fixture:kind,passed:true,exit:result.status});
}
writeFileSync(join(out,'result.json'),JSON.stringify({passed:true,source_profile_sha256:hash(profile),source_script_sha256:hash(readFileSync(join(root,'scripts/rust-generate-frontage-art.ps1'))),rows},null,2));
console.log(JSON.stringify({passed:true,generator_runs:rows.length,known_encodings:2,kept_art_and_entries:2,prewrite_refusals:4,out}));
