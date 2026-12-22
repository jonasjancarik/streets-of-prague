// Which shops on the map cook Vietnamese food, going by their name: the map's kind of kitchen
// did not survive into the game's list. Writes the shops' print numbers for shop_front.rs.
//   node assets/facades/shop-cuisine.mjs MAP_DIR/native-frontage-art/shops-e0af0444.json
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';

const { shops, names, trades } = JSON.parse(readFileSync(process.argv[2]));
const root = resolve(import.meta.dirname, '../..');
const table = JSON.parse(readFileSync(resolve(root, 'rust/assets/close-facade-data-v1.json'))).trades;
const ours = /(^|[^\p{L}])(ph[oởở]|b[uú]n|nem|hanoi|hà nội|ha noi|sai ?gon|b[aá]nh[- ]?m[iì]|viet\p{L}*|\p{L}+viet|asijsk\p{L}*|asia food)($|[^\p{L}])/iu;
const others = /sushi|ramen|korea|korej|thai/i;
const first = new Map();
const out = { vietnamese: [] };
for (const [i, row] of shops.entries()) {
  const label = names[row[5]]?.replace(/\s+/gu, ' ').trim();
  if (!label) continue;
  // The same key as scripts/rust-stage-prague-shops.mjs: shops alike in all three share a print.
  const key = JSON.stringify([label, table[trades[row[4]]]?.[1] ?? -1, row[6]]);
  if (first.has(key)) continue;
  first.set(key, i + 1);
  if (!['restaurant', 'fast_food'].includes(trades[row[4]]) || !ours.test(label) || others.test(label)) continue;
  out.vietnamese.push(i + 1);
  console.log(i + 1, label, row.slice(0, 4).join(' '), row[6]);
}
writeFileSync(resolve(root, 'rust/assets/shop-cuisine-v1.json'), JSON.stringify(out) + '\n');
