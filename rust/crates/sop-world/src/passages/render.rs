use super::*;
use crate::{MaterialFamily, MaterialRange, Mesh, Vertex, Visibility, VisibilityRange};
impl Prepared {
    fn vertex_count(&self) -> usize {
        self.edits.iter().map(|e| e.vertices.len()).sum::<usize>() + self.lining_counts().0 * 3
    }
    pub(crate) fn render_bound(&self) -> usize {
        self.vertex_count() * size_of::<Vertex>()
            + (2 * self.edits.len() + 1) * size_of::<VisibilityRange>()
            + self.lining_counts().1 * size_of::<MaterialRange>()
            + size_of::<std::ops::Range<usize>>()
    }
    pub(crate) fn render_preparation_bound(&self, mesh: &Mesh) -> Result<usize> {
        // Charge the destination while its old capacities are live. Decode
        // directly into the unpublished worker mesh and discard on any error.
        crate::streaming::checked_bytes([
            self.render_bound(),
            mesh.vertices.len() * size_of::<Vertex>(),
            mesh.visibility.len() * size_of::<VisibilityRange>(),
            mesh.materials.len() * size_of::<MaterialRange>(),
            mesh.double_sided.len() * size_of::<std::ops::Range<usize>>(),
        ])
    }
    pub(crate) fn apply_render(
        &self,
        mesh: &mut Mesh,
        start: usize,
        roof_owner: Option<&crate::building_shell::Receipt>,
    ) -> Result<()> {
        let roof_parents = roof_owner
            .map(|o| o.passage_roof_parents(self))
            .transpose()?
            .unwrap_or(&[]);
        let wall_parents = roof_owner.map_or(&[][..], |o| o.passage_wall_parents());
        ensure!(
            start + self.ipr_triangles * 3 <= mesh.vertices.len(),
            "passage original parent range"
        );
        mesh.vertices.try_reserve_exact(self.vertex_count())?;
        mesh.materials.try_reserve_exact(self.lining_counts().1)?;
        mesh.visibility
            .try_reserve_exact(2 * self.edits.len() + 1)?;
        mesh.double_sided.try_reserve_exact(1)?;
        let prior = mesh.visibility.len();
        for e in &self.edits {
            let at = start + e.parent as usize * 3;
            let old: [Vertex; 3] = mesh.vertices[at..at + 3].try_into()?;
            ensure!(
                !mesh.visibility[..prior]
                    .iter()
                    .any(|r| r.vertices.start < at + 3 && r.vertices.end > at),
                "passage parent also owned by a fine replacement"
            );
            mesh.visibility.push(VisibilityRange {
                vertices: at..at + 3,
                policy: Visibility {
                    above_only: true,
                    street_only: true,
                    ..Default::default()
                },
            });
            let beginning = mesh.vertices.len();
            for v in &e.vertices {
                let mix = |a: f32, b: f32, c: f32| {
                    (f64::from(a)
                        + v[3] * (f64::from(b) - f64::from(a))
                        + v[4] * (f64::from(c) - f64::from(a))) as f32
                };
                mesh.vertices.push(Vertex {
                    position: [v[0] as f32, v[2] as f32, -v[1] as f32],
                    normal: std::array::from_fn(|k| {
                        mix(old[0].normal[k], old[1].normal[k], old[2].normal[k])
                    }),
                    color: std::array::from_fn(|k| {
                        mix(old[0].color[k], old[1].color[k], old[2].color[k])
                    }),
                    uv: std::array::from_fn(|k| mix(old[0].uv[k], old[1].uv[k], old[2].uv[k])),
                });
            }
            let roof = roof_parents.binary_search(&e.parent).is_ok();
            let wall = wall_parents.binary_search(&e.parent).is_ok();
            if (roof || wall) && mesh.vertices.len() > beginning {
                mesh.visibility.push(VisibilityRange {
                    vertices: beginning..mesh.vertices.len(),
                    policy: Visibility {
                        above_only: true,
                        street_only: roof,
                        ..Default::default()
                    },
                });
            }
        }
        let beginning = mesh.vertices.len();
        self.visit_lining(|face| {
            let t = face.position;
            let a = glam::DVec3::from_slice(&t[..3]);
            let b = glam::DVec3::from_slice(&t[3..6]);
            let c = glam::DVec3::from_slice(&t[6..]);
            let normal = (b - a)
                .cross(c - a)
                .normalize_or_zero()
                .as_vec3()
                .to_array();
            let first = mesh.vertices.len();
            for v in 0..3 {
                mesh.vertices.push(Vertex {
                    position: std::array::from_fn(|j| t[3 * v + j] as f32),
                    normal,
                    color: std::array::from_fn(|j| face.color[3 * v + j]),
                    uv: [face.uv[2 * v], face.uv[2 * v + 1]],
                });
            }
            let family = MaterialFamily::Passage(face.finish);
            if first > beginning
                && let Some(last) = mesh.materials.last_mut()
                && last.family == family
            {
                last.vertices.end += 3;
            } else {
                mesh.materials.push(MaterialRange {
                    vertices: first..first + 3,
                    family,
                });
            }
            Ok(())
        })?;
        if mesh.vertices.len() > beginning {
            mesh.double_sided.push(beginning..mesh.vertices.len());
            mesh.visibility.push(VisibilityRange {
                vertices: beginning..mesh.vertices.len(),
                policy: Visibility {
                    street_only: true,
                    ..Default::default()
                },
            });
        }
        mesh.visibility.sort_unstable_by_key(|r| r.vertices.start);
        mesh.validate_materials()
    }
}
