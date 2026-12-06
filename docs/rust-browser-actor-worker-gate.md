# Capturing-worker frame gate

R154 receipt `1796580764891-22244` failed before its first accepted picture with
`actor frame receipt and completion callback`. This context is the actual
`Flight::new` CPU reservation. There was no worker/Graph/GPU/device error.

The genuine Police birth collider job was active for tile `2_0`, generation5.
Its same-Scene shape loan was22,625,848B, with14,669,408B of actual shapes still
funded. The Cache was exactly805,306,368/805,306,368B; Graph usage was
33,385,361/33,554,432B. The actor Queue was already acknowledged. Host `frame()`
allocated a new Flight before `advance()` reached its existing Scene-credit
hold, causing the unnecessary allocation refusal.

`actor_frame_ready()` now also checks the actual physics credit receipt before
any frame allocation or mutation. Both production `frame()` and the existing
read-only `actor_queue_ready()` observer poll already use this same predicate.
No actor, resource ceiling, shape reservation, or Source phase changed.

The owned `serviceWorld()` pump does not consult the frame predicate: its
already-running `job.run()` continues, and `source_finish()` restores the full
Scene reservation synchronously before publication. The production frame still
calls `serviceWorld()` after a held Rust frame; the ordinary observer yields
while polling, so it does not block the exported job's continuation.

The existing birth-worker ownership case includes this exact ledger and checks
unfunded/funded states, unchanged charges while held, and refund only after
real restoration and worker disposal. Source/parser checks are lane evidence;
Root owns coherent declarations, test execution and ordinary device acceptance.
