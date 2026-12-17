//! `portraits.ts` Dialog: eight actual authored speakers and Hradčany skyline.
//! These are 2D illustrations, not the unrelated fourteen skeletal characters.
use crate::{
    canonical_hash::{digest, sha256},
    portraits::{self, Level},
};
use anyhow::{Result, ensure};
use std::mem::size_of;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Speaker {
    Courier,
    Driver,
    Paramedic,
    Conductor,
    Foreman,
    Mechanic,
    Barmaid,
    Bouncer,
    Marek,
    Policewoman,
}
pub const SPEAKERS: [Speaker; 10] = [
    Speaker::Courier,
    Speaker::Driver,
    Speaker::Paramedic,
    Speaker::Conductor,
    Speaker::Foreman,
    Speaker::Mechanic,
    Speaker::Barmaid,
    Speaker::Bouncer,
    Speaker::Marek,
    Speaker::Policewoman,
];
#[derive(Clone, Copy)]
pub struct Descriptor {
    pub id: &'static str,
    pub path: &'static str,
    pub width: u32,
    pub height: u32,
    pub encoded: usize,
    pub hash: [u8; 32],
}
const CAST: [Descriptor; 10] = [
    Descriptor {
        id: "courier",
        path: "portraits/courier.webp",
        width: 587,
        height: 978,
        encoded: 103822,
        hash: digest(b"e3bd73f3059f567e4e5afa031f18b6a8d3a0ddf11770740cf4709ea884b6d11e"),
    },
    Descriptor {
        id: "driver",
        path: "portraits/driver.webp",
        width: 555,
        height: 959,
        encoded: 85616,
        hash: digest(b"607a2abcc12e0ee33a4184dfc2261fe7b031e95657039328d33e7b59f3fc6bda"),
    },
    Descriptor {
        id: "paramedic-f",
        path: "portraits/paramedic-f.webp",
        width: 520,
        height: 998,
        encoded: 116288,
        hash: digest(b"6cdc30f1a8078e87f7110ba3cd1bebb26ead14f68a6a0fb2a761e97cc96c7b83"),
    },
    Descriptor {
        id: "conductor",
        path: "portraits/conductor.webp",
        width: 559,
        height: 972,
        encoded: 103172,
        hash: digest(b"215ade11a0f6b2382d2f812e048b2e0b87b9dcd3296749051421f42542a69a5e"),
    },
    Descriptor {
        id: "foreman",
        path: "portraits/foreman.webp",
        width: 551,
        height: 961,
        encoded: 126242,
        hash: digest(b"1df7ee7e0fdea0f1cd09207bd4a99125324bed2ac066259a298139639e01d276"),
    },
    Descriptor {
        id: "mechanic",
        path: "portraits/mechanic.webp",
        width: 567,
        height: 986,
        encoded: 123002,
        hash: digest(b"8b9a89716afabd18e76189f54c617ed7aa7bfc1369af650796bd006268aa3217"),
    },
    Descriptor {
        id: "barmaid",
        path: "portraits/barmaid.webp",
        width: 502,
        height: 995,
        encoded: 99756,
        hash: digest(b"51a7ff8f4758da8a91ebb18746eb232c3336ee2a872dadcc5145c9f1facbd0b0"),
    },
    Descriptor {
        id: "bouncer",
        path: "portraits/bouncer.webp",
        width: 587,
        height: 992,
        encoded: 102196,
        hash: digest(b"40d0d4eaebd9958cea4f9ff4aabf10fc57f1037ae2df11f05ceffaa4702fcfe8"),
    },
    Descriptor {
        id: "marek",
        path: "portraits/marek.webp",
        width: 520,
        height: 904,
        encoded: 89522,
        hash: digest(b"196de3409f382397cd6ed563bc0c1a8199d5c52acfca6159095848303bba5679"),
    },
    Descriptor {
        id: "policewoman",
        path: "portraits/policewoman.webp",
        width: 581,
        height: 994,
        encoded: 111630,
        hash: digest(b"df0a46f0bad6ab175725b2c9e4f50b23d108420165cb37914cee74dbe50975ff"),
    },
];
const SKY: Descriptor = Descriptor {
    id: "hradcany",
    path: "skylines/hradcany.webp",
    width: 2560,
    height: 1440,
    encoded: 399458,
    hash: digest(b"26e1fb1e53bccb1a136c4b058eb4683fe198585f6120675705bf3e493cda0816"),
};
impl Speaker {
    pub fn from_id(id: &str) -> Option<Self> {
        SPEAKERS.into_iter().find(|s| s.descriptor().id == id)
    }
    pub fn descriptor(self) -> &'static Descriptor {
        &CAST[self as usize]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Image {
    Skyline,
    Portrait(Speaker),
}
impl Image {
    pub fn descriptor(self) -> &'static Descriptor {
        match self {
            Self::Skyline => &SKY,
            Self::Portrait(s) => s.descriptor(),
        }
    }
    pub fn rgba_bytes(self) -> usize {
        let d = self.descriptor();
        d.width as usize * d.height as usize * 4
    }
    /// Actual submitted row padding, not the smaller tightly packed source size.
    pub fn upload_bytes(self) -> usize {
        let d = self.descriptor();
        (d.width as usize * 4).div_ceil(256) * 256 * d.height as usize
    }
    pub fn validate(self, bytes: &[u8]) -> Result<()> {
        let d = self.descriptor();
        ensure!(
            bytes.len() == d.encoded && sha256(bytes) == d.hash,
            "Source mission picture length/SHA256"
        );
        Ok(())
    }
}
pub const PORTRAIT_EXTENT: (u32, u32) = (587, 998);
pub const SKY_EXTENT: (u32, u32) = (2560, 1440);
pub const TEXTURE_BYTES: u64 = (PORTRAIT_EXTENT.0 as u64 * PORTRAIT_EXTENT.1 as u64
    + SKY_EXTENT.0 as u64 * SKY_EXTENT.1 as u64)
    * 4;
pub const GPU_BYTES: u64 = TEXTURE_BYTES + portraits::INSTANCE_BYTES;
pub const ENCODED_BYTES: usize = 1_460_704;
/// Qualified fixed-asset decoder/output/encoded/bleed envelope. The original nine-
/// asset allocation regression peaked at 21,612,689B (skyline+encoded); only one
/// image decodes at a time. This is a loan ceiling, not an allocator/driver RSS claim.
pub const DECODE_PREPARATION_BYTES: usize = 32 * 1024 * 1024;
pub struct Decoded {
    pub image: Image,
    pub(crate) level: Level,
}
impl Decoded {
    pub fn level(&self) -> &Level {
        &self.level
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.level.pixels.capacity()
    }
}
pub fn decode(image: Image, bytes: &[u8]) -> Result<Decoded> {
    image.validate(bytes)?;
    let d = image.descriptor();
    let level = portraits::decode_picture(
        bytes,
        (d.width, d.height),
        d.encoded,
        matches!(image, Image::Portrait(_)),
    )?;
    ensure!(
        level.pixels.capacity() == image.rgba_bytes(),
        "Source mission picture allocation capacity"
    );
    Ok(Decoded { image, level })
}

pub use crate::mission_portraits_gpu::{CacheHandoff, Credits, SLOT_CPU_BYTES};
