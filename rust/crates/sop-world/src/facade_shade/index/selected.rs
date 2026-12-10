//! Revisit the already validated selection without rescanning every raw face.
pub(crate) struct Selected<'a> {
    bytes: Option<&'a [u8]>,
    start: usize,
    end: usize,
    next: usize,
    base: usize,
    bits: u64,
}
impl<'a> Selected<'a> {
    pub(crate) fn new(bytes: Option<&'a [u8]>, start: usize, end: usize) -> Option<Self> {
        if start > end || bytes.is_some_and(|b| end > b.len().saturating_mul(8)) {
            return None;
        }
        Some(Self { bytes, start, end, next: if bytes.is_some() { start / 64 * 64 } else { start }, base: 0, bits: 0 })
    }
    pub(crate) fn next<E>(&mut self, tick: &mut impl FnMut(u64) -> Result<(), E>) -> Result<Option<usize>, E> {
        let Some(bytes) = self.bytes else {
            if self.next == self.end { return Ok(None); }
            tick(1)?;
            let at = self.next;
            self.next += 1;
            return Ok(Some(at));
        };
        while self.bits == 0 {
            if self.next >= self.end { return Ok(None); }
            tick(1)?;
            self.base = self.next;
            self.next += 64;
            let at = self.base / 8;
            let tail = &bytes[at..bytes.len().min(at + 8)];
            let mut word = [0; 8];
            word[..tail.len()].copy_from_slice(tail);
            let low = self.start.saturating_sub(self.base);
            let high = (self.end - self.base).min(64);
            let mask = if high == 64 { u64::MAX } else { (1_u64 << high) - 1 };
            self.bits = u64::from_le_bytes(word) & (u64::MAX << low) & mask;
        }
        tick(1)?;
        let bit = self.bits.trailing_zeros() as usize;
        self.bits &= self.bits - 1;
        Ok(Some(self.base + bit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_original_order_across_unaligned_chunks_words_and_partial_tail() {
        let ids = [0, 3, 7, 8, 31, 63, 64, 65, 127, 128, 136, 137, 143];
        let mut bytes = [0_u8; 18];
        for &i in &ids { bytes[i / 8] |= 1 << (i % 8); }
        let mut work = 0;
        let mut joined = Vec::new();
        for (start, end) in [(0, 3), (3, 65), (65, 137), (137, 144)] {
            let mut selected = Selected::new(Some(&bytes), start, end).unwrap();
            let mut found = Vec::new();
            while let Some(i) = selected.next(&mut |n| { work += n; Ok::<_, ()>(()) }).unwrap() { found.push(i); }
            assert_eq!(found, ids.into_iter().filter(|&i| i >= start && i < end).collect::<Vec<_>>());
            joined.extend(found);
        }
        assert_eq!(joined, ids);
        assert!(work < 144);
        let mut all = Selected::new(None, 3, 8).unwrap();
        let mut found = Vec::new();
        while let Some(i) = all.next(&mut |_| Ok::<_, ()>(())).unwrap() { found.push(i); }
        assert_eq!(found, [3, 4, 5, 6, 7]);
        assert!(Selected::new(Some(&bytes), 0, 145).is_none());
        assert!(Selected::new(None, 4, 3).is_none());
    }
    #[test]
    fn empty_selection_is_bounded_and_every_word_or_face_obeys_stop() {
        let mut selected = Selected::new(Some(&[0; 24]), 1, 191).unwrap();
        let mut work = 0;
        assert_eq!(selected.next(&mut |n| { work += n; Ok::<_, ()>(()) }), Ok(None));
        assert_eq!(work, 3);
        for bytes in [None, Some(&[255_u8; 8][..])] {
            let mut selected = Selected::new(bytes, 0, 64).unwrap();
            assert_eq!(selected.next(&mut |_| Err(())), Err(()));
            assert_eq!(selected.next(&mut |_| Ok::<_, ()>(())), Ok(Some(0)));
        }
    }
}
