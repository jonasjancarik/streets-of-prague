//! Actual source tram audio observations. The producer owns identity/motion;
//! the existing mixer owns voices. These values allocate no sound or actor.
#[derive(Clone,Copy,Debug)]
pub struct Part{pub x:f64,pub y:f64,pub angle:f64}
#[derive(Clone,Copy,Debug)]
pub struct Actor{
    /// Actual nonrecycled object lifetime; zero is valid.
    pub key:u64,
    pub parts:[Part;3],
    pub speed:f64,
    pub dwell:f64,
    pub halt:u32,
    /// Actual frontOf(v) and next-halt path.ahead outcomes.
    pub front:f64,
    pub halt_ahead:Option<f64>,
    pub ring:Option<u64>,
    pub spotted:f64,
    pub for_player:bool,
    pub blocker:bool,
}
