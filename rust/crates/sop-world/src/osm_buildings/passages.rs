//! Source map/passageOpenings.ts. Carry parent weights through every plane
//! so the f64 collision stream and all presentation channels share one cut.
use super::{Work, geometry::Output};
use anyhow::{Result, ensure};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Section {
    ax: f64,
    ay: f64,
    dx: f64,
    dy: f64,
    half: f64,
    start: f64,
    end: f64,
    h: f64,
    slope: f64,
    spring: f64,
    rise: f64,
    top: f64,
    pub(super) min_x: f64,
    pub(super) min_y: f64,
    pub(super) max_x: f64,
    pub(super) max_y: f64,
}
type V = [f64; 5];
type Polygon = Vec<V>;
impl Section {
    pub(crate) fn middle(&self) -> [f64; 2] {
        let along = (self.start + self.end) / 2.;
        [self.ax + self.dx * along, self.ay + self.dy * along]
    }
    pub(crate) fn valid(&self) -> bool {
        let Self {
            ax,
            ay,
            dx,
            dy,
            half,
            start,
            end,
            h,
            slope,
            spring,
            rise,
            top,
            min_x,
            min_y,
            max_x,
            max_y,
        } = *self;
        [
            ax, ay, dx, dy, half, start, end, h, slope, spring, rise, top, min_x, min_y, max_x,
            max_y,
        ]
        .iter()
        .all(|n| n.is_finite() && n.abs() < 1e6)
            && (dx * dx + dy * dy - 1.).abs() < 1e-6
            && start < end
            && min_x < max_x
            && min_y < max_y
            && half > 0.
            && half <= 1024. // reachPassages unions overlapping roads before cutting
            && rise >= 0.
            && spring > 0.
            && (top - spring - rise).abs() < 1e-6
    }
    fn distance(&self, v: V, k: usize) -> f64 {
        let x = v[0] - self.ax;
        let y = v[1] - self.ay;
        let along = x * self.dx + y * self.dy;
        let across = y * self.dx - x * self.dy;
        let z = v[2] - self.h - self.slope * along;
        match k {
            0 => along - self.start,
            1 => self.end - along,
            2 => self.half - across,
            3 => self.half + across,
            4 => z + 0.7,
            _ if self.rise == 0. => self.h + self.slope * along + self.spring - v[2],
            _ => {
                let angle = (k as f64 - 10.) * std::f64::consts::PI / 12.;
                self.half
                    - across * angle.sin()
                    - (z - self.spring) * self.half / self.rise * angle.cos()
            }
        }
    }
    pub(super) fn subtract(&self, poly: Polygon, out: &mut Vec<Polygon>, work: &mut Work<'_>) -> Result<()> {
        let mark = out.len();
        let mut inside = poly.clone();
        let planes = if self.rise == 0. { 6 } else { 16 };
        for k in 0..planes {
            work.take(inside.len() as u64)?;
            let dist = |v: &V| self.distance(*v, k);
            if inside.iter().map(dist).fold(f64::NEG_INFINITY, f64::max) < 0.00001 {
                out.truncate(mark);
                out.push(poly);
                return Ok(());
            }
            if inside.iter().all(|v| dist(v) >= -0.00001) {
                continue;
            }
            let mut next = Vec::new();
            let mut outside = Vec::new();
            // The input is convex. A plane adds at most two intersections.
            next.try_reserve_exact(inside.len() + 2)?;
            outside.try_reserve_exact(inside.len() + 2)?;
            for i in 0..inside.len() {
                let a = inside[i];
                let b = inside[(i + 1) % inside.len()];
                let da = dist(&a);
                let db = dist(&b);
                if da >= 0. {
                    next.push(a)
                } else {
                    outside.push(a)
                }
                if (da >= 0.) != (db >= 0.) {
                    let t = da / (da - db);
                    let cut = std::array::from_fn(|j| a[j] + t * (b[j] - a[j]));
                    next.push(cut);
                    outside.push(cut);
                }
            }
            if outside.len() >= 3 {
                out.push(outside);
            }
            inside = next;
        }
        Ok(())
    }
}

fn mix<const N: usize>(values: [[f32; N]; 3], v: V) -> [f32; N] {
    std::array::from_fn(|k| {
        let [a, b, c] = values.map(|p| f64::from(p[k]));
        (a + v[3] * (b - a) + v[4] * (c - a)) as f32
    })
}
impl Output {
    pub(super) fn cut_last(&mut self, work: &mut Work<'_>) -> Result<()> {
        let sections = work.sections;
        if sections.is_empty() {
            return Ok(());
        }
        let start = self.vertices.len() - 3;
        let vertices = std::array::from_fn::<_, 3, _>(|i| self.vertices[start + i]);
        let tri = vertices.map(|v| v.position.map(f64::from));
        let x0 = tri.map(|p| p[0]).into_iter().fold(f64::INFINITY, f64::min);
        let x1 = tri
            .map(|p| p[0])
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max);
        let y0 = tri.map(|p| -p[2]).into_iter().fold(f64::INFINITY, f64::min);
        let y1 = tri
            .map(|p| -p[2])
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max);
        let low = tri.map(|p| p[1]).into_iter().fold(f64::INFINITY, f64::min);
        let sloped = vertices[0].normal[1].abs() > 0.18;
        // Exact bucket order of first encounter, including coincident paths.
        let cell = |x: f64| (x / 12.).floor() as i32;
        let mut ids = Vec::new();
        let keys = sections.len() * size_of::<(i32, i32, usize)>();
        work.take(sections.len() as u64)?;
        for (i, s) in sections.iter().enumerate() {
            let a = s.slope * s.start;
            let b = s.slope * s.end;
            if x0 > s.max_x
                || x1 < s.min_x
                || y0 > s.max_y
                || y1 < s.min_y
                || low > s.h + a.max(b) + s.top
                || sloped && low > s.h + a.min(b) + s.spring - 0.1
            {
                continue;
            }
            if ids.is_empty() {
                work.phase(keys + 4096)?;
                ids.try_reserve_exact(sections.len())?;
            }
            ids.push((cell(x0.max(s.min_x)), cell(y0.max(s.min_y)), i));
        }
        if ids.is_empty() {
            return Ok(());
        }
        ids.sort_unstable();
        let original: [V; 3] = std::array::from_fn(|i| {
            [
                tri[i][0],
                -tri[i][2],
                tri[i][1],
                f64::from(i == 1),
                f64::from(i == 2),
            ]
        });
        let mut pieces = vec![original.to_vec()];
        for (_, _, id) in ids {
            let count = pieces
                .len()
                .checked_mul(16)
                .ok_or_else(|| anyhow::anyhow!("passage fragment count"))?;
            // Two adjacent generations and the current clipping pair. Each
            // convex remainder can grow by at most one corner per plane.
            let bytes = pieces.iter().try_fold(
                keys + 4096 + pieces.capacity() * size_of::<Polygon>(),
                |n, p| {
                    let extra = 20 * (size_of::<Polygon>() + (p.capacity() + 18) * size_of::<V>());
                    n.checked_add(extra)
                        .ok_or_else(|| anyhow::anyhow!("passage scratch overflow"))
                },
            )?;
            work.phase(bytes)?;
            let mut out = Vec::new();
            out.try_reserve_exact(count)?;
            for poly in pieces {
                sections[id].subtract(poly, &mut out, work)?;
            }
            pieces = out;
            if pieces.is_empty() {
                break;
            }
        }
        if pieces.len() == 1 && pieces[0] == original {
            return Ok(());
        }
        let scratch = pieces.capacity() * size_of::<Polygon>()
            + pieces
                .iter()
                .map(|p| p.capacity() * size_of::<V>())
                .sum::<usize>();
        work.phase(scratch)?;
        work.held += scratch;
        let attrs = std::array::from_fn::<_, 3, _>(|i| self.attrs[start + i]);
        self.attrs.truncate(start);
        self.vertices.truncate(start);
        let [a, b, c] = self.physical.pop().expect("paired OSM parent");
        for poly in pieces {
            for pair in poly[1..].windows(2) {
                let [p, q, r] = [poly[0], pair[0], pair[1]];
                if ((q[3] - p[3]) * (r[4] - p[4]) - (q[4] - p[4]) * (r[3] - p[3])).abs() <= 1e-8 {
                    continue;
                }
                work.take(1)?;
                self.reserve(work)?;
                let physical: [[f64; 3]; 3] = [p, q, r].map(|v| {
                    std::array::from_fn(|j| a[j] + v[3] * (b[j] - a[j]) + v[4] * (c[j] - a[j]))
                });
                ensure!(
                    physical.iter().flatten().all(|x| x.is_finite()),
                    "passage cut contact"
                );
                self.physical.push(physical);
                for v in [p, q, r] {
                    self.vertices.push(crate::Vertex {
                        position: mix(vertices.map(|p| p.position), v),
                        normal: mix(vertices.map(|p| p.normal), v),
                        color: mix(vertices.map(|p| p.color), v),
                        uv: mix(vertices.map(|p| p.uv), v),
                    });
                    self.attrs.push(mix(attrs, v));
                }
            }
        }
        work.held -= scratch;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // beta-1fc762a18d6a, 87_39.passages.json.gz, sections 61 and 62.
    // These two adjoining sections alone cover the sedan's crossing.
    fn arkalycka(reverse: bool) -> [Section; 2] {
        let mut sections: [Section; 2] = serde_json::from_str(
            r#"[
            {"ax":4500.825053424358,"ay":-3182.8138861457855,
             "dx":-0.8748132746445078,"dy":-0.48446025069736437,
             "half":12.525,"start":-12.525,"end":4.822746313833215,
             "h":122.05045963503886,"slope":-0.01534452535200464,
             "minX":4477.818550928773,"maxX":4519.612553424358,
             "minY":-3203.937815034035,"maxY":-3164.0263861457856,
             "spring":2.9,"rise":1.9,"top":4.8},
            {"ax":4496.606050928774,"ay":-3185.150315034035,
             "dx":-0.8748132746445078,"dy":-0.48446025069736437,
             "half":12.525,"start":0,"end":4.822746313833215,
             "h":121.97645688195996,"slope":0.005942292624748447,
             "minX":4473.599548433189,"maxX":4515.393550928774,
             "minY":-3206.2742439222843,"maxY":-3166.362815034035,
             "spring":2.9,"rise":1.9,"top":4.8}
        ]"#,
        )
        .unwrap();
        for s in &mut sections {
            orient(s, reverse);
        }
        sections
    }

    fn orient(s: &mut Section, reverse: bool) {
        if reverse {
            (s.start, s.end) = (-s.end, -s.start);
            s.dx = -s.dx;
            s.dy = -s.dy;
            s.slope = -s.slope;
        }
        assert!(s.valid());
    }

    #[test]
    fn arkalycka_angled_cut_keeps_visual_and_physical_openings_aligned() -> Result<()> {
        // Use the two IPR parents 1005/1006 as inputs to the OSM cutter.
        // Production IPR instead consumes precomputed edits via Prepared::cut.
        let a = [4467.4, -3201.04, 132.94];
        let b = [4520.9, -3191.67, 121.96];
        let c = [4520.9, -3191.67, 132.94];
        let d = [4467.4, -3201.04, 121.96];
        for reverse in [false, true] {
            let sections = arkalycka(reverse);
            let mut work = Work {
                sections: &sections,
                available: 1024 * 1024,
                held: 0,
                peak: 0,
                work: 0,
                max_work: 10000,
                cancel: &|| false,
            };
            let mut out = Output::new(1, &mut work)?;
            for [p, q, r] in [[a, b, c], [b, a, d]] {
                out.tri(
                    p,
                    q,
                    r,
                    [[1.; 3]; 3],
                    [0., -1., 0.],
                    0.,
                    [250.; 2],
                    [-4436.16, 3319.33],
                    &mut work,
                )?;
            }
            assert_eq!(out.vertices.len(), out.physical.len() * 3);
            // Horizontal slice at body height. Source subtract with these
            // two sections gives a conservative subset of the full opening.
            let mut limits = [[f64::NEG_INFINITY, f64::INFINITY]; 2];
            for (physical, visual) in out.physical.iter().zip(out.vertices.chunks_exact(3)) {
                let shown = std::array::from_fn(|i| {
                    let [x, z, y] = visual[i].position.map(f64::from);
                    [x, -y, z]
                });
                for (bounds, tri) in limits.iter_mut().zip([*physical, shown]) {
                    let mut side = None;
                    for i in 0..3 {
                        let [x, _, z] = tri[i];
                        let [u, _, v] = tri[(i + 1) % 3];
                        if (z > 123.) == (v > 123.) {
                            continue;
                        }
                        let hit = x + (123. - z) * (u - x) / (v - z);
                        let left = hit < 4501.;
                        assert_eq!(*side.get_or_insert(left), left, "wall crosses the lane");
                        if left {
                            bounds[0] = bounds[0].max(hit);
                        } else {
                            bounds[1] = bounds[1].min(hit);
                        }
                    }
                }
            }
            for [lo, hi] in limits {
                assert!((lo - 4497.019828016793).abs() < 0.001);
                assert!((hi - 4505.962551052956).abs() < 0.001);
            }
        }
        Ok(())
    }

    // R1206A eastowner-1797662927135: native.log step 12236, tile (87,39)
    // generation 199, collider slot 1, face 30798. The three logged vertices
    // match packed lining face 31055 (257 earlier floor faces are skipped).
    const ARKALYCKA_PLINTH: [[f64; 3]; 3] = [
        [4499.752806965931, -3195.3390937813338, 122.09457390587572],
        [4502.609091575735, -3194.8109999467792, 122.15291591751216],
        [4502.609091575735, -3194.8109999467792, 122.78291591751216],
    ];

    #[test]
    fn arkalycka_raster_transition_stays_inside_the_same_cut_before_plinth_contact() {
        let [a, b, c] = ARKALYCKA_PLINTH;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        // aperture.jsonl poses. Follow just the outline sample identified
        // by lane-grid-comparison.json, not a 3D bumper or a swept test.
        let poses = [
            (12232, [4501.633380501361, -3197.7843467964663, 122.1391336279348],
                1.802371525368536_f64, 0.42252749150521113),
            (12233, [4501.594366107776, -3197.6338951278944, 122.138591254336],
                1.8045677033013972, 0.26654419699932136),
        ];
        for reverse in [false, true] {
            // Section 60 also overlaps the previously tested 61/62 pair.
            let mut s60: Section = serde_json::from_str(r#"{
                "ax":4506.243486772906,"ay":-3180.793315273836,
                "dx":-0.93697238698358,"dy":-0.34940341445139433,
                "half":12.525,"start":0,"end":18.30791679010084,
                "h":122.2567338329253,"slope":-0.03566957737305552,
                "minX":4482.037553424358,"maxX":4525.0309867729065,
                "minY":-3201.6013861457855,"maxY":-3162.005815273836,
                "spring":2.9,"rise":1.9,"top":4.8
            }"#).unwrap();
            orient(&mut s60, reverse);
            let [s61, s62] = arkalycka(reverse);
            let sections = [s60, s61, s62];
            let inside = |[x, y, z]: [f64; 3]| {
                sections.each_ref().map(|s| (0..16).all(|k| s.distance([x, y, z, 0., 0.], k) >= 0.))
            };
            for (tick, origin, yaw, gap) in poses {
                assert_eq!(inside(origin), [false; 3]);
                let (sin, cos) = yaw.sin_cos();
                let x = origin[0] + 2.3 * cos + 0.546 * sin;
                let y = origin[1] + 2.3 * sin - 0.546 * cos;
                if tick == 12233 {
                    assert!((x - 4501.592724435985).abs() < 1e-8);
                    assert!((y + 3195.2699760715573).abs() < 1e-8);
                }
                // Compare at the same z=123 slice as the IPR opening test.
                assert_eq!(inside([x, y, 123.]), [true, false, true]);
                let signed = ((x - a[0]) * dy - (y - a[1]) * dx) / dx.hypot(dy);
                assert!((signed - gap).abs() < 1e-8);
            }
            // The separate lining triangle straddles the 62/61 join. The
            // solver point is associated with that face, not a mesh vertex.
            assert_eq!(inside(a), [true, false, true]);
            assert_eq!(inside(b), [true, true, false]);
            assert_eq!(inside(c), [true, true, false]);
            let contact = [4501.890005116942, -3194.924341973793, 122.83537265678764];
            assert_eq!(inside(contact), [true, false, true]);
        }
    }


    #[test]
    fn arkalycka_sedan_projects_through_cut_but_toward_separate_lining() {
        // R1198A eastclick-1797649719559 obs27 through obs29/after. Project
        // along each recorded body axis, without simulating further motion.
        let poses = [
            (
                [4502.204440263003, -3200.112868476942, 122.07950895902738],
                [
                    -0.19651096812306723,
                    0.9799121735530623,
                    0.033993698384365736,
                ],
                [
                    -0.9805002359348227,
                    -0.1963341641743792,
                    -0.008496076135716606,
                ],
                [
                    -0.0016512840733319545,
                    -0.03500040143284479,
                    0.9993859340417239,
                ],
                2.8175972282465915,
                2.773999427858808,
                7.4412869559647215,
                None,
            ),
            (
                [4501.377794164637, -3197.8945535343905, 122.09102385676164],
                [
                    -0.22020276968057328,
                    0.9748509292113748,
                    0.03429877608201355,
                ],
                [
                    -0.9754376799673624,
                    -0.2198587518961146,
                    -0.013544803969520677,
                ],
                [
                    -0.005663278634717351,
                    -0.036438921916028225,
                    0.9993198348100087,
                ],
                0.4869010128607973,
                0.4221353480785152,
                5.130993497982872,
                Some((5.097931583949967, -2.9019422616966235)),
            ),
            (
                [4501.3768991160605, -3197.938723670392, 122.09724493234899],
                [
                    -0.21699987458587255,
                    0.9761414857654576,
                    0.0076716489310337845,
                ],
                [
                    -0.9760920937289685,
                    -0.2168751715732613,
                    -0.014470124908499441,
                ],
                [
                    -0.012461099049226623,
                    -0.010628251157832653,
                    0.9998658716486983,
                ],
                0.5016519608841822,
                0.4619739511596988,
                5.134472409092108,
                Some((5.126696082303816, -2.923577036498365)),
            ),
        ];
        let sections = arkalycka(false);
        let wall = [[4467.4, -3201.04], [4520.9, -3191.67]];
        // Packed plaster faces 31053/31054 span this segment at z=123.
        let lining = [
            [4499.763715390196, -3195.3980938345544],
            [4502.62, -3194.87],
        ];
        let intersect =
            |[x, y, z]: [f64; 3], [u, v, w]: [f64; 3], [[ax, ay], [bx, by]]: [[f64; 2]; 2]| {
                let (dx, dy) = (bx - ax, by - ay);
                let t = ((ax - x) * dy - (ay - y) * dx) / (u * dy - v * dx);
                ([x + u * t, y + v * t, z + w * t, 0., 0.], t)
            };
        // 87_39.passages.bin.gz, faces 31053..=31058 in map coordinates.
        // Plaster, projecting plinth and chamfer are separate from the IPR cut.
        let a = [lining[0][0], lining[0][1], 122.78031319408129];
        let b = [lining[1][0], lining[1][1], 122.84077203662126];
        let c = [b[0], b[1], 125.93802633807158];
        let d = [a[0], a[1], 126.12834679461008];
        let [e, f, g] = ARKALYCKA_PLINTH;
        let h = [e[0], e[1], 122.72457390587572];
        let faces = [
            [a, b, c],
            [a, c, d],
            [e, f, g],
            [e, g, h],
            [h, g, b],
            [h, b, a],
        ];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let signed = |p: [f64; 3]| ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx) / dx.hypot(dy);
        for (origin, forward, side, up, expected, front, rear, dent) in poses {
            // Positive means on the approach side. Compare actual snapshot
            // extents only. No swept contact between observations is implied.
            let body = |along: f64, lateral: f64, height: f64| {
                std::array::from_fn(|i| {
                    origin[i] + along * forward[i] + lateral * side[i] + height * up[i]
                })
            };
            let mut nearest = f64::INFINITY;
            let mut farthest = f64::NEG_INFINITY;
            let mut bottom = f64::INFINITY;
            let mut top = f64::NEG_INFINITY;
            for x in [-2.3, 2.3] {
                for y in [-0.91, 0.91] {
                    for z in [0.174, 1.45] {
                        let corner = body(x, y, z);
                        nearest = nearest.min(signed(corner));
                        farthest = farthest.max(signed(corner));
                        bottom = bottom.min(corner[2]);
                        top = top.max(corner[2]);
                    }
                }
            }
            assert!((nearest - front).abs() < 1e-8);
            assert!((farthest - rear).abs() < 1e-8);
            for face in faces {
                assert!(face.iter().any(|p| p[2] < top) && face.iter().any(|p| p[2] > bottom));
                let face_front = face
                    .map(signed)
                    .into_iter()
                    .fold(f64::NEG_INFINITY, f64::max);
                assert!(nearest - face_front > 0.);
            }
            if let Some((gap, margin)) = dent {
                // Damage::dent stores z = -left, clamped to the body.
                // This new rear-left mark is not a solver contact position.
                let mark = body(-2.3, 0.91, 0.5);
                assert!((signed(mark) - gap).abs() < 1e-8);
                let v = [mark[0], mark[1], mark[2], 0., 0.];
                let section = &sections[1];
                assert!(section.distance(v, 0) > 0. && section.distance(v, 1) > 0.);
                // Negative transverse margin is outside section 62. Its
                // clipping plane alone does not establish a solid wall.
                assert!((section.distance(v, 2) - margin).abs() < 1e-8);
            }
            let nose = |lateral, height| body(2.3, lateral, height);
            for lateral in [-0.91, 0.91] {
                for height in [0.174, 1.45] {
                    let (p, t) = intersect(nose(lateral, height), forward, wall);
                    assert!(t > 0.);
                    assert!(
                        sections
                            .iter()
                            .any(|s| (0..16).all(|k| s.distance(p, k) >= 0.))
                    );
                }
            }
            let (hit, ahead) = intersect(nose(0., 1.), forward, lining);
            assert!((ahead - expected).abs() < 1e-8);
            assert!((lining[0][0]..lining[1][0]).contains(&hit[0]));
            assert!((122.841..125.938).contains(&hit[2]));
        }
        // directions43 also crosses the lining in plan, independent of yaw.
        let a = [4501.431639008246, -3196.8109312339648, 0.];
        let b = [4500.4881345836475, -3193.597059233828, 0.];
        let (hit, t) = intersect(a, std::array::from_fn(|i| b[i] - a[i]), lining);
        assert!((0. ..1.).contains(&t));
        assert!((hit[0] - 4500.952351827815).abs() < 1e-8);
    }

    #[test]
    fn wall_and_contact_keep_the_same_jambs_and_vault() -> Result<()> {
        for rise in [0., 1.] {
            let sections = [Section {
                ax: 0.,
                ay: 0.,
                dx: 1.,
                dy: 0.,
                half: 1.,
                start: -2.,
                end: 2.,
                h: 0.,
                slope: 0.,
                spring: 2.,
                rise,
                top: 2. + rise,
                min_x: -2.,
                max_x: 2.,
                min_y: -1.5,
                max_y: 1.5,
            }];
            let mut work = Work {
                sections: &sections,
                available: 1024 * 1024,
                held: 0,
                peak: 0,
                work: 0,
                max_work: 10000,
                cancel: &|| false,
            };
            let mut out = Output::new(1, &mut work)?;
            let [a, b, c, d] = [[0., -2., 0.], [0., 2., 0.], [0., 2., 4.], [0., -2., 4.]];
            for [p, q, r] in [[a, b, c], [a, c, d]] {
                out.tri(
                    p,
                    q,
                    r,
                    [[1.; 3]; 3],
                    [1., 0., 0.],
                    0.,
                    [4.; 2],
                    [2.; 2],
                    &mut work,
                )?;
            }
            let mut area = 0.;
            for ([p, q, r], vertices) in out.physical.iter().zip(out.vertices.chunks_exact(3)) {
                area += ((q[1] - p[1]) * (r[2] - p[2]) - (r[1] - p[1]) * (q[2] - p[2])).abs() / 2.;
                for (v, w) in [p, q, r].into_iter().zip(vertices) {
                    assert_eq!(w.position, [0., v[2] as f32, -v[1] as f32]);
                    assert!(v[1].abs() >= 1. - 1e-8 || v[2] >= 2. - 1e-8);
                }
            }
            let arch = 12. * (std::f64::consts::PI / 24.).tan() * rise;
            assert!((area - (12. - arch)).abs() < 1e-8);
            assert_eq!(out.physical.len() * 3, out.attrs.len());
        }
        Ok(())
    }
}
