//! Borrow the existing frozen Source obstacle order and exact live body owners.
//! No actor copy, identity conversion, path query or movement occurs here.
use crate::{
    native_motion::{HostBodies, Key, NativeMotion},
    native_traffic::NativeTraffic,
};
use sop_core::{
    network::NetworkError,
    traffic::{CarKey, CarMode, Obstacle},
    trams::{CarInfo, Scene},
};
pub struct Environment<'a, H> {
    pub host: &'a H,
    pub traffic: &'a NativeTraffic,
    pub motion: &'a NativeMotion,
    pub seen: &'a dyn Fn([f64; 2]) -> bool,
}
impl<H: HostBodies> Scene for Environment<'_, H> {
    fn seen(&self, p: [f64; 2]) -> bool {
        (self.seen)(p)
    }
    fn near(
        &self,
        p: [f64; 2],
        r: f64,
        visit: &mut dyn FnMut(Obstacle) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.traffic.frozen_obstacles(p, r, visit)
    }
    fn car(&self, key: CarKey) -> Result<CarInfo, NetworkError> {
        let mut found = None;
        let mut accept = |value| {
            if found.is_some() {
                Err(NetworkError::Invalid("duplicate actual tram blocker owner"))
            } else {
                found = Some(value);
                Ok(())
            }
        };
        for k in self
            .host
            .keys()
            .into_iter()
            .flatten()
            .chain((0..self.host.external_count()).filter_map(|i| self.host.external_key(i)))
        {
            let encoded = match k {
                Key::Foreground => 2,
                Key::City(id) => id.encoded(),
            };
            if encoded != key.0 {
                continue;
            }
            let body = self
                .host
                .body(k)
                .ok_or(NetworkError::Invalid("actual hosted tram blocker absent"))?;
            accept(CarInfo {
                point: [body.car.x, body.car.y],
                player: self.host.controls(k),
                mode: CarMode::Other,
                for_tram: None,
            })?;
        }
        for b in self.motion.loose() {
            let v = b.vehicle();
            if v.id().encoded() == key.0 {
                accept(CarInfo {
                    point: [v.car.x, v.car.y],
                    player: false,
                    mode: CarMode::Other,
                    for_tram: None,
                })?;
            }
        }
        for a in self.traffic.agents() {
            let v = a.vehicle();
            if v.id().encoded() == key.0 {
                accept(CarInfo {
                    point: [v.car.x, v.car.y],
                    player: false,
                    mode: CarMode::Traffic,
                    for_tram: a.for_tram(),
                })?;
            }
        }
        found.ok_or(NetworkError::Invalid(
            "actual tram blocker owner unavailable",
        ))
    }
}
