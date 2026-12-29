// Colour HSL/sRGB conversion, Euler yaw and Matrix4 arithmetic derive from
// Three.js r187, copyright 2010-2026 Three.js Authors, MIT; retained notice:
// rust/third_party/three/LICENSE. Placement and source draw order are game code.
use super::placement::{CONIFER, SHRUB};
use super::{Budget, Environment, Error, Instances, Random, Room, Tree};
const PALETTES: &[&[u32]] = &[
    &[0x5a7c38, 0x4a6a30, 0x6a8c40],
    &[0x6f9440, 0x7f9c45, 0x5f8638],
    &[0x7f9a52, 0x8ea85c, 0x74924a],
    &[0x5a7a38, 0x68883e, 0x779646, 0x4e6c3a],
    &[0x3f5e3a, 0x34523a, 0x4a6842],
];
fn linear(hex: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| {
        let c = ((hex >> shift) & 255) as f64 / 255.;
        if c < 0.04045 {
            c * 0.0773993808
        } else {
            (c * 0.9478672986 + 0.0521327014).powf(2.4)
        }
    })
}
fn hue(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0. {
        t += 1.;
    }
    if t > 1. {
        t -= 1.;
    }
    if t < 1. / 6. {
        p + (q - p) * 6. * t
    } else if t < 0.5 {
        q
    } else if t < 2. / 3. {
        p + (q - p) * 6. * (2. / 3. - t)
    } else {
        p
    }
}
fn offset(colour: [f64; 3], light: f64) -> [f64; 3] {
    let [r, g, b] = colour;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (min + max) / 2.;
    let (mut h, s) = if min == max {
        (0., 0.)
    } else {
        let delta = max - min;
        let s = if l <= 0.5 {
            delta / (max + min)
        } else {
            delta / (2. - max - min)
        };
        let h = if max == r {
            (g - b) / delta + if g < b { 6. } else { 0. }
        } else if max == g {
            (b - r) / delta + 2.
        } else {
            (r - g) / delta + 4.
        };
        (h / 6., s)
    };
    h = ((h % 1.) + 1.) % 1.;
    let s = s.clamp(0., 1.);
    let l = (l + light).clamp(0., 1.);
    if s == 0. {
        [l; 3]
    } else {
        let p = if l <= 0.5 {
            l * (1. + s)
        } else {
            l + s - (l * s)
        };
        let q = 2. * l - p;
        [hue(q, p, h + 1. / 3.), hue(q, p, h), hue(q, p, h - 1. / 3.)]
    }
}
fn photo_tint(colour: [f64; 3], seen: [f64; 3]) -> [f64; 3] {
    let sum = (seen[0] + seen[1] + seen[2]).max(1.);
    let light = (sum / 127.).powf(0.5);
    let mut d = std::array::from_fn::<_, 3, _>(|k| seen[k] / sum - [46., 47., 34.][k] / 127.);
    if d[2] > 0. {
        d[2] *= (d[0] / 0.02).clamp(0., 1.);
    }
    d[0] = d[0].max(-0.03);
    d[1] -= d[0] + d[1] + d[2];
    let most = d.iter().map(|v| v.abs()).fold(0., f64::max);
    if most > 0.08 {
        for v in &mut d {
            *v = *v * 0.08 / most;
        }
    }
    let own = colour[0] + colour[1] + colour[2];
    let share = std::array::from_fn::<_, 3, _>(|k| (colour[k] / own + 2.5 * d[k]).max(0.04));
    let total = share[0] + share[1] + share[2];
    share.map(|v| v / total * own * light.clamp(0.55, 1.5))
}
fn matrix(x: f64, h: f64, y: f64, turn: f64, scale: [f64; 3]) -> [f64; 16] {
    // Source XYZ Euler(0,turn,0) followed by Matrix4.compose. Do not replace with
    // sin/cos(turn): the quaternion's intermediate rounding and zero signs matter.
    let c1 = 1.;
    let c2 = (turn / 2.).cos();
    let c3 = 1.;
    let s1 = 0.;
    let s2 = (turn / 2.).sin();
    let s3 = 0.;
    let qx = s1 * c2 * c3 + c1 * s2 * s3;
    let qy = c1 * s2 * c3 - s1 * c2 * s3;
    let qz = c1 * c2 * s3 + s1 * s2 * c3;
    let qw = c1 * c2 * c3 - s1 * s2 * s3;
    let x2 = qx + qx;
    let y2 = qy + qy;
    let z2 = qz + qz;
    let xx = qx * x2;
    let xy = qx * y2;
    let xz = qx * z2;
    let yy = qy * y2;
    let yz = qy * z2;
    let zz = qz * z2;
    let wx = qw * x2;
    let wy = qw * y2;
    let wz = qw * z2;
    let [sx, sy, sz] = scale;
    [
        (1. - (yy + zz)) * sx,
        (xy + wz) * sx,
        (xz - wy) * sx,
        0.,
        (xy - wz) * sy,
        (1. - (xx + zz)) * sy,
        (yz + wx) * sy,
        0.,
        (xz + wy) * sz,
        (yz - wx) * sz,
        (1. - (xx + yy)) * sz,
        0.,
        x,
        h,
        -y,
        1.,
    ]
}
pub(super) fn compose(
    trees: Vec<Tree>,
    mut random: Random,
    environment: &mut impl Environment,
    budget: &mut Budget,
    perennials:Vec<super::Plant>,
) -> Result<Instances, Error> {
    let n = trees.len();
    let mut grouped = budget.vector(n)?;
    let mut counts = [0usize; 4];
    for (group, count) in counts.iter_mut().enumerate() {
        for tree in &trees {
            budget.take(1)?;
            if tree.group() == group {
                budget.push(&mut grouped, *tree, n)?;
                *count += 1;
            }
        }
    }
    let mut output = Instances {
        perennials: super::Perennials::new(perennials),
        matrices: budget.vector(n)?,
        colours: budget.vector(n)?,
        yearly: budget.vector(n)?,
        outlines: budget.vector(n)?,
        big: counts[1],
        shrubs: counts[2],
        conifers: counts[3],
        work: 0,
    };
    for tree in grouped {
        budget.take(64)?;
        let Tree {
            x,
            y,
            mut radius,
            kind,
            tall,
            measured,
            photo,
            outline,
            ..
        } = tree;
        let mut h = if kind == SHRUB {
            0.
        } else {
            radius * (1.6 + random.next_unit() * 0.6) * tall
        };
        let mut deep = if kind == SHRUB {
            0.49 + super::value_noise(x,y,7.,0x617b)? * 0.72 + random.next_unit() * 0.12
        } else {
            (0.85 + random.next_unit() * 0.3) * tall
        };
        let above = if kind == CONIFER { 1.4 } else { 0.75 };
        if kind == SHRUB {
            if tree.flowering{deep*=0.72;}
            if let Some(top)=measured {deep=top.max(0.1)/((above+0.37)*radius);}
            h=0.37*deep*radius;
        } else if let Some(measured) = measured {
            deep = deep
                .max(measured * if kind == CONIFER { 0.35 } else if tree.ginkgo { 0.42 } else { 0.27 } / (above * radius))
                .min(1.8);
            h = (measured - above * deep * radius).max(0.5 * radius);
        }
        let top = h + radius * deep * above;
        budget.take(1)?;
        let room = match environment.room(x, y)? {
            Room::NoDeck => f64::INFINITY,
            Room::Clearance(v) if v.is_finite() && v > 0. => v,
            _ => return Err(Error::Room),
        };
        let fit = ((room - 0.5) / top).min(1.);
        if fit < 1. {
            let factor = if fit < 0.35 { 0. } else { fit };
            radius *= factor;
            h *= factor;
        }
        let turn = random.next_unit() * std::f64::consts::PI;
        let mut own_outline = [0f32; 8];
        if let Some(outline) = outline {
            for (j, out) in own_outline.iter_mut().enumerate() {
                let t = (((j as f64 + turn / (2. * std::f64::consts::PI) * 8.) % 8.) + 8.) % 8.;
                let k = t.floor() as usize;
                let f = t - k as f64;
                *out = ((outline[k] * (1. - f) + outline[(k + 1) % 8] * f) / 100.) as f32;
            }
        } else {
            for out in &mut own_outline {
                *out = (0.9 + random.next_unit() * 0.2) as f32;
            }
        }
        let w = radius * (0.9 + random.next_unit() * 0.2);
        let scale = [w, radius * deep, radius * (0.9 + random.next_unit() * 0.2)];
        let mut matrix = matrix(x, h, y, turn, scale);
        budget.take(1)?;
        let ground = environment.height(x, y)?;
        if !ground.is_finite() || ground.abs() > 1e6 {
            return Err(Error::Height);
        }
        matrix[13] += ground;
        let palette = PALETTES[kind as usize];
        let mut colour = offset(
            linear(palette[(random.next_unit() * palette.len() as f64).floor() as usize]),
            (random.next_unit() - 0.5) * 0.05,
        );
        if let Some(photo) = photo {
            colour = photo_tint(colour, photo);
        }
        let mut own = Random::new(lattice_seed_year(x, y));
        let year = if tree.flowering {2.+own.next_unit()*0.98} else if tree.birch { 1.75 } else if tree.ginkgo { super::GINKGO_YEAR } else if kind == CONIFER || tree.evergreen || own.next_unit() < [0., 0., 0., 0.4][kind as usize] {
            1.
        } else {
            (if kind == 2 { 2. } else { 0. }) + own.next_unit() * 0.98
        };
        // The typed yearly array rounds once on initial assignment, then source +=
        // reads that Float32 before adding the packed integral trunk span.
        let mut year = year as f32;
        if (kind == 1 || kind == 2) && radius > 0. {
            let steps = ((h / (radius * deep) / (1. / 128.)) + 0.5)
                .floor()
                .min(4095.);
            year = (year as f64 + 4. * steps) as f32;
        }
        let matrix = matrix.map(|v| v as f32);
        let colour = colour.map(|v| v as f32);
        if matrix
            .iter()
            .chain(&colour)
            .chain(&own_outline)
            .any(|v| !v.is_finite())
            || !year.is_finite()
        {
            return Err(Error::Invalid);
        }
        budget.push(&mut output.matrices, matrix, n)?;
        budget.push(&mut output.colours, colour, n)?;
        budget.push(&mut output.yearly, year, n)?;
        budget.push(&mut output.outlines, own_outline, n)?;
    }
    output.work = budget.work;
    Ok(output)
}
fn lattice_seed_year(x: f64, y: f64) -> u32 {
    ((x * 8.).floor() as i32 as u32).wrapping_mul(73856093)
        ^ ((y * 8.).floor() as i32 as u32).wrapping_mul(19349663)
}
