//! Source's stable logical bin order.32 limits drawing, never retained content.
use sop_core::{
    network::{GraphBudget, GraphMemory, NetworkError},
    refuse::Bin,
};
pub(crate) struct Bins {
    values: Vec<Bin>,
    _memory: GraphMemory,
}
impl Bins {
    pub fn new(budget: &GraphBudget) -> Result<Self, NetworkError> {
        let capacity = sop_core::refuse::BIN_DRAWS;
        let memory = budget.reserve_memory(Self::bytes(capacity))?;
        Ok(Self {
            values: Vec::with_capacity(capacity),
            _memory: memory,
        })
    }
    const fn bytes(capacity: usize) -> usize {
        std::mem::size_of::<Self>() + capacity * std::mem::size_of::<Bin>()
    }
    /// Charge old+new while growing; release old credit only after its real
    /// allocation drops. No truncation, reselection or extra constructor RNG.
    pub fn reserve_birth(&mut self, budget: &GraphBudget) -> Result<(), NetworkError> {
        if self.values.len() < self.values.capacity() {
            return Ok(());
        }
        let capacity = self
            .values
            .capacity()
            .checked_mul(2)
            .ok_or(NetworkError::Limit("Refuse logical bin allocation"))?;
        let memory = budget.reserve_memory(Self::bytes(capacity))?;
        let mut next = Vec::new();
        next.try_reserve_exact(capacity)
            .map_err(|_| NetworkError::Limit("Refuse bin allocation"))?;
        if next.capacity() > capacity {
            return Err(NetworkError::Limit("Refuse bin allocator bound"));
        }
        next.append(&mut self.values);
        let old = std::mem::replace(&mut self.values, next);
        drop(old);
        self._memory = memory;
        Ok(())
    }
    pub fn values(&self) -> &[Bin] {
        &self.values
    }
    pub fn values_mut(&mut self) -> &mut [Bin] {
        &mut self.values
    }
    pub fn get(&self, id: u64) -> Option<Bin> {
        self.values.iter().find(|b| b.id == id).copied()
    }
    pub fn publish(&mut self, before: Option<u64>, after: Option<Bin>) -> Result<(), NetworkError> {
        if let Some(id) = before {
            let index = self
                .values
                .iter()
                .position(|b| b.id == id)
                .ok_or(NetworkError::Invalid("Refuse actual owned bin"))?;
            if let Some(bin) = after {
                if bin.id != id {
                    return Err(NetworkError::Invalid("Refuse bin identity changed"));
                }
                self.values[index] = bin;
            } else {
                self.values.remove(index);
            }
        } else if let Some(bin) = after {
            if self.values.iter().any(|b| b.id == bin.id) {
                return Err(NetworkError::Invalid("Refuse duplicate logical bin"));
            }
            if self.values.len() == self.values.capacity() {
                return Err(NetworkError::Limit("Refuse bin birth was not prepaid"));
            }
            self.values.push(bin);
        }
        Ok(())
    }
    pub fn retire_left(&mut self, me: [f64; 2], offscreen: &impl Fn([f64; 2]) -> bool) {
        self.values.retain(|b| {
            !b.left || !offscreen(b.point) || (b.point[0] - me[0]).hypot(b.point[1] - me[1]) < 60.
        });
    }
    pub fn clear(&mut self) {
        self.values.clear();
    }
    pub fn retained_bytes(&self) -> usize {
        Self::bytes(self.values.capacity())
    }
}
