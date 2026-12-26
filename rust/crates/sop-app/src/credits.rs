//! Fixed public attribution, source and hosted-service destinations.
use crate::persistence::preferences::Lang;
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    Credits,
    Source,
    Audio,
    Artwork,
    Newsletter,
    Feedback,
    PublishedGame,
}
impl Destination {
    pub fn url(self) -> &'static str {
        match self {
            Self::Credits => "https://github.com/jonasjancarik/streets-of-prague#credits",
            Self::Newsletter => "https://play.streetsofprague.com/?menu",
            Self::Feedback => "https://play.streetsofprague.com/?menu&native-feedback",
            Self::PublishedGame => "https://play.streetsofprague.com/",
            Self::Source => "https://github.com/jonasjancarik/streets-of-prague",
            Self::Artwork => "https://github.com/jonasjancarik/streets-of-prague/blob/main/assets/SOURCES.md",
            Self::Audio => {
                "https://github.com/jonasjancarik/streets-of-prague/blob/main/public/audio/SOURCES.md"
            }
        }
    }
}
/// What the game is made from. Two spaces separate a subject from its source.
pub fn rows(lang: Lang) -> [&'static str; 9] {
    if lang == Lang::Cs {
        [
            "Ulice a místa  © Přispěvatelé OpenStreetMap, ODbL",
            "3D město a terén  IPR Praha, CC BY",
            "Městské části a výšky  ČÚZK / RÚIAN",
            "Jízdní řády  PID / ROPID, CC BY 4.0",
            "Parkování a provoz  TSK Praha",
            "Lidé  Microsoft Rocketbox a CodePawl, MIT",
            "Materiály  Poly Haven, CC0",
            "Živé počasí  Open-Meteo a ČHMÚ",
            "Zvuk  Autoři z Freesound, Chromium / Blink (BSD)",
        ]
    } else {
        [
            "Streets and places  © OpenStreetMap contributors, ODbL",
            "3D city and terrain  IPR Praha, CC BY",
            "Districts and heights  ČÚZK / RÚIAN",
            "Timetables  PID / ROPID, CC BY 4.0",
            "Parking and traffic  TSK Praha",
            "People  Microsoft Rocketbox and CodePawl, MIT",
            "Materials  Poly Haven, CC0",
            "Live weather  Open-Meteo and ČHMÚ",
            "Sound  Freesound authors, Chromium / Blink (BSD)",
        ]
    }
}

/// Local details are available even if the player is offline. Artwork and
/// recordings have separate public source lists and individual licence links.
pub fn authors(lang: Lang) -> [&'static str; 9] {
    if lang == Lang::Cs {
        [
            "Upravené fotografie a modely pod CC BY-SA 4.0:",
            "Staroměstská radnice, Týn, sv. Mikuláš a mariánský sloup",
            "Sv. Mikuláš na Malé Straně: IPR Praha, Ludek,",
            "Petr Šmerkl (Wikipedia), Radler59, Matěj Orlický, Joker Island",
            "Pomník Jana Husa: Enfo, VasuVR, Wisniowy, Kawon Kez Sel",
            "Motor tramvaje  ozvuk, CC BY 4.0",
            "Staré Město  vonfleisch, CC BY 3.0",
            "Doprava  aUREa, CC BY 4.0",
            "Nárazy  Halleck a j_soundeffects, CC BY 4.0",
        ]
    } else {
        [
            "Adapted photographs and models under CC BY-SA 4.0:",
            "Old Town Hall, Týn Church, St Nicholas and the Marian Column",
            "St Nicholas in Malá Strana: IPR Praha, Ludek,",
            "Petr Šmerkl (Wikipedia), Radler59, Matěj Orlický, Joker Island",
            "Jan Hus Memorial: Enfo, VasuVR, Wisniowy, Kawon Kez Sel",
            "Tram motor  ozvuk, CC BY 4.0",
            "Old Town crowd  vonfleisch, CC BY 3.0",
            "Traffic  aUREa, CC BY 4.0",
            "Crashes  Halleck and j_soundeffects, CC BY 4.0",
        ]
    }
}
