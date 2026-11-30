//! Prepared source rim-query boundary. Clear is known source null, not unready.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Rim {
    Clear,
    Air,
    Wall {
        top: f64,
        foot: f64,
        nx: f64,
        ny: f64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RimFault {
    Unready,
    Invalid,
    Limit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RimError {
    /// A required producer is absent; never source null/air.
    Unready,
    Invalid,
    Limit,
    /// Callback execution has started: the owner must replace this instance.
    Fatal(RimFault),
}
impl RimError {
    pub(super) fn fault(self) -> RimFault {
        match self {
            Self::Unready => RimFault::Unready,
            Self::Invalid => RimFault::Invalid,
            Self::Limit => RimFault::Limit,
            Self::Fatal(c) => c,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct RimLimits {
    pub queries: usize,
}
impl Default for RimLimits {
    fn default() -> Self {
        Self { queries: 1_000_000 }
    }
}
pub type Rims<'a> = dyn FnMut(f64, f64) -> Result<Rim, RimError> + 'a;
pub struct RimInput<'a, 'q> {
    /// None means the actual source callback is absent for this context.
    /// It must not be used as a fallback for unavailable world data.
    pub callback: Option<&'a mut Rims<'q>>,
    pub limits: RimLimits,
}
/// Additive callback form for an actor-bound source grid view. Each query reads
/// the current Car; a view captured before rollover handoff is not reused.
pub type LiveRims<'a> = dyn FnMut(&crate::driving::Car, f64, f64) -> Result<Rim, RimError> + 'a;
pub struct LiveRimInput<'a, 'q> {
    pub callback: Option<&'a mut LiveRims<'q>>,
    pub limits: RimLimits,
}
pub(super) struct Queries<'a, 'q> {
    pub callback: &'a mut LiveRims<'q>,
    pub remaining: usize,
}
impl Queries<'_, '_> {
    pub fn at(&mut self, car: &crate::driving::Car, x: f64, y: f64) -> Result<Rim, RimError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(RimError::Invalid);
        }
        self.remaining = self.remaining.checked_sub(1).ok_or(RimError::Limit)?;
        let r = (self.callback)(car, x, y)?;
        if let Rim::Wall { top, foot, nx, ny } = r {
            let n = crate::interaction::distance(nx, ny);
            if ![top, foot, nx, ny].into_iter().all(f64::is_finite)
                || top < foot
                || (n - 1.).abs() > 1e-6
            {
                return Err(RimError::Invalid);
            }
        }
        Ok(r)
    }
}
