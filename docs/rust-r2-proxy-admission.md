# R2 car-proxy query admission

R33 manual tram receipt `1796337171773-25272` reached 303.633 seconds and
18,218 Scene steps. Its last successful frame contained 22 finite cars and 11
legacy car proxies: 33 unique full IDs, no duplicates, exactly 32 road peers and
one Police peer. The next preflight exceeded the unchanged road partition.

The former broad 16 m square around every retained finite peer also selected
cars that could not touch any current finite chassis, suspension query or prop.
Seven of the recorded proxies were such satellites. Read-only evaluation of
that frame keeps four relevant proxies and all 22 finite cars, for 26 cars
(25 road plus one Police). All 81 Source Traffic/Motion identities remain.
This is a captured-frame census, not a replay of the unrecorded failing frame.

The host now uses the same conservative swept body/suspension sphere as the
finite contact-closure planner, against Original, owned and every retained
finite peer. Actual external linear/angular velocity contributes in three
dimensions. An additional read-only query checks every retained prop's current
body/local-collider transform and swept AABB, including fixed, detached and
sleeping props. Source geometry, actors, controllers and motion phases are
unchanged. Genuine overcapacity still refuses explicitly with partition counts.

This adds no retained fields, arrays, shapes, actors or reservation increase.
The existing full-ID provider is reused and its missing-owner checks remain.
The prop query validates the actual Scene epoch. Unknown height is conservative.

Production Rapier queries are chassis suspension queries. Walker/civilian and
external-person contact passes separately populate their body table from the
complete HostBodies, Traffic and Motion collections; their frozen-circle
queries are unchanged. Police/Medical body queries use those Source collections
too. Follow-camera blocking reads the current Ground/support view, rather than
the Scene car proxies. Thus an empty finite roster with no Original/owned car
has no chassis query to retain, while actual prop overlap still retains a proxy.
This does not claim additional camera/body-support behavior beyond the existing
Source CPU implementation.

Focused check:
`native_physics::proxy_relevance::tests::captured_manual_tram_proxies_keep_real_contacts_and_prop_queries`.
It checks captured Police41:g1/Hatch13:g3 contact against the irrelevant
Estate76:g1, an empty finite roster, and actual prepared bin geometry through
fixed, dynamic and sleeping states. The standalone production-code carrier
passes; full native strict metadata passes. Device qualification remains the
ordinary complete manual-tram scenario in the next shared candidate.
