//! Format at the Source event, before a later return or fee can replace it.
use crate::native_banner::TicketNotice;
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
impl TicketNotice {
    pub(crate) fn bike_events(
        &mut self,
        owner: &NativeSharedBikes,
        lang: Lang,
    ) -> Result<(), Error> {
        self.bike_receipts(owner, owner.events(), lang)
    }

    pub(crate) fn bike_receipts(
        &mut self,
        owner: &NativeSharedBikes,
        events: &[Event],
        lang: Lang,
    ) -> Result<(), Error> {
        for event in events {
            let notice = match *event {
                Event::Returned { done, .. } => Notice::Returned(done),
                Event::Fee { done, taken, .. } => Notice::Fee { done, taken },
                _ => continue,
            };
            self.bike_message(notice, Some(owner), lang)?;
        }
        Ok(())
    }

    pub(crate) fn unaffordable(&mut self, price: f64, lang: Lang) -> Result<(), Error> {
        if !price.is_finite() || price < 0. {
            return Err(Error::Invalid);
        }
        self.bike_message(Notice::Unaffordable(price), None, lang)
    }

    fn bike_message(
        &mut self,
        notice: Notice,
        owner: Option<&NativeSharedBikes>,
        lang: Lang,
    ) -> Result<(), Error> {
        let cs = lang == Lang::Cs;
        match notice {
            Notice::Unaffordable(price) => {
                self.show("");
                if cs {
                    write!(
                        self.text,
                        "Nemáš dost peněz na kolo ({})",
                        sop_core::money::kc(price, cs)
                    )
                    .unwrap()
                } else {
                    write!(
                        self.text,
                        "Not enough money for a bike ({})",
                        sop_core::money::kc(price, cs)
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
                self.show("");
                if let Notice::Fee { taken, .. } = notice {
                    self.style = sop_render::car_environment::frame::titles::Banner::Alert;
                    self.left = 3.5;
                    if cs {
                        write!(
                            self.text,
                            "Kolo {name} zůstalo mimo stanici: poplatek {}",
                            sop_core::money::kc(taken, cs)
                        )
                        .unwrap()
                    } else {
                        write!(
                            self.text,
                            "You left the {name} bike outside a station: fee {}",
                            sop_core::money::kc(taken, cs)
                        )
                        .unwrap()
                    }
                } else {
                    let minutes = Number(sop_core::money::js_round(rental.seconds / 60.).max(1.));
                    let paid = sop_core::money::kc(rental.paid, cs);
                    if cs {
                        write!(self.text, "{name}: vráceno po {minutes} min, celkem {paid}")
                            .unwrap()
                    } else {
                        write!(
                            self.text,
                            "{name}: returned after {minutes} min, {paid} in all"
                        )
                        .unwrap()
                    }
                }
            }
        }
        Ok(())
    }
}
