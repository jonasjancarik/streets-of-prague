//! The passage owns the opening. Use the same roof and wall materials as
//! the intact building, but only on the surviving pieces of its triangles.
use super::*;

#[derive(Default)]
pub(crate) struct Owners {
    pub(super) roofs: Vec<u32>,
    pub(super) walls: Vec<u32>,
    pub(super) artifact: Option<[u8; 32]>,
    pub(super) overhead_windows: bool,
}
impl Owners {
    pub(super) fn len(&self) -> usize {
        self.roofs.len() + self.walls.len()
    }
    pub(super) fn bytes(&self) -> usize {
        (self.roofs.capacity() + self.walls.capacity()) * size_of::<u32>()
    }
    /// The original fallback for a *cut piece* can still show overhead.
    /// The uncut parent is always hidden separately by the passage.
    pub(crate) fn fallback(&self, parent: u32) -> Option<crate::Visibility> {
        let roof = self.roofs.binary_search(&parent).is_ok();
        (roof || self.walls.binary_search(&parent).is_ok()).then_some(crate::Visibility {
            above_only: true,
            street_only: roof || self.overhead_windows,
            ..Default::default()
        })
    }
}

type Weights=[f64;3];
/// What of a cut triangle lies on one piece of its wall, as weights of the piece's corners.
fn on_piece(piece:&[Vertex],cut:&[[f64;5]])->Vec<Weights>{
    let side=if piece[0].normal[0].abs()>piece[0].normal[2].abs(){2}else{0};
    let flat=|p:[f64;3]|[p[side],p[1]];
    let [a,b,c]=std::array::from_fn(|i|flat(piece[i].position.map(f64::from)));
    let twice=|a:[f64;2],b:[f64;2],c:[f64;2]|(b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]);
    let area=twice(a,b,c);
    if area.abs()<1e-9{return Vec::new();}
    let mut poly:Vec<Weights>=cut.iter().map(|v|{let p=flat([v[0],v[2],-v[1]]);[twice(p,b,c)/area,twice(a,p,c)/area,twice(a,b,p)/area]}).collect();
    for k in 0..3{
        let mut next=Vec::with_capacity(poly.len()+1);
        for (i,&p) in poly.iter().enumerate(){
            let q=poly[(i+1)%poly.len()];
            if p[k]>=0.{next.push(p);}
            if (p[k]>=0.)!=(q[k]>=0.){let t=p[k]/(p[k]-q[k]);next.push(std::array::from_fn(|j|if j==k{0.}else{p[j]+t*(q[j]-p[j])}));}
        }
        poly=next;
    }
    let size=|p:Weights,q:Weights,r:Weights|(twice([p[0],p[1]],[q[0],q[1]],[r[0],r[1]])*area).abs();
    (2..poly.len()).map(|i|[poly[0],poly[i-1],poly[i]]).filter(|t|size(t[0],t[1],t[2])>1e-6).flatten().collect()
}
#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Roof,
    Wall { mapped: bool },
}

#[derive(Default)]
pub(super) struct Cuts {
    pub vertices: Vec<Vertex>,
    pub attrs: Vec<[f32; 4]>,
    pub owners: Owners,
    surfaces: Vec<Surface>,
}

impl Cuts {
    pub fn prepare(
        world: &World,
        faces: &[Vertex],
        attrs: &[[f32; 4]],
        parents: &[u32],
        excluded: &[u32],
        mapped: &[u32],
        stats: &mut Stats,
    ) -> Result<Self> {
        let mut out = Self::default();
        let Some(passages) = &world.passages.prepared else {
            return Ok(out);
        };
        charge(&mut stats.work, parents.len() as u64)?;
        ensure!(
            parents.windows(2).all(|p| p[0] <= p[1]),
            "passage original parent order"
        );
        let face = |p: u32| -> Result<Option<(usize, Surface)>> {
            let t = parents.partition_point(|id| *id < p);
            if parents.get(t) != Some(&p)
                || excluded.binary_search(&p).is_err()
                || world.landmarks.excludes(p)
            {
                return Ok(None);
            }
            let split = parents.get(t + 1) == Some(&p);
            if faces[t * 3].normal[1] > 0.15 {
                ensure!(!split, "passage roof source parent was split before cut");
                return Ok(Some((t, Surface::Roof)));
            }
            // Passage barycentrics refer to one original survey triangle. A wall already
            // split between rows of windows is cut piece by piece below.
            let a = attrs[t * 3];
            if a[2] <= 0. || !drawn(a[3]) {
                return Ok(None);
            }
            Ok(Some((
                t,
                Surface::Wall {
                    mapped: mapped.binary_search(&p).is_ok(),
                },
            )))
        };
        let mut pieces = BTreeMap::<u32, Vec<(usize, Weights)>>::new();
        let mut roofs = 0;
        let mut walls = 0;
        let mut roof_vertices = 0;
        let mut wall_vertices = 0;
        for edit in &passages.edits {
            charge(&mut stats.work, usize::BITS as u64 * 2 + 1)?;
            let Some((t, surface)) = face(edit.parent)? else {
                continue;
            };
            if surface == Surface::Roof {
                roofs += 1;
                roof_vertices += edit.vertices.len();
            } else {
                walls += 1;
                let n = parents[t..].partition_point(|id| *id <= edit.parent);
                if n == 1 {
                    wall_vertices += edit.vertices.len();
                    continue;
                }
                let mut found = Vec::new();
                for t in t..t + n {
                    for cut in edit.vertices.as_chunks::<3>().0 {
                        charge(&mut stats.work, 48)?;
                        found.extend(on_piece(&faces[t * 3..t * 3 + 3], cut).into_iter().map(|w| (t, w)));
                    }
                }
                wall_vertices += found.len();
                pieces.insert(edit.parent, found);
            }
        }
        if roofs + walls == 0 {
            return Ok(out);
        }

        // Old placed faces remain live alongside sky, groups, typed output,
        // indices, exact parent receipts and both sets of chunk headers.
        let extra = |n: usize, owners: usize| {
            crate::streaming::checked_bytes([
                n.checked_mul(512).context("passage cut phase bytes")?,
                owners
                    .checked_mul(1024)
                    .context("passage cut owner bytes")?,
            ])
        };
        let peak = crate::streaming::checked_bytes([
            stats.preparation_bound,
            size_of::<Self>(),
            extra(roof_vertices, roofs)?,
        ])?;
        if roofs == 0 && peak > stats.preparation_limit {
            return Ok(out);
        }
        ensure!(
            peak <= stats.preparation_limit,
            "passage roof same actual preparation envelope"
        );
        // Never lose a whole building to the optional wall detail.
        let with_walls = peak
            .checked_add(extra(wall_vertices, walls)?)
            .context("passage wall peak")?;
        if with_walls > stats.preparation_limit {
            walls = 0;
            wall_vertices = 0;
        }
        if roofs + walls == 0 {
            return Ok(out);
        }
        stats.preparation_bound = if walls == 0 { peak } else { with_walls };
        let count = roof_vertices + wall_vertices;
        out.vertices.try_reserve_exact(count)?;
        out.attrs.try_reserve_exact(count)?;
        out.surfaces.try_reserve_exact(count / 3)?;
        out.owners.roofs.try_reserve_exact(roofs)?;
        out.owners.walls.try_reserve_exact(walls)?;
        for edit in &passages.edits {
            charge(&mut stats.work, usize::BITS as u64 * 2 + 1)?;
            let Some((t, surface)) = face(edit.parent)? else {
                continue;
            };
            match surface {
                Surface::Roof => out.owners.roofs.push(edit.parent),
                Surface::Wall { .. } if walls == 0 => continue,
                Surface::Wall { .. } => out.owners.walls.push(edit.parent),
            }
            if let Some(found) = pieces.get(&edit.parent) {
                out.surfaces.extend(std::iter::repeat_n(surface, found.len() / 3));
                for &(t, w) in found {
                    charge(&mut stats.work, 24)?;
                    let a = &attrs[t * 3..t * 3 + 3];
                    // As the cut's own weights; the place is the same to a fraction of a millimetre.
                    let v = [0., 0., 0., w[1], w[2]];
                    let mut cut = crate::passages::Edit::cut_vertex(&faces[t * 3..t * 3 + 3], &v);
                    cut.position = std::array::from_fn(|k| {
                        (0..3).map(|i| w[i] * f64::from(faces[t * 3 + i].position[k])).sum::<f64>() as f32
                    });
                    out.vertices.push(cut);
                    out.attrs.push(std::array::from_fn(|k| {
                        crate::passages::Edit::cut_value(&v, a[0][k], a[1][k], a[2][k])
                    }));
                }
                continue;
            }
            out.surfaces
                .extend(std::iter::repeat_n(surface, edit.vertices.len() / 3));
            let old = &faces[t * 3..t * 3 + 3];
            let a = &attrs[t * 3..t * 3 + 3];
            for v in &edit.vertices {
                charge(&mut stats.work, 24)?;
                out.vertices.push(crate::passages::Edit::cut_vertex(old, v));
                out.attrs.push(std::array::from_fn(|k| {
                    crate::passages::Edit::cut_value(v, a[0][k], a[1][k], a[2][k])
                }));
            }
        }
        ensure!(
            out.vertices.len() == count
                && out.attrs.len() == count
                && out.surfaces.len() * 3 == count
                && out.owners.len() == roofs + walls
                && out.vertices.capacity() == count
                && out.attrs.capacity() == count
                && out.surfaces.capacity() == count / 3
                && out.owners.bytes() == (roofs + walls) * size_of::<u32>(),
            "passage exact paid arrays"
        );
        out.owners.artifact = Some(passages.artifact());
        stats.passage_roof_parents = roofs;
        stats.passage_roof_triangles = roof_vertices / 3;
        Ok(out)
    }

    pub fn append(
        &self,
        sky: &[f32],
        work: &mut u64,
        walls: &mut Vec<StoneChunk>,
        roofs: &mut Vec<StoneChunk>,
    ) -> Result<()> {
        ensure!(sky.len() == self.vertices.len(), "passage same sky rows");
        let mut groups = BTreeMap::<(bool, i32, i32), Vec<usize>>::new();
        for (t, surface) in self.surfaces.iter().enumerate() {
            charge(work, 1)?;
            let p = self.vertices[3 * t].position;
            groups
                .entry((
                    *surface == Surface::Roof,
                    (p[0] / 64.).floor() as i32,
                    (p[2] / 64.).floor() as i32,
                ))
                .or_default()
                .push(t);
        }
        let count = |roof| {
            groups
                .iter()
                .filter(|((r, _, _), _)| *r == roof)
                .map(|(_, tris)| tris.len().div_ceil(8192))
                .sum()
        };
        walls.try_reserve_exact(count(false))?;
        roofs.try_reserve_exact(count(true))?;
        for (&(roof, _, _), tris) in &groups {
            for batch in tris.chunks(8192) {
                let mut vertices = Vec::new();
                let mut attributes = Vec::new();
                let mut indices = Vec::new();
                vertices.try_reserve_exact(batch.len() * 3)?;
                attributes.try_reserve_exact(batch.len() * 3)?;
                indices.try_reserve_exact(batch.len() * 3)?;
                let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
                for &t in batch {
                    for i in t * 3..t * 3 + 3 {
                        charge(work, 1)?;
                        let v = self.vertices[i];
                        for k in 0..3 {
                            bounds[0][k] = bounds[0][k].min(v.position[k]);
                            bounds[1][k] = bounds[1][k].max(v.position[k]);
                        }
                        indices.push(vertices.len() as u32);
                        vertices.push(v);
                        let detail = match self.surfaces[t] {
                            Surface::Roof => super::roof_coverings::detail(&v),
                            Surface::Wall { mapped } => wall_detail(mapped),
                        };
                        attributes.push(FacadeVertex {
                            facade: self.attrs[i],
                            detail,
                            sky: sky[i],
                        });
                    }
                }
                let chunk = StoneChunk {
                    vertices,
                    attributes,
                    indices,
                    bounds,
                    visibility: Default::default(),
                };
                if roof {
                    roofs.push(chunk)
                } else {
                    walls.push(chunk)
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
#[test]
fn a_wall_with_a_passage_keeps_its_facade_around_the_opening(){
    let v=|x:f32,y:f32|Vertex{position:[x,y,5.],normal:[0.,0.,1.],color:[1.;3],uv:[0.;2]};
    // A wall of 8 by 6 m, its lower triangle, as one piece and split at x = 3.
    let whole=[v(0.,0.),v(8.,0.),v(8.,6.)];
    let at=|x:f64,y:f64|[x,-5.,y,0.,0.];
    let cut=[at(1.,0.),at(7.,0.),at(7.,5.)];
    let area=|p:&[Vertex],w:&[Weights]|w.as_chunks::<3>().0.iter().map(|t|{
        let q=t.map(|w|[0,1].map(|k|(0..3).map(|i|w[i]*f64::from(p[i].position[k])).sum::<f64>()));
        ((q[1][0]-q[0][0])*(q[2][1]-q[0][1])-(q[1][1]-q[0][1])*(q[2][0]-q[0][0])).abs()/2.}).sum::<f64>();
    let pieces=[[v(0.,0.),v(3.,0.),v(3.,2.25)],[v(3.,0.),v(8.,0.),v(8.,6.)],[v(3.,0.),v(8.,6.),v(3.,2.25)]];
    let sum:f64=pieces.iter().map(|p|area(p,&on_piece(p,&cut))).sum();
    let one=area(&whole,&on_piece(&whole,&cut));
    assert!((sum-one).abs()<1e-6&&one>10.,"{sum} {one}");
    assert!(pieces.iter().all(|p|on_piece(p,&cut).iter().flatten().all(|w|(-1e-9..=1.+1e-9).contains(w))));
    assert!(on_piece(&pieces[0],&[at(5.,0.),at(6.,0.),at(6.,1.)]).is_empty());
}
