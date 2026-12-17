// Keep the delivered native player on its original files. New packages
// flatten the reviewed replacements into their ordinary public paths.
import {existsSync} from 'node:fs';
import {join} from 'node:path';

export const revision = 'e0af0444';
export const revised = new Set([
  "cars.glb",
  "cloud-bank.webp",
  "coupe-street.glb",
  "estate-street.glb",
  "fantova.glb",
  "furniture-surfaces.webp",
  "hatch-street.glb",
  "jan-hus.glb",
  "mala-strana-nicholas.glb",
  "national-theatre.glb",
  "old-town-mikulas.glb",
  "old-town-radnice.glb",
  "old-town-sloup.glb",
  "old-town-tyn.glb",
  "pickup-street.glb",
  "police-street.glb",
  "police_city-street.glb",
  "rocketbox/actions.bin",
  "sedan-street.glb",
  "shop-displays.webp",
  "street-facade-masks.webp",
  "street-fences.webp",
  "suv-street.glb",
  "taxi-street.glb",
  "van-street.glb"
]);
export function sourcePath(root, rel) {
  return revised.has(rel) && existsSync(join(root, revision)) ? revision + '/' + rel : rel;
}
