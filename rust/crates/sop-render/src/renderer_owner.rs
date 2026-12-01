//! Read-only identity of the actual Renderer/device context. This is not a
//! readiness receipt or another generation counter; it reuses lighting_owner.
use std::sync::{Arc, Weak};
#[derive(Clone, Debug)]
pub struct RendererOwner(Weak<()>);
impl RendererOwner {
    pub fn same(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
    /// Identity only. Call the relevant resource/device readiness checks too.
    pub fn current(&self, renderer: &crate::Renderer) -> bool {
        self.matches(&renderer.lighting_owner)
    }
    fn matches(&self, owner: &Arc<()>) -> bool {
        self.0.ptr_eq(&Arc::downgrade(owner))
    }
}
impl crate::Renderer {
    pub fn owner_stamp(&self) -> RendererOwner {
        RendererOwner(Arc::downgrade(&self.lighting_owner))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn context_identity_cannot_be_replaced_by_a_surviving_ticket_or_counter() {
        let first = Arc::new(());
        let second = Arc::new(());
        let old = RendererOwner(Arc::downgrade(&first));
        let fresh = RendererOwner(Arc::downgrade(&second));
        assert!(old.same(&old.clone()));
        assert!(!old.same(&fresh));
        assert!(old.matches(&first));
        assert!(!old.matches(&second));
        drop(first);
        assert!(!old.same(&fresh));
    }
}
