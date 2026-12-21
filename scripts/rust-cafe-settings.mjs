// Native close terraces. Metres in the folding table's local frame.
import * as THREE from 'three';
import { box, finish, join, rod } from '../src/furnitureParts.ts';
import { spun } from '../src/parkFurniture.ts';

const top = .765;
const porcelain = '#fff6db', green = '#1c5a51', steel = '#9b9b91';

// Two sloping enamel panels with an ivory paper insert, a folded spine and
// a printed drinks list. Model the print as strokes at pavement scale.
function menu() {
  const parts = [];
  const slope = .21, height = .19;
  const print = (w, h, x, y, colour) =>
    finish(new THREE.PlaneGeometry(w, h).translate(x, y, .004), colour);
  for (const side of [-1, 1]) {
    const panel = [
      box(.135, height, .005, 0, 0, 0, '#712a2a'),
      box(.117, .17, .001, 0, 0, .003, '#f4e3ba'),
      print(.068, .012, 0, .06, '#973b30'),
      print(.093, .003, 0, .043, '#bd9054'),
    ];
    for (let i = 0; i < 6; i++) {
      const y = .026 - i * .017;
      const w = [.052, .063, .045][i % 3];
      panel.push(print(w, .004, w / 2 - .046, y, '#423122'),
        print(.014, .004, .039, y, '#723527'));
    }
    parts.push(join(panel).translate(0, -height / 2, 0).rotateX(-slope)
      .rotateY(side < 0 ? Math.PI : 0).translate(0, height * Math.cos(slope), 0));
  }
  parts.push(rod([-.068, .186, 0], [.068, .186, 0], .004, 6, '#bb8c51'));
  return join(parts).rotateY(-1.28).translate(.225, top, -.023);
}

// A small terracotta pot on the opposite edge to the menu. The flower
// heads face out in three directions so they read from either chair.
function planter() {
  const parts = [
    spun([[.033, 0], [.046, .063], [.051, .063], [.051, .079],
      [.044, .079], [.043, .072]], 10, '#b45937'),
    spun([[.0512, .066], [.0512, .071]], 10, '#efd09b'),
    finish(new THREE.CircleGeometry(.044, 10).rotateX(-Math.PI / 2)
      .translate(0, .073, 0), '#452920'),
  ];
  for (let i = 0; i < 8; i++) {
    const leaf = new THREE.OctahedronGeometry(1).scale(.036, .007, .021);
    parts.push(finish(leaf.rotateZ(.18 + (i % 3) * .32)
      .translate(.032, .093 + (i % 3) * .006, 0).rotateY(2.4 * i),
    ['#436028', '#668238', '#365623'][i % 3]));
  }
  for (const [angle, height] of [[0, .14], [2.2, .168], [4.3, .144]]) {
    const head = [];
    for (let i = 0; i < 5; i++) {
      head.push(finish(new THREE.OctahedronGeometry(1).scale(.014, .006, .011)
        .rotateZ(.27).translate(.012, 0, 0).rotateY(i * Math.PI * .4),
      i % 2 ? '#ee4240' : '#c62232'));
    }
    head.push(finish(new THREE.OctahedronGeometry(.007).translate(0, .006, 0), '#ffcd56'));
    parts.push(rod([0, .073, 0], [.032, height, 0], .0028, 4, '#46682a').rotateY(angle));
    parts.push(join(head).rotateZ(-.64).translate(.032, height, 0).rotateY(angle));
  }
  return join(parts).translate(.72, top, .017);
}

function coffee() {
  const parts = [
    finish(new THREE.CircleGeometry(.025, 10).rotateX(Math.PI / 2), porcelain),
    spun([[.025, 0], [.048, .004], [.071, .014], [.069, .017],
      [.046, .009], [.022, .007]], 10, porcelain),
    spun([[.023, .006], [.026, .012], [.038, .034], [.043, .071],
      [.039, .071], [.037, .054]], 10, porcelain),
    spun([[.0422, .061], [.043, .066]], 10, green),
    finish(new THREE.CircleGeometry(.038, 10).rotateX(-Math.PI / 2).translate(0, .059, 0), '#5e301b'),
    spun([[.038, .0595], [.032, .0595]], 10, '#c58a4a'),
    finish(new THREE.TorusGeometry(.019, .0045, 4, 8, Math.PI * 1.18)
      .rotateZ(-Math.PI * .59).translate(.039, .042, 0), porcelain),
    // Teaspoon rests across the saucer lip.
    box(.008, .003, .092, -.048, .017, .024, steel),
    finish(new THREE.SphereGeometry(1, 6, 3).scale(.011, .004, .016)
      .translate(-.048, .016, -.03), steel),
  ];
  return join(parts);
}

export function settings() {
  const cup = coffee();
  const pair = join([
    cup.clone().rotateY(.33).translate(.498, top, .232),
    cup.rotateY(2.93).translate(.571, top, -.222),
  ]);
  return { menu: join([menu(), planter()]), pair };
}
