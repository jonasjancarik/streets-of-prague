// Read-only exact supplied-executable record. Never runs the binary or git.
export const RECORD_BYTES=1024;
const PREFIX=Buffer.from('SOP_NATIVE_BUILD_RECORD_V1\n'), END=Buffer.from('\nSOP_NATIVE_BUILD_RECORD_END\n');
const canonicalStart=Buffer.from('{"format":"sop-native-build/1"');
const token=s=>typeof s==='string'&&s.length>0&&s.length<=128&&/^[A-Za-z0-9._+-]+$/.test(s);
export function checkedBuildIdentity(v){
  const keys=['format','product','native','game','commit','dirty'];
  if(!v||typeof v!=='object'||Array.isArray(v)||Object.keys(v).length!==keys.length||keys.some(k=>!Object.hasOwn(v,k))||
    v.format!=='sop-native-build/1'||v.product!=='Streets of Prague Native'||!token(v.native))
    throw Error('invalid Native build identity schema');
  const unknown=v.game===null&&v.commit===null&&v.dirty===null;
  if(!unknown&&(!token(v.game)||typeof v.commit!=='string'||!/^[0-9a-f]{40}$/.test(v.commit)||typeof v.dirty!=='boolean'))
    throw Error('invalid Native source identity');
  return Object.fromEntries(keys.map(k=>[k,v[k]]));
}
export function nativeBuildRecord(value){
  const bytes=Buffer.from(JSON.stringify(checkedBuildIdentity(value)));
  if(PREFIX.length+bytes.length+1>=RECORD_BYTES-END.length)throw Error('Native identity record bound');
  const out=Buffer.alloc(RECORD_BYTES);PREFIX.copy(out);bytes.copy(out,PREFIX.length);END.copy(out,RECORD_BYTES-END.length);return out;
}
export function nativeBuildVersion(identity){
  return identity?`${identity.native} (game ${identity.game??'unknown'}; self-reported source)`:'unversioned: executable has no embedded build identity; identify it by sha256';
}
export function nativeBuildIdentity(bytes){
  let found=null,at=-1;
  while((at=bytes.indexOf(PREFIX,at+1))>=0){
    // Prefix constants alone are not records. A real record has this sealed
    // canonical schema prefix, fixed extent, zero padding and terminal marker.
    const begin=at+PREFIX.length;
    if(!bytes.subarray(begin,begin+canonicalStart.length).equals(canonicalStart))continue;
    if(found)throw Error('multiple Native build identity records');
    const end=at+RECORD_BYTES;
    if(end>bytes.length||!bytes.subarray(end-END.length,end).equals(END))throw Error('incomplete Native build identity record');
    const zero=bytes.indexOf(0,begin);
    if(zero<begin||zero>=end-END.length||bytes.subarray(zero,end-END.length).some(b=>b!==0))throw Error('Native build identity padding');
    const raw=bytes.subarray(begin,zero);
    // ASCII canonical JSON only; replacement-decoded data cannot authenticate.
    if(raw.some(b=>b>127))throw Error('Native build identity encoding');
    found=checkedBuildIdentity(JSON.parse(raw.toString('ascii')));
    if(!nativeBuildRecord(found).equals(bytes.subarray(at,end)))throw Error('noncanonical Native build identity record');
  }
  return found;
}
