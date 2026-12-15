//! Support pins need ordered bounds and full identities, never proxy slot
//! numbers. Validate into a short stack buffer before touching the live bank.
//! A dense scene still has the full original capacity, with no second query.
use super::Error;

const LOCAL: usize = 128;

fn commit<T: Copy>(bank: &mut [Option<T>], next: &[Option<T>]) {
    bank[..next.len()].copy_from_slice(next);
    for slot in &mut bank[next.len()..] {
        if slot.is_none() {
            break;
        }
        *slot = None;
    }
}

pub(super) fn publish<T: Copy, const N: usize>(
    bank: &mut [Option<T>; N],
    mut rows: impl Iterator<Item = Result<T, Error>>,
) -> Result<(), Error> {
    let mut next = [None; LOCAL];
    for (i, slot) in next.iter_mut().enumerate() {
        let Some(row) = rows.next() else {
            commit(bank, &next[..i]);
            return Ok(());
        };
        if i >= N {
            return Err(Error::Limit);
        }
        *slot = Some(row?);
    }
    if let Some(row) = rows.next() {
        return dense(bank, &next, std::iter::once(row).chain(rows));
    }
    commit(bank, &next);
    Ok(())
}

#[inline(never)]
fn dense<T: Copy, const N: usize>(
    bank: &mut [Option<T>; N],
    prefix: &[Option<T>],
    rest: impl Iterator<Item = Result<T, Error>>,
) -> Result<(), Error> {
    let mut next = [None; N];
    let mut n = prefix.len();
    next[..n].copy_from_slice(prefix);
    for row in rest {
        *next.get_mut(n).ok_or(Error::Limit)? = Some(row?);
        n += 1;
    }
    commit(bank, &next[..n]);
    Ok(())
}

pub(super) fn remove<T: Copy>(bank: &mut [Option<T>], matches: impl Fn(&T) -> bool) {
    let mut kept = 0;
    for i in 0..bank.len() {
        let Some(row) = bank[i] else { break };
        if matches(&row) {
            bank[i] = None;
        } else {
            if kept != i {
                bank[kept] = bank[i].take();
            }
            kept += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_order_after_sparse_replacement_retirement_and_late_errors() {
        const N: usize = LOCAL * 3;
        let mut bank = [None; N];
        for n in [0, 1, LOCAL, LOCAL + 1, N, 2, N, LOCAL - 1, 0] {
            publish(&mut bank, (0..n * 2).step_by(2).map(Ok)).unwrap();
            let original = bank;
            assert_eq!(bank, std::array::from_fn(|i| (i < n).then_some(i * 2)));
            for count in [1, LOCAL, N - 1] {
                assert_eq!(
                    publish(
                        &mut bank,
                        (0..count).map(Ok).chain([Err(Error::ForeignSource)])
                    ),
                    Err(Error::ForeignSource)
                );
                assert_eq!(bank, original);
            }
            assert_eq!(publish(&mut bank, (0..=N).map(Ok)), Err(Error::Limit));
            assert_eq!(bank, original);
            remove(&mut bank, |v| v % 4 == 0);
            assert_eq!(
                bank,
                std::array::from_fn(|i| (i < n / 2).then_some(i * 4 + 2))
            );
        }
    }
}
