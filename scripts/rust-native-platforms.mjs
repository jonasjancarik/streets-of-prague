// Finite host/binary adapters. These inspect bytes; they never execute an input.
export const WINDOWS_TARGET='x86_64-pc-windows-gnullvm';
export const UNIX_TARGETS=Object.freeze(['x86_64-unknown-linux-gnu','x86_64-apple-darwin','aarch64-apple-darwin']);
export function nativePlatform(target=WINDOWS_TARGET){
  if(target===WINDOWS_TARGET)return {target,os:'win32',arch:'x64',binary:'sop-native.exe',schema:'sop-windows-portable-preview/3'};
  if(!UNIX_TARGETS.includes(target))throw Error('unsupported Native package target');
  return {target,os:target.includes('apple')?'darwin':'linux',arch:target.startsWith('aarch64')?'arm64':'x64',binary:'sop-native',schema:'sop-unix-portable-preview/1'};
}
const check=(v,m)=>{if(!v)throw Error(`Native binary: ${m}`);};
const version=n=>`${n>>>16}.${n>>>8&255}.${n&255}`;
function cstring(bytes,at,end){check(at>=0&&at<end&&end<=bytes.length,'string range');const zero=bytes.indexOf(0,at);check(zero>=at&&zero<end&&zero-at<=4096,'bounded terminated string');const b=bytes.subarray(at,zero);check(!b.some(x=>x<32||x>126),'ASCII dependency name');return b.toString('ascii');}
function u64(bytes,at){const n=bytes.readBigUInt64LE(at);check(n<=BigInt(Number.MAX_SAFE_INTEGER),'64-bit extent');return Number(n);}
export function unixBinaryInfo(bytes,target){
  const platform=nativePlatform(target);check(platform.os!=='win32'&&Buffer.isBuffer(bytes)&&bytes.length>=64&&bytes.length<=512<<20,'bounded Unix executable');
  if(platform.os==='linux'){
    check(bytes.subarray(0,4).equals(Buffer.from([127,69,76,70]))&&bytes[4]===2&&bytes[5]===1&&bytes[6]===1,'ELF64 little-endian header');
    check([2,3].includes(bytes.readUInt16LE(16))&&bytes.readUInt16LE(18)===62&&bytes.readUInt32LE(20)===1,'ELF x86_64 executable');
    const ph=u64(bytes,32),size=bytes.readUInt16LE(54),count=bytes.readUInt16LE(56);check(size===56&&count>0&&count<=256&&ph+size*count<=bytes.length,'ELF program headers');
    const loads=[],dynamic=[],interpreters=[],buildIds=[];
    for(let i=0;i<count;i++){const p=ph+i*size,type=bytes.readUInt32LE(p),off=u64(bytes,p+8),address=u64(bytes,p+16),length=u64(bytes,p+32);check(off+length<=bytes.length,'ELF segment extent');
      check(Number.isSafeInteger(address+length),'ELF virtual extent');
      if(type===1)loads.push({off,address,length});if(type===2){check(length%16===0&&length/16<=65536,'ELF dynamic extent');for(let d=off;d<off+length;d+=16){const tag=u64(bytes,d);if(!tag)break;dynamic.push([tag,u64(bytes,d+8)]);}}
      if(type===3)interpreters.push(cstring(bytes,off,off+length));
      if(type===4){check(length<=16<<20,'ELF note extent');let n=off,records=0;
        while(n<off+length){check(n+12<=off+length&&++records<=65536,'ELF note header');const name=bytes.readUInt32LE(n),desc=bytes.readUInt32LE(n+4),kind=bytes.readUInt32LE(n+8);const data=n+12+Math.ceil(name/4)*4,next=data+Math.ceil(desc/4)*4;check(next<=off+length,'ELF note data');
          if(kind===3&&name===4&&bytes.subarray(n+12,n+16).equals(Buffer.from('GNU\0'))){check(desc<=128&&buildIds.length<256,'ELF build-id bound');buildIds.push(bytes.subarray(data,data+desc).toString('hex'));}n=next;}}
    }
    const value=tag=>{const a=dynamic.filter(x=>x[0]===tag);check(a.length===1,'ELF unique dynamic string table');return a[0][1];};
    let needed=[],rpaths=[];
    if(dynamic.length){const addr=value(5),len=value(10),load=loads.find(l=>addr>=l.address&&addr+len<=l.address+l.length);check(load&&len<=16<<20,'ELF mapped dynamic strings');const at=load.off+addr-load.address;
      for(const [tag,n]of dynamic)if([1,15,29].includes(tag)){check(n<len&&needed.length+rpaths.length<4096,'ELF string offset/count');(tag===1?needed:rpaths).push(cstring(bytes,at+n,at+len));}}
    check(interpreters.length<=1,'ELF interpreter count');
    return {format:'ELF64',machine:'x64',needed,rpaths,interpreter:interpreters[0]??null,buildIds};
  }
  check(bytes.readUInt32LE(0)===0xfeedfacf,'thin Mach-O64 little-endian header (universal/fat is not admitted)');
  const cpu=bytes.readUInt32LE(4),machine=cpu===0x01000007?'x64':cpu===0x0100000c?'arm64':'unsupported';check(machine===platform.arch&&bytes.readUInt32LE(12)===2,'Mach-O target/execute type');
  const count=bytes.readUInt32LE(16),size=bytes.readUInt32LE(20);check(count<=4096&&size<=16<<20&&32+size<=bytes.length,'Mach-O load commands');
  const needed=[],rpaths=[],minimum=[],interpreters=[],uuids=[];let at=32;
  for(let i=0;i<count;i++){check(at+8<=32+size,'Mach-O command header');const cmd=bytes.readUInt32LE(at),len=bytes.readUInt32LE(at+4);check(len>=8&&len%8===0&&at+len<=32+size,'Mach-O command extent');
    if([0xc,0x20,0x80000018,0x8000001f,0x80000023].includes(cmd)){check(len>=24,'Mach-O dylib command');const off=bytes.readUInt32LE(at+8);check(off>=24&&off<len,'Mach-O dylib string offset');needed.push(cstring(bytes,at+off,at+len));}
    if(cmd===0xe){check(len>=16,'Mach-O dyld command');const off=bytes.readUInt32LE(at+8);check(off>=12&&off<len,'Mach-O dyld offset');interpreters.push(cstring(bytes,at+off,at+len));}
    check(cmd!==0x27,'embedded Mach-O dynamic-linker environment refused');
    if(cmd===0x1b){check(len===24&&uuids.length===0,'Mach-O UUID extent/count');uuids.push(bytes.subarray(at+8,at+24).toString('hex'));}
    if(cmd===0x8000001c){check(len>=16,'Mach-O rpath command');const off=bytes.readUInt32LE(at+8);check(off>=12&&off<len,'Mach-O rpath offset');rpaths.push(cstring(bytes,at+off,at+len));}
    if(cmd===0x32){check(len>=24&&bytes.readUInt32LE(at+8)===1,'Mach-O macOS build platform');minimum.push({minimumOS:version(bytes.readUInt32LE(at+12)),sdk:version(bytes.readUInt32LE(at+16))});}
    if(cmd===0x24){check(len>=16,'Mach-O minimum version');minimum.push({minimumOS:version(bytes.readUInt32LE(at+8)),sdk:version(bytes.readUInt32LE(at+12))});}
    at+=len;
  }
  check(at===32+size&&minimum.length===1&&interpreters.length<=1,'Mach-O exact load commands and one macOS minimum');
  return {format:'Mach-O64',machine,needed,rpaths,interpreter:interpreters[0]??null,uuid:uuids[0]??null,...minimum[0]};
}
// System prerequisites are reported, never copied from the build host. Runtime
// dlopen/driver/audio availability still needs the actual clean-machine gate.
export function unixImportProblems(info){
  const linux=/^(?:lib(?:c|m|dl|pthread|rt|gcc_s|stdc\+\+|asound|udev|wayland-client|wayland-cursor|wayland-egl|xkbcommon|X11|X11-xcb|xcb|Xcursor|Xrandr|Xi|Xinerama|Xfixes|Xrender|Xext|GL|EGL|vulkan)\.so(?:\.[0-9]+)*|ld-linux-x86-64\.so\.2)$/;
  const mac=/^(?:\/usr\/lib\/lib[A-Za-z0-9_.+-]+\.dylib|\/System\/Library\/Frameworks\/[A-Za-z0-9_.+-]+\.framework\/(?:Versions\/[A-Za-z0-9_.+-]+\/)?(?:Frameworks\/[A-Za-z0-9_.+-]+\.framework\/(?:Versions\/[A-Za-z0-9_.+-]+\/)?){0,3}[A-Za-z0-9_.+-]+)$/;
  const problems=info.needed.filter(n=>n.split('/').includes('..')||!(info.format==='ELF64'?linux:mac).test(n)).map(n=>`non-system dependency: ${n}`);
  if(info.rpaths.length)problems.push('embedded runtime search paths are not admitted');
  if(info.format==='ELF64'&&info.interpreter!==null&&!['/lib64/ld-linux-x86-64.so.2','/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2'].includes(info.interpreter))problems.push('unapproved ELF interpreter');
  if(info.format==='Mach-O64'&&info.interpreter!==null&&info.interpreter!=='/usr/lib/dyld')problems.push('unapproved Mach-O interpreter');
  return problems;
}
export const launcherFile=(file,target)=>nativePlatform(target).os==='win32'?file:file.replace(/\.cmd$/,nativePlatform(target).os==='darwin'?'.command':'.sh');
export function posixLauncher(launcher,args){
  check(args.every(a=>typeof a==='string'&&!/[\x00-\x1f]/.test(a)),'launcher arguments');
  const quote=s=>`'${s.replaceAll("'", "'\\''")}'`;
  return ['#!/bin/sh',`# Streets of Prague Native preview: ${launcher.title}.`,'set -eu','CDPATH= cd -- "$(dirname -- "$0")"','mkdir -p profile',`exec ./sop-native ${args.map(quote).join(' ')} "$@" >profile/last-run.log 2>&1`,''].join('\n');
}
