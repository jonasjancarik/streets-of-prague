use super::*;
use flate2::bufread::GzDecoder;
use std::io::Read;
const INFLATE_SCRATCH: usize = 128 * 1024;
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = add(self.at, n)?;
        let v = self.bytes.get(self.at..end).ok_or(Error::Invalid)?;
        self.at = end;
        Ok(v)
    }
    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<usize, Error> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| Error::Invalid)?) as usize)
    }
    fn u64(&mut self) -> Result<usize, Error> {
        usize::try_from(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| Error::Invalid)?,
        ))
        .map_err(|_| Error::Limit)
    }
}
struct EncodedImage<'a> {
    spec: Spec,
    rgba_bytes: usize,
    hash: [u8; 32],
    gzip: &'a [u8],
}
fn parse<'a>(
    request: &AtlasRequest,
    encoded: &'a [u8],
    b: &mut Budget,
) -> Result<[Option<EncodedImage<'a>>; 3], Error> {
    let mut r = Reader {
        bytes: encoded,
        at: 0,
    };
    if r.take(8)? != b"SOPATLF1"
        || r.u32()? != 1
        || r.take(32)? != profile_version::PROFILE_SHA
        || r.take(32)? != local_index::PRODUCER_SHA
    {
        return Err(Error::Invalid);
    }
    let n = r.u32()?;
    if n != request.descriptor().len() {
        return Err(Error::Invalid);
    }
    b.take(n)?;
    if r.take(n)? != request.descriptor() {
        return Err(Error::Invalid);
    }
    if r.u8()? as usize != request.0.specs.into_iter().flatten().count() {
        return Err(Error::Invalid);
    }
    let mut images = [None, None, None];
    for s in request.0.specs.into_iter().flatten() {
        b.take(1)?;
        if r.u8()? != s.role as u8 || r.u32()? != s.width || r.u32()? != s.height {
            return Err(Error::Invalid);
        }
        let rgba_bytes = r.u64()?;
        if rgba_bytes != mul(mul(s.width, s.height)?, 4)? {
            return Err(Error::Invalid);
        }
        let gzip_bytes = r.u64()?;
        let hash = r.take(32)?.try_into().map_err(|_| Error::Invalid)?;
        let gzip = r.take(gzip_bytes)?;
        if gzip.len() < 18 || gzip[..4] != [0x1f, 0x8b, 8, 0] {
            return Err(Error::Invalid);
        }
        images[s.role as usize] = Some(EncodedImage {
            spec: s,
            rgba_bytes,
            hash,
            gzip,
        });
    }
    if r.at != encoded.len() {
        return Err(Error::Invalid);
    }
    Ok(images)
}
pub(super) fn decode(
    request: &AtlasRequest,
    encoded: &[u8],
    l: AtlasLimits,
    c: &impl Control,
) -> Result<AtlasCandidate, AtlasError> {
    let mut b = budget(l, c)?;
    check_specs(request.0.specs, l)?;
    if request.descriptor().len() > l.descriptor_bytes
        || request.0.text_units > l.text_units
        || add(add(request.retained_bytes(), encoded.len())?, b.bytes)? > l.shared.bytes
    {
        return Err(AtlasError::Data(Error::Limit));
    }
    if encoded.len() > l.artifact_bytes {
        return Err(AtlasError::Data(Error::Limit));
    }
    b.take(local_index::ENTRIES.len())
        .map_err(|e| error(e, &b))?;
    let entry = local_index::ENTRIES
        .iter()
        .find(|e| e.request == request.0.hash)
        .ok_or(AtlasError::MissingArtifact)?;
    if entry.bytes != encoded.len() {
        return Err(AtlasError::ArtifactMismatch);
    }
    b.take(encoded.len()).map_err(|e| error(e, &b))?;
    if sha256(encoded) != entry.artifact {
        return Err(AtlasError::ArtifactMismatch);
    }
    b.take(0).map_err(|e| error(e, &b))?;
    let parsed = parse(request, encoded, &mut b).map_err(|e| {
        if b.cancelled {
            AtlasError::Cancelled
        } else if e == Error::Limit {
            AtlasError::Data(e)
        } else {
            AtlasError::ArtifactMismatch
        }
    })?;
    let result = (|| {
        let retained = parsed
            .iter()
            .flatten()
            .try_fold(META, |n, i| add(n, i.rgba_bytes))?;
        let temporary = add(
            add(add(retained, encoded.len())?, INFLATE_SCRATCH)?,
            b.bytes,
        )?;
        // Reserve all output/input/scratch overlap atomically before any image
        // allocation. Concurrent decodes on one request cannot hide in-flight bytes.
        let (pool_before, mut charge) = request
            .0
            ._charge
            .pool
            .charge_limit(temporary, l.shared.bytes)?;
        b.bytes(add(
            add(add(pool_before, encoded.len())?, INFLATE_SCRATCH)?,
            META,
        )?)?;
        let mut images = [None, None, None];
        for i in parsed.into_iter().flatten() {
            b.take(i.rgba_bytes)?;
            let mut rgba = b.reserve(i.rgba_bytes)?;
            rgba.resize(i.rgba_bytes, 0u8);
            let mut gz = GzDecoder::new(i.gzip);
            for chunk in rgba.chunks_mut(16 * 1024) {
                b.take(chunk.len())?;
                gz.read_exact(chunk).map_err(|_| Error::Invalid)?;
            }
            b.take(1)?;
            let mut extra = [0];
            if gz.read(&mut extra).map_err(|_| Error::Invalid)? != 0 || !gz.into_inner().is_empty()
            {
                return Err(Error::Invalid);
            }
            b.take(rgba.len())?;
            if sha256(&rgba) != i.hash {
                return Err(Error::Invalid);
            }
            b.take(0)?;
            images[i.spec.role as usize] = Some(Image {
                spec: i.spec,
                rgba,
                hash: i.hash,
            });
        }
        b.take(0)?;
        charge.shrink(retained)?;
        Ok(AtlasCandidate {
            request: request.clone(),
            data: Arc::new(Data {
                images,
                _charge: charge,
                bytes: b.bytes,
                work: b.work,
            }),
        })
    })();
    result.map_err(|e| {
        if b.cancelled {
            AtlasError::Cancelled
        } else if matches!(e, Error::Limit | Error::Allocation) {
            AtlasError::Data(e)
        } else {
            AtlasError::ArtifactMismatch
        }
    })
}
