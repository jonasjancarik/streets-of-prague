# Façade blocks and the houses they come from

Close house fronts (within about 42 m) are built from sets of blocks modelled on
particular Prague houses. This page says which houses, what was taken from each and
where the game uses it. None of them is a landmark. The code is in
`rust/crates/sop-world/src/building_close/geometry/blocks/`, one file per set.

References were looked at in Google Street View and measured against storey heights
and known part sizes. No photograph is in the game or the repository. Proportions are
therefore good to a few centimetres, not surveyed.

## How a set is chosen

`blocks::set_for` reads the style, look and composition the map preparation gives each
building. They are the same for all its walls, so a house takes every part from one set
and never mixes periods. The windows stay where the distant wall drawing has them, and
the type of hood follows that drawing, which keeps the change at 42 m quiet.

| Set | Used for |
| --- | --- |
| Bořivojova 78 | tenements with the neo-Renaissance look, compositions 0, 1, 4 and 5 |
| Moravská 43 and 45 | tenements with the neo-Renaissance look, compositions 2, 3, 6 and 7 |
| Bělehradská, beside 83 | tenements with the early 20th-century look, compositions 0, 1, 4 and 5 |
| Křižíkova 44 | tenements with the early 20th-century look, compositions 2, 3, 6 and 7 |
| Veletržní 41 | tenements with the Art Nouveau look |
| Záhřebská 36 | tenements with the plain look; ruled bands for odd compositions, smooth render and a few hoods for even |
| Nerudova 7 | Baroque style with the Baroque look |
| Nerudova 9 | Baroque style with the burgher look |
| Balbínova 16 | functionalist style with the functionalist and interwar-flats looks; tiled for compositions 0, 3 and 6, plain render for the rest |
| U Krčské vodárny 40 | functionalist style with the postwar look; smooth for compositions 0 and 4, scraped render for the rest |
| Kupeckého 6 | panel blocks; gravel panels with open joints for the panel look, insulated and painted for the renovated look |

What differs from window to window is drawn from the wall's seed: about one in eleven has a
plain replacement frame, one in twenty stands open, and each has its own curtains,
blind or plants. Bells, flue cowls, a cable or a lightning conductor
(`blocks/fixtures.rs`) go on any older or functionalist front.

## Joinery, rooms and weathering

The parts below are shared by all sets.

- Windows (`blocks/joinery.rs`): chamfered posts and leaves, putty, a drip bar and hinges
  on the ground, first and second floors; plainer bars above, where nobody can see them.
- Street doors (`blocks/door.rs`): seven makes, chosen by period: small panes, two panels
  under a glazed one, one tall pane, four rows, panels only, planks on iron straps (Malá
  Strana), or wide panes one above another (between the wars). Two in five are varnished, the rest
  painted, mostly brown, then dark green and grey. Handles are bronze, iron or steel. The
  glass is clear, small-paned, behind a grille, or etched. The steps stay those of the older door cell, because walking and physics use them;
  the granite threshold over them is only drawn.
- Rooms (`rust/shaders/household.wgsl`): one household number per window chooses its
  curtains, blind, plant, lamp and furniture. `Window::pick` in Rust and `household_of` in
  the shader must agree; a test checks the Rust side of the formula.
- Plaster (`native_masonry.wgsl`): joints, run-off below sills, patches, cracks and splash
  dirt are worked out from the position on the wall, so they need no pictures.
- Shade under mouldings (`blocks/relief.rs`, `native_relief.wgsl`): each cell has a short list
  of boxes standing for its mouldings. The shader follows the sun through them and fades
  the result out with distance. The table has room for 4,000 entries of 16 bytes and is
  the same for every house.
- Light in the shade (`street_bounce` and `shade_grain` in `native_relief.wgsl`): sunlight
  thrown back by the street, gone at 40 m, and a little more sky on grain that leans up.
- Geraniums (`blocks/flowers.rs`): one window in ten below the fifth floor has a box. Leaves
  and florets are single faces up to the second floor, larger and fewer above.
- Beside a shopfront the courses of a banded ground floor end against a plain strip
  (`margins` in `blocks.rs`).

## Materials

Close up, every part takes its colour variation, relief and roughness from a scan of its own
substance, at its real size. `rust/shaders/wall_materials.wgsl` holds the layer numbers
and the sizes in metres, `assets/wall-materials/pack.py` makes the array, and
`assets/SOURCES.md` lists the scans.

| Part | Substance |
| --- | --- |
| Upper walls | lime plaster with trowel marks |
| Ground floor, plinth, thrown render | coarse cement render |
| Panels | washed gravel, each pebble drawn, on the relief of the render |
| Coat over insulation | the same render, finer and even |
| Repairs, mouldings, surrounds, reveals | painted stucco |
| Stone window frames (Nerudova) | chiselled sandstone, on some houses granite |
| Steps | granite |
| Replaced windows | white plastic, neither grain nor flakes |
| Window frames, painted doors | oil paint on wood, flaking first above the sill |
| Varnished doors | oak, bleached where rain reaches it |
| Sills and flashings | zinc or painted sheet |
| Grilles, handles | painted iron with rust, browned bronze |

Rails take the grain level, posts upright (`finish` in `blocks/solid.rs`). Broad walls read
a second, turned sample where the first would repeat. The scans fade out between 22 and 70 mm
of wall per pixel. The array is BC7 on cards that support it (19.6 MB with its mipmaps), and
half the size uncompressed elsewhere. To try that form on any card, start the game with
`SOP_PLAIN_TEXTURES=1`.

The blocks have no middle distance level. They are used up to 42 m on every setting
(`Wall::detail_reach`), and an ordinary near wall with no set follows the setting's own reach.

## The houses


### Bořivojova 78, Žižkov

- čp. 742. 50.08326, 14.44980, heading 335. Street View of August 2025.
- Rental house of about 1885, neo-Renaissance.
- Taken: broad smooth window surround with a bead and a small head moulding; triangular
  pediment, segmental pediment and straight hood, all on dentils; sill ledge along the
  whole front that breaks forward under each window; smooth apron; render ruled into
  courses of 37 cm; corner blocks; dentilled cornice over the ground floor; ground floor
  in courses with cut edges; bracketed main cornice; window with an undivided light
  over two leaves and a small capital on the middle post; dark sheet metal over the
  sills and cornices.
- Simplified: the paired windows of the original are single here, because the wall
  drawing has single ones; the granite-like blocks beside the entrance axis are plain
  corner blocks at the ends of the front; the ornament in the pediments is one rosette.

### Moravská 43 and 45, Vinohrady

- čp. 1481 and its neighbour. 50.07444, 14.44735, heading 332 (no. 43) and 5 (no. 45).
  Street View of May 2024.
- A pair of rental houses of about 1902, late neo-Renaissance with Art Nouveau stucco.
- Taken: banded first floor; balusters in the niche under the second-floor windows and
  framed panels under others; straight hood on two scroll brackets over a leaf frieze;
  low curved gable with a shell; keystone and thin ledge on the top floors; three-part
  cornice over the ground floor; main cornice on dentils.
- Simplified: no bay windows or balconies; the leaf frieze is rounded lumps in the
  arrangement of the original, not its carving.

### Bělehradská, the house beside no. 83, Vinohrady

- 50.07567, 14.43225, heading 95. Street View of June 2026.
- Rental house of about 1912, between Art Nouveau and Cubism.
- Taken: coarse grey render; windows without a frame over dark two-step sills; fluted
  strips beside the first-floor windows; band of square lozenge panels with gilded
  buttons; three thin ledges over the ground floor.
- Simplified: the round balconies in their recess are left out.

### Veletržní 41, Letná

- čp. 304. 50.10140, 14.42655, heading 235. A visitor's panorama of August 2019 in Google Maps.
- Art Nouveau rental house of about 1908.
- Taken: pale flat frames hanging below the sill; board hood over a row of teeth
  (first floor), bent gable with a shield (second floor); stepped tongues under the
  sills; ruled ground floor closed by upright teeth; portal with knotted heads and a
  panel of curling stems.
- Simplified: the round bay windows and the attic are left out; the owls on the
  portal are rounded lumps; the iron balconet comes from the wall drawing, not the house.

### Záhřebská 36, Vinohrady

- čp. 626. 50.07261, 14.43878, heading 170. Street View of September 2025.
- Tenement of the late 19th century, its front simplified later.
- Taken: light render ruled into courses; flat painted frames; panels of coarse
  chippings under the first two floors' windows; white lattice grilles on the ground floor.
- Simplified: one straight hood on the first floor comes from the plain houses of the same
  streets, because the wall drawing has it.

### Nerudova 7, Malá Strana

- čp. 255. 50.08856, 14.40049, heading 138. A visitor's panorama of July 2019 in Google Maps.
- Burgher house, front of about 1730.
- Taken: smooth frame with ears; dark trapezium field with a cartouche under the hood;
  straight hood, and one arched like an eyebrow; dark cut-corner panel between brackets
  below each sill; dark wings and a cartouche over the second-floor windows; ruled
  strips at the edges; coved cornice; windows close to the face of the wall.
- Simplified: the volute gable is left out; the dark fields are a darker shade of the
  house's own colour.

### Nerudova 9, Malá Strana

- 50.08856, 14.40049, heading 175. The same panorama as no. 7.
- Burgher house, Renaissance or early Baroque in origin.
- Taken: flat grey stone frames with the sill as part of the frame; smooth wall; deep
  boarded eaves on beam ends; barred casements close to the face.
- Simplified: the original's windows stand in pairs inside one frame.

### Balbínova 16, Vinohrady

- 50.07802, 14.43463, heading 298. Street View of September 2025.
- Functionalist house of the early 1930s.
- Taken: small ceramic tiles in straight joints; broad timber windows almost flush with
  the wall, each unit two leaves under a transom; sheet-metal sills with dirt running off
  their ends; flat slab for a cornice.
- Simplified: the strips between windows of the original are as wide as the wall
  drawing leaves them; the tile colour is the house's own.

### U Krčské vodárny 40, Krč

- 50.04166, 14.44997, heading 320. Street View of September 2025.
- Flats of the 1950s.
- Taken: plain render front; flush light windows, many replaced; folded sheet sills; round
  vents beside the windows; dark red plinth; low eave.
- Changed: the original has been smoothed over; the scraped render, the trowelled border
  round the windows and the brown and grey plinths are the usual finish of such estates,
  not measured there. Its small square windows are left out, as the wall drawing has none.

### Křižíkova 44, Karlín

- 50.09290, 14.45295, heading 340. Street View of April 2026.
- Tenement of about 1910, never repainted.
- Taken: scraped grey render with windows cut plainly into it, a smooth border round each;
  thin ledges at the sills, water marks far below their ends; deep frieze over the ground
  floor; piers with a disc between two waisted panels under a cushioned cap; a wedge under
  each ground-floor window; ledges stepping out at the eave.
- Left out: the brick top floor, the leaded top lights and the green wire anchors.
- Changed: the wall keeps the house's own colour.

### Kupeckého 6, Háje

- 50.03132, 14.52620, heading 40, and from the other side 50.03200, 14.52700, heading 230.
  Street View of September 2025 and June 2024.
- Block of flats of the 1970s, put together from concrete panels, insulated since.
- Taken: insulated front with deep plain reveals, wide plastic windows of one big and one
  small leaf, sills with end caps, pale grey strips between the windows of a floor.
- Changed: the bands under the windows take the house's own colour, not the yellow to
  orange run of the original. The form as built (washed gravel panels, open joints with
  mastic) is the usual finish of such estates, not seen on this house.
- Simplified: doors and the windows of the staircase stay the older cells.

## Looked at, not yet modelled

- Křižíkova 30 (50.09216, 14.44958, heading 340): low plain house, arched ground floor.
- Bořivojova, opposite no. 88 (50.08291, 14.44834, heading 160): half-columns, vermiculated base.
- Americká 23 and 25 (50.07306, 14.43769, heading 62): diamond rustication, brick above, bay window.
- Londýnská 43 (50.07378, 14.43410, heading 73): white front with solid balconies.

## Size

A front is prepared in at most 64 MB. Most of the fronts by Karlínské náměstí need 10 to 25 MB; the
largest one near there, 45 m long and seven floors high, needs about 43 MB. A front that doesn't fit is built again with
less on it (`Cut` in `geometry.rs`): first without stains and small fixtures, then with the older
cells above the ground floor, and last with its upper floors only drawn. Mouldings further up
lose the points that would move them by less than half a pixel for somebody on the pavement
(`Faces::slack`).

To see what fronts weigh at some place, by floor and by surface:

```
SOP_FRONTS=50.0924,14.4495,70 cargo test -p sop-world --release --lib -- size_tests::fronts --ignored --nocapture
```

Walls cut by a passage have no modelled front. They keep the wall picture, with a dim room or a
blind behind the ground-floor glass.
