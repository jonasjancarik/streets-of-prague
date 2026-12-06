# Crowd unknown-kerb work

R155d browser receipt `1796584196129-11180` reaches the first actual
Crowd update, then reports `Invalid("no walkable edges")`. The authenticated
WalkGraph has 2,225 edges and 15,490 points; Crowd records exactly 100,000 work
and zero completed updates. This is not evidence of an empty graph.

The Source station fill in `src/people.ts::sides` scans outward from every
unknown kerb. An all-unknown footway repeats the same negative search for each
station. The Rust emitter now uses monotone previous/next nonnegative stations,
retaining the original station order, in-place propagation and left-first tie.
It copies the same f32 values, including signed zero; explicit negative values
are untouched. Both sides retain their original independence. There is no extra
allocation, ground/fence query or random draw. Every visited station/lookahead
is charged, with fewer than four visits per pair of side stations. The existing
100,000 work ceiling and all population/geometry/resource limits remain.

The bounded rule case compares the original loop against both new side rows
for unknown, negative, signed-zero and distinct positive measurements. A
512-station all-unknown row per side needs at most 2,048 charged visits rather
than 393,724 outward iterations. Genuine exhaustion retains its first Queries
fault instead of replacing it with the fallback empty-edge message.

Lane validation: Rust parser and diff checks only. The same ordinary first-frame
route and compiled Core case remain Root gates; the recorded work ceiling alone
does not identify every contributing call or prove the complete frame now fits.
No frame-time or device qualification is claimed.
