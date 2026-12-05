//! Source crash recording names, calibrated levels and qualified edited frame
//! counts. Moved verbatim from recordings.rs so the browser host compiles this
//! same file via #[path]; decoding/readiness stay with each host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(usize)]
pub enum Name {
    #[serde(rename = "crash-car-1")]
    Car1,
    #[serde(rename = "crash-car-2")]
    Car2,
    #[serde(rename = "crash-car-3")]
    Car3,
    #[serde(rename = "crash-mid")]
    Mid,
    #[serde(rename = "crash-heavy")]
    Heavy,
    #[serde(rename = "crash-metal")]
    Metal,
    #[serde(rename = "crash-plastic")]
    Plastic,
    #[serde(rename = "bump-1")]
    Bump1,
    #[serde(rename = "bump-2")]
    Bump2,
    #[serde(rename = "bump-3")]
    Bump3,
    #[serde(rename = "bump-door")]
    Door,
    #[serde(rename = "body-1")]
    Body1,
    #[serde(rename = "body-2")]
    Body2,
}
pub const NAMES: [Name; 13] = [
    Name::Car1,
    Name::Car2,
    Name::Car3,
    Name::Mid,
    Name::Heavy,
    Name::Metal,
    Name::Plastic,
    Name::Bump1,
    Name::Bump2,
    Name::Bump3,
    Name::Door,
    Name::Body1,
    Name::Body2,
];
impl Name {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Car1 => "crash-car-1",
            Self::Car2 => "crash-car-2",
            Self::Car3 => "crash-car-3",
            Self::Mid => "crash-mid",
            Self::Heavy => "crash-heavy",
            Self::Metal => "crash-metal",
            Self::Plastic => "crash-plastic",
            Self::Bump1 => "bump-1",
            Self::Bump2 => "bump-2",
            Self::Bump3 => "bump-3",
            Self::Door => "bump-door",
            Self::Body1 => "body-1",
            Self::Body2 => "body-2",
        }
    }
    pub fn level(self) -> f64 {
        match self {
            Self::Car1 => 0.54,
            Self::Car2 => 1.15,
            Self::Car3 => 0.68,
            Self::Mid => 1.07,
            Self::Heavy => 0.6,
            Self::Metal => 1.4,
            Self::Plastic => 1.3,
            Self::Bump1 => 1.02,
            Self::Bump2 => 0.99,
            Self::Bump3 => 1.23,
            Self::Door => 1.05,
            Self::Body1 => 1.17,
            Self::Body2 => 1.4,
        }
    }
    pub fn source_frames(self) -> usize {
        match self {
            Self::Car1 => 106722,
            Self::Car2 => 128772,
            Self::Car3 => 80262,
            Self::Mid => 102312,
            Self::Heavy => 93491,
            Self::Metal => 114660,
            Self::Plastic => 44100,
            Self::Bump1 => 16318,
            Self::Bump2 => 17640,
            Self::Bump3 => 18963,
            Self::Door => 22931,
            Self::Body1 => 23814,
            Self::Body2 => 13454,
        }
    }
}
