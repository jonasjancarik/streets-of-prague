// Bake the Source HUD fonts offline. The native player reads the same
// coverage atlas on every platform and does not depend on installed fonts.
import {chromium} from 'playwright';
import {readFileSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import {resolve} from 'node:path';
const root=resolve(import.meta.dirname,'..');
function font(path,pin){
  const bytes=readFileSync(resolve(root,path));
  assert.equal(createHash('sha256').update(bytes).digest('hex'),pin);
  return bytes.toString('base64');
}
const sources=[
  font('trailer/media/BebasNeue-Regular.ttf','08e4623805102d819f58601e46e345648846075e363b2ceB23313c2d1c83ec73'.toLowerCase()),
  font('rust/assets/fonts/Inter.ttf','29160a80ff49ddcab2c97711247e08b1fab27a484a329ce8b813d820dc559031'),
  font('trailer/media/IBMPlexMono-Medium.ttf','a9b4c49bb299e05b5f6c481e7fb5e78943d2793249a0c8874ab574a2d1ea6755'),
];
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--disable-gpu']});
try {
  const page=await browser.newPage();
  const data=await page.evaluate(async sources=>{
    const canvas=document.createElement('canvas');
    canvas.width=2048;canvas.height=1024;
    const c=canvas.getContext('2d',{willReadFrequently:true});
    for(const [i,s] of sources.entries()){
      const face=new FontFace('sop'+i,'url(data:font/ttf;base64,'+s+')',{weight:['400','100 900','500'][i]});
      document.fonts.add(await face.load());
    }
    c.fillStyle='#fff';
    const rows=[];
    let x=0,y=0,line=0;
    for(const [face,weight,size] of [[0,400,40],[1,400,26],[1,600,26],[2,500,24],[0,400,88]]){
      // Bebas Neue shares outlines between cases. Reuse only identical
      // coverage, keeping the per-character bearing and advance independent.
      const coverage=new Map();
      c.font=weight+' '+size+'px sop'+face;
      for(let code=32;code<384;code++){
        const ch=String.fromCharCode(code);
        const m=c.measureText(ch);
        const l=Math.ceil(m.actualBoundingBoxLeft)+2,a=Math.ceil(m.actualBoundingBoxAscent)+2;
        const w=Math.ceil(m.actualBoundingBoxRight)+l+2,h=Math.ceil(m.actualBoundingBoxDescent)+a+2;
        if(x+w>canvas.width){x=0;y+=line;line=0}
        if(y+h>canvas.height)throw Error('font atlas overflow');
        if(code<127||code>=160)c.fillText(ch,x+l,y+a);
        const advance=Math.round(m.width*64);
        if(size===88){
          const pixels=c.getImageData(x,y,w,h).data;
          let key=w+'x'+h+':';
          for(let i=3;i<pixels.length;i+=4)key+=String.fromCharCode(pixels[i]);
          const match=coverage.get(key);
          if(match){
            rows.push(...match,w,h,l,a,advance,size);
            c.clearRect(x,y,w,h);
            continue;
          }
          coverage.set(key,[x,y]);
        }
        rows.push(x,y,w,h,l,a,advance,size);
        x+=w;line=Math.max(h,line);
      }
    }
    // Source satnav.ts. Three system-fallback symbols are absent from
    // pinned Inter. Draw their outlines here instead of using host fonts.
    y+=line;
    x=0;
    c.font='400 26px sop1';
    c.lineWidth=2;c.strokeStyle='#fff';c.lineJoin='round';
    const outlines={
      '↶':'M22 18A9 9 0 1 0 4 18M3 10L4 18L11 14',
      '↥':'M13 21V4M5 12L13 4L21 12M4 22H22',
      '◎':'M23 13A10 10 0 1 1 3 13A10 10 0 1 1 23 13M18 13A5 5 0 1 1 8 13A5 5 0 1 1 18 13',
    };
    for(const ch of '↰↱↖↗↶↥↑◎'){
      if(x+32>canvas.width||y+32>canvas.height)throw Error('navigation atlas overflow');
      c.save();c.translate(x+3,y+3);
      if(outlines[ch])c.stroke(new Path2D(outlines[ch]));
      else {
        const m=c.measureText(ch);
        c.fillText(ch,13+(m.actualBoundingBoxLeft-m.actualBoundingBoxRight)/2,
          13+(m.actualBoundingBoxAscent-m.actualBoundingBoxDescent)/2);
      }
      c.restore();
      rows.push(x,y,32,32,3,24,26*64,26);
      x+=32;
    }
    const pixels=c.getImageData(0,0,canvas.width,canvas.height).data;
    const b=new Uint8Array(rows.length*2+pixels.length/4),v=new DataView(b.buffer);
    rows.forEach((value,i)=>v.setInt16(i*2,value,true));
    for(let i=3;i<pixels.length;i+=4)b[rows.length*2+(i>>2)]=pixels[i];
    let s='';for(let i=0;i<b.length;i+=16384)s+=String.fromCharCode(...b.subarray(i,i+16384));
    return btoa(s);
  },sources);
  const bytes=Buffer.from(data,'base64');
  assert.equal(bytes.length,2048*1024+(5*352+8)*16);
  const target=resolve(root,'rust/assets/fonts/hud-v1.bin');
  if(process.argv.includes('--check'))assert(readFileSync(target).equals(bytes));
  else writeFileSync(target,bytes);
  console.log(browser.version(),createHash('sha256').update(bytes).digest('hex'));
} finally {await browser.close()}
