# Goods in shop windows

Real objects for the display zone behind shop glass, for the rooms behind it and for the
pavement in front: bowls and steamers, bread, groceries, a laid table, chairs, an A-board.
This page is about the models. How the game places and draws them is described with the shopfronts.

- `assets/shop-goods/kit.py` holds the tools: materials, shapes, the shared atlas, baking,
  the three levels of detail and the GLB writer. Its opening comment gives the conventions.
- `assets/shop-goods/stuff.py` holds the materials several trades share. `surface()` is the
  one to reach for: a flat picture of a substance at its true size, which also gives the
  relief and roughness, with wear, dirt and repairs added on top.
- One script per family: `bistro.py`, `bistro_room.py`, `pavement.py`, `bakery.py`, `corner.py`,
  `books.py`, `pharmacy.py`.
- `public/shop-goods/<family>.glb` with `<family>.webp`, `-normal.webp` and `-orm.webp`
  is what they write.

## Changing or adding goods

```
blender -b --factory-startup --python-exit-code 1 -P assets/shop-goods/bakery.py
blender -b --factory-startup --python-exit-code 1 -P assets/shop-goods/preview.py -- OUT public/shop-goods/bakery.glb bakery-bread 050 150
```

The first takes about a minute (`-- --quick` gives a rough bake for checking shapes). The
second pictures a group through a window from 0.5 and 1.5 m; its opening comment lists the
other views, including evening light and the far version.

`game_preview.py` pictures finished goods with the game's light instead of Blender's, in a few
seconds and without the game. Judge colours there: windows are much dimmer and warmer in the
game than in the Blender pictures. Goods behind the glass use `rust/shaders/shop_goods.wgsl`,
the same file the shopfronts use; pavement pieces use `assets/shop-goods/goods.wgsl`.

The shopfronts keep one brightness per corner and drop its colour, so a prop that comes in
several colours needs a picture for each.

New packaging or surface pictures go in `assets/shop-goods/art-prompts.json`, are drawn with
`scripts/generate-art.mjs` and shrunk by `art.py`. Invent the brands, and check every Czech
word in the result by eye.

## The room behind

`rooms.py` builds the bookshop and the pharmacy as whole rooms and bakes each into one
picture with its depth in alpha, seen squarely from the street like the bistro's room, plus
the same room without its free-standing furniture. The finished pictures are in
`assets/shop-goods/rooms/`.

```
blender -b --factory-startup --python-exit-code 1 -P assets/shop-goods/rooms.py -- OUT_DIR books
uv run --with OpenEXR --with numpy --with pillow python assets/facades/shop-room-pack.py OUT_DIR OUT_DIR
```

## Conventions

- Metres, Y up, +Z towards the street. A window group has its origin at the middle of its
  back edge on the sill and stays within 0.50 m of depth. Things that stand on a floor have
  theirs in the middle of the footprint.
- Nodes are `<name>`, `<name>.mid` and `<name>.far`. `Family.join` sets two groups side by
  side as one for a wide sill (`books-wide`), as a window takes a single group. A window group aims at 6,000 to 8,000
  triangles near, about 2,700 in the middle and 500 to 850 far.
- Each has at most two draws: `goods` is opaque, `goods-glass` is blended and holds clear glass
  and the contact shadow. `COLOR_0` carries that shadow and each copy's own tint.
