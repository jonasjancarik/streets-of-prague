//! The walker owns these hits after an exit, fall or landing. Service
//! interruptions happen before the two death draws, never at hospital arrival.
use anyhow::{Context as _, Result, ensure};
use sop_app::recovery::{
    Action, Capabilities, Context, HospitalTarget, RecoveryEffects, RecoveryState, TeleportOutcome,
};

pub(super) fn preflight(app: &crate::App) -> Result<(Context, Capabilities)> {
    let context = Context {
        mission: app
            .missions
            .as_ref()
            .is_some_and(|m| m.snapshot().state != sop_core::taxi_mission::State::Idle),
        inspector: app.police.inspector.is_some(),
        police: app.police.owner.is_some(),
        car: app.game.driving,
        arrest: app.police.active(),
        bus: app.bus_service.active(),
        boat: app.boats.active(),
        funicular: app.funicular.active(),
        ferry: app.ferries.active(),
        helicopter: None,
    };
    let caps = Capabilities {
        mission: true,
        inspector: true,
        police: true,
        ..Default::default()
    };
    ensure!(
        !app.player_air.active() && context.qualify(caps).is_ok(),
        "conflicting foot injury owner"
    );
    Ok((context, caps))
}

pub(super) fn apply(
    app: &mut crate::App,
    points: f64,
    (context, caps): (Context, Capabilities),
) -> Result<()> {
    ensure!(points.is_finite() && points >= 0., "invalid native injury");
    if app.recovery.unhurt { return Ok(()); }
    let mut state = app.recovery.state;
    let result = state.hurt_owner(
        &mut Effects(app),
        |e| &mut e.0.progress.health,
        points,
        context,
        caps,
    );
    app.recovery.state = state;
    result?;
    Ok(())
}

impl crate::App {
    pub(super) fn hurt_on_foot(&mut self, points: f64) -> Result<()> {
        if self.recovery.unhurt || points <= 0. {
            return Ok(());
        }
        let admission = preflight(self)?;
        apply(self, points, admission)
    }
}

struct Effects<'a>(&'a mut crate::App);
impl RecoveryEffects for Effects<'_> {
    type Error = anyhow::Error;
    fn random(&mut self) -> f64 {
        self.0.random.draw()
    }
    fn emit(&mut self, action: Action, _: RecoveryState) -> Result<()> {
        let app = &mut *self.0;
        match action {
            Action::MissionWasted { active: true } => {
                app.mission_action(crate::native_mission_host::Action::Interrupted(true))?;
            }
            Action::Knock { east, north } => app.game.walker.knock(east, north),
            Action::Down(t) => app.game.walker.down = t,
            Action::ResetInspector { active: true } => {
                app.police
                    .inspector
                    .as_mut()
                    .context("missing foot inspector")?
                    .wasted();
            }
            Action::PoliceForgive { live: true } => {
                app.police
                    .owner
                    .as_mut()
                    .context("missing foot police")?
                    .wanted
                    .forgive();
            }
            Action::IncrementWasted => {
                app.recovery.wasted = app
                    .recovery
                    .wasted
                    .checked_add(1)
                    .context("wasted count exhausted")?;
                app.police.wasted_seen = Some(app.recovery.wasted);
            }
            Action::TelemetryKilled => {
                app.recovery.killed_events = app
                    .recovery
                    .killed_events
                    .checked_add(1)
                    .context("killed count exhausted")?;
            }
            Action::ShowWastedBanner => app.ticket_notice.wasted(app.pause_menu.status().language),
            // Inspector.wasted already cleared the debt.
            Action::MissionWasted { active: false }
            | Action::ClearBoat { active: false }
            | Action::ResetInspector { active: false }
            | Action::PoliceForgive { live: false }
            | Action::ClearInspectorOwed
            | Action::ShowWalker => {}
            _ => anyhow::bail!("unexpected activity during foot recovery: {action:?}"),
        }
        Ok(())
    }
    fn teleport(&mut self, _: HospitalTarget, _: RecoveryState) -> Result<TeleportOutcome> {
        anyhow::bail!("hospital transfer belongs to the later recovery tick")
    }
}
// The city tail already owns the player, crowd, motion and service borrows.
// Interrupt on that same frame. Never rebuild a second body table or defer
// the job until a hospital has been found.
pub(super) fn contact<H: crate::native_motion::HostBodies>(
    contacts: Contact<'_, '_, H>,
    points: f64,
    random: &mut dyn FnMut() -> f64,
    mut interrupt: impl FnMut(
        Action,
        &mut crate::native_police::Bodies<'_, H>,
        &mut dyn FnMut() -> f64,
    ) -> Result<()>,
) -> Result<()> {
    use crate::native_motion::HostBodies;
    use sop_core::network::NetworkError;
    let Contact {
        recovery,
        health,
        bodies,
        mut inspector,
        wasted_seen,
        mission,
        arrest,
    } = contacts;
    ensure!(points.is_finite() && points >= 0., "invalid contact injury");
    let context = Context {
        mission,
        inspector: inspector.is_some(),
        police: bodies.police.is_some(),
        car: bodies.game().driving,
        arrest,
        // Fire can reach a driver. Transit passengers are excluded at the caller.
        bus: false,
        boat: false,
        ferry: false,
        funicular: false,
        helicopter: None,
    };
    let caps = Capabilities {
        car_exit: true,
        mission: true,
        inspector: true,
        police: true,
        ..Default::default()
    };
    let before = recovery.wasted;
    let mut failure = None;
    let result = recovery.hurt_live(
        health,
        points,
        context,
        caps,
        random,
        &mut |action, _, draw| {
            match action {
                Action::MissionWasted { active: true } | Action::ExitCar | Action::ShowWastedBanner => {
                    if let Err(error) = interrupt(action, bodies, draw) {
                        failure = Some(error);
                        return Err(NetworkError::Invalid("contact recovery callback"));
                    }
                }
                Action::Knock { east, north } => bodies.game_mut().walker.knock(east, north),
                Action::Down(t) => bodies.game_mut().walker.down = t,
                Action::ResetInspector { active: true } => inspector
                    .as_mut()
                    .ok_or(NetworkError::Invalid("missing contact inspector"))?
                    .wasted(),
                Action::PoliceForgive { live: true } => bodies
                    .police
                    .as_mut()
                    .ok_or(NetworkError::Invalid("missing contact police"))?
                    .wanted
                    .forgive(),
                Action::MissionWasted { active: false }
                | Action::ClearBoat { active: false }
                | Action::ResetInspector { active: false }
                | Action::PoliceForgive { live: false }
                | Action::ClearInspectorOwed
                | Action::ShowWalker => {}
                _ => return Err(NetworkError::Invalid("conflicting walker injury activity")),
            }
            Ok(())
        },
    );
    if let Some(error) = failure {
        return Err(error);
    }
    result?;
    if before != recovery.wasted {
        *wasted_seen = Some(recovery.wasted);
    }
    Ok(())
}

pub(super) struct Contact<'a, 'b, H: crate::native_motion::HostBodies> {
    pub recovery: &'a mut crate::recovery::Recovery,
    pub health: &'a mut sop_core::health::Health,
    pub bodies: &'a mut crate::native_police::Bodies<'b, H>,
    pub inspector: Option<&'a mut crate::native_police::inspector::Inspector>,
    pub wasted_seen: &'a mut Option<u64>,
    pub mission: bool,
    pub arrest: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        native_motion::HostBodies,
        native_player_vehicle::NativePlayerVehicle,
        native_police::{Bodies, inspector::Inspector},
    };
    use sop_core::{
        city_identity::CityIds, network::GraphBudget, play::Game, random::SessionRandom,
    };

    #[test]
    fn fatal_driver_injury_releases_the_actual_car_after_interruption_before_knock() {
        struct Flat;
        impl sop_core::play::Ground for Flat {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        let budget = GraphBudget::new(Default::default());
        let mut motion =
            crate::native_motion::NativeMotion::with_graph(Default::default(), &budget).unwrap();
        let mut game = Game::default();
        game.take_seat();
        let at = [game.car.x, game.car.y];
        let mut player = NativePlayerVehicle::default();
        let mut base = player.bodies(&mut game);
        let mut bodies = Bodies::optional(&mut base, None).unwrap();
        let mut health = sop_core::health::Health::new();
        let mut recovery = crate::recovery::Recovery::default();
        let mut seen = None;
        let mut rng = SessionRandom::default();
        let mut actions = Vec::new();
        for points in [10., 100., 100.] {
            contact(
                Contact {
                    recovery: &mut recovery,
                    health: &mut health,
                    bodies: &mut bodies,
                    inspector: None,
                    wasted_seen: &mut seen,
                    mission: true,
                    arrest: false,
                },
                points,
                &mut || rng.draw(),
                |action, b, _| {
                    actions.push(action);
                    if matches!(action, Action::ShowWastedBanner) {
                        assert!(!b.game().driving);
                        assert_eq!(b.game().walker.down, 99.);
                        return Ok(());
                    }
                    assert!(b.game().driving);
                    assert_eq!(b.game().walker.down, 0.);
                    if matches!(action, Action::ExitCar) {
                        b.base.arrest_cancel(&mut motion, None).unwrap();
                        let receipt = b.base.arrest_leave(&mut motion, &Flat, None, None).unwrap();
                        assert_eq!(receipt.key, crate::native_motion::Key::Foreground);
                    }
                    Ok(())
                },
            )
            .unwrap();
            if points == 10. {
                assert!(bodies.game().driving && actions.is_empty());
            }
        }
        assert!(matches!(
            actions.as_slice(),
            [Action::MissionWasted { active: true }, Action::ExitCar, Action::ShowWastedBanner]
        ));
        let game = bodies.game();
        assert!(!game.driving);
        assert_eq!([game.car.x, game.car.y], at);
        assert_ne!([game.walker.x, game.walker.y], at);
        assert_eq!((game.walker.down, rng.draws(), seen), (99., 2, Some(1)));
    }
    #[test]
    fn contact_interrupts_once_before_knock_and_clears_the_actual_inspector_debt() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 32).unwrap();
        for mission in [false, true] {
            let mut inspector = Inspector::new(ids.clone(), &budget, 1).unwrap();
            inspector.core.owed = sop_core::money::FINE_LATE;
            let mut game = Game::default();
            let mut player = NativePlayerVehicle::default();
            let mut base = player.bodies(&mut game);
            let mut bodies = Bodies::optional(&mut base, None).unwrap();
            let mut health = sop_core::health::Health::new();
            let mut recovery = crate::recovery::Recovery::default();
            let mut seen = None;
            let mut rng = SessionRandom::default();
            let mut expected = SessionRandom::default();
            let mut interrupted = 0;
            let mut banners = 0;
            for points in [20., 80., 30.] {
                contact(
                    Contact {
                        recovery: &mut recovery,
                        health: &mut health,
                        bodies: &mut bodies,
                        inspector: Some(&mut inspector),
                        wasted_seen: &mut seen,
                        mission,
                        arrest: false,
                    },
                    points,
                    &mut || rng.draw(),
                    |action, b, draw| {
                        if matches!(action, Action::ShowWastedBanner) {
                            assert_eq!(b.game().walker.down, 99.);
                            banners += 1;
                            return Ok(());
                        }
                        assert!(matches!(action, Action::MissionWasted { active: true }));
                        assert_eq!(b.game().walker.down, 0.);
                        assert_eq!(draw(), expected.draw());
                        interrupted += 1;
                        Ok(())
                    },
                )
                .unwrap();
                if points == 20. {
                    assert_eq!((interrupted, rng.draws(), seen), (0, 0, None));
                    assert_eq!(inspector.core.owed, sop_core::money::FINE_LATE);
                }
            }
            assert_eq!(banners, 1);
            assert_eq!(interrupted, usize::from(mission));
            let walker = &bodies.game().walker;
            assert_eq!(
                [walker.vx, walker.vy],
                std::array::from_fn(|_| (expected.draw() - 0.5) * 2.)
            );
            assert_eq!(rng.draws(), expected.draws());
            assert_eq!(walker.down, 99.);
            assert_eq!(
                (recovery.wasted, recovery.killed_events, seen),
                (1, 1, Some(1))
            );
            assert_eq!(inspector.core.owed, 0.);
            assert_eq!((recovery.state.wasted_t, recovery.state.frozen), (3., 3.2));
            assert!(recovery.pending.is_none());
        }
    }
}
