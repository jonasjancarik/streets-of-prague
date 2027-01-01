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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_traffic::parked_queries::Builder;
    use sop_core::{city_identity::CityIds,network::DriveGraph,play::Game,support::Support,vehicle::FourWheelClass};
    use sop_world::{MapIndex,streaming::{Budget,Cache}};
    use std::{path::PathBuf,sync::Arc};

    #[test]
    fn logical_parked_tram_blocker_uses_current_full_id_owner_and_rejects_stale_or_duplicate_dtos(){
        let graph=DriveGraph::default();
        let ids=CityIds::new_with_parked_pool(graph.budget(),4,0,1).unwrap();
        let pool=ids.parked_pool().unwrap();let mut room=pool.reserve_capacity(1).unwrap();
        let (profile,paint)=sop_core::traffic::source_constructor_profile(FourWheelClass::Hatch,&mut||0.5).unwrap();
        let car=sop_core::driving::Car::from_profile(profile,31.25,-44.5,0.3).unwrap();
        let mut support=Support::default();assert!(support.restore_surface(car.x,car.y,0,0.));
        let parked=sop_core::traffic::ParkedCar::from_prepared(&pool,&mut room,car,support,paint).unwrap();
        let key=CarKey(parked.id().encoded());let point=[parked.car().x,parked.car().y];
        let path=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now/index.json");
        let index=Arc::new(MapIndex::decode(&std::fs::read(path).unwrap()).unwrap());
        let cache=Cache::<()>::new(Budget{cpu_bytes:8*1024*1024,..Default::default()}).unwrap();
        let mut builder=Builder::reserve(&cache,1,Builder::circle_count(parked.car()).unwrap()).unwrap();
        builder.push(parked.id(),parked.car(),parked.support()).unwrap();
        let bank=builder.finish(&index,1,&pool).unwrap();let frozen=bank.frame();
        let mut traffic=NativeTraffic::new(&graph,ids,crate::native_traffic::Limits{agents:4,..Default::default()}).unwrap();
        traffic.install_parked_sources(&cache,&index,1,std::iter::once(bank.clone())).unwrap();
        let motion=NativeMotion::with_graph(crate::native_motion::Limits{loose:4,slots:16,candidates:32,pairs:32,events:32},graph.budget()).unwrap();
        let host=Game::default();let seen=|_|true;
        {
            let scene=Environment{host:&host,traffic:&traffic,motion:&motion,seen:&seen};
            let mut visits = 0;
            scene.near(point, 8., &mut |o, axis| {
                assert_eq!(o.car_key, Some(key));
                assert!((axis[0] - 0.3_f64.cos()).abs() < 1e-7);
                assert!((axis[1] - 0.3_f64.sin()).abs() < 1e-7);
                visits += 1;
                Ok(())
            }).unwrap();
            assert!(visits > 0);
            let car=scene.car(key).unwrap();assert_eq!(car.point,point);assert!(!car.player);assert_eq!(car.mode,CarMode::Other);assert!(car.for_tram.is_none());
            assert!(scene.car(CarKey(1)).is_err(),"unowned identity still refuses");
        }
        traffic.install_parked_sources(&cache,&index,1,[bank.clone(),bank.clone()].into_iter()).unwrap();
        assert!(Environment{host:&host,traffic:&traffic,motion:&motion,seen:&seen}.car(key).is_err(),"duplicate current ownership still refuses");
        traffic.install_parked_sources(&cache,&index,1,std::iter::once(bank.clone())).unwrap();
        bank.invalidate(parked.id()).unwrap();
        assert!(frozen.car(key).is_some(),"the retained pre-controller obstacle is genuinely older");
        assert!(Environment{host:&host,traffic:&traffic,motion:&motion,seen:&seen}.car(key).is_err(),"old frozen DTO cannot supply a retired logical owner");
    }
}
impl<H: HostBodies> Scene for Environment<'_, H> {
    fn seen(&self, p: [f64; 2]) -> bool {
        (self.seen)(p)
    }
    fn near(
        &self,
        p: [f64; 2],
        r: f64,
        visit: &mut dyn FnMut(Obstacle, [f64; 2]) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        self.traffic.frozen_oriented_obstacles(p, r, visit)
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
        if let Some(point)=self.traffic.logical_parked_position(key)? {
            accept(CarInfo{point,player:false,mode:CarMode::Other,for_tram:None})?;
        }
        if found.is_none(){tracing::error!(target:"sop_native::trams",?key,"actual tram blocker owner unavailable");}
        found.ok_or(NetworkError::Invalid(
            "actual tram blocker owner unavailable",
        ))
    }
}
