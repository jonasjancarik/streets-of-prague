//! One set of standing sections per installed World. No duplicated collision grid.
use super::{Fall, Kind, Section};
use anyhow::{Result, ensure};
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

pub struct Standing {
    pub(super) sections: Vec<Section>,
    down: Vec<AtomicU16>,
    count: AtomicUsize,
}

impl Standing {
    pub(super) fn new(sections: Vec<Section>) -> Result<Self> {
        let mut down = Vec::new();
        down.try_reserve_exact(sections.len())?;
        down.resize_with(sections.len(), AtomicU16::default);
        Ok(Self {
            sections,
            down,
            count: AtomicUsize::default(),
        })
    }
    pub(crate) fn bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.sections.capacity() * size_of::<Section>()
            + self.down.capacity() * size_of::<AtomicU16>()
    }
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }
    pub fn count(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }
    pub fn fall(&self, ordinal: usize) -> Option<Fall> {
        self.since(ordinal, 0)
    }
    pub fn since(&self, ordinal: usize, applied: usize) -> Option<Fall> {
        let value = self.down.get(ordinal)?.load(Ordering::Acquire);
        if usize::from(value >> 2) <= applied {
            return None;
        }
        match value & 3 {
            1 => Some(Fall::Positive),
            2 => Some(Fall::Negative),
            _ => None,
        }
    }
    /// Single physics publisher after the corresponding standing shape was replaced.
    /// An already fallen section retains the direction of its first hit.
    pub fn publish(&self, ordinal: usize, side: Fall) -> Result<bool> {
        ensure!(ordinal < self.sections.len(), "fence section absent");
        const _: () = assert!(super::MAX_SECTIONS < 16384);
        let serial = ((self.count() + 1) as u16) << 2;
        if self.down[ordinal]
            .compare_exchange(
                0,
                serial | if side == Fall::Positive { 1 } else { 2 },
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return Ok(false);
        }
        self.count.fetch_add(1, Ordering::Release);
        Ok(true)
    }
    pub fn blocks(&self, x: f64, y: f64, r: f64, up: f64) -> bool {
        self.blocks_at(x,y,r,up,None)
    }
    pub fn blocks_at(&self,x:f64,y:f64,r:f64,up:f64,ground:Option<f64>)->bool {
        self.sections
            .iter()
            .enumerate()
            .any(|(i, s)| s.blocks_at(x, y, r, up, ground) && self.fall(i).is_none())
    }
}
impl Section {
    pub fn blocks(&self, x: f64, y: f64, r: f64, up: f64) -> bool {
        self.blocks_at(x,y,r,up,None)
    }
    pub fn blocks_at(&self,x:f64,y:f64,r:f64,up:f64,ground:Option<f64>)->bool {
        if ground.is_some_and(|g|(g-f64::from(self.ground)).abs()>2.5) {return false;}
        let hedge = self.kind == Kind::Hedge as u32;
        if !hedge && up + 0.6 >= f64::from(self.height) {
            return false;
        }
        let reach = r + if hedge { 0.4 } else { 0. };
        let [a, b, c, d] = self.endpoints.map(f64::from);
        if x + reach < a.min(c)
            || x - reach > a.max(c)
            || y + reach < b.min(d)
            || y - reach > b.max(d)
        {
            return false;
        }
        let (dx, dy) = (c - a, d - b);
        let den = dx * dx + dy * dy;
        let t = (((x - a) * dx + (y - b) * dy) / if den == 0. { 1. } else { den }).clamp(0., 1.);
        (a + dx * t - x).hypot(b + dy * t - y) < reach
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_impacted_section_opens_and_direction_is_stable() {
        let state = Standing::new(
            [0., 2.]
                .map(|x| Section {
                    endpoints: [x, 0., x + 2., 0.],
                    ground: 0.,
                    height: 1.,
                    first: 0,
                    kind: Kind::Fence as u32,
                })
                .to_vec(),
        )
        .unwrap();
        assert!(state.blocks(1., 0., 0.15, 0.));
        assert!(!state.blocks(1., 0., 0.15, 0.4));
        assert!(state.publish(0, Fall::Negative).unwrap());
        assert!(!state.publish(0, Fall::Positive).unwrap());
        assert!(state.publish(2, Fall::Positive).is_err());
        assert_eq!(state.count(), 1);
        assert_eq!(state.since(0, 1), None);
        assert_eq!(state.since(0, 0), Some(Fall::Negative));
        assert_eq!(state.fall(0), Some(Fall::Negative));
        assert!(!state.blocks(1., 0., 0.15, 0.));
        assert!(state.blocks(2., 0., 0.15, 0.));
    }
}
