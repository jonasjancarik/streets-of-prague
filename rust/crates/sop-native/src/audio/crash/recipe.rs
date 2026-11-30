//! Exact source playCrash control recipe, with fixed retained descriptors. DSP is
//! separately qualified before these descriptors can enter an audible facade.
use super::{Error, Kind, Mix, recordings::Name};
pub const PARTS: usize = 128;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    Lowpass,
    Highpass,
    Bandpass,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Destination {
    Air,
    Blow,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Part {
    Grain {
        at: f64,
        level: f64,
        filter: Filter,
        hz: f64,
        q: f64,
        len: f64,
        rise: f64,
        rate: f64,
        offset: f64,
        dest: Destination,
    },
    Tone {
        at: f64,
        level: f64,
        from: f64,
        to: f64,
        len: f64,
        drop: f64,
        dest: Destination,
    },
    Clip {
        at: f64,
        level: f64,
        name: Name,
        rate: f64,
        last: f64,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    parts: [Option<Part>; PARTS],
    count: usize,
    pub end: f64,
    pub selected: Name,
    pub recorded: bool,
    pub top: f64,
}
impl Recipe {
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        self.parts[..self.count].iter().map(|p| p.as_ref().unwrap())
    }
    pub fn count(&self) -> usize {
        self.count
    }
}
fn draw(random: &mut impl FnMut() -> f64) -> Result<f64, Error> {
    let v = random();
    if (0.0..1.0).contains(&v) {
        Ok(v)
    } else {
        Err(Error::Random)
    }
}
fn pick(kind: Kind, hard: f64) -> (&'static [Name], f64) {
    use Name::*;
    const CARS: &[Name] = &[Car1, Car2, Car3];
    const BUMPS: &[Name] = &[Bump1, Bump2, Bump3, Door];
    let rows: &[(f64, &[Name])] = match kind {
        Kind::Car => &[(0.45, CARS), (0.12, &[Mid, Car1, Car2, Car3]), (0.0, BUMPS)],
        Kind::Wall => &[(0.45, CARS), (0.12, &[Mid, Car2]), (0.0, BUMPS)],
        Kind::Tram => &[(0.35, &[Heavy, Car2]), (0.12, &[Heavy]), (0.0, &[Door])],
        Kind::Post => &[(0.6, &[Metal, Car1]), (0.12, &[Metal]), (0.0, &[Door])],
        Kind::Rail => &[(0.5, &[Metal, Car3]), (0.12, &[Metal]), (0.0, &[Door])],
        Kind::Fence => &[(0.12, &[Plastic]), (0.0, &[Bump1, Bump2])],
        Kind::Hedge => &[(0.0, &[Body2])],
        Kind::Person => &[(0.3, &[Body1]), (0.0, &[Body2])],
        Kind::Bin => &[(0.3, &[Metal]), (0.0, &[Door, Bump2])],
        Kind::Container => &[(0.3, &[Metal, Plastic]), (0.0, &[Door])],
        Kind::Timber => &[(0.3, &[Plastic]), (0.0, &[Bump1, Bump3])],
        Kind::Bottles => &[(0.2, &[Plastic]), (0.0, &[Door])],
        Kind::Panel => &[(0.3, &[Plastic, Metal]), (0.0, &[Bump2])],
    };
    let row = rows.iter().position(|(from, _)| hard >= *from).unwrap();
    let (from, names) = rows[row];
    let soft = if row > 0 && from > 0.0 {
        0.6 + 0.4 * ((hard - from) / (rows[row - 1].0 - from)).min(1.0)
    } else {
        1.0
    };
    (names, soft)
}
struct Builder<R> {
    recipe: Recipe,
    random: R,
}
impl<R: FnMut() -> f64> Builder<R> {
    fn push(&mut self, p: Part, end: f64) -> Result<(), Error> {
        if self.recipe.count == PARTS {
            return Err(Error::PartsFull);
        }
        self.recipe.parts[self.recipe.count] = Some(p);
        self.recipe.count += 1;
        self.recipe.end = self.recipe.end.max(end);
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Literal source grain parameters preserve exact source recipe ordering"
    )]
    fn grain(
        &mut self,
        at: f64,
        level: f64,
        filter: Filter,
        hz: f64,
        q: f64,
        len: f64,
        rise: f64,
        dest: Destination,
    ) -> Result<(), Error> {
        if level <= 1e-4 {
            return Ok(());
        }
        let rate = f64::from((0.85 + draw(&mut self.random)? * 0.3) as f32);
        let offset = draw(&mut self.random)? * 1.5;
        self.push(
            Part::Grain {
                at,
                level,
                filter,
                hz,
                q,
                len,
                rise,
                rate,
                offset,
                dest,
            },
            at + rise + len + 0.02,
        )
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Literal source tone parameters preserve exact source recipe ordering"
    )]
    fn tone(
        &mut self,
        at: f64,
        level: f64,
        from: f64,
        to: f64,
        len: f64,
        dest: Destination,
        drop: f64,
    ) -> Result<(), Error> {
        if level <= 1e-4 {
            return Ok(());
        }
        self.push(
            Part::Tone {
                at,
                level,
                from,
                to,
                len,
                drop,
                dest,
            },
            at + len + 0.02,
        )
    }
    fn blow_and_crunch(&mut self, m: Mix, loud: f64, t: f64) -> Result<(), Error> {
        use Destination::*;
        use Filter::*;
        let hard = m.hard;
        let pitch = m.pitch;
        let thud = loud * m.thud;
        let len = if m.dull {
            0.07 + 0.1 * hard
        } else {
            0.1 + 0.22 * hard
        };
        self.grain(
            t,
            thud * if m.dull { 0.1 } else { 0.1 + 0.25 * hard },
            Highpass,
            1800.0,
            0.7,
            0.012,
            0.0005,
            Blow,
        )?;
        self.grain(
            t,
            thud * 1.6,
            Lowpass,
            if m.dull { 220.0 * pitch } else { 320.0 * pitch },
            1.1,
            len,
            0.002,
            Blow,
        )?;
        self.grain(
            t,
            thud * 1.5,
            Bandpass,
            if m.dull { 130.0 * pitch } else { 170.0 * pitch },
            1.4,
            len * 0.7,
            0.002,
            Blow,
        )?;
        self.grain(
            t + 0.004,
            thud * 0.5,
            Bandpass,
            if m.dull {
                380.0 * pitch
            } else {
                (520.0 + 260.0 * hard) * pitch
            },
            1.0,
            len * 0.45,
            0.002,
            Blow,
        )?;
        self.tone(
            t,
            thud * 0.65,
            if m.dull { 120.0 * pitch } else { 150.0 * pitch },
            if m.dull { 50.0 * pitch } else { 46.0 * pitch },
            len * 0.9,
            Blow,
            0.12,
        )?;
        if !m.dull && hard > 0.3 {
            self.grain(
                t + 0.02,
                thud * 0.7 * hard,
                Lowpass,
                140.0 * pitch,
                0.9,
                0.18 + 0.3 * hard,
                0.03,
                Blow,
            )?;
        }
        let crunch = loud * m.crunch;
        if crunch > 1e-4 {
            self.grain(
                t,
                crunch * 0.45,
                Bandpass,
                1500.0 * pitch,
                0.8,
                m.length * 0.45,
                0.004,
                Air,
            )?;
            self.grain(
                t,
                crunch * 0.5,
                Bandpass,
                420.0 * pitch,
                0.9,
                m.length * 0.35,
                0.003,
                Air,
            )?;
            let n = (3.0 + 15.0 * hard).round() as usize;
            for i in 0..n {
                let u = i as f64 / n as f64;
                let at = t + 0.004 + m.length * 0.6 * u * u + draw(&mut self.random)? * 0.01;
                let level = crunch * (1.0 - 0.65 * u) * (0.45 + 0.55 * draw(&mut self.random)?);
                let hz = (700.0 + draw(&mut self.random)? * 2800.0) * pitch;
                let q = 1.5 + draw(&mut self.random)? * 3.0;
                let len = 0.012 + draw(&mut self.random)? * 0.05;
                self.grain(at, level, Bandpass, hz, q, len, 0.002, Air)?;
            }
        }
        Ok(())
    }
}
pub fn build(
    m: Mix,
    loud: f64,
    top: f64,
    t: f64,
    durations: &[Option<f64>; 13],
    mut random: impl FnMut() -> f64,
) -> Result<Recipe, Error> {
    if ![
        m.hit, m.thud, m.crunch, m.ring, m.glass, m.rustle, m.hz, m.decay, m.length, m.hard,
        m.pitch, m.duck, loud, top, t,
    ]
    .into_iter()
    .all(f64::is_finite)
        || !(0.0..=1.0).contains(&m.hard)
        || loud <= 0.0
        || loud > 1.0
        || top <= 0.0
        || top > 22050.0
        || t < 0.0
        || durations
            .iter()
            .flatten()
            .any(|v| !v.is_finite() || *v <= 0.0 || *v > 4.0)
    {
        return Err(Error::Invalid);
    }
    let (names, soft) = pick(m.kind, m.hard);
    let selected = names[(draw(&mut random)? * names.len() as f64).floor() as usize];
    let recorded = durations[selected as usize].is_some();
    let mut b = Builder {
        recipe: Recipe {
            parts: [None; PARTS],
            count: 0,
            end: t,
            selected,
            recorded,
            top,
        },
        random,
    };
    if let Some(duration) = durations[selected as usize] {
        let level = loud * m.hit * soft * selected.level();
        let rate = f64::from((m.pitch * (0.94 + draw(&mut b.random)? * 0.12)) as f32);
        let last = (duration / rate).min(0.35 + 2.2 * m.hard);
        b.push(
            Part::Clip {
                at: t,
                level,
                name: selected,
                rate,
                last,
            },
            t + last + 0.02,
        )?;
    } else {
        b.blow_and_crunch(m, loud, t)?;
    }
    let over = if recorded { 0.5 } else { 1.0 };
    let ring = loud * m.ring * over;
    if ring > 1e-4 && m.hz > 0.0 {
        let clear = if m.decay > 0.8 { 0.5 } else { 0.15 };
        for (ratio, level, keep) in [
            (1.0, 1.0, 1.0),
            (1.59, 0.6, 0.8),
            (2.37, 0.4, 0.6),
            (3.41, 0.25, 0.45),
        ] {
            let f = m.hz * ratio * (0.97 + draw(&mut b.random)? * 0.06);
            let q = 18.0 + draw(&mut b.random)? * 10.0;
            b.grain(
                t + 0.002,
                ring * level * 2.6,
                Filter::Bandpass,
                f,
                q,
                m.decay * keep,
                0.003,
                Destination::Air,
            )?;
            b.tone(
                t + 0.002,
                ring * level * clear,
                f,
                f * 0.995,
                m.decay * keep * 0.7,
                Destination::Air,
                0.6,
            )?;
        }
    }
    let glass = loud * m.glass * over;
    if glass > 1e-4 {
        b.grain(
            t + 0.006,
            glass * 0.9,
            Filter::Highpass,
            3800.0,
            0.7,
            0.07,
            0.001,
            Destination::Air,
        )?;
        let n = (6.0 + 22.0 * (m.glass / 0.35).min(1.0)).round() as usize;
        for _ in 0..n {
            let u = draw(&mut b.random)?;
            let at = t + 0.03 + 0.9 * u.powf(1.8) * (0.5 + 0.5 * m.hard);
            let f = 2600.0 + draw(&mut b.random)? * 5200.0;
            let level = glass * 0.22 * (0.3 + 0.7 * draw(&mut b.random)?) * (1.0 - 0.6 * u);
            let len = 0.02 + draw(&mut b.random)? * 0.05;
            b.tone(at, level, f, f, len, Destination::Air, 0.6)?;
            let len = 0.015 + draw(&mut b.random)? * 0.03;
            b.tone(
                at,
                level * 0.5,
                f * 1.47,
                f * 1.47,
                len,
                Destination::Air,
                0.6,
            )?;
        }
        if m.hard > 0.6 {
            for _ in 0..5 {
                let at = t + 0.35 + draw(&mut b.random)? * 0.8;
                let level = glass * 0.25 * (0.4 + 0.6 * draw(&mut b.random)?);
                let hz = 800.0 + draw(&mut b.random)? * 1400.0;
                let len = 0.03 + draw(&mut b.random)? * 0.04;
                b.grain(
                    at,
                    level,
                    Filter::Bandpass,
                    hz,
                    2.0,
                    len,
                    0.002,
                    Destination::Air,
                )?;
            }
        }
    }
    let rustle = loud * m.rustle;
    if rustle > 1e-4 {
        b.grain(
            t,
            rustle,
            Filter::Bandpass,
            2600.0,
            0.6,
            0.2 + 0.4 * m.hard,
            0.02,
            Destination::Air,
        )?;
    }
    Ok(b.recipe)
}
pub fn saturate() -> [f32; 1025] {
    std::array::from_fn(|i| {
        let x = i as f64 / 1024.0 * 2.0 - 1.0;
        ((1.6 * x + 0.15 * x * x).tanh() / 1.75f64.tanh()) as f32
    })
}
