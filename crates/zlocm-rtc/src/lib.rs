//! Drop-in `libhiprtc.so.7`: HIP's runtime compilation as ROCm 7.2.4's, through ROCm's code object manager
//! (`libamd_comgr.so.3`) of the image, so programs get the AMD GPU code objects AMD's hipRTC makes, which zlocm's
//! libamdhip64 loads like any other. Every C function the real library exports is defined here with its exact
//! signature (from hiprtc.h, `library_entry_points!`), calling `hiprtc`.

pub mod hiprtc;

use zlocm_rtc_sys::*;

zlocm_hip_macros::library_entry_points!(
    hiprtc,
    "../zlocm-rtc-sys/src/hiprtc.rs",
    "exports-hiprtc.txt",
    [
        hiprtcAddNameExpression,
        hiprtcCompileProgram,
        hiprtcCreateProgram,
        hiprtcDestroyProgram,
        hiprtcGetBitcode,
        hiprtcGetBitcodeSize,
        hiprtcGetCode,
        hiprtcGetCodeSize,
        hiprtcGetErrorString,
        hiprtcGetLoweredName,
        hiprtcGetProgramLog,
        hiprtcGetProgramLogSize,
        hiprtcLinkAddData,
        hiprtcLinkAddFile,
        hiprtcLinkComplete,
        hiprtcLinkCreate,
        hiprtcLinkDestroy,
        hiprtcVersion,
    ]
);
