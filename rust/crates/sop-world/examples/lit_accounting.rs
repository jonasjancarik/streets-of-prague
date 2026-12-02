//! CPU-only complete production map accounting, no renderer or corpus capture.
use sop_core::network::{GraphBudget, GraphLimits};
use sop_world::{
    MapIndex,
    street_lamps::{Source, lit::Index},
};
use std::{path::PathBuf, sync::Arc};
fn main() -> anyhow::Result<()> {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("actual prepared map directory"),
    );
    let owner = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json"))?)?);
    let budget = GraphBudget::new(GraphLimits {
        bytes: 16 * 1024 * 1024,
        ..Default::default()
    });
    let survey = Source::decode(&owner, &std::fs::read(root.join("lamps.bin.gz"))?, &budget)?;
    let lit = Index::decode(&owner, std::fs::read(root.join("lit.bin.gz"))?, &budget)?;
    println!(
        "{}",
        serde_json::json!({"map":root,"survey_rows":survey.rows().len(),"survey_bytes":survey.retained_bytes(),"survey_preparation":survey.preparation_bytes(),"lit_segments":lit.segments(),"lit_refs":lit.references(),"lit_retained":lit.retained_bytes(),"lit_preparation":lit.preparation_bytes(),"combined_retained":budget.usage().bytes,"combined_load_overlap_bound":lit.preparation_bytes()+survey.retained_bytes(),"lit_work":lit.work(),"full_source":true})
    );
    drop(survey);
    drop(lit);
    assert_eq!(budget.usage().bytes, 0);
    Ok(())
}
