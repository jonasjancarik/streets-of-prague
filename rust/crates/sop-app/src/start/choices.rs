//! Direct Source choices on the retained start card. A single expanded row
//! owns up to three extra lines. Keep button ids outside both roster ranges.
use super::*;

const BASE: usize = 32;
const _: () = assert!(ITEM_ROW + MAX_ITEMS + 3 <= ROWS - 2 && character::COUNT + 1 < BASE);
impl Screen {
    fn chip_live(&self) -> Option<Kind> {
        self.report
            .filter(|(day, _)| *day == self.day)
            .map(|(_, kind)| kind)
    }
    fn grid(&self, item: Item) -> (usize, usize) {
        match item {
            Item::Direction => (2,2),
            Item::Departure => (line9::TIMES.len(),3),
            Item::Place => (self.place_chips().1, 1),
            Item::Character => (2, 1),
            Item::View => (VIEWS.len(), 2),
            Item::Season => (SEASONS.len(), 2),
            Item::Time => (TIMES.len(), 2),
            Item::Weather => (KINDS.len() + usize::from(self.chip_live().is_some()), 3),
            Item::Graphics => (crate::settings::AUTO_CHOICES.len(), 3),
            _ => (0, 1),
        }
    }
    fn expanded_grid(&self) -> Option<(Item, usize, usize, usize)> {
        let item = self.expanded?;
        let (items, n) = self.items_visible();
        let top = ITEM_ROW + items[..n].iter().position(|v| *v == item)? + 1;
        let (count, cols) = self.grid(item);
        Some((item, top, count, cols))
    }
    pub(super) fn choice_row(&self, row: usize) -> Option<usize> {
        let mut i = row.checked_sub(ITEM_ROW)?;
        if let Some((_, top, count, cols)) = self.expanded_grid()
            && row >= top
        {
            let len = count.div_ceil(cols);
            if row - top < len {
                return None;
            }
            i -= len;
        }
        (i < self.items_visible().1).then_some(i)
    }
    pub fn choice_rows(&self) -> Option<std::ops::Range<usize>> {
        let (_,top,count,cols)=self.expanded_grid()?;
        (self.open && self.cache.is_some_and(|k|k.revision==self.state)).then_some(top..top+count.div_ceil(cols))
    }
    pub fn pointer_chip(&self, row: usize, col: usize) -> Option<usize> {
        let (_, top, count, cols) = self.expanded_grid()?;
        if !self.open
            || self.graphics_pending()
            || self.cache.is_none_or(|k| k.revision != self.state)
            || col >= self.lines.get(row)?.chars().count()
            || col >= WIDTH
        {
            return None;
        }
        let i = row.checked_sub(top)? * cols + col / (WIDTH / cols);
        (i < count).then_some(BASE + i)
    }
    pub(super) fn chip_identity(&self, id: usize) -> Option<u64> {
        let (_, _, count, _) = self.expanded_grid()?;
        (id.checked_sub(BASE)? < count).then_some(self.state.rotate_left(8) ^ id as u64)
    }
    /// Called only on a matched press/release. Recheck the weather before
    /// indexing so a midnight change cannot turn Live into another kind.
    pub fn pointer_choice(&mut self, id: usize, today: f64) -> Option<Action> {
        if !self.open
            || self.phase != Phase::Choosing
            || self.graphics_pending()
            || self.picker.is_open()
        {
            return None;
        }
        if self.beta_note().is_some(){
            if self.beta_id(id).is_none(){return Some(Action::Consumed)}
            self.beta_focus(id);
            return Some(self.input(Key::Activate,today));
        }
        if let Some(index) = id.checked_sub(BASE) {
            let (item, _, count, _) = self.expanded_grid()?;
            if !self.editable(item)
                || index >= count
                || self.cache.is_none_or(|k| k.revision != self.state)
            {
                return Some(Action::Consumed);
            }
            if item == Item::Weather && self.chip_live() != self.live_today(today) {
                self.report = None;
                self.expire_live(today);
                self.touch();
                return Some(Action::Consumed);
            }
            let (items, n) = self.items_visible();
            self.selected = items[..n].iter().position(|v| *v == item)? as u8;
            self.expanded = None;
            self.highlighted = None;
            self.touch();
            let step = if item == Item::Character && index == 0 {
                -1
            } else {
                0
            };
            return Some(self.choose(item, step, Some(index), today));
        }
        let (items, n) = self.items_visible();
        let item = *items[..n].get(id)?;
        if self.grid(item).0 == 0 || !self.editable(item) {
            return None;
        }
        self.selected = id as u8;
        self.highlighted = None;
        self.expanded = (self.expanded != Some(item)).then_some(item);
        self.touch();
        Some(Action::Consumed)
    }
    pub(super) fn write_choices(&self, item: Item, lines: &mut [String]) -> usize {
        let (count, cols) = self.grid(item);
        let width = WIDTH / cols;
        for i in 0..count {
            let (value, selected) = self.chip_label(item, i);
            let line = &mut lines[i / cols];
            let mut s = String::new();
            push_hud(&mut s, &value);
            line.push(if selected { '[' } else { ' ' });
            line.extend(s.chars().take(width - 2));
            line.push(if selected { ']' } else { ' ' });
            while line.chars().count() < (i % cols + 1) * width {
                line.push(' ');
            }
        }
        count.div_ceil(cols)
    }
    fn chip_label(&self, item: Item, i: usize) -> (String, bool) {
        let t = |s| text(self.lang, s).to_owned();
        match item {
            Item::Direction => {
                use sop_core::trams::line9::Direction::*;
                let dir = [ToSpojovaci,ToRepy][i];
                (dir.destination().into(), self.departure().unwrap().direction==dir)
            }
            Item::Departure => {
                let m=line9::TIMES[i];
                (line9::clock(m), self.departure().unwrap().minute==m)
            }
            Item::Place => {
                let place = self.place_chips().0[i];
                let label = match place {
                    Place::Link => t("Location from link"),
                    Place::Map => self.spot.clone().unwrap_or_else(|| t("Pick on the map")),
                    Place::Random => t("Random street"),
                    Place::Default => t("Default start"),
                };
                (label, self.place == place)
            }
            Item::Time => {
                let time = TIMES[i];
                let label = match time {
                    Time::Now => format!("{} {:02}:{:02}", t("Now"), self.now[0], self.now[1]),
                    Time::Morning => t("Morning"),
                    Time::Midday => t("Midday"),
                    Time::Evening => t("Evening"),
                    Time::Night => t("Night"),
                };
                (label, self.time == time)
            }
            Item::Season => (
                t(season_label(SEASONS[i])),
                season_of_day(self.day) == SEASONS[i],
            ),
            Item::Weather => {
                let live = self.chip_live().is_some();
                if live && i == 1 {
                    return (
                        if self.lang == Lang::Cs {
                            "Aktuálně"
                        } else {
                            "Live"
                        }
                        .into(),
                        self.using_live,
                    );
                }
                let kind = KINDS[i - usize::from(live && i > 1)];
                let (name, suffix) = Value::Weather(kind).text(self.now);
                (t(name) + &suffix, !self.using_live && kind == self.weather)
            }
            Item::View => (
                t(["From above", "First person", "Third person"][i]),
                self.view == VIEWS[i],
            ),
            Item::Character => {
                let label = if i == 0 {
                    t("Random")
                } else {
                    self.character
                        .map(|c| character::look(self.lang, c).to_owned())
                        .unwrap_or_else(|| t("Choose someone"))
                };
                (label, self.character.is_some() == (i == 1))
            }
            Item::Graphics => {
                let (current, tier) = self.graphics.unwrap();
                let p = crate::settings::AUTO_CHOICES[i];
                let label = if p == Preset::Auto {
                    "Auto"
                } else {
                    crate::settings::preset_label(p, tier)
                };
                (crate::settings::text(self.lang, label).into(), p == current)
            }
            _ => unreachable!("no choices for action buttons"),
        }
    }
}
