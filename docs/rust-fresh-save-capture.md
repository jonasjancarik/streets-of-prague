# Fresh source v2 capture from owned inputs

`sop-app::persistence::live::capture_fresh` composes a source SaveData v2 document
from complete caller-owned state. The factory has no defaults and accepts no
Game, storage or file handle. It returns a validated SaveData or an error before
the caller can write a slot or mutate the game.

`FreshCaptureInput` requires timestamp, actual active-actor local pose, shared
Clock/Wallet/Health references, raw street, heat, explicit optional season, raw
weather/jobs/reputation, and explicit car/ticket choices. Area comes from the
caller-owned map index and version is 2. Projection/heading conversions use the
qualified shared source CRS. The caller selects the unburnt occupied car or
walker exactly as source capture does, and owns settled/readiness eligibility.

The caller must supply the actual new-game or current subsystem state. This
factory does not choose a season, weather kind/fixed policy, police heat, job
progress, reputation or a street label. It does not serialize Game into a
replacement save schema. Raw street/weather/jobs/rep are validated by the same
bounded source reader used for imports. Compatible unknown fields, including
lone UTF-16 surrogates, retain their raw representation under that reader's
existing normalization/resource rules.

## Vehicles and tickets

`FreshCar::OnFoot` explicitly stores null. `FreshCar::Occupied` requires a
`QualifiedCarInput`: the actual supported type/paint/model descriptor plus a raw
car snapshot containing all available source fields. Descriptor and raw snapshot
must agree. Source required type/paint/variant/damage and every nested optional
field pass the existing save validator; no missing vehicle state is fabricated.
Model/paint qualification itself is the host's responsibility, from actual asset
and live-vehicle authority. A raw save descriptor alone is not that authority.

Optional raw car keys remain absent when unavailable/undefined, rather than being
filled with zeros, false or null. Optional season None is also omitted. Source
blow metadata and compatible supplied car siblings stay raw. Source capture's
current Car always supplies a blows array; this factory does not invent one for
a producer that has not supplied it. The save schema still admits older records
without that optional field.

`FreshTicket::Absent` requires an empty wallet ticket. `HeldRaw` requires a held
ticket whose numeric fields match the supplied valid raw ticket, preserving its
metadata. `Purchased` requires a valid held ticket and deliberately creates only
the source `from`/`minutes` object. There is no implicit ticket purchase, expiry
or metadata discard.

`capture_new_vehicle` provides an explicit new-vehicle transition on an existing
authoritative save. It requires Occupied capture plus a newly qualified raw car.
Both descriptors and raw/current damage must agree. Only that explicitly
replaced car and existing implemented capture fields change; opaque imported
weather/jobs/reputation state remains intact. The old `capture_existing`
Occupied behavior continues to require a matching existing car baseline. No
new-car inference is added to it, and errors preserve the original document.

## Validation and evidence

Finite live inputs, clock range, geography, aggregate raw size, descriptor/ticket
agreement, source schema and original decoder limits are checked before returning
a document. Raw payload size is checked before copying opaque subsystem values.
No recursive Value tree is built for those payloads, and raw over-depth failures
remain drop-safe. Factory failure performs no storage or game operation.

`node scripts/rust-reference-live-save.mjs` also writes `fresh-save.json` by running
the complete actual `main.ts` capture function with source Clock/Wallet/Health
classes and actual dev projection statements. All subsystem values are explicit
fixture inputs. It checks the result with actual `save.ts` upgrade/validation.
The fixture has 17 full captures, nine source-admitted, including undefined
optional omission and malformed weather, progression, street, vehicle, ticket
and clock inputs. Source hashes record provenance.

Four CPU tests compare complete admitted source fields (source CRS tolerance for
coordinates), rejection outcomes, omitted optionals, raw opaque metadata,
ticket intent, new-vehicle agreement, unchanged failure baselines and byte/depth
resource errors. Fixture descriptors exercise the adapter contract; they do not
qualify a native model/paint implementation or a live vehicle.

The integration owner still supplies actual initial subsystem policy, Prague
wall-clock acquisition, supported vehicle snapshots, pause/readiness/settled
gates, UI/native flow and slot/background writes. This factory enables those
consumers; it does not claim complete native first-save or load acceptance.
