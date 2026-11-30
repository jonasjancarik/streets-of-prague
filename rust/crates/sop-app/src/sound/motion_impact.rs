//! Synchronous leaf listener for existing source Car movement callbacks.
//! This does not implement a world, movement, a general impacts bus or a queue.
use super::{EarRight, Listener};
use sop_core::driving::{Car, motion::Impact};

/// Supplied at this callback, not reconstructed from the final Game snapshot.
#[derive(Clone, Copy, Debug)]
pub enum ActiveListener {
    /// The currently occupied car is the borrowed emitting car. Read its pose
    /// now: a Physical landing precedes the later move/collideGrid callback.
    MovingEmitter { occupied_key: u64 },
    /// Actual on-foot/other active actor at this point in the ordered update.
    /// A self-car snapshot is rejected; use MovingEmitter for that alias.
    Snapshot {
        east: f64,
        north: f64,
        occupied: Option<u64>,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct ListenerAtCall {
    pub active: ActiveListener,
    /// Exact previously assigned Sound.right. None is a source value, not a
    /// replacement for missing camera data. This helper invents no axis.
    pub cached_right: Option<EarRight>,
}
#[derive(Clone, Copy, Debug)]
pub struct CapturedMotionCrash {
    /// Caller-owned nonrecycled actor lifetime. Zero is a valid supplied key.
    pub emitter: u64,
    /// Intrinsic Car physicalStep/rolling/move calls all use b=null. Body-body,
    /// furniture and glass events require their own actual producer contract.
    pub other: Option<u64>,
    pub impact: Impact,
    pub listener: Listener,
    pub occupied: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureError {
    InvalidEvent,
    InvalidListener,
    InconsistentActorBinding,
}

/// Exact impacts.ts delivery threshold first, including NaN suppression. The
/// delivered native profile then requires finite fields and positive actual mass.
/// This helper neither samples the sound clock nor consumes random values.
#[allow(
    clippy::neg_cmp_op_on_partial_ord,
    reason = "Literal source !(speed >= 1.2) drops NaN before any listener reads"
)]
pub fn capture(
    emitter: u64,
    car: &Car,
    impact: Impact,
    at: ListenerAtCall,
) -> Result<Option<CapturedMotionCrash>, CaptureError> {
    if !(impact.speed >= 1.2) {
        return Ok(None);
    }
    if ![impact.speed, impact.x, impact.y, impact.mass]
        .into_iter()
        .all(f64::is_finite)
        || impact.mass <= 0.0
    {
        return Err(CaptureError::InvalidEvent);
    }
    let (east, north, occupied) = match at.active {
        ActiveListener::MovingEmitter { occupied_key } => {
            if occupied_key != emitter {
                return Err(CaptureError::InconsistentActorBinding);
            }
            (car.x, car.y, Some(occupied_key))
        }
        ActiveListener::Snapshot {
            east,
            north,
            occupied,
        } => {
            if occupied == Some(emitter) {
                return Err(CaptureError::InconsistentActorBinding);
            }
            (east, north, occupied)
        }
    };
    if ![east, north].into_iter().all(f64::is_finite)
        || at
            .cached_right
            .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
    {
        return Err(CaptureError::InvalidListener);
    }
    Ok(Some(CapturedMotionCrash {
        emitter,
        other: None,
        impact,
        listener: Listener {
            east,
            north,
            right: at.cached_right,
        },
        occupied,
    }))
}

/// Run the real sink synchronously, once and in caller registration order.
/// Its result (including an audio resource error) is returned unchanged. It is
/// never converted to a movement error, retried or retained for later delivery.
pub fn deliver<T>(
    emitter: u64,
    car: &Car,
    impact: Impact,
    at: ListenerAtCall,
    sink: impl FnOnce(CapturedMotionCrash) -> T,
) -> Result<Option<T>, CaptureError> {
    Ok(capture(emitter, car, impact, at)?.map(sink))
}

#[cfg(test)]
mod tests;
