// CPU compiled PRIMARY source functions, no browser/GPU launch. Full-circle
// pixel qualification stays in the separate Chrome fixture. Source cache only;
// no download/install and no dependency changes.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {resolve,join} from 'node:path';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const arg=name=>{const i=process.argv.indexOf(name);if(i<0||!process.argv[i+1])throw Error(name+' required');return process.argv[i+1];};
const sourceDir=resolve(arg('--source-dir')),compiler=resolve(arg('--compiler')),output=resolve(arg('--output-dir'));
const paths=['src/core/SkGeometry.cpp','src/core/SkGeometry.h','src/core/SkPointPriv.h'];
const source=Object.fromEntries(paths.map(p=>[p,readFileSync(join(sourceDir,'skia__'+p.replaceAll('/','__')),'utf8')]));
const expected={'src/core/SkGeometry.cpp':'0011e5054c4b3c7a5e2c2951c93a609019b0ff2b1d4f315b1961fdf9118523d6','src/core/SkGeometry.h':'0849e6bbe87e1bbae4bfc890d8ffb05870627d0736b6c5c83bcbb3b36fd0fe8b','src/core/SkPointPriv.h':'337cdbde10fc08d9238dc19b97ea0a3e9af0ff57f038c72377f2817ab4195e04'};
for(const p of paths)if(hash(source[p])!==expected[p])throw Error('pinned source mismatch '+p);
const config=readFileSync(join(sourceDir,'skia__config__SkUserConfig.h'),'utf8');
if(hash(config)!=='fadc9f4b6a5265745c94f16db9cd5a68e6c551fbf0af46ecb78f0586c0dbb244'||!config.includes('#define SK_SUPPORT_LEGACY_CONIC_CHOP'))throw Error('actual Chromium legacy config mismatch');
const text=source['src/core/SkGeometry.cpp'];
function body(signature){let start=text.indexOf(signature);if(start<0)throw Error(signature);let end=text.indexOf('{',start),depth=1;for(end++;depth;end++){if(text[end]==='{')depth++;else if(text[end]==='}')depth--;}return text.slice(start,end);}
const signatures=['static SkScalar subdivide_w_value(','void SkConic::chop(','static inline bool bad_conic_w(','int SkConic::computeQuadPOW2(','static bool between(','static SkPoint* subdivide(','int SkConic::chopIntoQuadsPOW2('];
const macro=text.slice(text.indexOf('#define AS_QUAD_ERROR_SETUP'),text.indexOf('void SkConic::computeAsQuadError'));
const preamble=`#include <algorithm>
#include <array>
#include <bit>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <iostream>
using SkScalar=float;
#define SK_RESTRICT
#define SkASSERT(...) do{}while(0)
#define SkDEBUGCODE(...)
constexpr float SK_ScalarHalf=.5f, SK_Scalar1=1;
float SkScalarSqrt(float x){return std::sqrt(x);}
float SkScalarInvert(float x){return 1/x;}
float SkScalarLog2(float x){return std::log2(x);}
int SkScalarCeilToInt(float x){return static_cast<int>(std::ceil(x));}
template<class...T>void SkDebugf(const char*,T...){}
bool SkIsFinite(float x){return std::isfinite(x);}
float SkDoubleToScalar(double x){return static_cast<float>(x);}
float SkTAbs(float x){return std::abs(x);}
struct SkPoint{float fX,fY;bool isFinite()const{return std::isfinite(fX)&&std::isfinite(fY);}};
struct float2{float x,y;float2(float s):x(s),y(s){} float2(float a,float b):x(a),y(b){}};
float2 operator+(float2 a,float2 b){return {a.x+b.x,a.y+b.y};}
float2 operator*(float2 a,float2 b){return {a.x*b.x,a.y*b.y};}
float2 operator*(float2 a,float b){return a*float2(b);}
float2 from_point(SkPoint p){return {p.fX,p.fY};}
SkPoint to_point(float2 p){return {p.x,p.y};}
float2 times_2(float2 p){return p+p;}
struct SkPointPriv{
static bool AreFinite(const SkPoint* p,int n){for(int i=0;i<n;i++)if(!std::isfinite(p[i].fX)||!std::isfinite(p[i].fY))return false;return true;}
static bool EqualsWithinTolerance(SkPoint p,SkPoint q){float x=p.fX-q.fX,y=p.fY-q.fY;return !(std::isfinite(x)&&std::isfinite(y)&&(x||y));}
};
struct SkConic{SkPoint fPts[3];float fW;static constexpr int kMaxConicToQuadPOW2=5;
void chop(SkConic*)const;int computeQuadPOW2(float)const;int chopIntoQuadsPOW2(SkPoint*,int)const;};
`;
const main=String.raw`
int main(){uint32_t b[7];while(std::cin>>b[0]>>b[1]>>b[2]>>b[3]>>b[4]>>b[5]>>b[6]){
SkConic c{{{std::bit_cast<float>(b[0]),std::bit_cast<float>(b[1])},{std::bit_cast<float>(b[2]),std::bit_cast<float>(b[3])},{std::bit_cast<float>(b[4]),std::bit_cast<float>(b[5])}},std::bit_cast<float>(b[6])};
int power=c.computeQuadPOW2(.25f);SkPoint points[65];int count=c.chopIntoQuadsPOW2(points,power);
std::cout<<"{\"power\":"<<power<<",\"count\":"<<count<<",\"points\":[";
for(int i=0;i<count*2+1;i++){if(i)std::cout<<',';std::cout<<'['<<std::bit_cast<uint32_t>(points[i].fX)<<','<<std::bit_cast<uint32_t>(points[i].fY)<<']';}std::cout<<"]}\n";
}}
`;
const cpp=preamble+macro+'\n'+signatures.map(body).join('\n')+main;
const cppPath=join(output,'source-conics.cpp'),exe=join(output,'source-conics.exe');writeFileSync(cppPath,cpp);
const flags=['-std=c++20','-O2','-ffp-contract=off','-static'];
const built=spawnSync(compiler,[...flags,cppPath,'-o',exe],{encoding:'utf8'});if(built.status!==0)throw Error(built.stderr);
const samples=[],seen=new Set(),f32bits=v=>{const b=Buffer.alloc(4);b.writeFloatLE(v);return b.readUInt32LE();};
function add(points,weight,name){const bits=[...points.flat().map(f32bits),f32bits(weight)],key=bits.join(',');if(!seen.has(key)){seen.add(key);samples.push({name,bits});}}
const circles=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/canvas-circles-audit.json.gz',root))));
for(const s of circles.samples.filter(s=>s.trace.route===3)){
const p=s.trace.points.map(p=>p.map(b=>{const x=Buffer.alloc(4);x.writeUInt32LE(b);return x.readFloatLE();}));
for(let i=0;i<4;i++)add(p.slice(i*2,i*2+3),Math.SQRT1_2,s.case+':quarter'+i);
}
// Adjacent representable radii around every source subdivision transition,
// at both signs/large centers and all four quarter orientations.
for(let power=0;power<5;power++){
 const boundary=.25*4**power/(Math.abs((Math.SQRT1_2-1)/(4*(1+Math.SQRT1_2)))*Math.SQRT2),bits=f32bits(boundary);
 for(let delta=-4;delta<=4;delta++){
  const b=Buffer.alloc(4);b.writeUInt32LE(bits+delta);const r=b.readFloatLE();
  for(const [cx,cy] of [[0,0],[.1,-.1],[4096.0005,-4096.0005]]){
   const p=[[cx+r,cy],[cx+r,cy+r],[cx,cy+r],[cx-r,cy+r],[cx-r,cy],[cx-r,cy-r],[cx,cy-r],[cx+r,cy-r],[cx+r,cy]];
   for(let i=0;i<4;i++)add(p.slice(i*2,i*2+3),Math.SQRT1_2,`power-boundary:${power}:${delta}:${cx}:quarter${i}`);
  }
 }
}
// General conic stress is private helper coverage, not public arbitrary-curves
// admission: exact monotonic repairs, huge weight pair-lines, and reverse Y.
for(const weight of [2**-149,1e-20,.001,.25,.707106781,1,2,100,1e20])for(const points of [[[0,0],[0,0],[8,8]],[[8,8],[8,0],[0,0]],[[0,0],[8192,-8192],[1,1]],[[4096,4096],[4096.0005,4096],[4096.001,4096.001]]])add(points,weight,'private-stress:'+weight);
const ran=spawnSync(exe,[],{input:samples.map(s=>s.bits.join(' ')).join('\n')+'\n',encoding:'utf8',maxBuffer:128*1024*1024});if(ran.status!==0)throw Error('source runner '+ran.status+' '+ran.stderr);
const results=ran.stdout.trim().split('\n').map(JSON.parse);if(results.length!==samples.length)throw Error('source trace count');samples.forEach((s,i)=>s.expected=results[i]);
const compilerVersion=spawnSync(compiler,['--version'],{encoding:'utf8'}).stdout.trim().split('\n')[0];
const value={scope:'private positive-finite conic helper; original pinned source functions compiled via minimal scalar/type adapter; not pixel or public Draw admission',revision:'3279352fdf1fbbd01a6dd024a52d3f178a6d5f07',chromium_config:'158.0.8127.89 skia/config/SkUserConfig.h SK_SUPPORT_LEGACY_CONIC_CHOP',config_sha256:hash(config),sources:expected,functions:signatures,adapter_sha256:hash(cpp),compiler:compilerVersion,flags,circle_raw_red_sha256:circles.raw_red_sha256,samples};
const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture 64MiB cap');writeFileSync(new URL('rust/tests/fixtures/canvas-conics-private.json.gz',root),gzipSync(bytes));
console.log(JSON.stringify({samples:samples.length,decoded_bytes:bytes.length,compressed_bytes:gzipSync(bytes).length,powers:results.reduce((o,r)=>(o[r.power]=(o[r.power]??0)+1,o),{})}));
