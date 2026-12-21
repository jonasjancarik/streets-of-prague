//! A small dog bowl mounted under a pítko. The surveyed post already owns
//! the standing cell. Check the projecting lip against the actual surrounding
//! spots instead of rejecting the bowl against the post's own padded cell.
use crate::{
    bounded::World,
    furniture_placement::{Kind, Spot},
};
use anyhow::{Result, ensure};

pub const BOWL_X: f32 = 0.240;
pub const BOWL_RADIUS: f32 = 0.110;
const LIMIT: usize = 16;
pub(super) const MAX_BYTES: usize = LIMIT * size_of::<[f32; 16]>();

fn clear(post: &Spot, spots: &[Spot], supported: impl Fn(f64, f64) -> bool) -> bool {
    let (s, c) = post.angle.sin_cos();
    // Keep the new spout beneath the existing tap, on the post's local +X.
    let x = post.x + f64::from(BOWL_X) * c;
    let y = post.y + f64::from(BOWL_X) * s;
    let r = f64::from(BOWL_RADIUS) + 0.02;
    if ![
        (x, y),
        (x - r, y - r),
        (x + r, y - r),
        (x + r, y + r),
        (x - r, y + r),
    ]
    .into_iter()
    .all(|(u, v)| supported(u, v))
    {
        return false;
    }
    spots.iter().all(|other| {
        if std::ptr::eq(post, other) || other.kind.flat() {
            return true;
        }
        let [w, d] = other.size.unwrap_or_else(|| other.kind.size());
        let (dx, dy) = (x - other.x, y - other.y);
        if dx.abs().max(dy.abs()) > w + d + r {
            return true;
        }
        let (s, c) = other.angle.sin_cos();
        (dx * c + dy * s).abs() > w + r || (dx * s - dy * c).abs() > d + r
    })
}

pub(super) fn prepare(
    world: &World,
    spots: &[Spot],
    matrices: &[[f32; 16]],
    cancelled: &impl Fn() -> bool,
) -> Result<Vec<[f32; 16]>> {
    let mut bowls = Vec::new();
    if matrices.is_empty() {
        return Ok(bowls);
    }
    bowls.try_reserve_exact(matrices.len().min(LIMIT))?;
    let posts = spots.iter().filter(|p| p.kind == Kind::DrinkingFountain);
    for (post, matrix) in posts.zip(matrices).take(LIMIT) {
        ensure!(!cancelled(), "drinking fountain detail cancelled");
        if clear(post, spots, |x, y| {
            world.placement_raw(x, y, 0) == 0
                && world.road_at(x, y) == Some(false)
                && world.water_at(x, y) == Some(false)
                && world.positive_deck_at(x, y) == Some(false)
                && !world.pavement_fences_blocked(x, y, 0.14)
                && (world.ground(x, y) - post.z).abs() < 0.06
        }) {
            bowls.push(*matrix);
        }
    }
    Ok(bowls)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dog_bowl_follows_tap_and_needs_clear_ground_and_space() {
        let post = Spot {
            kind: Kind::DrinkingFountain,
            x: 1.,
            y: 1.,
            z: 0.,
            angle: std::f64::consts::FRAC_PI_2,
            size: None,
            slope: None,
        };
        let single = [post];
        assert!(clear(&single[0], &single, |x, y| x < 1.2 && y < 1.4));
        assert!(!clear(&single[0], &single, |_, y| y < 1.32));
        let near = [
            post,
            Spot {
                kind: Kind::Bollard,
                y: 1.44,
                ..post
            },
        ];
        assert!(!clear(&near[0], &near, |_, _| true));
        let far = [
            post,
            Spot {
                kind: Kind::Bollard,
                y: 0.56,
                ..post
            },
        ];
        assert!(clear(&far[0], &far, |_, _| true));
    }
}
