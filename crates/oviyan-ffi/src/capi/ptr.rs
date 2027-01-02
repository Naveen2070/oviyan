//! Reading from and writing to the host's pointers.

use oviyan_core::limits::{MAX_LABELS, MAX_TEXT_BYTES};

/// `None` for a null or misaligned pointer with a length, or more than `max` items.
///
/// # Safety
/// A non-null `ptr` must point to `len` values of `T`.
pub(super) unsafe fn slice<'a, T>(ptr: *const T, len: usize, max: usize) -> Option<&'a [T]> {
    match len {
        0 => Some(&[]),
        n if n > max || ptr.is_null() || !ptr.is_aligned() => None,
        n => Some(unsafe { std::slice::from_raw_parts(ptr, n) }),
    }
}

/// Joined names and their offsets; `None` for bad pointers, sizes or UTF-8.
///
/// # Safety
/// `text` points to `len` bytes and `offsets` to `count` values.
pub(super) unsafe fn names<'a>(
    text: *const u8,
    len: usize,
    offsets: *const u32,
    count: usize,
) -> Option<(&'a str, &'a [u32])> {
    let text = unsafe { slice(text, len, MAX_TEXT_BYTES) }?;
    let offsets = unsafe { slice(offsets, count, MAX_LABELS + 1) }?;
    Some((std::str::from_utf8(text).ok()?, offsets))
}

/// An owned copy of the host's data; `None` when there is no memory for it, which would otherwise
/// abort the app.
pub(super) fn owned<T: Copy>(from: &[T]) -> Option<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(from.len()).ok()?;
    v.extend_from_slice(from);
    Some(v)
}

/// Copies as much of `from` as fits into `out` and returns how many values there are.
///
/// # Safety
/// A non-null `out` has room for `cap` values. A null or misaligned one is not written.
pub(super) unsafe fn copy_out<T: Copy>(from: &[T], out: *mut T, cap: usize) -> usize {
    let n = from.len().min(cap);
    if !out.is_null() && out.is_aligned() {
        unsafe { std::ptr::copy_nonoverlapping(from.as_ptr(), out, n) };
    }
    from.len()
}

/// A display list as the host reads it.
///
/// # Safety
/// `len` is null or writable. A misaligned one is not written.
pub(super) unsafe fn list((ptr, n): (usize, usize), len: *mut usize) -> *const u8 {
    if !len.is_null() && len.is_aligned() {
        unsafe { len.write(n) };
    }
    if n == 0 {
        std::ptr::null()
    } else {
        ptr as *const u8
    }
}
