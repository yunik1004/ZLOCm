//! `__managed__` variables, registered as hipcc's host code registers them (`__hipRegisterFatBinary`,
//! `__hipRegisterFunction`, `__hipRegisterManagedVar`) for the code object of tests/data/kernels/managed.hip, then
//! read and written from the host and by a kernel launched through its host stub.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use common::*;
use std::ffi::{c_char, c_int, c_uint, c_void};
use std::ptr::null_mut;
use std::sync::Mutex;
use zlocm_hip_sys::{dim3, hipGraph_t, hipGraphExec_t, hipStream_t, hipStreamCaptureModeGlobal};

// A global capture can be invalidated by a legacy-stream launch from the other test.
static LOCK: Mutex<()> = Mutex::new(());

unsafe extern "C" {
    fn hipLibraryGetManaged(
        address: *mut *mut c_void,
        size: *mut usize,
        library: zlocm_hip_sys::hipLibrary_t,
        name: *const c_char,
    ) -> zlocm_hip_sys::hipError_t;

    fn __hipRegisterFatBinary(data: *const c_void) -> *mut *mut c_void;
    fn __hipRegisterFunction(
        modules: *mut *mut c_void,
        host_function: *const c_void,
        device_function: *const c_char,
        device_name: *const c_char,
        thread_limit: c_uint,
        tid: *mut c_void,
        bid: *mut c_void,
        block_dim: *mut dim3,
        grid_dim: *mut dim3,
        w_size: *mut c_int,
    );
    fn __hipRegisterManagedVar(
        module: *mut c_void,
        pointer: *mut *mut c_void,
        init: *mut c_void,
        name: *const c_char,
        size: usize,
        align: c_uint,
    );
}

#[test]
fn standalone_library_managed_globals() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !have_device() {
        return;
    }
    let mut library = null_mut();
    ok!(amdhip64::hipLibraryLoadData(
        &mut library,
        managed().as_ptr().cast(),
        null_mut(),
        null_mut(),
        0,
        null_mut(),
        null_mut(),
        0,
    ));
    let (mut counter, mut count_size) = (null_mut(), 0);
    let (mut table, mut table_size) = (null_mut(), 0);
    ok!(hipLibraryGetManaged(&mut counter, &mut count_size, library, c"counter".as_ptr()));
    ok!(hipLibraryGetManaged(&mut table, &mut table_size, library, c"table".as_ptr()));
    assert_eq!((count_size, table_size), (size_of::<i32>(), 4 * size_of::<f32>()));
    assert_eq!(unsafe { counter.cast::<i32>().read() }, 5);
    assert_eq!(unsafe { std::slice::from_raw_parts(table.cast::<f32>(), 4) }, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(
        unsafe { hipLibraryGetManaged(null_mut(), &mut table_size, library, c"not_a_global".as_ptr()) },
        zlocm_hip_sys::hipErrorNotFound,
    );
    let mut global = null_mut();
    ok!(amdhip64::hipModuleGetGlobal(&mut global, null_mut(), library.cast(), c"counter".as_ptr()));
    assert_eq!(counter, global.cast());
    let mut kernel = null_mut();
    ok!(amdhip64::hipModuleGetFunction(&mut kernel, library.cast(), c"bump".as_ptr()));
    unsafe { counter.cast::<i32>().write(9) };
    let mut amount = 4i32;
    ok!(amdhip64::hipModuleLaunchKernel(
        kernel,
        1,
        1,
        1,
        4,
        1,
        1,
        0,
        null_mut(),
        [arg(&mut amount)].as_mut_ptr(),
        null_mut(),
    ));
    ok!(amdhip64::hipDeviceSynchronize());
    assert_eq!(unsafe { counter.cast::<i32>().read() }, 13);
    assert_eq!(unsafe { std::slice::from_raw_parts(table.cast::<f32>(), 4) }, [2.0, 4.0, 6.0, 8.0]);
    ok!(amdhip64::hipLibraryUnload(library));
}

/// hipcc's `__CudaFatBinaryWrapper`.
#[repr(C)]
struct Wrapper {
    magic: u32,
    version: u32,
    binary: *const u8,
    unused: *const c_void,
}

fn managed() -> &'static [u8] {
    if gfx1250() { include_bytes!("../data/gfx1250/managed.co") } else { include_bytes!("../data/gfx950/managed.co") }
}

/// The host stub `bump` is launched through.
static STUB: u8 = 0;

#[test]
fn managed_variables_are_shared_by_host_and_device() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !have_device() {
        return;
    }
    let wrapper =
        Box::leak(Box::new(Wrapper { magic: 0x4849_5046, version: 1, binary: managed().as_ptr(), unused: null_mut() }));
    // The host side of each variable: hipcc's pointer and its initial value.
    let pointer = || Box::into_raw(Box::new(null_mut::<c_void>()));
    let (counter, table) = (pointer(), pointer());
    let (mut counter_init, mut table_init) = (5i32, [1f32, 2.0, 3.0, 4.0]);
    let modules = unsafe { __hipRegisterFatBinary((wrapper as *const Wrapper).cast()) };
    let none = null_mut();
    unsafe {
        __hipRegisterFunction(
            modules,
            &raw const STUB as _,
            c"bump".as_ptr(),
            c"bump".as_ptr(),
            0,
            none,
            none,
            none.cast(),
            none.cast(),
            none.cast(),
        );
        __hipRegisterManagedVar(modules.cast(), counter, arg(&mut counter_init), c"counter".as_ptr(), 4, 4);
        __hipRegisterManagedVar(modules.cast(), table, arg(&mut table_init), c"table".as_ptr(), 16, 4);
    }
    let count = || unsafe { (*counter).cast::<i32>().read() };
    let set_count = |v: i32| unsafe { (*counter).cast::<i32>().write(v) };
    let floats = || unsafe { std::slice::from_raw_parts((*table).cast::<f32>(), 4) }.to_vec();
    let launch = |threads: u32, mut v: i32, stream: hipStream_t| {
        let (grid, block) = (dim3 { x: 1, y: 1, z: 1 }, dim3 { x: threads, y: 1, z: 1 });
        ok!(amdhip64::hipLaunchKernel(&raw const STUB as _, grid, block, [arg(&mut v)].as_mut_ptr(), 0, stream));
    };
    let bump = |threads: u32, v: i32| {
        launch(threads, v, null_mut());
        ok!(amdhip64::hipDeviceSynchronize());
    };
    // Before any kernel the host reads and writes a copy, which the device then starts from.
    assert_eq!(count(), 5);
    set_count(10);
    // The first launch, which makes the managed memory, captured on a blocking stream: making it breaks no capture.
    let (mut stream, mut graph, mut exec): (hipStream_t, hipGraph_t, hipGraphExec_t) =
        (null_mut(), null_mut(), null_mut());
    ok!(amdhip64::hipStreamCreate(&mut stream));
    ok!(amdhip64::hipStreamBeginCapture(stream, hipStreamCaptureModeGlobal));
    launch(4, 3, stream);
    ok!(amdhip64::hipStreamEndCapture(stream, &mut graph));
    ok!(amdhip64::hipGraphInstantiateWithFlags(&mut exec, graph, 0));
    ok!(amdhip64::hipGraphLaunch(exec, stream));
    ok!(amdhip64::hipStreamSynchronize(stream));
    ok!(amdhip64::hipGraphExecDestroy(exec));
    ok!(amdhip64::hipGraphDestroy(graph));
    ok!(amdhip64::hipStreamDestroy(stream));
    // Thread 0 adds to the counter; each of four doubles its float.
    assert_eq!(count(), 13);
    assert_eq!(floats(), [2.0, 4.0, 6.0, 8.0]);
    // Host writes reach the next launch.
    set_count(100);
    bump(4, 3);
    assert_eq!(count(), 103);
    assert_eq!(floats(), [4.0, 8.0, 12.0, 16.0]);
}
