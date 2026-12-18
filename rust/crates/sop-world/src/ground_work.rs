//! Explicit cold producer work admission, independent of geometry/byte limits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum Profile {
    #[default]
    Shared,
    #[cfg(not(target_arch = "wasm32"))]
    NativeFullCityCache49,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stair_ground::{Limits, Mask};
    #[test]
    fn shared_public_mask_keeps_historical_work_ceiling() {
        assert_eq!(Profile::default().limit(), 150_000_000);
        assert!(
            Mask::controlled(
                &crate::surveyed_stairs::Prepared::default(),
                Limits {
                    work: 150_000_001,
                    ..Limits::default()
                },
                None
            )
            .is_err()
        );
    }
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_profile_is_explicit_finite_and_keeps_source_faces() -> anyhow::Result<()> {
        let cover = [[[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]];
        let input = [[[0., 0., 7.], [3., 0., 7.], [0., 3., 7.]]];
        let mut shared = Mask::source_triangles(cover, Limits::default(), None)?;
        let mut native = Mask::source_triangles_profile(
            cover,
            Limits {
                work: Profile::NativeFullCityCache49.limit(),
                ..Limits::default()
            },
            None,
            None,
            Profile::NativeFullCityCache49,
        )?;
        let mut a = Vec::new();
        let mut b = Vec::new();
        shared.clip_source(&input, |t| {
            a.push(t);
            Ok(())
        })?;
        native.clip_source(&input, |t| {
            b.push(t);
            Ok(())
        })?;
        assert_eq!(a.len(), b.len());
        assert!(
            a.iter()
                .flatten()
                .flatten()
                .zip(b.iter().flatten().flatten())
                .all(|(a, b)| a.to_bits() == b.to_bits())
        );
        assert!(
            Mask::source_triangles_profile(
                cover,
                Limits {
                    work: 200_000_001,
                    ..Limits::default()
                },
                None,
                None,
                Profile::NativeFullCityCache49
            )
            .is_err()
        );
        Ok(())
    }
}
impl Profile {
    // A native detail rebuild runs the original physical pass, then
    // display masking and refinement. Each keeps its own finite quota.
    // Shared builds and single-pass recipes retain their original total.
    pub(crate) const fn aggregate(self, _detail: bool, _physical: bool) -> u64 {
        match self {
            Self::Shared => self.limit(),
            #[cfg(not(target_arch = "wasm32"))]
            Self::NativeFullCityCache49 if _detail => self.limit() * if _physical { 3 } else { 2 },
            #[cfg(not(target_arch = "wasm32"))]
            Self::NativeFullCityCache49 => self.limit(),
        }
    }

    pub const fn limit(self) -> u64 {
        match self {
            Self::Shared => 150_000_000,
            #[cfg(not(target_arch = "wasm32"))]
            Self::NativeFullCityCache49 => 200_000_000,
        }
    }
}
