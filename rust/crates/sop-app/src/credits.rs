//! Fixed public attribution, source and hosted-service destinations.
use crate::persistence::preferences::Lang;
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    Credits,
    Source,
    Audio,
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
        if cs { "PID / ROPID - jízdní řády CC BY 4.0    TSK Praha - parkování" }
        else { "PID / ROPID - timetables CC BY 4.0    TSK Praha - parking" },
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
            "S ZDROJOVÝ KÓD    A AUTOŘI ZVUKOVÝCH NAHRÁVEK"
        } else {
            "S SOURCE CODE    A RECORDINGS AND SOUND AUTHORS"
        },
        "github.com/jonasjancarik/streets-of-prague",
        if cs {
            "C OVLÁDÁNÍ    F1 / ESC / P ZAVŘÍT"
        } else {
            "C CONTROLS    F1 / ESC / P CLOSE"
        },
    ]
}
