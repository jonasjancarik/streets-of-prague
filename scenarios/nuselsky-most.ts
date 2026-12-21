import type { Scenario } from '../src/testkit.ts';
import type { TileWorld } from '../src/tiles.ts';

// Arrive on the approaches so the ordinary level transitions put the sedan
// on the bridge. Teleporting to midspan would start it down in the valley.
const rides: { name: string; heading: number; line: [number, number][] }[] = [
  { name: 'north', heading: 359, line: [[50.0628363, 14.4306011], [50.0679787, 14.4304018], [50.0682394, 14.4304156]] },
  { name: 'south', heading: 179, line: [[50.0682484, 14.4302061], [50.0679787, 14.4302482], [50.0629891, 14.4304613]] },
  { name: 'Jaromírova', heading: 89, line: [[50.0650513, 14.4298453], [50.065066, 14.4309626]] },
];

export default {
  title: 'Nuselský most carries both carriageways above an open valley and four split piers',
  async run(t) {
    await t.go([50.0657581, 14.4304174]);
    const { world } = window.__drive as { world: TileWorld };
    for (const suffix of ['north', 'south']) {
      const name = 'nuselsky-most-' + suffix;
      for (let i = 0; i < 300 && !(await world.landmarkModels.get(name))?.parent; i++) await t.frames();
      const model = await world.landmarkModels.get(name);
      t.check(name + ' drawn', !!model?.parent && !!model.getObjectByName(name));
    }
    const axis = (y: number) => -2519.31 - (y - 680.67) * .0256;
    const blocked = (x: number, y: number) => world.cellAt(x, y, 0, world.terrainAt(x, y)) === 255;
    for (const [wall, walk] of [[447, 450.7], [929, 922.1]]) {
      t.check('solid abutment at ' + wall, blocked(axis(wall), wall));
      t.check('open approach path at ' + walk, !blocked(axis(walk) - 6, walk));
    }
    for (const y of [515.85, 631.38, 746.48, 861.65]) {
      const x = axis(y);
      const leaves = [-3.3, 3.3].flatMap(dx => [-1.25, 1.25].map(dy => blocked(x + dx, y + dy)));
      t.check('four solid leaves with an open centre at ' + y, leaves.every(Boolean) && !blocked(x, y), { leaves });
    }
    for (const [y, height] of [[450,239.4], [516,239.53], [631,238.79], [680.6,238.405],
      [680.75,238.405], [746,237.87], [862,236.68], [925,236.58]]) {
      const offsets = [-12,-5,5,12].map(dx => world.levelAt(axis(y) + dx, y, 2, false) + 180 - height);
      t.check('deck within 15 cm of model at ' + y, offsets.every(d => Math.abs(d) < .15), { offsets });
    }
    for (const { name, line, heading } of rides) {
      await t.go(line[0], { heading });
      t.empty();
      const car = await t.drive('sedan');
      const ride = await t.follow(line, name === 'Jaromírova' ? 35 : 60);
      const expected = name === 'Jaromírova' ? 0 : 2;
      t.check(name + ' arrives on course and on the correct level',
        ride.arrived && ride.strayed < 4 && car.level === expected, { ride, level: car.level });
    }
  },
} satisfies Scenario;
