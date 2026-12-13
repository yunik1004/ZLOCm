MIOpen 7.2.4's model files, copied unchanged from `projects/miopen/src/kernels/` of the rocm-libraries sources (MIT
license, Copyright (c) Advanced Micro Devices, Inc.):

- `gfx942.tn.model`, `gfx942_metadata.tn.model`: TunaNet's solver ranking for gfx942, which MIOpen uses on gfx950.
- `gfx942_ConvHipIgemmGroup{Fwd,Bwd,Wrw}Xdlops_{encoder,decoder,metadata}.ktn.model`: KernelTuningNet for the
  2-dimensional grouped CK solvers on gfx942, which MIOpen uses on gfx950.
- `gfx950_ConvHipImplicitGemm3DGroup{Fwd,Bwd,Wrw}Xdlops_{input_encoder,kernel_config_encoder,metadata}.tn.model`: the
  3-dimensional grouped CK solvers' candidate selection on gfx950.

The unit tests of `crates/zlocm-dnn/src/conv/tunanet.rs` and `ck_ai.rs`, the AI-fallback integration test and the CK
solvers' integration tests read them.
