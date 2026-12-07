//! Source skyView's walls: a wall sees what the street in front of it sees near
//! the ground, and the whole sky above its neighbours' roofs. The ground field
//! itself is the shared crate::sky_view implementation.
use super::*;
pub(super) fn prepare(
    world: &World,
    input: &Inputs,
    v: &[Vertex],
    a: &[[f32; 4]],
    work: &mut u64,
    field: Option<&crate::sky_view::Field>,
    extra:Option<(&[Vertex],&[[f32;4]])>,
) -> Result<Vec<f32>> {
    let tile = &world.tiles[0];
    let b = tile.metadata.r#box;
    let computed;
    let field = match field {
        Some(f) => {
            ensure!(
                f.n == crate::sky_view::extent(b)? && f.texels.len() == f.n * f.n,
                "shell sky shared field belongs to another tile"
            );
            f
        }
        None => {
            computed = crate::sky_view::field(world, &input.shapes, &mut |n| charge(work, n))?;
            &computed
        }
    };
    let terrain = |x: f64, y: f64| tile.grid.sample(x - b[0], y - b[1]);
    let (extra_v,extra_a)=extra.unwrap_or((&[],&[]));
    ensure!(extra_v.len()==extra_a.len(),"passage roof sky attributes");
    charge(work,(v.len()+extra_v.len())as u64)?;
    Ok(v.iter()
        .zip(a).chain(extra_v.iter().zip(extra_a))
        .map(|(p, a)| {
            if p.normal[1] > 0.5 {
                return 1.;
            }
            let x = f64::from(p.position[0]);
            let y = -f64::from(p.position[2]);
            let h = if a[2] > 0. {
                f64::from(a[1])
            } else {
                (f64::from(p.position[1]) - terrain(x, y)).max(0.)
            };
            let g = field.at(
                [b[0], b[1]],
                x + f64::from(p.normal[0]) * 1.2,
                y - f64::from(p.normal[2]) * 1.2,
            );
            let t = (h / 18.).min(1.);
            (g + (1. - g) * t * t * (3. - 2. * t)) as f32
        })
        .collect())
}
