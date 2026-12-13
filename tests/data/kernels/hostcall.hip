// Kernels using hostcalls: device printf, device malloc and free (small blocks from slabs and large allocations
// from the devmem service). tests/integration/hip_hostcall.rs checks them.
#include <hip/hip_runtime.h>

extern "C" __global__ void print(int n, const char* s, double x) {
  int i = threadIdx.x + blockIdx.x * blockDim.x;
  if (i < n) printf("%d: [%s] [%8.3f] [%-5d] [%c] [%lx] [%*d] [%e] 100%%\n", i, s, x * i, i, 'a' + i,
                    (unsigned long)i * 0x10001UL, 4, i, x);
}

extern "C" __global__ void allocate(unsigned long long* out, int small, int large) {
  int i = threadIdx.x + blockIdx.x * blockDim.x;
  unsigned* a = (unsigned*)malloc(small);
  unsigned* b = (unsigned*)malloc(large);
  unsigned long long sum = 0;
  if (a && b) {
    for (int k = 0; k < small / 4; ++k) a[k] = i + k;
    for (int k = 0; k < large / 4; ++k) b[k] = 2 * i + k;
    for (int k = 0; k < small / 4; ++k) sum += a[k];
    for (int k = 0; k < large / 4; ++k) sum += b[k];
    // Large allocations are 4 KiB-aligned, small ones are not.
    sum |= ((unsigned long long)(((size_t)b & 0xfff) == 0) << 62) | ((unsigned long long)(a != b) << 63);
  }
  free(a);
  free(b);
  out[i] = sum;
}
