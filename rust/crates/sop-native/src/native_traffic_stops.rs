//! Source main.ts inserts boarding-lane queues after all tram circles and before funiculars.
//! These are traffic decisions only. No rigid body or second contact authority.
use super::{Ground, NetworkError, Obstacle, ObstacleKind, Snapshot};
use sop_core::play::TramStopLane;

fn queue(
    l: &TramStopLane,
    body: &[Obstacle; 21],
    mut emit: impl FnMut(Obstacle) -> Result<(), NetworkError>,
) -> Result<(), NetworkError> {
    let t = &body[10];
    if (l.x - t.x).abs() > 40. || (l.y - t.y).abs() > 40. {
        return Ok(());
    }
    let (fy, fx) = l.ang.sin_cos();
    let mut back = 0f64;
    let mut front = f64::NEG_INFINITY;
    for p in body {
        let x = p.x - l.x;
        let y = p.y - l.y;
        let s = x * fx + y * fy;
        if (x * fy - y * fx).abs() > 1. || s > 6. {
            return Ok(());
        }
        back = back.min(s);
        front = front.max(s);
    }
    if back > -5. || front < -8. {
        return Ok(());
    }
    let r = ((l.far - l.near) / 2.).min(1.25);
    let mid = (l.near + l.far) / 2.;
    let mut s = -l.from;
    while s > (-l.to).max(back - 2.) {
        emit(Obstacle {
            x: l.x + fx * s + fy * mid,
            y: l.y + fy * s - fx * mid,
            z: t.z,
            r,
            vx: 0.,
            vy: 0.,
            kind: ObstacleKind::Stop,
            car_key: None,
            piece_key: None,
        })?;
        s -= 2.;
    }
    Ok(())
}
pub(super) fn insert(
    world: &impl Ground,
    trams: &[Obstacle],
    snapshot: &mut Snapshot,
) -> Result<(), NetworkError> {
    for body in trams.as_chunks::<21>().0 {
        let t = &body[10];
        if t.vx.hypot(t.vy) > 0.5 {
            continue;
        }
        for lane in world.tram_stop_lanes(t.x, t.y) {
            queue(lane, body, |o| snapshot.push(o))?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn occupied_lane_stops_traffic_only_on_its_own_track() {
        let l = TramStopLane {
            x: 0.,
            y: 0.,
            ang: 0.,
            near: 1.5,
            far: 3.5,
            from: 0.8,
            to: 25.,
        };
        let body = std::array::from_fn(|i| Obstacle {
            x: i as f64 - 20.,
            y: 0.,
            z: None,
            r: 1.25,
            vx: 0.,
            vy: 0.,
            kind: ObstacleKind::Tram,
            car_key: None,
            piece_key: None,
        });
        let mut seen = Vec::new();
        queue(&l, &body, |o| {
            seen.push(o);
            Ok(())
        })
        .unwrap();
        assert_eq!(seen.len(), 11);
        assert!(seen.iter().all(|v| v.z.is_none()));
        let mut raised = body;
        raised[10].z = Some(19.45);
        let mut elevated = Vec::new();
        queue(&l, &raised, |o| {
            elevated.push(o);
            Ok(())
        })
        .unwrap();
        assert_eq!(elevated.len(), seen.len());
        assert!(elevated.iter().all(|v| v.z == Some(19.45)));
        assert_eq!([seen[0].x, seen[0].y, seen[0].r], [-0.8, -2.5, 1.]);
        let other = TramStopLane { y: 3., ..l };
        queue(&other, &body, |_| panic!("other track")).unwrap();
    }
}
