# 044 · Pedestrians during train journeys

20 December 2026 · Native Rust · Partial implementation

`157478ddc` added station handoff and gradual refill from loaded ground for
30 simulation seconds after arrival. Route-aware placement during the ride
and a repeat of the S9 comparison remain unverified.

## Problem

In the Windows preview, boarding the S9 from Praha-Vršovice to Praha hlavní
nádraží sometimes paused the simulation for 20–25 seconds. In one run the
game built 45 map tiles while waiting to place pedestrians.

The game reuses pedestrians to keep streets populated as the player moves.
Choosing a new spot can require checking the ground along a walking path.
If that data is missing, the simulation can wait for it even when the street
is out of sight. Hiding the pedestrian model alone leaves that wait in place.

## Temporary workaround

While the player rides a train, skip blocking placement of ordinary street
crowds and allow them to disappear. Empty streets are acceptable for now.
Keep the player, passengers needed for interactions and safe platform access
working. Resume crowd placement gradually so the pause doesn't move to the
first step off the train.

## One possible longer-term solution

Use the train's route and the camera view to decide where a small amount of
crowd work each frame would make the most visible difference.

1. **Departure.** Leave people on the platform as the train pulls away.
   Recycle them once they're out of sight, without keeping the whole
   departure area loaded.
2. **In transit.** Favor streets visible from the carriage, such as the
   riverbanks when crossing the railway bridge at Výtoň. Use ground and
   paths already available. If a location needs more data, skip it and
   let the train continue. Drop queued work for areas the train has passed.
3. **Approach.** Prepare the next platform and its exits first. Give safe
   footing and required interactions priority over filling the crowd.
4. **Arrival.** Let the player step off as soon as the platform is safe.
   Fill nearby streets over subsequent frames, placing people out of view
   where possible. If the player stays aboard, continue with the next stop.

## How to decide whether to adopt it

Compare the workaround and the proposal on repeated S9 trips. Record the
longest pause at boarding, during travel and through the first few steps
after arrival. Check that no simulation step waits solely for background
pedestrians, memory stays within budget and normal crowds return on foot.

On a separate trip across Výtoň, inspect the riverbanks in third person,
at eye height and at normal overhead zoom. Check for sudden appearances
when turning the camera. Keep the simpler workaround if the extra crowd
detail brings back stalls or interferes with getting off the train.

Related work · [Rust city performance](043-rust-city-performance.md)
