//! Source underground.ts Track.strip and BoxGeometry train, prepared cold once
//! per genuine network. Geometry has no ground/terrain guess or actor identity.
use super::ModelIdentity;
use anyhow::{Context, Result, ensure};
use sop_core::{
    metro_trip::{CAR, DEPTH, Network, TUBE, Track},
    network::GraphMemory,
};
use std::{mem::size_of, sync::Arc};
pub const MAX_BYTES: usize = 8 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
}
pub struct LineGeometry {
    pub tunnels: Vec<Vertex>,
    pub train: Vec<Vertex>,
}
pub struct PreparedMetroRide {
    network: Arc<Network>,
    lines: Vec<LineGeometry>,
    earth: Vec<Vertex>,
    identity: ModelIdentity,
    bytes: usize,
    _memory: GraphMemory,
}
fn colour(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 255) as u8,
        ((hex >> 8) & 255) as u8,
        (hex & 255) as u8,
    ]
    .map(crate::linear)
}
fn specs(
    network: &Network,
    line: usize,
    mut add: impl FnMut(f64, f64, f64, f64, f64, [f32; 3]) -> Result<()>,
) -> Result<()> {
    let l = &network.lines()[line];
    let track = &l.track;
    if let Some(rail) = &l.rail {
        for &[a,b] in &rail.tunnels {
            add(9., 0., -0.4, a,b,colour(0x7f7b74))?;
            for w in [-4.5,4.5] {add(0.5,w,3.,a,b,colour(0x4b4843))?;}
            add(3.,0.,-0.3,a,b,colour(0x524e49))?;
            for r in [-0.72,0.72] {add(0.3,r,0.15,a,b,colour(0xaaa7a0))?;}
        }
        return Ok(());
    }
    for s in [-TUBE, TUBE] {
        add(5.6, s, 0., 0., track.length(), colour(0x7f7b74))?;
        for w in [-2.9, 2.9] {
            add(0.5, s + w, 2.5, 0., track.length(), colour(0x4b4843))?;
        }
        add(2.6, s, 0.05, 0., track.length(), colour(0x524e49))?;
        for r in [-0.72, 0.72] {
            add(0.3, s + r, 0.3, 0., track.length(), colour(0xaaa7a0))?;
        }
    }
    for stop in &l.stops {
        let d = stop.distance;
        add(2. * TUBE - 3.2, 0., 1., d - 50., d + 50., colour(0xc2bbae))?;
        for s in [-1., 1.] {
            add(
                0.35,
                s * (TUBE - 1.8),
                1.02,
                d - 50.,
                d + 50.,
                colour(0xe6dfc9),
            )?;
            add(
                1.4,
                s * (TUBE + 3.2),
                4.,
                d - 60.,
                d + 60.,
                colour(l.colour),
            )?;
        }
    }
    Ok(())
}
fn strip_count(track: &Track, from: f64, to: f64) -> usize {
    (track
        .stations()
        .iter()
        .filter(|&&d| d > from && d < to)
        .count()
        + 1)
        * 6
}
#[allow(clippy::too_many_arguments)] // Source Track.strip's five coordinates plus writer/track/colour.
fn strip(
    out: &mut Vec<Vertex>,
    track: &Track,
    w: f64,
    side: f64,
    y: f64,
    from: f64,
    to: f64,
    colour: [f32; 3],
    portal: Option<usize>,
) -> Result<()> {
    let mut previous_d = from;
    let mut previous: Option<[[f32; 3]; 2]> = None;
    for d in std::iter::once(from)
        .chain(
            track
                .stations()
                .iter()
                .copied()
                .filter(|&d| d > from && d < to),
        )
        .chain(std::iter::once(to))
    {
        let a = track.point(d, side - w / 2.)?;
        let b = track.point(d, side + w / 2.)?;
        let now = [
            [a.x as f32, y as f32, -a.y as f32],
            [b.x as f32, y as f32, -b.y as f32],
        ];
        if let Some(p) = previous {
            for (k,position) in [p[0], now[0], p[1], p[1], now[0], now[1]].into_iter().enumerate() {
                // All strip normals are up. The railway shader uses X and Z
                // for the portal pair and distance fraction before restoring up.
                let normal = portal.map_or([0.,1.,0.], |id| {
                    let along = if matches!(k,0|2|3) {previous_d} else {d};
                    [id as f32,1.,((along-from)/(to-from).max(f64::EPSILON)) as f32]
                });
                out.push(Vertex {
                    position,
                    normal,
                    colour,
                });
            }
        }
        previous_d = d;
        previous = Some(now);
    }
    Ok(())
}
fn box_part(out: &mut Vec<Vertex>, l: f64, h: f64, w: f64, y: f64, colour: [f32; 3]) {
    let faces = [
        (
            [l / 2., y, 0.],
            [0., 0., -w / 2.],
            [0., h / 2., 0.],
            [1., 0., 0.],
        ),
        (
            [-l / 2., y, 0.],
            [0., 0., w / 2.],
            [0., h / 2., 0.],
            [-1., 0., 0.],
        ),
        (
            [0., y + h / 2., 0.],
            [l / 2., 0., 0.],
            [0., 0., -w / 2.],
            [0., 1., 0.],
        ),
        (
            [0., y - h / 2., 0.],
            [l / 2., 0., 0.],
            [0., 0., w / 2.],
            [0., -1., 0.],
        ),
        (
            [0., y, w / 2.],
            [l / 2., 0., 0.],
            [0., h / 2., 0.],
            [0., 0., 1.],
        ),
        (
            [0., y, -w / 2.],
            [-l / 2., 0., 0.],
            [0., h / 2., 0.],
            [0., 0., -1.],
        ),
    ];
    for (c, u, v, n) in faces {
        let p = |a: f64, b: f64| std::array::from_fn(|i| (c[i] + a * u[i] + b * v[i]) as f32);
        let q = [p(-1., -1.), p(1., -1.), p(-1., 1.), p(1., 1.)];
        for i in [0, 1, 2, 2, 1, 3] {
            out.push(Vertex {
                position: q[i],
                normal: n,
                colour,
            });
        }
    }
}
pub const RAIL_VERTICES: usize = (9+8+9)*36;
fn rail_cars(out: &mut Vec<Vertex>) {
    use sop_core::rail_ride::CAR as L;
    for cab in [1.,0.,-1.] {
        let mut part = |l,h,w,y,x:f64,c| {
            let start=out.len();
            box_part(out,l,h,w,y,colour(c));
            for v in &mut out[start..] {v.position[0]+=x as f32;}
        };
        part(L-0.8,4.1,2.82,2.45,0.,0xe9ecee);
        part(L-0.76,0.5,2.86,0.95,0.,0x1f4f9c);
        for y in [1.85,3.35] {part(L-4.4,0.7,2.86,y,0.,0x22282e);}
        part(L-1.6,0.2,2.6,4.58,0.,0x7b8186);
        for x in [L/4.,-L/4.] {part(3.2,0.45,1.7,4.85,x,0xa9aeb2);}
        if cab == 0. {part(2.6,0.35,1.5,4.85,0.,0x22282e);}
        else {
            part(0.5,1.5,2.6,3.4,cab*(L/2.-0.55),0x22282e);
            part(1.6,0.22,2.4,4.6,cab*(L/2.-1.3),0x22282e);
        }
    }
}
impl PreparedMetroRide {
    pub fn prepare(network: Arc<Network>) -> Result<Self> {
        let mut count = 0usize;
        for line in 0..network.lines().len() {
            specs(&network, line, |_, _, _, from, to, _| {
                count = count
                    .checked_add(strip_count(&network.lines()[line].track, from, to))
                    .context("Metro geometry overflow")?;
                Ok(())
            })?;
        }
        let vertices = count
            .checked_add(network.lines().iter().map(|l| if l.rail.is_some(){RAIL_VERTICES}else{144}).sum::<usize>() + 72 * 3)
            .context("Metro geometry overflow")?;
        let bytes = size_of::<Self>()
            + 2 * size_of::<usize>()
            + network.lines().len() * size_of::<LineGeometry>()
            + vertices * size_of::<Vertex>();
        ensure!(
            bytes <= MAX_BYTES,
            "Metro geometry exceeds bounded source bank"
        );
        // Exact strip counts reserve output before any allocation. No growing/copying
        // mesh staging, terrain pin, source tile or second budget allowance.
        let memory = network.budget().reserve_memory(bytes)?;
        let mut lines = Vec::new();
        lines.try_reserve_exact(network.lines().len())?;
        for line in 0..network.lines().len() {
            let mut n = 0usize;
            specs(&network, line, |_, _, _, from, to, _| {
                n += strip_count(&network.lines()[line].track, from, to);
                Ok(())
            })?;
            let mut tunnels = Vec::new();
            tunnels.try_reserve_exact(n)?;
            specs(&network, line, |w, s, y, from, to, c| {
                strip(
                    &mut tunnels,
                    &network.lines()[line].track,
                    w,
                    s,
                    y,
                    from,
                    to,
                    c,
                    network.lines()[line].rail.as_ref().and_then(|r| r.tunnels.iter().position(|v| *v == [from,to])),
                )
            })?;
            ensure!(
                tunnels.len() == n && tunnels.capacity() == n,
                "Metro exact strip allocation"
            );
            let mut train = Vec::new();
            if network.lines()[line].rail.is_some() {
                train.try_reserve_exact(RAIL_VERTICES)?;
                rail_cars(&mut train);
                ensure!(train.len()==RAIL_VERTICES && train.capacity()==RAIL_VERTICES,"rail body count");
                lines.push(LineGeometry {tunnels,train});
                continue;
            }
            train.try_reserve_exact(144)?;
            box_part(&mut train, CAR - 1., 2.9, 2.7, 1.95, colour(0xd6d9db));
            box_part(
                &mut train,
                CAR - 0.96,
                0.45,
                2.74,
                1.3,
                colour(network.lines()[line].colour),
            );
            box_part(&mut train, CAR - 1.8, 0.8, 2.74, 2.45, colour(0x262b30));
            box_part(&mut train, CAR - 2.2, 0.3, 2.1, 3.5, colour(0x979ca0));
            ensure!(train.capacity() == 144, "Metro exact box allocation");
            lines.push(LineGeometry { tunnels, train });
        }
        let mut earth = Vec::new();
        earth.try_reserve_exact(72 * 3)?;
        for i in 0..72 {
            let point = |i: usize| {
                let a = i as f64 / 72. * std::f64::consts::TAU;
                [a.cos() as f32, DEPTH as f32, -a.sin() as f32]
            };
            for position in [[0., DEPTH as f32, 0.], point(i), point(i + 1)] {
                earth.push(Vertex {
                    position,
                    normal: [0., 1., 0.],
                    colour: [0.23, 0.19, 0.15],
                });
            }
        }
        ensure!(
            earth.capacity() == 216 && lines.capacity() == network.lines().len(),
            "Metro exact bank allocation"
        );
        ensure!(
            lines
                .iter()
                .flat_map(|l| l.tunnels.iter().chain(&l.train))
                .chain(&earth)
                .all(|v| v
                    .position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.colour)
                    .all(|x| x.is_finite())),
            "Metro finite geometry"
        );
        Ok(Self {
            network,
            lines,
            earth,
            identity: ModelIdentity(Arc::new(())),
            bytes,
            _memory: memory,
        })
    }
    pub fn network(&self) -> &Arc<Network> {
        &self.network
    }
    pub fn lines(&self) -> &[LineGeometry] {
        &self.lines
    }
    pub fn earth(&self) -> &[Vertex] {
        &self.earth
    }
    pub fn identity(&self) -> ModelIdentity {
        self.identity.clone()
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
}
