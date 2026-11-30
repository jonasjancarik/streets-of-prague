# Exact world-space route segments

The ordinary traffic port exposed a numerical boundary in source Route.ahead.
At one recorded junction, its forward horizon was 12.625018470616205 m. A native
speed differed by less than 1e-15 m/s, rounding that horizon to the next double,
12.625018470616206. Source Route.ahead itself reproduces both outcomes: nine
ordinary pieces at the former value, and a tenth `[60,-93,60,-93]` piece at the
latter. Its station fraction is positive, but both world endpoints round to the
same point. Traffic then divides by zero world length while projecting parked
cars, producing nonfinite values and losing a blocker. A sub-ulp difference thus
became a material braking difference.

The common TypeScript and Rust fix computes each emitted pair of world endpoints
before adding the piece and skips it only if both coordinates are exactly equal.
There is no epsilon, widened tolerance, different route or population change.
Legitimate tiny nonzero world pieces remain: the actual-source oracle preserves
a 1e-12 m piece near the origin and one representable .0001220703125 m step at
coordinate 1e12. A sub-ulp piece at that large coordinate correctly emits nothing.

The integration owner explicitly approved this common numerical boundary fix
before controller activation. `scripts/rust-reference-routing.mjs` records six
actual-source ahead boundary cases, including the two adjacent-double horizons.
Core tests compare their outputs, alongside the existing source routing/graph
fixtures. The pending ordinary controller oracle now agrees across 15 actual
multi-actor cases / 22,500 simulation steps, with unchanged 1e-8 numerical tolerance
and exact choices, RNG/provider calls and ordered outcomes. This correction makes
the existing source geometric intent explicit; other controller/source algorithms
remain unchanged. Native runtime and performance acceptance stay separate gates.

Source TypeScript checking and the broad traffic-lanes CPU check pass. The older
traffic-queues helper omitted the real Car's offsets field; exposing its already
computed circle offsets lets that check reach its existing player-pass assertion,
which fails with and without this guard. Traffic-merges likewise fails its older
yield/outside-lane assertion in both versions. Those baseline source-test gaps
remain explicit; neither assertion nor source controller behavior was weakened.
