//! Browser Source population snapshot: one process-start crowd room plus the
//! accepted crowd/traffic factors of one Scene City. Shared canonical APIs only:
//! sop_app GraphicsPrefs/PopulationEdit and Core crowd population Settings.
use super::City;
use anyhow::{Result, ensure};
use sop_app::persistence::graphics::{AUTO_TIER, GraphicsPrefs, PopulationKind};
use sop_core::crowd::population::Settings;

/// Mounted simple riders plus self/inspector pictures beside the full Crowd.
const SIMPLE_EXTRA: usize = 64 + 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Population {
    crowd: Settings,
    traffic: f64,
}
impl Population {
    /// Canonical preferences, captured once before the first City exists.
    /// Same policy as Native: an unsupported opaque Custom consumer falls back
    /// to Auto's inputs without rewriting it; the constructor room is the
    /// saved Custom crowd regardless of the active preset.
    pub fn at_start(prefs: &GraphicsPrefs) -> Result<Self> {
        let inputs = prefs.effective().unwrap_or_else(|_| AUTO_TIER.settings());
        let saved = prefs.saved_crowd_at_start().map_err(anyhow::Error::msg)?;
        let crowd = Settings::new(inputs.crowd, saved)?;
        ensure!(
            inputs.traffic.is_finite() && (0. ..=10.).contains(&inputs.traffic),
            "Source traffic density"
        );
        Ok(Self { crowd, traffic: inputs.traffic })
    }
    pub fn crowd(self) -> Settings {
        self.crowd
    }
    /// The accepted factor every Traffic Density consumer of this City reads.
    pub fn traffic(self) -> f64 {
        self.traffic
    }
    pub fn room(self) -> usize {
        self.crowd.room()
    }
    /// Logical Crowd bank N=1200R+16: IDs, roster, contacts, names/pictures.
    pub fn people(self) -> usize {
        self.crowd.capacity()
    }
    /// Installed simple picture bank C=N+64+2.
    pub fn simple(self) -> usize {
        self.people() + SIMPLE_EXTRA
    }
    pub fn status(self) -> serde_json::Value {
        serde_json::json!({"constructor_room":self.room(),"constructor_count":self.crowd.constructor_count(),"logical_capacity":self.people(),
            "simple_capacity":self.simple(),"crowd":self.crowd.factor(),"traffic":self.traffic,"local_physics_limit":48})
    }
}

/// A preflighted paused scalar change for one unchanged City owner/room.
/// `crowd` is the shared Crowd's own preflighted Settings (People edit only).
pub(crate) struct Change {
    epoch: u64,
    room: usize,
    crowd: Option<Settings>,
    traffic: f64,
}

impl City {
    pub fn population(&self) -> Population {
        self.population
    }
    /// Every live consumer of the population scalars is quiescent: no
    /// constructor/arrival cursor, no held Source step or its retained
    /// Population tail, the shared Traffic owner's own edit predicate, no
    /// Crowd pass/choice/action/support/birth/mission/spawn (the shared Crowd
    /// preflight at its CURRENT factor) and no other held City support cursor.
    pub fn population_edit_ready(&self) -> std::result::Result<(), &'static str> {
        let crowd = &self.crowd;
        let traffic = &self.runtime.traffic;
        let gate = if self.error.is_some() || traffic.fault().is_some() || crowd.fault().is_some() {
            "actual City owner faulted"
        } else if !self.ready() || self.wait.is_some() {
            "actual City arrival or Source phase waiting"
        } else if self.pending.is_some() || self.control.is_some() || self.held || self.police_prefix {
            "actual Source step or its Population tail held"
        } else if self.take.active() || self.take.preparing() || self.cycle_take.active()
            || self.wanted.police().is_some_and(|p| p.pending_take.is_some() || p.take_support.is_some())
        {
            "actual chosen E/driver phase held"
        } else if !self.runtime.initialized() {
            "actual initial Traffic batch held"
        } else if !traffic.population_edit_ready() {
            // The shared owner's own predicate: no fault, complete initial
            // cursor, no refill batch, deferred step, retained Population
            // phase or bus refill.
            "actual Traffic batch or Population phase held"
        } else if traffic.population_support_region().is_some() {
            "actual chosen Traffic support held"
        } else if !crowd.source_constructors_complete() || !crowd.source_population_ready()
            || crowd.source_support_region().is_some()
        {
            "actual Source Crowd pass held"
        } else if crowd.preflight_source_factor(self.population.crowd.factor()).is_err() {
            // Births, missions, ambient/waiting/tram spawns: the shared Crowd
            // predicate, evaluated without changing anything.
            "actual Source Crowd density phase held"
        } else if self.people_support.is_some() || self.stock.support.is_some() || self.plan.support.is_some()
            || self.contacts.support_region().is_some() || self.take.support_region().is_some()
            || self.cycle_take.support_region().is_some() || self.witness_support.is_some()
            || self.player_exit_support.is_some()
        {
            "actual City support cursor held"
        } else {
            return Ok(());
        };
        Err(gate)
    }
    /// Validates the unchanged owner/room before an infallible commit.
    pub fn preflight_population(&self, kind: PopulationKind, factor: f64) -> Result<Change> {
        self.population_edit_ready().map_err(anyhow::Error::msg)?;
        ensure!(
            self.crowd.source_population_settings() == Some(self.population.crowd),
            "unchanged Source Crowd owner/room"
        );
        let (crowd, traffic) = match kind {
            PopulationKind::Crowd => {
                // The single shared Crowd owner validates its own phase and
                // the factor; the room it returns is the process-start room.
                let next = self.crowd.preflight_source_factor(factor)?;
                ensure!(next.room() == self.population.room(), "Source crowd room is fixed at process start");
                (Some(next), self.population.traffic)
            }
            PopulationKind::Traffic => {
                ensure!(factor.is_finite() && (0. ..=10.).contains(&factor), "Source traffic density");
                (None, factor)
            }
        };
        Ok(Change { epoch: self.epoch, room: self.population.room(), crowd, traffic })
    }
    /// Exclusive paused boundary: no roster, ID, pose, random draw or step.
    /// Later Source life/scatter reads the scalar at its next step; the
    /// shared Crowd Settings and this snapshot stay identical.
    pub fn commit_population(&mut self, change: Change) {
        debug_assert!(change.epoch == self.epoch && change.room == self.population.room());
        if let Some(settings) = change.crowd {
            self.crowd.commit_source_factor(settings);
            self.population.crowd = settings;
        }
        self.population.traffic = change.traffic;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_app::persistence::Storage;
    #[derive(Default)]
    struct Memory(std::collections::BTreeMap<String, String>);
    impl Storage for Memory {
        type Error = ();
        fn length(&self) -> std::result::Result<usize, ()> {
            Ok(self.0.len())
        }
        fn key(&self, index: usize) -> std::result::Result<Option<String>, ()> {
            Ok(self.0.keys().nth(index).cloned())
        }
        fn get_item(&self, key: &str) -> std::result::Result<Option<String>, ()> {
            Ok(self.0.get(key).cloned())
        }
        fn set_item(&mut self, key: &str, value: &str) -> std::result::Result<(), ()> {
            self.0.insert(key.into(), value.into());
            Ok(())
        }
        fn remove_item(&mut self, key: &str) -> std::result::Result<(), ()> {
            self.0.remove(key);
            Ok(())
        }
    }
    #[test]
    fn start_snapshot_room_follows_saved_custom_independently_of_preset() {
        let default = Population::at_start(&GraphicsPrefs::load(&Memory::default())).unwrap();
        assert_eq!((default.room(), default.people(), default.simple()), (2, 2416, 2482));
        let mut store = Memory::default();
        let mut prefs = GraphicsPrefs::load(&store);
        for edit in [
            sop_app::persistence::graphics::PopulationEdit { kind: PopulationKind::Crowd, hundredths: 730 },
            sop_app::persistence::graphics::PopulationEdit { kind: PopulationKind::Traffic, hundredths: 0 },
        ] {
            assert!(matches!(prefs.edit_population(edit, &mut store), sop_app::persistence::preferences::PersistenceOutcome::Stored));
        }
        let custom = Population::at_start(&GraphicsPrefs::load(&store)).unwrap();
        assert_eq!((custom.room(), custom.people(), custom.crowd().factor(), custom.traffic()), (8, 9616, 7.3, 0.));
        // A fixed preset keeps the saved Custom constructor room.
        store.set_item("graphics", "high").unwrap();
        let preset = Population::at_start(&GraphicsPrefs::load(&store)).unwrap();
        assert_eq!((preset.room(), preset.people()), (8, 9616));
        assert_eq!(preset.crowd().with_factor(0.).unwrap().capacity(), preset.people());
    }
}
