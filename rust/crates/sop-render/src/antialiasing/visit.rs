//! Compile-time traversal of the installed Source pipeline fields. Each actual
//! family names its owned fields; no runtime effect/model registry exists.
use super::Pipeline;
pub(crate) trait Visit {
    /// Inline storage exists even for an uninitialized Option owner. Vec
    /// capacity is separate; its current allocation is never inferred from len.
    const STATIC_SLOTS: usize = 0;
    fn heap_slots(&self) -> usize {
        0
    }
    #[cfg(not(target_arch="wasm32"))]
    fn commit_samples(&mut self, _samples: u32) {}
    fn visit(&self, visitor: &mut dyn FnMut(&Pipeline));
    fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut Pipeline));
}
impl Visit for Pipeline {
    const STATIC_SLOTS: usize = 1;
    fn visit(&self, visitor: &mut dyn FnMut(&Pipeline)) {
        visitor(self);
    }
    fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut Pipeline)) {
        visitor(self);
    }
}
impl Visit for crate::sun_shadows::Pipeline {
    const STATIC_SLOTS: usize = 1;
    fn visit(&self, visitor: &mut dyn FnMut(&Pipeline)) {
        visitor(self.aa());
    }
    fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut Pipeline)) {
        visitor(self.aa_mut());
    }
}
impl<T: Visit> Visit for Option<T> {
    const STATIC_SLOTS: usize = T::STATIC_SLOTS;
    fn heap_slots(&self) -> usize {
        self.as_ref().map_or(0, Visit::heap_slots)
    }
    #[cfg(not(target_arch="wasm32"))]
    fn commit_samples(&mut self, samples: u32) {
        if let Some(value) = self {
            value.commit_samples(samples)
        }
    }
    fn visit(&self, visitor: &mut dyn FnMut(&Pipeline)) {
        if let Some(value) = self {
            value.visit(visitor);
        }
    }
    fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut Pipeline)) {
        if let Some(value) = self {
            value.visit_mut(visitor);
        }
    }
}
impl<T: Visit, const N: usize> Visit for [T; N] {
    const STATIC_SLOTS: usize = N * T::STATIC_SLOTS;
    fn heap_slots(&self) -> usize {
        self.iter().map(Visit::heap_slots).sum()
    }
    #[cfg(not(target_arch="wasm32"))]
    fn commit_samples(&mut self, samples: u32) {
        for value in self {
            value.commit_samples(samples)
        }
    }
    fn visit(&self, visitor: &mut dyn FnMut(&Pipeline)) {
        for value in self {
            value.visit(visitor);
        }
    }
    fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut Pipeline)) {
        for value in self {
            value.visit_mut(visitor);
        }
    }
}
impl<T: Visit> Visit for Vec<T> {
    fn heap_slots(&self) -> usize {
        self.capacity() * T::STATIC_SLOTS + self.iter().map(Visit::heap_slots).sum::<usize>()
    }
    #[cfg(not(target_arch="wasm32"))]
    fn commit_samples(&mut self, samples: u32) {
        for value in self {
            value.commit_samples(samples)
        }
    }
    fn visit(&self, visitor: &mut dyn FnMut(&Pipeline)) {
        for value in self {
            value.visit(visitor);
        }
    }
    fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut Pipeline)) {
        for value in self {
            value.visit_mut(visitor);
        }
    }
}
impl<T: Visit> Visit for (crate::source_scene::SourceProfile, u32, T) {
    const STATIC_SLOTS: usize = T::STATIC_SLOTS;
    fn heap_slots(&self) -> usize {
        self.2.heap_slots()
    }
    #[cfg(not(target_arch="wasm32"))]
    fn commit_samples(&mut self, samples: u32) {
        self.1 = samples;
        self.2.commit_samples(samples)
    }
    fn visit(&self, visitor: &mut dyn FnMut(&Pipeline)) {
        self.2.visit(visitor)
    }
    fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut Pipeline)) {
        self.2.visit_mut(visitor)
    }
}

pub(crate) const fn field_slots<Owner, Field: Visit>(_: fn(&Owner) -> &Field) -> usize {
    Field::STATIC_SLOTS
}

macro_rules! fields {
    ($owner:ty; $($field:ident),+ $(,)?) => {
        $crate::antialiasing::visit::fields!($owner;$($field),+;_owner,_samples=>{});
    };
    ($owner:ty; $($field:ident),+; $this:ident,$samples:ident => $body:block) => {
        #[cfg(target_arch="wasm32")]
        const _:()=assert!(std::mem::align_of::<$owner>()<=std::mem::align_of::<u64>());
        #[cfg(not(target_arch = "wasm32"))]
        const _:()=assert!(std::mem::align_of::<$owner>()<=std::mem::align_of::<$crate::antialiasing::Pipeline>());
        impl $crate::antialiasing::visit::Visit for $owner {
            const STATIC_SLOTS:usize=0 $(+$crate::antialiasing::visit::field_slots::<Self,_>(|owner|&owner.$field))+;
            fn heap_slots(&self)->usize{0 $(+$crate::antialiasing::visit::Visit::heap_slots(&self.$field))+}
            #[cfg(not(target_arch="wasm32"))]
            fn commit_samples(&mut self,samples:u32){
                $($crate::antialiasing::visit::Visit::commit_samples(&mut self.$field,samples);)+
                let $this=self;let $samples=samples;$body
            }
            fn visit(&self, visitor: &mut dyn FnMut(&$crate::antialiasing::Pipeline)) {
                $($crate::antialiasing::visit::Visit::visit(&self.$field, visitor);)+
            }
            fn visit_mut(&mut self, visitor: &mut dyn FnMut(&mut $crate::antialiasing::Pipeline)) {
                $($crate::antialiasing::visit::Visit::visit_mut(&mut self.$field, visitor);)+
            }
        }
    };
}
pub(crate) use fields;
