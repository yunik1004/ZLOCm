use super::*;

#[test]
fn named_expressions_are_stripped_as_amds() {
    assert_eq!(strip_named_expression("&kernel<int>"), "kernel<int>");
    assert_eq!(strip_named_expression("kernel"), "kernel");
    // A trailing parenthesis keeps the text from the first '(' on, as clr's stripNamedExpression does.
    assert_eq!(strip_named_expression("(&kernel)"), "(&kernel");
    assert_eq!(strip_named_expression("f)"), "");
}

#[test]
fn error_strings_are_amds() {
    let s = |r| unsafe { CStr::from_ptr(hiprtcGetErrorString(r)) }.to_str().unwrap();
    assert_eq!(s(HIPRTC_SUCCESS), "HIPRTC_SUCCESS");
    assert_eq!(s(HIPRTC_ERROR_LINKING), "HIPRTC_ERROR_LINKING");
    assert_eq!(s(HIPRTC_ERROR_INTERNAL_ERROR), "HIPRTC_ERROR_INTERNAL_ERROR");
    assert!(hiprtcGetErrorString(12).is_null());
}

#[test]
fn version_is_amds() {
    let (mut major, mut minor) = (0, 0);
    assert_eq!(unsafe { hiprtcVersion(&mut major, &mut minor) }, HIPRTC_SUCCESS);
    assert_eq!((major, minor), (9, 0));
    assert_eq!(unsafe { hiprtcVersion(std::ptr::null_mut(), &mut minor) }, HIPRTC_ERROR_INVALID_INPUT);
}

#[test]
fn null_arguments_are_refused_as_amds() {
    unsafe {
        assert_eq!(
            hiprtcCreateProgram(
                std::ptr::null_mut(),
                c"x".as_ptr(),
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null()
            ),
            HIPRTC_ERROR_INVALID_PROGRAM
        );
        let mut p = std::ptr::null_mut();
        assert_eq!(
            hiprtcCreateProgram(&mut p, c"x".as_ptr(), std::ptr::null(), -1, std::ptr::null(), std::ptr::null()),
            HIPRTC_ERROR_INVALID_INPUT
        );
        assert_eq!(hiprtcDestroyProgram(std::ptr::null_mut()), HIPRTC_ERROR_INVALID_INPUT);
        assert_eq!(hiprtcLinkDestroy(std::ptr::null_mut()), HIPRTC_ERROR_INVALID_INPUT);
        let mut state = std::ptr::null_mut();
        assert_eq!(
            hiprtcLinkCreate(1, std::ptr::null_mut(), std::ptr::null_mut(), &mut state),
            HIPRTC_ERROR_INVALID_INPUT
        );
        let mut byte = 0u8;
        let image = (&mut byte as *mut u8).cast();
        for t in [hipJitInputCubin, hipJitInputPtx, hipJitInputSpirv] {
            assert_eq!(
                hiprtcLinkAddData(state, t, image, 1, std::ptr::null(), 0, std::ptr::null_mut(), std::ptr::null_mut()),
                HIPRTC_ERROR_INVALID_INPUT
            );
        }
    }
}
