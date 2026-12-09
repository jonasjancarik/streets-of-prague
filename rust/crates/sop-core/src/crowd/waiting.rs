//! Source Crowd.toHold; queues provide intent, this existing Crowd owns movement.
use super::*;
use std::sync::atomic::{AtomicUsize,Ordering};
static NEXT_SCOPE:AtomicUsize=AtomicUsize::new(1);
#[allow(deprecated,reason="Pinned portable checked atomic allocation; no wrapping scope reuse")]
pub(super) fn new_scope()->Result<usize,Error>{
    NEXT_SCOPE.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|n|n.checked_add(1))
        .map_err(|_|Error::Limit("Crowd hold owner scopes"))
}
/// Copyable identity, never an address or actor ordinal. Only the owning Crowd
/// issues nonordinary keys; a new coordinator cannot recycle its old key.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,serde::Serialize)]
pub struct HoldKey {scope:usize,generation:u64}
impl HoldKey {pub const ORDINARY:Self=Self{scope:0,generation:0};}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Hold {
    pub key:HoldKey,
    pub serial: u64,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
}
impl Hold {
    pub const fn ordinary(serial:u64,x:f64,y:f64,heading:f64)->Self{Self{key:HoldKey::ORDINARY,serial,x,y,heading}}
    fn valid(self) -> bool {
        self.serial > 0
            && [self.x, self.y, self.heading]
                .into_iter()
                .all(f64::is_finite)
    }
}
impl Crowd {
    pub fn next_hold_key(&mut self)->Result<HoldKey,Error>{
        let next=self.hold_generation.checked_add(1).ok_or(Error::Limit("Crowd hold key generation"))?;
        self.hold_generation=next;Ok(HoldKey{scope:self.hold_scope,generation:next})
    }
    fn owns_hold_key(&self,key:HoldKey)->bool{key==HoldKey::ORDINARY||(key.scope==self.hold_scope&&key.generation>0&&key.generation<=self.hold_generation)}
    pub fn hold_person(
        &mut self,
        id: CityActorId,
        hold: Hold,
        hidden: bool,
    ) -> Result<bool, Error> {
        if !hold.valid() || !self.owns_hold_key(hold.key) {
            return Err(Error::Invalid("crowd hold target"));
        }
        let Some(p) = self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .map(|p| &mut p.data)
        else {
            return Ok(false);
        };
        if p.state != State::Walk || p.hurt.is_some() || p.kept&&hold.key==HoldKey::ORDINARY {
            return Ok(false);
        }
        p.state = State::Hold;
        p.hold = Some(hold);
        p.pause = 0.;
        p.stuck = 0.;
        p.vx = 0.;
        p.vy = 0.;
        if hidden {
            p.x = hold.x;
            p.y = hold.y;
            p.heading = hold.heading;
            p.pace = 0.;
        }
        Ok(true)
    }
    pub fn move_hold(&mut self, id: CityActorId, hold: Hold) -> Result<bool, Error> {
        if !hold.valid() || !self.owns_hold_key(hold.key) {
            return Err(Error::Invalid("crowd hold update"));
        }
        let Some(p) = self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .map(|p| &mut p.data)
        else {
            return Ok(false);
        };
        if p.state != State::Hold || p.hold.is_none_or(|h| h.serial != hold.serial||h.key!=hold.key) {
            return Ok(false);
        }
        p.hold = Some(hold);
        Ok(true)
    }
    pub fn release_hold(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        id: CityActorId,
        serial: u64,
        hidden: bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool, Error> {
        self.release_hold_key(graph,env,id,HoldKey::ORDINARY,serial,hidden,random)
    }
    #[allow(clippy::too_many_arguments,reason="same Source release with explicit opaque Hold owner")]
    pub fn release_hold_key(&mut self,graph:&WalkGraph,env:&dyn Environment,id:CityActorId,key:HoldKey,serial:u64,hidden:bool,random:&mut dyn FnMut()->f64)->Result<bool,Error>{
        if !self.owns_hold_key(key){return Err(Error::Invalid("foreign Crowd hold key"));}
        let Some(i) = self.people.iter().position(|p| {
            p.id() == id
                && p.data.state == State::Hold
                && p.data.hold.is_some_and(|h| h.serial == serial&&h.key==key)
        }) else {
            return Ok(false);
        };
        let point = [self.people[i].data.x, self.people[i].data.y];
        let target = self.nearest(env, point[0], point[1])?;
        self.people[i].data.hold = None;
        if let Some(target) = target {
            if hidden {
                self.relocate_at(graph, env, id, target, random)?;
            } else {
                let p = &mut self.people[i].data;
                p.target = Some(target);
                p.state = State::Rejoin;
                p.time = 0.;
            }
        } else {
            self.people[i].data.state = State::Walk;
        }
        Ok(true)
    }
    pub fn alighter(
        &mut self,
        id: CityActorId,
        velocity: [f64; 2],
        seconds: f64,
    ) -> Result<(), Error> {
        if !velocity.into_iter().chain([seconds]).all(f64::is_finite) || seconds < 0. {
            return Err(Error::Invalid("crowd alighter intent"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("crowd alighter actor"))?
            .data;
        p.state = State::Flee;
        p.time = seconds;
        [p.vx, p.vy] = velocity;
        Ok(())
    }
    pub(super) fn to_hold(q: &Queries<'_>, p: &mut Person, dt: f64) {
        let Some(w) = p.hold else {
            p.state = State::Walk;
            return;
        };
        let dx = w.x - p.x;
        let dy = w.y - p.y;
        let d = distance(dx, dy);
        let mut moved = 0.;
        if d > if p.pace > 0.05 { 0.08 } else { 0.35 } {
            let step = d.min((p.speed * 1.4).min(0.45 + d * 1.3) * dt);
            let mut nx = p.x + dx / d * step;
            let mut ny = p.y + dy / d * step;
            if q.blocked(nx, ny, 0.) && !q.blocked(p.x, p.y, 0.) {
                if !q.blocked(nx, p.y, 0.) {
                    ny = p.y;
                } else if !q.blocked(p.x, ny, 0.) {
                    nx = p.x;
                } else {
                    let a = dy.atan2(dx);
                    nx = p.x;
                    ny = p.y;
                    for turn in [0.7, -0.7, 1.4, -1.4] {
                        let x = p.x + (a + turn).cos() * step;
                        let y = p.y + (a + turn).sin() * step;
                        if !q.blocked(x, y, 0.) {
                            nx = x;
                            ny = y;
                            break;
                        }
                    }
                }
            }
            moved = distance(nx - p.x, ny - p.y);
            p.stuck = if moved < step * 0.3 { p.stuck + dt } else { 0. };
            p.vx = if dt > 0. { (nx - p.x) / dt } else { 0. };
            p.vy = if dt > 0. { (ny - p.y) / dt } else { 0. };
            p.x = nx;
            p.y = ny;
        } else {
            p.vx = 0.;
            p.vy = 0.;
            p.stuck = 0.;
        }
        p.pace = if dt > 0. { moved / dt } else { 0. };
        let want = if moved > 0.002 {
            p.vy.atan2(p.vx)
        } else {
            w.heading
        };
        let off = (want - p.heading).sin().atan2((want - p.heading).cos());
        let turn = if moved > 0.002 { 5. } else { 2.5 };
        p.heading += clamp(off * (dt * 6.).min(1.), -turn * dt, turn * dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Clear;
    impl Environment for Clear {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
            Ok(0)
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            Ok(false)
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            Ok(Some(false))
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            _: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            Ok(())
        }
    }
    #[test]
    fn source_hold_moves_same_person_rejects_foreign_intent_and_yields_to_threat() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph = WalkGraph::default();
        let batch = graph
            .add_batch(
                serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let mut c = Crowd::new(
            &graph,
            Limits {
                people: 2,
                ..Default::default()
            },
        )
        .unwrap();
        let ids = CityIds::new(graph.budget(), 8).unwrap();
        c.prepare_at(
            &graph,
            &Clear,
            Spot {
                edge: batch.edges()[0].clone(),
                station: 2.,
            },
            Wardrobe::default(),
            &mut || 0.4,
        )
        .unwrap();
        let id = c.admit(&ids, &mut |_| true).unwrap().unwrap();
        let before = c.people()[0].person().clone();
        let hold = Hold {
            key:HoldKey::ORDINARY,
            serial: 1,
            x: before.x + 2.,
            y: before.y,
            heading: 1.,
        };
        assert!(c.hold_person(id, hold, false).unwrap());
        assert!(!c.move_hold(id, Hold { serial: 2, ..hold }).unwrap());
        c.update(
            &graph,
            &Clear,
            1. / 60.,
            &[],
            None,
            1.,
            &mut || 0.4,
            &mut |_| true,
            &mut |_, _| true,
        )
        .unwrap();
        let p = c.people()[0].person();
        assert_eq!(c.people()[0].id(), id);
        assert_eq!(p.appearance, before.appearance);
        assert_eq!(p.serial, before.serial);
        assert!(p.x > before.x && p.x < hold.x && p.pace > 0.);
        assert_eq!(p.state, State::Hold);
        assert!(
            !c.release_hold(&graph, &Clear, id, 2, false, &mut || 0.4)
                .unwrap()
        );
        assert!(
            c.release_hold(&graph, &Clear, id, 1, false, &mut || 0.4)
                .unwrap()
        );
        assert_eq!(c.people()[0].person().state, State::Rejoin);
        assert!(c.people()[0].person().hold.is_none());
        c.people[0].data.state = State::Walk;
        assert!(c.hold_person(id, hold, false).unwrap());
        let p = c.people()[0].person();
        let point = [p.x, p.y];
        c.update(
            &graph,
            &Clear,
            1. / 60.,
            &[Threat {
                x: point[0] - 1.,
                y: point[1],
                vx: 10.,
                vy: 0.,
            }],
            None,
            1.,
            &mut || 0.4,
            &mut |_| true,
            &mut |_, _| true,
        )
        .unwrap();
        assert_eq!(c.people()[0].person().state, State::Flee);
        assert!(!c.move_hold(id, hold).unwrap());
        assert!(c.retire(id));
        assert!(!c.move_hold(id, hold).unwrap());
    }
}
