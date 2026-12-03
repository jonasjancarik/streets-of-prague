//! One bounded Source tram-cell pool. Bucket order follows Source push and
//! swap-last/pop; storage grows with actual cells, never cells squared.
use super::{Cell, TramId};
use crate::network::NetworkError;
use std::mem::size_of;
const NONE: usize = usize::MAX;
const EMPTY: i64 = i64::MIN;
const DELETED: i64 = i64::MIN + 1;
#[derive(Clone, Copy)]
struct Index {
    key: i64,
    bucket: usize,
}
#[derive(Clone, Copy)]
struct Bucket {
    key: i64,
    head: usize,
    tail: usize,
    len: usize,
}
#[derive(Clone, Copy)]
struct Node {
    cell: Cell,
    previous: usize,
    next: usize,
    bucket: usize,
    live: bool,
}
pub(super) struct Pool {
    nodes: Vec<Node>,
    buckets: Vec<Bucket>,
    index: Vec<Index>,
    free_nodes: Vec<usize>,
    free_buckets: Vec<usize>,
    capacity: usize,
}
impl Pool {
    pub fn bytes_for(capacity: usize) -> Result<usize, NetworkError> {
        let table = capacity
            .checked_mul(2)
            .and_then(usize::checked_next_power_of_two)
            .ok_or(NetworkError::Limit("tram spatial capacity"))?;
        capacity
            .checked_mul(size_of::<Node>() + size_of::<Bucket>() + 2 * size_of::<usize>())
            .and_then(|n| n.checked_add(table * size_of::<Index>()))
            .ok_or(NetworkError::Limit("tram spatial bytes"))
    }
    pub fn new(capacity: usize) -> Result<Self, NetworkError> {
        if capacity == 0 {
            return Err(NetworkError::Limit("tram spatial cells"));
        }
        Self::bytes_for(capacity)?;
        Ok(Self {
            nodes: Vec::with_capacity(capacity),
            buckets: Vec::with_capacity(capacity),
            index: vec![
                Index {
                    key: EMPTY,
                    bucket: NONE
                };
                (capacity * 2).next_power_of_two()
            ],
            free_nodes: Vec::with_capacity(capacity),
            free_buckets: Vec::with_capacity(capacity),
            capacity,
        })
    }
    /// Graph-backed detached actors retain the SAME node and bucket indices.
    /// Only the lookup table is rehashed; query/member order never changes.
    pub fn expanded(&self, capacity: usize) -> Result<Self, NetworkError> {
        if capacity < self.capacity {
            return Err(NetworkError::Invalid("tram spatial shrink"));
        }
        let mut next = Self::new(capacity)?;
        next.nodes.extend_from_slice(&self.nodes);
        next.buckets.extend_from_slice(&self.buckets);
        next.free_nodes.extend_from_slice(&self.free_nodes);
        next.free_buckets.extend_from_slice(&self.free_buckets);
        for old in self.index.iter().filter(|v| v.key > DELETED) {
            let (i, found) = next.slot(old.key)?;
            if found {
                return Err(NetworkError::Invalid("tram repeated spatial bucket"));
            }
            next.index[i] = *old;
        }
        Ok(next)
    }
    pub fn retained_bytes(&self) -> usize {
        self.nodes.capacity() * size_of::<Node>()
            + self.buckets.capacity() * size_of::<Bucket>()
            + self.index.capacity() * size_of::<Index>()
            + (self.free_nodes.capacity() + self.free_buckets.capacity()) * size_of::<usize>()
    }
    fn slot(&self, key: i64) -> Result<(usize, bool), NetworkError> {
        if key <= DELETED {
            return Err(NetworkError::Invalid("tram actual spatial key"));
        }
        let mask = self.index.len() - 1;
        let start = ((key as u64).wrapping_mul(11400714819323198485) >> 32) as usize & mask;
        let mut deleted = None;
        for n in 0..self.index.len() {
            let i = (start + n) & mask;
            let e = self.index[i];
            if e.key == key {
                return Ok((i, true));
            }
            if e.key == DELETED && deleted.is_none() {
                deleted = Some(i)
            }
            if e.key == EMPTY {
                return Ok((deleted.unwrap_or(i), false));
            }
        }
        deleted
            .map(|i| (i, false))
            .ok_or(NetworkError::Limit("tram spatial index"))
    }
    fn bucket(&mut self, key: i64) -> Result<usize, NetworkError> {
        let (i, found) = self.slot(key)?;
        if found {
            return Ok(self.index[i].bucket);
        }
        let value = Bucket {
            key,
            head: NONE,
            tail: NONE,
            len: 0,
        };
        let b = if let Some(b) = self.free_buckets.pop() {
            self.buckets[b] = value;
            b
        } else {
            if self.buckets.len() == self.capacity {
                return Err(NetworkError::Limit("tram actual buckets"));
            }
            let b = self.buckets.len();
            self.buckets.push(value);
            b
        };
        self.index[i] = Index { key, bucket: b };
        Ok(b)
    }
    pub fn matches(&self, n: usize, key: i64) -> bool {
        self.nodes
            .get(n)
            .is_some_and(|n| n.live && self.buckets[n.bucket].key == key)
    }
    pub fn update(&mut self, n: usize, cell: Cell) -> Result<(), NetworkError> {
        let node = self
            .nodes
            .get_mut(n)
            .filter(|n| n.live && n.cell.actor == cell.actor && n.cell.part == cell.part)
            .ok_or(NetworkError::Invalid("tram spatial actual owner"))?;
        node.cell = cell;
        Ok(())
    }
    pub fn push(&mut self, key: i64, cell: Cell) -> Result<usize, NetworkError> {
        if self.nodes.len() - self.free_nodes.len() == self.capacity {
            return Err(NetworkError::Limit("tram actual spatial entries"));
        }
        let b = self.bucket(key)?;
        let previous = self.buckets[b].tail;
        let value = Node {
            cell,
            previous,
            next: NONE,
            bucket: b,
            live: true,
        };
        let n = if let Some(n) = self.free_nodes.pop() {
            self.nodes[n] = value;
            n
        } else {
            let n = self.nodes.len();
            self.nodes.push(value);
            n
        };
        if previous == NONE {
            self.buckets[b].head = n
        } else {
            self.nodes[previous].next = n
        }
        self.buckets[b].tail = n;
        self.buckets[b].len += 1;
        Ok(n)
    }
    /// Return the genuine last cell moved into the hole, so its same actor/part
    /// updates its private index. This is Source bucket[i]=bucket[last]; pop().
    pub fn remove(
        &mut self,
        n: usize,
        actor: TramId,
        part: u8,
    ) -> Result<Option<(Cell, usize)>, NetworkError> {
        let value = *self
            .nodes
            .get(n)
            .filter(|n| n.live && n.cell.actor == actor && n.cell.part == part)
            .ok_or(NetworkError::Invalid("tram spatial removal owner"))?;
        let b = value.bucket;
        let tail = self.buckets[b].tail;
        let moved = if n != tail {
            let c = self.nodes[tail].cell;
            self.nodes[n].cell = c;
            Some((c, n))
        } else {
            None
        };
        let before = self.nodes[tail].previous;
        if before == NONE {
            self.buckets[b].head = NONE
        } else {
            self.nodes[before].next = NONE
        }
        self.buckets[b].tail = before;
        self.buckets[b].len -= 1;
        self.nodes[tail].live = false;
        self.free_nodes.push(tail);
        if self.buckets[b].len == 0 {
            let (i, found) = self.slot(self.buckets[b].key)?;
            if !found {
                return Err(NetworkError::Invalid("tram spatial bucket owner"));
            }
            self.index[i] = Index {
                key: DELETED,
                bucket: NONE,
            };
            self.free_buckets.push(b);
        }
        Ok(moved)
    }
    pub fn cells(&self, key: i64) -> Cells<'_> {
        let node = self
            .slot(key)
            .ok()
            .filter(|(_, yes)| *yes)
            .map_or(NONE, |(i, _)| self.buckets[self.index[i].bucket].head);
        Cells { pool: self, node }
    }
}
pub(super) struct Cells<'a> {
    pool: &'a Pool,
    node: usize,
}
impl<'a> Iterator for Cells<'a> {
    type Item = &'a Cell;
    fn next(&mut self) -> Option<Self::Item> {
        if self.node == NONE {
            return None;
        }
        let n = &self.pool.nodes[self.node];
        self.node = n.next;
        Some(&n.cell)
    }
}
