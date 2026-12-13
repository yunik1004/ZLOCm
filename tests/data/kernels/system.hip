// arch: gfx950
// Kernels about the system around a kernel: the compute unit each workgroup ran on (HIP's __smid, from HW_ID and
// XCC_ID), for CU-masked streams; system-scope atomics the host races, for fine-grained memory.
#include <hip/hip_runtime.h>

extern "C" __global__ void smid(unsigned* out) {
    if (threadIdx.x == 0) out[blockIdx.x] = __smid();
}

// Each lane adds 1 to *counter `n` times at system scope.
extern "C" __global__ void count_system(unsigned long long* counter, int n) {
    for (int i = 0; i < n; i++) __hip_atomic_fetch_add(counter, 1ull, __ATOMIC_RELAXED, __HIP_MEMORY_SCOPE_SYSTEM);
}
