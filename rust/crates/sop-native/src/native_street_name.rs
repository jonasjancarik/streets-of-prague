//! Source retains the last named street over gaps until a transfer completes.
//! Save snapshots share the paid string, never the navigation receipt.
use crate::saves::Street;
use anyhow::Result;
use sop_core::network::{GraphBudget, NetworkError};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Label {
    pub name: Option<Arc<Street>>,
    last: Option<(u64, [f64; 2])>,
}

impl Label {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn line(&mut self, name: &str, budget: &GraphBudget) -> Result<()> {
        self.last = None;
        self.retain(name, budget)
    }

    fn retain(&mut self, name: &str, budget: &GraphBudget) -> Result<()> {
        if self
            .name
            .as_ref()
            .is_none_or(|old| old.name.as_ref() != name)
        {
            self.name = Some(Street::retain(name, budget)?);
        }
        Ok(())
    }

    pub fn at<'a>(
        &mut self,
        revision: u64,
        point: [f64; 2],
        budget: &GraphBudget,
        lookup: impl FnOnce([f64; 2]) -> Result<Option<&'a str>, NetworkError>,
    ) -> Result<()> {
        let key = Some((revision, point));
        if self.last != key {
            if let Some(name) = lookup(point)? {
                self.retain(name, budget)?;
            }
            // Only completed queries, including genuine unnamed gaps, can be reused.
            self.last = key;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn street_gaps_transfers_and_queued_saves_have_distinct_lifetimes() {
        let budget = GraphBudget::new(Default::default());
        let mut street = Label::default();
        let here = [1., 2.];
        street
            .at(1, here, &budget, |_| Ok(Some("Lidická")))
            .unwrap();
        let saved = street.name.clone().unwrap();
        street
            .at(1, here, &budget, |_| panic!("requeried unchanged street"))
            .unwrap();
        street.at(1, [1.01, 2.], &budget, |_| Ok(None)).unwrap();
        assert!(Arc::ptr_eq(street.name.as_ref().unwrap(), &saved));
        street.clear();
        street.at(1, [1.01, 2.], &budget, |_| Ok(None)).unwrap();
        assert!(street.name.is_none());
        assert_eq!(&*saved.name, "Lidická");
        street
            .at(2, [1.01, 2.], &budget, |_| Ok(Some("Bartolomějská")))
            .unwrap();
        assert_eq!(&*street.name.as_ref().unwrap().name, "Bartolomějská");
        street.line("Petřín", &budget).unwrap();
        assert_eq!(&*street.name.as_ref().unwrap().name, "Petřín");
        street.clear();
        assert!(
            street
                .at(2, [1.01, 2.], &budget, |_| Err(NetworkError::Limit("work")))
                .is_err()
        );
        street
            .at(2, [1.01, 2.], &budget, |_| Ok(Some("Újezd")))
            .unwrap();
        assert_eq!(&*street.name.as_ref().unwrap().name, "Újezd");
    }
}
