# Late Fires Source frame

R35 Fire receipt `1796346426217-24032` fails at the late
`Fires actual Source frame` lookup. The old accessor deliberately certifies only
the pre-snapshot phase: the real car-contact pass closes it, and standing contacts
finish afterward. Asking that accessor again at late Fires therefore returns
`None` even for a genuine completed frame. Its strict contract remains intact.

Main now retains a non-Clone receipt immediately after the actual Motion advance.
It binds the same Motion owner, Source epoch and generation. The existing linear
contact prefix carries it through TramDoors/Contacts/Fires readiness holds beside
the unchanged Population token. Late Fires validates completion of that exact
frame before using its stamp. Foreign, stale, unfinished and zero-step receipts
cannot authorize effects. Normal zero-dt work cannot start city Source phases;
a retained continuation still uses its original positive fixed-step credit.

There is no new movement, clock, body, RNG, collision pass or Scene acknowledgement.
The existing post-Fires acknowledgement/population/shared-tail order is unchanged.
The retained receipt/optional slot is 24 bytes. Existing `contact_record_bytes()`
derives the enlarged prefix charge before allocation. The owner Arc reuses the
existing identity allocation; no new heap owner or actor/Scene cap is introduced.

Focused actual NativeMotion CPU case
`actual_source_frame_survives_contacts_but_never_authorizes_zero_or_foreign_steps`
passes real car/standing passes, a retained tail, zero-dt work, and epoch/owner/
generation refusals. World/App/Render/Native strict metadata passes. This is
focused Source lifecycle/type evidence; no Main binary or device was launched.
The original live failure remains failed. The complete Fire device retry awaits
the next shared candidate.
