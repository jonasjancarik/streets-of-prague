//! Source main.ts: where a new game can begin. The ten kerbside STARTS, the
//! map-bounds filter and the one random draw per launch. Pure data and
//! arithmetic: the host supplies the entropy (never a game random stream) and
//! projects the chosen longitude/latitude into its own map metres.

/// Source main.ts STARTS: name, lon, lat of a spot on a street with room for a
/// car at the kerb, in Source order.
pub const STARTS: [(&str, f64, f64); 10] = [
    ("Újezd", 14.40455, 50.08105),
    ("Malostranské náměstí", 14.4030, 50.0883),
    ("Pařížská", 14.4196, 50.0886),
    ("Masarykovo nábřeží", 14.4139, 50.0779),
    ("Václavské náměstí", 14.4283, 50.0803),
    ("Karlovo náměstí", 14.4185, 50.0760),
    ("Náměstí Míru", 14.4378, 50.0754),
    ("Anděl", 14.4036, 50.0712),
    ("Letenské náměstí", 14.4250, 50.0998),
    ("Náměstí Jiřího z Poděbrad", 14.4486, 50.0776),
];

/// Source `inside`: strictly within the map's `bbox_wgs84` [west, south, east, north].
pub fn inside(bbox: [f64; 4], lon: f64, lat: f64) -> bool {
    let [w, s, e, n] = bbox;
    lon > w && lon < e && lat > s && lat < n
}

/// Source `Math.random()` from 64 host entropy bits: the top 53 bits as a
/// double in [0, 1), the same resolution a JavaScript engine gives.
pub fn unit(entropy: u64) -> f64 {
    (entropy >> 11) as f64 / (1u64 << 53) as f64
}

/// Where Source randomStart lands for this launch's draw.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct RandomStart {
    /// Index into [`STARTS`], or None when no start is inside the map (Source
    /// then begins in the middle of the map's bounds).
    pub start: Option<usize>,
    pub lon: f64,
    pub lat: f64,
}
impl RandomStart {
    pub fn name(&self) -> Option<&'static str> {
        self.start.map(|i| STARTS[i].0)
    }
}

/// Source: `starts = STARTS.filter(inside)`, then
/// `starts[Math.floor(Math.random() * starts.length)]`, else `[lon0, lat0]`.
pub fn random_start(bbox: [f64; 4], entropy: u64) -> RandomStart {
    let mut inside_at = [0usize; STARTS.len()];
    let mut n = 0;
    for (i, &(_, lon, lat)) in STARTS.iter().enumerate() {
        if inside(bbox, lon, lat) {
            inside_at[n] = i;
            n += 1;
        }
    }
    if n == 0 {
        let [w, s, e, north] = bbox;
        return RandomStart {
            start: None,
            lon: (w + e) / 2.,
            lat: (s + north) / 2.,
        };
    }
    let pick = ((unit(entropy) * n as f64).floor() as usize).min(n - 1);
    let i = inside_at[pick];
    RandomStart {
        start: Some(i),
        lon: STARTS[i].1,
        lat: STARTS[i].2,
    }
}
