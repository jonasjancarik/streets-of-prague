//! The ground family's plain by-value quality controls. Hosts build them from
//! their cached graphics::Effective through `sop_app::ground_controls` (one
//! field-for-field adapter); presets, Custom, schema and persistence stay with
//! the graphics owner, and no tier table is repeated here.
//!
//! Source (graphics.ts): `look` gates dirt/leaves/wear/water/mirror, never the
//! ground relief or sky view; `closeRelief` is the facades' close relief;
//! `streetDetail` the street hedges/grass; STREET_QUALITY.groundFine/Flat the
//! ground workers' subdivision spacing. tiles.ts bakes the relief and the sky
//! view at every tier, so `ground_relief` reads none of these fields.
use anyhow::{Result, ensure};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub look: bool,
    pub close_relief: bool,
    pub street_detail: bool,
    /// STREET_QUALITY.groundFine (m); Custom keeps any bounded f64.
    pub ground_fine: f64,
    /// STREET_QUALITY.groundFlat (m).
    pub ground_flat: f64,
}
impl Default for Controls {
    /// The current native behaviour (High/Ultra): the existing subdivision
    /// constants 2 m / 8 m.
    fn default() -> Self {
        Self { look: true, close_relief: true, street_detail: true, ground_fine: 2., ground_flat: 8. }
    }
}
impl Controls {
    /// The same bounds ground_subdivision's BendSettings enforce.
    pub fn validate(self) -> Result<Self> {
        ensure!(
            self.ground_fine.is_finite() && self.ground_fine > 0. && self.ground_fine <= 1e6
                && self.ground_flat.is_finite() && self.ground_flat >= 0. && self.ground_flat <= 1e6,
            "ground quality spacing outside the existing bounded job guards"
        );
        Ok(self)
    }
    /// Source bakes the ground relief and sky view at every tier.
    pub const fn ground_relief(self) -> bool {
        true
    }
}
/// Cold prepared render descriptor. Physical Source geometry never reads it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Spacing { pub fine:f64, pub flat:f64 }
impl Default for Spacing { fn default()->Self { Self{fine:2.,flat:8.} } }
impl Spacing {
    /// tileWorker.ts sends fine only with a real TIN; lattice height keeps the
    /// ground generator's8m default, independently of the Custom fine chip.
    pub const fn fine_for_tin(self,has_tin:bool)->f64{if has_tin{self.fine}else{8.}}
    /// The spacing of the lower presets, for a tile too dense for its own.
    pub fn coarser(self)->Option<Self> { (self.fine<4.).then_some(Self{fine:4.,flat:self.flat.max(4.)}) }
    pub fn validate(self)->Result<Self> { Controls{ground_fine:self.fine,ground_flat:self.flat,..Default::default()}.validate()?; Ok(self) }
}
impl Controls { pub const fn spacing(self)->Spacing { Spacing{fine:self.ground_fine,flat:self.ground_flat} } }
#[cfg(test)]
mod tests {
    // The Source presets live only in sop_app::persistence::graphics (LEVELS);
    // sop_app::ground_controls maps every tier's cached Effective and tests it.
    #[test]
    fn a_dense_tile_has_one_coarser_step() {
        let next = super::Spacing::default().coarser().unwrap();
        assert_eq!(next, super::Spacing { fine: 4., flat: 8. });
        assert!(next.validate().is_ok() && next.coarser().is_none());
    }
    #[test]
    fn bounds_refuse_and_relief_reads_no_field() {
        let low = super::Controls { look: false, close_relief: false, street_detail: false, ground_fine: 4., ground_flat: 8. };
        assert!(low.validate().unwrap().ground_relief());
        assert!(super::Controls::default().validate().unwrap().ground_relief());
        assert!(super::Controls { ground_fine: 0., ..Default::default() }.validate().is_err());
        assert!(super::Controls { ground_fine: f64::INFINITY, ..Default::default() }.validate().is_err());
        assert!(super::Controls { ground_flat: f64::NAN, ..Default::default() }.validate().is_err());
        assert!(super::Controls { ground_flat: -1., ..Default::default() }.validate().is_err());
    }
}
