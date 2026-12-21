// The Rust port bakes these additions only into the four pavement meshes.
// All dimensions are metres in the original stall's local axes.
import * as THREE from 'three';
import {box, finish, join, rod} from '../src/furnitureParts.ts';

const ivory = '#fff6db', steel = '#9b9d92', dark = '#344742';
const counter = .855, centre = 1.095;
const prices = [
  ['32 / kg', '49 / kg', '25 / ks'],
  ['65 / ks', '58 / ks', '39 / ks'],
  ['45 / ks', '35 / ks', '39 / ks'],
  ['42 / kg', '55 / kg', '65 / kg'],
];
const card = (kind, column) => [106 + 84 * kind, 411 + 33 * column];

// Use only the blank strip below the Source signs, clear of the white swatch.
export function paintCounterCards(ctx) {
  ctx.save();
  ctx.translate(50, 457);
  ctx.fillStyle = ivory;
  ctx.fillRect(-47, -47, 94, 94);
  ctx.fillStyle = '#28382d';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  for (let i = 0; i <= 40; ++i) {
    const a = (i / 40 - .5) * 5;
    ctx.save();
    ctx.rotate(a);
    ctx.fillStyle = i === 0 ? '#b23121' : '#28382d';
    ctx.fillRect(-.85, -42, 1.7, i % 5 ? 4 : 8);
    ctx.restore();
    if (i % 5 === 0) {
      ctx.font = 'bold 13px Arial';
      ctx.fillText(String(i / 5), 27 * Math.sin(a), -27 * Math.cos(a));
    }
  }
  ctx.font = 'bold 10px Arial';
  ctx.fillText('kg', 0, 15);
  ctx.restore();
  ctx.save();
  ctx.font = 'bold italic 18px Georgia';
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  prices.forEach((list, kind) => list.forEach((price, i) => {
    const [x, y] = card(kind, i);
    ctx.fillStyle = '#273835';
    ctx.fillRect(x - 2, y - 2, 82, 32);
    ctx.fillStyle = ivory;
    ctx.fillText(price, x + 39, y + 15, 73);
  }));
  ctx.restore();
}

function scale(parts, colour) {
  const x = centre, z = .562, y = 1.068;
  parts.push(box(.32, .056, .35, x, counter + .028, z, colour),
    box(.265, .17, .216, x, .98, z, colour),
    rod([x,y,z-.13], [x,y,z+.118], .154, 20, colour),
    rod([x,y,z+.117], [x,y,z+.136], .146, 20, steel),
    finish(new THREE.CircleGeometry(.133, 24).translate(x,y,z+.144), '#ffffff', [4,411,96,503]),
    rod([x,y,z+.151], [x-.067,y-.089,z+.151], .004, 5, '#ab2f20', .002),
    rod([x,y,z+.14], [x,y,z+.16], .013, 8, dark),
    rod([x,1.19,z], [x,1.253,z], .038, 8, steel),
    rod([x,1.25,z], [x,1.26,z], .104, 16, steel),
    finish(new THREE.CylinderGeometry(.209,.104,.057,16,1,true)
      .translate(x,1.288,z), '#bec3b8'),
    finish(new THREE.TorusGeometry(.209,.006,4,16).rotateX(Math.PI/2)
      .translate(x,1.317,z), steel));
}

function paperBags(parts) {
  for (const [x,z,height,turn,colour] of [
    [1.035,.486,.326,-.19,'#c79358'], [1.17,.738,.24,.14,'#dcac71'],
  ]) {
    const bag = [box(.222, height, .148, 0,height/2,0,colour),
      box(.225, .03, .15, 0,height-.014,0,'#b78956'),
      box(.146, .097, .002, 0,height*.55,.075,ivory)];
    for (const side of [-.047,.047]) {
      bag.push(finish(new THREE.TorusGeometry(.053,.006,4,10,Math.PI)
        .scale(1,1.36,1).translate(0,height,side), '#836244'));
    }
    // A sprig of wheat printed on the paper band.
    bag.push(rod([-.02,height*.55-.036,.078],[.018,height*.55+.034,.078],.003,4,'#805030'));
    for(let i=0;i<5;i++){
      const u=-.012+i*.006, v=height*.55-.019+i*.011;
      bag.push(rod([u,v,.078],[u+(i%2?.022:-.003),v+(i%2?.006:.022),.078],.005,4,'#a46225'));
    }
    parts.push(join(bag).rotateY(turn).translate(x,counter,z));
  }
}

// Follow the existing eight stems per bucket. The low-poly flower heads
// supply the centre, with a folded ring of petals just beneath the pollen.
function petals(parts) {
  for(let k=0;k<3;k++){
    const points=[];
    for(let j=0;j<8;j++){
      const a=j*2.4, r=j ? .17 : .01;
      const x=-.89+k*.89+Math.sin(a)*r, z=.61+Math.cos(a)*r;
      const y=1.42+.12*Math.cos(j*2.9+k);
      for(let i=0;i<7;i++){
        const angle=a+i*2*Math.PI/7;
        const tip=(t,h,d)=>[x+d*Math.cos(angle+t),y+h,z+d*Math.sin(angle+t)];
        const p=tip(0,.044,.019), q=tip(-.42,.032,.069);
        const u=tip(0,.055+.012*Math.sin(3*i+a),.089), v=tip(.42,.032,.069);
        points.push(...p,...v,...u,...p,...u,...q);
      }
    }
    const g=new THREE.BufferGeometry();
    g.setAttribute('position',new THREE.Float32BufferAttribute(points,3));
    g.setAttribute('uv',new THREE.Float32BufferAttribute(new Float32Array(points.length/3*2),2));
    g.computeVertexNormals();
    parts.push(finish(g,['#ee8385','#ffda7c','#db9dc6'][k]));
  }
}

function wateringCan(parts) {
  const x=.465, z=.632, green='#547464';
  parts.push(rod([x,counter,z],[x,1.061,z],.113,12,green),
    rod([x,1.061,z],[x,1.073,z],.105,12,dark),
    rod([x-.094,.897,z],[x-.216,1.103,z],.032,8,green,.016),
    rod([x-.216,1.103,z],[x-.233,1.134,z],.017,8,steel,.045),
    finish(new THREE.TorusGeometry(.114,.012,5,12,Math.PI)
      .scale(.92,1.26,1).translate(x,1.05,z),green));
}

function produce(parts, kind, column, x) {
  // The baskets carry squash, tomatoes and cabbages or apples, pears and plums.
  const colours = kind === 0 ? ['#78903d','#cb4a2d','#7f9959'] : ['#b7372d','#b2b443','#673856'];
  const pear = kind === 3 && column === 1;
  for (let i=0; i<12; ++i) {
    const a = i * 2.4 + column;
    const r = .073 + .003 * Math.sin(a);
    const h = (pear ? 1.4 : column === 2 ? 1.06 : .93) * r;
    const cx = x + (i % 4 - 1.5) * .15 + .005 * Math.sin(a);
    const cz = .625 + (Math.floor(i/4) - 1) * .156 + .006 * Math.cos(a);
    const cy = .9 + h;
    const g = finish(new THREE.SphereGeometry(1, 8, 4), colours[column]);
    const {position:p, color:c} = g.attributes;
    for (let v=0; v<p.count; v++) {
      const t=p.getY(v);
      const width = pear ? .89-.32*t : 1+.08*t;
      const shade = .91 + .2*t + .08*Math.sin(a);
      p.setXYZ(v, p.getX(v)*r*width, t*h, p.getZ(v)*r*width);
      c.setXYZ(v, c.getX(v)*shade, c.getY(v)*shade, c.getZ(v)*shade);
    }
    parts.push(g.rotateY(a).translate(cx,cy,cz));
    if (kind === 3 && column < 2) {
      parts.push(rod([cx,cy+h-.009,cz],[cx+.012*Math.sin(a),cy+h+.028,cz],.005,3,'#554626'));
    }
    if (kind === 0 || (i % 3 === 1 && column < 2)) {
      // Two triangular halves form a folded leaf.
      const leaf = new THREE.BufferGeometry();
      leaf.setAttribute('position',new THREE.Float32BufferAttribute([
        0,0,0, .023,.008,-.017, .056,.026,0,
        0,0,0, .056,.026,0, .025,.014,.017,
      ],3));
      leaf.setAttribute('uv',new THREE.Float32BufferAttribute(new Float32Array(12),2));
      leaf.computeVertexNormals();
      parts.push(finish(leaf.rotateY(a).translate(cx,cy+h-.003,cz), '#466329'));
    }
  }
}

function loaves(parts, column, x) {
  const crusts = ['#b97030','#914622','#c48238'];
  for (let i=0;i<3;i++) {
    const rx=.098, ry=.094, rz=[.211,.167,.127][column];
    const loaf = finish(new THREE.SphereGeometry(1,12,6), crusts[column]);
    const {position:p,color:c}=loaf.attributes;
    for(let v=0;v<p.count;v++) {
      const t=p.getY(v), shade=.94-.22*t*t+.06*Math.sin(i);
      p.setXYZ(v,p.getX(v)*rx,Math.max(-.64,t)*ry,p.getZ(v)*rz);
      c.setXYZ(v,c.getX(v)*shade,c.getY(v)*shade,c.getZ(v)*shade);
    }
    const group=[loaf];
    // Taper the scores at each end and follow the curved crust.
    for(const z of [-.47,0,.47]){
      const scores = new THREE.BufferGeometry();
      const p=[],indices=[];
      for(let j=0;j<=6;j++){
        const u=(j/3-1)*.68;
        const w=z+u*.19;
        const width=.009*Math.sin((j+.15)*Math.PI/6.3);
        for(const sign of [-1,1]){
          const v=w+sign*width/rz;
          p.push(u*rx,ry*Math.sqrt(1-u*u-v*v)+.001,v*rz);
        }
        const k=2*j;
        if(j)indices.push(k-2,k-1,k,k,k-1,k+1);
      }
      scores.setAttribute('position',new THREE.Float32BufferAttribute(p,3));
      scores.setAttribute('uv',new THREE.Float32BufferAttribute(new Float32Array(p.length/3*2),2));
      scores.setIndex(indices);
      scores.computeVertexNormals();
      group.push(finish(scores,'#e3b467'));
    }
    parts.push(join(group).rotateY(.077*Math.sin(i+column))
      .translate(x+(i-1)*.211,.895+.64*ry,.621+.012*Math.sin(i)));
  }
}

function crates(parts,kind) {
  for (let i=0; i<3; i++) {
    const x=(i-1)*.748-.249;
    parts.push(box(.677,.04,.526,x,.875,.625,'#936a46'));
    for (const sign of [-1,1]) {
      parts.push(box(.024,.141,.51,x+sign*.326,.957,.625,'#996e47'));
      for(const h of [.913,.987]) {
        parts.push(box(.677,.058,.021,x,h,.625+sign*.263,'#b59262'));
      }
    }
    if (kind===1) loaves(parts,i,x);
    else produce(parts,kind,i,x);
  }
}

// Remove only the original crates and their contents. Preserve the counter,
// title, tent and supports byte-for-byte, including their original UVs.
function bareCounter(original,kind) {
  const p = original.attributes.position;
  const keep = [];
  for(let i=0; i<p.count; i+=3) {
    const tri = [i,i+1,i+2];
    const goods = tri.filter(j=>p.getY(j) > .861 && p.getY(j) < 1.4);
    if (!goods.length) keep.push(...tri);
    else if (goods.length !== 3 || goods.some(j=>Math.abs(p.getX(j))>1.3 ||
      p.getZ(j)<.31 || p.getZ(j)>.93)) throw Error('unexpected market counter triangle');
  }
  if (p.count-keep.length !== (kind===1 ? 2340 : 3456)) throw Error('original crate layout changed');
  original.setIndex(keep);
  const base=original.toNonIndexed();
  original.dispose();
  return base;
}

export function counterModels(original, kind) {
  original.computeBoundingBox();
  const bounds = original.boundingBox.clone();
  const parts = [original];
  if (kind === 2) {
    wateringCan(parts);
    petals(parts);
  } else {
    parts[0] = bareCounter(original,kind);
    crates(parts,kind);
    if (kind === 1) paperBags(parts);
    else scale(parts,kind===0?'#377465':'#a64232');
  }
  for(let i=0;i<3;i++){
    const [u,v] = card(kind,i);
    const x = kind===2 ? (i-1)*.89 : (i-1)*.748-.249;
    const z = kind===2 ? .821 : .905;
    // Map the ink directly onto the board. A second face a few millimetres
    // in front can disappear against the backing as the camera moves.
    const board = box(.268,.105,.018,x,.954,z,'#885b34');
    const {position,normal,color,uv} = board.attributes;
    for(let j=0;j<position.count;j++){
      if(normal.getZ(j)<.99) continue;
      color.setXYZ(j,1,1,1);
      const left = position.getX(j) < x, top = position.getY(j) > .954;
      uv.setXY(j,(u+(left?0:78))/512,1-(v+(top?0:28))/512);
    }
    parts.push(board);
    if(kind===2)parts.push(box(.051,.055,.061,x,.882,z,steel));
  }
  const result = join(parts);
  result.computeBoundingBox();
  if (!bounds.equals(result.boundingBox)) throw Error('counter changed the stall bounds');
  return result;
}
