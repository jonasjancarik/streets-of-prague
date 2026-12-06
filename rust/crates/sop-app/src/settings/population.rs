//! Exact Source population chips plus bounded ordinary numeric Other input.
use super::*;
use crate::persistence::graphics::{POPULATION_CHIPS, PopulationEdit, PopulationKind};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Population {
    pub crowd_bits: Option<u64>,
    pub traffic_bits: Option<u64>,
    pub room: u8,
    pub crowd_fixed: bool,
}
impl Default for Population {
    fn default() -> Self {
        Self {
            crowd_bits: Some(1_f64.to_bits()),
            traffic_bits: Some(1_f64.to_bits()),
            room: 2,
            crowd_fixed: false,
        }
    }
}
impl Population {
    pub fn restart_needed(self) -> bool {
        self.crowd_bits
            .is_some_and(|b| f64::from_bits(b) > f64::from(self.room))
    }
    fn factor(self, row: Row) -> f64 {
        f64::from_bits(
            match row {
                Row::CrowdDensity => self.crowd_bits,
                _ => self.traffic_bits,
            }
            .unwrap_or(1_f64.to_bits()),
        )
    }
}
pub(super) fn factor_label(bits: Option<u64>) -> &'static str {
    let Some(n) = bits.map(f64::from_bits) else {
        return "Custom (kept)";
    };
    match POPULATION_CHIPS
        .iter()
        .position(|v| f64::from(*v) / 100. == n)
    {
        Some(0) => "A quarter",
        Some(1) => "Half",
        Some(2) => "Three quarters",
        Some(3) => "As usual",
        Some(4) => "1.5× (demanding)",
        Some(5) => "Double (demanding)",
        _ => "Other…",
    }
}
#[derive(Clone, Copy)]
pub(super) struct FactorEntry {
    row: Row,
    bytes: [u8; 32],
    len: u8,
    fresh: bool,
}
impl std::fmt::Write for FactorEntry {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = usize::from(self.len) + s.len();
        if end > self.bytes.len() || !s.is_ascii() {
            return Err(std::fmt::Error);
        }
        self.bytes[usize::from(self.len)..end].copy_from_slice(s.as_bytes());
        self.len = end as u8;
        Ok(())
    }
}
impl FactorEntry {
    fn new(row: Row, n: f64) -> Self {
        let mut out = Self {
            row,
            bytes: [0; 32],
            len: 0,
            fresh: true,
        };
        let _ = write!(out, "{:.1}", n.clamp(0., 10.));
        out
    }
    pub(super) fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).expect("ASCII numeric field")
    }
    fn hundredths(&self) -> u16 {
        let n = self.text().parse::<f64>().unwrap_or(0.);
        let n = if n.is_nan() { 0. } else { n.clamp(0., 10.) };
        (n * 10.).round() as u16 * 10
    }
    fn edit(&self) -> PopulationEdit {
        PopulationEdit {
            kind: if self.row == Row::CrowdDensity {
                PopulationKind::Crowd
            } else {
                PopulationKind::Traffic
            },
            hundredths: self.hundredths(),
        }
    }
}
pub const CPU_BYTES: usize =
    2 * std::mem::size_of::<Option<FactorEntry>>() + 3 * std::mem::size_of::<Population>();
impl Panel {
    pub fn population_entry_active(&self) -> bool {
        self.open && self.factor_entry.is_some()
    }
    /// Real text events only; fixed storage and no allocation during editing.
    pub fn population_text(&mut self, text: &str) -> bool {
        let Some(entry) = self.factor_entry.as_mut().filter(|_| self.open) else {
            return false;
        };
        if !text
            .bytes()
            .all(|b| b.is_ascii_digit() || b".,+-eE".contains(&b))
        {
            return true;
        }
        if entry.fresh {
            entry.len = 0;
            entry.fresh = false;
        }
        if usize::from(entry.len) + text.len() <= entry.bytes.len() {
            for b in text.bytes() {
                let at = usize::from(entry.len);
                entry.bytes[at] = if b == b',' { b'.' } else { b };
                entry.len += 1;
            }
            self.cache = None;
        }
        true
    }
    pub fn population_backspace(&mut self) -> bool {
        let Some(e) = self.factor_entry.as_mut().filter(|_| self.open) else {
            return false;
        };
        if e.fresh {
            e.len = 0;
            e.fresh = false;
        } else {
            e.len = e.len.saturating_sub(1);
        }
        self.cache = None;
        true
    }
    pub(super) fn factor_input(&mut self, key: Key, s: Snapshot) -> Action {
        let entry = self.factor_entry.as_ref().expect("active factor input");
        if !editable(entry.row, s) {
            self.factor_entry = None;
            self.cache = None;
            return Action::Consumed;
        }
        if key == Key::Activate {
            let edit = entry.edit();
            self.factor_entry = None;
            self.cache = None;
            return Action::Edit(Edit::Population(edit));
        }
        let delta = if matches!(key, Key::Up | Key::Right) {
            10_i16
        } else {
            -10
        };
        let row = entry.row;
        let n = (entry.hundredths() as i16 + delta).clamp(0, 1000);
        let mut next = FactorEntry::new(row, f64::from(n) / 100.);
        next.fresh = false;
        self.factor_entry = Some(next);
        self.cache = None;
        Action::Consumed
    }
    pub(super) fn population_chip(&mut self, row: Row, step: i8, s: Snapshot) -> Action {
        let n = s.graphics.population.factor(row);
        let at = POPULATION_CHIPS
            .iter()
            .position(|v| f64::from(*v) / 100. == n)
            .unwrap_or(6);
        let next = if at == 6 && step >= 0 {
            6
        } else {
            chip(at, 7, step).unwrap_or(at)
        };
        if next == 6 {
            self.factor_entry = Some(FactorEntry::new(row, n));
            self.cache = None;
            Action::Consumed
        } else if at == next {
            Action::Consumed
        } else {
            Action::Edit(Edit::Population(PopulationEdit {
                kind: if row == Row::CrowdDensity {
                    PopulationKind::Crowd
                } else {
                    PopulationKind::Traffic
                },
                hundredths: POPULATION_CHIPS[next],
            }))
        }
    }
}
