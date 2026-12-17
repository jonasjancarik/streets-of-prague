//! Actual optional Source station stock/rental owner. No movement, population
//! clock, renderer, player-seat implementation or persisted rental is invented.
use crate::{
    native_motion::{self, HostBodies, Key, NativeMotion},
    native_shared_bikes_data::{self as data, Catalogue},
    native_traffic::CityLife,
    navigation::Navigation,
};
use sop_core::{
    bike_share::{self, PreparedRent, Rentals, Share, StockRequest, StockedBike, Stocking},
    city_identity::{CityActorId, CityIds},
    driving::Car,
    money::Wallet,
    network::{GraphBudget, GraphMemory, NetworkError},
    play::Ground,
    support::Support,
    traffic::CityVehicle,
};
use sop_world::{
    MapIndex,
    streaming::{Coverage, NearbyTiles},
};
use std::{mem::size_of, sync::Arc};
#[path = "native_shared_bikes_world.rs"]
pub(crate) mod world;
const MAX_BODIES: usize = 1024;
const MAX_REFS: usize = 8192;
const MAX_EVENTS: usize = 4096;
pub const STATE_BYTES: usize = 4 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Sequence,
    Unready,
    Limit,
    Unaffordable,
    Identity,
    Book(bike_share::Error),
    Motion(native_motion::Error),
    Graph(NetworkError),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "native shared bikes: {self:?}")
    }
}
impl std::error::Error for Error {}
impl From<bike_share::Error> for Error {
    fn from(e: bike_share::Error) -> Self {
        match e {
            bike_share::Error::Unready => Self::Unready,
            bike_share::Error::Limit => Self::Limit,
            bike_share::Error::Unaffordable => Self::Unaffordable,
            _ => Self::Book(e),
        }
    }
}
fn data_error(e: data::Error) -> Error {
    match e {
        data::Error::Graph(e) => Error::Graph(e),
        data::Error::Limit(_) => Error::Limit,
        _ => Error::Invalid,
    }
}
/// Must inspect the actual installed body/crank/SELF resources. This does not
/// certify ground or mint a new rider/appearance. New stock pauses when absent.
pub trait StockReady {
    fn bike(&mut self, paint: &str) -> Result<(), Error>;
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Stocked {
        key: CityActorId,
        station: usize,
    },
    Rented {
        key: CityActorId,
    },
    Returned {
        key: CityActorId,
        done: usize,
    },
    Retired {
        key: CityActorId,
    },
    Fee {
        key: CityActorId,
        done: usize,
        requested: f64,
        taken: f64,
    },
}
struct Station {
    left: f64,
    stocked: bool,
    group: bool,
    seen: bool,
}
type BodyWitness = (CityActorId, usize, [f64; 2]);
type Fee = (CityActorId, usize, f64);
struct Pending {
    row: usize,
    stock: Stocking,
    constructed: Option<StockedBike>,
    body: Option<CityVehicle>,
    accepted: bool,
}
/// Only this owner/book/version can consume its source rent preflight. Dropping
/// it spends nothing and never moves or deletes the selected body.
pub struct PreparedMount {
    owner: Arc<()>,
    revision: u64,
    key: CityActorId,
    rent: Option<PreparedRent<CityActorId>>,
    origin: Option<usize>,
}
pub struct Mount<'a> {
    owner: &'a mut NativeSharedBikes,
    wallet: &'a mut Wallet,
    now: f64,
    error: Option<Error>,
    price: Option<f64>,
}
#[derive(Clone, Copy)]
pub struct Hint<'a> {
    pub name: &'a str,
    pub seconds: f64,
    pub paid: f64,
    pub parked: bool,
}
impl Mount<'_> {
    pub fn error(&self) -> Option<Error> {
        self.error
    }
    pub fn first_cost(&self) -> Option<f64> {
        self.price
    }
}
impl crate::native_player_vehicle::CycleRent for Mount<'_> {
    type Prepared = PreparedMount;
    fn prepare(
        &mut self,
        vehicle: &CityVehicle,
    ) -> Result<Self::Prepared, crate::native_player_vehicle::Error> {
        self.price = vehicle
            .car
            .share
            .as_ref()
            .and_then(|share| self.owner.catalogue.systems().get(share.system))
            .and_then(|s| sop_core::pricing::rental_cost(s.plan(), 0.).ok());
        self.owner
            .prepare_mount(vehicle, self.now, self.wallet)
            .map_err(|e| {
                self.error = Some(e);
                crate::native_player_vehicle::Error::RentalRefused
            })
    }
    fn commit(
        &mut self,
        prepared: Self::Prepared,
        key: CityActorId,
        share: &mut Option<Share>,
    ) -> Result<(), crate::native_player_vehicle::Error> {
        self.owner
            .mount(prepared, key, share, self.now, self.wallet)
            .map_err(|e| {
                self.error = Some(e);
                crate::native_player_vehicle::Error::RentalRefused
            })
    }
}
pub struct NativeSharedBikes {
    catalogue: Arc<Catalogue>,
    ids: CityIds,
    budget: GraphBudget,
    owner: Arc<()>,
    revision: u64,
    stations: Vec<Station>,
    refs: Vec<(usize, CityActorId)>,
    near: Vec<usize>,
    nearby: NearbyTiles,
    book: Rentals<CityActorId>,
    pending: Option<Pending>,
    station_query: Option<[f64; 2]>,
    events: Vec<Event>,
    last_life: Option<u64>,
    loose_prelude: Option<u64>,
    hold: Option<&'static str>,
    fault: Option<Error>,
    work: usize,
    gone: Vec<BodyWitness>,
    ends: Vec<BodyWitness>,
    fees: Vec<Fee>,
    _memory: GraphMemory,
}
fn reserve<T>(n: usize) -> Result<Vec<T>, Error> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::Limit)?;
    if v.capacity() > n * 2 {
        return Err(Error::Limit);
    }
    Ok(v)
}
fn clock(now: f64) -> bool {
    now.is_finite() && (0. ..bike_share::WEEK).contains(&now)
}
fn temporary(e: Error) -> Option<&'static str> {
    match e {
        Error::Unready | Error::Motion(native_motion::Error::Unready) => {
            Some("actual stock support/metadata/resources unavailable")
        }
        Error::Limit
        | Error::Graph(NetworkError::Limit(_))
        | Error::Motion(native_motion::Error::Limit) => {
            Some("actual stock capacity/budget unavailable")
        }
        _ => None,
    }
}
impl NativeSharedBikes {
    /// Source current rental, otherwise first rented actual loose body. Constant
    /// slot lookups keep this bounded by rental count, with no graph/world scan.
    pub fn hint<'a>(
        &'a self,
        motion: &NativeMotion,
        player: &crate::native_player_vehicle::NativePlayerVehicle,
        game: &sop_core::play::Game,
    ) -> Option<Hint<'a>> {
        let (rental, parked) = if game.driving {
            (self.book.rental(player.city_id()?)?, false)
        } else {
            let mut first = None;
            for (id, rental) in self.book.active() {
                if let Some(order) = motion.loose_order(id)
                    && first.is_none_or(|(old, _)| order < old)
                {
                    first = Some((order, rental))
                }
            }
            (first?.1, true)
        };
        Some(Hint {
            name: &self.catalogue.systems().get(rental.system)?.name,
            seconds: rental.seconds,
            paid: rental.paid,
            parked,
        })
    }
    pub fn status_owned(
        &self,
        motion: &NativeMotion,
        player: &crate::native_player_vehicle::NativePlayerVehicle,
        game: &sop_core::play::Game,
    ) -> serde_json::Value {
        self.status_values(motion, game, player.controlled_key())
    }
    pub fn mount_hook<'a>(&'a mut self, now: f64, wallet: &'a mut Wallet) -> Mount<'a> {
        Mount {
            owner: self,
            wallet,
            now,
            error: None,
            price: None,
        }
    }
    pub fn new(
        catalogue: Arc<Catalogue>,
        index: &Arc<MapIndex>,
        budget: &GraphBudget,
        ids: CityIds,
    ) -> Result<Self, Error> {
        if !catalogue.owns_map(index) || !catalogue.owns_budget(budget) {
            return Err(Error::Identity);
        }
        let memory = budget.reserve_memory(STATE_BYTES).map_err(Error::Graph)?;
        let mut stations = reserve(catalogue.stations().len())?;
        for s in catalogue.stations() {
            stations.push(Station {
                left: s.initial_left,
                stocked: false,
                group: false,
                seen: false,
            })
        }
        let state = Self {
            catalogue,
            ids,
            budget: budget.clone(),
            owner: Arc::new(()),
            revision: 0,
            stations,
            refs: reserve(MAX_REFS)?,
            near: reserve(4096)?,
            nearby: NearbyTiles::new(64).map_err(|_| Error::Limit)?,
            book: Rentals::new(MAX_BODIES)?,
            pending: None,
            station_query: None,
            events: reserve(MAX_EVENTS)?,
            last_life: None,
            loose_prelude: None,
            hold: None,
            fault: None,
            work: 0,
            gone: reserve(MAX_BODIES)?,
            ends: reserve(MAX_BODIES)?,
            fees: reserve(MAX_BODIES)?,
            _memory: memory,
        };
        // Includes every future bounded book string and the one pending source
        // constructor; actual body leases are charged separately by Core.
        if state.retained_bytes() + MAX_BODIES * 3 * bike_share::MAX_STATION_BYTES + 16384
            > STATE_BYTES
        {
            return Err(Error::Limit);
        }
        Ok(state)
    }
    /// Cold Source publication replaces the placeholder city namespace. The
    /// untouched rental/station owner follows that SAME newly published pool;
    /// active stock, rentals, receipts or a partial constructor can never move.
    pub(crate) fn bind_unstarted_city(&mut self, ids: CityIds) -> Result<(), Error> {
        if self.revision != 0 || self.last_life.is_some() || self.pending.is_some()
            || self.fault.is_some() || !self.refs.is_empty() || !self.events.is_empty()
            || self.book.active().next().is_some()
            || self.stations.iter().any(|s|s.stocked || s.group || s.seen)
        { return Err(Error::Identity); }
        self.ids = ids;
        Ok(())
    }
    pub(crate) fn owns_city(&self,ids:&CityIds)->bool{self.ids.same_pool(ids)}
    pub fn catalogue(&self) -> &Arc<Catalogue> {
        &self.catalogue
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    /// Transport receipt only, not a game clock. A failed pure preflight keeps
    /// the previous sequence/events, so presentation must not replay them.
    pub fn event_sequence(&self) -> u64 {
        self.revision
    }
    pub fn photo_rewind(&mut self, seconds: f64) -> Result<(), Error> {
        Ok(self.book.photo_rewind(seconds)?)
    }
    pub fn rentals(&self) -> &Rentals<CityActorId> {
        &self.book
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    /// Retain the actual sampled bike even when the player leaves its
    /// district. Before a draw, station preparation may need standAt(20)
    /// followed by walkNear(40). Only a failed query requests that area.
    pub fn stock_support(&self) -> Option<[[f64; 2]; 2]> {
        let ([x, y], radius) = if let Some(p) = &self.pending {
            let car = p.body.as_ref().map(|b| &b.car)
                .or_else(|| p.constructed.as_ref().map(|b| b.car()))
                .or_else(|| p.stock.pending());
            // Capacity or model waits between candidates have no sampled
            // constructor requiring world support.
            let car = car?;
            ([car.x, car.y], 8.)
        } else {
            (self.station_query?, 60.)
        };
        Some([[x - radius, y - radius], [x + radius, y + radius]])
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    fn ready(&self) -> Result<(), Error> {
        if let Some(e) = self.fault {
            Err(e)
        } else {
            self.revision.checked_add(1).ok_or(Error::Limit).map(|_| ())
        }
    }
    fn begin(&mut self) -> Result<(), Error> {
        self.ready()?;
        self.revision += 1;
        self.events.clear();
        self.hold = None;
        Ok(())
    }
    fn event(&mut self, e: Event) -> Result<(), Error> {
        if self.events.len() == MAX_EVENTS {
            return Err(Error::Limit);
        }
        self.events.push(e);
        Ok(())
    }
    fn finish<T>(&mut self, result: Result<T, Error>) -> Result<T, Error> {
        if let Err(e) = &result {
            self.fault = Some(*e)
        }
        result
    }
    pub fn prepare_mount(
        &self,
        vehicle: &CityVehicle,
        now: f64,
        wallet: &Wallet,
    ) -> Result<PreparedMount, Error> {
        self.ready()?;
        if !clock(now) {
            return Err(Error::Invalid);
        }
        let key = vehicle.id();
        let (rent, origin) = if let Some(share) = &vehicle.car.share {
            if !vehicle.is_source_shared_bike() {
                return Err(Error::Identity);
            }
            let system = self
                .catalogue
                .systems()
                .get(share.system)
                .ok_or(Error::Identity)?;
            if vehicle.paint() != system.colour
                || self
                    .book
                    .rental(key)
                    .is_some_and(|r| r.system != share.system || share.station.is_some())
            {
                return Err(Error::Identity);
            }
            let origin = self.catalogue.stations().iter().position(|s| {
                s.system == share.system && Some(s.id.as_str()) == share.station.as_deref()
            });
            if share.station.is_some() && origin.is_none() {
                return Err(Error::Identity);
            }
            (
                Some(
                    self.book
                        .prepare_rent(key, share, now, system.plan(), |n| wallet.has(n))?,
                ),
                origin,
            )
        } else {
            if self.book.rental(key).is_some() {
                return Err(Error::Identity);
            }
            (None, None)
        };
        Ok(PreparedMount {
            owner: self.owner.clone(),
            revision: self.revision,
            key,
            rent,
            origin,
        })
    }
    /// Call synchronously AFTER the real return-slot reservation and every seat
    /// readiness check, BEFORE takeSeat. Only share and the actual Wallet change.
    pub fn mount(
        &mut self,
        prepared: PreparedMount,
        key: CityActorId,
        share: &mut Option<Share>,
        now: f64,
        wallet: &mut Wallet,
    ) -> Result<(), Error> {
        self.ready()?;
        if !Arc::ptr_eq(&self.owner, &prepared.owner)
            || prepared.revision != self.revision
            || prepared.key != key
            || !clock(now)
        {
            return Err(Error::Sequence);
        }
        if prepared.rent.is_some() != share.is_some() {
            return Err(Error::Identity);
        }
        self.begin()?;
        let result = (|| {
            if let Some(rent) = prepared.rent {
                let fresh =
                    self.book
                        .rent(rent, key, share.as_mut().ok_or(Error::Identity)?, now)?;
                if fresh {
                    if let Some(row) = prepared.origin {
                        self.stations[row].left = (self.stations[row].left - 1.).max(0.)
                    }
                    self.event(Event::Rented { key })?
                }
            }
            if share.is_some() {
                self.charge_inner(now, wallet)
            } else {
                Ok(())
            }
        })();
        self.finish(result)
    }
    fn charge_inner(&mut self, now: f64, wallet: &mut Wallet) -> Result<(), Error> {
        let catalogue = &self.catalogue;
        self.book.charge(
            now,
            |s| {
                catalogue
                    .systems()
                    .get(s)
                    .map(|s| s.plan())
                    .ok_or(bike_share::Error::Invalid)
            },
            |n| wallet.take(n, "shared bike"),
        )?;
        Ok(())
    }
    /// Call with the SAME real returned loose body after actual leaveCar. Source
    /// charges all rentals only when that actual body has a share association,
    /// after loose publication and before return/banner and subsequent hurt.
    /// Missing
    /// station means parked rental, not abandonment or an invented return.
    pub fn leave(
        &mut self,
        key: CityActorId,
        car: &mut Car,
        now: f64,
        wallet: &mut Wallet,
    ) -> Result<Option<usize>, Error> {
        self.ready()?;
        if !clock(now) {
            return Err(Error::Invalid);
        }
        if car.share.is_none() {
            if self.book.rental(key).is_some() {
                return Err(Error::Identity);
            }
            return Ok(None);
        }
        let share = car.share.as_ref().ok_or(Error::Identity)?;
        if self
            .book
            .rental(key)
            .is_some_and(|r| r.system != share.system)
        {
            return Err(Error::Identity);
        }
        if !matches!(
            car.kind(),
            sop_core::driving::VehicleKind::TwoWheel(sop_core::two_wheel::Kind::Bike)
        ) || self.catalogue.systems().get(share.system).is_none()
        {
            return Err(Error::Identity);
        }
        let row = self
            .catalogue
            .returned_at(share.system, [car.x, car.y])
            .map_err(data_error)?;
        if row.is_some() && self.refs.len() == MAX_REFS {
            return Err(Error::Limit);
        }
        self.begin()?;
        let result = (|| {
            self.charge_inner(now, wallet)?;
            let id = row.map(|i| self.catalogue.stations()[i].id.as_str());
            let done = self
                .book
                .leave(key, car.share.as_mut().ok_or(Error::Identity)?, now, id)?;
            if let (Some(row), Some(done)) = (row, done) {
                self.stations[row].left += 1.;
                self.stations[row].group = true;
                self.refs.push((row, key));
                self.event(Event::Returned { key, done })?
            }
            Ok(done)
        })();
        self.finish(result)
    }
    /// Genuine .5s CityLife receipt, after contacts/R1 publication and before
    /// refill. No caller-supplied clock/timer or second population scheduler.
    #[allow(clippy::too_many_arguments)]
    pub fn rental_active(&self,key:CityActorId)->bool{self.book.rental(key).is_some()}
    /// Existing Source life only; removal/Scene retirement belongs to the SAME
    /// loose-owner transaction. No fee/RNG/station work runs before scatter.
    pub fn begin_loose_life(&mut self,life:&CityLife,index:&Arc<MapIndex>)->Result<(),Error>{
        self.ready()?;
        if !self.catalogue.owns_map(index)||self.last_life.is_some_and(|s|life.sequence()<=s)||!clock(life.clock()){return Err(Error::Sequence);}
        if self.loose_prelude==Some(life.sequence()){return Ok(());}
        if self.loose_prelude.is_some(){return Err(Error::Sequence);}
        self.gone.clear();self.loose_prelude=Some(life.sequence());Ok(())
    }
    pub fn loose_far_ready(&self,life:&CityLife,vehicle:&CityVehicle)->Result<(),Error>{
        if self.loose_prelude!=Some(life.sequence())||!vehicle.has_city_owner(&self.ids)||!vehicle.is_source_shared_bike()
            ||vehicle.car.share.as_ref().is_none_or(|s|s.system>=self.catalogue.systems().len())
            ||self.gone.len()>=self.gone.capacity()||self.gone.iter().any(|(id,_,_)|*id==vehicle.id()) {return Err(Error::Identity);}
        Ok(())
    }
    pub fn loose_far_removed(&mut self,life:&CityLife,vehicle:&CityVehicle)->Result<(),Error>{
        self.loose_far_ready(life,vehicle)?;
        let share=vehicle.car.share.as_ref().ok_or(Error::Identity)?;
        self.gone.push((vehicle.id(),share.system,[vehicle.car.x,vehicle.car.y]));Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn on_city_life(
        &mut self,
        life: &CityLife,
        index: &Arc<MapIndex>,
        navigation: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
        hosts: &impl HostBodies,
        motion: &mut NativeMotion,
        wallet: &mut Wallet,
        random: &mut dyn FnMut() -> f64,
        protected_ids: Result<usize, Error>,
        ready: &mut impl StockReady,
    ) -> Result<(), Error> {
        self.ready()?;
        if !self.catalogue.owns_map(index)
            || !self.budget.same_owner(navigation.walk.budget())
            || !self.budget.same_owner(navigation.drive.budget())
        {
            return Err(Error::Identity);
        }
        if self.last_life.is_some_and(|s| life.sequence() <= s) || !clock(life.clock()) {
            return Err(Error::Sequence);
        }
        motion
            .stock_room()
            .or_else(|e| {
                if e == native_motion::Error::Limit {
                    Ok(())
                } else {
                    Err(e)
                }
            })
            .map_err(Error::Motion)?;
        self.begin()?;
        self.last_life = Some(life.sequence());
        self.work = 0;
        let preluded=self.loose_prelude==Some(life.sequence());
        if self.loose_prelude.is_some()&&!preluded{return Err(Error::Sequence);}
        if preluded{for i in 0..self.gone.len(){self.event(Event::Retired{key:self.gone[i].0})?;}}
        let result = self.life_impl(
            life.clock(),
            preluded,
            navigation,
            coverage,
            ground,
            hosts,
            motion,
            wallet,
            random,
            protected_ids,
            ready,
        );
        self.loose_prelude=None;
        self.finish(result)
    }
    #[allow(clippy::too_many_arguments)]
    fn life_impl(
        &mut self,
        now: f64,
        preluded: bool,
        navigation: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
        hosts: &impl HostBodies,
        motion: &mut NativeMotion,
        wallet: &mut Wallet,
        random: &mut dyn FnMut() -> f64,
        protected_ids: Result<usize, Error>,
        ready: &mut impl StockReady,
    ) -> Result<(), Error> {
        let me = crate::native_traffic::population_point(hosts.game(), hosts.player_air().map(|(_,p)|p));
        // Source removes far loose members before charge. Retain genuine
        // removal values until update/fee; no failed lookup becomes a witness.
        if !preluded { self.gone.clear(); }
        self.fees.clear();
        self.ends.clear();
        if !preluded {
        for i in (0..motion.loose().len()).rev() {
            let v = motion.loose()[i].vehicle();
            if v.is_source_shared_bike() && (v.car.x - me[0]).hypot(v.car.y - me[1]) > 600. {
                let share = v.car.share.as_ref().ok_or(Error::Identity)?;
                let witness = (v.id(), share.system, [v.car.x, v.car.y]);
                let v = motion.retire_shared_far(i, me).map_err(Error::Motion)?;
                self.event(Event::Retired { key: v.id() })?;
                if self.book.rental(v.id()).is_some() {
                    self.gone.push(witness);
                }
                drop(v);
            }
        }
        }
        self.charge_inner(now, wallet)?;
        // Actual removed rented bodies are ended during Source update, before
        // stock. Fees are spent only AFTER that update, in source rental order.
        for (key, rental) in self.book.active() {
            if let Some((_, _, point)) = self.gone.iter().find(|(id, _, _)| *id == key) {
                self.ends.push((key, rental.system, *point))
            }
        }
        for i in 0..self.ends.len() {
            let (key, system, point) = self.ends[i];
            let fee = self
                .catalogue
                .abandonment_fee(system, point)
                .map_err(data_error)?;
            if let Some((done, requested)) = self.book.abandon(key, now, fee)? {
                self.fees.push((key, done, requested));
            }
        }
        // Source station Map filtering. An unlisted body does not imply rental
        // retirement; only the authenticated far-removal witness above does.
        for st in &mut self.stations {
            st.seen = false
        }
        self.refs.retain(|(row, key)| {
            let keep = motion.vehicle(*key).is_some_and(|v| {
                v.car.share.as_ref().is_some_and(|s| {
                    s.station.as_deref() == Some(self.catalogue.stations()[*row].id.as_str())
                })
            });
            if keep {
                self.stations[*row].seen = true
            }
            keep
        });
        for st in &mut self.stations {
            if st.group && !st.seen {
                st.group = false;
                st.stocked = false
            }
        }
        let stock = self.stock_near(
            me,
            navigation,
            coverage,
            ground,
            hosts,
            motion,
            random,
            protected_ids,
            ready,
        );
        // Parked active bodies: actual burn/distance, Source Map order.
        self.ends.clear();
        for (key, rental) in self.book.active() {
            if hosts.controls(Key::City(key)) {
                continue;
            }
            let car = motion
                .vehicle(key)
                .map(|v| &v.car)
                .or_else(|| hosts.logical_car(Key::City(key)))
                .ok_or(Error::Identity)?;
            if car.burnt == Some(true) || (car.x - me[0]).hypot(car.y - me[1]) > 300. {
                self.ends.push((key, rental.system, [car.x, car.y]));
            }
        }
        for i in 0..self.ends.len() {
            let (key, system, point) = self.ends[i];
            let fee = self
                .catalogue
                .abandonment_fee(system, point)
                .map_err(data_error)?;
            if let Some((done, requested)) = self.book.abandon(key, now, fee)? {
                self.fees.push((key, done, requested));
            }
        }
        for i in 0..self.fees.len() {
            let (key, done, requested) = self.fees[i];
            let taken = wallet.take(requested, "shared bike left outside a station");
            self.event(Event::Fee {
                key,
                done,
                requested,
                taken,
            })?
        }
        if let Err(e) = stock {
            if let Some(hold) = temporary(e) {
                self.hold = Some(hold);
                return Ok(());
            }
            return Err(e);
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn stock_near(
        &mut self,
        me: [f64; 2],
        navigation: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
        hosts: &impl HostBodies,
        motion: &mut NativeMotion,
        random: &mut dyn FnMut() -> f64,
        protected_ids: Result<usize, Error>,
        ready: &mut impl StockReady,
    ) -> Result<(), Error> {
        let protected = protected_ids?;
        if protected > self.ids.capacity() {
            return Err(Error::Invalid);
        }
        self.station_query = None;
        self.near.clear();
        self.catalogue
            .near(me[0], me[1], 300., |row, _| self.near.push(row))
            .map_err(data_error)?;
        let catalogue = self.catalogue.clone();
        let mut offset = 0;
        while self.pending.is_some() || offset < self.near.len() {
            let row = if let Some(p) = &self.pending {
                p.row
            } else {
                let row = self.near[offset];
                offset += 1;
                row
            };
            if self.pending.is_none() {
                if self.stations[row].stocked {
                    continue;
                }
                let st = &catalogue.stations()[row];
                // Exact Source loaded contract: unavailable/255 anchor skips it.
                if matches!(ground.placement_cell(st.x, st.y), None | Some(255)) {
                    continue;
                }
                ready.bike(&catalogue.systems()[st.system].colour)?;
                let mut env = world::Environment {
                    navigation,
                    coverage,
                    ground,
                    nearby: &mut self.nearby,
                    work: &mut self.work,
                    overlaps: |x, y| overlap(hosts, motion, x, y),
                };
                let stock = Stocking::prepare(
                    StockRequest {
                        system: st.system,
                        station: &st.id,
                        paint: &catalogue.systems()[st.system].colour,
                        point: [st.x, st.y],
                        left: self.stations[row].left,
                    },
                    &mut env,
                ).inspect_err(|e| {
                    if matches!(e, bike_share::Error::Unready) {
                        self.station_query = Some([st.x, st.y]);
                    }
                })?;
                self.stations[row].stocked = true;
                self.pending = Some(Pending {
                    row,
                    stock,
                    constructed: None,
                    body: None,
                    accepted: false,
                });
            }
            let st = &catalogue.stations()[row];
            ready.bike(&catalogue.systems()[st.system].colour)?;
            loop {
                let pending = self.pending.as_mut().ok_or(Error::Sequence)?;
                if let Some(body) = pending.body.take() {
                    let id = body.id();
                    let replace_group = !pending.accepted;
                    if self.refs.len() == MAX_REFS {
                        pending.body = Some(body);
                        return Err(Error::Limit);
                    }
                    match motion.insert_stocked_bike(body, ground) {
                        Ok(()) => {
                            // Source bikes.set(st,cars) replaces an existing
                            // return group only when this stock batch has an
                            // actual accepted bike. A zero-output batch keeps it.
                            if replace_group {
                                self.refs.retain(|(old, _)| *old != row)
                            }
                            self.pending.as_mut().unwrap().accepted = true;
                            self.refs.push((row, id));
                            self.stations[row].group = true;
                            self.event(Event::Stocked {
                                key: id,
                                station: row,
                            })?
                        }
                        Err(r) => {
                            self.pending.as_mut().unwrap().body = Some(r.vehicle);
                            return Err(Error::Motion(r.error));
                        }
                    }
                    continue;
                }
                if let Some(stocked) = pending.constructed.take() {
                    if self.ids.available() <= protected {
                        pending.constructed = Some(stocked);
                        return Err(Error::Limit);
                    }
                    // Source has already consumed heading and paint. A
                    // permanent cut in the chassis envelope cannot be fixed
                    // by streaming. Reject only this unpublished proposal,
                    // before allocating an actor identity or physics lease.
                    if crate::native_traffic::birth_outside_map(ground, stocked.car())
                        .map_err(Error::Graph)? {
                        continue;
                    }
                    let mut support = Support::default();
                    if !ground.ready(stocked.car().x, stocked.car().y) {
                        pending.constructed = Some(stocked);
                        return Err(Error::Unready);
                    }
                    support.track(ground, stocked.car().x, stocked.car().y);
                    if support.height.is_none_or(|h| !h.is_finite()) {
                        pending.constructed = Some(stocked);
                        return Err(Error::Invalid);
                    }
                    match CityVehicle::from_stocked_bike(&self.budget, &self.ids, stocked, support)
                    {
                        Ok(body) => pending.body = Some(body),
                        Err(r) => {
                            pending.constructed = Some(r.stocked);
                            return Err(Error::Graph(r.error));
                        }
                    }
                    continue;
                }
                if pending.stock.complete() {
                    self.pending = None;
                    break;
                }
                if self.ids.available() <= protected {
                    return Err(Error::Limit);
                }
                motion.stock_room().map_err(Error::Motion)?;
                let mut env = world::Environment {
                    navigation,
                    coverage,
                    ground,
                    nearby: &mut self.nearby,
                    work: &mut self.work,
                    overlaps: |x, y| overlap(hosts, motion, x, y),
                };
                pending.constructed = pending.stock.next(&mut env, random)?;
            }
        }
        Ok(())
    }
    /// Explicit diagnostic/capture only. No status allocation or graph scan is
    /// performed during simulation or proximity queries.
    #[allow(
        dead_code,
        reason = "Legacy borrowed-host diagnostic API retained for focused CPU callers"
    )]
    pub fn status(&self, motion: &NativeMotion, hosts: &impl HostBodies) -> serde_json::Value {
        self.status_values(motion, hosts.game(), hosts.controlled_key())
    }
    fn status_values(
        &self,
        motion: &NativeMotion,
        game: &sop_core::play::Game,
        controlled: Key,
    ) -> serde_json::Value {
        let rows:Vec<_>=motion.loose().iter().filter(|v|v.vehicle().is_source_shared_bike()).map(|v|{let b=v.vehicle();serde_json::json!({"id":b.id(),"system":b.car.share.as_ref().map(|s|s.system),"station_id":b.car.share.as_ref().and_then(|s|s.station.as_deref()),"rented":self.book.rental(b.id()).is_some(),"x":b.car.x,"y":b.car.y,"h":b.car.h,"height":b.support.height,"paint":b.paint(),"held":v.held()})}).collect();
        let active:Vec<_>=self.book.active().map(|(key,rental)|serde_json::json!({"key":key,"rental":rental,"controlled":game.driving&&controlled==Key::City(key)})).collect();
        let mut return_error = None;
        let near_return = if game.driving
            && let Key::City(id) = controlled
        {
            if self.book.rental(id).is_some() {
                match self.return_station(&game.car){Ok(st)=>st.map(|s|serde_json::json!({"id":s.id,"system":s.system,"name":s.name,"x":s.x,"y":s.y})),Err(e)=>{return_error=Some(format!("{e}"));None}}
            } else {
                None
            }
        } else {
            None
        };
        serde_json::json!({"profile":"native_known_source_shared_bikes","systems":self.catalogue.systems().iter().map(|s|serde_json::json!({"id":s.id,"name":s.name,"colour":s.colour})).collect::<Vec<_>>(),"station_count":self.stations.len(),"stocked_stations":self.stations.iter().filter(|s|s.stocked).count(),"near_stations":self.near.iter().take(64).map(|&row|{let s=&self.catalogue.stations()[row];serde_json::json!({"row":row,"system":s.system,"id":s.id,"name":s.name,"x":s.x,"y":s.y,"capacity":s.capacity,"left":self.stations[row].left,"stocked":self.stations[row].stocked})}).collect::<Vec<_>>(),"near_stations_truncated":self.near.len()>64,"bikes":rows,"active":active,"done":self.book.done(),"events":self.events,"near_return":near_return,"return_error":return_error,"pending":self.pending.as_ref().map(|p|p.row),"has_pending":self.pending(),"hold":self.hold,"fault":self.fault().map(|e|format!("{e}")),"last_life":self.last_life,"work":self.work,"reserved_bytes":STATE_BYTES,"retained_bytes":self.retained_bytes()})
    }
    pub fn return_station(&self, car: &Car) -> Result<Option<&data::Station>, Error> {
        let Some(share) = &car.share else {
            return Ok(None);
        };
        if self.catalogue.systems().get(share.system).is_none() {
            return Err(Error::Identity);
        }
        self.catalogue
            .returned_at(share.system, [car.x, car.y])
            .map(|row| row.map(|i| &self.catalogue.stations()[i]))
            .map_err(data_error)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.stations.capacity() * size_of::<Station>()
            + self.refs.capacity() * size_of::<(usize, CityActorId)>()
            + self.near.capacity() * size_of::<usize>()
            + self.events.capacity() * size_of::<Event>()
            + (self.gone.capacity() + self.ends.capacity()) * size_of::<BodyWitness>()
            + self.fees.capacity() * size_of::<Fee>()
            + self.book.retained_bytes()
            + self.nearby.retained_bytes()
            - size_of::<NearbyTiles>()
            + self
                .pending
                .as_ref()
                .map_or(0, |p| p.stock.retained_bytes())
    }
}
fn overlap(
    hosts: &impl HostBodies,
    motion: &NativeMotion,
    x: f64,
    y: f64,
) -> Result<bool, bike_share::Error> {
    let hit = |c: &Car| (c.x - x).abs() < 0.6 && (c.y - y).abs() < 0.6;
    for key in hosts.keys().into_iter().flatten() {
        if !hosts.controls(key) && hit(hosts.body(key).ok_or(bike_share::Error::Invalid)?.car) {
            return Ok(true);
        }
    }
    Ok(motion.loose().iter().any(|v| hit(&v.vehicle().car)))
}
#[cfg(test)]
mod cold_city_identity_tests {
    use super::*;
    #[test]
    fn untouched_station_owner_follows_published_city_without_reusing_starter_identity() {
        let data=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index=Arc::new(MapIndex::decode(&std::fs::read(data.join("index.json")).unwrap()).unwrap());
        let nav=Navigation::default();let budget=nav.drive.budget();
        let old=CityIds::new(budget,1024).unwrap();
        let published=CityIds::new_with_crowd_pool(budget,1024,2416).unwrap();
        let starter=published.allocate().unwrap();
        let source=Catalogue::prepare(&index,&std::fs::read(data.join("bikes.json")).unwrap(),budget,&mut||false).unwrap();
        let mut book=NativeSharedBikes::new(source,&index,budget,old.clone()).unwrap();
        let bytes=budget.usage().bytes;
        assert!(book.owns_city(&old));assert!(!book.owns_city(&published));
        book.bind_unstarted_city(published.clone()).unwrap();
        assert!(book.owns_city(&published));assert!(!book.owns_city(&old));
        let stock=book.ids.allocate().unwrap();
        assert!(published.owns(&stock));assert!(!old.owns(&stock));
        assert_ne!(starter.id(),stock.id());assert_eq!(budget.usage().bytes,bytes);
        book.begin().unwrap();
        assert!(matches!(book.bind_unstarted_city(old),Err(Error::Identity)));
        let next=book.ids.allocate().unwrap();assert!(published.owns(&next));
    }
}
