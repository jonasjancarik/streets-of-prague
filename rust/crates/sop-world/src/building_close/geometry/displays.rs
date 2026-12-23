use super::*;
#[derive(Debug)]
pub struct ShopMount {
    pub wall: [f64; 3],
    pub normal: [f64; 2],
    pub model: usize,
    pub pose: std::sync::OnceLock<Option<[f32; 4]>>,
}
#[allow(clippy::too_many_arguments)]
pub(super) fn shop_mounts(
    w: &Wall,
    bay: f64,
    bays: usize,
    width: f64,
    ground: f64,
    seed: f64,
    pipe: f64,
    order: &[(usize, i32)],
    doors: &[[f64; 2]],
    module_at: &impl Fn(usize, usize) -> usize,
    meter: &mut Meter,
) -> Result<Vec<ShopMount>> {
    if order.is_empty() {
        return Ok(Vec::new());
    }
    let mut avoid = doors.to_vec();
    for j in 0..bays {
        let layer = module_at(j, 0);
        let mw = bay.min(tables().f_street_width[layer]);
        let start = (j as f64 + 0.5) * bay - mw / 2.;
        for opening in &tables().openings[layer] {
            let (left, top, right, bottom) = (opening[0], opening[1], opening[2], opening[3]);
            if bottom - top > 512. * 0.49 && bottom > 512. * 0.78 {
                avoid.push([
                    start + left * mw / 256. - 0.15,
                    start + right * mw / 256. + 0.15,
                ]);
            }
        }
    }
    let mut mounts = Vec::new();
    mounts.try_reserve_exact(order.len())?;
    for &(j, word) in order {
        if !fits(w, module_at(j, 0), j, 0., ground, bay) {
            continue;
        }
        let centre = (j as f64 + 0.5) * bay;
        let side = if pick(seed, j as f64, 38.) < 0.5 {
            1.
        } else {
            -1.
        };
        let mut d = 0.5;
        'search: while d <= bay / 2. + 0.65 {
            for sign in [side, -side] {
                let u = centre + d * sign;
                let (left, right) = (u - 0.46, u + 0.46);
                if left < 0.08
                    || right > width - 0.08
                    || avoid.iter().any(|&[lo, hi]| left < hi && right > lo)
                    || (left - 0.08..=right + 0.08).contains(&pipe)
                {
                    continue;
                }
                meter.tick(w.input.len() * 7)?;
                if ![left, u, right]
                    .iter()
                    .all(|&x| on_wall(w, x, w.pavement(x, width) + 0.12) && on_wall(w, x, 0.8))
                {
                    continue;
                }
                if let Some(at) = world_at(w, u, w.pavement(u, width) + 0.12) {
                    let wall = [at.x as f32, (at.y - 0.12) as f32, at.z as f32].map(f64::from);
                    let variant =
                        ((wall[0] * 13. + wall[2] * 7. + 0.5).floor().abs() % 2.) as usize;
                    mounts.push(ShopMount {
                        wall,
                        normal: [w.normal[0], w.normal[2]].map(f64::from),
                        model: 8 + 2 * usize::from(word != 2) + variant,
                        pose: Default::default(),
                    });
                    avoid.push([left - 0.12, right + 0.12]);
                    break 'search;
                }
            }
            d += 0.1;
        }
    }
    Ok(mounts)
}
