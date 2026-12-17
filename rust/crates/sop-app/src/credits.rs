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
pub fn rows(lang: Lang) -> [&'static str; 15] {
    let cs = lang == Lang::Cs;
    [
        if cs {
            "STREETS OF PRAGUE - ZDROJE"
        } else {
            "STREETS OF PRAGUE - CREDITS"
        },
        "© OpenStreetMap contributors - ODbL",
        "IPR Praha - 3D city, terrain, streets - CC BY",
        "ČÚZK / RÚIAN - districts and terrain",
        if cs { "PID/ROPID - jízdní řády CC BY 4.0    TSK - parkování a provoz" }
        else { "PID/ROPID - timetables CC BY 4.0    TSK Praha - parking, traffic" },
        "Microsoft Rocketbox / CodePawl - avatars - MIT",
        "Poly Haven - materials - CC0",
        "Freesound - recordings and authors linked below",
        "Open-Meteo / ČHMÚ - live Prague weather",
        "Chromium / Blink - native audio - BSD notices",
        if cs {
            "ÚPLNÉ ZDROJE, AUTOŘI A LICENCE V PROHLÍŽEČI:"
        } else {
            "FULL SOURCES, AUTHORS AND LICENCES IN YOUR BROWSER:"
        },
        if cs {
            "ENTER ZDROJE A LICENCE    D SOUKROMÍ"
        } else {
            "ENTER OPEN FULL CREDITS AND LICENCES    D PRIVACY"
        },
        if cs {
            "S ZDROJOVÝ KÓD    A ZVUKY    L PAMÁTKY A NAHRÁVKY"
        } else {
            "S SOURCE CODE    A AUDIO    L LANDMARKS AND RECORDINGS"
        },
        "github.com/jonasjancarik/streets-of-prague",
        if cs {
            "C OVLÁDÁNÍ    F1 / ESC / P ZAVŘÍT"
        } else {
            "C CONTROLS    F1 / ESC / P CLOSE"
        },
    ]
}

/// Local details are available even if the player is offline. Artwork and
/// recordings have separate public source lists and individual licence links.
pub fn authors(lang: Lang) -> [&'static str; 15] {
    if lang == Lang::Cs {
        [
            "PAMÁTKY A NAHRÁVKY",
            "Úpravy fotografií a modelů pod CC BY-SA 4.0",
            "Staroměstská radnice, Týn, sv. Mikuláš a mariánský sloup",
            "Sv. Mikuláš na Malé Straně - IPR Praha, Ludek,",
            "Petr Šmerkl (Wikipedia), Radler59, Matěj Orlický, Joker Island",
            "Pomník Jana Husa - Enfo, VasuVR, Wisniowy, Kawon Kez Sel",
            "Freesound - motor tramvaje, ozvuk (CC BY 4.0)",
            "Staré Město, vonfleisch (CC BY 3.0)",
            "Doprava, aUREa (CC BY 4.0)",
            "Nárazy, Halleck a j_soundeffects (CC BY 4.0)",
            "",
            "ENTER FOTOGRAFIE, MODELY A LICENCE",
            "A NAHRÁVKY A LICENCE",
            "assets/SOURCES.md    public/audio/SOURCES.md",
            "C ZPĚT    F1 / ESC / P ZAVŘÍT",
        ]
    } else {
        [
            "LANDMARKS AND RECORDINGS",
            "Adapted photographs and models under CC BY-SA 4.0",
            "Old Town Hall, Týn Church, St Nicholas and the Marian Column",
            "St Nicholas in Malá Strana - IPR Praha, Ludek,",
            "Petr Šmerkl (Wikipedia), Radler59, Matěj Orlický, Joker Island",
            "Jan Hus Memorial - Enfo, VasuVR, Wisniowy, Kawon Kez Sel",
            "Freesound - tram motor by ozvuk (CC BY 4.0)",
            "Old Town crowd by vonfleisch (CC BY 3.0)",
            "Traffic by aUREa (CC BY 4.0)",
            "Crashes by Halleck and j_soundeffects (CC BY 4.0)",
            "",
            "ENTER PHOTOGRAPHS, MODELS AND LICENCES",
            "A RECORDINGS AND LICENCES",
            "assets/SOURCES.md    public/audio/SOURCES.md",
            "C BACK    F1 / ESC / P CLOSE",
        ]
    }
}
