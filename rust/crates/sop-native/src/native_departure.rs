//! Live departure labels from board.ts. Scheduled departures have separate
//! timetable text and never pass through the live countdown.
use std::fmt::Write;

pub(crate) fn append(row: &mut String, cs: bool, here: bool, eta: f64) {
    if here {
        row.push_str(if cs { "TEĎ" } else { "NOW" });
    } else if eta < 45. {
        row.push_str(if cs { "PŘIJÍŽDÍ" } else { "ARRIVING" });
    } else {
        let minutes = sop_core::money::js_round(eta / 60.);
        write!(row, "{minutes:.0} MIN").expect("String write");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_platform_time_matches_source_at_arrival_and_minute_boundaries() {
        let mut row = String::with_capacity(64);
        let storage = row.as_ptr();
        for (here, eta, en, cs) in [
            (true, 0., "NOW", "TEĎ"),
            (true, 90., "NOW", "TEĎ"),
            (false, 0., "ARRIVING", "PŘIJÍŽDÍ"),
            (false, 44.999, "ARRIVING", "PŘIJÍŽDÍ"),
            (false, 45., "1 MIN", "1 MIN"),
            (false, 89.68060811835379, "1 MIN", "1 MIN"),
            (false, 90., "2 MIN", "2 MIN"),
            (false, 150., "3 MIN", "3 MIN"),
        ] {
            for (czech, expected) in [(true, cs), (false, en)] {
                row.clear();
                row.push_str("> 9 ");
                append(&mut row, czech, here, eta);
                assert_eq!(&row[4..], expected);
                assert_eq!(row.as_ptr(), storage);
            }
        }
    }
}
