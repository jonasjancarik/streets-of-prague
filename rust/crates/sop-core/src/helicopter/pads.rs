//! Actual src/helipads.ts locations, in its authored order. Projection and
//! loaded-World admission belong to the map/host; no aircraft is synthesized at
//! a test coordinate or at an unavailable roof.
#[derive(Clone, Copy)]
pub struct Pad {
    pub name: &'static str,
    pub latitude: f64,
    pub longitude: f64,
    pub roof: bool,
}
pub const PADS: [Pad; 18] = [
    Pad {
        name: "Zítkovy sady",
        latitude: 50.0722078,
        longitude: 14.4147706,
        roof: false,
    },
    Pad {
        name: "Na Vítězné pláni",
        latitude: 50.0624033,
        longitude: 14.4338106,
        roof: false,
    },
    Pad {
        name: "FN Královské Vinohrady",
        latitude: 50.0746464,
        longitude: 14.4821184,
        roof: false,
    },
    Pad {
        name: "Bulovka",
        latitude: 50.116236,
        longitude: 14.4624435,
        roof: false,
    },
    Pad {
        name: "Thomayerova nemocnice",
        latitude: 50.0319228,
        longitude: 14.4570523,
        roof: false,
    },
    Pad {
        name: "Na Homolce",
        latitude: 50.0737254,
        longitude: 14.3544625,
        roof: false,
    },
    Pad {
        name: "Vypich",
        latitude: 50.080285,
        longitude: 14.3433444,
        roof: false,
    },
    Pad {
        name: "FN Motol",
        latitude: 50.0736999,
        longitude: 14.3423261,
        roof: true,
    },
    Pad {
        name: "ÚVN Střešovice",
        latitude: 50.0888624,
        longitude: 14.3613625,
        roof: false,
    },
    Pad {
        name: "ÚVN pavilon CH2",
        latitude: 50.088954,
        longitude: 14.3629615,
        roof: true,
    },
    Pad {
        name: "Bílá Hora",
        latitude: 50.0832265,
        longitude: 14.3272293,
        roof: false,
    },
    Pad {
        name: "Malešice",
        latitude: 50.0736314,
        longitude: 14.5177422,
        roof: false,
    },
    Pad {
        name: "Přední Kopanina",
        latitude: 50.1195217,
        longitude: 14.3029962,
        roof: false,
    },
    Pad {
        name: "Ruzyně",
        latitude: 50.0937243,
        longitude: 14.2831632,
        roof: false,
    },
    Pad {
        name: "Kbely",
        latitude: 50.1335849,
        longitude: 14.5366985,
        roof: false,
    },
    Pad {
        name: "Letňany",
        latitude: 50.1286238,
        longitude: 14.523555,
        roof: false,
    },
    Pad {
        name: "Točná",
        latitude: 49.9861526,
        longitude: 14.425128,
        roof: false,
    },
    Pad {
        name: "Řeporyje",
        latitude: 50.036682,
        longitude: 14.2976662,
        roof: false,
    },
];
