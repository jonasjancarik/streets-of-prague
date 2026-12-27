//! The passage cut of one surveyed triangle again, with fewer sections than the map was
//! made with. As `offline::Opening::cut`, whose source is bound to the released banks.
use super::{Work, passages::Section};
use anyhow::{Result, ensure};

/// Whether a triangle on the map comes near a section.
pub(crate) fn near(s: &Section, tri: [[f64; 3]; 3]) -> bool {
    !(tri.iter().all(|p| p[0] < s.min_x)
        || tri.iter().all(|p| p[0] > s.max_x)
        || tri.iter().all(|p| p[1] < s.min_y)
        || tri.iter().all(|p| p[1] > s.max_y))
}
/// What is left of the triangle, or nothing where no section touches it.
pub(crate) fn cut(sections: &[Section], tri: [[f64; 3]; 3]) -> Result<Option<Vec<[f64; 5]>>> {
    let mut work = Work {
        sections: &[],
        available: 16 << 20,
        held: 0,
        peak: 0,
        work: 0,
        max_work: 10_000_000,
        cancel: &|| false,
    };
    let original: Vec<_> = tri
        .iter()
        .enumerate()
        .map(|(i, &[x, y, z])| [x, y, z, f64::from(i == 1), f64::from(i == 2)])
        .collect();
    let mut pieces = vec![original.clone()];
    for s in sections.iter().filter(|s| near(s, tri)) {
        let mut next = vec![];
        for poly in pieces {
            s.subtract(poly, &mut next, &mut work)?;
            ensure!(next.len() <= 16384, "too many passage fragments");
        }
        pieces = next;
    }
    if pieces.len() == 1 && pieces[0] == original {
        return Ok(None);
    }
    Ok(Some(
        pieces
            .iter()
            .flat_map(|p| (2..p.len()).flat_map(move |i| [p[0], p[i - 1], p[i]]))
            .collect(),
    ))
}
