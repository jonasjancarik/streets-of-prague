# Browser Source population density

The browser Traffic profile now builds its Source City from the same canonical population inputs as Native. `WebGame::prepare` reads Source `graphics`/`graphicsCustom` once, before the traffic banks or any City exist, through `traffic::Population::at_start`: the effective crowd and traffic factors (Auto fallback when another opaque Custom consumer is unsupported, as Native) and the process room ceil(saved Custom crowd) clamped 2..10 regardless of the active preset. There is no URL override. Source's first 150 people are never scaled, and factor 0 is valid.

`City::new(cache,index,coverage,epoch,population)` takes that snapshot. `City::candidate` keeps its signature and copies the old City's exact room and current factors; a load through `import_source` passes `old.population()`. Preferences are never reread while an arrival is in flight. GPU recovery keeps the City, and the traffic Assets keep their start snapshot.

Everything sized by N=1200R+16 comes from the snapshot: CityIds crowd pool, the Core roster/NativeCrowd records and umbrella capacity, PersonContacts, CycleView names/pictures, and the simple picture bank C=N+64+2. That bank's retained GPU invoice (parts*4+C*160), its cold upload loan and its Graph CPU frame are all paid before allocation. Every owner reserves from the same paid 32 MiB Scene-city Graph before it allocates, and no constructor ID is issued before boot. A room that does not fit refuses the whole City with a message naming the room, and nothing is published. The local physical crowd stays at 48. No limit is raised.

Every Traffic consumer reads the accepted factor. That covers the initial batch in `boot`, the ordinary deferred step, and the retained post-contact Population tail. The tail uses the value captured in its own `Pending`. Scatter and constructor demand read the shared Crowd's own Settings, which the People edit changes through `NativeCrowd::commit_source_factor`.

## Live edits

Settings shows the shared People in the streets and Moving cars rows with the City's accepted values and room. Both are editable only while paused and while the whole City is quiescent:

- no Source arrival request or candidate;
- a funded Scene with no R2 contacts in flight;
- a ready City with no wait, Pending, control, hold, Police prefix or chosen E;
- `NativeTraffic::population_edit_ready` (no fault, complete initial cursor, no refill batch, deferred step, retained Population phase or bus refill), and no chosen Traffic support;
- a complete Crowd with no pass or support, and `NativeCrowd::preflight_source_factor` at the current factor (no birth, mission, ambient/waiting/tram spawn);
- no other City support cursor, and no sharpness or AO preparation.

A People edit runs `preflight_source_factor(next)`, which returns Settings with the unchanged process room. A Moving cars edit checks its range. Both check the unchanged Crowd owner and room. Then the commit runs, and it cannot fail: the Crowd Settings and the City snapshot for People, the City scalar for Moving cars. The caught canonical `Population` preference write follows. Rosters, IDs, poses, random draws, steps, the Scene epoch and the Source save are untouched. Later scatter and Source life read the new factor at their next step. First150 and `Person.kept` remain Source policy. An edit starts no scatter or constructor and destroys no borrowed actor.

A held or refused request keeps the accepted values and the stored preferences. A People factor above the process room is accepted as a scalar. The row then says a restart is needed, and the current room is kept.

Chips, keyboard Other (digits, `.`, Czech `,`, Backspace), arrow/controller tenths and Enter/Escape all use the shared panel. The page sends keys to the open field before any gameplay key, and selecting a row with the pointer cancels the field.

## Later Scenes

An arrival or load candidate copies the old City's accepted factors and the process room. The fresh Scene's Crowd is built with those Settings. It does not revert to `Assets::start_population`, which `boot` checks only for the room-sized capacity. It does not reread saved preferences, even when a saved Custom crowd above the room would ask for a larger one. A cancelled or failed candidate is dropped and leaves the old City, its factors and the stored preferences untouched. Only process start (`enable_traffic`) reads the start snapshot.

## Gates (not claimed)

- Graphics > Quality opens for the population owner alone only once Root applies the shared `sop-app` Quality navigation patch, which counts `crowd_density`/`traffic_density` as Surfaces owners when no Shadows page leads. Until then, the rows are reached only on runs with a live Sharpness or Texture owner. The observer asserts the patched behaviour.
- Root's one-line `Source::enable_traffic` constructor argument (`assets.start_population()`) is still outstanding. This patch does not compile without it.
- The compiler, Wasm build, existing tests and browser observer have not been run for this patch.
- Rooms R>2 have not been fitted against the unchanged 32 MiB Graph, including the old+new candidate overlap, or against the device's simple-bank limits on GL2 and WebGPU.
- Whole presets, Auto, live density acceptance over time and device runs remain Root batch gates.

The observer is `scripts/rust-browser-smoke.mjs --traffic --population` (add `--settings` for the general Settings receipt). It calls `observePopulation` in `rust-browser-settings-check.mjs`.
