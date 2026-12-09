//! Borrowed equivalents of naturalM013's bounded picture checks. These inspect
//! accepted visual claims, never grant City ownership or construct diagnostics.
use crate::native_cycle_view::ScriptedNatural as Natural;
use crate::native_scripted_foot_guard::{Actual, Violation};
use sop_core::presentation::avatar_claims::Key;

const SELECTED_LIMIT: usize = 48;
const ROLE_LIMIT: usize = 1024;

pub(crate) fn natural(
    state: Natural,
    selected: impl Iterator<Item = (Key, f64)> + Clone,
    avatar_limit: usize,
    ownership_check: bool,
    mut current: impl FnMut(Key) -> bool,
) -> Option<Violation<'static>> {
    if state.bank_bound != SELECTED_LIMIT {
        return Some(Violation::text(
            "cycles.natural_m013.bank_bound",
            "actual natural bank bound differs from 48",
        ));
    }
    if state.controllers > SELECTED_LIMIT {
        return Some(Violation::limit(
            "cycles.natural_m013.controllers",
            state.controllers,
            SELECTED_LIMIT,
        ));
    }
    let Some(credit) = state.header_credit.checked_add(state.controller_credit) else {
        return Some(Violation::text(
            "cycles.natural_m013.credit",
            "controller credit overflow",
        ));
    };
    if state.actual_cpu_bytes > credit {
        return Some(Violation::limit(
            "cycles.natural_m013.actual_cpu_bytes",
            state.actual_cpu_bytes,
            credit,
        ));
    }
    let mut ids = [0; SELECTED_LIMIT];
    let mut count = 0;
    let mut people = 0;
    let mut inspector = false;
    let mut all_priority = true;
    for (key, distance) in selected.clone() {
        if count == SELECTED_LIMIT {
            return Some(Violation::limit(
                "cycles.natural_m013.selected",
                count + 1,
                SELECTED_LIMIT,
            ));
        }
        let id = key.id.encoded();
        if ids[..count].contains(&id) {
            return Some(Violation::text(
                "cycles.natural_m013.selected",
                "duplicate full CityActorId",
            ));
        }
        ids[count] = id;
        count += 1;
        if !distance.is_finite() || distance < 0. {
            return Some(Violation {
                field: "cycles.natural_m013.distance",
                actual: Actual::Number(distance),
            });
        }
        if key.kind > if state.global_roles { 6 } else { 2 } {
            return Some(Violation {
                field: "cycles.natural_m013.kind",
                actual: Actual::Integer(u64::from(key.kind)),
            });
        }
        people += usize::from(key.kind == 0);
        inspector |= key.kind == 1;
        all_priority &= key.kind >= 3;
    }
    if people != state.selected_people {
        return Some(Violation::text(
            "cycles.natural_m013.selected_people",
            "selected walking count differs",
        ));
    }
    if inspector != state.inspector_selected {
        return Some(Violation::text(
            "cycles.natural_m013.inspector_selected",
            "selected inspector count differs",
        ));
    }
    // Match the observer's held-Source exception. At a successful tick return,
    // current actors may legitimately be newer than their next picture. The
    // caller enables these comparisons only after refresh/final Status and
    // outside a held Source prefix. Credit/count/duplicate checks stay active.
    if ownership_check {
        let Some(total) = count.checked_add(state.foreground_priority) else {
            return Some(Violation::text(
                "cycles.natural_m013.selected",
                "foreground count overflow",
            ));
        };
        if total > avatar_limit.max(state.foreground_priority)
            && !(state.global_roles && all_priority)
        {
            return Some(Violation::text(
                "cycles.natural_m013.selected",
                "nonpriority claim exceeds current avatar tier",
            ));
        }
        for (key, _) in selected {
            if matches!(key.kind, 0 | 2) && !state.all_donors && key.donor != 9 {
                return Some(Violation::text(
                    "cycles.natural_m013.donor",
                    "selected legacy claim has a different donor",
                ));
            }
            // The JS observer has no separate inspector owner lookup. Every
            // other key must match its actual current Source/published owner.
            if key.kind != 1 && !current(key) {
                return Some(Violation::text(
                    "cycles.natural_m013.owner",
                    "selected full ID/donor/revision lost current owner",
                ));
            }
        }
    }
    None
}

pub(crate) fn roles(
    field: &'static str,
    capacity: usize,
    full: impl Iterator<Item = Key>,
    coarse: impl Iterator<Item = Key>,
) -> Option<Violation<'static>> {
    // Pictures::new already bounds its capacity to 1024. This short-lived
    // scratch is explicitly covered by the caller's guard working credit.
    // Sort only copied full identities: no picture mutation or heap allocation.
    let mut ids = [0; ROLE_LIMIT];
    let mut count = 0;
    for key in full {
        if count == SELECTED_LIMIT {
            return Some(Violation::limit(field, count + 1, SELECTED_LIMIT));
        }
        ids[count] = key.id.encoded();
        count += 1;
    }
    for key in coarse {
        if count == ROLE_LIMIT {
            return Some(Violation::limit(field, count + 1, ROLE_LIMIT));
        }
        ids[count] = key.id.encoded();
        count += 1;
    }
    if count > capacity {
        return Some(Violation::limit(field, count, capacity));
    }
    ids[..count].sort_unstable();
    if ids[..count].windows(2).any(|pair| pair[0] == pair[1]) {
        return Some(Violation::text(
            field,
            "full/coarse role picture duplicates a full CityActorId",
        ));
    }
    None
}

#[cfg(test)]
#[path = "native_scripted_avatar_guard_tests.rs"]
mod tests;
