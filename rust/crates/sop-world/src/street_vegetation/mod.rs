//! Source streetGrass/streetLitter cosmetic geometry. No mover, floor, gameplay
//! random source or renderer. The host supplies only genuine ready observations.
use crate::ground_relief::weeds::Weed;
use anyhow::Result;
pub mod grass;
pub mod litter;
pub mod roots;
/// Pure actual Source queries. Unknown indexed observations return Err and the
/// current candidate pauses; known blocked/absent returns false without height.
pub trait Ground {
    fn grass(&mut self, point: [f64; 2]) -> Result<bool>;
    fn open(&mut self, point: [f64; 2]) -> Result<bool>;
    fn height(&mut self, point: [f64; 2]) -> Result<Option<f64>>;
    /// Under close trees, where grass is thin.
    fn wood(&mut self, _point: [f64; 2]) -> Result<bool> {
        Ok(false)
    }
    /// Weeds in the paving of this cell.
    fn weeds(&mut self, _cell: grass::Cell, _out: &mut Vec<Weed>) -> Result<()> {
        Ok(())
    }
    /// Walls that stand in or beside this cell.
    fn walls(&mut self, _cell: grass::Cell, _out: &mut Vec<grass::Wall>) -> Result<()> {
        Ok(())
    }
}
#[derive(Debug)]
pub struct Pending(pub &'static str);
impl std::fmt::Display for Pending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for Pending {}
pub(crate) fn finite(height: f64) -> Result<f64> {
    anyhow::ensure!(
        height.is_finite(),
        "street vegetation actual finite floor pending"
    );
    Ok(height)
}

#[cfg(test)]
mod tests;
