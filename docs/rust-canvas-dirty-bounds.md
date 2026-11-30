# Bounded Canvas path clearing

The integration owner's actual source tileGrid corpus exposed a resource-limit
failure in the initial shared raster. `praha:73_46:levels=true` has a 501x500
canvas and 240 buildings. Clearing and finishing the entire alpha buffer twice
per building alone requires 120,240,000 cell visits, exceeding the unchanged
100,000,000 work cap before edge/stroke work. Increasing the cap or reducing the
input geometry is unnecessary.

The shared raster now clears and consumes only each path's conservative clipped
integer bounds: floor of the source Float32 minimum, ceil of the maximum, clipped
to the canvas. This is the same IR already used to choose source small-Mask/RLE
and walker start/stop. Geometry, clipping, writer selection, winding, coverage
snapping, color arithmetic and draw order are unchanged. The source path's bounds
enclose its edges; source line clipping introduces boundary edges only within
the clipped interval. Coverage cannot extend beyond this conservative IR.

Each current path clears its whole consumed region before scanning. Residual
alpha outside that region is never consumed and is cleared when a later path
uses it. Direct real-blitter writes continue to target output directly and never
read alpha. A nonzero writer inside the canvas but outside the admitted IR now
returns Invalid, so a future scan extension cannot silently discard coverage.
Clear/finish charge exactly the visited area before touching the buffer. All
other work/geometry/coordinate/scratch limits and atomic fresh-output errors
remain unchanged. No new buffer or per-edge allocation is added.

The complete Chrome source recipe fixture contains 92 raw images / 6,806,460
bytes. The previously failing tile now uses 946,306 total charged operations.
The maximum is 2,267,788 for `praha:76_39:levels=false`. All source bytes match.
The test replays the explicit fixture inputs against the shared kernel; root
owns the production recipe, step/flood checks and effective-world admission.

All earlier actual Chrome references also remain exact: 598 masks, 1,542 opaque
fill images, 1,117 open strokes, 1,594 red-channel images and 1,176 closed strokes.
Across these six corpora, 49,278,758 output bytes/cells match. Existing six-buffer
allocation checks and exact work-exhaustion/error cleanup tests remain in force.
These are deterministic operation counts and byte checks, not frame-rate gains.
