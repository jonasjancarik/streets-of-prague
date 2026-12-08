//! Source characters.ts: who you are in the street. One of the life-size
//! avatars (rocketboxClips.ts AVATARS, the same catalogue and order as
//! `sop_world::models::avatar::CATALOGUE`), picked on the start screen and
//! remembered, or someone new each game. This is the shared choice, its stored
//! form and the picker's view-model; it holds no storage, model or randomness:
//! the host persists the pick, draws its own per-launch `anyone` outside the
//! game's random stream and prepares the actual body.
use crate::persistence::preferences::Lang;

pub use sop_world::models::avatar::CATALOGUE as AVATARS;
pub const COUNT: usize = AVATARS.len();

/// Source `Character`: an avatar by its place in AVATARS, or None for someone
/// new each game.
pub type Character = Option<u8>;

/// Source LOOKS, in AVATARS order: what each one wears, in words (and for a
/// screen reader).
const LOOKS: [&str; COUNT] = [
    "Pink shirt and jeans",
    "Red summer top",
    "Tan blazer and blue shirt",
    "Olive T-shirt and jeans",
    "Brown jumper and pleated skirt",
    "Grey wrap cardigan",
    "Burgundy suit and glasses",
    "Striped polo shirt",
    "Black jacket over a hoodie",
    "Navy overshirt",
    "Burgundy track jacket",
    "Argyle zip cardigan",
    "Cap and colour-block hoodie",
    "Dark suit and tie",
];

/// Source lookOf.
pub fn look(lang: Lang, c: u8) -> &'static str {
    text(lang, LOOKS[usize::from(c) % COUNT])
}
/// Source headOf: the cast's head, under the host's public assets.
pub fn head(c: u8) -> String {
    format!(
        "portraits/avatars/{}-head.webp",
        AVATARS[usize::from(c) % COUNT]
    )
}
/// Source bigOf: the one in view, large.
pub fn portrait(c: u8) -> String {
    format!("portraits/avatars/{}.webp", AVATARS[usize::from(c) % COUNT])
}
/// Source savedCharacter: the stored name's place in AVATARS (by name, so a
/// changed list doesn't swap who you are), else someone new each game.
pub fn saved(stored: Option<&str>) -> Character {
    let name = stored?;
    AVATARS.iter().position(|id| *id == name).map(|i| i as u8)
}
/// Source saveCharacter's write: the avatar's name, or None to remove the key.
pub fn stored(c: Character) -> Option<&'static str> {
    c.map(|i| AVATARS[usize::from(i) % COUNT])
}
/// Source main.ts `playerSeed = character ?? anyone`, dressed as
/// `playerSeed % AVATARS.length` (rocketbox.ts). `anyone` is the host's own
/// per-launch draw (Source Math.random), never the game's random stream.
pub fn body(c: Character, anyone: u32) -> u8 {
    match c {
        Some(i) if usize::from(i) < COUNT => i,
        _ => (anyone % COUNT as u32) as u8,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Activate,
    Back,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Consumed,
    /// Source resolves with the one chosen (None: someone new each game).
    Chose(Character),
    /// Closed without choosing (Esc, B, the cross): Source `undefined`.
    Closed,
}
/// Tiles in Source build() order: someone new each game, then AVATARS; then
/// the Choose button.
const TILES: u8 = COUNT as u8 + 1;
const CHOOSE: u8 = TILES;
fn tile_character(tile: u8) -> Character {
    tile.checked_sub(1)
}
fn character_tile(c: Character) -> u8 {
    c.map_or(0, |i| i + 1)
}

/// Source pickCharacter's dialog over the start screen.
#[derive(Clone, Debug, Default)]
pub struct Picker {
    open: bool,
    picked: Character,
    /// Focused control: a tile, or the Choose button.
    focus: u8,
    /// The tile clicked once already while open (Source `dataset.armed`).
    armed: Option<u8>,
    /// The one in view (Source `shown`): previewed by focus, or the pick.
    shown: Character,
}
impl Picker {
    /// Source: the picked one is marked and shown, and its tile has the focus.
    pub fn open(&mut self, current: Character) {
        *self = Self {
            open: true,
            picked: current,
            focus: character_tile(current),
            armed: None,
            shown: current,
        };
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn picked(&self) -> Character {
        self.picked
    }
    pub fn shown(&self) -> Character {
        self.shown
    }
    /// The focused tile's character, or None while the Choose button has it.
    pub fn focused(&self) -> Option<Character> {
        (self.focus != CHOOSE).then(|| tile_character(self.focus))
    }
    /// The actual poster/text tile order. Hover previews; it never chooses.
    pub fn pointer_focus(&mut self,tile:usize)->bool{
        if !self.open||tile>usize::from(CHOOSE)||usize::from(self.focus)==tile{return false;}
        self.focus=tile as u8;
        if self.focus!=CHOOSE{self.shown=tile_character(self.focus);}
        true
    }
    pub fn input(&mut self, key: Key) -> Outcome {
        if !self.open {
            return Outcome::Consumed;
        }
        match key {
            Key::Up | Key::Down => {
                let n = TILES + 1;
                self.focus = if key == Key::Down {
                    (self.focus + 1) % n
                } else {
                    (self.focus + n - 1) % n
                };
                // Source focusin on a tile previews it; the button keeps the view.
                if self.focus != CHOOSE {
                    self.shown = tile_character(self.focus);
                }
                Outcome::Consumed
            }
            Key::Back => self.finish(false),
            Key::Activate if self.focus == CHOOSE => self.finish(true),
            Key::Activate => {
                let c = tile_character(self.focus);
                // Armed: clicked once already while open, so this click takes it.
                if c == self.picked && self.armed == Some(self.focus) {
                    return self.finish(true);
                }
                self.armed = Some(self.focus);
                self.picked = c;
                self.shown = c;
                Outcome::Consumed
            }
        }
    }
    fn finish(&mut self, take: bool) -> Outcome {
        self.open = false;
        self.armed = None;
        if take {
            Outcome::Chose(self.picked)
        } else {
            Outcome::Closed
        }
    }
    /// Retained HUD rows, glyph-safe, at most `width` characters each.
    pub fn write_rows(&self, lang: Lang, lines: &mut [String], width: usize) {
        let t = |en| text(lang, en);
        if lines.len() < TILES as usize + 7 {
            return;
        }
        push(&mut lines[0], t("Who do you want to be?"), width);
        push(&mut lines[1], &self.shown_label(lang), width);
        for tile in 0..TILES {
            let line = &mut lines[3 + usize::from(tile)];
            line.push_str(if tile == self.focus { " - " } else { "   " });
            // Source aria-checked on the pick.
            line.push_str(if tile_character(tile) == self.picked {
                "* "
            } else {
                "  "
            });
            push(line, &tile_label(lang, tile_character(tile)), width);
        }
        let line = &mut lines[3 + usize::from(TILES)];
        line.push_str(if self.focus == CHOOSE { " - " } else { "   " });
        push(line, t("Choose"), width);
        let n = lines.len();
        push(&mut lines[n - 3], t("UP DOWN SELECT - ENTER CHOOSE"), width);
        push(&mut lines[n - 2], t("ESC CLOSE"), width);
    }
    /// The graphical Source poster already shows every selectable head. Keep
    /// its caption and controls in the SAME retained HUD rows, without a second
    /// full-height text roster occupying the grid's screen space.
    pub fn write_poster_rows(&self,lang:Lang,lines:&mut [String],width:usize){
        if lines.len()<6{return;}
        let t=|en|text(lang,en);
        push(&mut lines[0],t("Who do you want to be?"),width);
        push(&mut lines[1],&self.shown_label(lang),width);
        lines[3].push_str(if self.focus==CHOOSE{" - "}else{"   "});
        push(&mut lines[3],t("Choose"),width);
        push(&mut lines[4],t("UP DOWN SELECT - ENTER CHOOSE"),width);
        push(&mut lines[5],t("ESC CLOSE"),width);
    }
    fn shown_label(&self, lang: Lang) -> String {
        tile_label(lang, self.shown)
    }
    /// The same dialog, localized and structured with Source's exact strings
    /// (title, aria labels, heads), for widget hosts and status.
    pub fn view(&self, lang: Lang) -> PickerView {
        let t = |en| text(lang, en);
        PickerView {
            title: t("Who do you want to be?"),
            close: t("Close"),
            choose: t("Choose"),
            choose_focused: self.focus == CHOOSE,
            shown: self.shown,
            look: self.shown_label(lang),
            portrait: self.shown.map(portrait),
            tiles: (0..TILES)
                .map(|tile| {
                    let c = tile_character(tile);
                    TileView {
                        character: c,
                        id: stored(c),
                        label: tile_label(lang, c),
                        head: c.map(head),
                        checked: c == self.picked,
                        focused: tile == self.focus,
                    }
                })
                .collect(),
        }
    }
}
/// Source aria-label of a tile, and the look line under the one in view.
fn tile_label(lang: Lang, c: Character) -> String {
    match c {
        None => text(lang, "Someone new each game").into(),
        Some(i) => look(lang, i).into(),
    }
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct TileView {
    pub character: Character,
    /// Source AVATARS name (the stored value), None for someone new each game.
    pub id: Option<&'static str>,
    pub label: String,
    /// Source headOf, for hosts that draw the authored portraits.
    pub head: Option<String>,
    pub checked: bool,
    pub focused: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PickerView {
    pub title: &'static str,
    pub close: &'static str,
    pub choose: &'static str,
    pub choose_focused: bool,
    pub shown: Character,
    pub look: String,
    /// Source bigOf for the one in view; None shows Source's "?".
    pub portrait: Option<String>,
    pub tiles: Vec<TileView>,
}

/// HUD glyphs: drop Source punctuation the native font has no shape for.
fn push(line: &mut String, s: &str, width: usize) {
    for c in s.chars() {
        match c {
            '?' | '(' | ')' => {}
            c => line.push(c),
        }
    }
    if line.chars().count() > width {
        *line = line.chars().take(width).collect();
    }
}

/// Source cs.ts strings for characters.ts/startscreen.ts; native hints beside.
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En {
        return en;
    }
    match en {
        "Character" => "Postava",
        "Random" => "Náhodná",
        "Choose someone" => "Vybrat postavu",
        "Who do you want to be?" => "Za koho chcete hrát?",
        "Someone new each game" => "Pokaždé někdo jiný",
        "Choose" => "Vybrat",
        "Close" => "Zavřít",
        "Pink shirt and jeans" => "Růžová košile a džíny",
        "Red summer top" => "Červený letní top",
        "Tan blazer and blue shirt" => "Béžové sako a modrá košile",
        "Olive T-shirt and jeans" => "Olivové tričko a džíny",
        "Brown jumper and pleated skirt" => "Hnědý svetr a skládaná sukně",
        "Grey wrap cardigan" => "Šedý zavinovací svetr",
        "Burgundy suit and glasses" => "Vínový kostým a brýle",
        "Striped polo shirt" => "Pruhované polo tričko",
        "Black jacket over a hoodie" => "Černá bunda přes mikinu",
        "Navy overshirt" => "Tmavomodrá košilová bunda",
        "Burgundy track jacket" => "Vínová sportovní bunda",
        "Argyle zip cardigan" => "Károvaný svetr na zip",
        "Cap and colour-block hoodie" => "Kšiltovka a barevná mikina",
        "Dark suit and tie" => "Tmavý oblek a kravata",
        // Native hints (existing native start-screen wording).
        "UP DOWN SELECT - ENTER CHOOSE" => "NAHORU DOLŮ VÝBĚR - ENTER POTVRDIT",
        "ESC CLOSE" => "ESC ZAVŘÍT",
        _ => en,
    }
}

#[cfg(test)]
#[path = "character/tests.rs"]
mod tests;
