//! Borrowed compatibility inputs or moved immutable owners, without self references.
use std::ops::Deref;
pub(crate) enum Value<'a, T> {
    Borrowed(&'a T),
    Owned(T),
}
impl<T> Deref for Value<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        match self {
            Self::Borrowed(v) => v,
            Self::Owned(v) => v,
        }
    }
}
pub(crate) enum Slice<'a, T> {
    Borrowed(&'a [T]),
    Owned(Vec<T>),
}
impl<T> Deref for Slice<'_, T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        match self {
            Self::Borrowed(v) => v,
            Self::Owned(v) => v,
        }
    }
}
impl<T> Slice<'_, T> {
    pub(crate) fn owned_bytes(&self) -> usize {
        match self {
            Self::Borrowed(_) => 0,
            Self::Owned(v) => v.capacity() * std::mem::size_of::<T>(),
        }
    }
    pub(crate) fn is_owned(&self) -> bool {
        matches!(self, Self::Owned(_))
    }
}
