use sop_core::{
    arrest::{Arrest, Body, Host, Officer, Phase},
    driving::Car,
    interaction::{Door, Point},
    network::NetworkError,
    player::Walker,
    vehicle::{self, FourWheelClass},
};
struct Actual {
    walker: Walker,
    cars: [Car; 2],
    officer: Officer,
    events: Vec<&'static str>,
    visible: bool,
    driving: bool,
    fail_taken: bool,
}
impl Actual {
    fn new() -> Self {
        Self {
            walker: Walker::default(),
            cars: [
                Car::new(0., 0., 0.),
                Car::from_profile(
                    vehicle::profile(FourWheelClass::Police, None).unwrap(),
                    2.,
                    0.,
                    0.,
                )
                .unwrap(),
            ],
            officer: Officer {
                point: [0., 2.],
                heading: 0.,
                velocity: [0., 0.],
                led: false,
                animation: Default::default(),
            },
            events: vec![],
            visible: true,
            driving: true,
            fail_taken: false,
        }
    }
}
impl Host for Actual {
    type Car = usize;
    type Person = usize;
    fn walker(&self) -> &Walker {
        &self.walker
    }
    fn walker_mut(&mut self) -> &mut Walker {
        &mut self.walker
    }
    fn officer(&self, id: usize) -> Result<&Officer, NetworkError> {
        if id == 0 {
            Ok(&self.officer)
        } else {
            Err(NetworkError::Invalid("foreign officer"))
        }
    }
    fn officer_mut(&mut self, id: usize) -> Result<&mut Officer, NetworkError> {
        if id == 0 {
            Ok(&mut self.officer)
        } else {
            Err(NetworkError::Invalid("foreign officer"))
        }
    }
    fn officer_car(&self, id: usize) -> Result<usize, NetworkError> {
        self.officer(id)?;
        Ok(1)
    }
    fn body(&self, key: usize) -> Result<Body, NetworkError> {
        Body::from_car(
            self.cars
                .get(key)
                .ok_or(NetworkError::Invalid("missing actual body"))?,
        )
    }
    fn doors(&self, key: usize) -> Result<&[Door], NetworkError> {
        Ok(&self
            .cars
            .get(key)
            .ok_or(NetworkError::Invalid("missing actual body"))?
            .interaction_geometry
            .doors)
    }
    fn blocked(&self, _: Point) -> Result<bool, NetworkError> {
        Ok(false)
    }
    fn open(&mut self, key: usize, door: u8, on: bool) -> Result<(), NetworkError> {
        self.cars
            .get_mut(key)
            .ok_or(NetworkError::Invalid("missing actual door body"))?
            .open_door(door, on);
        Ok(())
    }
    fn with_car_walker<T>(
        &mut self,
        key: usize,
        f: impl FnOnce(&Car, &mut Walker) -> T,
    ) -> Result<T, NetworkError> {
        Ok(f(
            self.cars
                .get(key)
                .ok_or(NetworkError::Invalid("missing actual pose body"))?,
            &mut self.walker,
        ))
    }
    fn leave(&mut self, key: usize, at: Option<Point>) -> Result<(), NetworkError> {
        assert_eq!(key, 0);
        assert!(self.driving);
        self.driving = false;
        self.events.push("leave");
        if let Some([x, y]) = at {
            self.walker.x = x;
            self.walker.y = y;
        }
        Ok(())
    }
    fn hold(&mut self, on: bool) -> Result<(), NetworkError> {
        self.events.push(if on { "hold" } else { "unhold" });
        Ok(())
    }
    fn fade(&mut self, on: bool) -> Result<(), NetworkError> {
        self.events.push(if on { "dark" } else { "light" });
        Ok(())
    }
    fn visible(&mut self, on: bool) -> Result<(), NetworkError> {
        self.visible = on;
        Ok(())
    }
    fn taken(&mut self) -> Result<(), NetworkError> {
        self.events.push("taken");
        if self.fail_taken {
            Err(NetworkError::Invalid("actual transition failure"))
        } else {
            Ok(())
        }
    }
    fn done(&mut self) -> Result<(), NetworkError> {
        self.events.push("done");
        Ok(())
    }
}
#[test]
fn actual_doors_shared_getin_then_cuffs_lead_dark_taken_and_done_order() {
    let mut host = Actual::new();
    let mut arrest = Arrest::default();
    arrest.begin(&mut host, Some(0), Some(0), false).unwrap();
    assert!(host.officer.led);
    let mut phases = vec![];
    for _ in 0..1200 {
        if let Some(p) = arrest.phase()
            && phases.last() != Some(&p)
        {
            phases.push(p);
        }
        arrest.update(&mut host, 1. / 60.).unwrap();
        if !arrest.active() {
            break;
        }
    }
    assert!(!arrest.active());
    assert!(arrest.fault().is_none());
    assert!(!host.driving && host.visible && !host.officer.led);
    assert_eq!(
        phases,
        [
            Phase::Door,
            Phase::Out,
            Phase::Hands,
            Phase::Cuff,
            Phase::Lead,
            Phase::Seat,
            Phase::Back
        ]
    );
    assert_eq!(
        host.events,
        ["hold", "leave", "dark", "unhold", "taken", "light", "done"]
    );
    // Arrest is policy/choreography only. Actual car bodies have not moved.
    assert_eq!([host.cars[0].x, host.cars[0].y], [0., 0.]);
    assert_eq!([host.cars[1].x, host.cars[1].y], [2., 0.]);
}
#[test]
fn source_foot_tackle_and_partial_taken_error_never_replay() {
    let mut host = Actual::new();
    host.driving = false;
    host.walker.vx = 6.;
    host.fail_taken = true;
    let mut arrest = Arrest::default();
    arrest.begin(&mut host, Some(0), None, true).unwrap();
    let mut phases = vec![];
    for _ in 0..1200 {
        if let Some(p) = arrest.phase()
            && phases.last() != Some(&p)
        {
            phases.push(p);
        }
        if arrest.update(&mut host, 1. / 60.).is_err() {
            break;
        }
    }
    assert!(phases.starts_with(&[Phase::Down, Phase::Pin, Phase::Up, Phase::Lead]));
    assert_eq!(arrest.phase(), Some(Phase::Back));
    assert!(arrest.fault().is_some());
    assert!(arrest.active());
    assert!(!host.events.contains(&"leave"));
    assert_eq!(host.events.iter().filter(|&&e| e == "taken").count(), 1);
    let events = host.events.clone();
    assert!(arrest.update(&mut host, 1. / 60.).is_err());
    assert_eq!(host.events, events);
}
