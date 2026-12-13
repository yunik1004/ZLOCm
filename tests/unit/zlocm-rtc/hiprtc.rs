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

#[test]
fn recompilation_publishes_only_a_successful_result() {
    if zlocm_comgr::comgr().is_err() || builtin_header().is_err() {
        return;
    }
    let source = c"
        #ifdef FAIL
        #error requested failure
        #endif
        #ifdef USE_LONG
        using Selected = long;
        #else
        using Selected = int;
        #endif
        template<typename T> __global__ void k(T* out) { *out = 7; }
    ";
    let expression = c"k<Selected>";
    let mut program = std::ptr::null_mut();
    // SAFETY: every buffer and handle below is live until its last use and sized by the corresponding query.
    unsafe {
        assert_eq!(
            hiprtcCreateProgram(
                &mut program,
                source.as_ptr(),
                c"retry.hip".as_ptr(),
                0,
                std::ptr::null(),
                std::ptr::null()
            ),
            HIPRTC_SUCCESS
        );
        let compile = |extra: &[&CStr]| {
            let mut options = vec![c"--offload-arch=gfx950".as_ptr()];
            options.extend(extra.iter().map(|option| option.as_ptr()));
            hiprtcCompileProgram(program, options.len() as c_int, options.as_ptr())
        };
        let lowered_name = || {
            let mut lowered = std::ptr::null();
            assert_eq!(hiprtcGetLoweredName(program, expression.as_ptr(), &mut lowered), HIPRTC_SUCCESS);
            CStr::from_ptr(lowered)
        };
        let code = || {
            let mut size = 0;
            assert_eq!(hiprtcGetCodeSize(program, &mut size), HIPRTC_SUCCESS);
            let mut bytes = vec![0; size];
            assert_eq!(hiprtcGetCode(program, bytes.as_mut_ptr().cast()), HIPRTC_SUCCESS);
            bytes
        };
        let log = || {
            let mut size = 0;
            assert_eq!(hiprtcGetProgramLogSize(program, &mut size), HIPRTC_SUCCESS);
            let mut bytes = vec![0; size];
            assert_eq!(hiprtcGetProgramLog(program, bytes.as_mut_ptr().cast()), HIPRTC_SUCCESS);
            String::from_utf8_lossy(&bytes).into_owned()
        };

        assert_eq!(hiprtcAddNameExpression(program, expression.as_ptr()), HIPRTC_SUCCESS);
        assert_eq!(compile(&[]), HIPRTC_SUCCESS);
        let first_name = lowered_name().as_ptr();
        let first_code = code();
        assert!(first_code.starts_with(b"\x7fELF"));
        assert_eq!(hiprtcAddNameExpression(program, expression.as_ptr()), HIPRTC_SUCCESS);
        assert_eq!(compile(&[c"-DFAIL"]), HIPRTC_ERROR_COMPILATION);
        assert!(log().contains("requested failure"));
        assert_eq!(code(), first_code);
        assert_eq!(lowered_name().as_ptr(), first_name);

        assert_eq!(compile(&[c"-DUSE_LONG"]), HIPRTC_SUCCESS);
        assert!(!log().contains("requested failure"));
        assert_ne!(code(), first_code);
        assert_ne!(lowered_name(), CStr::from_ptr(first_name));

        assert_eq!(compile(&[c"-fgpu-rdc"]), HIPRTC_SUCCESS);
        assert!(code().is_empty());
        let mut size = 0;
        assert_eq!(hiprtcGetBitcodeSize(program, &mut size), HIPRTC_SUCCESS);
        let mut bitcode = vec![0; size];
        assert_eq!(hiprtcGetBitcode(program, bitcode.as_mut_ptr().cast()), HIPRTC_SUCCESS);
        assert!(bitcode.starts_with(b"BC\xc0\xde"));
        assert_eq!(compile(&[]), HIPRTC_SUCCESS);
        assert!(code().starts_with(b"\x7fELF"));
        assert_eq!(hiprtcGetBitcodeSize(program, &mut size), HIPRTC_ERROR_INVALID_PROGRAM);
        assert_eq!(hiprtcDestroyProgram(&mut program), HIPRTC_SUCCESS);
    }
}
