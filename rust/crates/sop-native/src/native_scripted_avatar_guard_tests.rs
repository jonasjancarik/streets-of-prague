use super::*;
use crate::native_scripted_foot_guard::{Guard, Observation, Phase};
use sop_core::{
    city_identity::{ActorLease, CityIds},
    network::GraphBudget,
    presentation::avatar_claims::Revision,
};

fn identities(count: usize) -> Vec<ActorLease> {
    let ids = CityIds::new(&GraphBudget::new(Default::default()), count).unwrap();
    (0..count).map(|_| ids.allocate().unwrap()).collect()
}
fn person(id: &ActorLease) -> Key {
    Key::person(id.id(), Default::default(), 9)
}
fn state(rows: &[(Key, f64)]) -> Natural {
    Natural {
        bank_bound: 48,
        controllers: 48,
        actual_cpu_bytes: 4096,
        header_credit: 2048,
        controller_credit: 2048,
        all_donors: true,
        global_roles: true,
        selected_people: rows.iter().filter(|r| r.0.kind == 0).count(),
        inspector_selected: rows.iter().any(|r| r.0.kind == 1),
        foreground_priority: 0,
    }
}
fn field(error: Option<Violation<'_>>) -> Option<&'static str> {
    error.map(|e| e.field)
}

#[test]
fn all48_actual_full_ids_keep_donors_revisions_and_skip_only_inspector_lookup() {
    let ids = identities(48);
    let rows: Vec<_> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let key = match i % 7 {
                0 => person(id),
                1 => Key::inspector(id.id()),
                2 => Key::mounted_donor(id.id(), i % 14),
                3 => Key::role(id.id(), Revision::Police(3), 0),
                4 => Key::role(id.id(), Revision::Fire(4), 1),
                5 => Key::role(id.id(), Revision::Medical(5), 0),
                _ => Key::role(id.id(), Revision::Refuse(6), 1),
            };
            (key, i as f64)
        })
        .collect();
    let mut calls = 0;
    assert!(
        natural(state(&rows), rows.iter().copied(), 48, true, |key| {
            calls += 1;
            rows.iter().any(|r| r.0 == key)
        })
        .is_none()
    );
    assert_eq!(calls, rows.iter().filter(|r| r.0.kind != 1).count());
    for mut bad in [rows[0].0, rows[3].0, rows[4].0, rows[5].0, rows[6].0] {
        let original = bad;
        bad.donor ^= 1;
        let changed = [(bad, 2.)];
        assert_eq!(
            field(natural(
                state(&changed),
                changed.into_iter(),
                48,
                true,
                |key| key == original
            )),
            Some("cycles.natural_m013.owner")
        );
        bad = original;
        bad.revision = Revision::Stable;
        let changed = [(bad, 2.)];
        assert_eq!(
            field(natural(
                state(&changed),
                changed.into_iter(),
                48,
                true,
                |key| key == original
            )),
            Some("cycles.natural_m013.owner")
        );
    }
}

#[test]
fn every_observer_count_credit_distance_kind_and_full_id_guard_rejects() {
    let ids = identities(49);
    let rows = [(person(&ids[0]), 1.)];
    let mut s = state(&rows);
    s.bank_bound = 49;
    assert_eq!(
        field(natural(s, rows.into_iter(), 48, false, |_| unreachable!())),
        Some("cycles.natural_m013.bank_bound")
    );
    let mut s = state(&rows);
    s.controllers = 49;
    assert_eq!(
        field(natural(s, rows.into_iter(), 48, false, |_| unreachable!())),
        Some("cycles.natural_m013.controllers")
    );
    let mut s = state(&rows);
    s.actual_cpu_bytes += 1;
    assert_eq!(
        field(natural(s, rows.into_iter(), 48, false, |_| unreachable!())),
        Some("cycles.natural_m013.actual_cpu_bytes")
    );
    let mut s = state(&rows);
    s.header_credit = usize::MAX;
    assert_eq!(
        field(natural(s, rows.into_iter(), 48, false, |_| unreachable!())),
        Some("cycles.natural_m013.credit")
    );
    for distance in [f64::NAN, f64::INFINITY, -0.01] {
        let bad = [(rows[0].0, distance)];
        assert_eq!(
            field(natural(
                state(&bad),
                bad.into_iter(),
                48,
                false,
                |_| unreachable!()
            )),
            Some("cycles.natural_m013.distance")
        );
    }
    let duplicated = [
        (rows[0].0, 1.),
        (
            Key {
                revision: Revision::Police(99),
                ..rows[0].0
            },
            2.,
        ),
    ];
    assert_eq!(
        field(natural(
            state(&duplicated),
            duplicated.into_iter(),
            48,
            false,
            |_| unreachable!()
        )),
        Some("cycles.natural_m013.selected")
    );
    let too_many: Vec<_> = ids.iter().map(|id| (person(id), 1.)).collect();
    assert_eq!(
        field(natural(
            state(&too_many),
            too_many.iter().copied(),
            49,
            false,
            |_| unreachable!()
        )),
        Some("cycles.natural_m013.selected")
    );
    let bad = [(
        Key {
            kind: 7,
            ..rows[0].0
        },
        1.,
    )];
    assert_eq!(
        field(natural(
            state(&bad),
            bad.into_iter(),
            48,
            false,
            |_| unreachable!()
        )),
        Some("cycles.natural_m013.kind")
    );
    let mut s = state(&rows);
    s.selected_people = 0;
    assert_eq!(
        field(natural(s, rows.into_iter(), 48, false, |_| unreachable!())),
        Some("cycles.natural_m013.selected_people")
    );
    let mut s = state(&rows);
    s.inspector_selected = true;
    assert_eq!(
        field(natural(s, rows.into_iter(), 48, false, |_| unreachable!())),
        Some("cycles.natural_m013.inspector_selected")
    );
}

#[test]
fn held_or_pre_refresh_skips_only_owner_and_tier_checks_not_real_faults() {
    let ids = identities(2);
    let rows = [(Key::person(ids[0].id(), Default::default(), 2), 1.)];
    let mut s = state(&rows);
    s.all_donors = false;
    assert!(
        natural(s, rows.into_iter(), 0, false, |_| panic!(
            "held/pre-refresh owner lookup"
        ))
        .is_none()
    );
    let mut s = state(&rows);
    s.all_donors = false;
    assert_eq!(
        field(natural(s, rows.into_iter(), 48, true, |_| true)),
        Some("cycles.natural_m013.donor")
    );
    assert_eq!(
        field(natural(state(&rows), rows.into_iter(), 48, true, |_| false)),
        Some("cycles.natural_m013.owner")
    );
    assert_eq!(
        field(natural(state(&rows), rows.into_iter(), 0, true, |_| true)),
        Some("cycles.natural_m013.selected")
    );
    let role = [(Key::role(ids[1].id(), Revision::Police(7), 0), 1.)];
    assert!(
        natural(state(&role), role.into_iter(), 0, true, |_| true).is_none(),
        "existing priority role survives contracting tier"
    );
    let mut s = state(&role);
    s.global_roles = false;
    assert_eq!(
        field(natural(s, role.into_iter(), 48, false, |_| true)),
        Some("cycles.natural_m013.kind")
    );
    let mut s = state(&[]);
    s.foreground_priority = 2;
    assert!(natural(s, [].into_iter(), 0, true, |_| unreachable!()).is_none());
}

#[test]
fn role_full_coarse_uniqueness_uses_generation_and_actual_partition_limits() {
    let ids = identities(1025);
    let keys: Vec<_> = ids
        .iter()
        .map(|id| Key::role(id.id(), Revision::Fire(4), 0))
        .collect();
    assert!(
        roles(
            "fire.role_lod",
            1024,
            keys[..48].iter().copied(),
            keys[48..1024].iter().copied()
        )
        .is_none()
    );
    assert!(
        roles(
            "fire.role_lod",
            1024,
            keys[..49].iter().copied(),
            [].into_iter()
        )
        .is_some()
    );
    assert!(
        roles(
            "fire.role_lod",
            7,
            keys[..4].iter().copied(),
            keys[4..8].iter().copied()
        )
        .is_some()
    );
    assert!(roles("fire.role_lod", 2048, [].into_iter(), keys.iter().copied()).is_some());
    for (full, coarse) in [
        (vec![keys[0], keys[0]], vec![]),
        (
            vec![keys[0]],
            vec![Key {
                donor: 1,
                revision: Revision::Fire(5),
                ..keys[0]
            }],
        ),
        (vec![], vec![keys[0], keys[0]]),
    ] {
        assert!(roles("fire.role_lod", 8, full.into_iter(), coarse.into_iter()).is_some());
    }
    let issuer = CityIds::new(&GraphBudget::new(Default::default()), 1).unwrap();
    let old = issuer.allocate().unwrap();
    let old_key = Key::inspector(old.id());
    drop(old);
    let new = issuer.allocate().unwrap();
    let new_key = Key::inspector(new.id());
    assert_eq!(old_key.id.slot(), new_key.id.slot());
    assert_ne!(old_key.id.generation(), new_key.id.generation());
    assert!(
        roles(
            "pure.full_id",
            2,
            [old_key].into_iter(),
            [new_key].into_iter()
        )
        .is_none(),
        "observer uniqueness is full ID, never a slot-only approximation"
    );
}

#[test]
fn transient_bad_picture_then_restored_stays_in_existing_first_failure_witness() {
    let ids = identities(2);
    let good = [(person(&ids[0]), 1.)];
    let bad = [(good[0].0, 1.), (good[0].0, 2.)];
    let mut g = Guard::parse(
        serde_json::json!({"scope":crate::native_scripted_foot_guard::SCOPE,
        "expected":{"epoch":1,"money":10000.,"health":100.,"collisions":0,"body":"male-adult-04"}}),
    )
    .unwrap();
    let observation = |violation| Observation {
        epoch: 1,
        money: 10000.,
        health: 100.,
        collisions: 0,
        body: Some("male-adult-04"),
        foot: true,
        sequence: Some(1),
        violation,
    };
    assert!(g.observe(Phase::Entry, || observation(natural(
        state(&good),
        good.into_iter(),
        48,
        true,
        |_| true
    ))));
    assert!(!g.observe(Phase::AfterRefresh, || observation(natural(
        state(&bad),
        bad.into_iter(),
        48,
        true,
        |_| true
    ))));
    assert!(!g.observe(Phase::FinalStatus, || observation(natural(
        state(&good),
        good.into_iter(),
        48,
        true,
        |_| true
    ))));
    assert_eq!(g.field(), Some("cycles.natural_m013.selected"));
    assert_eq!(g.receipt()["failure"]["phase"], "after_refresh");
    assert_eq!(g.receipt()["passed"], false);
}
