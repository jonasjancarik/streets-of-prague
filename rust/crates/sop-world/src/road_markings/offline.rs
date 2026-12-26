//! Offline lane and turn paint, using the same edge clipping and dash phase as the renderer.
use super::paint::{self, Edge};
use crate::{
    TileMetadata,
    sign_placement::raw::{self, JunctionTurns},
};
use anyhow::Result;
use serde_json::{Value, json};

pub struct Markings(Vec<JunctionTurns>);
impl Markings {
    pub fn new(signs: Option<&[u8]>) -> Result<Self> {
        let Some(bytes) = signs else {
            return Ok(Self(vec![]));
        };
        let source = raw::decode_source(bytes, raw::ReaderLimits::default())
            .map_err(|e| anyhow::anyhow!("traffic sign survey: {e:?}"))?;
        Ok(Self(source.map_or_else(Vec::new, |s| s.into_paint_turns())))
    }
    pub fn tile(&self, t: &TileMetadata) -> Result<Value> {
        let mut original = vec![];
        let mut clipped = vec![];
        for e in &t.drive {
            original.push(Edge {
                raw: e,
                pts: e.pts.clone(),
            });
            for span in crate::roads::by_level(e) {
                if crate::roads::lower_ground(e, span.level) {
                    for pts in crate::roads::clip_line(&span.pts, t.r#box) {
                        clipped.push(Edge { raw: e, pts });
                    }
                }
            }
        }
        let trams: Vec<_> = t
            .rails
            .iter()
            .flatten()
            .filter(|r| r.kind == "tram")
            .map(|r| r.pts.clone())
            .collect();
        let out = paint::prepare(
            paint::Input {
                surveyed: false,
                clipped: &clipped,
                original: &original,
                trams: &trams,
                turns: &self.0,
                mapped: &[],
                sections: &[],
                crossings: &t.crossings,
                box_: t.r#box,
            },
            20_000_000,
            &|| false,
        )?;
        let (mut lines, _, _) =
            paint::dash(&out.dashed, 3., 6., 20_000_000, paint::SCRATCH, &|| false)?;
        lines.extend(out.solid);
        let mut lowered = vec![];
        let mut tactile = vec![];
        if !t.crossings.is_empty() {
            let a = super::approaches(t, true, paint::SCRATCH, &|| false)?;
            let crossings = super::zebra::crossings(
                super::zebra::Input {
                    crossings: &t.crossings,
                    edges: &a.edges,
                    road: &a.road,
                    box_: t.r#box,
                },
                super::WORK,
                &|| false,
            )?;
            for end in crossings.ends {
                lowered
                    .push(json!({"at":end.at,"along":end.along,"out":end.out,"half":end.width/2.}));
                tactile.push(json!({"at":end.at,"skip":false,"stone":false}));
            }
        }
        Ok(
            json!({"lines":lines,"arrows":out.arrows,"lowered":lowered,"tactile":tactile,"bars":[],"hatching":[],"symbols":[],"red":[]}),
        )
    }
}
