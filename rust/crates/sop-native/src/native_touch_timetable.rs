//! Source board.ts. A compact board still uses the six real live slots
//! and the same deduplicated schedule. It never advances the waiting clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    epoch: u32,
    tram: bool,
    name: [u8; 32],
}
impl Stop {
    pub fn current(app: &crate::App) -> Option<Self> {
        app.tram_service
            .owner
            .as_ref()
            .and_then(|o| o.board.selected())
            .map(|(_, h)| Self::new(app.scene_epoch, true, &h.name))
            .or_else(|| {
                let sign = app.bus_service.owner.as_ref()?.board.selected?;
                let stop = app.departures.prepared.as_ref()?.stops.stops.get(sign)?;
                Some(Self::new(app.scene_epoch, false, &stop.name))
            })
    }
    pub fn new(epoch: u32, tram: bool, name: &str) -> Self {
        Self {
            epoch,
            tram,
            name: sop_world::asset_hash::sha256(name.as_bytes()),
        }
    }
}
#[derive(Default)]
pub struct State {
    stop: Option<Stop>,
    expanded: bool,
    revision: u64,
}
impl State {
    pub fn live(&self, stop: Option<Stop>) -> bool {
        self.stop.is_some() && self.stop == stop
    }
    pub fn select(&mut self, stop: Option<Stop>, touch: bool) -> Option<Display> {
        if self.stop != stop {
            self.stop = stop;
            self.expanded = false;
            self.revision = self.revision.wrapping_add(1);
        }
        (touch && stop.is_some()).then_some(Display {
            expanded: self.expanded,
            revision: self.revision,
        })
    }
    pub fn toggle(&mut self, revision: u64) -> bool {
        if self.stop.is_none() || self.revision != revision {
            return false;
        }
        self.expanded = !self.expanded;
        self.revision = self.revision.wrapping_add(1);
        true
    }
}
#[derive(Clone, Copy)]
pub struct Display {
    pub expanded: bool,
    revision: u64,
}
fn label(cs: bool, expanded: bool) -> &'static str {
    match (cs, expanded) {
        (true, true) => "- JÍZDNÍ ŘÁD",
        (true, false) => "+ JÍZDNÍ ŘÁD",
        (false, true) => "- TIMETABLE",
        (false, false) => "+ TIMETABLE",
    }
}
impl Display {
    pub fn apply(self, rows: &mut [String], cs: bool, mine: Option<usize>) -> usize {
        rows[0].insert_str(0, "   ");
        rows[0].insert_str(0, label(cs, self.expanded));
        if self.expanded {
            return rows.len();
        }
        // Priority is first on this side, then the earliest scheduled
        // departure at this stop, then the first other-platform row.
        if let Some(i) = mine {
            rows.swap(3, 3 + i);
        }
        4
    }
    pub fn published(
        self,
        renderer: &sop_render::Renderer,
        rows: &[String],
        cs: bool,
    ) -> Option<Button> {
        let lines = renderer.hud_lines()?;
        let text = label(cs, self.expanded);
        if !rows.first()?.starts_with(text) || !lines.ends_with(rows) {
            return None;
        }
        Some(Button {
            layout: renderer.hud_layout()?.revision,
            row: (lines.len() - rows.len()).try_into().ok()?,
            columns: text.chars().count().try_into().ok()?,
            revision: self.revision,
        })
    }
}
#[derive(Clone, Copy)]
pub struct Button {
    layout: u64,
    row: u8,
    columns: u8,
    revision: u64,
}
impl Button {
    pub fn hit(self, layout: u64, row: usize, col: usize, width: u32, height: u32) -> Option<u64> {
        (self.layout == layout
            && usize::from(self.row) == row
            && col < usize::from(self.columns)
            && width >= 16 + 12 * u32::from(self.columns)
            && height >= 32 + 20 * row as u32)
            .then_some(self.revision)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touch_summary_and_expanded_list_share_stop_but_never_a_stale_release() {
        for cs in [false, true] {
            let mut board = State::default();
            let a = Some(Stop::new(1, true, "Národní divadlo"));
            let mut rows: [String; 12] = std::array::from_fn(|_| String::with_capacity(256));
            rows[0].push_str("TRAM 9");
            rows[3].push_str("other");
            rows[4].push_str("mine");
            let d = board.select(a, true).unwrap();
            assert_eq!(d.apply(&mut rows, cs, Some(1)), 4);
            assert_eq!(rows[3], "mine");
            assert!(rows[0].starts_with("+ "));
            assert!(board.toggle(d.revision));
            assert!(!board.toggle(d.revision));
            assert!(board.select(a, false).is_none());
            rows[0].clear();
            let full = board.select(a, true).unwrap();
            assert_eq!(full.apply(&mut rows, cs, None), 12);
            assert!(rows[0].starts_with("- "));
            let bus = Some(Stop::new(1, false, "Národní divadlo"));
            assert!(!board.select(bus, true).unwrap().expanded);
            assert!(!board.toggle(full.revision));
            let stale = board.select(bus, true).unwrap();
            assert!(board.select(None, true).is_none());
            assert!(!board.toggle(stale.revision));
            assert!(!board.select(bus, true).unwrap().expanded);
        }
    }
    #[test]
    fn only_a_current_fully_drawn_toggle_is_clickable() {
        let b = Button {
            layout: 7,
            row: 1,
            columns: 11,
            revision: 8,
        };
        assert_eq!(b.hit(7, 1, 10, 960, 640), Some(8));
        for (l, r, c, w, h) in [
            (6, 1, 1, 960, 640),
            (7, 2, 1, 960, 640),
            (7, 1, 11, 960, 640),
            (7, 1, 0, 100, 640),
            (7, 1, 0, 960, 42),
        ] {
            assert_eq!(b.hit(l, r, c, w, h), None);
        }
    }
}
