// Generated from original Source declarations. No geometry snapshot.
// src/facades.ts sha256 f7d99ee9c4a79b3bd28e3369fb3080980b4a8676197951f2251d8a3605594695
// src/map/roofRules.ts sha256 07b17dd3dea5aec44c08c4dd5eca9aba9e2cc3f3c0ccb9d15c07c0806a040de1
// src/map/roofPalette.ts sha256 29ecc2290549c261b137e848bc6ae9a3f6f785e79037591c73107ef8ad0e0728
// src/map/buildings.ts sha256 0d20e991df8d6c4a45b0f06d6793e595dfaf32551a998973a7a71bd01f38c384
// src/map/skeleton.ts sha256 f982898bfc2636d455be0acec4ebf4f0e6564e1e1bb25666764429f0b7a9444a
// src/map/roofDetails.ts sha256 51f3443ca9a7d88e2a8d4280e35bed7e96c8ad2cc2a4d3f4c39fd539ca719970
pub(super) const PLASTER:&[u32]=&[0xe8dcbc,0xefe4c8,0xe2d5b5,0xe4c98f,0xdcbd7e,0xe9d29e,0xd6b06a,0xcfaa6c,0xe4c98f,0xdcbd7e,0xe9d29e,0xd6b06a,0xcfaa6c,0xcdbb98,0xc4b192,0xbfae90,0xb8a582,0xb39676,0xcdbb98,0xc4b192,0xbfae90,0xb8a582,0xb39676,0xcac4b7,0xbdb8ad,0xd3d0c8,0xebe8e0,0xe4e1d8,0xcdd5b3,0xc3cdab,0xe2b995,0xdcae92,0xdfbfb1,0xc4cdd0];
pub(super) const ROOF_TILES:&[u32]=&[0xb2644b,0xa6543f,0xbf7256,0x9e5442,0xad5f45,0xa8634f,0xba6e50,0xa15540];
pub(super) const BROWN:&[u32]=&[0x7a5446,0x6e4c3f,0x84604d,0x76584a];
pub(super) const GREY:&[u32]=&[0x7f7f7c,0x8a8884,0x74767a,0x6f716f];
pub(super) const ANTHRACITE:&[u32]=&[0x4a4c50,0x3e4044,0x55524f,0x45464a];
pub(super) const SHEET:&[u32]=&[0x7b3c35,0x4e6b55,0x6b7076,0x8a4a38];
pub(super) const GRAVEL:&[u32]=&[0x8a8782,0x807d78,0x95918b];
pub(super) const BITUMEN:&[u32]=&[0x4b4a48,0x55534f,0x403f3e];
pub(super) const MEMBRANE:&[u32]=&[0xb9b9b4,0xc4c3bd,0xa9aaa8];
const FLAT_KINDS:&[&str]=&["industrial","warehouse","barn","farm_auxiliary","transportation","hangar","manufacture","retail","supermarket","storage_tank","sports_hall","cowshed","stable","parking","commercial","office","school","university","hospital","kindergarten","public","civic","government","dormitory"];
const HOUSES:&[&str]=&["house","detached","semidetached_house","terrace","bungalow"];
const SHEDS:&[&str]=&["garage","garages","shed","carport","hut","cabin","service","static_caravan","greenhouse","allotment_house"];
pub(super) const DETAIL_LIFT_WALL:&[u32]=&[0xcdc6b8,0xbdb8ae,0xd6d0c3,0xb3afa6];
pub(super) const DETAIL_LIFT_TOP:&[u32]=&[0x4b4a48,0x55534f,0x6f6e6a];
pub(super) const DETAIL_METAL:&[u32]=&[0x9b9fa1,0x85898b,0xb0b3b3,0xa4a7a2];
pub(super) const DETAIL_PANEL:&[u32]=&[0x1e2a3c,0x22304a,0x1a2535];
pub(super) const DETAIL_UNIT_TOP:&[u32]=&[0xc9cbc8,0xbfc2c1,0xd3d3cd];
pub(super) const DETAIL_STUB:&[u32]=&[0x55585a,0x6e7174,0x9a9d9f];
pub(super) const DETAIL_SLAB:&[u32]=&[0x8f8d88,0x97948d,0x878580];
pub(super) const SOLAR_BIG:&[&str]=&["school","kindergarten","university","public","civic","government","hospital","dormitory"];
pub(super) const SOLAR_MID:&[&str]=&["commercial","office","retail","supermarket","warehouse","industrial","hangar","manufacture","sports_hall"];
pub(super) const HALLS:&[&str]=&["industrial","warehouse","hangar","manufacture","supermarket","retail","sports_hall","barn"];
