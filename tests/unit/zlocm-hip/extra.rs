//! Unit tests of `zlocm-hip/src/extra.rs`, compiled as its `tests` module (private items in reach).

use super::*;

#[test]
fn call_configuration_is_a_per_thread_stack() {
    let (g, b) = (dim3 { x: 4, y: 2, z: 1 }, dim3 { x: 64, y: 1, z: 1 });
    unsafe {
        assert_eq!(__hipPushCallConfiguration(g, b, 128, std::ptr::null_mut()), hipSuccess);
        let (mut g2, mut b2, mut s2, mut st2) = (dim3::default(), dim3::default(), 0, std::ptr::null_mut());
        assert_eq!(__hipPopCallConfiguration(&mut g2, &mut b2, &mut s2, &mut st2), hipSuccess);
        assert_eq!((g2.x, g2.y, b2.x, s2), (4, 2, 64, 128));
        assert_eq!(__hipPopCallConfiguration(&mut g2, &mut b2, &mut s2, &mut st2), hipErrorInvalidConfiguration);
    }
    crate::entry::take_last_error();
}

#[test]
fn registered_functions_go_with_their_binary() {
    static WRAPPER: [u8; 24] = [0; 24];
    let host_stub = 0x1234usize as *const c_void;
    unsafe {
        let modules = __hipRegisterFatBinary(WRAPPER.as_ptr().cast());
        let mut name = *b"kernel\0";
        __hipRegisterFunction(
            modules,
            host_stub,
            name.as_mut_ptr().cast(),
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        let has =
            |r: &Registry| r.functions.iter().any(|(m, h, n)| *m == modules as usize && *h == 0x1234 && n == "kernel");
        assert!(has(&REGISTRY.lock().unwrap()));
        __hipUnregisterFatBinary(modules);
        assert!(!has(&REGISTRY.lock().unwrap()));
    }
}

#[test]
fn command_names_are_amds() {
    let name = |op| unsafe { std::ffi::CStr::from_ptr(hipGetCmdName(op)) }.to_str().unwrap();
    assert_eq!(name(0x11F0), "KernelExecution");
    assert_eq!(name(0x1203), "CopyDeviceToDevice2D");
    assert_eq!(name(0x4501), "StreamWait");
    assert_eq!(name(0), "InternalMarker");
    assert_eq!(name(7), "Unknown command kind");
}
