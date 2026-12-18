//! Native host state for the Source start screen's Place row (startscreen.ts,
//! startmap.ts, main.ts STARTS). It owns no world, stream, map or mover: it
//! remembers this launch's random draw, the link and the picked spot, says
//! which map-metre target the held, unpublished cold startup should have, and
//! writes the start map's HUD rows. The App (native_start_place_main) moves the
//! held start through the established cold-startup owner and opens the one
//! existing map (native_navigation_map) for the pick.
use anyhow::Result;
use sop_app::persistence::preferences::Lang;
use sop_app::start::{
    Place,
    place::{self, RandomStart},
    text,
};

/// Source `Math.random()` for randomStart: once per launch from the process's
/// own hash entropy. It never draws from, or advances, any game or
/// presentation random stream.
pub fn draw_entropy() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.write_u32(std::process::id());
    h.finish()
}

/// Source randomStart in this map's metres: the drawn STARTS spot (or the
/// middle of the bounds) through the game's own WGS84 transverse Mercator.
/// None when the index has no geographic bounds to project with. The loader
/// and the App call this same function, so both land on the same point.
pub fn random_local(
    bbox: Option<[f64; 4]>,
    entropy: u64,
) -> Result<Option<(RandomStart, [f64; 2])>> {
    let Some(bbox) = bbox else {
        return Ok(None);
    };
    let r = place::random_start(bbox, entropy);
    let projection = sop_world::geo::LocalProjection::new(bbox)?;
    Ok(Some((r, projection.to_local(r.lon, r.lat)?)))
}

/// Source StartSpot: the picked point (map metres) and its name.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Spot {
    pub point: [f64; 2],
    pub name: String,
}

/// Source startmap.ts's dialog over the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Map {
    #[default]
    Closed,
    /// Asked for while the city is still loading: Source "Loading the map…".
    Waiting,
    Open,
}

/// What the start map shows below its title (from the map's own state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// Nothing picked yet: Source's hint.
    Hint,
    /// A point is picked; its street's name is loading.
    Loading,
    /// The tap was outside Prague's limits (or off the indexed map).
    Outside,
    /// A named spot is picked.
    Picked,
}
impl Note {
    pub fn from_map(note: Option<&str>, selected: bool, pending: bool) -> Self {
        match note {
            Some("outside") => Self::Outside,
            Some("loading") => Self::Loading,
            _ if pending => Self::Loading,
            _ if selected => Self::Picked,
            _ => Self::Hint,
        }
    }
}

const WIDTH: usize = sop_app::start::WIDTH;
pub const ROWS: usize = 8;

#[derive(Default)]
pub struct State {
    entropy: Option<u64>,
    link: Option<[f64; 2]>,
    named: Option<[f64; 2]>,
    random: Option<(RandomStart, [f64; 2])>,
    /// The index had no bounds: random street and map are withdrawn.
    unprojected: bool,
    spot: Option<Spot>,
    map: Map,
    /// Times the held start was moved (status).
    pub retargets: u32,
    /// The last target the held start was moved to, and the last refusal.
    pub moved_to: Option<[f64; 2]>,
    /// A target the held start could not move to (not retried until another).
    pub refused: Option<[f64; 2]>,
    pub error: Option<String>,
    rows: [String; ROWS],
}
impl State {
    pub(super) fn launch_entropy(&self) -> Option<u64> {
        self.entropy
    }

    /// Adopt a preflighted fresh launch while keeping the paid UI row buffers.
    pub(super) fn replace_prepared(&mut self,mut next:Self){
        next.rows=std::mem::take(&mut self.rows);*self=next;
    }
    /// At launch: this launch's draw (None when no start screen can offer
    /// places) and the link (native `--at`, map metres).
    pub fn launch(&mut self, entropy: Option<u64>, link: Option<[f64; 2]>) {
        *self = Self {
            entropy,
            link,
            rows: std::mem::take(&mut self.rows),
            ..Self::default()
        };
    }
    pub(super) fn resolve_locations(&mut self, locations: crate::native_start_location::Targets) {
        self.link = self.link.or(locations.link);
        // With no link the named testkit location replaces initialStart.
        // With a link, switching away must use the actual random draw.
        self.named = locations.named.filter(|_| self.link.is_none());
    }
    /// Whether the screen may offer the random street and the map.
    pub fn offered(&self) -> bool {
        self.entropy.is_some() && !self.unprojected
    }
    pub fn link(&self) -> Option<[f64; 2]> {
        self.link
    }
    /// This launch's random street in map metres, computed once the index is
    /// known. Err/None withdraws the places (the caller says so).
    pub fn resolve_random(&mut self, bbox: Option<[f64; 4]>) -> Result<Option<[f64; 2]>> {
        if let Some((_, at)) = self.random {
            return Ok(Some(at));
        }
        let Some(entropy) = self.entropy else {
            return Ok(None);
        };
        match random_local(bbox, entropy)? {
            Some(r) => {
                self.random = Some(r);
                Ok(Some(r.1))
            }
            None => {
                self.unprojected = true;
                Ok(None)
            }
        }
    }
    /// The draw could not be placed on this map: no random street or map.
    pub fn withdraw(&mut self) {
        self.unprojected = true;
    }
    pub fn resolved(&self) -> bool {
        self.random.is_some() || self.unprojected || self.entropy.is_none()
    }
    /// Where a new game with this place begins, in map metres. None keeps the
    /// held start where it is (Default, or a draw not resolved yet).
    pub fn target(&self, place: Place) -> Option<[f64; 2]> {
        match place {
            Place::Link => self.link,
            Place::Random => self.named.or_else(|| self.random.map(|r| r.1)),
            Place::Map => self.spot.as_ref().map(|s| s.point),
            Place::Default => None,
        }
    }
    pub fn spot(&self) -> Option<&Spot> {
        self.spot.as_ref()
    }
    /// Source: `spot = s; place = 'map'`.
    pub fn set_spot(&mut self, spot: Spot) {
        self.spot = Some(spot);
    }
    /// Source: Link or Random forget the spot.
    pub fn clear_spot(&mut self) {
        self.spot = None;
    }
    pub fn map(&self) -> Map {
        self.map
    }
    pub fn map_up(&self) -> bool {
        self.map != Map::Closed
    }
    /// Only the genuine held New-game map owns these UI inputs during cold
    /// preparation. Gameplay/Save and Continue retain the normal restore guard.
    pub fn owns_map_command(&self,screen:&sop_app::start::Screen,held:bool,paused:bool,active:bool,unpublished:bool,command:&sop_app::mvp::Command)->bool {
        unpublished&&held&&paused&&active&&self.map==Map::Open&&screen.is_open()
            &&screen.phase()==sop_app::start::Phase::Choosing&&!screen.resuming()
            &&matches!(command,sop_app::mvp::Command::Map{..}|sop_app::mvp::Command::MapPointer{..}|sop_app::mvp::Command::Wheel{..})
    }
    pub fn set_map(&mut self, map: Map) {
        self.map = map;
    }
    pub(super) fn map_footer(&self) -> &str { &self.rows[5] }
    /// Source startmap.ts's dialog as HUD rows: the title, the picked spot,
    /// the hint or note, then the keys. Retained storage; never over WIDTH.
    pub fn rows(&mut self, lang: Lang, pad: bool, note: Note, picked: Option<&str>) -> &[String] {
        let waiting = self.map == Map::Waiting;
        for r in &mut self.rows {
            r.clear();
        }
        let t = |en| text(lang, en);
        push(&mut self.rows[0], t("Where do you want to start?"));
        if let Some(name) = picked.filter(|_| !waiting) {
            push(&mut self.rows[1], name);
        }
        let note = if waiting {
            t("Loading the map…")
        } else {
            match note {
                Note::Hint => t("Tap a street anywhere in Prague."),
                Note::Loading => t("Loading streets…"),
                Note::Outside => t("The game is set in Prague. Pick a spot inside the red line."),
                Note::Picked => "",
            }
        };
        let (a, b) = wrap(note, WIDTH);
        push(&mut self.rows[2], a);
        push(&mut self.rows[3], b);
        push(
            &mut self.rows[5],
            t(if waiting || picked.is_none() {
                "ENTER PICK THE MIDDLE - ESC CLOSE THE MAP"
            } else {
                "ENTER START HERE - ESC CLOSE THE MAP"
            }),
        );
        push(
            &mut self.rows[6],
            t(if pad {
                "DPAD/LS PAN  LB/RB ZOOM"
            } else {
                "ARROWS PAN  +/- OR WHEEL ZOOM"
            }),
        );
        &self.rows
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({
            "offered": self.offered(),
            "random": self.random.map(|(r, at)| serde_json::json!({
                "start": r.start, "name": r.name(), "lon": r.lon, "lat": r.lat, "at": at,
            })),
            "unprojected": self.unprojected,
            "link": self.link,
            "named": self.named,
            "spot": self.spot,
            "map": self.map,
            "retargets": self.retargets,
            "moved_to": self.moved_to,
            "refused": self.refused,
            "error": self.error,
        })
    }
}
/// HUD glyph-safe text within WIDTH characters (the font has no '…' or '·').
fn push(line: &mut String, s: &str) {
    let mut n = 0;
    for c in s.chars() {
        let glyph: &str = match c {
            '…' => "...",
            '·' => "-",
            '’' => "'",
            _ => {
                if n >= WIDTH {
                    break;
                }
                line.push(c);
                n += 1;
                continue;
            }
        };
        for g in glyph.chars() {
            if n >= WIDTH {
                return;
            }
            line.push(g);
            n += 1;
        }
    }
}
/// Split at the last space that keeps the first part within `width`.
fn wrap(s: &str, width: usize) -> (&str, &str) {
    if s.chars().count() <= width {
        return (s, "");
    }
    let cut = s
        .char_indices()
        .take_while(|(i, _)| s[..*i].chars().count() <= width)
        .filter(|(_, c)| *c == ' ')
        .last()
        .map_or(s.len(), |(i, _)| i);
    (&s[..cut], s[cut..].trim_start())
}

#[cfg(test)]
#[path = "native_start_place_tests.rs"]
mod tests;
