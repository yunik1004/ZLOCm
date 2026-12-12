//! MIOpen's opaque descriptors and handles as zlocm's objects: each a box whose first word tags its kind, so a null
//! or mistaken pointer is `miopenStatusBadParm` rather than undefined behavior where it can be told.

use crate::entry::{BAD_PARM, R};

/// A kind of object, by its tag.
pub trait Kind: Sized {
    /// Distinct for each kind.
    const TAG: u64;
}

#[repr(C)]
struct Obj<T> {
    tag: u64,
    value: T,
}

/// Boxes `value` and writes its pointer, as the C type `P`, to `out`.
pub fn create<T: Kind, P>(out: Option<&mut *mut P>, value: T) -> R {
    let out = out.ok_or(BAD_PARM)?;
    *out = Box::into_raw(Box::new(Obj { tag: T::TAG, value })).cast();
    Ok(())
}

/// The object `p` points at, read only.
pub fn get<'a, T: Kind, P>(p: *mut P) -> R<&'a T> {
    let p = p.cast::<Obj<T>>();
    // SAFETY: a non-null pointer the C caller passes as this kind of object is one `create` made and not yet
    // destroyed (the API's contract); its tag is checked before the value is used.
    let o = unsafe { p.as_ref() }.ok_or(BAD_PARM)?;
    if o.tag != T::TAG {
        return Err(BAD_PARM);
    }
    Ok(&o.value)
}

/// The object `p` points at, to change.
pub fn get_mut<'a, T: Kind, P>(p: *mut P) -> R<&'a mut T> {
    let p = p.cast::<Obj<T>>();
    // SAFETY: as `get`; the API gives the callee the only use of the object during the call.
    let o = unsafe { p.as_mut() }.ok_or(BAD_PARM)?;
    if o.tag != T::TAG {
        return Err(BAD_PARM);
    }
    Ok(&mut o.value)
}

/// Frees the object `p` points at.
pub fn destroy<T: Kind, P>(p: *mut P) -> R {
    get::<T, P>(p)?;
    let p = p.cast::<Obj<T>>();
    // SAFETY: a live object `create` made (checked above); its tag is cleared so a second destroy is caught
    // while the allocator has not reused the memory.
    unsafe {
        (*p).tag = 0;
        drop(Box::from_raw(p));
    }
    Ok(())
}

/// The object `p` points at, read only, or `None` for a null pointer.
pub fn get_opt<'a, T: Kind, P>(p: *mut P) -> R<Option<&'a T>> {
    if p.is_null() { Ok(None) } else { get(p).map(Some) }
}

/// Makes an object of `value` in the caller's memory at `p`, `size` bytes: `miopenStatusBadParm` when the memory is
/// null, too small or misaligned for it. Nothing previously there is dropped.
pub fn place<T: Kind, P>(p: *mut P, size: usize, value: T) -> R {
    let p = p.cast::<Obj<T>>();
    if p.is_null() || size < size_of::<Obj<T>>() || !p.is_aligned() {
        return Err(BAD_PARM);
    }
    // SAFETY: the caller's memory of `size` bytes, checked above to hold an aligned `Obj<T>`.
    unsafe { p.write(Obj { tag: T::TAG, value }) };
    Ok(())
}

/// Ends the object `place` made at `p`, leaving the memory to its owner.
pub fn unplace<T: Kind, P>(p: *mut P) -> R {
    get::<T, P>(p)?;
    let p = p.cast::<Obj<T>>();
    // SAFETY: a live object `place` made (checked above); its tag is cleared so it is not used again.
    unsafe {
        (*p).tag = 0;
        std::ptr::drop_in_place(&raw mut (*p).value);
    }
    Ok(())
}
