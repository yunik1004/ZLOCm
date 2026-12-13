//! MIOpen's opaque descriptors and handles as zlocm's objects: each a box whose tag word tells its kind, so a null
//! or mistaken pointer is `miopenStatusBadParm` rather than undefined behavior where it can be told.
//!
//! The kinds whose C++ object programs built against MIOpen's internals read in place (MIOpenDriver's
//! `miopen::deref(desc)`: tensor, convolution, pooling and dropout descriptors) start with a head, MIOpen's own
//! object (`cxx.rs`), which the pointer the API hands out addresses; the tag and zlocm's value follow it. The head is
//! written from the value whenever a call changes the value, and a kind whose head programs assign to is read back
//! from it before use.
//!
//! MIOpen's C handles are its C++ objects, so a program may also hand the C API a `TensorDescriptor` it constructed
//! in its own memory (MIOpenDriver's `&tensor.desc`). A pointer to a head kind that zlocm did not make is read
//! through `Kind::from_head` into a zlocm value kept for that address; a changed descriptor at the address gets a new
//! value, the old one left allocated, as a reference to it may still be in use.

use crate::entry::{BAD_PARM, R};
use std::alloc::Layout;
use std::collections::{HashMap, HashSet};
use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, RwLock};

/// A kind of object, by its tag.
pub trait Kind: Sized + 'static {
    /// Distinct for each kind.
    const TAG: u64;
    /// Bytes of MIOpen's C++ object before the tag, a multiple of 8 (0: none).
    const HEAD: usize = 0;
    /// Makes the head at `head` as MIOpen's default constructor does.
    fn head_init(_head: *mut u8) {}
    /// Writes the value's state into the head at `head`.
    fn head_push(&self, _head: *mut u8) {}
    /// Takes into the value what a program assigned to the head at `head`.
    fn head_pull(&mut self, _head: *const u8) {}
    /// Ends the head at `head`.
    fn head_drop(_head: *mut u8) {}
    /// The value of a head a program constructed in its own memory, or `None` when the kind is only zlocm's.
    fn from_head(_head: *const u8) -> Option<Self> {
        None
    }
    /// Whether two values are the same descriptor (a program's object at an address unchanged).
    fn same(&self, _other: &Self) -> bool {
        false
    }
}

/// The addresses of the head kinds' objects `create` made and `destroy` has not ended.
static OURS: RwLock<Option<HashSet<usize>>> = RwLock::new(None);

/// The values of program-made heads, by kind tag and address: pointers to leaked `Obj`s.
static FOREIGN: Mutex<Option<HashMap<(u64, usize), usize>>> = Mutex::new(None);

fn ours(p: usize) -> bool {
    OURS.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.contains(&p))
}

/// The value kept for the program-made head at `p`, made or renewed from the head.
fn foreign<'a, T: Kind>(p: *mut u8) -> R<&'a mut Obj<T>> {
    let v = T::from_head(p).ok_or(BAD_PARM)?;
    let mut map = FOREIGN.lock().unwrap_or_else(|e| e.into_inner());
    let map = map.get_or_insert_with(HashMap::new);
    let key = (T::TAG, p as usize);
    if let Some(&o) = map.get(&key) {
        // SAFETY: a leaked `Obj<T>` this function made for the tag.
        let o = unsafe { &mut *(o as *mut Obj<T>) };
        if o.value.same(&v) {
            return Ok(o);
        }
    }
    let o = Box::leak(Box::new(Obj { tag: T::TAG, value: v }));
    map.insert(key, std::ptr::from_mut(o) as usize);
    Ok(o)
}

#[repr(C)]
struct Obj<T> {
    tag: u64,
    value: T,
}

fn layout<T: Kind>() -> Layout {
    let obj = Layout::new::<Obj<T>>();
    Layout::from_size_align(T::HEAD + obj.size(), obj.align().max(8)).expect("object layout")
}

/// The object of the pointer the C caller holds: past the head.
fn obj<T: Kind, P>(p: *mut P) -> Option<*mut Obj<T>> {
    (!p.is_null()).then(|| p.cast::<u8>().wrapping_add(T::HEAD).cast::<Obj<T>>())
}

/// Boxes `value` and writes its pointer, as the C type `P`, to `out`.
pub fn create<T: Kind, P>(out: Option<&mut *mut P>, value: T) -> R {
    let out = out.ok_or(BAD_PARM)?;
    let l = layout::<T>();
    // SAFETY: a nonzero size (the tag at least).
    let base = unsafe { std::alloc::alloc(l) };
    if base.is_null() {
        std::alloc::handle_alloc_error(l);
    }
    T::head_init(base);
    // SAFETY: `base` holds the head then an aligned `Obj<T>` (`layout`).
    unsafe { base.add(T::HEAD).cast::<Obj<T>>().write(Obj { tag: T::TAG, value }) };
    // SAFETY: just written.
    let o = unsafe { &*base.add(T::HEAD).cast::<Obj<T>>() };
    o.value.head_push(base);
    if T::HEAD > 0 {
        OURS.write().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).insert(base as usize);
    }
    *out = base.cast();
    Ok(())
}

/// The live object `p` points at.
fn live<'a, T: Kind, P>(p: *mut P) -> R<&'a mut Obj<T>> {
    if T::HEAD > 0 && !p.is_null() && !ours(p as usize) {
        return foreign::<T>(p.cast());
    }
    let o = obj::<T, P>(p).ok_or(BAD_PARM)?;
    // SAFETY: a non-null pointer the C caller passes as this kind of object is one `create` or `place` made and not
    // yet destroyed (the API's contract), the object past its head; its tag is checked before the value is used.
    let o = unsafe { &mut *o };
    if o.tag != T::TAG {
        return Err(BAD_PARM);
    }
    if T::HEAD > 0 {
        o.value.head_pull(p.cast());
    }
    Ok(o)
}

/// The object `p` points at, read only.
pub fn get<'a, T: Kind, P>(p: *mut P) -> R<&'a T> {
    live::<T, P>(p).map(|o| &o.value)
}

/// The object `p` points at, to change: its head is written from it when the change is done.
pub struct Mut<'a, T: Kind> {
    head: *mut u8,
    value: &'a mut T,
}

impl<T: Kind> Deref for Mut<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.value
    }
}

impl<T: Kind> DerefMut for Mut<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.value
    }
}

impl<T: Kind> Drop for Mut<'_, T> {
    fn drop(&mut self) {
        if T::HEAD > 0 {
            self.value.head_push(self.head);
        }
    }
}

/// The object `p` points at, to change: its head is written from it when the returned guard is dropped.
pub fn update<'a, T: Kind, P>(p: *mut P) -> R<Mut<'a, T>> {
    let o = live::<T, P>(p)?;
    Ok(Mut { head: p.cast(), value: &mut o.value })
}

/// The object `p` points at, to change; only for kinds without a head (those change through `update`).
pub fn get_mut<'a, T: Kind, P>(p: *mut P) -> R<&'a mut T> {
    const { assert!(T::HEAD == 0, "a kind with a head changes through `update`") };
    live::<T, P>(p).map(|o| &mut o.value)
}

/// Frees the object `p` points at.
pub fn destroy<T: Kind, P>(p: *mut P) -> R {
    if T::HEAD > 0 && !ours(p as usize) {
        return Err(BAD_PARM);
    }
    let o = live::<T, P>(p)?;
    if T::HEAD > 0 {
        OURS.write().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashSet::new).remove(&(p as usize));
    }
    // SAFETY: a live object `create` made (checked above); its tag is cleared so a second destroy is caught while
    // the allocator has not reused the memory.
    unsafe {
        o.tag = 0;
        std::ptr::drop_in_place(&raw mut o.value);
        T::head_drop(p.cast());
        std::alloc::dealloc(p.cast(), layout::<T>());
    }
    Ok(())
}

/// The object `p` points at, read only, or `None` for a null pointer.
pub fn get_opt<'a, T: Kind, P>(p: *mut P) -> R<Option<&'a T>> {
    if p.is_null() { Ok(None) } else { get(p).map(Some) }
}

/// Makes an object of `value` in the caller's memory at `p`, `size` bytes: `miopenStatusBadParm` when the memory is
/// null, too small or misaligned for it. Nothing previously there is dropped. Only for kinds without a head.
pub fn place<T: Kind, P>(p: *mut P, size: usize, value: T) -> R {
    let p = p.cast::<Obj<T>>();
    if T::HEAD != 0 || p.is_null() || size < size_of::<Obj<T>>() || !p.is_aligned() {
        return Err(BAD_PARM);
    }
    // SAFETY: the caller's memory of `size` bytes, checked above to hold an aligned `Obj<T>`.
    unsafe { p.write(Obj { tag: T::TAG, value }) };
    Ok(())
}

/// Ends the object `place` made at `p`, leaving the memory to its owner.
pub fn unplace<T: Kind, P>(p: *mut P) -> R {
    let o = live::<T, P>(p)?;
    // SAFETY: a live object `place` made (checked above); its tag is cleared so it is not used again.
    unsafe {
        o.tag = 0;
        std::ptr::drop_in_place(&raw mut o.value);
    }
    Ok(())
}
