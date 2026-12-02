# Police observer identity through a Source shunt

The failed R18 receipt `rust-police-smoke/1796248656265-21680` is preserved.
At Scene step 3357 the real Sedan generation 1 / slot 25 hit the pinned silver police
car generation 1 / slot 2 at 8.130485m/s. Its exact Source contact receipt says
`detached=slot 2 / generation 1`. The same police body exists once in NativeMotion's
loose roster, with its reserved crew and actual police picture. It was not
retired, duplicated or replaced by another patrol.

Source `src/main.ts` permits any active NPC to release a Traffic car into the
same loose body above 3.5m/s. Only the player initiator creates the corresponding
player crime. The earlier WreckReported notice at stamp 2800 is unrelated.
Native `Police.crime(HitCop)` already has the actual loose-car/crew consumer;
this observer change does not invent a crime or change that gameplay policy.

The observer now retains a full-ID pin over the actual Traffic, chase and loose
owners. A transition into Loose requires the exact native detachment contact
for that generation and contact-side key, a finite hit above 3.5m/s, an unheld
body and a real contact point. A transition into chase requires the actual
Source Enlisted event. Exactly one owner is required, including duplicate
checks across all three rosters. The loose body must still be class Police
with the original canonical livery. Handoff receipts are bounded and retained
in the existing approach/result evidence; subsequent frames consume no second
handoff. Missing witnesses fail explicitly, including an unseen transition in
a batch; no generic loose-car or changed-generation fallback is accepted.

The existing Original Hatch body and registration guard remains. Frozen Native
status does not expose a police registration number, so evidence says
`not_exposed_by_native_status`; it never guesses a plate from later coordinates.
The police view already retains its wheel/registration history by the same
full City ID across these ownership changes. This companion requires no
Native change, new binary, actor mutation, RNG change or gate removal.

Validation: Node syntax and the existing observer self-test pass, including
wrong generation, duplicate owners, wrong class/livery, absent/held/low-speed
release witnesses, exactly-once receipt and Source enlistment refusal cases.
The actual failed receipt replays through its genuine loose handoff and still
fails when that witness is removed or the loose generation changes. Its
`last.json` SHA256 is
`76d9d759812b1ba398f487517f634bf5c79b91733c79b0bc09f0b3914257548b`.
No native game or GPU was started for these checks. The ordinary police route
and real ordered crime/arrest outcomes remain required on the same frozen
candidate. Existing failed evidence has not been relabeled as passing.
