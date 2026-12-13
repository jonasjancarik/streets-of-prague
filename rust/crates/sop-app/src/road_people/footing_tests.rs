use super::*;
use sop_core::player::Clip;

struct Level;
impl Ground for Level {
    fn height(&self, _: f64, _: f64) -> f64 { 0. }
    fn solid(&self, _: f64, _: f64) -> bool { false }
}

struct Contact {
    car: Body,
    rigid: bool,
    events: Vec<Event>,
    mutations: Vec<Mutation>,
}

impl Context for Contact {
    fn body(&self, key: Key) -> Result<Body, NetworkError> {
        assert_eq!(key, self.car.key);
        Ok(self.car)
    }
    fn rigid_impact(&self, key: Key) -> Result<bool, NetworkError> {
        assert_eq!(key, self.car.key);
        Ok(self.rigid)
    }
    fn query(&mut self, _: [f64; 2]) -> Result<(), NetworkError> { Ok(()) }
    fn candidates(&self) -> usize { 1 }
    fn candidate(&self, i: usize) -> Result<Key, NetworkError> {
        assert_eq!(i, 0);
        Ok(self.car.key)
    }
    fn charge(&mut self) -> Result<(), NetworkError> { Ok(()) }
    fn record(&self) -> Result<(), NetworkError> { Ok(()) }
    fn hit(&mut self) -> Result<(), NetworkError> { Ok(()) }
    fn event(&mut self, event: Event) -> Result<(), NetworkError> {
        self.events.push(event);
        Ok(())
    }
    fn mutation(&mut self, mutation: Mutation) -> Result<(), NetworkError> {
        self.mutations.push(mutation);
        Ok(())
    }
    fn free(&mut self, _: &impl Ground, _: [f64; 2]) -> Result<bool, NetworkError> { Ok(true) }
    fn walker_free(&mut self, _: &impl Ground, _: &Game, _: [f64; 2]) -> Result<bool, NetworkError> { Ok(true) }
}

fn setup(speed: f64, rigid: bool) -> (Game, Contact) {
    let mut game = Game::default();
    game.driving = false;
    game.car.vx = speed;
    game.car.vy = 0.;
    game.walker.x = game.car.x;
    game.walker.y = game.car.y;
    let capsule = Capsule::from_car(&game.car, Some(0.)).unwrap();
    (game, Contact {
        car: Body { key: Key::Foreground, capsule },
        rigid, events: vec![], mutations: vec![],
    })
}

#[test]
fn rigid_roof_keeps_the_same_car_then_throws_above_eight() {
    let (mut game, mut contact) = setup(0., true);
    game.walker.animation.play(Clip::Jump, true, 0.06);
    let mut carrier = None;
    for _ in 0..15 {
        apply(&mut game, &Level, 1./60., &mut carrier, &mut contact).unwrap();
    }
    assert!(game.walker.perch > 0.3);
    assert_eq!(carrier.unwrap().key, Key::Foreground);
    let start = game.walker.x;
    contact.car.capsule.position[0] += 0.1;
    contact.car.capsule.speed = 8.;
    contact.car.capsule.velocity = [8., 0.];
    apply(&mut game, &Level, 1./60., &mut carrier, &mut contact).unwrap();
    assert!((game.walker.x - start - 0.1).abs() < 1e-8);
    assert_eq!(game.walker.down, 0.);
    contact.car.capsule.speed = 8.1;
    contact.car.capsule.velocity = [8.1, 0.];
    apply(&mut game, &Level, 1./60., &mut carrier, &mut contact).unwrap();
    assert!(carrier.is_none() && game.walker.down > 0.);
    assert!(matches!(contact.events.as_slice(), [Event::Shake { amount: 0.6 }]));
}

#[test]
fn rigid_outline_push_does_not_repeat_the_vehicle_impact() {
    for rigid in [false, true] {
        let (mut game, mut contact) = setup(6., rigid);
        apply(&mut game, &Level, 1./60., &mut None, &mut contact).unwrap();
        assert!(matches!(contact.mutations.last(), Some(Mutation::PlayerPush { .. })));
        assert_eq!(contact.events.is_empty(), rigid);
        assert_eq!(game.walker.down == 0., rigid);
    }
}
