---
read_when: Working on how the city looks through the year (tree leaves, blossom, autumn colours, grass, fields), on the game's date, or on anything in src/weather.ts, src/sky.ts or src/map/vegetation.ts that depends on the month.
---

# Plan 023: Seasons

The city looks like high summer all year, except that broadleaf trees are bare from
December to February and snow can fall. This plan gives the game a date and lets the
trees, the grass, the fields, the light and the weather follow it, so that April,
July, October and January each look like themselves.

## Status and starting point

- Status: STEPS 1–4 RELEASED in v0.5.2. Ground timing, the tree pool check and
  physical phone validation remain open. See the 3 October report in [the index](README.md).
- Effort: four to five days for phases 1–4. Risk: medium for the trees (two renderers,
  the shadow pass, and the costliest shader in a wood); low for the rest.
- Planned at: `c2c76265e35c795e07a2b0b33f63ebb3f3db5afa`, 2 October 2026, from reading
  the code only. Nothing was run or measured while planning.

Before editing run `git status --short` and:

```sh
git diff --stat c2c76265e35c795e07a2b0b33f63ebb3f3db5afa..HEAD -- src/weather.ts src/sky.ts src/shading.ts src/map/vegetation.ts src/webgpu/trees.ts src/webgpu.ts src/clock.ts
```

## Current state

- `src/weather.ts`: `season(month)` sorts the real month into four seasons. It is
  used for two things only: which weather is likely to come next (`CHANCES`), and
  `WINTER`, which sets `BARE` to 1 from December to February. `BARE` also follows the
  snow cover, so `?weather=snow` in July strips the trees.
- `src/sky.ts`: `sunAt(sec, new Date())` already takes the sun's height and summer
  time from the real date. So the light is seasonal today; nothing else is.
- `src/clock.ts`: a day of the week and a time, wrapping after a week. No date.
- `src/map/vegetation.ts`, `treeInstances`: each tree's colour is picked in the tile
  worker from five fixed summer palettes and stored per instance. One of the fruit
  tree colours is blossom (`#c9c7a0`, "blossom in May"), shown all year. The only
  per-instance attribute besides the colour is `evergreen` (0 or 1).
- `BARE_GLSL` (and its TSL twin in `src/webgpu/trees.ts`) drops the leaves cell by
  cell as `uBare` rises, for every tree at the same moment. The shadow material uses
  the same mask.
- Ground: `COLORS.park`, `garden`, `wood`, `orchard`, `pitch`, `field` in
  `src/ground.ts` are fixed, and `pGrass`, `pWood` in `src/shading.ts` (and their
  ports in `src/webgpu.ts`) add fixed dry patches. Hedges use one green canvas
  texture (`src/map/fences.ts`).
- Birds sing in quiet places unless it rains or snows (`src/audio.ts`), whatever the
  month.

## Decisions

1. **Which season the game starts in.** Decided (2 October 2026): the start screen
   has a row of the four seasons (Spring, Summer, Autumn, Winter) with the current
   one picked already; no separate "Now". The current season's button means today's
   date in Prague, the other three a typical date each (decision 3). `?date=MM-DD`
   and `?season=` for links and tests.
2. **Whether the date moves.** Decided: not for now. The date is set when a game
   starts, kept in the save, and stays. The clock keeps wrapping after a week. (It
   would pass slowly anyway; nothing in the design stops it moving later.)
3. **Four seasons or a date.** Decided: a day of the year inside, not shown to the
   player for now (only the developer panel shows it), so that early
   October (green going yellow) and mid-November (nearly bare) differ, and the four
   start-screen choices stand for a typical date each (20 April, 15 July,
   20 October, 15 January).

## Design

One new module, `src/season.ts`, owns the date and turns it into a few numbers from
0 to 1 that everything else reads. They are smooth curves over the day of the year,
not four boxes:

| Value | Meaning | Roughly |
| --- | --- | --- |
| `leaf` | how far the leaves are out | 0 until late March, 1 by mid-May, falling again from mid-October to late November |
| `turn` | how far the leaves have turned | 0 until mid-September, 1 by early November |
| `blossom` | fruit trees in flower | a hump over the second half of April and early May |
| `fresh` | the light green of new leaves and spring grass | high in April and May, gone by July |
| `dry` | parched grass | rising through July and August, gone by October |
| `cold` | winter's dull grass, no birds | December to February, fading at both ends |

They are shared the way the weather's are (`WET`, `SNOW`, `BARE` in
`src/shading.ts`): one `SEASON` uniform (a vec4) for the trees and one for the
ground, set once when the date is set. Nothing is rebuilt when the season changes,
so the developer panel can have a slider for the day of the year and a screenshot
script can step through the year in one session.

### Trees

The seasonal colour moves from the tile worker into the shader, so tiles don't
depend on the date.

- The `evergreen` attribute becomes `kind`: broadleaf, evergreen, fruit tree, plus a
  random number per tree (its own timing and its own autumn colour). The palettes
  in `treeInstances` stay as the summer colours; the blossom colour leaves the fruit
  palette.
- **Autumn.** Each tree turns at its own time: `turn` shifted by the tree's random
  number, so in mid-October a street has green, yellow and half-bare trees side by
  side. The colour goes from the tree's green to yellow, ochre, rust or (rarely) red,
  chosen by the same number, with a little variation leaf cell by leaf cell. Leaves
  then fall with the existing `bareTwig` mask, per tree instead of all at once.
- **Spring.** The same mask in reverse: twigs, then small pale yellow-green leaves,
  then full crowns. Fruit trees go white or pale pink while `blossom` is up, before
  their leaves.
- **Winter** is what exists now. Snow still bares the trees whatever the date.
- Conifers and evergreen shrubs change nothing. Hedges get a tint on their material.
- The shadow material takes the same per-tree bareness, or shadows won't match.
- Both renderers: `leafy` in `src/map/vegetation.ts` and `src/webgpu/trees.ts`
  (see the `webgpu-port` skill and `scripts/check-material-sharing.mjs`).

### Ground

- `pGrass` gets a tint and a dryness from `SEASON`: brighter in spring, more yellow
  patches in late summer, dull olive in winter. `pWood` (the floor of a wood) goes
  brown with leaf litter from November to March.
- Fields (`field`): green in spring, straw in July and August, brown earth from
  October. Worth doing with plan 021's countryside, where fields fill the view.
- Each is a multiply or a mix on colours the shader already computes. Still, it runs
  on every ground pixel: measure it (the `performance` skill).

### Light, weather and sound

- `sunAt` takes the game's date instead of `new Date()`.
- `CHANCES` are blended between neighbouring seasons by the date, so late November
  isn't the same as early September. `WINTER` goes; `BARE` comes from `leaf`.
- The start screen's "Now: {weather}" button (the real weather in Prague) only shows
  while the current season is picked: real snow doesn't belong in a picked July.
- Lit windows follow the sun as well as the hour, so a January afternoon at five has
  them lit.
- Birds: most in spring mornings, fewer in late summer, nearly none in winter.
  **Done (3 October).** The existing recorded loops get a date-dependent gain:
  up to +2.92 dB on spring mornings, the original levels on 15 July, about −8.93 dB
  on 20 August and −30.46 dB in midwinter. Time windows and rain/snow/quiet-place
  suppression stay; existing two-second fades keep changes smooth. See
  [the bird ambience checks](../docs/evidence/seasonal-birds.md).

## Steps

1. **The date.** `src/season.ts` with the curves; `?date`, `?season`; the developer
   panel's slider; `window.__test.season()`; the save. Wire up what exists: the sun,
   the weather's chances, `BARE`. The game looks the same as before on today's date.
   Half a day. **Done**: also `--date` in `scripts/scene.mjs`. Trees are now bare
   by the `leaf` curve (late November to late March) rather than December to
   February.
2. **Trees.** The `kind` attribute, autumn colours and per-tree leaf fall, spring
   leaf-out, blossom, hedges; WebGL and WebGPU; the shadow pass. Two to three days.
   Stop and measure after the autumn colours: `scripts/bench.mjs --ab` in a wood
   (scenario `woods`) and on a tree-lined street. If the tree shader costs more than
   about 3% of the frame there, move the colour mix to the vertex shader (per tuft
   instead of per pixel).
   **Done**, except the hedges (moved to step 3). The attribute is `yearly` (1 an
   evergreen, below 1 a broadleaf tree, 2 and more a fruit tree; the fraction its
   timing). The colour is mixed per vertex on WebGL and in varyings on WebGPU, so
   the frame-time check was skipped; `scripts/check-tree-pool.mjs` couldn't run (the
   bench's Chrome got WebGL instead of WebGPU on 2 October) and is still owed.
3. **Ground.** Grass, the floor of the woods, fields, hedges. One day, with a bench of the
   ground at 2×.
   **Done in an isolated checkout (3 October).**
   `src/groundSeason.ts` computes linear colour multipliers only when the game date
   changes: one vec4 for grass tint and existing dry-patch strength, and colour
   uniforms for woodland litter, crops and evergreen hedges. This keeps date-curve
   arithmetic off the ground's pixels; shaders add no noise or texture reads.
   15 July is exactly the old summer palette. The woodland floor is brown from
   November through March; fields go green in spring, straw by July, and earth in
   October. Hedges keep their leaves and geometry all year, with mild spring and
   winter tints. Both GLSL and TSL paths are updated. Terrain geometry is unchanged.
   `node scripts/check-ground-season.mjs` checks the whole year's smoothness,
   summer restoration and evergreen semantics. `seasonal-ground` captures the same
   park, wood and tree-lined street on eight dates: 48 matched WebGL/WebGPU images,
   with 30 scenario checks per renderer, plus real fields and hedges. The warmed
   2× ground comparison ran in both renderers with reversed order and unchanged
   controls. Draw counts stayed equal within each pair, but frame-time variation
   leaves the added cost unresolved; no speedup is claimed. See
   [the source, cameras, images and raw timing evidence](../docs/evidence/seasons-step3/README.md).
   **Still unresolved (6 October).** A night session was to measure the seasonal
   ground against the plain one with `bench.mjs --ab` (each seasonal ground material
   swapped for its `userData.summerGround()`), and didn't get to it: about ten
   sessions shared the machine (load averages of 100–300) and the session was cut
   off for four hours. Nothing was measured, so nothing was changed. The comparison
   to run on a quiet machine, in a park or a wood at 2×, with an unchanged-build
   control first:
   `node scripts/bench.mjs --scenes woods --dpr 2 --time 14:00 --weather clear --extra "&date=10-20" --require-webgpu --ab 'window.__ab = (on) => { window.__drive.scene.traverse((o) => { const m = o.material; if (!m || Array.isArray(m)) return; const u = o.userData; if (!u.seasonal && m.userData && m.userData.summerGround) { u.seasonal = m; u.summer = m.userData.summerGround(); } if (u.seasonal) o.material = on ? u.seasonal : u.summer; }); }; window.__ab(false); window.__ab(true);'`
4. **Start screen and words.** The season row and the poster's look for each
   (`index.html`), Czech strings (`src/cs.ts`), README, `site/index.html`, a note in
   `todo.md`. Half a day.
   **Done.** Four season buttons, with the current one using today's Prague date;
   existing exact-date and representative-season links retain their date until a
   button is picked, including across midnight. The default reads today's date
   when the game begins, after the beta note. The poster follows the chosen or saved season. Live Prague
   weather is offered only for today's date, and switching seasons cannot inherit
   an automatically selected live forecast. Manual weather choices remain available.
   CPU date/state/Czech regressions and in-app browser checks at 1280×720 and
   390×844 passed, including keyboard selection and the existing beta dialog.
   The UI check used `?menu`, with no map or game renderer; the ground/tree matrix
   and phone performance are outside this step's check.

Each step ends with screenshots from `scripts/scene.mjs` of the same three places
(a park, a wood, a street with trees) on eight dates through the year, in both
renderers, shown side by side.

## Later, if wanted

- Fallen leaves on the ground under trees in autumn. The ground shader doesn't know
  where trees stand; it would need a mask over the view like the lamps' light map.
- Hoarfrost on grass and roofs on clear winter mornings (a thin use of the snow
  cover).
- The city's own calendar: no pleasure boats on the river in winter, fewer people
  out in the cold, Christmas markets on the squares, chestnuts in flower in May.
- Seasons for landmarks baked from the photo mesh: their trees are summer 2023 and
  stay green.
