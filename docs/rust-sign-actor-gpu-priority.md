# Required sign actor GPU priority

The preserved Native receipt 1796551358203-18696 reached 132 steps, then held
traffic_sign_posts_wait with no pending contacts or physics IO error. Sign
current ownership was 36,353,944 bytes (renderer 36,349,720); page residency used
51,729,224 of its 51,766,372-byte limit. The old receipt did not record the
attempted allocation size, so no retrospective byte count is invented.

The physical sign transaction reserved its retained art and complete selected
mesh directly from Cache, bypassing Streaming's Parking-only actor wait. Its
refusal therefore never made optional page uploads yield residency.

Streaming now retains an independent exact sign wait and unused reservation
beside Parking's. Both trigger the existing CPU-preserving optional GPU
retirement policy. Retirement retains actual Queue credit through the existing
ACK; after room becomes available, the exact sign loan is held before optional
uploads resume. Matching same-cache consumption precedes every required sign
allocation. Clearing/requoting Parking cannot consume or clear Signs and vice
versa. Scene/device cancellation drops only unused reservations. The two added
Option headers are prepaid by their actual sizeof in CPU_ADMISSION_BYTES.

The actual post union, catchment, source receipt, support/IR/contact checks and
32-prop room are unchanged. Sign physics readiness remains held until its real
transaction publishes. Optional standing uploads stop while that transaction
is held; accepted pictures remain owned. The existing renderer's upload
submission/device-loss/Queue acknowledgement and finish_gpu transfer remain
unchanged, including current/candidate/Queue overlap. No cap or content is cut.

Main already calls Streaming::update_road_signs; this is the same application
path. Status and capture gain actor_gpu_wait_bytes and reserved_actor_gpu_bytes
through the existing road_signs_status wrapper; CPU admission status includes
required_sign_gpu_wait_bytes. The same ordinary parked/pavement route is the
practical acceptance case. No new observer or scenario is introduced.

The focused regression sign_and_parking_actor_gpu_waits_preserve_independent_exact_loans
checks exact refusal, optional-loan retirement, reservation protection, owner
isolation, current/replacement overlap and foreign-cache rejection using the
real Cache ledger. Actual runtime/device advancement and global fit remain
Root's combined-candidate gate. No lane Cargo/link/game/GPU run was made.

Own six-SOP strict production metadata and Native default pass. Native test
declarations type-check, but strict test completion is blocked by the existing
unrelated native_map_search.rs useless_vec lint; the failed log is preserved.
