//! Linear admission of an actual completed BikeShare.stock constructor.
use super::*;
use crate::bike_share::StockedBike;

/// Resource refusal retains the SAME constructed bike and its real support.
/// The caller may wait for capacity; it must not reroll or mint another body.
#[derive(Debug)]
pub struct StockAdoptionError {
    pub error: NetworkError,
    pub stocked: StockedBike,
    pub support: Support,
}
impl CityVehicle {
    pub fn is_source_shared_bike(&self) -> bool {
        matches!(self.cabin, CabinProvenance::SourceSharedBike)
            && self.car.kind() == VehicleKind::TwoWheel(crate::two_wheel::Kind::Bike)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Resource refusal returns the actual linear body without another allocation"
    )]
    pub fn from_stocked_bike(
        budget: &GraphBudget,
        ids: &CityIds,
        stocked: StockedBike,
        support: Support,
    ) -> Result<Self, StockAdoptionError> {
        let prepare = || {
            Self::validate_restored_cycle(stocked.car(), &support, stocked.paint())?;
            if stocked.car().share.as_ref().is_none_or(|s| {
                s.system >= 16
                    || s.station.as_ref().is_none_or(|s| {
                        s.is_empty() || s.len() > crate::bike_share::MAX_STATION_BYTES
                    })
            }) || stocked.car().kind() != VehicleKind::TwoWheel(crate::two_wheel::Kind::Bike)
                || support.height.is_none()
            {
                return Err(NetworkError::Invalid(
                    "stocked bike source association/support",
                ));
            }
            // Same body bound as traffic, plus both bounded station/paint strings.
            let allocation =
                budget.reserve_owned(0, 8192 + 2 * crate::bike_share::MAX_STATION_BYTES + 96)?;
            let identity = ids.allocate()?;
            Ok((allocation, identity))
        };
        let (allocation, identity) = match prepare() {
            Ok(v) => v,
            Err(error) => {
                return Err(StockAdoptionError {
                    error,
                    stocked,
                    support,
                });
            }
        };
        let (car, paint) = stocked.into_parts();
        Ok(Self {
            identity,
            car,
            support,
            paint: Cow::Owned(paint),
            cabin: CabinProvenance::SourceSharedBike,
            _allocation: allocation,
        })
    }
}
