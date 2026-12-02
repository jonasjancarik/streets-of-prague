//! Live destination/retained directions owner. Diagnostic queries remain pure.
use crate::{native_mission_route as drive, native_mission_walk as walk, navigation::Navigation};
use sop_core::{
    network::{DriveEdge, DriveGraphIdentity, GraphMemory, NetworkError, WalkGraphIdentity},
    play::{Game, Ground, View},
    routing::WalkSpot,
    satnav::{self, Contact, Goal, Mode, Request, Way},
};
use sop_world::{
    MapIndex,
    streaming::{Coverage, TileId},
};
use std::sync::Arc;
const HEADER_BYTES: usize = 8192;
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Hold {
    Missing { tile: TileId },
    Unready { reason: &'static str },
    Outside,
    Invalid { reason: &'static str },
    Limit { reason: &'static str },
}
impl From<NetworkError> for Hold {
    fn from(e: NetworkError) -> Self {
        match e {
            NetworkError::Invalid(reason) => Self::Invalid { reason },
            NetworkError::Limit(reason) => Self::Limit { reason },
        }
    }
}
struct Binding {
    index: Arc<MapIndex>,
    drive: DriveGraphIdentity,
    walk: WalkGraphIdentity,
    _memory: GraphMemory,
}
#[derive(Default)]
pub struct State {
    core: satnav::State,
    domain: Option<Arc<MapIndex>>,
    binding: Option<Binding>,
    revision: Option<u64>,
    hold: Option<Hold>,
    arrivals: u64,
    last_arrival: Option<satnav::Arrival>,
    plans: u64,
    walk_contact: bool,
    hud: [String; 18],
}
/// Same actual immutable coordinate domain, not merely a matching area label.
/// Route/graph owners are ALWAYS replaced; only selected point/name values survive.
pub fn same_map(a: &MapIndex, b: &MapIndex) -> bool {
    a.format == b.format
        && a.area == b.area
        && a.built == b.built
        && a.origin == b.origin
        && a.size == b.size
        && a.bbox_wgs84 == b.bbox_wgs84
        && a.tile == b.tile
        && a.cols == b.cols
        && a.rows == b.rows
        && a.tiles == b.tiles
}
impl State {
    fn bind(&mut self, index: &Arc<MapIndex>, nav: &Navigation) -> Result<(), Hold> {
        if self.binding.as_ref().is_some_and(|b| {
            Arc::ptr_eq(&b.index, index)
                && nav.drive.owns_identity(&b.drive)
                && nav.walk.owns_identity(&b.walk)
        }) {
            return Ok(());
        }
        self.core.drop_way();
        self.revision = None;
        if self.domain.as_ref().is_some_and(|b| !same_map(b, index)) {
            self.core = Default::default();
        }
        self.domain = Some(index.clone());
        // The shared immutable index already has its cache-wide charge. This
        // additional header accounts for its pin and opaque graph identities.
        let memory = nav.drive.budget().reserve_memory(HEADER_BYTES)?;
        self.binding = Some(Binding {
            index: index.clone(),
            drive: nav.drive.identity(),
            walk: nav.walk.identity(),
            _memory: memory,
        });
        Ok(())
    }
    pub fn target(&self) -> Option<[f64; 2]> {
        self.core.target().map(|t| t.point)
    }
    pub fn goal(&self) -> Option<&Goal> {
        self.core.goal()
    }
    pub fn prepare(&mut self, index: &Arc<MapIndex>, nav: &Navigation) -> Result<(), Hold> {
        self.bind(index, nav)
    }
    pub fn clear(&mut self) {
        self.core.pick(None);
        self.hold = None;
        self.revision = None;
    }
    /// Caller is the actual map confirmation path, after source city/coverage
    /// validation. No diagnostic command calls this method.
    pub fn pick(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        goal: Goal,
    ) -> Result<(), Hold> {
        self.bind(index, nav)?;
        self.core.pick(Some(goal));
        self.hold = None;
        self.revision = None;
        Ok(())
    }
    pub fn rebind(&mut self, index: &Arc<MapIndex>) {
        self.core.drop_way();
        self.revision = None;
        self.hold = None;
        if self.domain.as_ref().is_some_and(|b| !same_map(b, index)) {
            self.core = Default::default();
        }
        self.domain = Some(index.clone());
        // Keep the small charged header until the next actual graph binding replaces it.
        // revision=None forbids use of its old graph identities in the meantime.
    }
    fn validate(&mut self, nav: &Navigation) {
        if self.revision == Some(nav.revision()) {
            return;
        }
        let valid = match self.core.way() {
            Some(Way::Drive(w)) => {
                w.edges().len() <= 1024
                    && w.edges().iter().all(|e| {
                        nav.drive.owns_edge(e)
                            && nav
                                .drive
                                .get(&e.raw().id)
                                .is_some_and(|live| Arc::ptr_eq(live, e))
                    })
            }
            Some(Way::Walk(_)) => false, // no retained edge list: require a fresh actual access proof
            None => true,
        };
        if !valid {
            self.core.drop_way();
        }
        self.revision = Some(nav.revision());
    }
    /// Borrowed lane preference only while THIS graph/revision is authenticated.
    pub fn next<'a>(&'a self, nav: &Navigation, edge: &DriveEdge) -> Option<&'a Arc<DriveEdge>> {
        if self.revision != Some(nav.revision())
            || !self
                .binding
                .as_ref()
                .is_some_and(|b| nav.drive.owns_identity(&b.drive))
            || !self.core.driving()
        {
            return None;
        }
        let Way::Drive(w) = self.core.drawn()? else {
            return None;
        };
        let i = w
            .edges()
            .iter()
            .position(|e| std::ptr::eq(e.as_ref(), edge))?;
        w.edges().get(i + 1)
    }
    pub fn preference_ready(&self, nav: &Navigation) -> bool {
        self.revision == Some(nav.revision())
            && self
                .binding
                .as_ref()
                .is_some_and(|b| nav.drive.owns_identity(&b.drive))
            && self.core.driving()
            && matches!(self.core.drawn(), Some(Way::Drive(_)))
    }
    pub fn drawn(&self) -> Option<&Way> {
        self.core.drawn()
    }
    pub fn station(&self) -> f64 {
        self.core.station()
    }
    pub fn plan_serial(&self) -> u64 {
        self.plans
    }
    pub fn arrow_offset(&self) -> f64 {
        self.core.arrow_offset()
    }
    pub fn job(&self) -> bool {
        self.core.target().is_some_and(|t| t.job)
    }
    pub fn status(&self) -> serde_json::Value {
        let way = self.core.way();
        let line = way.map(|w| w.line());
        serde_json::json!({"profile":"native_known_source_satnav","goal":self.core.goal(),"target":self.core.target().map(|t|serde_json::json!({"point":t.point,"name":t.name,"job":t.job})),"quiet":self.core.quiet(),"here":self.core.here(),"walking":self.core.walking(),"driving":self.core.driving(),"shown":self.core.drawn().is_some(),"revision":self.revision,"hold":self.hold,"plans":self.plans,"arrivals":self.arrivals,"last_arrival":self.last_arrival,"station":self.core.station(),"wait":self.core.wait(),"reached":way.map(|w|w.reached()),"length":line.map(|l|l.length()),"points":line.map(|l|l.pts().len()),"turns":way.map(|w|w.turns()),"retained_header_bytes":if self.binding.is_some(){HEADER_BYTES}else{0}})
    }
    pub fn rows<'a>(
        &'a mut self,
        base: &'a [String],
        lang: sop_app::persistence::preferences::Lang,
    ) -> &'a [String] {
        use sop_core::routing::TurnKind;
        use std::fmt::Write;
        let Some(target) = self.core.target() else {
            return base;
        };
        if base.len() > 14
            || target.job
                && (self.core.here()
                    || !self.core.driving() && !(self.core.walking() && self.walk_contact))
        {
            return base;
        }
        let cs = lang == sop_app::persistence::preferences::Lang::Cs;
        for r in &mut self.hud {
            if r.capacity() < 256 {
                r.reserve_exact(256 - r.len());
            }
            r.clear();
        }
        for (i, line) in base.iter().enumerate() {
            for c in line.chars().take(64) {
                self.hud[i].push(c);
            }
        }
        let i = base.len();
        let w = self.core.way();
        let instruction = if !self.core.driving() && !self.core.walking() {
            if cs {
                "Nastupte do auta pro navigaci"
            } else {
                "Get in a car to see the way"
            }
        } else if self.hold.is_some() {
            if cs {
                "Příprava navigace…"
            } else {
                "Preparing directions…"
            }
        } else if w.is_none() {
            if self.core.walking() {
                if cs {
                    "Jděte směrem ke značce"
                } else {
                    "Walk toward the marker"
                }
            } else if cs {
                "Vyjeďte na ulici pro navigaci"
            } else {
                "Drive onto a street to see the way"
            }
        } else if let Some(t) =
            w.and_then(|w| w.turns().iter().find(|t| t.at > self.core.station() - 2.))
        {
            match (t.kind, cs) {
                (TurnKind::Left, false) => "Turn left",
                (TurnKind::Left, true) => "Odbočte vlevo",
                (TurnKind::Right, false) => "Turn right",
                (TurnKind::Right, true) => "Odbočte vpravo",
                (TurnKind::KeepLeft, false) => "Keep left",
                (TurnKind::KeepLeft, true) => "Držte se vlevo",
                (TurnKind::KeepRight, false) => "Keep right",
                (TurnKind::KeepRight, true) => "Držte se vpravo",
                (TurnKind::Back, false) => "Turn round",
                (TurnKind::Back, true) => "Otočte se",
                (TurnKind::Stairs, false) => "Take the stairs",
                (TurnKind::Stairs, true) => "Použijte schody",
            }
        } else if w.is_some_and(|w| w.reached()) {
            if cs {
                "Cíl před vámi"
            } else {
                "Destination ahead"
            }
        } else if cs {
            "Pokračujte"
        } else {
            "Keep going"
        };
        self.hud[i].push_str(instruction);
        if let Some(t) = w.and_then(|w| w.turns().iter().find(|t| t.at > self.core.station() - 2.))
        {
            let d = (t.at - self.core.station()).max(0.);
            if d < 1000. {
                write!(self.hud[i], "  {} m", ((d / 10.).round() * 10.).max(10.)).unwrap();
            } else {
                write!(self.hud[i], "  {:.1} km", d / 1000.).unwrap();
            }
            if let Some(name) = &t.onto {
                for c in name.chars().take(64) {
                    self.hud[i + 1].push(c);
                }
            }
        }
        for c in target.name.chars().take(64) {
            self.hud[i + 2].push(c);
        }
        if let Some(w) = w.filter(|w| w.reached()) {
            let d = (w.line().length() - self.core.station()).max(0.);
            if d < 1000. {
                write!(
                    self.hud[i + 3],
                    "{} m {}",
                    ((d / 10.).round() * 10.).max(10.),
                    if cs { "do cíle" } else { "to go" }
                )
                .unwrap();
            } else {
                write!(
                    self.hud[i + 3],
                    "{:.1} km {}",
                    d / 1000.,
                    if cs { "do cíle" } else { "to go" }
                )
                .unwrap();
            }
        }
        &self.hud[..i + 4]
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
        game: &Game,
        job: Option<[f64; 2]>,
        contact: Contact,
    ) {
        self.hold = None;
        self.walk_contact = !matches!(contact, Contact::None);
        if let Err(e) = self.bind(index, nav) {
            self.hold = Some(e);
            return;
        }
        self.validate(nav);
        let mode = if game.driving {
            Mode::Driving(sop_core::routing::Driver {
                x: game.car.x,
                y: game.car.y,
                h: game.car.h,
            })
        } else if !game.driving
            && !game.boarding.active()
            && game.view == View::Eye
            && game.walker.flight.is_none()
            && game.walker.visual_offset() < 1.
        {
            Mode::Walking(WalkSpot {
                x: game.walker.x,
                y: game.walker.y,
                level: game.walker_support.level,
            })
        } else {
            Mode::Other
        };
        let me = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        let count = if matches!(mode, Mode::Walking(_)) {
            nav.walk.count()
        } else {
            nav.drive.count()
        };
        let mut plans = 0;
        let result = self.core.update(
            dt,
            mode,
            me,
            job,
            contact,
            count as usize,
            &mut |request| -> Result<Option<Way>, Hold> {
                if !nav.metadata_ready() {
                    return Err(Hold::Unready {
                        reason: "route metadata preparing",
                    });
                }
                plans += 1;
                match request {
                    Request::Drive { from, goal } => {
                        match drive::query(nav, coverage, from, goal) {
                            drive::Reply::Ready { way, .. } => {
                                Ok(Some(Way::Drive(way.into_actual())))
                            }
                            drive::Reply::NoRoute { .. } => Ok(None),
                            drive::Reply::Missing { tile, .. } => Err(Hold::Missing { tile }),
                            drive::Reply::Outside { .. } => Err(Hold::Outside),
                            drive::Reply::Error { kind, reason, .. } => Err(if kind == "limit" {
                                Hold::Limit { reason }
                            } else {
                                Hold::Invalid { reason }
                            }),
                        }
                    }
                    Request::Walk { goal, .. } => match walk::query(
                        nav,
                        coverage,
                        ground,
                        game,
                        WalkSpot {
                            x: goal[0],
                            y: goal[1],
                            level: None,
                        },
                    ) {
                        walk::Reply::Ready { way, .. } => Ok(Some(Way::Walk(way.into_actual()))),
                        walk::Reply::NoRoute { .. } => Ok(None),
                        walk::Reply::Missing { tile, .. } => Err(Hold::Missing { tile }),
                        walk::Reply::Outside { .. } => Err(Hold::Outside),
                        walk::Reply::Unready { reason, .. } => Err(Hold::Unready { reason }),
                        walk::Reply::Error { kind, reason, .. } => Err(if kind == "limit" {
                            Hold::Limit { reason }
                        } else {
                            Hold::Invalid { reason }
                        }),
                    },
                }
            },
        );
        self.plans = self.plans.saturating_add(plans);
        match result {
            Ok(Some(a)) => {
                self.arrivals = self.arrivals.saturating_add(1);
                self.last_arrival = Some(a);
            }
            Ok(None) => {}
            Err(e) => self.hold = Some(e),
        }
    }
}
