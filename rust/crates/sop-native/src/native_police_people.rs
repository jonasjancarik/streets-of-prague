//! Independently owned actual officers in the shared Source person phase.
use super::*;
use crate::native_person_contacts::{ExternalKey, ExternalOwner, ExternalPerson};
/// Same actual body/person owner. The contact pass takes short, sequential
/// borrows through this adapter, including its synchronous shared-RNG crime.
pub struct ContactOwner<'a, 'b, H: HostBodies, E: Environment> {
    pub bodies: &'a mut Bodies<'b, H>,
    pub environment: &'a E,
    pub traffic: &'a NativeTraffic,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub dim: f64,
}
impl<H: HostBodies, E: Environment> ContactOwner<'_, '_, H, E> {
    fn index(&self, key: ExternalKey) -> Result<usize, NetworkError> {
        if key.owner != ExternalOwner::Officer {
            return Err(NetworkError::Invalid("foreign external person owner"));
        }
        self.bodies
            .police
            .as_deref()
            .and_then(|p| p.officers.iter().position(|o| o.id() == key.id))
            .ok_or(NetworkError::Invalid("stale actual officer"))
    }
}
impl<'a, H: HostBodies, E: Environment> crate::native_person_contacts::PeopleHost
    for ContactOwner<'_, 'a, H, E>
{
    type Host = Bodies<'a, H>;
    fn host(&self) -> &Self::Host {
        self.bodies
    }
    fn host_mut(&mut self) -> &mut Self::Host {
        self.bodies
    }
    fn visit(
        &self,
        visitor: &mut dyn FnMut(ExternalKey) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        if let Some(police) = self.bodies.police.as_deref() {
            for o in &police.officers {
                visitor(ExternalKey {
                    id: o.id(),
                    owner: ExternalOwner::Officer,
                })?;
            }
        }
        Ok(())
    }
    fn person(&self, key: ExternalKey) -> Option<ExternalPerson> {
        let i = self.index(key).ok()?;
        let o = &self.bodies.police.as_deref()?.officers[i];
        Some(ExternalPerson {
            point: o.actor.point,
            height: o.support.height?,
            down: o.state.down,
            held: o.held,
        })
    }
    fn knock(&mut self, key: ExternalKey, velocity: Point) -> Result<(), NetworkError> {
        let i = self.index(key)?;
        let o = &mut self.bodies.police.as_deref_mut().unwrap().officers[i];
        o.state.knock(&mut o.actor, velocity)
    }
    fn push(&mut self, key: ExternalKey, to: Point) -> Result<(), NetworkError> {
        let i = self.index(key)?;
        if to.iter().any(|v| !v.is_finite()) || !self.environment.world().ready(to[0], to[1]) {
            return Err(NetworkError::Invalid("officer contact actual support"));
        }
        let o = &mut self.bodies.police.as_deref_mut().unwrap().officers[i];
        let mut support = o.support.clone();
        support.track(self.environment.world(), to[0], to[1]);
        if support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("officer corrected support"));
        }
        o.actor.point = to;
        o.support = support;
        Ok(())
    }
    fn hit_by_player(
        &mut self,
        key: ExternalKey,
        at: Point,
        crowd: &NativeCrowd,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        self.index(key)?;
        self.bodies
            .police
            .as_deref_mut()
            .unwrap()
            .report(
                Crime::HitCop,
                at,
                self.environment,
                self.traffic,
                crowd,
                self.navigation,
                self.coverage,
                self.dim,
                &mut || random(),
            )
            .map(|_| ())
    }
}
