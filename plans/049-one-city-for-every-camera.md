# 049 · One city for every camera

<!-- read_when: choosing level of detail, adding models, changing what the overhead or street view draws, or considering meshlets -->

**Proposed 23 December 2026 · Promoted 25 December 2026 · Native Rust**

Partial implementation. Cars use projected size for long lenses (`e1155ab38`).
This covers one vehicle case. General prop selection, shared façade layouts
and the native meshlet trial still need evidence.

## Goal

Draw the same city from above and on foot. Choose detail by the size of each
object on screen. Keep a short list of deliberate exceptions for readability
and cutaways. Test meshlets separately if profiling justifies them.

This extends the visibility work in
[043, section 5](043-rust-city-performance.md) and the
[engine architecture](../docs/rust-engine-architecture.md), which already asks for detail
chosen by projected size with hysteresis. Speed targets stay with
[046](046-windows-native.md).

## Original survey, 23 December

| Part | On foot or driving | From above |
| --- | --- | --- |
| Street props (`furniture_bins/props.rs`) | Up to three versions, switched at distances set per model | Plain version by default. Villa fences end at 260 m, graves at 600 m |
| House walls (`building_shell.rs`) | A wall shader with windows, and full 3D fronts close by | The plain wall mesh, marked `above_only` |
| Small street detail (rubbish, loose items) | Drawn close by | Hidden |
| Vehicles, people, trees, lamps, signals | Not surveyed for this plan | Not surveyed for this plan |

A lowered door, a cellar window or a widened shop can appear only once the
detailed front loads. Check whether each feature moves when the representation
changes.

The graphics branch has since introduced an optional overhead window preview
(`915e48605`, `627a340d2`) and a separate experiment with street-level façade
range. Check both before starting step 3. Windows drawn from an atlas can
improve the overhead view while the flat and detailed fronts still disagree
about where openings belong.

## Steps

Each step can ship and stop on its own.

1. **List the splits.** Find every place that asks whether the view is a street view.
   Mark each one *detail* (use projected size), *legibility* (keep, with a reason) or
   *cutaway* (keep for tunnels, passages and the metro).
2. **Choose props by size on screen.** Start with one prop family that has several
   existing models. Project the bounds into the current viewport and select the model
   by its size in pixels. Use slightly different limits for going up and down so a model
   doesn't flicker. The overhead limits on fences and graves should then follow from the
   same rule. Check that the instance buffer has room for the widest view.
3. **Make the far house from the near one.** Doors, shop widths, cellar windows and floor
   heights come from one description of the front, used by the flat picture and the 3D
   front alike. Then use the windowed walls from above too, if step 1 finds no reason
   against it. The look of windows from above is settled, so show the user before and
   after pictures before changing it.
4. **Cover the remaining categories** one at a time, including vehicles, trees,
   lamps and small street details.
5. **Try meshlets** (below).

## Differences to keep from above

- Traffic lights large enough to read.
- Windscreens that show which way a vehicle faces.
- Cutaways for tunnels, passages and the metro.
- Softer fine patterns where they would shimmer.

Add to this list only with a reason. The
[art direction](../docs/handbook.md#art-direction) still applies: judge at normal overhead
zoom, in motion, and at eye height.

## Meshlets

Meshlets split a mesh into small clusters that the graphics card can skip one by one.
They suit large dense meshes, such as detailed fronts, trams and landmarks. They do less
for thousands of small props, and little for leaves and wire fences, where much of the
cost is per pixel. They don't stop models from popping: that takes clusters simplified in
matching levels, which is a much larger job.

Two earlier trials, both in the browser game, found no general gain:

- **Meshlet pipeline, 31 October** (branch `meshlet-trial`, on the MacBook): 20–30 % fewer
  draw calls, but frames went from 6.3 to 7.9 ms driving at 1× and from 10.8 to 10.3 ms at
  2×, with worse stalls when tiles arrived.
- **[Drawing driven by the GPU](../docs/gpu-driven-drawing-plan.md), 23 November:** stopped
  after stage 1. At best it matched the CPU culler, apart from about 5 % standing on one
  phone.

Those results come from three.js, so they don't settle the question for the Rust game.
Start only if profiling after step 4 shows that triangles or draw submission limit the
frame. Then try one kind of mesh, the detailed fronts, against the ordinary path, with
the ordinary path kept as the fallback. First check what the pinned wgpu version supports
on Direct3D 12 and Metal.

## Checks for each candidate

Start with a short comparison of the affected view. Run the full checks for
changes proposed for integration.

- **Speed.** Compare the same Windows build with the change on and off. Test overhead at
  normal zoom and zoomed out, driving, and on foot in a dense street. Report the median,
  the 95th percentile and video memory. Keep p95 below 16.67 ms on the
  uncapped 1080p High routes in Plan 046. Check the overhead budget separately
  at both zoom levels and flag regressions even below that ceiling.
- **Popping.** Watch a slow zoom from the overhead view down to the street, and a drive in motion.
  Still pictures can miss the switch.
- **Start time.** Compare stage times on Windows after shader changes.
- **Looks.** Compare the same places from above and at eye height, by day and at night.

## Main risk

The overhead view covers far more of the city than a street view, so sharing models can
make it slower even when each object is cheap. Measure before moving to the next step.

## Who does what

The performance work can cover steps 1, 2 and 5. The asset work can cover step 3
and the models. Agree before touching `props.rs` or `building_shell.rs`, as both
sides edit there.
