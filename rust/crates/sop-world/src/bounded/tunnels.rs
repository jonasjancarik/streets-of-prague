//! One authored tunnel producer for normal rendering and opt-in f64 capture.
//! Upper terrain is never deleted or filtered by the camera's bore prism here.
use super::*;
mod junction;
use anyhow::Context;
use crate::physics_source::{Collector, Kind, Provenance, Role};

impl World {
    pub(super) fn add_tunnels(&mut self, mut capture: Option<&mut Collector<'_>>,profile:crate::ground_work::Profile,mut staged:Option<(&mut physics::RenderParts,physics::StageScope)>,cancel:Option<&dyn Fn()->bool>) -> Result<()> {
        let captured = capture.is_some();
        let m = &self.tiles[0].metadata;
        let lines = crate::roads::level_lines(m, &self.levels)?;
        let lines_bytes=std::mem::size_of_val(&lines)+lines.capacity()*std::mem::size_of::<crate::roads::LevelLine>()+lines.iter().map(|l|l.pts.capacity()*16).sum::<usize>();
        let mut mesh = Mesh::default();
        for (k, (l, s)) in self.levels.iter().zip(&m.structures).enumerate() {
            if s.kind != crate::levels::Kind::Tunnel {
                continue;
            }
            ensure!(!cancel.is_some_and(|f|f()),"Source tunnel cancelled");
            let height = |x, y| {
                self.level_floor(l, s, x, y)
            };
            let terrain = |x, y| if self.source_ground {self.capture_height(x,y)}else{self.ground(x, y)};
            let junction=junction::Junction::new(self,k,&lines)?;
            let shared=|x,y|junction.shared(x,y);
            let tracks=m.station.as_ref().and_then(|s|s.bridge_tracks.as_ref()).or(m.bridge_tracks.as_ref()).into_iter().flatten().filter(|r|r.level==s.level&&r.pts.len()>1);
            let railway=tracks.clone().next().is_some()&&!lines.iter().any(|e|e.level==k&&e.pts.len()>1);
            let color = if railway{[153,148,138]}else{[70,72,76]}.map(crate::linear);
            let ways = lines
                .iter()
                .filter(|e| e.level == k)
                .map(|e| e.pts.clone()).chain(tracks.map(|r|r.pts.clone()))
                .chain(m.deck_rails.iter().flatten().filter(|r|r.level==s.level).map(|r|r.pts.clone()))
                .collect::<Vec<_>>();
            let tram_cut = m.bulhar && s.level == -1;
            let (mut floor, mut shell) = if let Some(c) = capture.as_deref_mut() {
                let mut geometry = crate::drape::Geometry::polygons(&s.polys)?;
                geometry.subdivide(2.)?;
                let floor = geometry.mesh_with_source(height, color, &mut |t| {
                    c.triangle(
                        Kind::TunnelFloor,
                        Provenance::TunnelFloor,
                        s.level,
                        Role::Solid,
                        t,
                    )?;
                    Ok(())
                })?;
                let mut record = |part, t| {
                    let (kind, provenance) = match part {
                        crate::tunnel_interior::Part::Roof => (Kind::TunnelRoof, Provenance::TunnelRoof),
                        crate::tunnel_interior::Part::Wall => (Kind::TunnelWall, Provenance::TunnelWall),
                    };
                    c.triangle(kind, provenance, s.level, Role::Solid, t)?;
                    Ok(())
                };
                let shell = if tram_cut {
                    crate::bulhar::lining(m.i, &mut record)?
                } else {
                    crate::tunnel_interior::interior_with_source(
                        &s.polys, &geometry, &ways, m.r#box, terrain, height, &shared, &mut record,
                    )?
                };
                (floor, shell)
            } else {
                let floor = crate::drape::polygons(&s.polys, 2., height, color)?;
                let shell = if tram_cut {
                    crate::bulhar::lining(m.i, &mut |_, _| Ok(()))?
                } else {
                    crate::tunnel_interior::interior_joined(
                        &s.polys, &floor, &ways, m.r#box, terrain, height,&shared,
                    )?
                };
                (floor, shell)
            };
            // Genuine Source sheltered floor material (paved bundle); not a
            // collision role, rain/snow substitute or new ground-height lift.
            if !floor.vertices.is_empty() {
                floor.materials.push(crate::MaterialRange {
                    vertices: 0..floor.vertices.len(),
                    family: if railway{crate::MaterialFamily::TramBallast}else{crate::MaterialFamily::ShelteredAsphalt},
                });
            }
            for (mesh, family) in [
                (&mut shell.roof, crate::MaterialFamily::TunnelSoffit),
                (&mut shell.walls, crate::MaterialFamily::TunnelWall),
            ] {
                if !mesh.vertices.is_empty() {
                    mesh.materials.push(crate::MaterialRange {
                        vertices: 0..mesh.vertices.len(),
                        family,
                    });
                }
            }
            let mut sides = Mesh::default();
            let color = [crate::linear(165), crate::linear(159), crate::linear(147)];
            let open = if tram_cut { Vec::new() } else {
                crate::bridges::open_sides(&s.polys, m.r#box, &l.mask, &height, &terrain, None)?
            };
            for side in open {
                let crate::bridges::Side {
                    a,
                    b,
                    ha,
                    hb,
                    out: [ox, oy],
                } = side;
                let pieces=if junction.active(){((a[0]-b[0]).hypot(a[1]-b[1])/0.5).ceil().max(1.) as usize}else{1};
                ensure!(pieces<=65536,"tunnel shared edge length");
                let at=|j:usize|{let t=j as f64;let n=pieces as f64;
                    ([a[0]+(b[0]-a[0])*t/n,a[1]+(b[1]-a[1])*t/n],ha+(hb-ha)*t/n)};
                for j in 0..pieces{
                let ((a,ha),(b,hb))=if junction.active(){(at(j),at(j+1))}else{((a,ha),(b,hb))};
                if shared((a[0]+b[0])/2.,(a[1]+b[1])/2.)?{continue;}
                ensure!(sides.vertices.len()+6<=physics::RENDER_APPEND_BYTES/std::mem::size_of::<crate::Vertex>(),"tunnel side output limit");
                let top = |p: [f64; 2], h: f64| h.max((h + 5.5).min(terrain(p[0], p[1]) - 0.5));
                if let Some(c) = capture.as_deref_mut() {
                    let source = [
                        [b[0], b[1], hb],
                        [a[0], a[1], ha],
                        [a[0], a[1], top(a, ha)],
                        [b[0], b[1], top(b, hb)],
                    ];
                    for ids in [[0, 1, 2], [0, 2, 3]] {
                        c.triangle(
                            Kind::TunnelWall,
                            Provenance::TunnelWall,
                            s.level,
                            Role::Solid,
                            ids.map(|i| source[i]),
                        )?;
                    }
                }
                let ps = [
                    point(b, hb),
                    point(a, ha),
                    point(a, top(a, ha)),
                    point(b, top(b, hb)),
                ];
                for i in [0, 1, 2, 0, 2, 3] {
                    sides.vertices.push(crate::Vertex {
                        position: ps[i],
                        normal: [-ox as f32, 0., oy as f32],
                        color,
                        uv: [0.; 2],
                    });
                }
            }
            }
            for p in [&mut floor, &mut sides] {
                if !p.vertices.is_empty() {
                    p.double_sided.push(0..p.vertices.len());
                }
            }
            if let Some((parts,scope))=staged.as_mut(){
                // Native already owns a component Chunk collector. Keep each
                // authored level/family rather than copying all tunnel levels
                // into a second giant raw Mesh. The generators/capture order
                // above and every material/sidedness word remain unchanged.
                let ways_bytes=std::mem::size_of_val(&ways)+ways.capacity()*std::mem::size_of::<Vec<[f64;2]>>()+ways.iter().map(|p|p.capacity()*16).sum::<usize>();
                let inputs=crate::streaming::checked_bytes([lines_bytes,ways_bytes,junction.bytes()])?;
                let components=[floor,sides,shell.roof,shell.walls];
                let mut siblings=crate::streaming::checked_bytes(components.iter().map(crate::pavement_laying::mesh_bytes))?;
                ensure!(siblings.checked_add(inputs).is_some_and(|n|n<=physics::RENDER_APPEND_BYTES),"Native tunnel source families exceed existing raw owner budget");
                for component in components{
                    siblings=siblings.checked_sub(crate::pavement_laying::mesh_bytes(&component)).context("tunnel sibling release")?;
                    let mut current=*scope;
                    current.other_meshes=crate::streaming::checked_bytes([current.other_meshes,inputs,siblings])?;
                    // The full bounded Collector allocation was prepaid by the
                    // caller; it can grow while later levels emit source faces.
                    current.capture=capture.as_deref().map_or(0,Collector::construction_limit_bytes);
                    self.structure_triangles+=component.vertices.len()/3;
                    parts.stage(component,current,profile,cancel)?;
                }
            }else{
                physics::append(&mut mesh, floor, captured,profile).context("R1 tunnel floor append")?;
                physics::append(&mut mesh, sides, captured,profile).context("R1 tunnel sides append")?;
                physics::append(&mut mesh, shell.roof, captured,profile).context("R1 tunnel soffit append")?;
                physics::append(&mut mesh, shell.walls, captured,profile).context("R1 tunnel lining append")?;
            }
        }
        self.structure_triangles += mesh.vertices.len() / 3;
        physics::append(&mut self.mesh, mesh, captured,profile).context("R1 complete tunnel append")?;
        if let Some(c) = capture {
            let present = m
                .structures
                .iter()
                .any(|s| s.kind == crate::levels::Kind::Tunnel);
            for kind in [Kind::TunnelFloor, Kind::TunnelWall, Kind::TunnelRoof] {
                if present {
                    c.complete(kind)?;
                } else {
                    c.absent(kind)?;
                }
            }
        }
        Ok(())
    }
}
