// Bake exactly the Source lot intersections for native and shared consumers.
// One request per surveyed tile, preserving Source polygon and strip ordering.
import './offline-city.mjs';
import { createInterface } from 'node:readline';
const { Zones, technicalParking } = await import('../src/parking.ts');
for await (const line of createInterface({ input: process.stdin, crlfDelay: Infinity })) {
  const tile = JSON.parse(line);
  const { lots } = technicalParking(tile, new Zones(tile));
  process.stdout.write(JSON.stringify(lots) + '\n');
}
