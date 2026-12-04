# Police arrival keeps the actual retirement receipt

R36 receipt `rust-police-smoke/1796349302672-14668` reaches actual officer
views, GPU recovery and arrest, then holds after the cell jump with
`actual_ridden_owner_disappeared`. Retained finite keys are Bike1:0,
Police1:41 and SUV2:4. Bike1:0 still belongs to Motion; Traffic explicitly
released SUV2:4. `Police::reset_for_arrival` cleared Police1:41 without its
ordinary `Event::Retired` receipt.

The reset now checks the existing bounded event capacity before mutation,
then emits the same full-ID retirement for each cleared chassis. The existing
finite Plan consumes that proof and removes that exact body. No admission
guard, Source actor, capacity, movement or physical authority changes.

Focused actual State/Source-assets CPU case
`actual_police_arrival_retires_the_same_full_id_before_releasing_its_lease`
passes: event exhaustion retains the old owner, arrival/retry emits once,
generation2 of the reused slot cannot consume generation1's receipt, and an
unrelated existing lease remains live. Strict standalone test metadata passes.
Read-only R36 dependencies were reused; no Cargo, Native Main link or GPU run.
The original failed receipt remains failed. Device completion awaits the next
combined candidate.
