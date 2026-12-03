//! Last original-parent consumer, after facade/passages have finished their
//! authenticated span work. Every remaining face/attribute/policy keeps order.
use super::*;
use crate::{MaterialRange, Mesh, Visibility, VisibilityRange, render_roles};
impl Outcome {
    pub(crate) fn render_preparation_bound(&self, mesh: &Mesh) -> Result<usize> {
        mesh.vertices
            .len()
            .checked_mul(size_of::<crate::Vertex>())
            .and_then(|n| {
                n.checked_add(mesh.double_sided.len() * size_of::<std::ops::Range<usize>>())
            })
            .and_then(|n| n.checked_add(mesh.visibility.len() * size_of::<VisibilityRange>()))
            .and_then(|n| n.checked_add(mesh.materials.len() * size_of::<MaterialRange>()))
            .and_then(|n| n.checked_add(mesh.render_roles.len() * size_of::<render_roles::Range>()))
            .and_then(|n| {
                n.checked_add(
                    self.replacements
                        .iter()
                        .map(|p| p.parents.len())
                        .sum::<usize>()
                        * 16
                        + 64 * 1024,
                )
            })
            .context("landmark render replacement envelope overflow")
    }
    pub(crate) fn apply_render(
        &self,
        mesh: &mut Mesh,
        start: usize,
        parents: usize,
        passages: Option<&crate::passages::Prepared>,
    ) -> Result<()> {
        if self.replacements.is_empty() {
            return Ok(());
        }
        mesh.validate_materials()?;
        render_roles::validate(&mesh.render_roles, mesh.vertices.len())?;
        ensure!(
            start.is_multiple_of(3) && mesh.vertices.len().is_multiple_of(3),
            "landmark exact original render span"
        );
        let mut skip = Vec::new();
        let mut offset = start;
        for parent in 0..parents {
            let edit = passages.and_then(|p| p.edits.iter().find(|e| e.parent == parent as u32));
            let count = edit.map_or(3, |e| e.vertices.len());
            if self.excludes(parent as u32) {
                ensure!(edit.is_none(), "landmark/passage complete parent overlap");
                skip.push(offset..offset + count);
            }
            offset = offset
                .checked_add(count)
                .context("landmark transformed parent span overflow")?;
        }
        ensure!(
            offset <= mesh.vertices.len(),
            "landmark original parents lost before publication"
        );
        let removed = skip.iter().map(|r| r.len()).sum::<usize>();
        let mut next = Mesh::default();
        next.vertices
            .try_reserve_exact(mesh.vertices.len() - removed)?;
        next.double_sided
            .try_reserve_exact(mesh.double_sided.len())?;
        next.visibility.try_reserve_exact(mesh.visibility.len())?;
        next.materials.try_reserve_exact(mesh.materials.len())?;
        next.render_roles
            .try_reserve_exact(mesh.render_roles.len())?;
        let (mut s, mut d, mut v, mut m, mut r) = (0, 0, 0, 0, 0);
        for at in (0..mesh.vertices.len()).step_by(3) {
            while s < skip.len() && skip[s].end <= at {
                s += 1;
            }
            if s < skip.len() && skip[s].contains(&at) {
                continue;
            }
            while d < mesh.double_sided.len() && mesh.double_sided[d].end <= at {
                d += 1;
            }
            while v < mesh.visibility.len() && mesh.visibility[v].vertices.end <= at {
                v += 1;
            }
            while m < mesh.materials.len() && mesh.materials[m].vertices.end <= at {
                m += 1;
            }
            while r < mesh.render_roles.len() && mesh.render_roles[r].vertices.end <= at {
                r += 1;
            }
            let first = next.vertices.len();
            next.vertices.extend_from_slice(&mesh.vertices[at..at + 3]);
            if mesh.double_sided.get(d).is_some_and(|p| p.contains(&at)) {
                if let Some(last) = next.double_sided.last_mut().filter(|p| p.end == first) {
                    last.end += 3;
                } else {
                    next.double_sided.push(first..first + 3);
                }
            }
            let policy = mesh
                .visibility
                .get(v)
                .filter(|p| p.vertices.contains(&at))
                .map_or(Visibility::default(), |p| p.policy);
            if policy != Visibility::default() {
                if let Some(last) = next
                    .visibility
                    .last_mut()
                    .filter(|p| p.vertices.end == first && p.policy == policy)
                {
                    last.vertices.end += 3;
                } else {
                    next.visibility.push(VisibilityRange {
                        vertices: first..first + 3,
                        policy,
                    });
                }
            }
            let material = mesh
                .materials
                .get(m)
                .filter(|p| p.vertices.contains(&at))
                .map_or(Default::default(), |p| p.family);
            if material != Default::default() {
                if let Some(last) = next
                    .materials
                    .last_mut()
                    .filter(|p| p.vertices.end == first && p.family == material)
                {
                    last.vertices.end += 3;
                } else {
                    next.materials.push(MaterialRange {
                        vertices: first..first + 3,
                        family: material,
                    });
                }
            }
            let role = mesh
                .render_roles
                .get(r)
                .filter(|p| p.vertices.contains(&at))
                .map_or(Default::default(), |p| p.role);
            if role != Default::default() {
                if let Some(last) = next
                    .render_roles
                    .last_mut()
                    .filter(|p| p.vertices.end == first && p.role == role)
                {
                    last.vertices.end += 3;
                } else {
                    next.render_roles.push(render_roles::Range {
                        vertices: first..first + 3,
                        role,
                    });
                }
            }
        }
        ensure!(
            next.vertices.len() + removed == mesh.vertices.len(),
            "landmark exact render parent accounting"
        );
        *mesh = next;
        Ok(())
    }
}
