// After the composable_kernel headers of an instance (zlocm_ck_begin.hpp).
#pragma clang force_cuda_host_device end
#undef flush_icache
#ifdef ZLOCM_CK_SETUP
#pragma pop_macro("__global__")
#pragma pop_macro("__launch_bounds__")
#endif
