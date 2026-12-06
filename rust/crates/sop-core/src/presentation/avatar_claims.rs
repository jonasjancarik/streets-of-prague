//! Read-only visual identity. These keys never grant a City lease, mutate an
//! actor, advance an action, or stand in for a physics/contact receipt.
use crate::{city_identity::CityActorId, crowd::PoseRevision};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Revision {
    Crowd(PoseRevision),
    Police(u64),
    Medical(u64),
    Fire(u64),
    Refuse(u64),
    Stable,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Key {
    pub id: CityActorId,
    pub revision: Revision,
    pub kind: u8,
    pub donor: u8,
}
impl Key {
    pub fn person(id: CityActorId, revision: PoseRevision, donor: usize) -> Self {
        assert!(donor < 14, "actual Source avatar donor");
        Self {
            id,
            revision: Revision::Crowd(revision),
            kind: 0,
            donor: donor as u8,
        }
    }
    pub fn inspector(id: CityActorId) -> Self {
        Self {
            id,
            revision: Revision::Stable,
            kind: 1,
            donor: 9,
        }
    }
    pub fn mounted(id: CityActorId) -> Self {
        Self {
            id,
            revision: Revision::Stable,
            kind: 2,
            donor: 9,
        }
    }
    pub fn mounted_donor(id:CityActorId,donor:usize)->Self{assert!(donor<14,"actual mounted Source donor");Self{donor:donor as u8,..Self::mounted(id)}}
    pub fn role(id: CityActorId, revision: Revision, member: usize) -> Self {
        assert!(member < 2, "actual role donor member");
        let kind = match revision {
            Revision::Police(_) => 3,
            Revision::Fire(_) => 4,
            Revision::Medical(_) => 5,
            Revision::Refuse(_) => 6,
            _ => unreachable!("actual role revision required"),
        };
        Self {
            id,
            revision,
            kind,
            donor: member as u8,
        }
    }
    pub fn priority(self) -> bool {
        self.kind >= 3
    }
}
#[derive(Clone, Copy)]
pub struct Offer {
    pub key: Key,
    pub point: [f64; 2],
    pub warm: bool,
}
/// Immutable result of ONE accepted Source offer pass. An absent key retains
/// its genuine coarse figure. The host scopes this picture to its City owner.
#[derive(Clone, Copy)]
pub struct Selection {
    pub keys: [Option<Key>; 48],
    pub foreground: bool,
}
impl Selection {
    pub fn contains(&self, key: Key) -> bool {
        self.keys.contains(&Some(key))
    }
}
