//! Source main.ts bike notices/cs.ts text; display only. Expiry reads Game.elapsed
//! (2.6s ordinary/3.5s alert), never a second billing/population clock.
use crate::native_shared_bikes::{Event, NativeSharedBikes};
use sop_app::persistence::preferences::Lang;
use std::fmt::{self, Write};
#[derive(Clone, Copy, Debug)]
enum Notice {
    Returned(usize),
    Fee { done: usize, taken: f64 },
    Unaffordable(f64),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    MissingRecord,
}
pub struct State {
    notice: Option<Notice>,
    since: f64,
    lang: Option<Lang>,
    line: String,
}
impl Default for State {
    fn default() -> Self {
        Self {
            notice: None,
            since: 0.,
            lang: None,
            line: String::with_capacity(256),
        }
    }
}
struct Name<'a>(&'a str);
impl fmt::Display for Name<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for ch in self.0.chars().take(16) {
            f.write_char(if ch.is_control() { ' ' } else { ch })?
        }
        Ok(())
    }
}
struct Number(f64);
impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.0.is_finite() {
            f.write_str("--")
        } else if self.0.abs() >= 1e12 {
            write!(f, "{:.1e}", self.0)
        } else {
            write!(f, "{:.0}", self.0)
        }
    }
}
impl State {
    pub fn reset(&mut self) {
        self.notice = None;
        self.lang = None;
        self.line.clear();
    }
    /// Consume only immediately after the actual source mutation, not per draw.
    pub fn observe(&mut self, events: &[Event], elapsed: f64) -> Result<(), Error> {
        if !elapsed.is_finite() || elapsed < 0. {
            return Err(Error::Invalid);
        }
        for event in events {
            let notice = match *event {
                Event::Returned { done, .. } => Some(Notice::Returned(done)),
                Event::Fee { done, taken, .. } => Some(Notice::Fee { done, taken }),
                _ => None,
            };
            if let Some(notice) = notice {
                self.notice = Some(notice);
                self.since = elapsed;
                self.lang = None
            }
        }
        Ok(())
    }
    pub fn unaffordable(&mut self, price: f64, elapsed: f64) -> Result<(), Error> {
        if !price.is_finite() || price < 0. || !elapsed.is_finite() || elapsed < 0. {
            return Err(Error::Invalid);
        }
        self.notice = Some(Notice::Unaffordable(price));
        self.since = elapsed;
        self.lang = None;
        Ok(())
    }
    pub fn line<'a>(
        &'a mut self,
        owner: Option<&NativeSharedBikes>,
        lang: Lang,
        elapsed: f64,
    ) -> Result<Option<&'a str>, Error> {
        let Some(notice) = self.notice else {
            return Ok(None);
        };
        if !elapsed.is_finite() {
            return Err(Error::Invalid);
        }
        if elapsed < self.since
            || elapsed - self.since
                > if matches!(notice, Notice::Fee { .. }) {
                    3.5
                } else {
                    2.6
                }
        {
            self.reset();
            return Ok(None);
        }
        if self.lang != Some(lang) {
            let cs = lang == Lang::Cs;
            self.line.clear();
            match notice {
                Notice::Unaffordable(price) => {
                    if cs {
                        write!(self.line, "Nemáš dost peněz na kolo ({})", sop_core::money::kc(price,cs))
                            .unwrap()
                    } else {
                        write!(
                            self.line,
                            "Not enough money for a bike ({})",
                            sop_core::money::kc(price,cs)
                        )
                        .unwrap()
                    }
                }
                Notice::Returned(done) | Notice::Fee { done, .. } => {
                    let owner = owner.ok_or(Error::MissingRecord)?;
                    let rental = owner
                        .rentals()
                        .done()
                        .get(done)
                        .ok_or(Error::MissingRecord)?;
                    let name = Name(
                        &owner
                            .catalogue()
                            .systems()
                            .get(rental.system)
                            .ok_or(Error::MissingRecord)?
                            .name,
                    );
                    if let Notice::Fee { taken, .. } = notice {
                        if cs {
                            write!(
                                self.line,
                                "Kolo {name} zůstalo mimo stanici: poplatek {}",
                                sop_core::money::kc(taken,cs)
                            )
                            .unwrap()
                        } else {
                            write!(
                                self.line,
                                "You left the {name} bike outside a station: fee {}",
                                sop_core::money::kc(taken,cs)
                            )
                            .unwrap()
                        }
                    } else {
                        let minutes =
                            Number(sop_core::money::js_round(rental.seconds / 60.).max(1.));
                        let paid = sop_core::money::kc(rental.paid,cs);
                        if cs {
                            write!(
                                self.line,
                                "{name}: vráceno po {minutes} min, celkem {paid}"
                            )
                            .unwrap()
                        } else {
                            write!(
                                self.line,
                                "{name}: returned after {minutes} min, {paid} in all"
                            )
                            .unwrap()
                        }
                    }
                }
            }
            self.lang = Some(lang);
        }
        Ok(Some(&self.line))
    }
}
