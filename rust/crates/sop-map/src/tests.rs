use super::*;
use sop_world::osm_buildings::offline::Opening;

#[test]
fn passage_cut_retains_parent_weights() -> Result<()> {
    let opening: Opening = parse(&json!({
    "ax":0,"ay":0,"dx":1,"dy":0,"half":1,"start":-2,"end":2,
    "h":0,"slope":0,"spring":3,"rise":0,"top":3,
    "minX":-2,"maxX":2,"minY":-1,"maxY":1
    }))?;
    let tri = [[0., -3., 0.], [0., 3., 0.], [0., 0., 6.]];
    let clipped = Opening::cut(&[opening], tri)?.context("missing cut")?;
    assert!(!clipped.is_empty() && clipped.len().is_multiple_of(3));
    for v in clipped {
        for i in 0..3 {
            let h = tri[0][i] * (1. - v[3] - v[4]) + tri[1][i] * v[3] + tri[2][i] * v[4];
            assert!((h - v[i]).abs() < 1e-8);
        }
        assert!(v[1].abs() >= 1. - 1e-8 || v[2] >= 3. - 1e-8);
    }
    Ok(())
}
