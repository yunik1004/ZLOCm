// A small HIP program for rocprofv3's HIP API trace (the hip_trace image test, tests/integration/image.rs): runtime
// calls (hipMalloc, hipMemcpy, hipDeviceSynchronize, hipFree) and a <<<>>> launch, which goes through the compiler
// table (__hipRegisterFatBinary, __hipPushCallConfiguration, __hipPopCallConfiguration) and hipLaunchKernel.
#include <hip/hip_runtime.h>
#include <cstdio>
#include <cstdlib>

#define CHECK(x)                                                                             \
  do {                                                                                       \
    hipError_t e = (x);                                                                      \
    if (e != hipSuccess) {                                                                   \
      std::fprintf(stderr, "%s:%d: %s: %s\n", __FILE__, __LINE__, #x, hipGetErrorName(e));  \
      std::exit(1);                                                                          \
    }                                                                                        \
  } while (0)

__global__ void add_one(int* p, int n) {
  int i = blockIdx.x * blockDim.x + threadIdx.x;
  if (i < n) p[i] += 1;
}

int main() {
  const int n = 1024;
  int host[n];
  for (int i = 0; i < n; ++i) host[i] = i;
  int* dev = nullptr;
  CHECK(hipMalloc(&dev, sizeof host));
  CHECK(hipMemcpy(dev, host, sizeof host, hipMemcpyHostToDevice));
  add_one<<<n / 256, 256>>>(dev, n);
  CHECK(hipGetLastError());
  CHECK(hipDeviceSynchronize());
  CHECK(hipMemcpy(host, dev, sizeof host, hipMemcpyDeviceToHost));
  CHECK(hipFree(dev));
  for (int i = 0; i < n; ++i) {
    if (host[i] != i + 1) {
      std::fprintf(stderr, "host[%d] = %d, expected %d\n", i, host[i], i + 1);
      return 1;
    }
  }
  std::printf("hip_trace: ok\n");
  return 0;
}
