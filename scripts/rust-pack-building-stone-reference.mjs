// Offline packaging of a completed, root-owned source capture. Never starts GPU.
import {readFileSync,writeFileSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {createHash} from 'node:crypto';
import {gzipSync,gunzipSync} from 'node:zlib';
const root=new URL('../',import.meta.url),args=process.argv.slice(2),at=args.indexOf('--evidence');
if(at<0||!args[at+1])throw Error('--evidence <completed source capture> required');
const directory=resolve(args[at+1]),hash=b=>createHash('sha256').update(b).digest('hex');
function read(path,cap){const b=readFileSync(path);if(b.length>cap)throw Error('source artifact byte cap');return b;}
const reportBytes=read(join(directory,'source-stone-reference.json'),32*1024*1024),report=JSON.parse(reportBytes);
if(report.session_complete!==true||report.gpu_qualified!==false||report.backend?.is_webgpu!==true||report.backend.exact_device_identity!==true||report.backend.wgsl_checked!==true||report.backend.uniform_uploads_observed!==true||report.errors.length||report.page_errors.length||report.browser_messages.some(x=>['warning','error'].includes(x.type))||report.jobs.length!==130||new Set(report.jobs.map(j=>j.name)).size!==130)throw Error('incomplete/unqualified source backend observation');
for(const[path,sha]of Object.entries(report.reference_helper_hashes??{}))if(hash(read(new URL(path,root),4*1024*1024))!==sha)throw Error('reference helper changed: '+path);
if(Object.keys(report.reference_helper_hashes??{}).length!==7)throw Error('full helper provenance required');
const gatesPath=new URL('rust/tests/fixtures/building-stone-gpu-gates.json',root),gatesBytes=Buffer.from(read(gatesPath,64*1024).toString('utf8').replaceAll('\r\n','\n')),gates=JSON.parse(gatesBytes);
if(gates.source_capture!=='stone-source-1796040500')throw Error('frozen source capture changed');
const programs={},jobs=[];let rawBytes=0,gradeBytes=0;
for(const job of report.jobs){
 if(!/^wall-\d\d-[0-2]-[a-z_-]+$/.test(job.name)||job.repeat_exact!==true)throw Error('source job identity/repeat');
 const capture=JSON.parse(read(join(directory,job.name+'.json'),4*1024*1024));
 if(capture.repeat_uniform_bytes_exact!==true||capture.extent[0]!==128||capture.extent[1]!==128)throw Error('source draw dimensions/uniform repeat');
 const shaders={};for(const[stage,code]of Object.entries(capture.shaders)){const sha=hash(Buffer.from(code));if(stage==='vertexShader'&&!/@vertex\b/.test(code)||stage==='fragmentShader'&&!/@fragment\b/.test(code)||code.includes('#version'))throw Error('source WGSL required');programs[sha]??=code;shaders[stage]=sha;}
 const raw=read(join(directory,job.name+'.raw'),128*128*16),expected=128*128*(capture.kind==='hdr'?8:16);if(raw.length!==expected||raw.length!==job.bytes)throw Error('source raw extent');rawBytes+=raw.length;if(rawBytes>48*1024*1024)throw Error('source raw aggregate cap');
 const record={...capture,shaders},entry={name:job.name,capture:record,raw_sha256:hash(raw),raw_base64:raw.toString('base64')};
 if(capture.kind==='hdr'){const name=job.name+'-cpu-grade.rgba',grade=read(join(directory,name),128*128*4),attested=report.cpu_grade.find(x=>x.file===name);if(grade.length!==128*128*4||!attested||hash(grade)!==attested.sha256)throw Error('source independent grade attestation');gradeBytes+=grade.length;if(gradeBytes>12*1024*1024)throw Error('source grade aggregate cap');entry.encoded_sha256=hash(grade);entry.encoded_base64=grade.toString('base64');}
 jobs.push(entry);
}
if(rawBytes!==report.saved_raw_bytes||gradeBytes!==report.cpu_grade_bytes)throw Error('source aggregate accounting');
const fixture={version:1,source_capture:gates.source_capture,source_report_sha256:hash(reportBytes),gates_sha256:hash(gatesBytes),gates_hash_encoding:'UTF-8 source JSON with CRLF normalized to LF; numeric comparison rules unchanged',gates,packer_sha256:hash(readFileSync(new URL(import.meta.url))),qualification:'Completed original source WebGPU reference only. Frozen comparison policy precedes native kit; native/world/device/performance acceptance remains separate.',report,programs,jobs};
const bytes=Buffer.from(JSON.stringify(fixture));if(bytes.length>64*1024*1024)throw Error('reference inflation cap');
const destination=new URL('rust/tests/fixtures/building-stone-source-gpu.json.gz',root);
if(args.includes('--check')){if(!bytes.equals(gunzipSync(readFileSync(destination))))throw Error('source reference bundle changed');}else writeFileSync(destination,gzipSync(bytes));
console.log(JSON.stringify({jobs:jobs.length,programs:Object.keys(programs).length,decoded_bytes:bytes.length,gzip_bytes:readFileSync(destination).length,source_raw_bytes:rawBytes,source_grade_bytes:gradeBytes,sha256:hash(bytes),native_qualified:false}));
