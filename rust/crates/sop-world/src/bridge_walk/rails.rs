//! Source map/stairs.ts bridgeStairRails. These fixtures are appearance
//! only, separate from the surveyed terrain retained by the physical world.
use super::Fit;
use crate::{Mesh, Vertex};
use anyhow::{Result, ensure};
use glam::{DMat3, DVec3};

fn visit(
    fit: &Fit,
    reference: f64,
    mut tube: impl FnMut(DVec3, DVec3, f64) -> Result<()>,
) -> Result<()> {
    for s in fit.segments().iter().filter(|s| s.rail != 0) {
        let length = s.d2.sqrt();
        let across = f64::from(s.rail) * (s.half - 0.14);
        let point = |t: f64, rise: f64| {
            DVec3::new(
                s.x + s.dx * t - s.dy / length * across,
                s.z + s.dz * t - reference + rise,
                -s.y - s.dy * t - s.dx / length * across,
            )
        };
        tube(point(0., 0.94), point(1., 0.94), 0.029)?;
        let posts = (length / 1.55).ceil().max(2.) as usize;
        for i in 0..=posts {
            let t = (0.12 + (length - 0.24) * i as f64 / posts as f64) / length;
            tube(point(t, -0.03), point(t, 0.94), 0.022)?;
        }
    }
    Ok(())
}

// Three applies the rotation and translation separately to Float32 attributes.
fn tube(mesh: &mut Mesh, a: DVec3, b: DVec3, radius: f64) {
    let delta = b - a;
    let length = delta.length();
    if length < 0.01 {
        return;
    }
    let axis = delta * length.recip();
    let w = 1. + axis.y;
    let q = if w < f64::EPSILON {
        glam::DQuat::from_xyzw(0., 0., 1., 0.)
    } else {
        glam::DQuat::from_xyzw(axis.z, 0., -axis.x, w).normalize()
    };
    let rotation = DMat3::from_quat(q);
    let normal = rotation.inverse().transpose();
    let centre = a + delta * 0.5;
    let color = [0x58, 0x62, 0x67].map(crate::linear);
    for (p, n) in crate::tram_wires::closed_tube(radius, length) {
        let local = (rotation * DVec3::from_array(p.map(f64::from))).as_vec3();
        let unit = (normal * DVec3::from_array(n.map(f64::from)))
            .normalize()
            .as_vec3();
        mesh.vertices.push(Vertex {
            position: (local.as_dvec3() + centre).as_vec3().to_array(),
            normal: unit.as_dvec3().normalize().as_vec3().to_array(),
            color,
            uv: [0.; 2],
        });
    }
}
pub(crate) fn prepare(
    fit: &Fit,
    reference: f64,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<Mesh> {
    let mut count = 0;
    visit(fit, reference, |a, b, _| {
        ensure!(!cancel.is_some_and(|f| f()), "stair rails cancelled");
        if (b - a).length() >= 0.01 {
            count += 1;
        }
        ensure!(count <= 512, "surveyed stair tube bound");
        Ok(())
    })?;
    let mut mesh = Mesh::default();
    mesh.vertices.try_reserve_exact(count * 96)?;
    visit(fit, reference, |a, b, r| {
        ensure!(!cancel.is_some_and(|f| f()), "stair rails cancelled");
        tube(&mut mesh, a, b, r);
        Ok(())
    })?;
    ensure!(
        mesh.vertices.len() == count * 96,
        "complete surveyed cylinders"
    );
    Ok(mesh)
}
