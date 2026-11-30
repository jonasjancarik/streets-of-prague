//! Inactive source Three187 Standard closure preparation data/helpers.
//! No GPU resources or scene illumination are admitted by this module.
pub const WGSL: &str = include_str!("../../../shaders/material_closure.wgsl");
/// Exact authored RG16F DFG texels, little-endian, row-major (roughness x, N.V y).
/// Copyright (c) 2010-2026 three.js authors, MIT; see rust/licenses/three-LICENSE.txt.
pub const DFG_HALF: &[u8; 1024] = include_bytes!("../../../shaders/dfg-rg16f.bin");
pub const DFG_SIZE: u32 = 16;
