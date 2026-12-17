//! One full Source contact room; events and diagnostic mutations share its cap.
//! Borrowed projections retain their original per-kind order without copying.
use super::{Event, SourceMutation};
use sop_core::network::NetworkError;
use std::{mem::size_of, ops::Index, slice};

enum Record {
    Event(Event),
    Mutation(SourceMutation),
}
pub struct Bank {
    rows: Vec<Record>,
    events: usize,
}
const _: () = assert!(size_of::<Record>() < size_of::<Event>() + size_of::<SourceMutation>());
// The old split-bank baseline used 48-byte events before victim IDs.
// Actual wasm32 ABI invoice: the tag fits the existing 64-byte mutation room.
// This is checked by the production browser build, without a second bank.
#[cfg(target_arch = "wasm32")]
const _: () = {
    assert!(size_of::<Event>() == 56);
    assert!(size_of::<SourceMutation>() == 64);
    assert!(size_of::<Record>() == 64);
    assert!(size_of::<Bank>() == 16);
    let old =
        2 * size_of::<Vec<Event>>() + 20_480 * (48 + size_of::<SourceMutation>());
    let new = size_of::<Bank>() + 20_480 * size_of::<Record>();
    assert!(old == 2_293_784 && new == 1_310_736 && old - new == 983_048);
};
impl Bank {
    pub fn payload_bytes(capacity: usize) -> Result<usize, NetworkError> {
        capacity
            .checked_mul(size_of::<Record>())
            .ok_or(NetworkError::Limit("person contact record bytes"))
    }
    /// The caller retains its real complete owner loan before this allocation.
    pub fn new(capacity: usize) -> Result<Self, NetworkError> {
        if capacity == 0 || capacity > 20_480 {
            return Err(NetworkError::Limit("native person contact limits"));
        }
        let mut rows = Vec::new();
        rows.try_reserve_exact(capacity)
            .map_err(|_| NetworkError::Limit("native person contact allocation"))?;
        if rows.capacity() != capacity {
            return Err(NetworkError::Limit("actual contact record capacity"));
        }
        Ok(Self { rows, events: 0 })
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn allocated_payload_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Record>()
    }
    pub fn clear(&mut self) {
        self.rows.clear();
        self.events = 0;
    }
    fn room(&self) -> Result<(), NetworkError> {
        if self.rows.len() == self.rows.capacity() {
            Err(NetworkError::Limit("native person contact records"))
        } else {
            Ok(())
        }
    }
    pub fn event(&mut self, event: Event) -> Result<(), NetworkError> {
        self.room()?;
        self.rows.push(Record::Event(event));
        self.events += 1;
        Ok(())
    }
    pub fn mutation(&mut self, mutation: SourceMutation) -> Result<(), NetworkError> {
        self.room()?;
        self.rows.push(Record::Mutation(mutation));
        Ok(())
    }
    pub fn events(&self) -> Events<'_> {
        Events {
            rows: &self.rows,
            count: self.events,
        }
    }
    pub fn mutations(&self) -> Mutations<'_> {
        Mutations {
            rows: &self.rows,
            count: self.rows.len() - self.events,
        }
    }
}
macro_rules! projection {
    ($view:ident,$iter:ident,$value:ty,$variant:ident) => {
        #[derive(Clone, Copy)]
        pub struct $view<'a> {
            rows: &'a [Record],
            count: usize,
        }
        impl<'a> $view<'a> {
            pub fn len(&self) -> usize {
                self.count
            }
            pub fn is_empty(&self) -> bool {
                self.count == 0
            }
            pub fn iter(&self) -> $iter<'a> {
                $iter {
                    rows: self.rows.iter(),
                    remaining: self.count,
                }
            }
            /// No production consumer indexes these filtered views in a loop.
            pub fn get(&self, index: usize) -> Option<&'a $value> {
                self.iter().nth(index)
            }
        }
        impl Index<usize> for $view<'_> {
            type Output = $value;
            fn index(&self, index: usize) -> &Self::Output {
                self.get(index).expect("contact projection index")
            }
        }
        impl<'a> IntoIterator for $view<'a> {
            type Item = &'a $value;
            type IntoIter = $iter<'a>;
            fn into_iter(self) -> Self::IntoIter {
                self.iter()
            }
        }
        impl<'a> IntoIterator for &$view<'a> {
            type Item = &'a $value;
            type IntoIter = $iter<'a>;
            fn into_iter(self) -> Self::IntoIter {
                self.iter()
            }
        }
        #[derive(Clone)]
        pub struct $iter<'a> {
            rows: slice::Iter<'a, Record>,
            remaining: usize,
        }
        impl<'a> Iterator for $iter<'a> {
            type Item = &'a $value;
            fn next(&mut self) -> Option<Self::Item> {
                if self.remaining == 0 {
                    return None;
                }
                for row in self.rows.by_ref() {
                    if let Record::$variant(value) = row {
                        self.remaining -= 1;
                        return Some(value);
                    }
                }
                None
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (self.remaining, Some(self.remaining))
            }
        }
        impl DoubleEndedIterator for $iter<'_> {
            fn next_back(&mut self) -> Option<Self::Item> {
                if self.remaining == 0 {
                    return None;
                }
                while let Some(row) = self.rows.next_back() {
                    if let Record::$variant(value) = row {
                        self.remaining -= 1;
                        return Some(value);
                    }
                }
                None
            }
        }
        impl ExactSizeIterator for $iter<'_> {
            fn len(&self) -> usize {
                self.remaining
            }
        }
        impl std::iter::FusedIterator for $iter<'_> {}
    };
}
projection!(Events, EventIter, Event, Event);
projection!(Mutations, MutationIter, SourceMutation, Mutation);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_motion::Key;
    fn mutation(n: f64) -> SourceMutation {
        SourceMutation::PlayerPush {
            car: Key::Foreground,
            from: [n, 0.],
            to: [n + 1., 0.],
        }
    }
    #[test]
    fn source_contact_bank_keeps_mixed_order_counts_refusal_and_reset() {
        let mut bank = Bank::new(4).unwrap();
        bank.event(Event::Shake { amount: 1. }).unwrap();
        bank.mutation(mutation(2.)).unwrap();
        bank.event(Event::PlayerHurt { points: 3. }).unwrap();
        bank.mutation(mutation(4.)).unwrap();
        assert_eq!(
            (bank.len(), bank.events().len(), bank.mutations().len()),
            (4, 2, 2)
        );
        let mut events = bank.events().iter();
        assert_eq!(events.len(), 2);
        assert!(matches!(
            events.next_back(),
            Some(Event::PlayerHurt { points: 3. })
        ));
        assert_eq!(events.len(), 1);
        assert!(matches!(events.next(), Some(Event::Shake { amount: 1. })));
        assert_eq!(events.len(), 0);
        assert!(events.next().is_none());
        assert!(matches!(
            bank.mutations()[0],
            SourceMutation::PlayerPush { from: [2., 0.], .. }
        ));
        assert!(matches!(
            bank.mutations().iter().next_back(),
            Some(SourceMutation::PlayerPush { from: [4., 0.], .. })
        ));
        assert!(bank.event(Event::Shake { amount: 9. }).is_err());
        assert!(bank.mutation(mutation(9.)).is_err());
        assert_eq!(bank.len(), 4);
        bank.clear();
        assert!(bank.is_empty() && bank.events().is_empty() && bank.mutations().is_empty());
        bank.mutation(mutation(6.)).unwrap();
        assert_eq!(bank.events().len(), 0);
        assert_eq!(bank.mutations().len(), 1);
    }
    #[test]
    fn source_contact_bank_prepays_full_room_and_preserves_every_extreme() {
        const ROOM: usize = 20_480;
        let old =
            2 * size_of::<Vec<Event>>() + ROOM * (48 + size_of::<SourceMutation>());
        let new = size_of::<Bank>() + Bank::payload_bytes(ROOM).unwrap();
        assert!(new < old);
        // Actual Ujezd25 graph census:1873 walk edges,9992 endpoint links,
        // 2052 tile occurrences. Existing typed snapshot/side/sampler rooms
        // must fit the recovered space; retained older caches stay cap-guarded.
        type Edge = std::sync::Arc<sop_core::network::WalkEdge>;
        type Adjacent = Vec<(Edge, bool)>;
        let cursor = 1873 * (size_of::<Edge>() + 2 * size_of::<Adjacent>())
            + 9992 * size_of::<(Edge, bool)>();
        let candidates = (2 * 2052 + 352) * size_of::<Edge>() + 512;
        let sampler = 2052 * (size_of::<Edge>() + size_of::<f64>())
            + size_of::<sop_core::crowd::population::Sampler>()
            + size_of::<sop_core::crowd::population::Pass>()
            + 96;
        let nearby = 2 * sop_world::streaming::NearbyTiles::retained_bytes_bound(25).unwrap();
        let sides = 256 + 4096 * 24;
        assert!(1255 + (old - new) > cursor + candidates + sampler + nearby + sides);
        eprintln!(
            "Source pending frontier cursor={cursor},candidates={candidates},sampler={sampler},nearby={nearby},side={sides},available={}",
            1255 + old - new
        );
        let budget = sop_core::network::GraphBudget::new(sop_core::network::GraphLimits {
            bytes: new,
            ..Default::default()
        });
        let loan = budget.reserve_memory(new).unwrap();
        let mut bank = Bank::new(ROOM).unwrap();
        assert_eq!(size_of::<Bank>() + bank.allocated_payload_bytes(), new);
        for i in 0..ROOM {
            bank.event(Event::Shake { amount: i as f64 }).unwrap();
        }
        assert_eq!(bank.events().len(), ROOM);
        assert!(bank.mutations().is_empty());
        assert!(bank.mutation(mutation(1.)).is_err());
        bank.clear();
        for i in 0..ROOM {
            bank.mutation(mutation(i as f64)).unwrap();
        }
        assert_eq!(bank.mutations().len(), ROOM);
        assert!(bank.events().is_empty());
        assert!(bank.event(Event::Shake { amount: 1. }).is_err());
        bank.clear();
        for i in 0..ROOM {
            if i % 2 == 0 {
                bank.event(Event::Shake { amount: i as f64 }).unwrap();
            } else {
                bank.mutation(mutation(i as f64)).unwrap();
            }
        }
        assert_eq!(
            (
                bank.events().iter().count(),
                bank.mutations().iter().count()
            ),
            (ROOM / 2, ROOM / 2)
        );
        assert_eq!(budget.usage().bytes, new);
        drop(bank);
        drop(loan);
        assert_eq!(budget.usage().bytes, 0);
        eprintln!(
            "contact room={ROOM},event={},mutation={},record={},old={old},new={new},saving={},two_city_saving={}",
            size_of::<Event>(),
            size_of::<SourceMutation>(),
            size_of::<Record>(),
            old - new,
            2 * (old - new)
        );
    }
}
