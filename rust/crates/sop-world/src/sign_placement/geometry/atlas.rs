//! Bounded whole-atlas CPU data, local source-reference scope only.
//! No game/GPU/font-distribution readiness is represented by these types.
use super::{Budget, Control, Packet};
use crate::{
    asset_hash::sha256,
    sign_placement::{Error, Limits},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
mod decode;
mod descriptor;
mod local_index;
mod profile_version;
pub const PROFILE_BYTES: &[u8] = include_bytes!("atlas/local-profile.json.gz");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    LocalSourceReferenceOnly,
}
pub struct LocalSourceProfile {
    _private: (),
}
static PROFILE: LocalSourceProfile = LocalSourceProfile { _private: () };
pub fn local_source_profile() -> &'static LocalSourceProfile {
    &PROFILE
}
impl LocalSourceProfile {
    pub fn id(&self) -> &'static str {
        "local-chrome158-windows-source-sign-atlas-v1"
    }
    pub fn sha256(&self) -> [u8; 32] {
        profile_version::PROFILE_SHA
    }
    pub fn scope(&self) -> Scope {
        Scope::LocalSourceReferenceOnly
    }
}
#[derive(Clone, Copy)]
pub struct AtlasLimits {
    pub shared: Limits,
    pub descriptor_bytes: usize,
    pub artifact_bytes: usize,
    pub dimension: usize,
    pub image_pixels: usize,
    pub bundle_pixels: usize,
    pub text_units: usize,
}
impl Default for AtlasLimits {
    fn default() -> Self {
        Self {
            shared: Limits::default(),
            descriptor_bytes: 32 * 1024 * 1024,
            artifact_bytes: 64 * 1024 * 1024,
            dimension: 4096,
            image_pixels: 8_388_608,
            bundle_pixels: 16_777_216,
            text_units: 8 * 1024 * 1024,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtlasError {
    Data(Error),
    Cancelled,
    MissingArtifact,
    ArtifactMismatch,
    ForeignRequest,
}
impl From<Error> for AtlasError {
    fn from(e: Error) -> Self {
        Self::Data(e)
    }
}
fn add(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_add(b).ok_or(Error::Limit)
}
fn mul(a: usize, b: usize) -> Result<usize, Error> {
    a.checked_mul(b).ok_or(Error::Limit)
}
fn check_limits(l: AtlasLimits) -> Result<(), Error> {
    let m = AtlasLimits::default();
    if l.descriptor_bytes > m.descriptor_bytes
        || l.artifact_bytes > m.artifact_bytes
        || l.dimension > m.dimension
        || l.image_pixels > m.image_pixels
        || l.bundle_pixels > m.bundle_pixels
        || l.text_units > m.text_units
    {
        return Err(Error::Limit);
    }
    Budget::new(l.shared).map(|_| ())
}
fn check_specs(specs: [Option<Spec>; 3], l: AtlasLimits) -> Result<(), Error> {
    let mut pixels = 0;
    for s in specs.into_iter().flatten() {
        let n = mul(s.width, s.height)?;
        pixels = add(pixels, n)?;
        if s.width == 0
            || s.height == 0
            || s.width > l.dimension
            || s.height > l.dimension
            || n > l.image_pixels
        {
            return Err(Error::Limit);
        }
    }
    if pixels > l.bundle_pixels {
        return Err(Error::Limit);
    }
    Ok(())
}
fn budget<'a>(l: AtlasLimits, c: &'a impl Control) -> Result<Budget<'a>, AtlasError> {
    check_limits(l)?;
    if c.cancelled() {
        return Err(AtlasError::Cancelled);
    }
    Budget::controlled(l.shared, c).map_err(|e| {
        if c.cancelled() {
            AtlasError::Cancelled
        } else {
            AtlasError::Data(e)
        }
    })
}
fn error(e: Error, b: &Budget) -> AtlasError {
    if b.cancelled {
        AtlasError::Cancelled
    } else {
        AtlasError::Data(e)
    }
}
const META: usize = 1024;
struct Pool {
    used: AtomicUsize,
    limit: usize,
}
struct Charge {
    pool: Arc<Pool>,
    bytes: usize,
}
impl Drop for Charge {
    fn drop(&mut self) {
        self.pool.used.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}
impl Charge {
    fn shrink(&mut self, bytes: usize) -> Result<(), Error> {
        if bytes > self.bytes {
            return Err(Error::Invalid);
        }
        self.pool
            .used
            .fetch_sub(self.bytes - bytes, Ordering::Relaxed);
        self.bytes = bytes;
        Ok(())
    }
}
impl Pool {
    fn charge_limit(
        self: &Arc<Self>,
        bytes: usize,
        limit: usize,
    ) -> Result<(usize, Charge), Error> {
        let before = self
            .used
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                n.checked_add(bytes).filter(|v| *v <= self.limit.min(limit))
            })
            .map_err(|_| Error::Limit)?;
        Ok((
            before,
            Charge {
                pool: self.clone(),
                bytes,
            },
        ))
    }

    fn charge(self: &Arc<Self>, bytes: usize) -> Result<Charge, Error> {
        self.used
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                n.checked_add(bytes).filter(|v| *v <= self.limit)
            })
            .map_err(|_| Error::Limit)?;
        Ok(Charge {
            pool: self.clone(),
            bytes,
        })
    }
    fn used(&self) -> usize {
        self.used.load(Ordering::Relaxed)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Role {
    TrafficBase = 0,
    TrafficEmissive = 1,
    Direction = 2,
}
#[derive(Clone, Copy)]
struct Spec {
    role: Role,
    width: usize,
    height: usize,
}
struct RequestData {
    packet: Arc<Packet>,
    descriptor: Vec<u8>,
    hash: [u8; 32],
    text_units: usize,
    specs: [Option<Spec>; 3],
    _charge: Charge,
    work: u64,
    bytes: usize,
}
#[derive(Clone)]
pub struct AtlasRequest(Arc<RequestData>);
impl AtlasRequest {
    /// Borrow the actual packet. Certified source absence returns None; a failed
    /// preparation never consumes the caller's only packet or graph receipt.
    pub fn prepare(
        packet: &Arc<Packet>,
        l: AtlasLimits,
        c: &impl Control,
    ) -> Result<Option<Self>, AtlasError> {
        let mut b = budget(l, c)?;
        let result = (|| {
            let mut specs = [None; 3];
            let mut pixels = 0;
            if let Some(recipe) = &packet.data.traffic_atlas {
                let d = mul(recipe.cols(), 128)?;
                for (role, slot) in [(Role::TrafficBase, 0), (Role::TrafficEmissive, 1)] {
                    specs[slot] = Some(Spec {
                        role,
                        width: d,
                        height: d,
                    });
                }
            }
            if packet.data.directions.is_some() {
                let layout = &packet.data.worker.directions.layout;
                specs[2] = Some(Spec {
                    role: Role::Direction,
                    width: layout.width,
                    height: layout.height,
                });
            }
            if specs.iter().all(Option::is_none) {
                return Ok(None);
            }
            for s in specs.into_iter().flatten() {
                let n = mul(s.width, s.height)?;
                pixels = add(pixels, n)?;
                if s.width == 0
                    || s.height == 0
                    || s.width > l.dimension
                    || s.height > l.dimension
                    || n > l.image_pixels
                {
                    return Err(Error::Limit);
                }
            }
            if pixels > l.bundle_pixels {
                return Err(Error::Limit);
            }
            b.bytes(add(
                add(packet.data.charged_bytes, PROFILE_BYTES.len())?,
                META,
            )?)?;
            b.take(PROFILE_BYTES.len())?;
            if sha256(PROFILE_BYTES) != profile_version::PROFILE_SHA {
                return Err(Error::Invalid);
            }
            let (descriptor, text_units) = descriptor::encode(packet, specs, l, &mut b)?;
            b.take(descriptor.len())?;
            let hash = sha256(&descriptor);
            b.take(0)?;
            let bytes = b.bytes;
            let work = b.work;
            let pool = Arc::new(Pool {
                used: AtomicUsize::new(0),
                limit: l.shared.bytes,
            });
            let charge = pool.charge(bytes)?;
            Ok(Some(Self(Arc::new(RequestData {
                packet: packet.clone(),
                descriptor,
                hash,
                text_units,
                specs,
                _charge: charge,
                work,
                bytes,
            }))))
        })();
        result.map_err(|e| error(e, &b))
    }
    pub fn descriptor(&self) -> &[u8] {
        &self.0.descriptor
    }
    pub fn descriptor_sha256(&self) -> [u8; 32] {
        self.0.hash
    }
    pub fn packet(&self) -> &Arc<Packet> {
        &self.0.packet
    }
    pub fn profile(&self) -> &'static LocalSourceProfile {
        local_source_profile()
    }
    pub fn work(&self) -> u64 {
        self.0.work
    }
    pub fn charged_bytes(&self) -> usize {
        self.0.bytes
    }
    pub fn retained_bytes(&self) -> usize {
        self.0._charge.pool.used()
    }
    pub fn same_request(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn decode(
        &self,
        encoded: &[u8],
        l: AtlasLimits,
        c: &impl Control,
    ) -> Result<AtlasCandidate, AtlasError> {
        decode::decode(self, encoded, l, c)
    }
    pub fn bind(
        &self,
        candidate: AtlasCandidate,
    ) -> Result<BoundLocalAtlasPixels, RejectedCandidate> {
        if !self.same_request(&candidate.request) {
            return Err(RejectedCandidate {
                reason: AtlasError::ForeignRequest,
                candidate,
            });
        }
        Ok(BoundLocalAtlasPixels {
            request: candidate.request,
            data: candidate.data,
        })
    }
}
struct Image {
    spec: Spec,
    rgba: Vec<u8>,
    hash: [u8; 32],
}
struct Data {
    images: [Option<Image>; 3],
    _charge: Charge,
    bytes: usize,
    work: u64,
}
pub struct AtlasCandidate {
    request: AtlasRequest,
    data: Arc<Data>,
}
impl AtlasCandidate {
    pub fn work(&self) -> u64 {
        self.data.work
    }
    pub fn charged_bytes(&self) -> usize {
        self.data.bytes
    }
}
pub struct RejectedCandidate {
    pub reason: AtlasError,
    pub candidate: AtlasCandidate,
}
pub struct BoundLocalAtlasPixels {
    request: AtlasRequest,
    data: Arc<Data>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessError {
    ForeignPacket,
    InsufficientPrefix,
    MissingRole,
}
pub struct ImageView<'a> {
    pub width: usize,
    pub height: usize,
    pub rgba: &'a [u8],
    pub sha256: [u8; 32],
}
fn image(i: &Image) -> ImageView<'_> {
    ImageView {
        width: i.spec.width,
        height: i.spec.height,
        rgba: &i.rgba,
        sha256: i.hash,
    }
}
impl BoundLocalAtlasPixels {
    pub fn scope(&self) -> Scope {
        Scope::LocalSourceReferenceOnly
    }
    pub fn profile(&self) -> &'static LocalSourceProfile {
        local_source_profile()
    }
    pub fn request(&self) -> &AtlasRequest {
        &self.request
    }
    pub fn retained_bytes(&self) -> usize {
        self.request.retained_bytes()
    }
    pub fn traffic_for(&self, packet: &Packet) -> Result<Option<[ImageView<'_>; 2]>, AccessError> {
        let Some(required) = &packet.data.traffic_atlas else {
            return Ok(None);
        };
        let own = self
            .request
            .0
            .packet
            .data
            .traffic_atlas
            .as_ref()
            .ok_or(AccessError::MissingRole)?;
        if !self
            .request
            .0
            .packet
            .catalogue
            .shares_owner(&packet.catalogue)
            || own.cols() != required.cols()
        {
            return Err(AccessError::ForeignPacket);
        }
        if !own.compatible_prefix(required) {
            return Err(AccessError::InsufficientPrefix);
        }
        Ok(Some([
            image(
                self.data.images[0]
                    .as_ref()
                    .ok_or(AccessError::MissingRole)?,
            ),
            image(
                self.data.images[1]
                    .as_ref()
                    .ok_or(AccessError::MissingRole)?,
            ),
        ]))
    }
    pub fn direction_for(&self, packet: &Packet) -> Result<Option<ImageView<'_>>, AccessError> {
        if packet.data.directions.is_none() {
            return Ok(None);
        }
        if !self
            .request
            .0
            .packet
            .data
            .direction_key
            .same_recipe(&packet.data.direction_key)
        {
            return Err(AccessError::ForeignPacket);
        }
        Ok(Some(image(
            self.data.images[2]
                .as_ref()
                .ok_or(AccessError::MissingRole)?,
        )))
    }
}
