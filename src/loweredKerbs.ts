import { onPolygons, type Bounds, type Point2 } from './map/geo.ts';
import { zebras, type CrossingEnd } from './ground.ts';
import type { Lowered } from './kerbDrop.ts';

// The kerbs lowered at the tile's zebras: at each end ground.ts lays out (past a parking
// lane or bay mapped across it, to the pavement's kerb), unless OSM says the kerb there is
// raised (crossingInfo.ts). Most of Prague's marked crossings have their kerbs lowered.
export function loweredKerbs(box: Bounds, low: Point2[][][], crossings: Point2[][] = [], info?: import('./crossingInfo.ts').CrossingRecord[],
  edges: Parameters<typeof zebras>[1] = [], road: Point2[][][] = []): Lowered[] {
  if (!crossings.length || !edges.length) return [];
  const ends: CrossingEnd[] = [];
  zebras(crossings, edges, road, box, ends, info);
  const blocked = onPolygons(low), out: Lowered[] = [];
  for (const e of ends) {
    if (e.kerb === 0) continue;
    let kerb = 0;
    while (kerb < 3 && blocked(e.at[0] + e.out[0] * (kerb + 0.05), e.at[1] + e.out[1] * (kerb + 0.05))) kerb += 0.1;
    if (kerb >= 3) continue;
    out.push({ at: [e.at[0] + e.out[0] * kerb, e.at[1] + e.out[1] * kerb], out: e.out, along: e.along, half: e.width / 2 + 0.5 });
  }
  return out;
}
