// Local Wilsonova service ramp experiment, December 19 Prague survey only.
// Usage: node scripts/trial-wilsonova-ramp.mjs original.tin.bin.gz new.tin.bin.gz
// Keep this tile out of production until the retaining edges, portal and
// complete pedestrian and vehicle approaches have been checked.
import {readFileSync,writeFileSync} from "node:fs"
import {gunzipSync,gzipSync} from "node:zlib"
import {createHash} from "node:crypto"
const [input,output]=process.argv.slice(2)
if(!input||!output)throw Error('supply the source and a new destination')
const raw=readFileSync(input)
if(createHash('sha256').update(raw).digest('hex')!=='db7622cc7efaef0d425674be2e727ea89054c95c922a84d9eb27d2e6c3f3e5c0')throw Error('different input')
const b=gunzipSync(raw), n=b.readUInt32LE(28),m=b.readUInt32LE(32),base=b.readFloatLE(24)
if(n!==8123||m!==91)throw Error('unexpected station TIN')
let changed=0,yq=0,max=0
const clamp=x=>Math.min(1,Math.max(0,x))
for(let i=0;i<n;i++){
 let x=b.readUInt16LE(44+2*i)*250/65535-2313.84,y=(yq+=b.readUInt16LE(44+2*n+2*i))*250/65535+2430.67
 if(b[44+6*n+i]!==0||b[44+7*n+i]!==0||y<=2452||y>=2493.5)continue
 // Project along the mapped tunnel approach. The terrain is the ramp,
 // not a hole to fill. Blend the grade into both ends and shoulders.
 let u=x+2237-(y-2495.24)*.404
 if(Math.abs(u)>3.05)continue
 const o=44+4*n+2*i,h=b.readUInt16LE(o)/100+base
 const weight=clamp((y-2452)/4)*clamp((2493.5-y)/3)*clamp((3.05-Math.abs(u))/.9)
 // Approximate grade from the sampled 209.25 m crest toward the 206 m
 // lower entrance, including the observed eastward cross slope.
 const target=209.25-(y-2452)*.079+.029*u
 const out=Math.round((h+(target-h)*weight-base)*100)
 const delta=Math.abs(b.readUInt16LE(o)-out)
 if(delta){b.writeUInt16LE(out,o);changed++;max=Math.max(max,delta)}
}
if(changed!==370||max!==118)throw Error('unexpected correction extent')
console.log({n,m,changed,maxDeltaCm:max})
writeFileSync(output,gzipSync(b),{flag:'wx'})
