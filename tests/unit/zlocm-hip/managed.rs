use super::*;

#[test]
fn a_registered_variable_starts_as_a_host_copy_of_its_value() {
    let init = 0x1234_5678u32;
    let mut pointer: *mut c_void = std::ptr::null_mut();
    let modules = 0xdead_0000;
    unsafe { register(modules, &mut pointer, (&raw const init).cast(), "v".into(), 4) };
    assert!(!pointer.is_null() && pointer != (&raw const init).cast_mut().cast());
    assert_eq!(unsafe { pointer.cast::<u32>().read() }, init);
    unregister(modules);
    assert!(!VARS.lock().unwrap().iter().any(|v| v.modules == modules));
}
