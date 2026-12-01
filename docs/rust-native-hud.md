# Native bitmap HUD

`Renderer::hud(&[String], width, height)` accepts the existing ASCII glyphs and
precomposed Czech ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ, including their lowercase forms. Lowercase
letters use the corresponding uppercase bitmap. Acute/caron accents occupy two
previously blank rows above the seven body rows; Ů has a closed ring. ASCII
geometry, colours, backgrounds, two-pixel bitmap scale and 20-pixel physical row
advance are unchanged apart from the newly supported `%` glyph, needed for actual
Sound Settings percentages. The old frozen ASCII fixture retains its original
blank percent cell and checks the other glyphs unchanged. UTF-8 scalar count
determines background width.

This is a fixed bitmap subset, without normalization, shaping or full Unicode
case conversion. Unsupported scalars occupy one blank cell. Native formatters
can replace unsupported input with their explicit fallback; Czech text no longer
needs transliteration. Combining marks are unsupported.

Cold foreground preparation retains the existing 4 MiB GPU vertex buffer, at
most matching 4 MiB CPU vertex staging, and 16 KiB UTF-8 cache capacity. All rows
share that geometry budget. Packets may contain up to 32 rows and 128 Unicode
scalars per row; zero extents, excess rows/cells or excess geometry reject the
whole packet before changing the previously accepted HUD. A valid dirty packet
rebuilds into retained storage and performs one upload. Identical packets skip
both rebuild and upload. Neither path allocates CPU geometry/cache storage or
creates GPU resources after preparation. These are allocation/byte bounds, not
frame-rate measurements.

`Renderer::hud_status()` returns optional `HudStatus` with accepted geometry
vertices/rows/columns, rebuild count, rejection count and most recent
`HudRejection` (`extent`, `rows`, `columns`, `vertex_budget`). The last rejection
is historical and stays recorded after later successful packets; it is not a
game readiness gate. `retained_hud_cpu_bytes()` reports logical retained CPU
staging/cache and handle storage, separately from the already accounted GPU
buffer; it is not allocator or process RSS.

CPU tests freeze two pre-change ASCII vertex byte snapshots, cover all Czech
pairs/partial Unicode, atomic rejection and zero allocations on dirty/repeated
updates. Actual sign/menu readability in eye, third person and normal overhead
remains an integrated native visual check performed by the integration owner.

The connected receipt `1796079012313-47844` uses binary
`515e42116eba4fde84a36b691f19e6532346c488b4fbf9321944e283ac9e6664` and
the actual194 stop at Malostranské náměstí. The integration owner reviewed TPV,
pedestrian Eye and normal overhead captures: `MALOSTRANSKÉ NÁMĚSTÍ` retains its
acute/caron glyphs, while the independent authentic sign remains readable nearby.
Ordinary walking, weekday/Saturday menu load, pause and GPU recreation pass.
The observed two-row packet reports4,211,596B logical retained CPU storage and
zero rejections. Partial Unicode and full localized product UI remain separate.
