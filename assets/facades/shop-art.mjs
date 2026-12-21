// Draws the shop art atlas: fascias, hanging signs, posters, notices and window vinyl
// for the native shopfronts. Every name, brand and telephone number here is invented.
//
//   node assets/facades/shop-art.mjs            → rust/assets/shop-art-v1.webp, .json
//   node assets/facades/shop-art.mjs --preview DIR   also writes day and night previews
//
// The lower half holds pictures made by scripts/generate-art.mjs from shop-art-prompts.json;
// they aren't committed, so draw them again first (--art DIR if they lie elsewhere).
//
// One 2048 x 4608 sheet. RGB is the art by day; alpha packs cut-out and glow: 0 is cut
// away, 128 is solid and unlit, 255 solid and fully lit after dark. shop-art-v1.json lists
// each piece's rectangle, its trade (an index into close-facade-data's words, -1 none) and
// how it is made, for building_close/shopfront.rs. The typefaces are the machine's own
// (Windows and Office); only the drawn lettering is kept.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { chromium } from 'playwright';

const root = new URL('../../', import.meta.url);
const { words } = JSON.parse(readFileSync(new URL('rust/assets/close-facade-data-v1.json', root), 'utf8'));
const W = (word) => { const i = words.indexOf(word); if (i < 0) throw Error(word); return i; };

// Fascias: [trade, make, text, small text, options]. Makes: L lit plastic box, P painted
// board, C cut letters on the wall, N neon, B printed banner. `stock` picks the window's
// interior for shops whose trade has no word of its own.
const F = [
  ['POTRAVINY', 'B', 'POTRAVINY', 'VEČERKA · 7–23', { bg: ['#0a7a35', '#8dc63f'], ink: '#fff', edge: '#d7141a', font: 'fat-i', fruit: 1 }],
  ['POTRAVINY', 'L', 'VEČERKA', 'potraviny · nápoje · tabák', { bg: '#c8102e', ink: '#fff', font: 'black' }],
  ['POTRAVINY', 'C', 'POTRAVINY', '', { ink: '#c01722', font: 'fat' }],
  ['POTRAVINY', 'B', 'MINI MARKET', 'OTEVŘENO DENNĚ · OPEN 6–24', { bg: ['#ffd400', '#ff9d00'], ink: '#b5121b', edge: '#fff', font: 'black', fruit: 1 }],
  ['POTRAVINY', 'P', 'Smíšené zboží Kořínek', '', { bg: '#23412f', ink: '#ead9a6', font: 'serif' }],
  ['RESTAURACE', 'P', 'Restaurace U Tří kohoutů', '', { bg: '#3a1614', ink: '#e2c27a', font: 'black-letter' }],
  ['RESTAURACE', 'C', 'NA RŮŽKU', 'restaurace', { ink: '#2c2620', font: 'serif-caps' }],
  ['RESTAURACE', 'L', 'Pizzeria Fontanella', 'pizza · pasta · rozvoz', { bg: '#f4efe2', ink: '#a3181d', stripe: ['#16803c', '#ffffff', '#c4161c'], font: 'script' }],
  ['RESTAURACE', 'P', 'Hostinec Na Slunci', 'česká kuchyně', { bg: '#1d3527', ink: '#f0e3bd', font: 'slab' }],
  ['RESTAURACE', 'L', 'ASIJSKÉ BISTRO NEFRIT', 'polední menu od 129 Kč', { bg: '#a70f16', ink: '#ffd86b', font: 'sans', stock: 24 }],
  ['RESTAURACE', 'C', 'Zahrada', 'restaurace & bar', { ink: '#e8e2d4', font: 'thin' }],
  ['KAVÁRNA', 'P', 'Kavárna Na rohu', '', { bg: '#1c2b33', ink: '#f3ead8', font: 'didone' }],
  ['KAVÁRNA', 'C', 'kafe paravan', '', { ink: '#262321', font: 'geo' }],
  ['KAVÁRNA', 'N', 'Odpoledne', '', { ink: '#ffb347', font: 'script' }],
  ['KAVÁRNA', 'P', 'Zrnko', 'výběrová káva', { bg: '#e9ddc6', ink: '#5a3420', font: 'round' }],
  ['PIVNICE', 'P', 'Pivnice U Soudku', 'tankové pivo Hradobor', { bg: '#143a24', ink: '#e6cf8e', font: 'black-letter' }],
  ['PIVNICE', 'L', 'HOSPODA NA SLAMNÍKU', 'Kozlíček 11° · Hradobor 12°', { bg: '#f6f1e0', ink: '#14532d', font: 'slab' }],
  ['PIVNICE', 'P', 'Výčep U Medvěda', '', { bg: '#46240f', ink: '#efd7a0', font: 'serif' }],
  ['BAR', 'L', 'HERNA ★ BAR', 'NONSTOP', { bg: '#15163c', ink: '#ffcf2e', font: 'fat', stock: 23 }],
  ['BAR', 'N', 'Bar Půlnoc', '', { ink: '#ff3d7f', font: 'script' }],
  ['BAR', 'C', 'SOVA', 'cocktail bar', { ink: '#d9c48f', font: 'deco' }],
  ['BISTRO', 'L', 'KEBAB SULTÁN', 'döner · falafel · dürüm', { bg: '#ffce00', ink: '#c0101a', font: 'black', stock: 24 }],
  ['BISTRO', 'L', 'RYCHLÉ OBČERSTVENÍ', 'párek v rohlíku · langoš · hranolky', { bg: '#ffffff', ink: '#d2141c', font: 'sans', stock: 24 }],
  ['BISTRO', 'C', 'bistro LŽÍCE', '', { ink: '#f1ede2', font: 'geo' }],
  ['PEKAŘSTVÍ', 'P', 'Pekařství Hrouda', 'od roku 1991', { bg: '#7a4a1e', ink: '#fbeccb', font: 'serif' }],
  ['PEKAŘSTVÍ', 'L', 'PEKÁRNA KLÁSEK', 'chléb · pečivo · chlebíčky', { bg: '#f7e3a8', ink: '#7a3b0c', font: 'round' }],
  ['CUKRÁRNA', 'C', 'Cukrárna U Věnečku', '', { ink: '#a3315a', font: 'brush' }],
  ['CUKRÁRNA', 'L', 'CUKRÁRNA', 'dorty · zákusky · káva', { bg: '#fbd9e2', ink: '#8e1f4b', font: 'round' }],
  ['ZMRZLINA', 'L', 'Zmrzlina Kopeček', '', { bg: '#bfe9ee', ink: '#d2246f', font: 'ultra' }],
  ['LÉKÁRNA', 'L', 'LÉKÁRNA NA KOPCI', '', { bg: '#00833f', ink: '#ffffff', font: 'sans', cross: 1 }],
  ['LÉKÁRNA', 'C', 'Lékárna U Lípy', '', { ink: '#0f6b38', font: 'serif', cross: 1 }],
  ['DROGERIE', 'L', 'DROGERIE BUBLINA', 'barvy · laky · parfumerie', { bg: '#0c57a6', ink: '#ffffff', font: 'black' }],
  ['BANKA', 'L', 'Vltavská záložna', '', { bg: '#123a6b', ink: '#ffffff', font: 'geo' }],
  ['BANKA', 'C', 'BANKA MERIDIAN', '', { ink: '#0a5f55', font: 'sans' }],
  ['SMĚNÁRNA', 'L', 'SMĚNÁRNA · EXCHANGE', '0 % PROVIZE · NO COMMISSION', { bg: '#ffd200', ink: '#111111', font: 'black' }],
  ['MÓDA', 'C', 'Butik Adéla', '', { ink: '#33232b', font: 'didone' }],
  ['MÓDA', 'B', 'TEXTIL · GALANTERIE', 'dámské · pánské · dětské', { bg: ['#ffffff', '#ffe5ea'], ink: '#1b2f7d', font: 'sans' }],
  ['MÓDA', 'P', 'SECOND HAND Skříň', 'každé pondělí nové zboží', { bg: '#e6532d', ink: '#fff6e4', font: 'poster', stock: 25 }],
  ['MÓDA', 'C', 'LINIE', 'fashion store', { ink: '#1a1a1a', font: 'thin' }],
  ['OBUV', 'C', 'OBUV', '', { ink: '#7b1418', font: 'retro' }],
  ['OBUV', 'L', 'OPRAVNA OBUVI · KLÍČE', 'broušení nožů · brašnářství', { bg: '#ffffff', ink: '#13356e', font: 'sans' }],
  ['ŘEZNICTVÍ', 'L', 'ŘEZNICTVÍ VANĚK', 'maso · uzeniny · bufet', { bg: '#ffffff', ink: '#c4111c', font: 'black' }],
  ['ŘEZNICTVÍ', 'P', 'Řeznictví a uzenářství', '', { bg: '#7e1216', ink: '#f6e7c4', font: 'slab' }],
  ['SUVENÝRY', 'L', 'BOHEMIA GIFTS', 'souvenirs · glass · garnet', { bg: '#0f1f52', ink: '#f3c94b', font: 'serif-caps' }],
  ['SUVENÝRY', 'P', 'České sklo a granáty', 'Czech crystal', { bg: '#611019', ink: '#efd79b', font: 'serif' }],
  ['KADEŘNICTVÍ', 'C', 'Kadeřnictví Jana', '', { ink: '#5b2a63', font: 'brush' }],
  ['KADEŘNICTVÍ', 'L', 'HOLIČSTVÍ BŘITVA', 'barber shop', { bg: '#111111', ink: '#f2f2f2', font: 'retro' }],
  ['KADEŘNICTVÍ', 'L', 'Salon Elegance', 'kadeřnictví · bez objednání', { bg: '#f3d9e6', ink: '#7a1d52', font: 'didone' }],
  ['KOSMETIKA', 'L', 'NEHTY · NAILS LINDA', 'manikúra · pedikúra · řasy', { bg: '#f7b6cf', ink: '#8b0f4b', font: 'round' }],
  ['KOSMETIKA', 'C', 'studio Perla', 'kosmetika', { ink: '#8c7a4c', font: 'thin' }],
  ['ŠPERKY', 'P', 'Zlatnictví Karát', '', { bg: '#0e1830', ink: '#dfbe6b', font: 'didone' }],
  ['ŠPERKY', 'L', 'ZASTAVÁRNA', 'VÝKUP ZLATA · elektro · mobily', { bg: '#ffde00', ink: '#0f0f0f', font: 'black' }],
  ['ŠPERKY', 'C', 'HODINY KLENOTY', '', { ink: '#8f6b1f', font: 'retro' }],
  ['KNIHKUPECTVÍ', 'P', 'Knihy U Kalamáře', '', { bg: '#1e2f47', ink: '#e8dcb7', font: 'serif' }],
  ['KNIHKUPECTVÍ', 'P', 'Antikvariát Zlomek', 'výkup knih', { bg: '#4b3420', ink: '#e8d5a5', font: 'didone' }],
  ['PAPÍRNICTVÍ', 'L', 'PAPÍRNICTVÍ', 'hračky · školní potřeby · kopírování', { bg: '#ffffff', ink: '#0b57a4', font: 'round' }],
  ['KVĚTINY', 'C', 'KVĚTINY', '', { ink: '#1d7a3b', font: 'retro' }],
  ['KVĚTINY', 'P', 'Květiny Lada', '', { bg: '#dfe6cf', ink: '#2f5b34', font: 'script' }],
  ['KERAMIKA', 'P', 'Keramika Hlína', '', { bg: '#0f3b38', ink: '#e8dcc0', font: 'serif' }],
  ['VINOTÉKA', 'P', 'Vinotéka Hrozen', 'sudová vína', { bg: '#4a1226', ink: '#ecd9a8', font: 'serif' }],
  ['VINOTÉKA', 'C', 'VÍNO Z MORAVY', '', { ink: '#6f1431', font: 'serif-caps' }],
  ['OPTIKA', 'L', 'OPTIKA ZORNICE', 'měření zraku', { bg: '#ffffff', ink: '#0c6aa8', font: 'geo' }],
  ['OPTIKA', 'C', 'oční optika', '', { ink: '#1f3b57', font: 'round' }],
  ['TRAFIKA', 'L', 'TABÁK · TRAFIKA', 'noviny · jízdenky · losy', { bg: '#0a63b5', ink: '#ffffff', font: 'sans' }],
  ['TRAFIKA', 'L', 'TABÁK', 'tisk · tobacco · tickets', { bg: '#ffd500', ink: '#151515', font: 'black' }],
  ['GALERIE', 'C', 'Galerie Rám', '', { ink: '#1d1d1d', font: 'thin' }],
  ['STAROŽITNOSTI', 'P', 'Starožitnosti Pendlovky', '', { bg: '#2b2119', ink: '#d9bd80', font: 'serif' }],
  ['HRAČKY', 'L', 'HRAČKY KÁČA', '', { bg: '#19a0db', ink: '#ffe600', font: 'ultra', stock: 27 }],
  ['ELEKTRO', 'L', 'ELEKTRO JISKRA', 'prodej · opravy · žárovky', { bg: '#14223c', ink: '#ffd400', font: 'black' }],
  ['MASÁŽE', 'L', 'Thajské masáže Orchidej', '', { bg: '#57215f', ink: '#ffdf9a', font: 'script' }],
  ['OVOCE A ZELENINA', 'B', 'OVOCE · ZELENINA', 'čerstvé každý den', { bg: ['#7cc142', '#f9d423'], ink: '#ffffff', edge: '#1f6b22', font: 'black', fruit: 1 }],
  ['ZAHRADNICTVÍ', 'P', 'Zahradnictví Konvička', '', { bg: '#2f5a2c', ink: '#f0edcf', font: 'slab' }],
  ['MOBILY', 'L', 'SERVIS MOBILŮ', 'displeje · baterie · výkup', { bg: '#111418', ink: '#35d0ff', font: 'sans' }],
  ['REALITY', 'L', 'Reality Klíč', 'prodej · pronájem', { bg: '#ffffff', ink: '#d4570f', font: 'geo' }],
  ['SPORT', 'L', 'KOLA LYŽE SPORT', 'servis · půjčovna', { bg: '#e2231a', ink: '#ffffff', font: 'fat-i' }],
  ['', 'L', 'ČISTÍRNA ODĚVŮ', 'praní prádla · mandl', { bg: '#dff1fb', ink: '#0a5a9c', font: 'sans', stock: 9, frost: 1 }],
  ['', 'P', 'Zámečnictví Kozák', 'klíče · zámky · trezory', { bg: '#23272b', ink: '#e7e2d3', font: 'slab', stock: 13, frost: 1 }],
  ['', 'L', 'DOMÁCÍ POTŘEBY', 'sklo · porcelán · nádobí', { bg: '#ffffff', ink: '#13713a', font: 'retro', stock: 26 }],
  ['', 'C', 'ŽELEZÁŘSTVÍ', '', { ink: '#26303a', font: 'retro', stock: 26 }],
  ['', 'L', 'CHOVATELSKÉ POTŘEBY', 'krmiva · akvaristika', { bg: '#f7b500', ink: '#15401f', font: 'round', stock: 11 }],
  ['', 'P', 'Krejčovství Nitka', 'opravy oděvů · zipy', { bg: '#f1e7d2', ink: '#6b1f33', font: 'didone', stock: 6 }],
  ['', 'C', 'ateliér Hrana', '', { ink: '#2a2a2a', font: 'thin', stock: 9 }],
  ['', 'L', 'CESTOVNÍ AGENTURA KOMPAS', 'zájezdy · letenky · pojištění', { bg: '#0f7fc4', ink: '#ffffff', font: 'sans', stock: 9 }],
  ['', 'N', 'Tattoo Inkoust', '', { ink: '#53e0ff', font: 'script', stock: 12, frost: 1 }],
  ['', 'L', 'VAPE · E-CIGARETY', 'příchutě · příslušenství', { bg: '#1a1a1a', ink: '#9cff3a', font: 'black', stock: 8 }],
  ['', 'C', 'Bytový textil', 'záclony · závěsy', { ink: '#5a4a3a', font: 'serif', stock: 6 }],
];
if (F.length > 88) throw Error('88 fascias fit the sheet, not ' + F.length);

// Pictures from shop-art-prompts.json (scripts/generate-art.mjs), under the drawn half of
// the sheet. A room is the back wall behind the glass; its place here is its stock number
// less twenty in native_display.wgsl. The number is how much a picture glows after dark.
const ROOMS = ['pub', 'restaurant', 'trafika', 'herna', 'bistro', 'secondhand', 'household', 'toys'];
const POSTERS = [
  ['sleva', '*'], ['vyprodej', '*'], ['koncert', '*'], ['divadlo', '*'], ['strihy', 'KADEŘNICTVÍ'], ['kebab', 'BISTRO'],
  ['ovoce', 'POTRAVINY', 'OVOCE A ZELENINA'], ['kava', 'KAVÁRNA', 'CUKRÁRNA', 'PEKAŘSTVÍ'], ['moda', 'MÓDA', 'OBUV'], ['losy', 'TRAFIKA', 'POTRAVINY'],
  ['lekarna', 'LÉKÁRNA', 'DROGERIE'], ['pivo', 'PIVNICE', 'RESTAURACE', 'BAR', 'POTRAVINY'], ['zmrzlina', 'ZMRZLINA', 'CUKRÁRNA', 'POTRAVINY'], ['mobil', 'MOBILY', 'ELEKTRO'], ['reality', 'REALITY'], ['maso', 'ŘEZNICTVÍ'],
];
// Rows of goods cut out of flat magenta, in the order native_display.wgsl numbers them.
const GOODS = ['fashion', 'bakery', 'flowers', 'books', 'goods', 'table', 'grocery', 'treasures'];
const FILMS = [['potraviny', 'POTRAVINY', 'OVOCE A ZELENINA'], ['zastavarna', 'ŠPERKY', 'ELEKTRO', 'STAROŽITNOSTI'], ['lekarna', 'LÉKÁRNA'], ['herna', 'BAR']];
const BLADES = [['hradobor', .75, 'PIVNICE', 'RESTAURACE'], ['podlesnik', .85, 'PIVNICE', 'RESTAURACE', 'BAR']];
// These take the place of a drawn hanging sign of the same name.
const REDRAWN = [['kava', 'Káva', 0], ['nehty', 'Nehty', .85], ['klice', 'Klíče', .3], ['restaurace', 'Restaurace', 0]];
const given = process.argv.indexOf('--art');
const artDir = given > 0 ? process.argv[given + 1] : new URL('docs/evidence/night/art/shops/', root).pathname.replace(/^\/(?=[A-Z]:)/, '');
const trades = (list) => list.map(t => t === '*' ? -2 : W(t));
const PICTURES = [
  ...ROOMS.map((n, i) => ({ file: 'room-' + n, set: 'room', rect: [i % 4 * 512, 2048 + (i >> 2) * 512, 512, 512], lit: 0 })),
  ...POSTERS.map(([n, ...t], i) => ({ file: 'poster-' + n, set: 'poster', rect: [i % 8 * 256, 3072 + (i >> 3) * 384, 256, 384], lit: .1, words: trades(t) })),
  ...FILMS.map(([n, ...t], i) => ({ file: 'film-' + n, set: 'film', rect: [i * 384, 3840, 384, 240], lit: .12, words: trades(t) })),
  ...BLADES.map(([n, lit, ...t], i) => ({ file: 'blade-' + n, set: 'blade', rect: [1536 + i * 256, 3840, 256, 256], lit, words: trades(t) })),
  ...GOODS.map((n, i) => ({ file: 'front-' + n, set: 'goods', rect: [i % 4 * 512, 4096 + (i >> 2) * 256, 512, 256], lit: 0 })),
  ...REDRAWN.map(([n, name, lit]) => ({ file: 'blade-' + n, over: name, lit })),
].map(p => ({ ...p, src: `http://art.invalid/${p.file}.png` }));

const page = async (list, words, pictures) => {
  const S = 2048, H = 4608, make = () => { const c = document.createElement('canvas'); c.width = S; c.height = H; return c.getContext('2d', { willReadFrequently: true }); };
  // day, what is there (white), what glows (white)
  const day = make(), solid = make(), glow = make(), all = [day, solid, glow];
  solid.fillStyle = glow.fillStyle = '#000'; for (const g of [solid, glow]) g.fillRect(0, 0, S, H);
  const items = [];
  const FONT = {
    sans: "bold {s} 'Arial'", black: "{s} 'Arial Black'", 'fat': "{s} 'Impact'", 'fat-i': "italic {s} 'Impact'", geo: "bold {s} 'Century Gothic'",
    round: "bold {s} 'Tw Cen MT'", thin: "300 {s} 'Segoe UI Light'", serif: "bold {s} 'Georgia'", 'serif-caps': "bold {s} 'Palatino Linotype'",
    didone: "bold {s} 'Garamond'", script: "bold {s} 'Segoe Script'", slab: "bold {s} 'Bookman Old Style'", 'black-letter': "bold {s} 'Monotype Corsiva'",
    deco: "{s} 'Bahnschrift'", retro: "{s} 'Franklin Gothic Heavy'", brush: "{s} 'Mistral'", ultra: "{s} 'Segoe UI Black'", poster: "bold {s} 'Trebuchet MS'", hand: "{s} 'Ink Free'", comic: "bold {s} 'Comic Sans MS'",
  };
  const font = (name, size) => FONT[name].replace('{s}', size + 'px');
  const fit = (g, text, name, width, size) => { for (; size > 6; size--) { g.font = font(name, size); if (g.measureText(text).width <= width) break; } return size; };
  const rect = (x, y, w, h, colour, lit = 0) => {
    day.fillStyle = colour; day.fillRect(x, y, w, h); solid.fillStyle = '#fff'; solid.fillRect(x, y, w, h);
    glow.fillStyle = `rgb(${[lit, lit, lit].map(v => Math.round(v * 255))})`; glow.fillRect(x, y, w, h);
  };
  // Words centred at (x, y), no wider than `width`.
  const text = (s, name, x, y, width, size, colour, lit = 0, edge = null, align = 'center') => {
    size = fit(day, s, name, width, size);
    for (const g of all) { g.font = font(name, size); g.textAlign = align; g.textBaseline = 'middle'; g.lineJoin = 'round'; }
    const v = Math.round(lit * 255);
    if (edge) for (const [g, c] of [[day, edge], [solid, '#fff'], [glow, `rgb(${v},${v},${v})`]]) { g.lineWidth = Math.max(3, size * .16); g.strokeStyle = c; g.strokeText(s, x, y); }
    for (const [g, c] of [[day, colour], [solid, '#fff'], [glow, `rgb(${v},${v},${v})`]]) { g.fillStyle = c; g.fillText(s, x, y); }
    return size;
  };
  const clip = (x, y, w, h, f) => { for (const g of all) { g.save(); g.beginPath(); g.rect(x, y, w, h); g.clip(); } f(); for (const g of all) g.restore(); };
  let state = 1;
  const rnd = () => { state = Math.imul(state ^ (state >>> 15), 0x2c1b3c6d) + 0x9e3779b9 | 0; return ((state ^ (state >>> 13)) >>> 0) / 4294967296; };
  const add = (set, name, x, y, w, h, more = {}) => items.push({ set, name, rect: [x, y, w, h], ...more });
  // Sun, rain and dirt on a printed or painted face.
  const wear = (x, y, w, h, much) => clip(x, y, w, h, () => {
    for (let i = 0; i < w * h / 260 * much; i++) { day.fillStyle = `rgba(${rnd() < .5 ? '255,250,240' : '40,34,28'},${rnd() * .07})`; day.fillRect(x + rnd() * w, y + rnd() * h, 1 + rnd() * 5, 1 + rnd() * 3); }
    for (let i = 0; i < w / 26 * much; i++) { const u = x + rnd() * w, g = day.createLinearGradient(0, y, 0, y + h); g.addColorStop(0, 'rgba(30,24,18,.22)'); g.addColorStop(1, 'rgba(30,24,18,0)'); day.fillStyle = g; day.fillRect(u, y, 1 + rnd() * 2, h * (.3 + rnd() * .7)); }
  });
  const fruit = (x, y, r) => {
    const c = [['#e23b22', '#7d130b'], ['#ffa21f', '#b45a00'], ['#8cc63f', '#3f7311'], ['#ffd83a', '#c08a00']][Math.floor(rnd() * 4)];
    const g = day.createRadialGradient(x - r * .3, y - r * .35, r * .1, x, y, r); g.addColorStop(0, '#fff'); g.addColorStop(.25, c[0]); g.addColorStop(1, c[1]);
    day.fillStyle = g; day.beginPath(); day.arc(x, y, r, 0, 7); day.fill();
  };
  const cross = (x, y, r, colour, lit, bg) => {
    const t = r * .36;
    if (bg) rect(x - r, y - r, 2 * r, 2 * r, bg, lit * .6);
    rect(x - r * .82, y - t * .9, r * 1.64, t * 1.8, colour, lit); rect(x - t * .9, y - r * .82, t * 1.8, r * 1.64, colour, lit);
  };

  // ---- Fascias, 512 x 64, four to a row ----
  list.forEach(([trade, make, main, small, o], n) => {
    const x = n % 4 * 512, y = Math.floor(n / 4) * 64, w = 512, h = 64; state = n * 7919 + 17;
    const word = trade ? words.indexOf(trade) : -1;
    clip(x, y, w, h, () => {
      const cut = make === 'C';
      if (make === 'L') {
        rect(x, y, w, h, o.bg, .34);
        // Tubes behind the acrylic are brighter along the middle.
        const g = glow.createLinearGradient(0, y, 0, y + h); g.addColorStop(0, 'rgba(0,0,0,.45)'); g.addColorStop(.5, 'rgba(0,0,0,0)'); g.addColorStop(1, 'rgba(0,0,0,.5)'); glow.fillStyle = g; glow.fillRect(x, y, w, h);
        if (o.stripe) o.stripe.forEach((c, i) => { rect(x, y + i * 4, w, 4, c, .3); rect(x, y + h - 12 + i * 4, w, 4, c, .3); });
      } else if (make === 'B') {
        rect(x, y, w, h, o.bg[0], .07);
        const g = day.createLinearGradient(x, 0, x + w, 0); g.addColorStop(0, o.bg[0]); g.addColorStop(1, o.bg[1]); day.fillStyle = g; day.fillRect(x, y, w, h);
      } else if (make === 'P') {
        rect(x, y, w, h, o.bg, 0);
        for (let i = 0; i < 40; i++) { day.fillStyle = `rgba(${rnd() < .5 ? '255,255,255' : '0,0,0'},.025)`; day.fillRect(x, y + rnd() * h, w, 1 + rnd() * 2); }
        for (const g of [day]) { g.strokeStyle = o.ink; g.globalAlpha = .75; g.lineWidth = 1.5; g.strokeRect(x + 7, y + 6, w - 14, h - 12); g.globalAlpha = 1; }
      } else if (make === 'N') { rect(x, y, w, h, '#17171b', 0); } else { day.fillStyle = o.ink; day.fillRect(x, y, w, h); }
      if (o.fruit) { for (let i = 0; i < 26; i++) { const left = i % 2, u = left ? rnd() * 78 : w - rnd() * 78; fruit(x + u, y + h - 6 - rnd() * 26, 9 + rnd() * 7); } }
      const room = w - 30 - (o.fruit ? 150 : 0) - (o.cross ? 90 : 0), mid = x + w / 2 + (o.cross ? 32 : 0);
      const lit = { L: .95, B: .1, P: .14, C: word % 3 === 0 ? .9 : .55, N: 1 }[make];
      if (o.cross) cross(x + 40, y + h / 2, 24, make === 'L' ? '#fff' : '#0a8a43', .95);
      if (small && !cut) { text(main, o.font, mid, y + 25, room, 38, o.ink, lit, o.edge); text(small, 'sans', mid, y + 52, room * .82, 14, o.ink, lit * .85); }
      else if (small) { text(main, o.font, mid, y + 24, room, 42, o.ink, lit); text(small, o.font, mid, y + 54, room * .7, 15, o.ink, lit); }
      else text(main, o.font, mid, y + h / 2 + 2, room, 46, o.ink, lit, o.edge);
      if (make === 'N') { const g = glow.getImageData(x, y, w, h); void g; }
      if (make === 'L') { for (const [g, c] of [[day, 'rgba(40,40,40,.55)'], [glow, '#000']]) { g.strokeStyle = c; g.lineWidth = 4; g.strokeRect(x + 2, y + 2, w - 4, h - 4); } }
      if (!cut && make !== 'N') wear(x, y, w, h, make === 'P' ? .5 : .55);
    });
    add('fascia', main, x, y, w, h, { word, make, colour: o.bg ? (Array.isArray(o.bg) ? o.bg[0] : o.bg) : o.ink, stock: o.stock ?? -1, frost: !!o.frost });
  });

  // ---- Hanging signs, 128 x 128 (row at 1408) ----
  let bx = 0; const by = 1408;
  const blade = (name, trades, shape, colour, draw, lit = 0) => {
    const x = bx, y = by, c = x + 64, m = y + 64; bx += 128; state = x + 5;
    clip(x, y, 128, 128, () => {
      if (shape === 'round') { rect(x, y, 128, 128, colour, lit); } else rect(x, y, 128, 128, colour, lit);
      draw(x, y, c, m); wear(x, y, 128, 128, .8);
    });
    add('blade', name, x, y, 128, 128, { shape, words: trades.map(t => t ? words.indexOf(t) : -1), colour, lit: lit > 0 });
  };
  const ring = (c, m, r, colour, width, lit = 0) => { const v = Math.round(lit * 255); for (const [g, s] of [[day, colour], [glow, `rgb(${v},${v},${v})`]]) { g.strokeStyle = s; g.lineWidth = width; g.beginPath(); g.arc(c, m, r, 0, 7); g.stroke(); } };
  const disc = (c, m, r, colour, lit = 0) => { const v = Math.round(lit * 255); for (const [g, s] of [[day, colour], [glow, `rgb(${v},${v},${v})`]]) { g.fillStyle = s; g.beginPath(); g.arc(c, m, r, 0, 7); g.fill(); } };
  blade('Hradobor', ['PIVNICE', 'RESTAURACE'], 'round', '#0f4a2a', (x, y, c, m) => { ring(c, m, 56, '#e6c65c', 4, .3); disc(c, m, 47, '#f4ecd2', .75); text('HRADOBOR', 'slab', c, m - 14, 82, 20, '#8e1318', .6); text('světlý ležák', 'serif', c, m + 6, 70, 12, '#1d3a24', .6); text('12°', 'slab', c, m + 26, 60, 20, '#1d3a24', .6); }, .3);
  blade('Kozlíček', ['PIVNICE', 'RESTAURACE', 'BAR'], 'square', '#7c1016', (x, y, c, m) => { rect(x + 6, y + 6, 116, 116, '#f2d169', .7); rect(x + 11, y + 11, 106, 106, '#7c1016', .35); text('KOZLÍČEK', 'black', c, m - 18, 94, 22, '#ffe9a6', .9); text('pivo z Podlesí', 'serif', c, m + 6, 88, 13, '#ffe9a6', .8); text('11°', 'slab', c, m + 34, 60, 26, '#ffffff', .9); }, .35);
  blade('Kříž', ['LÉKÁRNA'], 'square', '#04391d', (x, y, c, m) => { rect(x, y, 128, 128, '#04391d', .05); cross(c, m, 58, '#19c45c', 1); cross(c, m, 42, '#0b7a38', .35); cross(c, m, 30, '#43f58a', 1); });
  blade('Káva', ['KAVÁRNA', 'CUKRÁRNA', 'PEKAŘSTVÍ'], 'round', '#f2e8d6', (x, y, c, m) => { ring(c, m, 58, '#3b2417', 5); day.fillStyle = '#3b2417'; day.beginPath(); day.ellipse(c - 6, m + 10, 28, 24, 0, 0, Math.PI); day.fill(); day.fillRect(c - 34, m + 4, 56, 8); day.strokeStyle = '#3b2417'; day.lineWidth = 6; day.beginPath(); day.arc(c + 24, m + 16, 11, -1.4, 1.6); day.stroke(); for (const u of [-18, -4, 10]) { day.lineWidth = 3; day.beginPath(); day.moveTo(c + u, m - 6); day.bezierCurveTo(c + u + 8, m - 18, c + u - 8, m - 26, c + u + 2, m - 40); day.stroke(); } });
  blade('Holič', ['KADEŘNICTVÍ'], 'square', '#fbfbf8', (x, y, c, m) => { for (let i = -8; i < 16; i++) { for (const [k, col] of [[0, '#c5202b'], [1, '#23449b']]) { day.fillStyle = col; day.beginPath(); const u = x + i * 22 + k * 11; day.moveTo(u, y + 128); day.lineTo(u + 6, y + 128); day.lineTo(u + 44, y); day.lineTo(u + 38, y); day.fill(); } } rect(x + 14, y + 44, 100, 40, '#141414', .1); text('HOLIČ', 'retro', c, m + 1, 88, 30, '#fff', .8); }, .4);
  blade('Bar', ['BAR'], 'square', '#0a0a10', (x, y, c, m) => { text('BAR', 'fat', c, m - 8, 100, 66, '#ff355e', 1); text('OPEN', 'sans', c, m + 40, 90, 20, '#41e0ff', 1); });
  blade('Tabák', ['TRAFIKA'], 'round', '#0a5cb0', (x, y, c, m) => { ring(c, m, 57, '#ffffff', 4, .6); text('TABÁK', 'black', c, m - 6, 98, 30, '#ffffff', .95); text('noviny · losy', 'sans', c, m + 22, 86, 13, '#ffe04a', .9); }, .4);
  blade('Bankomat', ['BANKA', 'SMĚNÁRNA'], 'square', '#123a6b', (x, y, c, m) => { text('BANKOMAT', 'sans', c, m - 34, 110, 22, '#fff', .95); rect(x + 28, m - 16, 72, 52, '#ffffff', .9); rect(x + 34, m - 9, 60, 12, '#123a6b', .3); rect(x + 46, m + 10, 36, 34, '#4d9a57', .5); text('ATM', 'black', c, m + 26, 34, 12, '#fff', .8); }, .4);
  blade('Klenoty', ['ŠPERKY', 'SUVENÝRY'], 'square', '#3c0d18', (x, y, c, m) => { day.strokeStyle = '#d9b75f'; day.lineWidth = 3; day.strokeRect(x + 8, y + 8, 112, 112); text('GRANÁT', 'serif-caps', c, m - 24, 100, 24, '#ecd28a', .3); text('GARNET', 'serif-caps', c, m + 2, 100, 20, '#ecd28a', .3); text('jewellery · šperky', 'serif', c, m + 28, 96, 13, '#ecd28a', .3); });
  blade('Restaurace', ['RESTAURACE', 'BISTRO'], 'square', '#f3ead4', (x, y, c, m) => { day.strokeStyle = '#5a1b16'; day.lineWidth = 4; day.strokeRect(x + 7, y + 7, 114, 114); text('Restaurace', 'serif', c, m - 28, 100, 24, '#5a1b16'); text('polední menu', 'serif', c, m, 96, 16, '#2c2620'); text('11.00–15.00', 'serif', c, m + 26, 96, 18, '#2c2620'); });
  blade('Nehty', ['KOSMETIKA', 'MASÁŽE'], 'round', '#f28bb4', (x, y, c, m) => { ring(c, m, 58, '#fff', 4, .8); text('NEHTY', 'round', c, m - 10, 96, 30, '#fff', 1); text('NAILS', 'round', c, m + 22, 80, 20, '#7c0c40', .8); }, .55);
  blade('Optika', ['OPTIKA'], 'square', '#ffffff', (x, y, c, m) => { for (const u of [-28, 28]) ring(c + u, m - 8, 21, '#10395f', 6, .2); day.strokeStyle = '#10395f'; day.lineWidth = 5; day.beginPath(); day.arc(c, m - 8, 8, Math.PI, 0); day.stroke(); text('OPTIKA', 'geo', c, m + 38, 104, 24, '#10395f', .4); }, .6);
  blade('Klíče', ['OBUV', ''], 'square', '#e9c21c', (x, y, c, m) => { disc(c - 30, m - 6, 24, '#1b1b1b'); disc(c - 34, m - 6, 8, '#e9c21c'); rect(c - 10, m - 12, 62, 12, '#1b1b1b'); rect(c + 26, m, 8, 14, '#1b1b1b'); rect(c + 40, m, 8, 18, '#1b1b1b'); text('KLÍČE', 'black', c, m + 42, 104, 24, '#1b1b1b'); });
  blade('Móda', ['MÓDA'], 'square', '#e6532d', (x, y, c, m) => { text('SECOND', 'poster', c, m - 26, 108, 30, '#fff6e4', .2); text('HAND', 'poster', c, m + 4, 108, 34, '#fff6e4', .2); text('oděvy z EU', 'sans', c, m + 36, 100, 15, '#fff6e4', .2); });
  blade('Otevřeno', ['', 'MOBILY', 'ELEKTRO', 'VINOTÉKA', 'DROGERIE', 'ZMRZLINA'], 'square', '#07070c', (x, y, c, m) => { for (const [g, s] of [[day, '#3aa0ff'], [glow, '#fff']]) { g.strokeStyle = s; g.lineWidth = 5; g.beginPath(); g.ellipse(c, m, 56, 34, 0, 0, 7); g.stroke(); } text('OPEN', 'round', c, m + 1, 84, 32, '#ff3340', 1); });
  blade('Květina', ['KVĚTINY', 'ZAHRADNICTVÍ', 'KNIHKUPECTVÍ', 'KERAMIKA', 'GALERIE', 'STAROŽITNOSTI'], 'round', '#1f3b2c', (x, y, c, m) => { ring(c, m, 57, '#d9c07a', 3); for (let i = 0; i < 7; i++) { const a = i * .898; disc(c + Math.cos(a) * 24, m - 6 + Math.sin(a) * 24, 13, '#e7dcc0'); } disc(c, m - 6, 13, '#c6912c'); rect(c - 2, m + 28, 4, 22, '#d9c07a'); });

  // ---- Posters, 128 x 192 (row at 1536) ----
  let px = 0; const py = 1536;
  const poster = (name, trades, bg, draw) => { const x = px, y = py; px += 128; state = x * 3 + 11; clip(x, y, 128, 192, () => { rect(x, y, 128, 192, bg); draw(x, y, x + 64); wear(x, y, 128, 192, .6); }); add('poster', name, x, y, 128, 192, { words: trades.map(t => t === '*' ? -2 : words.indexOf(t)) }); };
  const wrap = (rows, f, x, y, step, size, colour, align = 'center', width = 114) => rows.forEach((r, i) => text(r, f, x, y + i * step, width, size, colour, 0, null, align));
  poster('Sleva', ['*'], '#d7141a', (x, y, c) => { text('SLEVA', 'fat', c, y + 40, 116, 52, '#fff'); text('až', 'black', c, y + 74, 60, 18, '#ffe100'); text('−50 %', 'fat', c, y + 112, 118, 58, '#ffe100'); text('na vybrané zboží', 'sans', c, y + 164, 112, 14, '#fff'); });
  poster('Výprodej', ['*'], '#ffd800', (x, y, c) => { text('VÝPRODEJ', 'fat', c, y + 44, 118, 40, '#c1121f'); text('VŠE MUSÍ PRYČ', 'black', c, y + 86, 116, 16, '#111'); rect(x + 10, y + 108, 108, 4, '#111'); text('končíme', 'comic', c, y + 140, 110, 30, '#111'); text('30. 6.', 'black', c, y + 170, 90, 18, '#c1121f'); });
  poster('Polední menu', ['RESTAURACE', 'PIVNICE', 'BISTRO'], '#f8f3e4', (x, y, c) => { text('Polední menu', 'serif', c, y + 18, 112, 18, '#7a1712'); rect(x + 14, y + 31, 100, 1.5, '#7a1712'); wrap(['Hovězí vývar  39,-', 'Svíčková, knedlík  169,-', 'Smažený sýr, br.  159,-', 'Kuřecí řízek  165,-', 'Guláš, 5 knedl.  159,-', 'Čočka, vejce  129,-', 'Salát s kozím sýrem 155,-', 'Palačinky  79,-'], 'sans', x + 8, y + 46, 16, 11, '#222', 'left', 112); text('11–15 h', 'serif', c, y + 178, 80, 14, '#7a1712'); });
  poster('Koncert', ['*'], '#1a1238', (x, y, c) => { for (let i = 0; i < 12; i++) { day.fillStyle = `hsla(${270 + i * 9},90%,${35 + i * 3}%,.5)`; day.beginPath(); day.arc(x + rnd() * 128, y + 40 + rnd() * 90, 10 + rnd() * 26, 0, 7); day.fill(); } text('MLHA', 'fat', c, y + 40, 110, 50, '#fff'); text('nad řekou', 'script', c, y + 78, 110, 20, '#ffe08a'); text('14. 9.', 'black', c, y + 132, 90, 28, '#fff'); text('Klub Podloubí', 'sans', c, y + 164, 112, 15, '#fff'); });
  poster('Nabídka práce', ['POTRAVINY', 'PEKAŘSTVÍ', 'RESTAURACE', 'BISTRO', 'KAVÁRNA', 'ŘEZNICTVÍ', 'DROGERIE'], '#ffffff', (x, y, c) => { text('Hledáme', 'black', c, y + 24, 112, 22, '#0c4a8a'); wrap(['prodavačku', 'nebo prodavače'], 'sans', c, y + 54, 20, 16, '#111'); wrap(['i na zkrácený', 'úvazek', 'nástup ihned'], 'sans', c, y + 104, 18, 13, '#333'); text('info uvnitř', 'comic', c, y + 168, 104, 18, '#c1121f'); });
  poster('Ceník nehtů', ['KOSMETIKA', 'MASÁŽE'], '#fde4ee', (x, y, c) => { text('CENÍK', 'round', c, y + 20, 100, 22, '#98184f'); wrap(['Manikúra', 'Gelové nehty', 'Doplnění', 'Pedikúra', 'Gel lak', 'Prodl. řas', 'Obočí'], 'sans', x + 8, y + 48, 19, 11, '#5b1032', 'left', 70); wrap(['250', '690', '490', '450', '350', '890', '150'], 'sans', x + 120, y + 48, 19, 11, '#5b1032', 'right', 40); });
  poster('Střihy', ['KADEŘNICTVÍ'], '#ece6dc', (x, y, c) => { const g = day.createLinearGradient(0, y, 0, y + 192); g.addColorStop(0, '#d9c2ae'); g.addColorStop(1, '#8d6b58'); day.fillStyle = g; day.fillRect(x, y, 128, 192); day.fillStyle = '#3a2318'; day.beginPath(); day.ellipse(c, y + 74, 38, 46, 0, 0, 7); day.fill(); day.fillStyle = '#e8bf9f'; day.beginPath(); day.ellipse(c + 5, y + 80, 25, 33, .1, 0, 7); day.fill(); day.fillStyle = '#3a2318'; day.beginPath(); day.ellipse(c - 8, y + 54, 36, 21, -.35, 0, 7); day.fill(); day.fillStyle = '#e8bf9f'; day.fillRect(c - 7, y + 108, 22, 24); day.fillStyle = '#1d1d22'; day.beginPath(); day.ellipse(c + 3, y + 158, 56, 32, 0, 0, 7); day.fill(); text('barva · střih · melír', 'thin', c, y + 178, 116, 13, '#fff'); });
  poster('Kebab', ['BISTRO'], '#ffcf33', (x, y, c) => { [['KEBAB V CHLEBU', '129,-'], ['DÜRÜM TORTILLA', '139,-'], ['KEBAB TALÍŘ', '179,-']].forEach(([a, p], i) => { const t = y + 6 + i * 62; rect(x + 6, t, 116, 56, '#c0141c'); for (let k = 0; k < 16; k++) { day.fillStyle = ['#d9974b', '#6fae34', '#f0e3c0', '#a3341f', '#8d4a1d'][k % 5]; day.beginPath(); day.ellipse(x + 26 + rnd() * 76, t + 12 + rnd() * 20, 9, 5, rnd() * 3, 0, 7); day.fill(); } text(a, 'black', x + 10, t + 47, 72, 10, '#fff', 0, null, 'left'); text(p, 'fat', x + 118, t + 46, 40, 17, '#ffe100', 0, null, 'right'); }); });
  poster('Losy', ['TRAFIKA', 'POTRAVINY'], '#0b57a4', (x, y, c) => { text('LOSY', 'fat', c, y + 34, 110, 48, '#ffe100'); text('Zlatá podkova', 'round', c, y + 70, 112, 16, '#fff'); disc(c, y + 116, 34, '#f0b81b'); disc(c, y + 116, 22, '#0b57a4'); rect(c - 9, y + 126, 18, 28, '#0b57a4'); text('20 000 000 Kč', 'black', c, y + 172, 116, 16, '#fff'); });
  poster('Ovoce', ['POTRAVINY', 'OVOCE A ZELENINA'], '#eaf6dc', (x, y, c) => { for (let i = 0; i < 60; i++) fruit(x + rnd() * 128, y + 60 + rnd() * 84, 11 + rnd() * 8); text('ČERSTVÉ', 'black', c, y + 22, 114, 24, '#1f6b22'); text('každý den', 'comic', c, y + 46, 100, 18, '#d7141a'); text('od 6 hodin', 'black', c, y + 172, 104, 18, '#1f6b22'); });
  poster('Divadlo', ['*'], '#e7e1d2', (x, y, c) => { rect(x + 8, y + 8, 112, 112, '#b0301f'); disc(c - 14, y + 62, 30, '#e7e1d2'); disc(c + 18, y + 72, 24, '#1b1b1b'); text('Rozbitý džbán', 'didone', c, y + 138, 116, 20, '#1b1b1b'); text('Divadlo Na Prkně', 'sans', c, y + 160, 112, 12, '#1b1b1b'); text('červen – září', 'sans', c, y + 177, 112, 11, '#1b1b1b'); });
  poster('Kurzy', ['BANKA', 'SMĚNÁRNA'], '#0e0e10', (x, y, c) => { text('KURZY · RATES', 'sans', c, y + 16, 112, 13, '#ffd200', .6); ['EUR 24,10', 'USD 21,05', 'GBP 27,90', 'CHF 25,85', 'PLN  5,62', 'HUF  6,04', 'JPY 13,90'].forEach((s, i) => text(s, 'deco', c, y + 40 + i * 21, 112, 18, '#ff4a2e', .95)); });
  poster('Vlasy a řasy', ['LÉKÁRNA', 'OPTIKA', 'DROGERIE'], '#e4f3ee', (x, y, c) => { disc(c, y + 78, 44, '#9ed8c4'); disc(c - 14, y + 66, 13, '#fff'); disc(c + 18, y + 88, 18, '#fff'); disc(c + 4, y + 104, 9, '#fff'); text('Pyl? Prach?', 'geo', c, y + 20, 114, 18, '#0b6b55'); text('Poradíme vám', 'geo', c, y + 144, 114, 16, '#0b6b55'); text('bez objednání', 'sans', c, y + 168, 100, 13, '#0b6b55'); });
  poster('Káva', ['KAVÁRNA', 'CUKRÁRNA', 'PEKAŘSTVÍ', 'ZMRZLINA'], '#2b221d', (x, y, c) => { wrap(['espresso  59', 'flat white  85', 'cappuccino  75', 'filtr  79', 'matcha  95', 'limonáda  79', 'bábovka  69', 'větrník  65'], 'hand', x + 12, y + 44, 18, 16, '#f3ead8', 'left', 106); text('dnes', 'hand', c, y + 20, 90, 26, '#f1c27d'); });
  poster('Móda', ['MÓDA', 'OBUV', 'SPORT'], '#c9cfd4', (x, y, c) => { const g = day.createLinearGradient(x, 0, x + 128, 0); g.addColorStop(0, '#c4ccd3'); g.addColorStop(1, '#eceff1'); day.fillStyle = g; day.fillRect(x, y, 128, 192); day.fillStyle = '#d9a98a'; day.beginPath(); day.ellipse(c, y + 36, 12, 15, 0, 0, 7); day.fill(); day.fillStyle = '#2c1d17'; day.beginPath(); day.ellipse(c, y + 27, 14, 11, 0, 0, 7); day.fill(); day.fillStyle = '#1f3a5f'; day.beginPath(); day.moveTo(c - 24, y + 56); day.lineTo(c + 24, y + 56); day.lineTo(c + 36, y + 150); day.lineTo(c - 36, y + 150); day.fill(); day.fillStyle = '#d9a98a'; day.fillRect(c - 14, y + 150, 9, 30); day.fillRect(c + 5, y + 150, 9, 30); text('nová kolekce', 'thin', c, y + 174, 118, 19, '#111'); });
  poster('Kratom', ['TRAFIKA', 'POTRAVINY', 'BAR', ''], '#11331c', (x, y, c) => { for (let i = 0; i < 9; i++) { day.save(); day.translate(c, y + 96); day.rotate(i * .7); day.fillStyle = i % 2 ? '#3f9b3a' : '#2c7a33'; day.beginPath(); day.ellipse(0, 34, 10, 30, 0, 0, 7); day.fill(); day.restore(); } text('KRATOM', 'black', c, y + 24, 114, 28, '#d9ff52'); text('CBD · 18+', 'black', c, y + 170, 108, 20, '#fff'); });

  // ---- Notices on doors, 64 x 96 (row at 1728), then stickers and odd pieces ----
  let nx = 0; const ny = 1728;
  const note = (name, bg, draw, more = {}) => { const x = nx, y = ny; nx += 64; state = x + 3; clip(x, y, 64, 96, () => { rect(x, y, 64, 96, bg); draw(x, y, x + 32); }); add('note', name, x, y, 64, 96, more); };
  const hours = (rows, ink) => (x, y, c) => { text('Otevírací doba', 'sans', c, y + 9, 58, 9, ink); rows.forEach(([d, h], i) => { text(d, 'sans', x + 5, y + 24 + i * 11, 20, 8, ink, 0, null, 'left'); text(h, 'sans', x + 60, y + 24 + i * 11, 38, 8, ink, 0, null, 'right'); }); };
  const week = (a, so, ne) => [['Po', a], ['Út', a], ['St', a], ['Čt', a], ['Pá', a], ['So', so], ['Ne', ne]];
  note('hours-shop', '#f6f6f2', hours(week('9–18', '9–12', 'zavřeno'), '#16243c'), { hours: 1 });
  note('hours-late', '#ffffff', hours(week('7–23', '7–23', '8–22'), '#a3121a'), { hours: 1 });
  note('hours-pub', '#1d1d1d', hours(week('11–24', '11–24', '11–22'), '#f4e7c5'), { hours: 1 });
  note('hours-cafe', '#efe6d4', hours(week('8–19', '9–19', '10–18'), '#3b2417'), { hours: 1 });
  note('stickers-cards', '#eceae2', (x, y) => { [['#17307c', 'KARTA'], ['#e8e8e8', 'PLATBA'], ['#0a7d4d', 'KASA'], ['#fff', 'EUR €']].forEach(([c, t], i) => { rect(x + 4 + i % 2 * 29, y + 6 + (i >> 1) * 24, 27, 19, c); text(t, 'black', x + 17.5 + i % 2 * 29, y + 16 + (i >> 1) * 24, 24, 7, i === 0 || i === 2 ? '#fff' : '#222'); }); rect(x + 4, y + 56, 56, 34, '#fff'); text('stravenky', 'sans', x + 32, y + 66, 50, 9, '#333'); text('bereme', 'sans', x + 32, y + 79, 50, 9, '#333'); });
  note('no-icecream', '#ffffff', (x, y, c) => { ring(c, y + 40, 25, '#cf1820', 5); day.fillStyle = '#c98c43'; day.beginPath(); day.moveTo(c - 9, y + 38); day.lineTo(c + 9, y + 38); day.lineTo(c, y + 60); day.fill(); disc(c, y + 33, 10, '#f5b9cc'); day.strokeStyle = '#cf1820'; day.lineWidth = 5; day.beginPath(); day.moveTo(c - 18, y + 58); day.lineTo(c + 18, y + 22); day.stroke(); text('se zmrzlinou', 'sans', c, y + 76, 58, 9, '#111'); text('nevstupujte', 'sans', c, y + 87, 58, 9, '#111'); });
  note('back-soon', '#fff7b8', (x, y, c) => { text('Přijdu', 'comic', c, y + 26, 54, 16, '#1c2a6b'); text('hned!', 'comic', c, y + 48, 54, 18, '#1c2a6b'); text('14:30', 'comic', c, y + 72, 54, 14, '#1c2a6b'); });
  note('cctv', '#ffd400', (x, y, c) => { rect(c - 18, y + 18, 28, 13, '#111'); disc(c + 14, y + 24, 6, '#111'); rect(c - 6, y + 31, 4, 10, '#111'); text('OBJEKT', 'black', c, y + 56, 56, 11, '#111'); text('STŘEŽEN', 'black', c, y + 69, 56, 11, '#111'); text('KAMEROU', 'black', c, y + 82, 56, 11, '#111'); });
  note('pull', '#2b2b2b', (x, y, c) => { text('SEM', 'black', c, y + 48, 56, 24, '#fff'); });
  note('push', '#2b2b2b', (x, y, c) => { text('TAM', 'black', c, y + 48, 56, 24, '#fff'); });
  note('lost-cat', '#fdfdfa', (x, y, c) => { text('ZTRATIL SE', 'black', c, y + 9, 58, 10, '#111'); text('KOCOUR', 'black', c, y + 20, 58, 11, '#111'); disc(c, y + 48, 16, '#6d6a66'); for (const u of [-1, 1]) { day.fillStyle = '#6d6a66'; day.beginPath(); day.moveTo(c + u * 15, y + 44); day.lineTo(c + u * 13, y + 27); day.lineTo(c + u * 3, y + 35); day.fill(); disc(c + u * 6, y + 46, 2.5, '#d9e24a'); } text('Mourek', 'hand', c, y + 74, 54, 13, '#111'); text('odměna', 'sans', c, y + 87, 54, 9, '#111'); });
  note('moved', '#ffffff', (x, y, c) => { text('Přestěhovali', 'sans', c, y + 18, 58, 10, '#111'); text('jsme se', 'sans', c, y + 31, 58, 10, '#111'); text('→', 'black', c, y + 54, 50, 34, '#c1121f'); text('o dva domy', 'sans', c, y + 78, 58, 10, '#111'); });
  note('inventory', '#ffffff', (x, y, c) => { text('Dnes', 'black', c, y + 22, 56, 13, '#111'); text('zavřeno', 'black', c, y + 38, 58, 13, '#c1121f'); text('inventura', 'sans', c, y + 60, 56, 11, '#111'); text('Děkujeme', 'hand', c, y + 80, 54, 11, '#111'); });
  note('wifi', '#0d6d9c', (x, y, c) => { for (const r of [8, 16, 24]) { day.strokeStyle = '#fff'; day.lineWidth = 4; day.beginPath(); day.arc(c, y + 52, r, -2.4, -.75); day.stroke(); } disc(c, y + 52, 3, '#fff'); text('WiFi zdarma', 'sans', c, y + 78, 58, 10, '#fff'); });
  note('dog', '#ffffff', (x, y, c) => { ring(c, y + 38, 23, '#1259a5', 4); day.fillStyle = '#111'; day.fillRect(c - 12, y + 34, 22, 9); day.fillRect(c - 12, y + 42, 4, 10); day.fillRect(c + 6, y + 42, 4, 10); day.fillRect(c + 6, y + 26, 10, 9); text('Tady musím', 'sans', c, y + 74, 58, 10, '#111'); text('počkat', 'sans', c, y + 86, 58, 10, '#111'); });
  note('paper', '#e9e6dc', (x, y, c) => { text('PRODEJ', 'black', c, y + 20, 58, 12, '#111'); text('garsonka 32 m²', 'sans', c, y + 38, 58, 8, '#111'); text('RK nevolat', 'sans', c, y + 52, 56, 9, '#c1121f'); for (let i = 0; i < 8; i++) { day.strokeStyle = '#777'; day.lineWidth = 1; day.beginPath(); day.moveTo(x + i * 8, y + 70); day.lineTo(x + i * 8, y + 96); day.stroke(); } });

  // To let banner, awning text and vinyl words along the second half of that row
  const strip = (set, name, x, y, w, h, more, draw) => { state = x + y; clip(x, y, w, h, draw); add(set, name, x, y, w, h, more); };
  strip('let', 'K pronájmu', 1024, 1728, 256, 96, { }, () => { rect(1024, 1728, 256, 96, '#ffffff'); text('K PRONÁJMU', 'black', 1152, 1756, 240, 34, '#c8102e'); text('nebytový prostor 64 m²', 'sans', 1152, 1782, 236, 16, '#111'); text('tel. 777 000 000', 'black', 1152, 1805, 236, 20, '#111'); });
  strip('let', 'Pronajmu', 1280, 1728, 256, 96, { }, () => { rect(1280, 1728, 256, 96, '#ffde00'); text('PRONAJMU', 'fat', 1408, 1760, 236, 48, '#111'); text('obchod, sklad · 777 000 000', 'sans', 1408, 1804, 240, 17, '#111'); });
  strip('paper', 'noviny', 1536, 1728, 512, 96, { }, () => {
    rect(1536, 1728, 512, 96, '#b9ab90');
    for (let i = 0; i < 26; i++) { const x = 1536 + rnd() * 500 - 30, y = 1728 + rnd() * 90 - 30, w = 60 + rnd() * 50, h = 44 + rnd() * 34; day.save(); day.translate(x + w / 2, y + h / 2); day.rotate((rnd() - .5) * .16); day.fillStyle = ['#d8cdb4', '#c9bda2', '#e2d9c4', '#cfc09f'][i % 4]; day.fillRect(-w / 2, -h / 2, w, h); day.strokeStyle = 'rgba(60,50,40,.25)'; day.strokeRect(-w / 2, -h / 2, w, h); day.fillStyle = 'rgba(50,46,42,.75)'; day.fillRect(-w / 2 + 4, -h / 2 + 4, w * .6, 5); for (let r = 0; r < h / 3 - 5; r++) for (let k = 0; k < 3; k++) { day.fillStyle = `rgba(60,56,52,${.25 + rnd() * .3})`; day.fillRect(-w / 2 + 4 + k * w / 3, -h / 2 + 13 + r * 3, w / 3 - 7, 1.2); } if (i % 3 === 0) { day.fillStyle = 'rgba(80,76,72,.7)'; day.fillRect(0, 0, w * .4, h * .34); } day.restore(); }
  });

  // ---- Window vinyl, 512 x 32 cut out (rows at 1824) ----
  [['káva · snídaně · dorty', 'script', '#fbf7ee', ['KAVÁRNA', 'CUKRÁRNA', 'PEKAŘSTVÍ']], ['pivo · víno · česká kuchyně', 'serif', '#f2e2b4', ['RESTAURACE', 'PIVNICE']], ['dámské · pánské · dětské', 'thin', '#ffffff', ['KADEŘNICTVÍ', 'MÓDA', 'OBUV']], ['OTEVŘENO DENNĚ 7–23', 'black', '#ffe100', ['POTRAVINY', 'TRAFIKA']],
    ['volně prodejné léky · kosmetika', 'geo', '#ffffff', ['LÉKÁRNA', 'DROGERIE']], ['výkup · prodej · opravy', 'sans', '#ffffff', ['ŠPERKY', 'MOBILY', 'ELEKTRO', 'KNIHKUPECTVÍ', 'STAROŽITNOSTI']], ['hypotéky · účty · poradenství', 'geo', '#ffffff', ['BANKA', 'REALITY']], ['masáže · manikúra · pedikúra', 'script', '#ffd7e6', ['KOSMETIKA', 'MASÁŽE']],
  ].forEach(([s, f, ink, t], i) => { const x = i % 4 * 512, y = 1824 + (i >> 2) * 32; strip('vinyl', s, x, y, 512, 32, { words: t.map(w => words.indexOf(w)) }, () => { day.fillStyle = ink; day.fillRect(x, y, 512, 32); text(s, f, x + 256, y + 17, 500, 25, ink); }); });
  const fx = 1888;
  // Bank machine face, fridge door, gambling window film, tags for shutters, plain lit and unlit swatches
  strip('atm', 'bankomat', 0, fx, 128, 160, {}, () => { rect(0, fx, 128, 160, '#d8dcdf'); rect(0, fx, 128, 30, '#123a6b', .8); text('BANKOMAT 24 h', 'sans', 64, fx + 16, 118, 15, '#fff', 1); rect(16, fx + 38, 64, 48, '#0d2033', .1); rect(20, fx + 42, 56, 40, '#2c86c9', .85); text('Vložte kartu', 'sans', 48, fx + 62, 52, 9, '#fff', 1); rect(90, fx + 40, 24, 8, '#39ff7a', .9); rect(92, fx + 52, 20, 26, '#8d9499'); for (let i = 0; i < 12; i++) rect(24 + i % 3 * 15, fx + 94 + (i / 3 | 0) * 12, 11, 8, '#5b6166'); rect(78, fx + 98, 40, 8, '#2a2d30'); rect(12, fx + 146, 104, 9, '#24272a'); });
  strip('fridge', 'chlazené nápoje', 128, fx, 128, 160, {}, () => { rect(128, fx, 128, 160, '#e7edf0', .55); rect(136, fx + 22, 112, 130, '#e9f4fa', .8); text('CHLAZENÉ NÁPOJE', 'black', 192, fx + 11, 118, 12, '#0a58a6', .9); for (let r = 0; r < 4; r++) { rect(136, fx + 52 + r * 33, 112, 3, '#9aa6ad', .3); for (let k = 0; k < 11; k++) { const c = ['#c4141d', '#e58a00', '#12833a', '#1b5fb4', '#f2d21b', '#5b2a1a'][(r * 3 + (k >> 1)) % 6]; rect(138 + k * 10, fx + 28 + r * 33, 7, 24, c, .55); rect(140 + k * 10, fx + 24 + r * 33, 3, 5, '#eee', .5); } } });
  strip('film', 'herna', 256, fx, 256, 160, { words: [words.indexOf('BAR')] }, () => { const g = day.createLinearGradient(256, fx, 512, fx + 160); rect(256, fx, 256, 160, '#1b1550', .12); g.addColorStop(0, '#1b1550'); g.addColorStop(.6, '#5b1470'); g.addColorStop(1, '#a5124f'); day.fillStyle = g; day.fillRect(256, fx, 256, 160); for (let i = 0; i < 18; i++) disc(270 + rnd() * 230, fx + 10 + rnd() * 140, 2 + rnd() * 5, '#ffe36b', .4); text('777', 'fat', 384, fx + 58, 220, 88, '#ffd629', .5, '#7a0d12'); text('AUTOMATY · RULETA', 'black', 384, fx + 118, 236, 20, '#fff', .4); text('vstup od 18 let', 'sans', 384, fx + 144, 200, 14, '#fff', .3); });
  strip('film', 'potraviny', 512, fx, 256, 160, { words: [words.indexOf('POTRAVINY'), words.indexOf('OVOCE A ZELENINA')] }, () => { rect(512, fx, 256, 160, '#dff0c2', .06); for (let i = 0; i < 190; i++) fruit(512 + rnd() * 256, fx + 34 + rnd() * 130, 9 + rnd() * 9); rect(512, fx, 256, 36, '#0a7a35', .08); text('pivo · víno · cigarety', 'black', 640, fx + 19, 240, 19, '#fff', .1); });
  strip('film', 'elektro', 768, fx, 256, 160, { words: ['MOBILY', 'ELEKTRO', 'TRAFIKA', 'ŠPERKY'].map(w => words.indexOf(w)) }, () => { rect(768, fx, 256, 160, '#f7d308', .08); ['VÝKUP ZLATA', 'PŮJČKY IHNED', 'OPRAVY MOBILŮ', 'KOPÍROVÁNÍ', 'KLÍČE NA POČKÁNÍ'].forEach((t, i) => { rect(772, fx + 4 + i * 31, 248, 28, i % 2 ? '#c4141d' : '#111', .06); text(t, 'black', 896, fx + 19 + i * 31, 236, 20, i % 2 ? '#fff' : '#ffd400', .1); }); });
  strip('film', 'zelený kříž', 1024, fx, 256, 160, { words: [words.indexOf('LÉKÁRNA')] }, () => { const g = day.createLinearGradient(1024, 0, 1280, 0); rect(1024, fx, 256, 160, '#dff3e6', .1); g.addColorStop(0, '#9fdcb8'); g.addColorStop(1, '#eefaf2'); day.fillStyle = g; day.fillRect(1024, fx, 256, 160); for (let i = 0; i < 7; i++) cross(1050 + i * 34, fx + 30 + (i * 53) % 100, 10 + i % 3 * 5, '#ffffff', .15); text('zdraví na dosah', 'geo', 1152, fx + 130, 236, 22, '#0b6b38', .1); });
  strip('swatch', 'white', 1280, fx, 32, 32, {}, () => rect(1280, fx, 32, 32, '#fff6e4', 1));
  strip('swatch', 'cold', 1312, fx, 32, 32, {}, () => rect(1312, fx, 32, 32, '#eaf3ff', 1));
  strip('swatch', 'frost', 1344, fx, 32, 32, {}, () => rect(1344, fx, 32, 32, '#cfd6d8', .1));
  // Little stone, tile and mosaic swatches repeat over surrounds: 96 px squares.
  const tile = (name, x, draw) => strip('tile', name, x, fx + 40, 96, 96, {}, () => { rect(x, fx + 40, 96, 96, '#888'); draw(x, fx + 40); });
  tile('cream', 1280, (x, y) => { for (let i = 0; i < 24; i++) { const u = i % 4 * 24, v = (i / 4 | 0) * 16, k = rnd() * 14; rect(x + u, y + v, 23, 15, `rgb(${206 + k},${194 + k},${160 + k})`); day.fillStyle = 'rgba(255,255,255,.25)'; day.fillRect(x + u + 2, y + v + 2, 16, 2); } });
  tile('green', 1376, (x, y) => { for (let i = 0; i < 24; i++) { const u = i % 4 * 24, v = (i / 4 | 0) * 16, k = rnd() * 22; rect(x + u, y + v, 23, 15, `rgb(${24 + k},${74 + k},${58 + k})`); day.fillStyle = 'rgba(255,255,255,.22)'; day.fillRect(x + u + 2, y + v + 2, 15, 2); } });
  tile('mosaic', 1472, (x, y) => { for (let i = 0; i < 576; i++) { const u = i % 24 * 4, v = (i / 24 | 0) * 4, c = [[92, 116, 132], [126, 146, 156], [70, 92, 110], [168, 176, 172]][rnd() * 4 | 0]; rect(x + u, y + v, 3.4, 3.4, `rgb(${c})`); } });
  tile('oxblood', 1568, (x, y) => { for (let i = 0; i < 24; i++) { const u = i % 4 * 24, v = (i / 4 | 0) * 16, k = rnd() * 26; rect(x + u, y + v, 23, 15, `rgb(${88 + k},${26 + k * .4},${22 + k * .3})`); day.fillStyle = 'rgba(255,255,255,.2)'; day.fillRect(x + u + 2, y + v + 2, 14, 2); } });
  tile('terrazzo', 1664, (x, y) => { rect(x, y, 96, 96, '#8f8a82'); for (let i = 0; i < 700; i++) { day.fillStyle = ['#c9c3b6', '#5f5b55', '#a5907a', '#e0dbd0'][rnd() * 4 | 0]; day.fillRect(x + rnd() * 95, y + rnd() * 95, 1 + rnd() * 3, 1 + rnd() * 2); } });
  tile('granite', 1760, (x, y) => { rect(x, y, 96, 96, '#3a3937'); for (let i = 0; i < 1500; i++) { day.fillStyle = ['#565450', '#2a2928', '#6e6a65', '#474542'][rnd() * 4 | 0]; day.fillRect(x + rnd() * 96, y + rnd() * 96, 1 + rnd() * 2, 1 + rnd() * 2); } });
  tile('wood', 1856, (x, y) => { rect(x, y, 96, 96, '#6b4022'); for (let i = 0; i < 220; i++) { day.fillStyle = `rgba(${rnd() < .5 ? '40,20,8' : '150,96,52'},${.1 + rnd() * .22})`; day.fillRect(x + rnd() * 96, y, 1 + rnd() * 1.5, 96); } });
  tile('ribbed', 1952, (x, y) => { for (let i = 0; i < 12; i++) { const g = day.createLinearGradient(0, y + i * 8, 0, y + i * 8 + 8); g.addColorStop(0, '#c9cccc'); g.addColorStop(.5, '#9b9f9f'); g.addColorStop(1, '#6f7373'); day.fillStyle = g; day.fillRect(x, y + i * 8, 96, 8); } });

  // ---- Pictures ----
  for (const p of pictures) {
    const i = new Image(); i.src = p.src; await i.decode();
    const at = p.over ? items.find(o => o.name === p.over && o.set === 'blade') : null, [x, y, w, h] = at ? at.rect : p.rect;
    const k = Math.min(i.width / w, i.height / h), cw = w * k, ch = h * k;
    rect(x, y, w, h, '#fff', p.lit);
    day.imageSmoothingQuality = 'high'; day.drawImage(i, (i.width - cw) / 2, (i.height - ch) / 2, cw, ch, x, y, w, h);
    if (p.set === 'goods') {
      // Work out what is background at full size, then bring picture and cut-out down together.
      const big = document.createElement('canvas'); big.width = i.width; big.height = i.height;
      const g = big.getContext('2d', { willReadFrequently: true }); g.drawImage(i, 0, 0);
      const d = g.getImageData(0, 0, i.width, i.height), t = d.data;
      let left = i.width, right = 0, top = i.height, foot = 0;
      for (let k = 0; k < t.length; k += 4) {
        const pink = Math.min(t[k], t[k + 2]) - t[k + 1], a = Math.max(0, Math.min(1, (150 - pink) / 90));
        // Take the magenta back out of soft edges.
        if (pink > 25) { const cut = pink * .9; t[k] -= cut; t[k + 2] -= cut; }
        t[k + 3] = a * 255;
        if (a > .5) { const u = k / 4 % i.width, v = k / 4 / i.width | 0; left = Math.min(left, u); right = Math.max(right, u); top = Math.min(top, v); foot = Math.max(foot, v); }
      }
      g.putImageData(d, 0, 0);
      const scale = Math.min((w - 12) / (right - left + 1), (h - 6) / (foot - top + 1)), sw = (right - left + 1) * scale, sh = (foot - top + 1) * scale;
      day.clearRect(x, y, w, h); solid.fillStyle = '#000'; solid.fillRect(x, y, w, h);
      day.drawImage(big, left, top, right - left + 1, foot - top + 1, x + (w - sw) / 2, y + h - sh, sw, sh);
      const small = day.getImageData(x, y, w, h), mask = solid.getImageData(x, y, w, h);
      for (let k = 0; k < small.data.length; k += 4) { const a = small.data[k + 3]; mask.data[k] = mask.data[k + 1] = mask.data[k + 2] = a; small.data[k + 3] = 255; if (a < 8) small.data[k] = small.data[k + 1] = small.data[k + 2] = 60; }
      day.putImageData(small, x, y); solid.putImageData(mask, x, y);
      continue;
    }
    if (p.set !== 'room') { state = x + y; wear(x, y, w, h, .4); }
    if (at) at.lit = p.lit > 0;
    else if (p.set !== 'room') add(p.set, p.file, x, y, w, h, { words: p.words, lit: p.lit > .2 });
  }

  // Drawn pieces that a picture now does better.
  const better = { poster: ['Sleva', 'Výprodej', 'Koncert', 'Střihy', 'Kebab', 'Losy', 'Ovoce', 'Divadlo', 'Móda'], film: ['herna', 'potraviny', 'zelený kříž'], blade: ['Hradobor'] };
  for (let i = items.length; i--;) if (better[items[i].set]?.includes(items[i].name)) items.splice(i, 1);

  const a = day.getImageData(0, 0, S, H), b = solid.getImageData(0, 0, S, H).data, c = glow.getImageData(0, 0, S, H).data, out = new Uint8Array(S * H * 4);
  for (let i = 0; i < a.data.length; i += 4) { out[i] = a.data[i]; out[i + 1] = a.data[i + 1]; out[i + 2] = a.data[i + 2]; out[i + 3] = Math.round(b[i] / 255 * (128 + c[i] * 127 / 255)); }
  let s = ''; for (let i = 0; i < out.length; i += 32768) s += String.fromCharCode(...out.subarray(i, i + 32768));
  return { rgba: btoa(s), items };
};

// Colour type 6 PNG with the filter that suits flat art, small enough to keep in git.
import { deflateSync, crc32 } from 'node:zlib';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
function png(rgba, w, h, channels = 4) {
  const chunk = (t, d) => { const b = Buffer.concat([Buffer.from(t), d]), n = Buffer.alloc(4), c = Buffer.alloc(4); n.writeUInt32BE(d.length); c.writeUInt32BE(crc32(b)); return Buffer.concat([n, b, c]); };
  const row = w * channels, raw = Buffer.alloc((row + 1) * h);
  for (let y = 0; y < h; y++) { raw[y * (row + 1)] = 1; for (let x = 0; x < row; x++) raw[y * (row + 1) + 1 + x] = rgba[y * row + x] - (x < channels ? 0 : rgba[y * row + x - channels]); }
  const head = Buffer.alloc(13); head.writeUInt32BE(w); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = channels === 4 ? 6 : 2;
  return Buffer.concat([Buffer.from('89504e470d0a1a0a', 'hex'), chunk('IHDR', head), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0))]);
}

const browser = await chromium.launch({ channel: 'chrome', headless: true, args: ['--disable-gpu', '--disable-background-networking'] });
try {
  const p = await browser.newPage(); p.on('pageerror', e => { throw e; });
  await p.route('http://art.invalid/**', (r) => {
    const name = r.request().url().split('/').pop();
    return name ? r.fulfill({ contentType: 'image/png', body: readFileSync(join(artDir, name)) }) : r.fulfill({ contentType: 'text/html', body: '<!doctype html>' });
  });
  await p.goto('http://art.invalid/');
  const { rgba, items } = await p.evaluate(`(${page})(${JSON.stringify(F)}, ${JSON.stringify(words)}, ${JSON.stringify(PICTURES)})`);
  const bytes = Buffer.from(rgba, 'base64');
  // WebP keeps alpha exact and colours under the cut-out; Pillow writes it through uv.
  execFileSync('uv', ['run', '--with', 'pillow', 'python', '-c', 'import sys;from PIL import Image;Image.frombytes("RGBA",(2048,4608),sys.stdin.buffer.read()).save(sys.argv[1],quality=92,exact=True,method=6,alpha_quality=100)',
    fileURLToPath(new URL('rust/assets/shop-art-v1.webp', root))], { input: bytes });
  writeFileSync(new URL('rust/assets/shop-art-v1.json', root), '[\n' + items.map(i => ' ' + JSON.stringify(i)).join(',\n') + '\n]\n');
  const at = process.argv.indexOf('--preview');
  if (at > 0) {
    const dir = process.argv[at + 1]; mkdirSync(dir, { recursive: true });
    const d = Buffer.alloc(2048 * 4608 * 3), n = Buffer.alloc(2048 * 4608 * 3);
    for (let i = 0; i < 2048 * 4608; i++) { const a = bytes[i * 4 + 3], there = Math.min(1, a / 128), g = Math.max(0, (a - 128) / 127); for (let k = 0; k < 3; k++) { d[i * 3 + k] = bytes[i * 4 + k] * there + 170 * (1 - there); n[i * 3 + k] = bytes[i * 4 + k] * there * Math.min(1, .12 + g); } }
    writeFileSync(join(dir, 'shop-art-day.png'), png(d, 2048, 4608, 3)); writeFileSync(join(dir, 'shop-art-night.png'), png(n, 2048, 4608, 3));
  }
  console.log(items.length, 'pieces');
} finally { await browser.close(); }
