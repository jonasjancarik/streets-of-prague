// Actual pinned SkAnalyticQuadraticEdge function bodies, CPU-only scalar/type
// adapter. No browser, GPU, renderer admission or native frame measurements.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {resolve,join} from 'node:path';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const quantumOnly=process.argv.includes('--quantum-fixture');
const arg=name=>{const i=process.argv.indexOf(name);if(i<0||!process.argv[i+1])throw Error(name+' required');return process.argv[i+1];};
const dir=resolve(arg('--source-dir')),compiler=resolve(arg('--compiler')),out=resolve(arg('--output-dir'));
const expected={'src/core/SkAnalyticEdge.cpp':'37e8b5d840de18358b97aab4aebc51f7901c1ebd1fb6507eec26219adfde53b1','src/core/SkAnalyticEdge.h':'ef84bb3acf42b8a9fb891f745b53eba319777dd30823e719f983d6c27920c7a7','include/private/SkFixed.h':'0e70e9096a31bcee59712ec60fe59f695b52bf8b23453759334914d725409507','src/core/SkFDot6.h':'ff664c8293a286356b328079a3f75aa4d07e22d140e26cdd148bfcb37d062ced'};
const source=Object.fromEntries(Object.keys(expected).map(p=>[p,readFileSync(join(dir,'skia__'+p.replaceAll('/','__')),'utf8')]));
for(const [p,s]of Object.entries(source))if(hash(s)!==expected[p])throw Error('pinned source mismatch '+p);
const config=readFileSync(join(dir,'skia__config__SkUserConfig.h'),'utf8'),build=readFileSync(join(dir,'chromium__skia__BUILD.gn'),'utf8');
if(hash(config)!=='fadc9f4b6a5265745c94f16db9cd5a68e6c551fbf0af46ecb78f0586c0dbb244'||hash(build)!=='d0df40fdd6e3f5d28d2c4df71f4ccfa8b5e5e7ee31a36e1561ee6a0b34896ca4')throw Error('pinned Chromium configuration mismatch');
if(config.includes('#define SK_RASTERIZE_EVEN_ROUNDING')||config.includes('#define SK_LEGACY_ALPHA_RUNS')||build.includes('SK_RASTERIZE_EVEN_ROUNDING')||build.includes('SK_LEGACY_ALPHA_RUNS'))throw Error('configured rounding/alpha branch changed');
function body(text,signature){const start=text.indexOf(signature);if(start<0)throw Error(signature);let end=text.indexOf('{',start),depth=1;for(end++;depth;end++){if(text[end]==='{')depth++;else if(text[end]==='}')depth--;}return text.slice(start,end);}
const signatures=['static inline SkFixed quick_inverse(','static inline SkFixed quick_div(','static SkAnalyticEdge::Winding swap_winding(','bool SkAnalyticEdge::updateLine(','static inline SkFDot6 cheap_distance(','static inline int diff_to_shift(','static inline SkFixed SkFDot6ToFixedDiv2(','bool SkAnalyticQuadraticEdge::setQuadraticWithoutUpdate(','bool SkAnalyticQuadraticEdge::setQuadratic(','bool SkAnalyticQuadraticEdge::updateQuadratic('];
const header=source['src/core/SkAnalyticEdge.h'];
const preamble=`#include <algorithm>
#include <array>
#include <bit>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <iterator>
#include <type_traits>
using SkFixed=int32_t;using SkFDot6=int32_t;
constexpr int kInverseTableSize=1024,MAX_COEFF_SHIFT=6,SK_Fixed1=65536,SK_MaxS32=INT32_MAX,SK_MinS32=INT32_MIN;
#define SkASSERT(...) do{}while(0)
#define SkASSERTF(...) do{}while(0)
template<class T>T SkLeftShift(T v,int s){return static_cast<T>(static_cast<std::make_unsigned_t<T>>(v)<<s);}
int32_t SkAbs32(int32_t x){return std::abs(x);}
int SkCLZ(int32_t x){return std::countl_zero(static_cast<uint32_t>(x));}
int8_t SkToS8(int x){return static_cast<int8_t>(x);}
uint8_t SkToU8(int x){return static_cast<uint8_t>(x);}
int32_t SkFixedToFDot6(int32_t x){return x>>10;}
int32_t SkFDot6ToFixed(int32_t x){return SkLeftShift(x,10);}
int32_t SkFDot6Round(int32_t x){return (x+32)>>6;}
int32_t SkFDot6Div(int32_t a,int32_t b){return static_cast<int32_t>(std::clamp<int64_t>((static_cast<int64_t>(a)*65536)/b,INT32_MIN,INT32_MAX));}
int32_t SkFixedDiv(int32_t a,int32_t b){return SkFDot6Div(a,b);}
int32_t SkFixedMul(int32_t a,int32_t b){return static_cast<int32_t>((static_cast<int64_t>(a)*b)>>16);}
int32_t SkFixedRoundToFixed(int32_t x){return static_cast<int32_t>(static_cast<uint32_t>(x+32768)&0xffff0000);}
int32_t Sk32_sat_add(int32_t a,int32_t b){return static_cast<int32_t>(std::clamp<int64_t>(static_cast<int64_t>(a)+b,INT32_MIN,INT32_MAX));}
int32_t Sk64_pin_to_s32(int64_t x){return static_cast<int32_t>(std::clamp<int64_t>(x,INT32_MIN,INT32_MAX));}
struct SkPoint{float fX,fY;};
struct SkAnalyticEdge{
enum class Type:int8_t{kLine,kQuad,kCubic};enum class Winding:int8_t{kCW=1,kCCW=-1};
SkFixed fX,fDX,fUpperX,fY,fUpperY,fLowerY,fDY;Type fEdgeType;int8_t fCurveCount;uint8_t fCurveShift;Winding fWinding;
static constexpr int kDefaultAccuracy=2;
${body(header,'static inline SkFixed SnapY(')}
${body(header,'inline void goY(SkFixed y)')}
bool updateLine(SkFixed,SkFixed,SkFixed,SkFixed,SkFixed);
};
struct SkAnalyticQuadraticEdge:SkAnalyticEdge{
SkFixed fQx,fQy,fQDx,fQDy,fQDDx,fQDDy,fQLastX,fQLastY,fSnappedX,fSnappedY;
bool setQuadraticWithoutUpdate(const SkPoint*,int);bool setQuadratic(const SkPoint*);bool updateQuadratic();
${body(header,'inline void keepContinuous()')}
};
`;
const main=String.raw`
void state(const SkAnalyticQuadraticEdge&e){
std::array<int64_t,21>a={e.fX,e.fDX,e.fUpperX,e.fY,e.fUpperY,e.fLowerY,e.fDY,static_cast<int8_t>(e.fWinding),e.fQx,e.fQy,e.fQDx,e.fQDy,e.fQDDx,e.fQDDy,e.fQLastX,e.fQLastY,e.fSnappedX,e.fSnappedY,e.fCurveCount,e.fCurveShift,
e.fCurveCount>0 && (SkAbs32(e.fQDx)>>1)>=(SkAbs32(e.fQDDx)) && (SkAbs32(e.fQDy)>>1)>=(SkAbs32(e.fQDDy)) && ((e.fQDy-e.fQDDy)>>e.fCurveShift)>=SK_Fixed1};
std::cout<<'[';for(size_t i=0;i<a.size();i++){if(i)std::cout<<',';std::cout<<a[i];}std::cout<<']';}
int main(){uint32_t b[6];int mode;while(std::cin>>b[0]>>b[1]>>b[2]>>b[3]>>b[4]>>b[5]>>mode){
SkPoint p[3]={{std::bit_cast<float>(b[0]),std::bit_cast<float>(b[1])},{std::bit_cast<float>(b[2]),std::bit_cast<float>(b[3])},{std::bit_cast<float>(b[4]),std::bit_cast<float>(b[5])}};
SkAnalyticQuadraticEdge e{};bool accepted=e.setQuadratic(p);std::cout<<"{\"accepted\":"<<(accepted?"true":"false")<<",\"states\":[";
if(accepted){std::cout<<"{\"advance\":null,\"values\":";state(e);std::cout<<'}';int steps=0;
while(e.fCurveCount>0){if(++steps>64)return 3;int y=e.fLowerY;if(mode){e.goY(y);e.keepContinuous();}bool ok=e.updateQuadratic();std::cout<<",{\"advance\":";if(mode)std::cout<<y;else std::cout<<"null";std::cout<<",\"ok\":"<<(ok?"true":"false")<<",\"values\":";state(e);std::cout<<'}';if(!ok)break;}}
std::cout<<"]}\n";}}
`;
const cpp=preamble+signatures.map(s=>body(source['src/core/SkAnalyticEdge.cpp'],s)).join('\n')+main;
const cppPath=join(out,'source-quadratic-edges.cpp'),exe=join(out,'source-quadratic-edges.exe'),flags=['-std=c++20','-O2','-ffp-contract=off','-static'];writeFileSync(cppPath,cpp);
const built=spawnSync(compiler,[...flags,cppPath,'-o',exe],{encoding:'utf8'});if(built.status!==0)throw Error(built.stderr);
const fixture=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/canvas-conics-private.json.gz',root)))),samples=[],seen=new Set();
const bits=v=>{const b=Buffer.alloc(4);b.writeFloatLE(v);return b.readUInt32LE();},float=n=>{const b=Buffer.alloc(4);b.writeUInt32LE(n);return b.readFloatLE();};
function add(p,name){if(p.flat().some(b=>quantumOnly?(Math.trunc(float(b)*256)<0||Math.trunc(float(b)*256)>4096*256):(float(b)<0||float(b)>4096)))return;const y=p.map(p=>Math.trunc(float(p[1])*256));if(!((y[0]<=y[1]&&y[1]<=y[2])||(y[0]>=y[1]&&y[1]>=y[2])))return;const key=p.flat().join(',');if(seen.has(key))return;seen.add(key);for(const mode of [0,1])samples.push({name,bits:p.flat(),mode});}
for(let k=0;k<fixture.samples.length;k++){const s=fixture.samples[k];if(k%43!==0&&!s.name.startsWith('power-boundary:')&&!s.name.startsWith('private-stress:'))continue;for(let i=0;i<s.expected.count;i++)add(s.expected.points.slice(i*2,i*2+3),s.name+':quad'+i);}
for(const dy of [0,1/512,.124999,.125,.249999,.25,.5,1,1.999,2,2.001,16,100])for(const dx of [0,.001,.01,1,100,2000])for(const reverse of [false,true]){
const p=[[16,16],[16+dx*.2,16+dy*.7],[16+dx,16+dy]];if(reverse)p.reverse();add(p.map(p=>p.map(bits)),`edge-boundary:${dy}:${dx}:${reverse}`);}
if(quantumOnly){samples.length=0;seen.clear();for(const edge of [0,4096])for(const d of [-1/512,-1/1048576,0,1/1048576,1/512])for(const axis of [0,1])for(const reverse of [false,true]){
const p=axis===0?[[edge+d,16],[edge+d,20],[edge,24]]:edge===0?[[16,d],[20,d],[24,4]]:[[16,4092],[20,4096+d],[24,4096+d]];if(reverse)p.reverse();add(p.map(p=>p.map(bits)),`source-quantum:${edge}:${d}:${axis}:${reverse}`);}}
const ran=spawnSync(exe,[],{input:samples.map(s=>s.bits.join(' ')+' '+s.mode).join('\n')+'\n',encoding:'utf8',maxBuffer:128*1024*1024});if(ran.status!==0)throw Error('source runner '+ran.status+' '+ran.stderr);
const results=ran.stdout.trim().split('\n').map(JSON.parse);if(results.length!==samples.length)throw Error('trace count');samples.forEach((s,i)=>s.expected=results[i]);
const value={scope:'private configured analytic quadratic setup/update; actual source functions via minimal scalar/type adapter, not AA/renderer admission',revision:'3279352fdf1fbbd01a6dd024a52d3f178a6d5f07',sources:expected,configuration:{chromium:'158.0.8127.89',user_config_sha256:hash(config),build_gn_sha256:hash(build),SK_RASTERIZE_EVEN_ROUNDING:false,SK_LEGACY_ALPHA_RUNS:false},functions:signatures,adapter_sha256:hash(cpp),compiler:spawnSync(compiler,['--version'],{encoding:'utf8'}).stdout.trim().split('\n')[0],flags,samples};
const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture 64MiB cap');writeFileSync(new URL(quantumOnly?'rust/tests/fixtures/canvas-quadratic-quantum-boundaries.json.gz':'rust/tests/fixtures/canvas-quadratic-edges-private.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({samples:samples.length,states:results.reduce((n,r)=>n+r.states.length,0),decoded_bytes:bytes.length,compressed_bytes:gzipSync(bytes).length}));
