// CPU-only pinned primary SkGeometry/SkEdgeClipper bodies, minimal type adapter.
// Private curve prerequisite; no browser or renderer activation.
import {readFileSync,writeFileSync} from 'node:fs';
import {gzipSync,gunzipSync} from 'node:zlib';
import {createHash} from 'node:crypto';
import {spawnSync} from 'node:child_process';
import {resolve,join} from 'node:path';
const root=new URL('../',import.meta.url),hash=b=>createHash('sha256').update(b).digest('hex');
const arg=name=>{const i=process.argv.indexOf(name);if(i<0||!process.argv[i+1])throw Error(name+' required');return process.argv[i+1];};
const dir=resolve(arg('--source-dir')),compiler=resolve(arg('--compiler')),out=resolve(arg('--output-dir'));
const expected={'src/core/SkGeometry.cpp':'0011e5054c4b3c7a5e2c2951c93a609019b0ff2b1d4f315b1961fdf9118523d6','src/core/SkEdgeClipper.cpp':'0282c8fb2df9be39f599622fc68549e2f0fdfba390be5d71c4f63bb65661d88c'};
const source=Object.fromEntries(Object.keys(expected).map(p=>[p,readFileSync(join(dir,'skia__'+p.replaceAll('/','__')),'utf8')]));for(const[p,s]of Object.entries(source))if(hash(s)!==expected[p])throw Error('pinned source mismatch '+p);
function body(text,signature){const start=text.indexOf(signature);if(start<0)throw Error(signature);let end=text.indexOf('{',start),depth=1;for(end++;depth;end++){if(text[end]==='{')depth++;else if(text[end]==='}')depth--;}return text.slice(start,end);}
const geometry=['int is_not_monotonic(','int valid_unit_divide(','int return_check_zero(','int SkFindUnitQuadRoots(','static inline float2 interp(','void SkChopQuadAt(','static inline void flatten_double_quad_extrema(','int SkChopQuadAtYExtrema(','int SkChopQuadAtXExtrema('];
const clipping=['static bool quick_reject(','static inline void clamp_le(','static inline void clamp_ge(','static bool sort_increasing_Y(','static bool chopMonoQuadAt(','static bool chopMonoQuadAtY(','static bool chopMonoQuadAtX(','static void chop_quad_in_Y(','void SkEdgeClipper::clipMonoQuad(','bool SkEdgeClipper::clipQuad(','void SkEdgeClipper::appendVLine(','void SkEdgeClipper::appendQuad('];
const preamble=`#include <algorithm>
#include <array>
#include <bit>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <iostream>
#include <span>
using SkScalar=float;
constexpr float SK_Scalar1=1;
#define SkASSERT(...) do{}while(0)
#define SkASSERTF(...) do{}while(0)
#define SkASSERT_RELEASE(...) do{}while(0)
bool SkIsNaN(float x){return std::isnan(x);}bool SkIsFinite(float x){return std::isfinite(x);}
float SkDoubleToScalar(double x){return static_cast<float>(x);}float SkScalarAbs(float x){return std::abs(x);}
struct SkPoint{float fX,fY;void set(float x,float y){fX=x;fY=y;}};
struct float2{float x,y;float2(float s):x(s),y(s){}float2(float a,float b):x(a),y(b){}};
float2 operator+(float2 a,float2 b){return {a.x+b.x,a.y+b.y};}float2 operator-(float2 a,float2 b){return {a.x-b.x,a.y-b.y};}float2 operator*(float2 a,float2 b){return {a.x*b.x,a.y*b.y};}
float2 from_point(SkPoint p){return {p.fX,p.fY};}SkPoint to_point(float2 p){return {p.x,p.y};}
struct SkRect{float fLeft,fTop,fRight,fBottom;
static SkRect BoundsOrEmpty(std::span<const SkPoint>p){SkRect r{p[0].fX,p[0].fY,p[0].fX,p[0].fY};for(auto v:p){r.fLeft=std::min(r.fLeft,v.fX);r.fTop=std::min(r.fTop,v.fY);r.fRight=std::max(r.fRight,v.fX);r.fBottom=std::max(r.fBottom,v.fY);}return r;}};
enum class SkPathVerb:uint8_t{kLine=1,kQuad=2};
struct SkEdgeClipper{static constexpr int kMaxVerbs=18,kMaxPoints=54;SkPoint fPoints[54],*fCurrPoint;SkPathVerb fVerbs[18],*fCurrVerb,*fCurrVerbStop;bool cull;
bool canCullToTheRight()const{return cull;}void clipMonoQuad(const SkPoint*,const SkRect&);bool clipQuad(const SkPoint*,const SkRect&);void appendVLine(float,float,float,bool);void appendQuad(const SkPoint*,bool);};
`;
const main=String.raw`
int main(){uint32_t b[10];int cull;while(std::cin>>b[0]>>b[1]>>b[2]>>b[3]>>b[4]>>b[5]>>b[6]>>b[7]>>b[8]>>b[9]>>cull){
SkPoint p[3]={{std::bit_cast<float>(b[0]),std::bit_cast<float>(b[1])},{std::bit_cast<float>(b[2]),std::bit_cast<float>(b[3])},{std::bit_cast<float>(b[4]),std::bit_cast<float>(b[5])}};SkRect r{std::bit_cast<float>(b[6]),std::bit_cast<float>(b[7]),std::bit_cast<float>(b[8]),std::bit_cast<float>(b[9])};SkEdgeClipper clip{};clip.cull=cull;clip.clipQuad(p,r);int n=clip.fCurrVerbStop-clip.fVerbs,count=0;
std::cout<<"{\"verbs\":[";for(int i=0;i<n;i++){if(i)std::cout<<',';std::cout<<static_cast<int>(clip.fVerbs[i]);count+=clip.fVerbs[i]==SkPathVerb::kLine?2:3;}std::cout<<"],\"points\":[";for(int i=0;i<count;i++){if(i)std::cout<<',';std::cout<<'['<<std::bit_cast<uint32_t>(clip.fPoints[i].fX)<<','<<std::bit_cast<uint32_t>(clip.fPoints[i].fY)<<']';}std::cout<<"]}\n";}}
`;
const cpp=preamble+geometry.map(s=>body(source['src/core/SkGeometry.cpp'],s)).join('\n')+clipping.map(s=>body(source['src/core/SkEdgeClipper.cpp'],s)).join('\n')+main;
const cppPath=join(out,'source-quad-clipping.cpp'),exe=join(out,'source-quad-clipping.exe'),flags=['-std=c++20','-O2','-ffp-contract=off','-static'];writeFileSync(cppPath,cpp);const built=spawnSync(compiler,[...flags,cppPath,'-o',exe],{encoding:'utf8'});if(built.status!==0)throw Error(built.stderr);
const fixture=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/canvas-conics-private.json.gz',root)))),circles=JSON.parse(gunzipSync(readFileSync(new URL('rust/tests/fixtures/canvas-circles-audit.json.gz',root))));const extents=new Map(circles.cases.map(c=>[c.name,[c.width,c.height]]));
const samples=[],seen=new Set(),bits=v=>{const b=Buffer.alloc(4);b.writeFloatLE(v);return b.readUInt32LE();};
function add(p,bounds,name){const b=[...p.flat(),...bounds.map(bits)],key=b.join(',');if(seen.has(key))return;seen.add(key);for(const can_cull of [false,true])samples.push({name,bits:b,can_cull});}
for(let k=0;k<fixture.samples.length;k++){const s=fixture.samples[k];if(k%47!==0&&!s.name.startsWith('power-boundary:')&&!s.name.startsWith('private-stress:'))continue;const extent=extents.get(s.name.replace(/:quarter[0-3]$/,''))??[64,64];for(let i=0;i<s.expected.count;i++)add(s.expected.points.slice(i*2,i*2+3),[0,0,...extent],s.name+':quad'+i);}
for(const d of [-.00001,0,.00001])for(const x of [-128,-1,0,1,32,64,65,128])for(const y of [-64,0,32,64,128])for(const reverse of [false,true]){
const p=[[x-20,y-20],[x+80+d,y+50+d],[x-10,y+70]];if(reverse)p.reverse();add(p.map(p=>p.map(bits)),[0,0,64,64],`extrema-clip:${x}:${y}:${d}:${reverse}`);}
for(const scale of [2**-149,1e-20,.00001,.01,1,1000])for(const p of [[[0,0],[scale,scale],[scale*2,0]],[[0,32],[32,32+scale],[64,32]],[[0,0],[64,64],[0,0]]])add(p.map(p=>p.map(bits)),[0,0,64,64],'root-boundary:'+scale);
const ran=spawnSync(exe,[],{input:samples.map(s=>s.bits.join(' ')+' '+Number(s.can_cull)).join('\n')+'\n',encoding:'utf8',maxBuffer:128*1024*1024});if(ran.status!==0)throw Error('source runner '+ran.status+' '+ran.stderr);const results=ran.stdout.trim().split('\n').map(JSON.parse);if(results.length!==samples.length)throw Error('trace count');samples.forEach((s,i)=>s.expected=results[i]);
const value={scope:'private source quad extrema/clip commands; actual pinned C++ function bodies with minimal scalar/type adapter, not AA/pixel admission',revision:'3279352fdf1fbbd01a6dd024a52d3f178a6d5f07',sources:expected,geometry,clipping,adapter_sha256:hash(cpp),compiler:spawnSync(compiler,['--version'],{encoding:'utf8'}).stdout.trim().split('\n')[0],flags,samples};const bytes=Buffer.from(JSON.stringify(value));if(bytes.length>64*1024*1024)throw Error('fixture 64MiB cap');writeFileSync(new URL('rust/tests/fixtures/canvas-quad-clipping-private.json.gz',root),gzipSync(bytes));console.log(JSON.stringify({samples:samples.length,verbs:results.reduce((n,r)=>n+r.verbs.length,0),points:results.reduce((n,r)=>n+r.points.length,0),decoded_bytes:bytes.length,compressed_bytes:gzipSync(bytes).length}));
