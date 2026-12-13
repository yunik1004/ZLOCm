//! MIOpen's backend (graph) API: descriptors of tensors, operations and operation graphs, engines, heuristics,
//! execution plans and variant packs, with MIOpen 3.5.1's attributes and statuses (`desc`). A finalized graph's
//! engines are MIOpen's: those of the first of its three patterns the graph matches (`pattern`, `mha`), run by
//! MIOpen's executors (`crate::miopen_ser`); a graph matching none has none. Plans serialize to MIOpen's bytes and
//! read them (`serial`).

mod desc;
mod graph;
mod mha;
mod pattern;
mod serial;

use crate::entry::{BAD_PARM, Status, status};
use crate::object;
use desc::{Desc, Get, Set};
use std::ffi::c_void;
use zlocm_dnn_sys::*;

pub fn miopenBackendCreateDescriptor(
    ty: miopenBackendDescriptorType_t::Type,
    descriptor: Option<&mut miopenBackendDescriptor_t>,
) -> Status {
    status((|| {
        let out = descriptor.ok_or(BAD_PARM)?;
        object::create(Some(out), Desc::new(ty, false)?)
    })())
}

pub unsafe fn miopenBackendInitialize(
    descriptor: miopenBackendDescriptor_t,
    ty: miopenBackendDescriptorType_t::Type,
    size: usize,
) -> Status {
    if descriptor.is_null() {
        return BAD_PARM;
    }
    status(Desc::new(ty, true).and_then(|d| object::place(descriptor, size, d)))
}

pub unsafe fn miopenBackendDestroyDescriptor(descriptor: miopenBackendDescriptor_t) -> Status {
    if descriptor.is_null() {
        return miopenStatus_t::miopenStatusSuccess;
    }
    status((|| {
        if object::get::<Desc, _>(descriptor)?.placed {
            object::unplace::<Desc, _>(descriptor)
        } else {
            object::destroy::<Desc, _>(descriptor)
        }
    })())
}

pub unsafe fn miopenBackendSetAttribute(
    descriptor: miopenBackendDescriptor_t,
    name: miopenBackendAttributeName_t::Type,
    ty: miopenBackendAttributeType_t::Type,
    count: i64,
    elements: *mut c_void,
) -> Status {
    if elements.is_null() {
        return BAD_PARM;
    }
    status((|| {
        let d = object::get::<Desc, _>(descriptor)?;
        d.state.try_borrow_mut().map_err(|_| BAD_PARM)?.set(name, &Set { ty, n: count, p: elements })
    })())
}

pub unsafe fn miopenBackendFinalize(descriptor: miopenBackendDescriptor_t) -> Status {
    status((|| object::get::<Desc, _>(descriptor)?.state.try_borrow_mut().map_err(|_| BAD_PARM)?.finalize())())
}

pub unsafe fn miopenBackendGetAttribute(
    descriptor: miopenBackendDescriptor_t,
    name: miopenBackendAttributeName_t::Type,
    ty: miopenBackendAttributeType_t::Type,
    requested: i64,
    count: *mut i64,
    elements: *mut c_void,
) -> Status {
    if count.is_null() || elements.is_null() {
        return BAD_PARM;
    }
    status(desc::state(descriptor).and_then(|s| s.get(name, &Get { ty, req: requested, count, p: elements })))
}

pub unsafe fn miopenBackendExecute(
    handle: miopenHandle_t,
    plan: miopenBackendDescriptor_t,
    pack: miopenBackendDescriptor_t,
) -> Status {
    status(desc::execute(handle, plan, pack))
}
