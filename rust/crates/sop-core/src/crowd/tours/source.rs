//! Authored src/tours.ts content and policy, not the unrelated bus-tour job.
pub const STOPS: [(&str, f64, f64); 23] = [
    ("Orloj", 14.42070, 50.08686),
    ("Jan Hus", 14.42113, 50.08758),
    ("Týn", 14.42150, 50.08752),
    ("Malé náměstí", 14.41956, 50.08667),
    ("Estates Theatre", 14.42380, 50.08620),
    ("Powder Tower", 14.42735, 50.08718),
    ("Klementinum", 14.41640, 50.08628),
    ("Bethlehem Chapel", 14.41775, 50.08425),
    ("Old Town Bridge Tower", 14.41395, 50.08622),
    ("Charles Bridge, St John of Nepomuk", 14.41075, 50.08659),
    ("Malá Strana Bridge Tower", 14.40720, 50.08722),
    ("Lennon Wall", 14.40681, 50.08624),
    ("Kampa", 14.40850, 50.08640),
    ("Malostranské náměstí", 14.40380, 50.08816),
    ("Nerudova", 14.39900, 50.08840),
    ("Hradčanské náměstí", 14.39717, 50.08950),
    ("St Vitus", 14.40040, 50.09060),
    ("Golden Lane", 14.40383, 50.09185),
    ("Old-New Synagogue", 14.41858, 50.08990),
    ("Rudolfinum", 14.41600, 50.08975),
    ("National Theatre", 14.41400, 50.08090),
    ("Wenceslas", 14.42955, 50.07990),
    ("Můstek", 14.42400, 50.08400),
];
pub const GROUPS: usize = 3;
/// Custom's actual crowd factor can exceed one. min(near, round(most*share))
/// is bounded by the authored sights, not by the nominal ordinary group count.
pub const CAPACITY: usize = STOPS.len();
pub const MEMBERS: usize = 16;
pub const REACH: f64 = 420.;
pub const PACE: f64 = 0.9;
pub const TALK: [f64; 2] = [40., 110.];
pub const SIGHTS: [usize; 2] = [2, 5];
pub const LEG: [f64; 2] = [120., 650.];
pub const STRAGGLE: f64 = 5.;
pub const STALL: f64 = 45.;
pub fn share(time: f64, rain: f64, factor: f64) -> Result<f64, crate::network::NetworkError> {
    if !time.is_finite()
        || time < 0.
        || !rain.is_finite()
        || !(0. ..=1.).contains(&rain)
        || !factor.is_finite()
        || factor < 0.
    {
        return Err(crate::network::NetworkError::Invalid("Source tour share"));
    }
    let h = (time % 86400.) / 3600.;
    Ok(((h - 8.5) / 1.5).clamp(0., 1.)
        * ((20. - h) / 1.5).clamp(0., 1.)
        * if rain > 0.5 { 0.4 } else { 1. }
        * factor)
}
#[cfg(test)]
pub(super) fn bright_umbrella(seed: f64) -> Result<u64, crate::network::NetworkError> {
    if !seed.is_finite() || !(0. ..10_000.).contains(&seed) {
        return Err(crate::network::NetworkError::Invalid(
            "Source guide umbrella seed",
        ));
    }
    let mut serial = 1_000_000 + seed.floor() as u64 * 97;
    loop {
        let n = ((serial as f64) * 12.9898 + 6. * 78.233).sin() * 43758.5453;
        if matches!(
            ((n - n.floor()) * 18.).floor() as usize,
            9 | 10 | 11 | 14 | 16 | 17
        ) {
            return Ok(serial);
        }
        serial = serial
            .checked_add(1)
            .filter(|s| *s <= 9_007_199_254_740_991)
            .ok_or(crate::network::NetworkError::Limit(
                "Source bright umbrella serial",
            ))?;
    }
}
