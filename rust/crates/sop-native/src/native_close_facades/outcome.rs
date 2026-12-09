//! Only the actual Source producer may authenticate an empty close replacement.
use sop_world::building_close::{Complete, SourceNone};
#[allow(
    clippy::large_enum_variant,
    reason = "same prepaid inline Complete completion; empty proof adds no heap owner"
)]
pub(crate) enum Outcome {
    Modeled(Complete),
    SourceNone(SourceNone),
}
pub(crate) fn classify(result: anyhow::Result<Complete>) -> anyhow::Result<Outcome> {
    match result {
        Ok(c) => Ok(Outcome::Modeled(c)),
        Err(e) => match e.downcast::<SourceNone>() {
            Ok(none) => Ok(Outcome::SourceNone(none)),
            Err(e) => Err(e),
        },
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_matching_message_or_context_never_certifies_source_none() {
        assert!(std::mem::size_of::<Outcome>()<=std::mem::size_of::<Result<Complete,String>>(),"empty proof must fit existing inline completion envelope");
        for error in [
            anyhow::anyhow!("Source modeled wall absent"),
            anyhow::anyhow!("real input/cap failure").context("Source modeled wall absent"),
        ] {
            assert!(classify(Err(error)).is_err());
        }
    }
}
