# Exact owned Taxi prerequisite

This checked CPU prerequisite is now integrated with the actual mission consumers
and load/input gates; see [application integration](rust-native-taxi-integration.md).
The first live lifecycle and its reviewed game pictures are recorded there;
audio playback and the complete fare milestone still require their real runs.
The current downloadable preview predates this slice.

The only new profile is actual Source `taxi`, `BodyStyle::Default`, variant
`Schade|Avanta|1.5 T`, ID `taxi`. Null, every other Taxi variant, other engines and
body styles remain refused. The existing Sedan/Van/SUV/Estate/Coupe/Pickup/Hatch
admissions and general save schema do not change. The profile uses the actual
catalogued physical spec, axles, doors, dimensions and source body class.

## Paint and lossless saves

Source `Car` first picks/refits, then assigns `this.paint = this.spec.color ||
paint`. `TYPES.taxi.color` is `#e9c62f`: supplied paint is ignored, including
arbitrary strings. This cannot be represented faithfully by simply showing a
saved non-yellow paint on a native Taxi.

Cold native preparation therefore reads only the known Taxi type/variant,
qualifies the exact profile, and prepares canonical yellow in the actual linear
owner. It does not UTF-8 decode the ignored saved paint. A source-valid paint
containing a lone UTF16 surrogate is supported through this same lossless route.
The original `Resume.data` Arc is retained unchanged. The selected-load
transaction still writes that exact loaded/migrated document to auto before
whole-candidate commit; paint is not rewritten during import or loading.

At a later actual capture, the exact qualified Taxi snapshot and SAME actual
car key authorize a temporary worker-only baseline patch of `car.paint`. The
helper verifies both baseline type and variant and the actual canonical
descriptor, then delegates to the existing `live.capture_existing` descriptor
checks unchanged. There is no general descriptor bypass or other-family paint
repair. Different-key/new-car capture uses its existing new-car path. Normal
capture writes yellow while retaining opaque car siblings, damage/blows/lamps,
radio and job/faction data. Only an actual radio-owner write overrides saved
radio, including source finite values outside the native station-index range.

Source Taxi `ram` is undefined until armour is applied, so the ordinary
unarmoured capture omits it. Box/armour/deformation restoration remains refused
before body lease/auto write, preserving the original file. Actual live dent
capture remains faithful; this prerequisite does not pretend the unimplemented
deformation fitting is ready for cold restore.

## Ownership and prepared body

The existing genuine restored-player vacancy, CityIds lease, graph budget,
return reservation, quick-source seat, timed E/exit and Physical owner are
reused. The original Hatch stays in its own real storage/transform. No duplicate
or placeholder Hatch is serialized or adopted as the Taxi. Cold factory
admission requires canonical owner yellow and rejects before spending budget
or an actor ID otherwise.

The existing prepared all-eight-class far/near geometry and actual Taxi cabin,
both donor fits and SELF rig/get-in resources qualify through
`native_four_wheel_scene`. Its actual BodyFrame carries class Taxi, real
transform, lamps/doors and source yellow. Existing Eye support stays limited to
its already prepared families; Taxi uses the honest chase fallback. No renderer
or shipping assets were modified here.

Foreground audio already selects source PETROL for the `taxi` type/variant ID
(neither is a specialised `ENGINES` key). The new focused check reuses the
existing actual controls-to-PCM test without changing DSP or gains. Surface/wet
readiness and the actual shared Sound context remain the host's responsibility.

## Evidence and integration gate

The small `saves/four_wheel/taxi-source.json` records three executions of actual
Source `Car` + `setVariant` with shipped CPU model preparation, including an
ignored lone-surrogate requested paint. It records source SHA, exact profile,
forced yellow and `ram === undefined`; no browser/device/renderer is involved.
Local script/log: `.codex-attachments/taxi-source.{mjs,log}`.

Focused checks cover source paint, opaque fields, exact auto, unknown/other/null
variants, box/armour/blow refusal, foreign-baseline refusal, actual typed owner
and no spent budget/identity on rejection. The real-cache cold scene uses
actual Prague Mvp/ground, SELF, near-car and cabin/donor data, actual yellow body
packet, original Hatch, private return reservation and exact selected auto.
The CPU readiness helper is a test-only proof of prepared CPU inputs, not a
substitute for Root's actual Renderer readiness.

Checked results: factory 6/6; affected save/body carrier 53/53 including all
existing actual-cache cold scenes and Taxi; unsupported Eye 1/1; focused
foreground controls/PCM 1/1. That offline direct-bus sample measured
-40.4760 dBFS RMS and -35.4312 dBFS peak over 264,600 samples; this is neither
device loudness nor full-mixer equivalence. Strict Core and native all-target
Clippy pass. The initial Core test-layout lint in unrelated Crowd passenger
tests is retained in the log; Root's behavior-neutral d29d73f5 prerequisite
moves those tests and the rerun passes. No warning suppression was added.

Local evidence: `.codex-attachments/taxi-{core-tests,save-tests,actual-scene,
affected-save-body,eye,audio,core-clippy-fixed,native-all-clippy}.log`.

```powershell
$env:CARGO_TARGET_DIR=Join-Path $PWD 'rust/target'
$env:CARGO_BUILD_JOBS='2'
$env:SOP_NEAR_TRAFFIC_CACHE='C:/Users/janca/projects/streets-of-prague/.codex-attachments/cache/near-traffic-v1.bin'
$a=@('test','-p','sop-core','--lib','traffic::player_factory::tests','--locked','--offline')
& ./scripts/rust.ps1 @a
$a=@('test','-p','sop-native','--test','native_four_wheel_scene','taxi','--locked','--offline','--','--include-ignored','--test-threads=1')
& ./scripts/rust.ps1 @a
```

This prerequisite was held until real Source places, all-Look passenger render
resources, runtime/dialog/HUD/progress ownership, actual input and loads were
connected. Root then qualified the ordinary owned-body lifecycle on the integrated
build; the linked integration record distinguishes that evidence from ongoing
briefing/passenger/fare acceptance. No GPU/game/device/audio-output/performance
run or release claim was made in this CPU lane; natural constructor RNG/global-session
parity remains separate.
