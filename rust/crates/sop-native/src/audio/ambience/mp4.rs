//! Bounded metadata reader for the qualified single-track, single positive 1x
//! edit profile. This is not a generic MP4 demuxer or AAC decoder.
const BOXES: usize = 4096;
#[derive(Clone, Copy, Debug)]
pub(in crate::audio) struct Edit {
    pub movie_timescale: u32,
    pub media_timescale: u32,
    pub segment_duration: u64,
    pub media_time: u64,
    pub skip: usize,
    pub frames: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::audio) enum Error {
    Truncated,
    Unsupported,
    Ambiguous,
    Budget,
    Fractional,
}
#[derive(Clone, Copy)]
struct BoxRef<'a> {
    kind: [u8; 4],
    body: &'a [u8],
}
fn u32_at(b: &[u8], i: usize) -> Result<u32, Error> {
    Ok(u32::from_be_bytes(
        b.get(i..i.checked_add(4).ok_or(Error::Truncated)?)
            .ok_or(Error::Truncated)?
            .try_into()
            .unwrap(),
    ))
}
fn u64_at(b: &[u8], i: usize) -> Result<u64, Error> {
    Ok(u64::from_be_bytes(
        b.get(i..i.checked_add(8).ok_or(Error::Truncated)?)
            .ok_or(Error::Truncated)?
            .try_into()
            .unwrap(),
    ))
}
fn boxes<'a>(
    bytes: &'a [u8],
    mut f: impl FnMut(BoxRef<'a>) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut at = 0usize;
    let mut count = 0;
    while at < bytes.len() {
        count += 1;
        if count > BOXES {
            return Err(Error::Budget);
        }
        let n = u32_at(bytes, at)?;
        let kind = bytes
            .get(at + 4..at + 8)
            .ok_or(Error::Truncated)?
            .try_into()
            .unwrap();
        let (header, size) = if n == 1 {
            (
                16,
                usize::try_from(u64_at(bytes, at + 8)?).map_err(|_| Error::Budget)?,
            )
        } else if n == 0 {
            (8, bytes.len() - at)
        } else {
            (8, n as usize)
        };
        if size < header {
            return Err(Error::Truncated);
        }
        let end = at.checked_add(size).ok_or(Error::Truncated)?;
        let body = bytes.get(at + header..end).ok_or(Error::Truncated)?;
        f(BoxRef { kind, body })?;
        at = end;
    }
    Ok(())
}
fn child<'a>(b: &'a [u8], kind: &[u8; 4]) -> Result<&'a [u8], Error> {
    let mut value = None;
    boxes(b, |q| {
        if &q.kind == kind && value.replace(q.body).is_some() {
            return Err(Error::Ambiguous);
        }
        Ok(())
    })?;
    value.ok_or(Error::Unsupported)
}
fn timescale(b: &[u8], movie: bool) -> Result<u32, Error> {
    let version = *b.first().ok_or(Error::Truncated)?;
    if b.get(1..4) != Some(&[0, 0, 0]) {
        return Err(Error::Unsupported);
    }
    let off = match version {
        0 => 12,
        1 => 20,
        _ => return Err(Error::Unsupported),
    };
    let minimum = match (movie, version) {
        (true, 0) => 100,
        (true, 1) => 112,
        (false, 0) => 24,
        (false, 1) => 36,
        _ => unreachable!(),
    };
    if b.len() < minimum {
        return Err(Error::Truncated);
    }
    let scale = u32_at(b, off)?;
    if scale == 0 {
        return Err(Error::Unsupported);
    }
    if version == 0 {
        u32_at(b, off + 4)?;
    } else {
        u64_at(b, off + 4)?;
    }
    Ok(scale)
}
fn samples(value: u64, rate: u32, scale: u32) -> Result<usize, Error> {
    let n = value.checked_mul(u64::from(rate)).ok_or(Error::Budget)?;
    if !n.is_multiple_of(u64::from(scale)) {
        return Err(Error::Fractional);
    }
    usize::try_from(n / u64::from(scale)).map_err(|_| Error::Budget)
}
pub(in crate::audio) fn edit(bytes: &[u8], rate: u32, max_frames: usize) -> Result<Edit, Error> {
    let moov = child(bytes, b"moov")?;
    let movie_timescale = timescale(child(moov, b"mvhd")?, true)?;
    let trak = child(moov, b"trak")?;
    let mdia = child(trak, b"mdia")?;
    let hdlr = child(mdia, b"hdlr")?;
    if hdlr.len() < 24 || hdlr.get(0..4) != Some(&[0, 0, 0, 0]) || hdlr.get(8..12) != Some(b"soun")
    {
        return Err(Error::Unsupported);
    }
    let media_timescale = timescale(child(mdia, b"mdhd")?, false)?;
    let list = child(child(trak, b"edts")?, b"elst")?;
    if list.get(1..4) != Some(&[0, 0, 0]) || u32_at(list, 4)? != 1 {
        return Err(Error::Unsupported);
    }
    let (segment_duration, media_time, rate_at, total) = match list.first() {
        Some(0) => (
            u64::from(u32_at(list, 8)?),
            i64::from(i32::from_be_bytes(u32_at(list, 12)?.to_be_bytes())),
            16,
            20,
        ),
        Some(1) => (
            u64_at(list, 8)?,
            i64::from_be_bytes(u64_at(list, 16)?.to_be_bytes()),
            24,
            28,
        ),
        _ => return Err(Error::Unsupported),
    };
    if list.len() != total
        || segment_duration == 0
        || media_time <= 0
        || u32_at(list, rate_at)? != 65536
    {
        return Err(Error::Unsupported);
    }
    let media_time = media_time as u64;
    let skip = samples(media_time, rate, media_timescale)?;
    let frames = samples(segment_duration, rate, movie_timescale)?;
    if frames == 0 || frames > max_frames || skip.checked_add(frames).is_none_or(|n| n > max_frames)
    {
        return Err(Error::Budget);
    }
    Ok(Edit {
        movie_timescale,
        media_timescale,
        segment_duration,
        media_time,
        skip,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn atom(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(((body.len() + 8) as u32).to_be_bytes());
        b.extend(kind);
        b.extend(body);
        b
    }
    fn profile(version: u8, media_time: i64, duration: u64, movie: u32, media: u32) -> Vec<u8> {
        let mut mvhd = vec![version, 0, 0, 0];
        mvhd.extend(vec![0; if version == 0 { 8 } else { 16 }]);
        mvhd.extend(movie.to_be_bytes());
        if version == 0 {
            mvhd.extend(100u32.to_be_bytes())
        } else {
            mvhd.extend(100u64.to_be_bytes())
        }
        let mut mdhd = mvhd.clone();
        let at = if version == 0 { 12 } else { 20 };
        mdhd[at..at + 4].copy_from_slice(&media.to_be_bytes());
        mvhd.resize(if version == 0 { 100 } else { 112 }, 0);
        mdhd.resize(if version == 0 { 24 } else { 36 }, 0);
        let mut hdlr = vec![0; 8];
        hdlr.extend(b"soun");
        hdlr.resize(24, 0);
        let mut elst = vec![version, 0, 0, 0];
        elst.extend(1u32.to_be_bytes());
        if version == 0 {
            elst.extend((duration as u32).to_be_bytes());
            elst.extend((media_time as i32).to_be_bytes());
        } else {
            elst.extend(duration.to_be_bytes());
            elst.extend(media_time.to_be_bytes());
        }
        elst.extend(65536u32.to_be_bytes());
        let mdia = atom(
            b"mdia",
            &[atom(b"mdhd", &mdhd), atom(b"hdlr", &hdlr)].concat(),
        );
        atom(
            b"moov",
            &[
                atom(b"mvhd", &mvhd),
                atom(
                    b"trak",
                    &[mdia, atom(b"edts", &atom(b"elst", &elst))].concat(),
                ),
            ]
            .concat(),
        )
    }
    #[test]
    fn bounded_edits_use_checked_integer_timescales_and_reject_ambiguity() {
        for v in [0, 1] {
            let b = profile(v, 1024, 2205000, 44100, 44100);
            let e = edit(&b, 44100, 44100 * 90).unwrap();
            assert_eq!((e.skip, e.frames), (1024, 2205000));
            for end in 0..b.len() {
                assert!(edit(&b[..end], 44100, 44100 * 90).is_err());
            }
            assert!(matches!(
                edit(&[b.clone(), b].concat(), 44100, 44100 * 90),
                Err(Error::Ambiguous)
            ));
        }
        assert!(matches!(
            edit(&profile(0, -1, 100, 44100, 44100), 44100, 4000000),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            edit(&profile(0, 1, 100, 48000, 44100), 44100, 4000000),
            Err(Error::Fractional)
        ));
        assert!(matches!(
            edit(&profile(1, 1, u64::MAX, 1, 44100), 44100, usize::MAX),
            Err(Error::Budget)
        ));
        assert!(matches!(
            edit(
                &profile(0, 1024, 44100 * 91, 44100, 44100),
                44100,
                44100 * 90
            ),
            Err(Error::Budget)
        ));
        let mut b = profile(0, 1024, 100, 44100, 44100);
        let p = b.windows(4).position(|q| q == b"elst").unwrap();
        b[p + 8..p + 12].copy_from_slice(&2u32.to_be_bytes());
        assert!(matches!(edit(&b, 44100, 4000000), Err(Error::Unsupported)));
        let too_many = (0..=BOXES)
            .flat_map(|_| atom(b"free", &[]))
            .collect::<Vec<_>>();
        assert!(matches!(
            edit(&too_many, 44100, 4000000),
            Err(Error::Budget)
        ));
        let mut extended = Vec::from(1u32.to_be_bytes());
        extended.extend(b"moov");
        extended.extend(15u64.to_be_bytes());
        assert!(matches!(
            edit(&extended, 44100, 4000000),
            Err(Error::Truncated)
        ));
        let good = profile(0, 1024, 2205000, 44100, 44100);
        let body = child(&good, b"moov").unwrap();
        let mvhd = atom(b"mvhd", child(body, b"mvhd").unwrap());
        let trak = atom(b"trak", child(body, b"trak").unwrap());
        assert!(matches!(
            edit(
                &atom(b"moov", &[mvhd, trak.clone(), trak].concat()),
                44100,
                4000000
            ),
            Err(Error::Ambiguous)
        ));
        assert!(matches!(
            edit(&profile(0, 0, 100, 44100, 44100), 44100, 4000000),
            Err(Error::Unsupported)
        ));
        for tag in [b"mvhd", b"mdhd", b"elst"] {
            let mut bad = good.clone();
            let pos = bad.windows(4).position(|q| q == tag).unwrap();
            bad[pos + 4] = 2;
            assert!(matches!(
                edit(&bad, 44100, 4000000),
                Err(Error::Unsupported)
            ));
        }
        let mut bad = good.clone();
        let pos = bad.windows(4).position(|q| q == b"elst").unwrap();
        bad[pos + 20..pos + 24].copy_from_slice(&131072u32.to_be_bytes());
        assert!(matches!(
            edit(&bad, 44100, 4000000),
            Err(Error::Unsupported)
        ));
        assert!(matches!(
            edit(&profile(0, 1, 100, 44100, 48000), 44100, 4000000),
            Err(Error::Fractional)
        ));
    }
}
