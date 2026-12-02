//! Complete Source lit.bin index. Quantized source coordinates are retained,
//! with compact references in Source cell/segment insertion order. No map
//! contributors are selected away to fit the budget.
use super::*;
use anyhow::Context;
pub const MAX_ENCODED: usize = 2 * 1024 * 1024;
pub const MAX_RAW: usize = 2 * 1024 * 1024;
pub const MAX_SEGMENTS: usize = 200_000;
pub const MAX_REFS: usize = 600_000;
pub const PREPARATION_BYTES: usize = 16 * 1024 * 1024;
#[derive(Clone, Copy)]
struct Segment {
    xy: [i32; 4],
    lit: u8,
}
#[derive(Clone, Copy)]
struct Entry {
    cell: u32,
    segment: u32,
}
pub struct Index {
    owner: Weak<MapIndex>,
    segments: Vec<Segment>,
    refs: Vec<Entry>,
    hash: [u8; 32],
    bytes: usize,
    preparation: usize,
    work: u64,
    _charge: GraphMemory,
}
fn key(x: i32, y: i32) -> Result<u32> {
    ensure!(
        (-4096..4096).contains(&x) && (-4096..4096).contains(&y),
        "lit cell coordinate bound"
    );
    Ok(((x + 4096) * 8192 + y + 4096) as u32)
}
fn cells(s: Segment) -> [i32; 4] {
    let [ax, ay, bx, by] = s.xy.map(|x| f64::from(x) * 0.25);
    [
        ((ax.min(bx) - 4.) / 50.).floor() as i32,
        ((ay.min(by) - 4.) / 50.).floor() as i32,
        ((ax.max(bx) + 4.) / 50.).floor() as i32,
        ((ay.max(by) + 4.) / 50.).floor() as i32,
    ]
}
fn scan(raw: &[u8], mut put: impl FnMut(Segment) -> Result<()>) -> Result<usize> {
    ensure!(raw.len() >= 4, "lit complete header");
    let ways = u32::from_le_bytes(raw[..4].try_into()?) as usize;
    ensure!(ways <= 100_000, "lit way count");
    let mut at = 4;
    let mut total = 0;
    for _ in 0..ways {
        ensure!(at + 11 <= raw.len(), "lit complete way header");
        let lit = raw[at];
        let n = u16::from_le_bytes(raw[at + 1..at + 3].try_into()?) as usize;
        let mut ax = i32::from_le_bytes(raw[at + 3..at + 7].try_into()?);
        let mut ay = i32::from_le_bytes(raw[at + 7..at + 11].try_into()?);
        at += 11;
        ensure!(
            n >= 2 && at + (n - 1) * 4 <= raw.len(),
            "lit complete way points"
        );
        for _ in 1..n {
            let bx = ax
                .checked_add(i32::from(i16::from_le_bytes(raw[at..at + 2].try_into()?)))
                .context("lit x overflow")?;
            let by = ay
                .checked_add(i32::from(i16::from_le_bytes(
                    raw[at + 2..at + 4].try_into()?,
                )))
                .context("lit y overflow")?;
            at += 4;
            let s = Segment {
                xy: [ax, ay, bx, by],
                lit,
            };
            ensure!(
                s.xy.into_iter().all(|v| v.unsigned_abs() < 800_000),
                "lit actual coordinate bound"
            );
            put(s)?;
            total += 1;
            ensure!(total <= MAX_SEGMENTS, "lit segment bound");
            ax = bx;
            ay = by;
        }
    }
    ensure!(at == raw.len(), "lit exact complete layout");
    Ok(total)
}
impl Index {
    pub fn decode(owner: &Arc<MapIndex>, encoded: Vec<u8>, budget: &GraphBudget) -> Result<Self> {
        ensure!(encoded.len() <= MAX_ENCODED, "lit encoded bound");
        let hash = sha256(&encoded);
        let input_bytes = encoded.capacity() + MAX_RAW + 1 + 65536;
        let input_charge = budget.reserve_memory(input_bytes)?;
        let mut raw = Vec::new();
        raw.try_reserve_exact(MAX_RAW + 1)?;
        ensure!(raw.capacity() == MAX_RAW + 1, "lit exact decode capacity");
        raw.resize(MAX_RAW + 1, 0);
        let mut used = 0;
        {
            let mut decoder = flate2::read::GzDecoder::new(encoded.as_slice());
            loop {
                let n = decoder.read(&mut raw[used..])?;
                if n == 0 {
                    break;
                }
                used += n;
                ensure!(used <= MAX_RAW, "lit decoded bound");
            }
        }
        raw.truncate(used);
        // The encoded source has no escaping borrow. Retire it before allocating
        // the complete index, rather than charging a fictional additional kit.
        drop(encoded);
        drop(input_charge);
        let _scratch = budget.reserve_memory(raw.capacity() + 65536)?;
        let mut nr = 0usize;
        let ns = scan(&raw, |s| {
            let [x0, y0, x1, y1] = cells(s);
            key(x0, y0)?;
            key(x1, y1)?;
            nr = nr
                .checked_add(
                    ((x1 - x0 + 1) as usize)
                        .checked_mul((y1 - y0 + 1) as usize)
                        .context("lit ref overflow")?,
                )
                .context("lit count overflow")?;
            ensure!(nr <= MAX_REFS, "lit cell reference bound");
            Ok(())
        })?;
        let bytes = size_of::<Self>()
            + 32
            + size_of::<MapIndex>()
            + 16
            + ns * size_of::<Segment>()
            + nr * size_of::<Entry>();
        let preparation = (bytes + raw.capacity() + 65536).max(input_bytes);
        ensure!(
            preparation <= PREPARATION_BYTES,
            "lit full decode/index overlap bound"
        );
        let charge = budget.reserve_memory(bytes)?;
        let mut segments = Vec::new();
        segments.try_reserve_exact(ns)?;
        let mut refs = Vec::new();
        refs.try_reserve_exact(nr)?;
        scan(&raw, |s| {
            let id = segments.len() as u32;
            segments.push(s);
            let [x0, y0, x1, y1] = cells(s);
            for x in x0..=x1 {
                for y in y0..=y1 {
                    refs.push(Entry {
                        cell: key(x, y)?,
                        segment: id,
                    });
                }
            }
            Ok(())
        })?;
        ensure!(
            segments.capacity() == ns && refs.capacity() == nr,
            "lit exact native capacity accounting"
        );
        let comparisons = std::cell::Cell::new(0u64);
        refs.sort_unstable_by(|a, b| {
            comparisons.set(comparisons.get() + 1);
            (a.cell, a.segment).cmp(&(b.cell, b.segment))
        });
        let work = comparisons.get() + ns as u64 * 2 + nr as u64;
        ensure!(work <= 20_000_000, "lit index preparation work bound");
        Ok(Self {
            owner: Arc::downgrade(owner),
            segments,
            refs,
            hash,
            bytes,
            preparation,
            work,
            _charge: charge,
        })
    }
    pub fn owns(&self, owner: &Arc<MapIndex>) -> bool {
        self.owner.strong_count() > 0 && self.owner.ptr_eq(&Arc::downgrade(owner))
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn preparation_bytes(&self) -> usize {
        self.preparation
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn segments(&self) -> usize {
        self.segments.len()
    }
    pub fn references(&self) -> usize {
        self.refs.len()
    }
    pub fn source_hash(&self) -> [u8; 32] {
        self.hash
    }
    /// Strict4m nearest segment and Source x-cell, y-cell, insertion ordering.
    pub fn at(&self, p: [f64; 2], work: &mut u64) -> Result<i16> {
        ensure!(self.owner.strong_count() > 0, "lit retired map owner");
        ensure!(
            p.into_iter().all(|v| v.is_finite() && v.abs() < 200_000.),
            "lit actual query bound"
        );
        let mut best = 4.;
        let mut lit = -1;
        for x in ((p[0] - 4.) / 50.).floor() as i32..=((p[0] + 4.) / 50.).floor() as i32 {
            for y in ((p[1] - 4.) / 50.).floor() as i32..=((p[1] + 4.) / 50.).floor() as i32 {
                let cell = key(x, y)?;
                let first = self.refs.partition_point(|e| e.cell < cell);
                for entry in self.refs[first..].iter().take_while(|e| e.cell == cell) {
                    *work = work.checked_add(1).context("lit query work overflow")?;
                    ensure!(*work <= 20_000_000, "lit query work bound");
                    let s = self.segments[entry.segment as usize];
                    let [ax, ay, bx, by] = s.xy.map(|v| f64::from(v) * 0.25);
                    let ex = bx - ax;
                    let ey = by - ay;
                    let den = ex * ex + ey * ey;
                    let t = (((p[0] - ax) * ex + (p[1] - ay) * ey)
                        / if den == 0. { 1. } else { den })
                    .clamp(0., 1.);
                    let d = (ax + ex * t - p[0]).hypot(ay + ey * t - p[1]);
                    if d < best {
                        best = d;
                        lit = i16::from(s.lit);
                    }
                }
            }
        }
        Ok(lit)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scan_preserves_dark_and_inferred_tags_and_refuses_incomplete_layout() {
        let mut raw = 1u32.to_le_bytes().to_vec();
        raw.push(3);
        raw.extend(2u16.to_le_bytes());
        raw.extend(40i32.to_le_bytes());
        raw.extend((-20i32).to_le_bytes());
        raw.extend(12i16.to_le_bytes());
        raw.extend(8i16.to_le_bytes());
        let mut got = None;
        assert_eq!(
            scan(&raw, |s| {
                got = Some(s);
                Ok(())
            })
            .unwrap(),
            1
        );
        let s = got.unwrap();
        assert_eq!(s.xy, [40, -20, 52, -12]);
        assert_eq!(s.lit, 3);
        raw[4] = 0;
        scan(&raw, |s| {
            assert_eq!(s.lit, 0);
            Ok(())
        })
        .unwrap();
        for n in 0..raw.len() {
            assert!(scan(&raw[..n], |_| Ok(())).is_err());
        }
        raw.push(0);
        assert!(scan(&raw, |_| Ok(())).is_err());
    }
}
