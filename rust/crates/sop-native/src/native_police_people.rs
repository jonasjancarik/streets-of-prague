//! Independently owned actual officers in the shared Source person phase.
use super::*;
use crate::native_person_contacts::{ExternalKey, ExternalOwner, ExternalPerson};
/// Same actual body/person owner. The contact pass takes short, sequential
/// borrows through this adapter, including its synchronous shared-RNG crime.
pub struct ContactOwner<'a, 'b, H: HostBodies, E: Environment> {
    pub inspector: Option<&'a mut inspector::Inspector>,
    pub bodies: &'a mut Bodies<'b, H>,
    pub environment: &'a E,
    pub traffic: &'a NativeTraffic,
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub dim: f64,
}
impl<H: HostBodies, E: Environment> ContactOwner<'_, '_, H, E> {
    #[cfg(feature="rapier-physics")]
    pub(crate) fn r2_key(&self,id:CityActorId)->Option<ExternalKey>{
        if self.bodies.refuse.as_deref().is_some_and(|r|r.rigid_contains(id)){return Some(ExternalKey{id,owner:ExternalOwner::Dustman});}
        if self.bodies.fire.as_deref().is_some_and(|f|f.r2_people.contains(id)){return Some(ExternalKey{id,owner:ExternalOwner::Fighter});}
        if self.bodies.medical.as_deref().is_some_and(|m|m.r2_people.contains(id)){Some(ExternalKey{id,owner:ExternalOwner::Medic})}
        else if self.inspector.as_deref().is_some_and(|i|i.r2_people.contains(id)){Some(ExternalKey{id,owner:ExternalOwner::Inspector})}
        else if self.bodies.police.as_deref().is_some_and(|p|p.r2_person_contains(id)){Some(ExternalKey{id,owner:ExternalOwner::Officer})}
        else{None}
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn consume_r2(&mut self,stamp:(u64,u64),key:ExternalKey,live:bool)->Result<crate::native_crowd::rigid_contacts::Outcome,NetworkError>{
        match key.owner{
            ExternalOwner::Dustman=>self.bodies.refuse.as_deref_mut().ok_or(NetworkError::Invalid("R2 Dustman witness absent"))?.consume_rigid(stamp,key,live).map(|live|if live{crate::native_crowd::rigid_contacts::Outcome::Live}else{crate::native_crowd::rigid_contacts::Outcome::RetiredBeforeEffects}),
            ExternalOwner::Fighter=>self.bodies.fire.as_deref_mut().ok_or(NetworkError::Invalid("R2 Fire witness absent"))?.r2_people.consume(stamp,key.id,live),
            ExternalOwner::Medic=>self.bodies.medical.as_deref_mut().ok_or(NetworkError::Invalid("R2 medical witness absent"))?.r2_people.consume(stamp,key.id,live),
            ExternalOwner::Inspector=>self.inspector.as_deref_mut().ok_or(NetworkError::Invalid("R2 Inspector witness absent"))?.r2_people.consume(stamp,key.id,live),
            ExternalOwner::Officer=>self.bodies.police.as_deref_mut().ok_or(NetworkError::Invalid("R2 officer witness absent"))?.r2_person_consume(stamp,key.id,live),
        }
    }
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
        if let Some(i) = self.inspector.as_deref()
            && let Some(id) = i.id()
        {
            visitor(ExternalKey {
                id,
                owner: ExternalOwner::Inspector,
            })?;
        }
        if let Some(medical)=self.bodies.medical.as_deref(){for m in medical.crew(){visitor(ExternalKey{id:m.id(),owner:ExternalOwner::Medic})?;}}
        if let Some(refuse)=self.bodies.refuse.as_deref(){refuse.visit(visitor)?;}
        if let Some(fire)=self.bodies.fire.as_deref(){for f in fire.crew(){visitor(ExternalKey{id:f.id(),owner:ExternalOwner::Fighter})?;}}
        Ok(())
    }
    fn person(&self, key: ExternalKey) -> Option<ExternalPerson> {
        if key.owner==ExternalOwner::Dustman{return self.bodies.refuse.as_deref()?.person(key);}
        if key.owner==ExternalOwner::Fighter{let f=self.bodies.fire.as_deref()?.crew().iter().find(|f|f.id()==key.id)?;return Some(ExternalPerson{point:f.policy.point,height:f.support.height?,down:f.policy.down,held:false});}
        if key.owner==ExternalOwner::Medic{let m=self.bodies.medical.as_deref()?.crew().iter().find(|m|m.id()==key.id)?;return Some(ExternalPerson{point:m.policy.point,height:m.support.height?,down:m.policy.down,held:false});}
        if key.owner == ExternalOwner::Inspector {
            let i = self.inspector.as_deref()?;
            if i.id() != Some(key.id) {
                return None;
            }
            let p = i.core.person.as_ref()?;
            return Some(ExternalPerson {
                point: p.point,
                height: i.support.height?,
                down: p.down,
                held: false,
            });
        }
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
        if key.owner==ExternalOwner::Dustman{return self.bodies.refuse.as_deref_mut().ok_or(NetworkError::Invalid("Dustman effect owner absent"))?.knock(key,velocity);}
        if key.owner==ExternalOwner::Fighter{return self.bodies.fire.as_deref_mut().ok_or(NetworkError::Invalid("Fire effect owner absent"))?.crew_mut().iter_mut().find(|f|f.id()==key.id).ok_or(NetworkError::Invalid("stale actual Fighter"))?.knock(velocity);}
        if key.owner==ExternalOwner::Medic{return self.bodies.medical.as_deref_mut().ok_or(NetworkError::Invalid("medical effect owner absent"))?.crew_mut().iter_mut().find(|m|m.id()==key.id).ok_or(NetworkError::Invalid("stale actual medic"))?.knock(velocity);}
        if key.owner == ExternalOwner::Inspector {
            let i = self
                .inspector
                .as_deref_mut()
                .ok_or(NetworkError::Invalid("inspector effect owner absent"))?;
            if i.id() != Some(key.id) {
                return Err(NetworkError::Invalid("foreign inspector effect"));
            }
            return i.core.knock(velocity);
        }
        let i = self.index(key)?;
        let o = &mut self.bodies.police.as_deref_mut().unwrap().officers[i];
        o.state.knock(&mut o.actor, velocity)
    }
    fn push(&mut self, key: ExternalKey, to: Point) -> Result<(), NetworkError> {
        if key.owner==ExternalOwner::Dustman{return self.bodies.refuse.as_deref_mut().ok_or(NetworkError::Invalid("Dustman effect owner absent"))?.push(key,to);}
        if key.owner==ExternalOwner::Fighter{return self.bodies.fire.as_deref_mut().ok_or(NetworkError::Invalid("Fire effect owner absent"))?.crew_mut().iter_mut().find(|f|f.id()==key.id).ok_or(NetworkError::Invalid("stale actual Fighter"))?.push(to,self.environment.world());}
        if key.owner==ExternalOwner::Medic{return self.bodies.medical.as_deref_mut().ok_or(NetworkError::Invalid("medical effect owner absent"))?.crew_mut().iter_mut().find(|m|m.id()==key.id).ok_or(NetworkError::Invalid("stale actual medic"))?.push(to,self.environment.world());}
        if key.owner == ExternalOwner::Inspector {
            let i = self
                .inspector
                .as_deref_mut()
                .ok_or(NetworkError::Invalid("inspector effect owner absent"))?;
            if i.id() != Some(key.id)
                || !to.into_iter().all(f64::is_finite)
                || !self.environment.world().ready(to[0], to[1])
            {
                return Err(NetworkError::Invalid("inspector actual corrected support"));
            }
            let mut support = i.support.clone();
            support.track(self.environment.world(), to[0], to[1]);
            if support.height.is_none_or(|h| !h.is_finite()) {
                return Err(NetworkError::Invalid("inspector corrected support"));
            }
            i.core
                .person
                .as_mut()
                .ok_or(NetworkError::Invalid("inspector actual person absent"))?
                .point = to;
            i.support = support;
            return Ok(());
        }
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
        if matches!(key.owner,ExternalOwner::Medic|ExternalOwner::Fighter){
            if self.person(key).is_none(){return Err(NetworkError::Invalid("stale actual service crash"));}
            // Source main.ts only knocks these service roles; unlike officers
            // and Inspector it emits neither crash audio nor a Knock crime.
            return Ok(());
        }
        let kind = if key.owner == ExternalOwner::Dustman {
            if self.person(key).is_none(){return Err(NetworkError::Invalid("stale actual Dustman crash"));}
            Crime::Knock
        } else if key.owner == ExternalOwner::Inspector {
            if self
                .inspector
                .as_deref()
                .is_none_or(|i| i.id() != Some(key.id))
            {
                return Err(NetworkError::Invalid("foreign inspector crash"));
            }
            Crime::Knock
        } else {
            self.index(key)?;
            Crime::HitCop
        };
        self.bodies
            .police
            .as_deref_mut()
            .unwrap()
            .report(
                kind,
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
